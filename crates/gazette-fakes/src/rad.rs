//! The fake `rad`: a profile, node status and a repository backed by Git.

use crate::{RECORD, append_line, state_dir};
use serde_json::json;
use std::path::Path;
use std::process::Command;

/// The repository ID the fake reports for any repository but the record.
pub const CRAFT_RID: &str = "rad:zFakeGazetteCraft";

pub fn main(args: &[String]) -> i32 {
    if let Some(state) = state_dir()
        && let Err(error) = append_line(&state.join("rad.jsonl"), &json!({"words": args}))
    {
        eprintln!(
            "rad: could not write {}: {error}",
            state.join("rad.jsonl").display()
        );
        return 1;
    }
    let Some(home) = std::env::var_os("RAD_HOME") else {
        eprintln!("rad: RAD_HOME is not set");
        return 1;
    };
    let home = Path::new(&home);
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let file = match words.as_slice() {
        ["self", "--did"] => "fake-did",
        ["self", "--alias"] => "fake-alias",
        ["self", "--ssh-key"] => "fake-ssh-key",
        ["node", "status"] => {
            let failures = home.join("fake-node-status-failures");
            if let Ok(pending) = std::fs::read_to_string(&failures)
                && !pending.is_empty()
            {
                let (failure, remaining) = pending.split_once('\n').unwrap_or((&pending, ""));
                std::fs::write(failures, remaining).expect("the status failure is consumed");
                return match failure {
                    "timeout" => {
                        println!("✗ Error: timed out reading from control socket");
                        1
                    }
                    "stopped" => {
                        println!("Node is stopped.");
                        0
                    }
                    _ => panic!("unknown fake node status failure {failure:?}"),
                };
            }
            if home.join("fake-node-running").exists() {
                match std::fs::read_to_string(home.join("fake-did")) {
                    Ok(did) => println!("✓ Node is running with Node ID {}.", did.trim()),
                    Err(error) => {
                        eprintln!("rad: could not read the node identity: {error}");
                        return 1;
                    }
                }
            } else {
                println!("Node is stopped.\nTo start it, run `rad node start`.");
            }
            return 0;
        }
        [
            "init",
            "--name",
            _,
            "--description",
            _,
            "--default-branch",
            "main",
            "--public" | "--private",
            "--no-confirm",
        ] => {
            let Some(record) = std::env::var_os(RECORD) else {
                eprintln!("rad: {RECORD} is not set");
                return 1;
            };
            let added = Command::new("git")
                .args(["remote", "add", "rad"])
                .arg(record)
                .status();
            if !added.is_ok_and(|status| status.success()) {
                return 1;
            }
            // Registration writes main into storage independently of branch pushes.
            if !Command::new("git")
                .args(["push", "rad", "main"])
                .env("GAZETTE_FAKE_REGISTERING", "1")
                .status()
                .is_ok_and(|status| status.success())
            {
                return 1;
            }
            println!("rad:zFakeGazetteRecord");
            return 0;
        }
        ["inspect", "--rid"] => {
            let Some(remote) = Command::new("git")
                .args(["remote", "get-url", "rad"])
                .output()
                .ok()
                .filter(|output| output.status.success())
            else {
                eprintln!("rad: the repository needs a rad remote");
                return 1;
            };
            // The record registers its rad remote at the fake target's
            // record; any other repository is the craft's.
            let remote = String::from_utf8_lossy(&remote.stdout);
            let record =
                std::env::var_os(RECORD).map(|record| record.to_string_lossy().into_owned());
            if record.as_deref() == Some(remote.trim()) {
                println!("rad:zFakeGazetteRecord");
            } else {
                println!("{CRAFT_RID}");
            }
            return 0;
        }
        ["sync", "--fetch" | "--announce", "--timeout", timeout] => {
            // rad takes a duration with its unit, such as 60s.
            if !timeout.ends_with(|c: char| c.is_ascii_alphabetic()) {
                eprintln!(
                    "rad: invalid value '{timeout}' for '--timeout <TIMEOUT>': time unit needed"
                );
                return 2;
            }
            if words[1] == "--announce" {
                hold_announce(home);
            }
            if home.join("fake-sync-fails").exists() {
                eprintln!("rad: the sync timed out with no seed reachable");
                return 1;
            }
            return 0;
        }
        ["id", "update", ..] => return 0,
        _ => {
            eprintln!("rad: unsupported command");
            return 1;
        }
    };
    match std::fs::read_to_string(home.join(file)) {
        Ok(value) => {
            println!("{}", value.trim());
            0
        }
        Err(_) => {
            eprintln!("rad: no profile in {}", home.display());
            1
        }
    }
}

/// Holds an announce while the test keeps it held, after saying so in the
/// fake's state as `announce.started`.
fn hold_announce(home: &Path) {
    let marker = home.join("fake-announce-held");
    if !marker.exists() {
        return;
    }
    if let Some(state) = state_dir() {
        let _ = std::fs::write(state.join("announce.started"), "");
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while marker.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Makes every `rad sync --announce` wait until it is released, or
/// releases it.
pub fn set_announce_held(rad_home: &Path, held: bool) {
    let marker = rad_home.join("fake-announce-held");
    if held {
        std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
        std::fs::write(marker, "").expect("the announce is held");
    } else if marker.exists() {
        std::fs::remove_file(marker).expect("the announce is released");
    }
}

pub fn write_profile(rad_home: &Path, did: &str, alias: &str) {
    std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
    std::fs::write(rad_home.join("fake-did"), did).expect("the DID is written");
    std::fs::write(rad_home.join("fake-alias"), alias).expect("the alias is written");
}

pub fn write_ssh_key(rad_home: &Path, key: &str) {
    std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
    std::fs::write(rad_home.join("fake-ssh-key"), key).expect("the SSH key is written");
}

pub fn set_node_running(rad_home: &Path, running: bool) {
    let marker = rad_home.join("fake-node-running");
    if running {
        std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
        std::fs::write(marker, "").expect("the node is running");
    } else if marker.exists() {
        std::fs::remove_file(marker).expect("the node is stopped");
    }
}

/// Makes the next status commands report `timeout` or `stopped` in order.
pub fn set_node_status_failures(rad_home: &Path, failures: &[&str]) {
    std::fs::write(
        rad_home.join("fake-node-status-failures"),
        failures.join("\n"),
    )
    .expect("the status failures are written");
}

/// Makes every `rad sync` fail, as when no seed answers before the timeout.
pub fn set_sync_failing(rad_home: &Path, failing: bool) {
    let marker = rad_home.join("fake-sync-fails");
    if failing {
        std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
        std::fs::write(marker, "").expect("the sync fails");
    } else if marker.exists() {
        std::fs::remove_file(marker).expect("the sync succeeds");
    }
}
