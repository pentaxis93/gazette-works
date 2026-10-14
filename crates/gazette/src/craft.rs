//! The newsroom-owned craft repository: role files and skills in Git.

use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::{git, git_with};
use crate::handover;
use crate::roles::Role;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Creates the repository with one founding commit of role files and skills.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    for role in Role::ALL {
        fs::write(
            craft.join(format!("{}.md", role.name())),
            doctrine::craft(role),
        )
        .context(|| format!("cannot write the {} craft", role.name()))?;
    }
    let mut files: Vec<String> = Role::ALL
        .iter()
        .map(|role| format!("{}.md", role.name()))
        .collect();
    for (name, text) in doctrine::SKILLS {
        let file = format!("skills/{name}/SKILL.md");
        fs::create_dir_all(craft.join(format!("skills/{name}")))
            .context(|| format!("cannot create the {name} skill directory"))?;
        fs::write(craft.join(&file), text).context(|| format!("cannot write the {name} skill"))?;
        files.push(file);
    }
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

#[derive(Debug)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// The skills at the craft repository's `HEAD`, ordered by name.
pub fn skills(root: &Path) -> Result<Vec<Skill>> {
    let craft = root.join("craft");
    let directories = String::from_utf8(git(
        &craft,
        &["ls-tree", "-d", "-z", "--name-only", "HEAD", "skills/"],
    )?)
    .map_err(|_| Error::new("the skill names are not UTF-8"))?;
    let mut skills = Vec::new();
    for directory in directories.split_terminator('\0') {
        let name = directory.trim_start_matches("skills/");
        let file = format!("{directory}/SKILL.md");
        let text = String::from_utf8(git(&craft, &["show", &format!("HEAD:{file}")])?)
            .map_err(|_| Error::new(format!("the {name} skill is not UTF-8")))?;
        skills.push(Skill {
            name: name.to_string(),
            description: doctrine::skill_description(&text).to_string(),
            path: craft.join(file),
        });
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

#[derive(Default)]
pub struct Proposals {
    pub roles: BTreeMap<Role, PathBuf>,
    pub skills: BTreeMap<String, PathBuf>,
}

/// Commits the proposed role and skill files at `HEAD` as one commit, or
/// rematerializes them when `HEAD` already holds every proposal. Git's ref
/// update is the authority: the commit lands only if `main` still names the
/// parent it was built on.
pub fn apply(root: &Path, proposals: &Proposals) -> Result<bool> {
    let craft = root.join("craft");
    let mut contents = BTreeMap::new();
    for (role, path) in &proposals.roles {
        let text = handover::prose(path, &format!("the {} craft replacement", role.name()))
            .map_err(Error::new)?;
        contents.insert(format!("{}.md", role.name()), text.into_bytes());
    }
    for (name, path) in &proposals.skills {
        let text =
            handover::prose(path, &format!("the {name} skill replacement")).map_err(Error::new)?;
        contents.insert(format!("skills/{name}/SKILL.md"), text.into_bytes());
    }
    if contents.is_empty() {
        return Ok(false);
    }
    let mut at_head = true;
    let files = String::from_utf8(git(
        &craft,
        &["ls-tree", "-r", "-z", "--name-only", "HEAD"],
    )?)
    .map_err(|_| Error::new("the craft file names are not UTF-8"))?;
    let files: BTreeSet<_> = files.split_terminator('\0').collect();
    for (file, bytes) in &contents {
        at_head &= files.contains(file.as_str())
            && git(&craft, &["show", &format!("HEAD:{file}")])? == *bytes;
    }
    if at_head {
        materialize(&craft, contents.keys().cloned())?;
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
    for (file, bytes) in &contents {
        let blob = line(git_with(
            &craft,
            &["hash-object", "-w", "--stdin"],
            &[],
            Some(bytes),
        )?);
        let entry = format!("100644,{blob},{file}");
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
            &message(proposals, &files),
        ],
    )?);
    git(&craft, &["update-ref", "refs/heads/main", &commit, &parent])?;
    materialize(&craft, contents.keys().cloned())?;
    Ok(true)
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

fn message(proposals: &Proposals, files: &BTreeSet<&str>) -> String {
    if proposals.roles.len() + proposals.skills.len() == 1 {
        if let Some(role) = proposals.roles.keys().next() {
            return match role {
                Role::ReadersEditor => "Revise the reader's editor's craft".to_string(),
                only => format!("Revise the {}'s craft", only.name()),
            };
        }
        if let Some(name) = proposals.skills.keys().next() {
            let action = if files.contains(format!("skills/{name}/SKILL.md").as_str()) {
                "Revise"
            } else {
                "Add"
            };
            return format!("{action} the {name} skill");
        }
    }
    "Revise newsroom craft".to_string()
}

/// Writes each craft or skill file from `HEAD` and refreshes the index.
fn materialize(craft: &Path, files: impl Iterator<Item = String>) -> Result<()> {
    for file in files {
        let bytes = git(craft, &["show", &format!("HEAD:{file}")])?;
        let store = crate::store::Store::new(craft);
        store.replace(&crate::store::Ref::new(file)?, &bytes)?;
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
    fn role_and_skill_revisions_share_one_commit() {
        let root = newsroom();
        let proposals = Proposals {
            roles: BTreeMap::from([(
                Role::Writer,
                proposal(root.path(), "writer.md", "# Writer\n\nLearned.\n"),
            )]),
            skills: BTreeMap::from([(
                "interview".to_string(),
                proposal(root.path(), "skill.md", "# Interview\n\nLearned.\n"),
            )]),
        };
        assert!(apply(root.path(), &proposals).unwrap());
        assert_eq!(
            log(root.path()),
            ["Revise newsroom craft", "Founding craft"]
        );
        assert_eq!(
            text(root.path(), Role::Writer).unwrap(),
            "# Writer\n\nLearned.\n"
        );
        assert_eq!(skills(root.path()).unwrap()[0].description, "Learned.");
        assert!(!apply(root.path(), &proposals).unwrap());
        assert_eq!(log(root.path()).len(), 2);
    }

    #[test]
    fn skills_are_revised_or_added_and_rematerialized_without_another_commit() {
        for (name, message) in [
            ("interview", "Revise the interview skill"),
            ("newsrack", "Add the newsrack skill"),
        ] {
            let root = newsroom();
            let replacement = "# Technique\n\nA learned technique.\n";
            let proposals = Proposals {
                roles: BTreeMap::new(),
                skills: BTreeMap::from([(
                    name.to_string(),
                    proposal(root.path(), "skill.md", replacement),
                )]),
            };
            assert!(apply(root.path(), &proposals).unwrap());
            assert_eq!(log(root.path()), [message, "Founding craft"]);
            let file = root.path().join(format!("craft/skills/{name}/SKILL.md"));
            assert_eq!(fs::read_to_string(&file).unwrap(), replacement);
            fs::remove_file(&file).unwrap();
            assert!(!apply(root.path(), &proposals).unwrap());
            assert_eq!(fs::read_to_string(file).unwrap(), replacement);
            assert_eq!(log(root.path()).len(), 2);
            assert!(
                git(&root.path().join("craft"), &["status", "--porcelain"])
                    .unwrap()
                    .is_empty()
            );
        }
    }

    #[test]
    fn founding_skills_are_committed_beside_the_roles() {
        let dir = newsroom();
        let skills = skills(dir.path()).unwrap();
        assert_eq!(skills.len(), doctrine::SKILLS.len());
        assert_eq!(skills[0].name, "interview");
        assert!(!skills[0].description.is_empty());
        assert!(!skills[0].description.starts_with('#'));
        assert!(skills[0].path.ends_with("craft/skills/interview/SKILL.md"));
        assert_eq!(log(dir.path()), ["Founding craft"]);
    }

    #[test]
    fn skills_are_listed_by_name_from_committed_head() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::create_dir_all(craft.join("skills/archive")).unwrap();
        fs::write(
            craft.join("skills/archive/SKILL.md"),
            "# Archive\n\n  Follow the record.  \n\nRead the history.\n",
        )
        .unwrap();
        git(&craft, &["add", "skills/archive/SKILL.md"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep the archive technique"],
        )
        .unwrap();
        fs::write(craft.join("skills/archive/SKILL.md"), "Uncommitted text.").unwrap();
        fs::create_dir_all(craft.join("skills/uncommitted")).unwrap();
        fs::write(
            craft.join("skills/uncommitted/SKILL.md"),
            "Uncommitted skill.",
        )
        .unwrap();

        let found = skills(root.path()).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            ["archive", "interview"]
        );
        assert_eq!(found[0].description, "Follow the record.");
        assert_eq!(found[0].path, craft.join("skills/archive/SKILL.md"));
    }

    #[test]
    fn skill_names_preserve_characters_git_quotes() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["config", "core.quotePath", "true"]).unwrap();
        for name in ["résumé", "line\nbreak"] {
            let directory = craft.join("skills").join(name);
            fs::create_dir_all(&directory).unwrap();
            fs::write(
                directory.join("SKILL.md"),
                "# Technique\n\nRead the record.\n",
            )
            .unwrap();
        }
        git(&craft, &["add", "skills"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep reporting techniques"],
        )
        .unwrap();

        let found = skills(root.path()).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            ["interview", "line\nbreak", "résumé"]
        );
        for skill in &found[1..] {
            assert_eq!(skill.description, "Read the record.");
            assert_eq!(
                skill.path,
                craft.join("skills").join(&skill.name).join("SKILL.md")
            );
        }
    }

    #[test]
    fn a_craft_repository_without_skills_has_an_empty_listing() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["rm", "-r", "skills"]).unwrap();
        git(&craft, &["commit", "--quiet", "-m", "Keep only role craft"]).unwrap();
        assert!(skills(root.path()).unwrap().is_empty());
    }

    #[test]
    fn materialize_restores_skill_files_from_head() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::remove_dir_all(craft.join("skills")).unwrap();
        materialize(
            &craft,
            ["skills/interview/SKILL.md".to_string()].into_iter(),
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(craft.join("skills/interview/SKILL.md")).unwrap(),
            doctrine::SKILLS[0].1
        );
        assert!(git(&craft, &["status", "--porcelain"]).unwrap().is_empty());
    }

    #[test]
    fn learning_commits_once_and_a_repeat_changes_nothing() {
        let root = newsroom();
        let proposals = Proposals {
            roles: BTreeMap::from([(
                Role::Reporter,
                proposal(root.path(), "reporter.md", "# Reporter\n\nLearned.\n"),
            )]),
            ..Proposals::default()
        };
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
        let one = Proposals {
            roles: BTreeMap::from([(
                Role::ReadersEditor,
                proposal(root.path(), "re.md", "# Reader's editor\n\nLearned.\n"),
            )]),
            ..Proposals::default()
        };
        apply(root.path(), &one).unwrap();
        let two = Proposals {
            roles: BTreeMap::from([
                (
                    Role::Writer,
                    proposal(root.path(), "w.md", "# Writer\n\nLearned.\n"),
                ),
                (
                    Role::Editor,
                    proposal(root.path(), "e.md", "# Editor\n\nLearned.\n"),
                ),
            ]),
            ..Proposals::default()
        };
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
        let proposals = Proposals {
            roles: BTreeMap::from([(
                Role::Writer,
                proposal(root.path(), "w.md", "# Writer\n\nLearned.\n"),
            )]),
            ..Proposals::default()
        };
        let error = apply(root.path(), &proposals).unwrap_err().to_string();
        assert!(error.contains("uncommitted"), "{error}");
        assert_eq!(log(root.path()).len(), 1);
    }

    #[test]
    fn a_proposal_that_is_not_prose_is_refused() {
        let root = newsroom();
        let path = root.path().join("bad.md");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let proposals = Proposals {
            roles: BTreeMap::from([(Role::Writer, path)]),
            ..Proposals::default()
        };
        assert!(
            apply(root.path(), &proposals)
                .unwrap_err()
                .to_string()
                .contains("UTF-8")
        );
    }
}
