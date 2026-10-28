//! The closing check: standards reads again each story and brief the finish
//! revised after standards' last read, against its own findings for it, and
//! files its findings for the text as it will be published, or holds it when
//! a material finding still stands.

use super::standards::{Expected, FINDINGS, accept_findings, entering_findings, path, paths};
use super::{Step, Work, complete, need, output_of};
use crate::article::Article;
use crate::error::{Context, Error, Result};
use crate::filing::Problem;
use crate::handover;
use crate::ids::{Slug, StoryId};
use crate::record::Done;
use crate::roles::Role;
use crate::tasks::{Day, Filing, Handed, Inputs, run_task_prepared, task_dir};
use serde_json::{Map, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The closing check's task.
pub(super) const TASK: &str = "standards-closing";

/// The input naming the stories and briefs the closing check reads, which
/// the make-up after a hold reads too.
pub(super) const REVISIONS: &str = "revisions";

/// The directory the closing check holds a story or brief in.
const HELD: &str = "held";

const FILING: Filing = Filing {
    write: "findings/<slug>.md, held/<slug>.md",
    tools: &[],
    shapes: &[],
};

/// What the closing check reads: each revised story or brief and the number
/// of sources its article cites.
struct Reading {
    cited: BTreeMap<Slug, usize>,
}

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::ClosingCheck;
    let active = day.newsroom.active()?.clone();
    let revised = need(active.revised(), &work, "the revised stories and briefs")?.to_vec();
    let (note, _) = need(
        active.round_makeup(),
        &work,
        "the finish that made up the edition",
    )?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let finish = output_of(day, note);
    let full = active.stories();
    let mut stories = Map::new();
    let mut briefs = Map::new();
    let mut cited = BTreeMap::new();
    for slug in &revised {
        let directory = finish.join("articles").join(slug.as_str());
        let article = directory.join("article.json");
        let bytes = fs::read(&article).context(|| format!("cannot read the revision of {slug}"))?;
        let parsed = Article::parse(&bytes).map_err(Error::new)?;
        cited.insert(slug.clone(), parsed.citations().len());
        let findings = entering_findings(day, &active, slug.as_str())
            .map_or(serde_json::Value::Null, |file| path(&file));
        if full.contains(slug) {
            let reporting = active.latest_reporting(slug);
            let sources = reporting
                .as_ref()
                .map_or(&observed.sources, |reporting| &reporting.sources);
            let page = directory
                .join("preview")
                .join(crate::render::page_path(&StoryId::of(&day.date, slug)));
            stories.insert(
                slug.to_string(),
                json!({
                    "article": path(&article),
                    "page": path(&page),
                    "sources": paths(day, sources),
                    "findings": findings,
                }),
            );
        } else {
            briefs.insert(
                slug.to_string(),
                json!({
                    "article": path(&article),
                    "sources": paths(day, &observed.sources),
                    "findings": findings,
                }),
            );
        }
    }
    let index = json!({
        "date": day.date,
        "stories": stories,
        "briefs": briefs,
    });
    let index_ref = task_dir(&day.date, TASK)?.join("edition.json")?;
    let inputs = Inputs::default()
        .path(REVISIONS, &day.at(&index_ref))
        .path("held evidence", &day.root().join("evidence"));
    let reading = Reading { cited };
    let handed = run_task_prepared(
        day,
        Role::Standards,
        TASK,
        &inputs,
        &FILING,
        None,
        |day| day.newsroom.store().replace_json(&index_ref, &index),
        |output| accept(output, &reading),
    )?;
    match handed {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted {
            output,
            value: held,
        } => {
            let findings = day.reference(&output.join(FINDINGS))?;
            complete(day, &work, Done::ClosingCheck { findings, held })
        }
    }
}

/// The stories and briefs held, once every revised one has exactly one file:
/// its findings, shaped and counting the sources its article cites, or a
/// prose `held/<slug>.md`.
fn accept(output: &Path, reading: &Reading) -> std::result::Result<Vec<Slug>, Vec<Problem>> {
    let mut problems = Vec::new();
    let mut held = BTreeSet::new();
    match fs::read_dir(output.join(HELD)) {
        Ok(entries) => {
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        problems.push(Problem::other(format!("{HELD} cannot be read: {error}")));
                        continue;
                    }
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                let label = format!("{HELD}/{name}");
                let Some(slug) = name.strip_suffix(".md").and_then(|stem| {
                    reading
                        .cited
                        .keys()
                        .find(|slug| slug.as_str() == stem)
                        .cloned()
                }) else {
                    problems.push(Problem::other(format!(
                        "{label} names no story or brief the closing check reads"
                    )));
                    continue;
                };
                if let Err(problem) = handover::prose(&output.join(&label), &label) {
                    problems.push(Problem::other(problem));
                }
                held.insert(slug);
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => problems.push(Problem::other(format!("{HELD} cannot be read: {error}"))),
    }
    for slug in reading.cited.keys() {
        let filed = output.join(FINDINGS).join(format!("{slug}.md")).exists();
        if filed && held.contains(slug) {
            problems.push(Problem::other(format!(
                "{slug} has both {FINDINGS}/{slug}.md and {HELD}/{slug}.md; file one"
            )));
        } else if !filed && !held.contains(slug) {
            problems.push(Problem::other(format!(
                "{FINDINGS}/{slug}.md is missing; file the findings, or hold the story or brief as {HELD}/{slug}.md"
            )));
        }
    }
    let expected = Expected {
        cited: reading
            .cited
            .iter()
            .map(|(slug, cited)| (slug.to_string(), Some(*cited)))
            .collect(),
        required: BTreeSet::new(),
    };
    if let Err(more) = accept_findings(output, &expected) {
        problems.extend(more);
    }
    if problems.is_empty() {
        Ok(held.into_iter().collect())
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filing::Rule;
    use gazette_fakes::harness::SHAPED_FINDINGS as SHAPED;

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn reading() -> Reading {
        Reading {
            cited: BTreeMap::from([
                (Slug::new("client-arrives").unwrap(), 3),
                (Slug::new("cache-rules").unwrap(), 3),
            ]),
        }
    }

    #[test]
    fn each_revised_story_or_brief_is_found_again_or_held() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        assert_eq!(
            accept(output, &reading())
                .unwrap_err()
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>(),
            [
                "findings/cache-rules.md is missing; file the findings, or hold the story or brief as held/cache-rules.md",
                "findings/client-arrives.md is missing; file the findings, or hold the story or brief as held/client-arrives.md",
            ]
        );
        write(output, "findings/cache-rules.md", SHAPED);
        write(
            output,
            "held/client-arrives.md",
            "The headline still says every user.\n",
        );
        assert_eq!(
            accept(output, &reading()).unwrap(),
            [Slug::new("client-arrives").unwrap()]
        );
    }

    #[test]
    fn a_story_both_found_and_held_or_one_not_revised_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "findings/cache-rules.md", SHAPED);
        write(output, "findings/client-arrives.md", SHAPED);
        write(output, "held/client-arrives.md", "It stands.\n");
        write(output, "held/registration-delay.md", "It stands.\n");
        assert_eq!(
            accept(output, &reading())
                .unwrap_err()
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>(),
            [
                "held/registration-delay.md names no story or brief the closing check reads",
                "client-arrives has both findings/client-arrives.md and held/client-arrives.md; file one",
            ]
        );
    }

    #[test]
    fn closing_names_each_findings_file_and_preserves_its_broken_rule() {
        let dir = tempfile::tempdir().unwrap();
        let malformed = SHAPED.replace("**What they do not.**", "**Not established.**");
        write(dir.path(), "findings/cache-rules.md", &malformed);
        write(dir.path(), "findings/client-arrives.md", &malformed);
        assert_eq!(
            accept(dir.path(), &reading()).unwrap_err(),
            [
                Problem::Rule {
                    rule: Rule::OpensWith {
                        ordinal: "second",
                        label: "**What they do not.**",
                    },
                    text: "findings/cache-rules.md: the second paragraph must open with **What they do not.**".into(),
                },
                Problem::Rule {
                    rule: Rule::OpensWith {
                        ordinal: "second",
                        label: "**What they do not.**",
                    },
                    text: "findings/client-arrives.md: the second paragraph must open with **What they do not.**".into(),
                },
            ]
        );
    }

    #[test]
    fn closing_findings_count_the_revised_articles_sources() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "findings/cache-rules.md", SHAPED);
        write(
            output,
            "findings/client-arrives.md",
            &SHAPED.replace("against 3 sources", "against 2 sources"),
        );
        assert_eq!(
            accept(output, &reading())
                .unwrap_err()
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>(),
            ["findings/client-arrives.md: Checked by says against 2 sources; the story cites 3"]
        );
    }
}
