//! Resolve permanent source records using the newsroom's local mirrors.

use std::path::{Path, PathBuf};

use crate::git::git;
use crate::handover::Pointer;

pub const PATCH_TYPE: &str = "xyz.radicle.patch";
pub const ISSUE_TYPE: &str = "xyz.radicle.issue";

pub fn mirror(newsroom: &Path, repository: &str) -> PathBuf {
    newsroom.join("sources").join(repository)
}

pub fn resolve(newsroom: &Path, pointer: &Pointer) -> Result<(), String> {
    pointer.validate()?;
    let repository = pointer.repository();
    let mirror = mirror(newsroom, repository);
    if !mirror.is_dir() {
        return Err(format!("the newsroom has no mirror sources/{repository}"));
    }
    let (kind, object, operation, cob_type) = match pointer {
        Pointer::File { commit, path, .. } => {
            return pointed_file(&mirror, commit, path)
                .map(|_| ())
                .ok_or_else(|| {
                    format!(
                        "commit {} in sources/{repository} holds no {path}",
                        &commit[..7]
                    )
                });
        }
        Pointer::Patch {
            patch, revision, ..
        } => ("patch", patch, revision, PATCH_TYPE),
        Pointer::Issue {
            issue, operation, ..
        } => ("issue", issue, operation, ISSUE_TYPE),
    };
    let not_an_operation = || {
        format!(
            "{} is not an operation of {kind} {} in sources/{repository}",
            pointer.token(),
            &object[..7],
        )
    };
    let refs = format!("refs/namespaces/*/refs/cobs/{cob_type}/{object}");
    let tips = git(
        &mirror,
        &["for-each-ref", "--format=%(objectname)", "--", &refs],
    )
    .map_err(|error| error.to_string())?;
    let found = String::from_utf8_lossy(&tips)
        .lines()
        .any(|tip| operations(&mirror, tip, cob_type).contains(operation.as_str()));
    if !found {
        return Err(not_an_operation());
    }
    if cob_type == PATCH_TYPE
        && !actions(&mirror, operation)
            .iter()
            .any(|kind| kind == "revision")
    {
        return Err(format!(
            "{} is an operation of patch {} in sources/{repository} that adds no revision",
            pointer.token(),
            &object[..7],
        ));
    }
    Ok(())
}

/// Resolves `pointer` as [`resolve`] does and, for a file, requires the
/// mirror's file at the commit to be byte for byte the copy Gazette kept, so
/// a reader who follows the pointer finds what the story was checked against.
pub fn resolve_copy(newsroom: &Path, pointer: &Pointer, copy: &[u8]) -> Result<(), String> {
    resolve(newsroom, pointer)?;
    if let Pointer::File {
        repository,
        commit,
        path,
    } = pointer
        && pointed_file(&mirror(newsroom, repository), commit, path).as_deref() != Some(copy)
    {
        return Err(format!(
            "{path} at commit {} in sources/{repository} differs from the copy Gazette kept",
            &commit[..7]
        ));
    }
    Ok(())
}

/// The bytes of the file at `path` in `commit`, when the commit holds a file
/// there.
fn pointed_file(mirror: &Path, commit: &str, path: &str) -> Option<Vec<u8>> {
    git(
        mirror,
        &[
            "cat-file",
            "blob",
            "--end-of-options",
            &format!("{commit}:{path}"),
        ],
    )
    .ok()
}

/// The operations of the collaborative object whose tip is `tip`: each
/// commit reached from the tip through the parents that are earlier
/// operations, and whose manifest names `cob_type`. An operation's other
/// parents, the commits its trailers name as `Rad-Related` or `Rad-Resource`,
/// are the code and identity it refers to, not operations.
fn operations(mirror: &Path, tip: &str, cob_type: &str) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    let mut pending = vec![tip.to_string()];
    while let Some(commit) = pending.pop() {
        if found.contains(&commit) || manifest_type(mirror, &commit).as_deref() != Some(cob_type) {
            continue;
        }
        let Some(text) = git(mirror, &["cat-file", "commit", &commit])
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
        else {
            continue;
        };
        let (headers, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let referred: Vec<&str> = message
            .lines()
            .filter_map(|line| {
                line.strip_prefix("Rad-Related: ")
                    .or_else(|| line.strip_prefix("Rad-Resource: "))
            })
            .map(str::trim)
            .collect();
        pending.extend(
            headers
                .lines()
                .filter_map(|line| line.strip_prefix("parent "))
                .filter(|parent| !referred.contains(parent))
                .map(str::to_string),
        );
        found.insert(commit);
    }
    found
}

/// The `typeName` an operation's manifest declares.
fn manifest_type(mirror: &Path, commit: &str) -> Option<String> {
    let bytes = git(
        mirror,
        &[
            "cat-file",
            "blob",
            "--end-of-options",
            &format!("{commit}:manifest"),
        ],
    )
    .ok()?;
    let manifest: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    manifest["typeName"].as_str().map(str::to_string)
}

/// The `type` of each action an operation records, one per numbered blob.
fn actions(mirror: &Path, commit: &str) -> Vec<String> {
    let Some(names) = git_text(
        mirror,
        &["ls-tree", "--name-only", "--end-of-options", commit],
    ) else {
        return Vec::new();
    };
    names
        .lines()
        .filter(|name| !name.is_empty() && name.bytes().all(|c| c.is_ascii_digit()))
        .filter_map(|name| {
            let bytes = git(
                mirror,
                &[
                    "cat-file",
                    "blob",
                    "--end-of-options",
                    &format!("{commit}:{name}"),
                ],
            )
            .ok()?;
            let action: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
            action["type"].as_str().map(str::to_string)
        })
        .collect()
}

pub fn derive_file(newsroom: &Path, original: &Path) -> Option<Pointer> {
    let directory = original.parent()?.canonicalize().ok()?;
    let original = directory.join(original.file_name()?);
    let top = git_text(&directory, &["rev-parse", "--show-toplevel"])?;
    let top = Path::new(&top).canonicalize().ok()?;
    let origin = git_text(&top, &["config", "--get", "remote.origin.url"])?;
    let origin = top.join(origin).canonicalize().ok()?;
    let sources = newsroom.join("sources").canonicalize().ok()?;
    if origin.parent()? != sources {
        return None;
    }
    let repository = origin.file_name()?.to_str()?;
    if !repository.starts_with("rad:") {
        return None;
    }
    let commit = committed_revision(&original)?;
    let path: String = original.strip_prefix(&top).ok()?.to_str()?.into();
    // The checkout's own git state can make edited bytes look committed, so
    // a file whose bytes differ from the mirror's at that commit is kept as a
    // capture. A commit the mirror lacks still makes a pointer, which then
    // fails to resolve.
    if pointed_file(&origin, &commit, &path)
        .is_some_and(|committed| committed != std::fs::read(&original).unwrap_or_default())
    {
        return None;
    }
    let pointer = Pointer::File {
        repository: repository.into(),
        commit,
        path,
    };
    pointer.validate().ok()?;
    Some(pointer)
}

/// The HEAD commit when the file's bytes match the content committed there.
pub(crate) fn committed_revision(original: &Path) -> Option<String> {
    let directory = original.parent()?;
    let name = original.file_name()?.to_str()?;
    let head = git_text(
        directory,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            "HEAD^{commit}",
        ],
    )?;
    let committed = git_text(
        directory,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{head}:./{name}"),
        ],
    )?;
    let current = git_text(directory, &["hash-object", "--", name])?;
    (committed == current).then_some(head)
}

fn git_text(directory: &Path, args: &[&str]) -> Option<String> {
    let bytes = git(directory, args).ok()?;
    let mut text = String::from_utf8(bytes).ok()?;
    if text.ends_with('\n') {
        text.pop();
    }
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::Pointer;
    use crate::test_support::{
        clone_mirror, clone_plain_repository, mirror_with_cob, mirror_with_file,
    };

    #[test]
    fn a_file_resolves_when_its_commit_holds_the_path() {
        let (dir, commit) = mirror_with_file("README.md");
        let newsroom = dir.path();
        let file = |path: &str| Pointer::File {
            repository: "rad:zMirror".into(),
            commit: commit.clone(),
            path: path.into(),
        };
        assert_eq!(resolve(newsroom, &file("README.md")), Ok(()));
        assert_eq!(
            resolve(newsroom, &file("MISSING.md")).unwrap_err(),
            format!(
                "commit {} in sources/rad:zMirror holds no MISSING.md",
                &commit[..7]
            )
        );
    }

    #[test]
    fn a_patch_resolves_at_its_first_revision_under_any_nodes_namespace() {
        let (dir, root, tip) =
            mirror_with_cob("refs/namespaces/z6MkOther/refs/cobs/xyz.radicle.patch", 2);
        let newsroom = dir.path();
        let patch = |revision: &str| Pointer::Patch {
            repository: "rad:zMirror".into(),
            patch: root.clone(),
            revision: revision.into(),
        };
        assert_eq!(resolve(newsroom, &patch(&root)), Ok(()));
        assert_eq!(resolve(newsroom, &patch(&tip)), Ok(()));
        let stray = "0".repeat(40);
        assert_eq!(
            resolve(newsroom, &patch(&stray)).unwrap_err(),
            format!(
                "revision 0000000 is not an operation of patch {} in sources/rad:zMirror",
                &root[..7]
            )
        );
    }

    #[test]
    fn an_issue_resolves_as_of_an_operation_and_a_missing_mirror_is_named() {
        let (dir, root, tip) =
            mirror_with_cob("refs/namespaces/z6MkSeed/refs/cobs/xyz.radicle.issue", 2);
        let newsroom = dir.path();
        assert_eq!(
            resolve(
                newsroom,
                &Pointer::Issue {
                    repository: "rad:zMirror".into(),
                    issue: root.clone(),
                    operation: tip,
                }
            ),
            Ok(())
        );
        let absent = Pointer::Issue {
            repository: "rad:zAbsent".into(),
            issue: root.clone(),
            operation: root,
        };
        assert_eq!(
            resolve(newsroom, &absent).unwrap_err(),
            "the newsroom has no mirror sources/rad:zAbsent"
        );
    }

    #[test]
    fn a_committed_file_in_a_mirror_checkout_is_a_file_pointer() {
        let (dir, commit) = mirror_with_file("docs/guide.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        assert_eq!(
            derive_file(newsroom, &checkout.join("docs/guide.md")),
            Some(Pointer::File {
                repository: "rad:zMirror".into(),
                commit,
                path: "docs/guide.md".into(),
            })
        );
        std::fs::write(checkout.join("docs/guide.md"), "edited").unwrap();
        assert_eq!(derive_file(newsroom, &checkout.join("docs/guide.md")), None);
        let (_elsewhere, checkout) = clone_plain_repository();
        assert_eq!(derive_file(newsroom, &checkout.join("README.md")), None);
    }

    #[test]
    fn a_checkout_whose_git_state_hides_an_edit_points_at_nothing() {
        let (dir, commit) = mirror_with_file("docs/guide.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        // A clean filter makes the edited file hash as the committed one.
        std::fs::write(
            checkout.join(".git/info/attributes"),
            "guide.md filter=hide\n",
        )
        .unwrap();
        crate::git::git(
            &checkout,
            &["config", "filter.hide.clean", "printf 'text\\n'"],
        )
        .unwrap();
        let file = checkout.join("docs/guide.md");
        std::fs::write(&file, "edited\n").unwrap();
        assert_eq!(committed_revision(&file), Some(commit.clone()));
        assert_eq!(derive_file(newsroom, &file), None);
        let pointer = Pointer::File {
            repository: "rad:zMirror".into(),
            commit: commit.clone(),
            path: "docs/guide.md".into(),
        };
        assert_eq!(resolve_copy(newsroom, &pointer, b"text\n"), Ok(()));
        assert_eq!(
            resolve_copy(newsroom, &pointer, b"edited\n").unwrap_err(),
            format!(
                "docs/guide.md at commit {} in sources/rad:zMirror differs from the copy Gazette kept",
                &commit[..7]
            )
        );
        let directory = Pointer::File {
            repository: "rad:zMirror".into(),
            commit: commit.clone(),
            path: "docs".into(),
        };
        assert!(resolve(newsroom, &directory).is_err());
    }

    #[test]
    fn only_a_patchs_own_operations_that_add_a_revision_are_revisions() {
        let (dir, root, tip) =
            mirror_with_cob("refs/namespaces/z6MkOther/refs/cobs/xyz.radicle.patch", 2);
        let newsroom = dir.path();
        let mirror = newsroom.join("sources/rad:zMirror");
        let code = String::from_utf8(crate::git::git(&mirror, &["rev-parse", "main"]).unwrap())
            .unwrap()
            .trim()
            .to_string();
        let patch = |revision: &str| Pointer::Patch {
            repository: "rad:zMirror".into(),
            patch: root.clone(),
            revision: revision.into(),
        };
        // The code an operation refers to is its parent in git, not an
        // operation of the patch.
        assert_eq!(
            resolve(newsroom, &patch(&code)).unwrap_err(),
            format!(
                "revision {} is not an operation of patch {} in sources/rad:zMirror",
                &code[..7],
                &root[..7]
            )
        );
        let review =
            crate::test_support::cob_operation(&mirror, PATCH_TYPE, "review", Some(&tip), &code);
        crate::git::git(
            &mirror,
            &[
                "update-ref",
                &format!("refs/namespaces/z6MkOther/refs/cobs/xyz.radicle.patch/{root}"),
                &review,
            ],
        )
        .unwrap();
        assert_eq!(resolve(newsroom, &patch(&tip)), Ok(()));
        assert_eq!(
            resolve(newsroom, &patch(&review)).unwrap_err(),
            format!(
                "revision {} is an operation of patch {} in sources/rad:zMirror that adds no revision",
                &review[..7],
                &root[..7]
            )
        );
    }

    #[test]
    fn operations_belong_to_the_named_object_and_type() {
        let (dir, root, tip) =
            mirror_with_cob("refs/namespaces/z6MkOther/refs/cobs/xyz.radicle.patch", 2);
        let newsroom = dir.path();
        let repository = newsroom.join("sources/rad:zMirror");
        crate::git::git(
            &repository,
            &[
                "update-ref",
                &format!("refs/namespaces/z6MkFirst/refs/cobs/xyz.radicle.patch/{root}"),
                &root,
            ],
        )
        .unwrap();
        assert_eq!(
            resolve(
                newsroom,
                &Pointer::Patch {
                    repository: "rad:zMirror".into(),
                    patch: root.clone(),
                    revision: tip.clone(),
                }
            ),
            Ok(())
        );
        assert!(
            resolve(
                newsroom,
                &Pointer::Patch {
                    repository: "rad:zMirror".into(),
                    patch: tip.clone(),
                    revision: root.clone(),
                }
            )
            .is_err()
        );
        assert_eq!(
            resolve(
                newsroom,
                &Pointer::Issue {
                    repository: "rad:zMirror".into(),
                    issue: root.clone(),
                    operation: tip.clone(),
                }
            )
            .unwrap_err(),
            format!(
                "operation {} is not an operation of issue {} in sources/rad:zMirror",
                &tip[..7],
                &root[..7],
            )
        );
    }

    #[test]
    fn untracked_and_staged_files_do_not_name_head() {
        let (dir, _) = mirror_with_file("docs/guide.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        std::fs::write(checkout.join("untracked.md"), "text\n").unwrap();
        assert_eq!(derive_file(newsroom, &checkout.join("untracked.md")), None);
        crate::git::git(&checkout, &["add", "--", "untracked.md"]).unwrap();
        assert_eq!(derive_file(newsroom, &checkout.join("untracked.md")), None);
        std::fs::write(checkout.join("docs/guide.md"), "edited").unwrap();
        crate::git::git(&checkout, &["add", "--", "docs/guide.md"]).unwrap();
        assert_eq!(derive_file(newsroom, &checkout.join("docs/guide.md")), None);
    }

    #[test]
    fn origins_must_canonicalize_to_a_direct_radicle_mirror() {
        let (dir, commit) = mirror_with_file("-guide.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        let alias = newsroom.join("mirror-alias");
        std::os::unix::fs::symlink(newsroom.join("sources/rad:zMirror"), &alias).unwrap();
        crate::git::git(
            &checkout,
            &["config", "remote.origin.url", "../mirror-alias"],
        )
        .unwrap();
        assert_eq!(
            derive_file(newsroom, &checkout.join("-guide.md")),
            Some(Pointer::File {
                repository: "rad:zMirror".into(),
                commit,
                path: "-guide.md".into(),
            })
        );
        let nested = newsroom.join("sources/nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::rename(
            newsroom.join("sources/rad:zMirror"),
            nested.join("rad:zMirror"),
        )
        .unwrap();
        crate::git::git(
            &checkout,
            &[
                "config",
                "remote.origin.url",
                "../sources/nested/rad:zMirror",
            ],
        )
        .unwrap();
        assert_eq!(derive_file(newsroom, &checkout.join("-guide.md")), None);
    }

    #[test]
    fn origin_whitespace_does_not_alias_a_mirror() {
        let (dir, _) = mirror_with_file("README.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        for suffix in [" ", "\t", "\r", "\n"] {
            let origin = format!("sources/rad:zMirror{suffix}");
            git(
                newsroom,
                &[
                    "clone",
                    "-q",
                    "--bare",
                    "--",
                    "sources/rad:zMirror",
                    &origin,
                ],
            )
            .unwrap();
            git(
                &checkout,
                &["config", "remote.origin.url", &format!("../{origin}")],
            )
            .unwrap();
            assert_eq!(
                derive_file(newsroom, &checkout.join("README.md")),
                None,
                "origin ending in {suffix:?} must not name sources/rad:zMirror"
            );
        }
    }

    #[test]
    fn checkout_paths_preserve_trailing_whitespace() {
        let (dir, commit) = mirror_with_file("README.md");
        let newsroom = dir.path();
        let checkout = clone_mirror(newsroom, "rad:zMirror");
        for suffix in [" ", "\t", "\r", "\n"] {
            let renamed = newsroom.join(format!("checkout{suffix}"));
            std::fs::rename(&checkout, &renamed).unwrap();
            assert_eq!(
                derive_file(newsroom, &renamed.join("README.md")),
                Some(Pointer::File {
                    repository: "rad:zMirror".into(),
                    commit: commit.clone(),
                    path: "README.md".into(),
                }),
                "checkout ending in {suffix:?} must retain its path"
            );
            std::fs::rename(renamed, &checkout).unwrap();
        }
    }

    #[test]
    fn unsafe_coordinates_are_refused_before_reading_a_mirror() {
        let dir = tempfile::tempdir().unwrap();
        for pointer in [
            Pointer::File {
                repository: "../elsewhere".into(),
                commit: "a".repeat(40),
                path: "README.md".into(),
            },
            Pointer::File {
                repository: "rad:zMirror".into(),
                commit: "--help".into(),
                path: "README.md".into(),
            },
        ] {
            assert_eq!(resolve(dir.path(), &pointer), pointer.validate());
        }
    }
}
