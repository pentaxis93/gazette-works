//! The desk's news conference: the front page and the day's commissions.

use super::{Step, Work, complete, day_dir, held_stories, last_edition, need};
use crate::error::Result;
use crate::filing::Problem;
use crate::handover;
use crate::ids::Slug;
use crate::published;
use crate::record::Done;
use crate::roles::Role;
use crate::tasks::{Day, Filing, Handed, Inputs, run_task};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

const FILING: Filing = Filing {
    write: "front-page.md, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md",
    tools: &[],
    shapes: &[],
};

/// The slugs the conference commissioned, each sorted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slugs {
    pub assignments: Vec<Slug>,
    pub budget_stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
}

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Conference;
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let output = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path("budget", &output.join("budget.md"))
        .path("snapshot", &output.join("snapshot.md"))
        .path("changes", &day.at(&collected.changes));
    if let Some(page) = last_edition(day)? {
        inputs = inputs.path("last edition", &page);
    }
    if let Some(held) = held_stories(day)? {
        inputs = inputs.path("held stories", &held);
    }
    inputs = inputs.path(
        "published stories",
        &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
    );
    let handed = run_task(
        day,
        Role::Desk,
        "desk-conference-1",
        &inputs,
        &FILING,
        None,
        |output| {
            accept(output).map_err(|problems| problems.into_iter().map(Problem::other).collect())
        },
    )?;
    let (output, slugs) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let output = day.reference(&output)?;
    complete(
        day,
        &work,
        Done::Conference {
            output,
            assignments: slugs.assignments,
            budget_stories: slugs.budget_stories,
            briefs: slugs.briefs,
        },
    )
}

/// `front-page.md` is prose; every `.md` under `assignments/`,
/// `budget-stories/` and `briefs/` is prose named for a slug used once; the
/// edition has at least one assignment or budget story to lead. Every problem
/// is named.
pub fn accept(output: &Path) -> std::result::Result<Slugs, Vec<String>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("front-page.md"), "front-page.md") {
        problems.push(problem);
    }
    let mut places: BTreeMap<Slug, &str> = BTreeMap::new();
    let mut found = Vec::new();
    for directory in ["assignments", "budget-stories", "briefs"] {
        let slugs = match commissions(output, directory) {
            Ok(slugs) => slugs,
            Err(problem) => {
                problems.push(problem);
                Vec::new()
            }
        };
        for slug in &slugs {
            if let Some(first) = places.insert(slug.clone(), directory) {
                problems.push(format!(
                    "\"{slug}\" is commissioned in both {first}/ and {directory}/"
                ));
            }
        }
        found.push(slugs);
    }
    let briefs = found.pop().unwrap_or_default();
    let budget_stories = found.pop().unwrap_or_default();
    let assignments = found.pop().unwrap_or_default();
    if problems.is_empty() && assignments.is_empty() && budget_stories.is_empty() {
        problems.push("the edition needs a story to lead".into());
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Slugs {
        assignments,
        budget_stories,
        briefs,
    })
}

/// The sorted slugs of the prose `.md` files in `directory`, which may be absent.
pub(crate) fn commissions(
    output: &Path,
    directory: &str,
) -> std::result::Result<Vec<Slug>, String> {
    let path = output.join(directory);
    let entries = match fs::read_dir(&path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return match fs::symlink_metadata(&path) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
                _ => Err(format!("cannot read {directory}/: {error}")),
            };
        }
        Err(error) => return Err(format!("cannot read {directory}/: {error}")),
    };
    let mut slugs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {directory}/: {error}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| format!("a file name in {directory}/ is not UTF-8"))?;
        let Some(stem) = name.strip_suffix(".md") else {
            continue;
        };
        let label = format!("{directory}/{name}");
        let slug = Slug::new(stem).map_err(|problem| format!("{label}: {problem}"))?;
        handover::prose(&entry.path(), &label)?;
        slugs.push(slug);
    }
    slugs.sort();
    Ok(slugs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(output: &Path, name: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "Commissioned.\n").unwrap();
    }

    #[test]
    fn a_conference_names_every_problem_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "assignments/Bad Slug.md");
        write(output, "briefs/cache-rules.md");
        write(output, "budget-stories/cache-rules.md");
        let problems = accept(output).unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!(problems[0], "front-page.md is missing");
        assert!(
            problems[1].starts_with("assignments/Bad Slug.md: slug"),
            "{problems:?}"
        );
        assert_eq!(
            problems[2],
            "\"cache-rules\" is commissioned in both budget-stories/ and briefs/"
        );
    }

    #[test]
    fn a_conference_files_a_front_page_and_commissions_by_slug() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        assert_eq!(accept(output).unwrap_err(), ["front-page.md is missing"]);
        write(output, "front-page.md");
        assert_eq!(
            accept(output).unwrap_err(),
            ["the edition needs a story to lead"]
        );
        write(output, "briefs/cache-rules.md");
        write(output, "assignments/late-release.md");
        write(output, "assignments/client-arrives.md");
        write(output, "budget-stories/registration-delay.md");
        write(output, "assignments/notes.txt");
        let slugs = accept(output).unwrap();
        assert_eq!(
            slugs.assignments,
            ["client-arrives", "late-release"].map(|s| Slug::new(s).unwrap())
        );
        assert_eq!(
            slugs.budget_stories,
            [Slug::new("registration-delay").unwrap()]
        );
        assert_eq!(slugs.briefs, [Slug::new("cache-rules").unwrap()]);
        write(output, "briefs/client-arrives.md");
        assert_eq!(
            accept(output).unwrap_err(),
            ["\"client-arrives\" is commissioned in both assignments/ and briefs/"]
        );
        fs::remove_file(output.join("briefs/client-arrives.md")).unwrap();
        write(output, "assignments/Bad Slug.md");
        assert!(
            accept(output).unwrap_err()[0]
                .starts_with("assignments/Bad Slug.md: slug \"Bad Slug\"")
        );
        fs::remove_file(output.join("assignments/Bad Slug.md")).unwrap();
        fs::write(output.join("briefs/empty.md"), " \n").unwrap();
        assert_eq!(accept(output).unwrap_err(), ["briefs/empty.md is empty"]);
    }
}
