//! The newsroom-owned craft repository: five role files in Git.

use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::{git, git_with};
use crate::handover;
use crate::roles::Role;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Creates the repository with one founding commit of the five role files.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    for role in Role::ALL {
        fs::write(
            craft.join(format!("{}.md", role.name())),
            doctrine::craft(role),
        )
        .context(|| format!("cannot write the {} craft", role.name()))?;
    }
    let files: Vec<String> = Role::ALL
        .iter()
        .map(|role| format!("{}.md", role.name()))
        .collect();
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(craft, &add)?;
    git(craft, &["commit", "--quiet", "-m", "Founding craft"])?;
    Ok(())
}

/// A role's craft at the repository's `HEAD`.
pub fn text(root: &Path, role: Role) -> Result<String> {
    let bytes = git(
        &root.join("craft"),
        &["show", &format!("HEAD:{}.md", role.name())],
    )?;
    String::from_utf8(bytes)
        .map_err(|_| Error::new(format!("the {} craft is not UTF-8", role.name())))
}

/// Commits the proposed role files at `HEAD` as one commit, or rematerializes
/// them when `HEAD` already holds every proposal. Git's ref update is the
/// authority: the commit lands only if `main` still names the parent it was
/// built on.
pub fn apply(root: &Path, proposals: &BTreeMap<Role, PathBuf>) -> Result<bool> {
    let craft = root.join("craft");
    let mut contents = BTreeMap::new();
    for (role, path) in proposals {
        let text = handover::prose(path, &format!("the {} craft replacement", role.name()))
            .map_err(Error::new)?;
        contents.insert(*role, text.into_bytes());
    }
    if contents.is_empty() {
        return Ok(false);
    }
    let mut at_head = true;
    for (role, bytes) in &contents {
        at_head &= git(&craft, &["show", &format!("HEAD:{}.md", role.name())])? == *bytes;
    }
    if at_head {
        materialize(&craft, contents.keys())?;
        return Ok(false);
    }
    if !git(&craft, &["status", "--porcelain"])?.is_empty() {
        return Err(Error::new(
            "the craft worktree has uncommitted changes; its committed HEAD stays authoritative",
        ));
    }
    let parent = line(git(&craft, &["rev-parse", "HEAD"])?);
    let index = tempfile::tempdir().context(|| "cannot create a private index".to_string())?;
    let index_file = index.path().join("index");
    let env = [("GIT_INDEX_FILE", index_file.as_os_str())];
    git_with(&craft, &["read-tree", "HEAD"], &env, None)?;
    for (role, bytes) in &contents {
        let blob = line(git_with(
            &craft,
            &["hash-object", "-w", "--stdin"],
            &[],
            Some(bytes),
        )?);
        let entry = format!("100644,{blob},{}.md", role.name());
        git_with(
            &craft,
            &["update-index", "--add", "--cacheinfo", &entry],
            &env,
            None,
        )?;
    }
    let tree = line(git_with(&craft, &["write-tree"], &env, None)?);
    let commit = line(git(
        &craft,
        &[
            "commit-tree",
            &tree,
            "-p",
            &parent,
            "-m",
            &message(contents.keys()),
        ],
    )?);
    git(&craft, &["update-ref", "refs/heads/main", &commit, &parent])?;
    materialize(&craft, contents.keys())?;
    Ok(true)
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

fn message<'a>(roles: impl Iterator<Item = &'a Role>) -> String {
    let roles: Vec<&Role> = roles.collect();
    match roles.as_slice() {
        [Role::ReadersEditor] => "Revise the reader's editor's craft".to_string(),
        [only] => format!("Revise the {}'s craft", only.name()),
        _ => "Revise newsroom craft".to_string(),
    }
}

/// Writes each role file from `HEAD` into the worktree and refreshes the index.
fn materialize<'a>(craft: &Path, roles: impl Iterator<Item = &'a Role>) -> Result<()> {
    for role in roles {
        let bytes = git(craft, &["show", &format!("HEAD:{}.md", role.name())])?;
        let store = crate::store::Store::new(craft);
        store.replace(
            &crate::store::Ref::new(format!("{}.md", role.name()))?,
            &bytes,
        )?;
    }
    git(craft, &["read-tree", "HEAD"])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn newsroom() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("craft")).unwrap();
        seed(&dir.path().join("craft")).unwrap();
        dir
    }

    fn log(root: &Path) -> Vec<String> {
        let bytes = git(&root.join("craft"), &["log", "--format=%s"]).unwrap();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }

    fn proposal(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn learning_commits_once_and_a_repeat_changes_nothing() {
        let root = newsroom();
        let proposals = BTreeMap::from([(
            Role::Reporter,
            proposal(root.path(), "reporter.md", "# Reporter\n\nLearned.\n"),
        )]);
        assert!(apply(root.path(), &proposals).unwrap());
        assert_eq!(
            log(root.path()),
            ["Revise the reporter's craft", "Founding craft"]
        );
        assert_eq!(
            text(root.path(), Role::Reporter).unwrap(),
            "# Reporter\n\nLearned.\n"
        );
        assert_eq!(
            fs::read_to_string(root.path().join("craft/reporter.md")).unwrap(),
            "# Reporter\n\nLearned.\n"
        );
        fs::write(
            root.path().join("craft/reporter.md"),
            "# Reporter\n\nLearned.\n",
        )
        .unwrap();
        assert!(!apply(root.path(), &proposals).unwrap());
        assert_eq!(log(root.path()).len(), 2);
        assert!(
            git(&root.path().join("craft"), &["status", "--porcelain"])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn several_roles_make_one_commit_and_the_readers_editor_is_named_plainly() {
        let root = newsroom();
        let one = BTreeMap::from([(
            Role::ReadersEditor,
            proposal(root.path(), "re.md", "# Reader's editor\n\nLearned.\n"),
        )]);
        apply(root.path(), &one).unwrap();
        let two = BTreeMap::from([
            (
                Role::Writer,
                proposal(root.path(), "w.md", "# Writer\n\nLearned.\n"),
            ),
            (
                Role::Editor,
                proposal(root.path(), "e.md", "# Editor\n\nLearned.\n"),
            ),
        ]);
        apply(root.path(), &two).unwrap();
        assert_eq!(
            log(root.path()),
            [
                "Revise newsroom craft",
                "Revise the reader's editor's craft",
                "Founding craft"
            ]
        );
    }

    #[test]
    fn a_dirty_worktree_keeps_committed_head_authoritative() {
        let root = newsroom();
        fs::write(root.path().join("craft/editor.md"), "edited by hand\n").unwrap();
        let proposals = BTreeMap::from([(
            Role::Writer,
            proposal(root.path(), "w.md", "# Writer\n\nLearned.\n"),
        )]);
        let error = apply(root.path(), &proposals).unwrap_err().to_string();
        assert!(error.contains("uncommitted"), "{error}");
        assert_eq!(log(root.path()).len(), 1);
    }

    #[test]
    fn a_proposal_that_is_not_prose_is_refused() {
        let root = newsroom();
        let path = root.path().join("bad.md");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let proposals = BTreeMap::from([(Role::Writer, path)]);
        assert!(
            apply(root.path(), &proposals)
                .unwrap_err()
                .to_string()
                .contains("UTF-8")
        );
    }
}
