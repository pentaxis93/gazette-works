//! The newsroom-owned craft repository: the reader page, each role's skills
//! and the reader's editor's memos, in Git.

use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::{git, git_with};
use crate::handover;
use crate::ids::EditionDate;
use crate::roles::Role;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The newsroom's private repository: skills/<role>/<name>/SKILL.md, a
    /// description line under the title.
    Nested,
    /// A checkout of gazette-craft: skills/<role>/SKILL.md is the shift and
    /// skills/<role>-<technique>/SKILL.md a technique, each opening with
    /// frontmatter.
    Plugin,
}

/// The plugin's name for a role's skill, which is also its directory under
/// `skills/`: the role for its shift skill, `<role>-<name>` for a technique.
pub fn plugin_name(role: Role, name: &str) -> String {
    match name {
        "shift" => role.name().to_string(),
        _ => format!("{}-{name}", role.name()),
    }
}

/// Creates the repository with one founding commit of the reader page and
/// every role's founding skills.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    fs::write(craft.join("reader.md"), doctrine::READER)
        .context(|| "cannot write the reader page".to_string())?;
    let mut files = vec!["reader.md".to_string()];
    for (role, name, text) in doctrine::SKILLS {
        let directory = format!("skills/{}/{name}", role.name());
        fs::create_dir_all(craft.join(&directory))
            .context(|| format!("cannot create {directory}"))?;
        let file = format!("{directory}/SKILL.md");
        fs::write(craft.join(&file), text).context(|| format!("cannot write {file}"))?;
        files.push(file);
    }
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(craft, &add)?;
    git(craft, &["commit", "--quiet", "-m", "Founding craft"])?;
    Ok(())
}

fn show(craft: &Path, file: &str) -> Result<String> {
    String::from_utf8(git(craft, &["show", &format!("HEAD:{file}")])?)
        .map_err(|_| Error::new(format!("the craft file {file} is not UTF-8")))
}

fn names(craft: &Path, args: &[&str]) -> Result<Vec<String>> {
    let listing = String::from_utf8(git(craft, args)?)
        .map_err(|_| Error::new("the craft file names are not UTF-8"))?;
    Ok(listing.split_terminator('\0').map(String::from).collect())
}

/// The reader page at the craft repository's `HEAD`.
pub fn reader(root: &Path) -> Result<String> {
    show(&root.join("craft"), "reader.md")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub text: String,
}

/// A role's skills at the craft repository's `HEAD`: the shift first, then
/// the rest by name.
pub fn skills(root: &Path, role: Role) -> Result<Vec<Skill>> {
    let craft = root.join("craft");
    let prefix = format!("skills/{}/", role.name());
    let mut skills = Vec::new();
    for directory in names(
        &craft,
        &["ls-tree", "-d", "-z", "--name-only", "HEAD", &prefix],
    )? {
        let name = directory.trim_start_matches(&prefix).to_string();
        let file = format!("{directory}/SKILL.md");
        let text = show(&craft, &file)?;
        skills.push(Skill {
            name,
            description: doctrine::skill_description(&text).to_string(),
            path: craft.join(file),
            text,
        });
    }
    skills.sort_by(|a, b| (a.name != "shift", &a.name).cmp(&(b.name != "shift", &b.name)));
    Ok(skills)
}

/// The latest memo at `HEAD` dated before `date`.
pub fn memo_before(root: &Path, date: &EditionDate) -> Result<Option<String>> {
    let craft = root.join("craft");
    let latest = names(&craft, &["ls-tree", "-z", "--name-only", "HEAD", "memos/"])?
        .into_iter()
        .filter_map(|file| {
            let stem = file.strip_prefix("memos/")?.strip_suffix(".md")?;
            let dated: EditionDate = stem.parse().ok()?;
            (dated < *date).then_some((dated, file))
        })
        .max();
    latest.map(|(_, file)| show(&craft, &file)).transpose()
}

/// What the reader's editor files for the craft repository.
#[derive(Debug, Default)]
pub struct Proposals {
    pub memo: Option<(EditionDate, PathBuf)>,
    pub reader: Option<PathBuf>,
    pub skills: BTreeMap<(Role, String), PathBuf>,
}

/// The commit `main` names.
pub(crate) fn head(root: &Path) -> Result<String> {
    Ok(line(git(
        &root.join("craft"),
        &["rev-parse", "--verify", "refs/heads/main"],
    )?))
}

/// Restores the craft repository to `main` at `base`, checked out with a
/// clean worktree, and reports whether there was anything to discard: a
/// commit after `base`, another branch checked out, an uncommitted change or
/// an untracked file.
pub(crate) fn restore(root: &Path, base: &str) -> Result<bool> {
    let craft = root.join("craft");
    let checked_out = git(&craft, &["symbolic-ref", "--quiet", "HEAD"])
        .map(line)
        .unwrap_or_default();
    let at_base = checked_out == "refs/heads/main"
        && head(root)? == base
        && git(&craft, &["status", "--porcelain", "--ignored"])?.is_empty();
    if at_base {
        return Ok(false);
    }
    git(
        &craft,
        &["checkout", "--quiet", "--force", "-B", "main", base],
    )?;
    git(&craft, &["clean", "--quiet", "-d", "-f", "-f", "-x"])?;
    Ok(true)
}

/// Refuses uncommitted changes to the craft worktree.
pub(crate) fn require_clean(root: &Path) -> Result<()> {
    if !git(&root.join("craft"), &["status", "--porcelain"])?.is_empty() {
        return Err(Error::new(
            "the craft worktree has uncommitted changes; its committed HEAD stays authoritative",
        ));
    }
    Ok(())
}

/// Commits the memo, the reader page and the skill files at `HEAD` as one
/// commit, or rematerializes them when `HEAD` already holds every proposal.
/// Git's ref update is the authority: the commit lands only if `main` still
/// names the parent it was built on.
pub fn apply(root: &Path, proposals: &Proposals) -> Result<bool> {
    let craft = root.join("craft");
    let mut contents = BTreeMap::new();
    if let Some((date, path)) = &proposals.memo {
        let text = handover::prose(path, "the memo").map_err(Error::new)?;
        contents.insert(format!("memos/{date}.md"), text.into_bytes());
    }
    if let Some(path) = &proposals.reader {
        let text = handover::prose(path, "the reader page").map_err(Error::new)?;
        contents.insert("reader.md".to_string(), text.into_bytes());
    }
    for ((role, name), path) in &proposals.skills {
        let file = format!("skills/{}/{name}/SKILL.md", role.name());
        let text = handover::prose(path, &file).map_err(Error::new)?;
        contents.insert(file, text.into_bytes());
    }
    if contents.is_empty() {
        return Ok(false);
    }
    let files = names(&craft, &["ls-tree", "-r", "-z", "--name-only", "HEAD"])?;
    let files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut at_head = true;
    for (file, bytes) in &contents {
        at_head &= files.contains(file.as_str())
            && git(&craft, &["show", &format!("HEAD:{file}")])? == *bytes;
    }
    if at_head {
        materialize(&craft, contents.keys().cloned())?;
        return Ok(false);
    }
    require_clean(root)?;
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

/// One plain line for the commit: the memo alone, one skill with or without
/// the memo, the reader page alone, or newsroom craft for anything else.
fn message(proposals: &Proposals, files: &BTreeSet<&str>) -> String {
    let skill = match (proposals.skills.len(), proposals.skills.keys().next()) {
        (1, Some(only)) => Some(only),
        _ => None,
    };
    match (&proposals.memo, &proposals.reader, skill) {
        (Some((date, _)), None, None) if proposals.skills.is_empty() => {
            format!("File the memo for {date}")
        }
        (_, None, Some((role, name))) => {
            let file = format!("skills/{}/{name}/SKILL.md", role.name());
            let action = if files.contains(file.as_str()) {
                "Revise"
            } else {
                "Add"
            };
            format!("{action} {} {name} skill", role.possessive())
        }
        (None, Some(_), None) if proposals.skills.is_empty() => "Revise the reader page".into(),
        _ => "Revise newsroom craft".into(),
    }
}

/// Writes each file from `HEAD` and refreshes the index.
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

    fn date(value: &str) -> EditionDate {
        value.parse().unwrap()
    }

    fn one_skill(
        root: &Path,
        role: Role,
        name: &str,
        text: &str,
    ) -> BTreeMap<(Role, String), PathBuf> {
        BTreeMap::from([((role, name.to_string()), proposal(root, "skill.md", text))])
    }

    #[test]
    fn founding_commits_the_reader_page_and_every_roles_skills_with_the_shift_first() {
        let root = newsroom();
        let mut count = 0;
        for role in Role::ALL {
            let skills = skills(root.path(), role).unwrap();
            assert_eq!(skills[0].name, "shift", "{}", role.name());
            for (skill, (owner, name, text)) in skills.iter().zip(
                doctrine::SKILLS
                    .iter()
                    .filter(|(owner, _, _)| *owner == role),
            ) {
                assert_eq!(
                    (role, skill.name.as_str(), skill.text.as_str()),
                    (*owner, *name, *text)
                );
                assert_eq!(skill.description, doctrine::skill_description(text));
                assert!(
                    skill
                        .path
                        .ends_with(format!("craft/skills/{}/{name}/SKILL.md", role.name()))
                );
            }
            count += skills.len();
        }
        assert_eq!(count, doctrine::SKILLS.len());
        assert_eq!(
            skills(root.path(), Role::Observer).unwrap()[0].name,
            "shift"
        );
        assert_eq!(reader(root.path()).unwrap(), doctrine::READER);
        assert_eq!(log(root.path()), ["Founding craft"]);
        assert!(
            git(&root.path().join("craft"), &["status", "--porcelain"])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn yesterdays_memo_is_the_latest_dated_before_today() {
        let root = newsroom();
        assert_eq!(memo_before(root.path(), &date("2026-10-15")).unwrap(), None);
        for (day, text) in [
            ("2026-10-13", "Monday's memo.\n"),
            ("2026-10-14", "Tuesday's memo.\n"),
            ("2026-10-15", "Wednesday's memo.\n"),
        ] {
            let proposals = Proposals {
                memo: Some((date(day), proposal(root.path(), "memo.md", text))),
                ..Proposals::default()
            };
            assert!(apply(root.path(), &proposals).unwrap());
        }
        assert_eq!(
            memo_before(root.path(), &date("2026-10-15")).unwrap(),
            Some("Tuesday's memo.\n".to_string())
        );
        assert_eq!(
            memo_before(root.path(), &date("2026-10-20")).unwrap(),
            Some("Wednesday's memo.\n".to_string())
        );
        assert_eq!(memo_before(root.path(), &date("2026-10-13")).unwrap(), None);
    }

    #[test]
    fn a_memo_a_reader_page_and_a_skill_make_one_commit_with_a_plain_message() {
        let cases = [
            ("File the memo for 2026-10-15", true, false, None),
            (
                "Revise the observer's walk-the-beat skill",
                true,
                false,
                Some((Role::Observer, "walk-the-beat")),
            ),
            (
                "Add the desk's newsrack skill",
                false,
                false,
                Some((Role::Desk, "newsrack")),
            ),
            (
                "Revise the reader's editor's shift skill",
                false,
                false,
                Some((Role::ReadersEditor, "shift")),
            ),
            ("Revise the reader page", false, true, None),
            (
                "Revise newsroom craft",
                true,
                true,
                Some((Role::Writer, "write-tight")),
            ),
        ];
        for (message, memo, reader_page, skill) in cases {
            let root = newsroom();
            let dir = root.path();
            let proposals = Proposals {
                memo: memo.then(|| (date("2026-10-15"), proposal(dir, "memo.md", "A memo.\n"))),
                reader: reader_page
                    .then(|| proposal(dir, "reader.md", "# The reader\n\nA learned reader.\n")),
                skills: skill
                    .map(|(role, name)| one_skill(dir, role, name, "# Technique\n\nLearned.\n"))
                    .unwrap_or_default(),
            };
            assert!(apply(dir, &proposals).unwrap(), "{message}");
            assert_eq!(log(dir), [message, "Founding craft"]);
            assert!(!apply(dir, &proposals).unwrap(), "{message}");
            assert_eq!(log(dir).len(), 2, "{message}");
            if reader_page {
                assert_eq!(reader(dir).unwrap(), "# The reader\n\nA learned reader.\n");
            }
            if memo {
                assert_eq!(
                    memo_before(dir, &date("2026-10-16")).unwrap().as_deref(),
                    Some("A memo.\n")
                );
            }
        }
        let root = newsroom();
        let dir = root.path();
        let mut skills = one_skill(dir, Role::Writer, "write-tight", "# Tight\n\nLearned.\n");
        skills.insert(
            (Role::Desk, "newsrack".into()),
            proposal(dir, "other.md", "# Newsrack\n\nLearned.\n"),
        );
        let two = Proposals {
            skills,
            ..Proposals::default()
        };
        assert!(apply(dir, &two).unwrap());
        assert_eq!(log(dir), ["Revise newsroom craft", "Founding craft"]);
    }

    #[test]
    fn skills_are_revised_or_added_and_rematerialized_without_another_commit() {
        for (name, message) in [
            ("walk-the-beat", "Revise the observer's walk-the-beat skill"),
            ("newsrack", "Add the observer's newsrack skill"),
        ] {
            let root = newsroom();
            let replacement = "# Technique\n\nA learned technique.\n";
            let proposals = Proposals {
                skills: one_skill(root.path(), Role::Observer, name, replacement),
                ..Proposals::default()
            };
            assert!(apply(root.path(), &proposals).unwrap());
            assert_eq!(log(root.path()), [message, "Founding craft"]);
            let file = root
                .path()
                .join(format!("craft/skills/observer/{name}/SKILL.md"));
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
            let found = skills(root.path(), Role::Observer).unwrap();
            assert_eq!(found[0].name, "shift");
            let learned = found.iter().find(|skill| skill.name == name).unwrap();
            assert_eq!(learned.description, "A learned technique.");
        }
    }

    #[test]
    fn skills_are_listed_from_committed_head_with_the_shift_first() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::create_dir_all(craft.join("skills/writer/archive")).unwrap();
        fs::write(
            craft.join("skills/writer/archive/SKILL.md"),
            "# Archive\n\n  Follow the record.  \n\nRead the history.\n",
        )
        .unwrap();
        git(&craft, &["add", "skills/writer/archive/SKILL.md"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep the archive technique"],
        )
        .unwrap();
        fs::write(
            craft.join("skills/writer/archive/SKILL.md"),
            "Uncommitted text.",
        )
        .unwrap();
        fs::create_dir_all(craft.join("skills/writer/uncommitted")).unwrap();
        fs::write(
            craft.join("skills/writer/uncommitted/SKILL.md"),
            "Uncommitted skill.",
        )
        .unwrap();

        let found = skills(root.path(), Role::Writer).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            [
                "shift",
                "archive",
                "say-what-it-is",
                "use-the-page",
                "write-a-brief",
                "write-tight"
            ]
        );
        assert_eq!(found[1].description, "Follow the record.");
        assert_eq!(found[1].path, craft.join("skills/writer/archive/SKILL.md"));
        assert!(found[1].text.contains("Read the history."));
    }

    #[test]
    fn skill_names_preserve_characters_git_quotes() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["config", "core.quotePath", "true"]).unwrap();
        for name in ["résumé", "line\nbreak"] {
            let directory = craft.join("skills/standards").join(name);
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
            &["commit", "--quiet", "-m", "Keep checking techniques"],
        )
        .unwrap();

        let found = skills(root.path(), Role::Standards).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            ["shift", "check-the-facts", "line\nbreak", "résumé"]
        );
        for skill in &found[2..] {
            assert_eq!(skill.description, "Read the record.");
            assert_eq!(
                skill.path,
                craft
                    .join("skills/standards")
                    .join(&skill.name)
                    .join("SKILL.md")
            );
        }
    }

    #[test]
    fn a_role_without_skills_has_an_empty_listing() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["rm", "-r", "--quiet", "skills/writer"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep no writer skills"],
        )
        .unwrap();
        assert!(skills(root.path(), Role::Writer).unwrap().is_empty());
        assert!(!skills(root.path(), Role::Desk).unwrap().is_empty());
    }

    #[test]
    fn materialize_restores_skill_files_from_head() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::remove_dir_all(craft.join("skills")).unwrap();
        materialize(
            &craft,
            ["skills/observer/shift/SKILL.md".to_string()].into_iter(),
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(craft.join("skills/observer/shift/SKILL.md")).unwrap(),
            doctrine::SKILLS[0].2
        );
    }

    #[test]
    fn a_dirty_worktree_keeps_committed_head_authoritative() {
        let root = newsroom();
        fs::write(root.path().join("craft/reader.md"), "edited by hand\n").unwrap();
        let proposals = Proposals {
            skills: one_skill(
                root.path(),
                Role::Writer,
                "write-tight",
                "# W\n\nLearned.\n",
            ),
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
            reader: Some(path),
            ..Proposals::default()
        };
        assert!(
            apply(root.path(), &proposals)
                .unwrap_err()
                .to_string()
                .contains("UTF-8")
        );
        assert!(!apply(root.path(), &Proposals::default()).unwrap());
    }
}
