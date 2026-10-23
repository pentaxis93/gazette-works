//! The reader's editor's shift: the memo, any revised skills or reader page,
//! and correction notices for later days. It closes the day.

use super::{Step, Work, complete, conclude, day_dir, need};
use crate::corrections;
use crate::coverage::Coverage;
use crate::craft;
use crate::doctrine;
use crate::error::{Error, Result};
use crate::handover;
use crate::ids::{EditionDate, StoryId};
use crate::publish;
use crate::published;
use crate::record::{ActiveDay, Done, MEMO_TASK, TaskResult, correction_task};
use crate::roles::Role;
use crate::store::Store;
use crate::tasks::{Day, Filing, Handed, Inputs, run_task_prepared, task_dir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const FILING: Filing = Filing {
    write: "memo.md, reader.md, skills/<role>/<name>/SKILL.md, corrections/<story-id>.md",
    tools: &[],
};

const DIRTY: &str = "the craft repository was edited in place, and those edits are discarded; file the memo and any revision in the output directory";

/// Written before the reader's editor is launched, so a restart queues the
/// same corrections and judges the craft against the same commit.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoOutcome {
    date: EditionDate,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// The craft commit the shift starts from. Every attempt is launched
    /// from it, and an attempt that moved the craft away from it edited the
    /// craft in place.
    #[serde(default)]
    craft: Option<String>,
}

/// What the reader's editor filed beyond the memo.
struct Filed {
    reader: Option<PathBuf>,
    skills: BTreeMap<(Role, String), PathBuf>,
    corrections: Vec<(StoryId, String)>,
}

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Memo;
    let store = day.newsroom.store().clone();
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let (_, makeup) = need(active.made_up(), &work, "the makeup")?;
    let receipt = need(active.pressed().cloned(), &work, "the published edition")?;
    let directory = day_dir(&day.date)?;
    let outcome_ref = directory.join("memo-outcome.json")?;
    let saved = if store.exists(&outcome_ref)? {
        let saved: MemoOutcome = store.read_json(&outcome_ref)?;
        if saved.date != day.date {
            return Err(Error::new("the saved memo outcome names another day"));
        }
        saved
    } else {
        let fresh = MemoOutcome {
            date: day.date,
            started_at: OffsetDateTime::now_utc(),
            craft: Some(craft::head(store.root())?),
        };
        store.replace_json(&outcome_ref, &fresh)?;
        fresh
    };
    let page = publish::edition_page(&store, &receipt)?
        .ok_or_else(|| Error::new(format!("{receipt} published no edition page")))?;
    let mut inputs = Inputs::default()
        .text(
            "edition address",
            format!("{}/editions/{}/", day.config.public_base_url, day.date),
        )
        .path("edition page", &page)
        .path("day folder", &store.path(&directory))
        .path("budget", &day.at(&observed.output).join("budget.md"))
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("makeup", &day.at(makeup))
        .path("capture", &day.at(&collected.baseline))
        .path("changes", &day.at(&collected.changes))
        .path("craft repository", &day.root().join("craft"))
        .path(
            "published stories",
            &day.at(&directory.join(published::PAGE)?),
        )
        .path("delivered coverage", &day.root().join("coverage.json"));
    let failed = failed_corrections(day, &active)?;
    if let Some((path, _)) = &failed {
        inputs = inputs.path("failed corrections", path);
    }
    let base = match &saved.craft {
        Some(base) => base.clone(),
        None => craft::head(store.root())?,
    };
    let already_accepted = matches!(
        active.tasks.get(MEMO_TASK),
        Some(TaskResult::Accepted { .. })
    );
    let handed = run_task_prepared(
        day,
        Role::ReadersEditor,
        MEMO_TASK,
        &inputs,
        &FILING,
        None,
        |day| {
            // Each attempt starts from the base commit with a clean worktree,
            // so an attempt is never charged with its predecessor's edits.
            craft::restore(&day.root(), &base)?;
            if let Some((path, listed)) = &failed {
                let reference = day.reference(path)?;
                day.newsroom.store().replace_json(&reference, listed)?;
            }
            Ok(())
        },
        |output| {
            // An attempt that moved the craft away from its base is repaired
            // from the restored base.
            if !already_accepted
                && craft::restore(store.root(), &base).map_err(|error| vec![error.to_string()])?
            {
                return Err(vec![DIRTY.into()]);
            }
            accept(&store, output)
        },
    )?;
    let memo = match handed {
        Handed::Failed(problem) => {
            let diagnostic =
                format!("The reader's editor's hand-over failed after its repair: {problem}\n");
            store.write_once(&directory.join("memo-failure.txt")?, diagnostic.as_bytes())?;
            None
        }
        Handed::Accepted { output, value } => {
            let proposals = craft::Proposals {
                memo: Some((day.date, output.join("memo.md"))),
                reader: value.reader,
                skills: value.skills,
            };
            craft::apply(&day.root(), &proposals)?;
            for (position, (story, notice)) in value.corrections.iter().enumerate() {
                corrections::queue(&store, &day.date, story, notice, saved.started_at, position)?;
            }
            let memo = day.reference(&output.join("memo.md"))?;
            let result = publish::deliver_memo(
                &mut day.newsroom,
                &day.config,
                &day.edges.publisher,
                day.date,
                &memo,
            )?;
            if !matches!(result, publish::DeliveryResult::Delivered(_)) {
                return Ok(Step::Waiting(result.describe()));
            }
            Some(memo)
        }
    };
    complete(day, &work, Done::Memo { memo })?;
    conclude(day)?;
    Ok(Step::Completed)
}

/// The path of `days/<date>/failed-corrections.json` and what it lists: each
/// correction that failed today. `None` when every correction succeeded.
fn failed_corrections(
    day: &Day,
    active: &ActiveDay,
) -> Result<Option<(PathBuf, Vec<serde_json::Value>)>> {
    let failures = active.correction_failures();
    if failures.is_empty() {
        return Ok(None);
    }
    let store = day.newsroom.store();
    let mut listed = Vec::new();
    for (notice, problem) in failures {
        let queued = corrections::queued(store, &notice)?;
        listed.push(serde_json::json!({
            "notice": notice,
            "story": queued.story_id,
            "notice_file": day.at(&queued.notice).display().to_string(),
            "problem": problem,
            "task": day
                .at(&task_dir(&day.date, &correction_task(&notice))?)
                .display()
                .to_string(),
        }));
    }
    let reference = day_dir(&day.date)?.join("failed-corrections.json")?;
    Ok(Some((day.at(&reference), listed)))
}

/// `memo.md` is prose; each `skills/<role>/<name>/SKILL.md` names a role and
/// a skill and opens with a description; `reader.md` is prose; each
/// `corrections/<story-id>.md` is a prose notice for a delivered story.
fn accept(store: &Store, output: &Path) -> std::result::Result<Filed, Vec<String>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("memo.md"), "memo.md") {
        problems.push(problem);
    }
    let reader = output.join("reader.md");
    let reader = if fs::symlink_metadata(&reader).is_ok() {
        if let Err(problem) = handover::prose(&reader, "reader.md") {
            problems.push(problem);
        }
        Some(reader)
    } else {
        None
    };
    let mut skills = BTreeMap::new();
    match entries(&output.join("skills"), "skills") {
        Err(problem) => problems.push(problem),
        Ok(roles) => {
            for role_name in roles {
                match accept_skills(output, &role_name) {
                    Ok(filed) => skills.extend(filed),
                    Err(more) => problems.extend(more),
                }
            }
        }
    }
    let mut corrections = Vec::new();
    match (
        Coverage::load(store).map_err(|error| error.to_string()),
        entries(&output.join("corrections"), "corrections"),
    ) {
        (Ok(coverage), Ok(names)) => {
            for name in names {
                match accept_correction(output, &coverage, &name) {
                    Ok(correction) => corrections.push(correction),
                    Err(problem) => problems.push(problem),
                }
            }
        }
        (coverage, names) => {
            problems.extend(coverage.err());
            problems.extend(names.err());
        }
    }
    if problems.is_empty() {
        Ok(Filed {
            reader,
            skills,
            corrections,
        })
    } else {
        Err(problems)
    }
}

/// The skills filed for one role directory, or every problem with them.
fn accept_skills(
    output: &Path,
    role_name: &str,
) -> std::result::Result<BTreeMap<(Role, String), PathBuf>, Vec<String>> {
    let Some(role) = Role::parse(role_name) else {
        return Err(vec![format!(
            "skills/{role_name}/ names no role; the roles are observer, desk, reporter, writer, standards and readers-editor"
        )]);
    };
    let names = entries(
        &output.join("skills").join(role_name),
        &format!("skills/{role_name}"),
    )
    .map_err(|problem| vec![problem])?;
    let mut skills = BTreeMap::new();
    let mut problems = Vec::new();
    for name in names {
        let valid = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        if !valid {
            problems.push(format!(
                "skills/{role_name}/{name}/ must be named with lowercase letters, digits and hyphens"
            ));
            continue;
        }
        let label = format!("skills/{role_name}/{name}/SKILL.md");
        let path = output.join(&label);
        match handover::prose(&path, &label) {
            Ok(text) if doctrine::skill_description(&text).is_empty() => {
                problems.push(format!("{label} has no description line"));
            }
            Ok(_) => {
                skills.insert((role, name), path);
            }
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(skills)
    } else {
        Err(problems)
    }
}

/// One correction notice, for a delivered story.
fn accept_correction(
    output: &Path,
    coverage: &Coverage,
    name: &str,
) -> std::result::Result<(StoryId, String), String> {
    let label = format!("corrections/{name}");
    let story: StoryId = name
        .strip_suffix(".md")
        .ok_or_else(|| format!("{label} is not a .md notice"))?
        .parse()
        .map_err(|problem| format!("{label}: {problem}"))?;
    if coverage.current(&story).is_none() {
        return Err(format!(
            "{label} corrects {story}, which has not been delivered"
        ));
    }
    let notice = handover::prose(&output.join(&label), &label)?;
    Ok((story, notice))
}

/// The sorted names in `directory`, which may be absent.
fn entries(directory: &Path, label: &str) -> std::result::Result<Vec<String>, String> {
    let listing = match fs::read_dir(directory) {
        Ok(listing) => listing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return match fs::symlink_metadata(directory) {
                Err(_) => Ok(Vec::new()),
                Ok(_) => Err(format!("{label}/ is not a directory")),
            };
        }
        Err(error) => return Err(format!("cannot read {label}/: {error}")),
    };
    let mut names = Vec::new();
    for entry in listing {
        let entry = entry.map_err(|error| format!("cannot read {label}/: {error}"))?;
        names.push(
            entry
                .file_name()
                .into_string()
                .map_err(|_| format!("a name in {label}/ is not UTF-8"))?,
        );
    }
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Ref;

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_memo_files_skills_by_role_and_name_and_notices_for_delivered_stories() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("newsroom")).unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        store
            .replace_json(
                &Ref::new("coverage.json").unwrap(),
                &serde_json::json!({"stories": []}),
            )
            .unwrap();
        let output = dir.path().join("output");
        fs::create_dir(&output).unwrap();
        assert_eq!(
            accept(&store, &output).err().unwrap(),
            ["memo.md is missing"]
        );
        write(&output, "memo.md", "The lead earned its place.\n");
        write(
            &output,
            "skills/observer/walk-the-beat/SKILL.md",
            "# Walk\n\nRead the release first.\n",
        );
        write(&output, "reader.md", "# The reader\n\nA stranger.\n");
        let filed = accept(&store, &output).unwrap();
        assert_eq!(filed.reader, Some(output.join("reader.md")));
        assert_eq!(
            filed.skills.keys().collect::<Vec<_>>(),
            [&(Role::Observer, "walk-the-beat".to_string())]
        );
        for (index, (name, text, problem)) in [
            (
                "skills/boss/x/SKILL.md",
                "# X\n\nY.\n",
                "skills/boss/ names no role",
            ),
            (
                "skills/desk/Bad Name/SKILL.md",
                "# X\n\nY.\n",
                "skills/desk/Bad Name/ must be named",
            ),
            (
                "skills/desk/newsrack/SKILL.md",
                "# Newsrack\n",
                "skills/desk/newsrack/SKILL.md has no description line",
            ),
            (
                "corrections/2026-10-15-client-arrives.md",
                "Wrong.\n",
                "corrects 2026-10-15-client-arrives, which has not been delivered",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let attempt = dir.path().join(format!("attempt-{index}"));
            fs::create_dir(&attempt).unwrap();
            write(&attempt, "memo.md", "A memo.\n");
            write(&attempt, name, text);
            let refused = accept(&store, &attempt).err().unwrap();
            assert_eq!(refused.len(), 1, "{name}: {refused:?}");
            assert!(refused[0].contains(problem), "{name}: {refused:?}");
        }
        // Every problem is named at once.
        let attempt = dir.path().join("attempt-all");
        fs::create_dir(&attempt).unwrap();
        write(&attempt, "skills/boss/x/SKILL.md", "# X\n\nY.\n");
        write(&attempt, "skills/desk/newsrack/SKILL.md", "# Newsrack\n");
        write(
            &attempt,
            "corrections/2026-10-15-client-arrives.md",
            "Wrong.\n",
        );
        let refused = accept(&store, &attempt).err().unwrap();
        assert_eq!(refused.len(), 4, "{refused:?}");
        assert_eq!(refused[0], "memo.md is missing");
    }
}
