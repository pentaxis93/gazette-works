//! The fake `ssh` and the `gazette-publish` program it reaches: inspect and
//! activate against a local release root, with switchable faults. It accepts
//! exactly the commands the WeForge Ops restricted shell accepts without
//! `--root`.

use crate::{STATE, TARGET, append_line, sha256_hex, state_dir};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const FAULTS: &str = "ssh-faults.json";
const LOSE_NEXT_INSPECTION: &str = "ssh-lose-next-inspection";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Faults {
    /// Every command reports another action in flight.
    pub in_flight: bool,
    /// Activation is refused without changing the target.
    pub refuse_activation: bool,
    /// The next activation completes but its reply is lost.
    pub lose_activation_reply: bool,
    /// After the next activation, the next inspection gets no reply.
    pub lose_inspection_after_activation: bool,
}

pub fn main(args: &[String]) -> i32 {
    let (Some(state), Some(root)) = (state_dir(), std::env::var_os(TARGET).map(PathBuf::from))
    else {
        eprintln!("ssh: the fake needs {STATE} and {TARGET}");
        return 255;
    };
    let Some((destination, command)) = args.split_first() else {
        eprintln!("ssh: no destination");
        return 255;
    };
    let words: Vec<String> = command
        .iter()
        .flat_map(|word| word.split_whitespace().map(String::from))
        .collect();
    let mut stdin = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin);
    if let Err(error) = append_line(
        &state.join("ssh.jsonl"),
        &json!({"destination": destination, "words": words, "stdin_bytes": stdin.len()}),
    ) {
        eprintln!(
            "ssh: could not write {}: {error}",
            state.join("ssh.jsonl").display()
        );
        return 255;
    }
    let mut faults: Faults = fs::read(state.join(FAULTS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if words.first() != Some(&"gazette-publish") {
        eprintln!("gazette delivery refused: only gazette-publish is available");
        return 64;
    }
    if faults.in_flight {
        return report(&json!({"error": "in-flight action", "in_flight": true}), 1);
    }
    match &words[1..] {
        ["inspect"] => {
            if fs::remove_file(state.join(LOSE_NEXT_INSPECTION)).is_ok() {
                return 255;
            }
            report(&inspect(&root), 0)
        }
        ["activate", "--release-id", release, "--expect-none"] => {
            activate(&state, &root, release, None, &stdin, &mut faults)
        }
        [
            "activate",
            "--release-id",
            release,
            "--expect-current",
            current,
        ] => activate(&state, &root, release, Some(current), &stdin, &mut faults),
        _ => {
            eprintln!("gazette delivery refused: invalid publication command");
            64
        }
    }
}

fn report(value: &Value, code: i32) -> i32 {
    println!("{value}");
    code
}

fn inspect(root: &Path) -> Value {
    let current = fs::read_link(root.join("current")).ok().and_then(|target| {
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });
    let mut releases: Vec<String> = fs::read_dir(root.join("releases"))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    releases.sort();
    json!({"initialized": root.is_dir(), "current": current, "releases": releases, "staging_in_progress": false})
}

fn activate(
    state: &Path,
    root: &Path,
    release: &str,
    expect: Option<&str>,
    archive: &[u8],
    faults: &mut Faults,
) -> i32 {
    if faults.refuse_activation {
        return report(&json!({"error": "refused by the fake host"}), 1);
    }
    let staging = root.join(".staging-fake");
    let _ = fs::remove_dir_all(&staging);
    if let Err(error) = unpack(archive, &staging).and_then(|()| validate(&staging, release)) {
        let _ = fs::remove_dir_all(&staging);
        return report(&json!({"error": error}), 1);
    }
    let destination = root.join("releases").join(release);
    if destination.exists() {
        let _ = fs::remove_dir_all(&staging);
    } else {
        fs::create_dir_all(root.join("releases")).expect("the releases directory");
        fs::rename(&staging, &destination).expect("the release is retained");
    }
    let previous = inspect(root)["current"].as_str().map(String::from);
    if previous.as_deref() != expect {
        return report(
            &json!({"error": "current release does not match expectation"}),
            1,
        );
    }
    let link = root.join(".current-fake");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(format!("releases/{release}"), &link).expect("a link");
    fs::rename(&link, root.join("current")).expect("current is switched");
    if std::mem::take(&mut faults.lose_inspection_after_activation) {
        fs::write(state.join(LOSE_NEXT_INSPECTION), "").expect("the fault is armed");
    }
    let lost = std::mem::take(&mut faults.lose_activation_reply);
    fs::write(
        state.join(FAULTS),
        serde_json::to_vec(faults).expect("faults serialize"),
    )
    .expect("faults are saved");
    if lost {
        return 255;
    }
    report(
        &json!({"current": release, "previous": previous, "recognized": false, "switched": true}),
        0,
    )
}

fn unpack(archive: &[u8], staging: &Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(archive);
    for entry in archive.entries().map_err(|error| error.to_string())? {
        let mut entry = entry.map_err(|error| error.to_string())?;
        if entry.header().entry_type() != tar::EntryType::Regular {
            return Err("archive entry is not a regular file".into());
        }
        let path = entry
            .path()
            .map_err(|error| error.to_string())?
            .into_owned();
        if path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err("unsafe release path".into());
        }
        let target = staging.join(&path);
        fs::create_dir_all(target.parent().expect("inside staging"))
            .map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        fs::write(&target, bytes).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn validate(staging: &Path, release: &str) -> Result<(), String> {
    let bytes = fs::read(staging.join("release.json"))
        .map_err(|_| "invalid release manifest".to_string())?;
    let manifest: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid release manifest".to_string())?;
    if manifest["release_id"] != release {
        return Err("manifest release ID does not match request".into());
    }
    let files = manifest["files"]
        .as_object()
        .ok_or("manifest file inventory is invalid")?;
    for (name, digest) in files {
        let bytes = fs::read(staging.join(name)).map_err(|_| format!("release lacks {name}"))?;
        if Some(sha256_hex(&bytes).as_str()) != digest.as_str() {
            return Err("release file hash does not match manifest".into());
        }
    }
    Ok(())
}
