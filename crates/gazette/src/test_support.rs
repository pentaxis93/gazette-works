use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::git::git;

pub(crate) fn mirror_with_file(path: &str) -> (tempfile::TempDir, String) {
    let newsroom = tempfile::tempdir().unwrap();
    let mirror = newsroom.path().join("sources/rad:zMirror");
    std::fs::create_dir_all(&mirror).unwrap();
    git(&mirror, &["init", "--bare", "-q", "-b", "main"]).unwrap();
    let files = newsroom.path().join("files");
    let file = files.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, b"text\n").unwrap();
    git(
        &mirror,
        &["--work-tree", files.to_str().unwrap(), "add", "--", path],
    )
    .unwrap();
    let tree = git(&mirror, &["write-tree"]).unwrap();
    let tree = String::from_utf8(tree).unwrap().trim().to_string();
    let commit = git(&mirror, &["commit-tree", &tree, "-m", "Record a file"]).unwrap();
    let commit = String::from_utf8(commit).unwrap().trim().to_string();
    git(&mirror, &["update-ref", "refs/heads/main", &commit]).unwrap();
    (newsroom, commit)
}

/// A mirror holding a collaborative object of the type the namespace ends
/// with, under `namespace/<root>`, shaped as Radicle stores one: each
/// operation's tree holds a `manifest` naming the type and one action, and
/// each refers to the mirror's file commit as a `Rad-Related` parent. A
/// patch's operations add revisions; an issue's are comments.
pub(crate) fn mirror_with_cob(
    namespace: &str,
    operations: usize,
) -> (tempfile::TempDir, String, String) {
    assert!(operations > 0);
    let (newsroom, code) = mirror_with_file("README.md");
    let mirror = newsroom.path().join("sources/rad:zMirror");
    let cob_type = namespace.rsplit('/').next().unwrap();
    let action = if cob_type == crate::pointers::PATCH_TYPE {
        "revision"
    } else {
        "comment"
    };
    let root = cob_operation(&mirror, cob_type, action, None, &code);
    let mut tip = root.clone();
    for _ in 1..operations {
        tip = cob_operation(&mirror, cob_type, action, Some(&tip), &code);
    }
    git(
        &mirror,
        &["update-ref", &format!("{namespace}/{root}"), &tip],
    )
    .unwrap();
    (newsroom, root, tip)
}

/// Writes one operation of a collaborative object of `cob_type` recording an
/// action of type `action`, after `previous` and referring to `related`.
pub(crate) fn cob_operation(
    mirror: &Path,
    cob_type: &str,
    action: &str,
    previous: Option<&str>,
    related: &str,
) -> String {
    let blob = |text: String| {
        let id = crate::git::git_with(
            mirror,
            &["hash-object", "-w", "--stdin"],
            &[],
            Some(text.as_bytes()),
        )
        .unwrap();
        String::from_utf8(id).unwrap().trim().to_string()
    };
    let manifest = blob(format!(r#"{{"typeName":"{cob_type}","version":1}}"#));
    let change = blob(format!(r#"{{"type":"{action}"}}"#));
    let listing = format!("100644 blob {change}\t0\n100644 blob {manifest}\tmanifest\n");
    let tree = crate::git::git_with(mirror, &["mktree"], &[], Some(listing.as_bytes())).unwrap();
    let tree = String::from_utf8(tree).unwrap().trim().to_string();
    let mut args = vec!["commit-tree", tree.as_str()];
    if let Some(previous) = previous {
        args.extend(["-p", previous]);
    }
    let message = format!("Record an operation\n\nRad-Related: {related}\n");
    args.extend(["-p", related, "-m", message.as_str()]);
    let commit = git(mirror, &args).unwrap();
    String::from_utf8(commit).unwrap().trim().to_string()
}

pub(crate) fn clone_mirror(newsroom: &Path, repository: &str) -> PathBuf {
    let origin = newsroom.join("sources").join(repository);
    let checkout = newsroom.join("checkout");
    git(
        newsroom,
        &[
            "clone",
            "-q",
            "--",
            origin.to_str().unwrap(),
            checkout.to_str().unwrap(),
        ],
    )
    .unwrap();
    checkout
}

pub(crate) fn clone_plain_repository() -> (tempfile::TempDir, PathBuf) {
    let (newsroom, _) = mirror_with_file("README.md");
    let origin = newsroom.path().join("sources/rad:zMirror");
    let plain = newsroom.path().join("plain.git");
    std::fs::rename(origin, &plain).unwrap();
    let checkout = newsroom.path().join("checkout");
    git(
        newsroom.path(),
        &[
            "clone",
            "-q",
            "--",
            plain.to_str().unwrap(),
            checkout.to_str().unwrap(),
        ],
    )
    .unwrap();
    (newsroom, checkout)
}

pub(crate) fn write_executable(path: &Path, script: &str) {
    let mut child = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(script.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}
