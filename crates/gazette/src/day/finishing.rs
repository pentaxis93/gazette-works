//! The desk's finish: it answers the findings, finishes the pages and either
//! makes up the edition or, once a day, returns work for a second round.

use super::conference::commissions;
use super::writing::{check_brief, render_article};
use super::{
    Step, Work, commission, complete, current_brief, current_story, day_dir, need, render_command,
};
use crate::article::Article;
use crate::collect;
use crate::corrections;
use crate::error::{Context, Error, Result};
use crate::handover::{self, Makeup, Return, Returnable, Returns, Shift};
use crate::ids::{Slug, StoryId};
use crate::publish::candidate::{self, Corrected, Edition, Placed, Snapshot};
use crate::record::{ActiveDay, Done, FinishOutcome};
use crate::roles::{Role, Round};
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, first_problem, run_task, task_dir};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const FIRST: Filing = Filing {
    write: "finish.md, articles/<slug>/article.json, makeup.json or returns.json, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md",
    tools: &[],
};

const SECOND: Filing = Filing {
    write: "finish.md, articles/<slug>/article.json, makeup.json",
    tools: &[],
};

/// What a finish filed.
enum Finished {
    Makeup(Makeup),
    Returns {
        returns: Vec<Return>,
        assignments: Vec<Slug>,
        budget_stories: Vec<Slug>,
        briefs: Vec<Slug>,
    },
}

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Finish(round);
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let findings = need(active.findings(round), &work, "the standards findings")?;
    let index = day
        .at(&task_dir(
            &day.date,
            &format!("standards-{}", round.number()),
        )?)
        .join("edition.json");
    let budget = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("edition", &index)
        .path("standards findings", &day.at(findings))
        .path("budget", &budget.join("budget.md"))
        .path("snapshot", &budget.join("snapshot.md"));
    let task = format!("desk-finish-{}", round.number());
    let output = day
        .at(&task_dir(&day.date, &task)?)
        .join("attempt-1/output");
    for slug in active.stories() {
        let directory = output.join("articles").join(slug.as_str());
        inputs = inputs.text(
            &format!("render command ({slug})"),
            render_command(day, &StoryId::of(&day.date, &slug), &directory),
        );
    }
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let filing = if round == Round::First { FIRST } else { SECOND };
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let stories = active.stories();
    let briefs = active.briefs();
    let assignments = active.assignments();
    let date = day.date;
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &filing,
        None,
        first_problem(|output| {
            handover::prose(&output.join("finish.md"), "finish.md")?;
            for slug in revised(output)? {
                let story = StoryId::of(&date, &slug);
                let directory = output.join("articles").join(slug.as_str());
                if stories.contains(&slug) {
                    render_article(&store, &directory, &story, &base_url)
                        .map_err(|problem| format!("articles/{slug}: {problem}"))?;
                } else if briefs.contains(&slug) {
                    let label = format!("articles/{slug}/article.json");
                    check_brief(
                        &store,
                        &directory.join("article.json"),
                        &label,
                        &story,
                        &base_url,
                    )?;
                } else {
                    return Err(format!(
                        "articles/{slug}/ names neither a story nor a brief of the day"
                    ));
                }
            }
            let makeup = output.join("makeup.json");
            let returns = output.join("returns.json");
            match (makeup.exists(), returns.exists()) {
                (true, true) => Err("file makeup.json or returns.json, not both".into()),
                (false, true) if round == Round::Second => {
                    Err("the second finish makes up the edition".into())
                }
                (false, true) => {
                    let mut new: BTreeMap<Slug, &str> = BTreeMap::new();
                    let mut found = Vec::new();
                    for directory in ["assignments", "budget-stories", "briefs"] {
                        let slugs = commissions(output, directory)?;
                        for slug in &slugs {
                            if stories.contains(slug) || briefs.contains(slug) {
                                return Err(format!("\"{slug}\" is already commissioned today"));
                            }
                            if let Some(first) = new.insert(slug.clone(), directory) {
                                return Err(format!(
                                    "\"{slug}\" is commissioned in both {first}/ and {directory}/"
                                ));
                            }
                        }
                        found.push(slugs);
                    }
                    let new_briefs = found.pop().unwrap_or_default();
                    let written = found.pop().unwrap_or_default();
                    let added = found.pop().unwrap_or_default();
                    let bytes = fs::read(&returns)
                        .map_err(|error| format!("returns.json cannot be read: {error}"))?;
                    let eligible: Vec<Slug> = assignments.iter().chain(&added).cloned().collect();
                    let writable: Vec<Slug> = stories.iter().chain(&written).cloned().collect();
                    let all_briefs: Vec<Slug> = briefs.iter().chain(&new_briefs).cloned().collect();
                    let parsed = Returns::parse(
                        &bytes,
                        &Returnable {
                            assignments: &eligible,
                            stories: &writable,
                            briefs: &all_briefs,
                        },
                    )?;
                    let returned = |shift: Shift, story: &str| {
                        parsed
                            .returns
                            .iter()
                            .any(|item| item.shift == shift && item.story == story)
                    };
                    for (slug, shift, file) in added
                        .iter()
                        .map(|slug| (slug, Shift::Report, "assignments"))
                        .chain(
                            written
                                .iter()
                                .map(|slug| (slug, Shift::Write, "budget-stories")),
                        )
                    {
                        if !returned(shift, slug.as_str()) {
                            return Err(format!(
                                "{file}/{slug}.md is new, and returns.json does not return it"
                            ));
                        }
                    }
                    if let Some(slug) = new_briefs.first()
                        && !returned(Shift::Write, "briefs")
                    {
                        return Err(format!(
                            "briefs/{slug}.md is new, and returns.json does not return the briefs as {{\"shift\":\"write\",\"story\":\"briefs\"}}"
                        ));
                    }
                    Ok(Finished::Returns {
                        returns: parsed.returns,
                        assignments: added,
                        budget_stories: written,
                        briefs: new_briefs,
                    })
                }
                (true, false) => {
                    let bytes = fs::read(&makeup)
                        .map_err(|error| format!("makeup.json cannot be read: {error}"))?;
                    let articles: Vec<Slug> = stories.iter().chain(&briefs).cloned().collect();
                    Makeup::parse(&bytes, &articles).map(Finished::Makeup)
                }
                (false, false) => Err("makeup.json is missing".into()),
            }
        }),
    )?;
    let (output, finished) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let note = day.reference(&output.join("finish.md"))?;
    let decision = match finished {
        Finished::Returns {
            returns,
            assignments,
            budget_stories,
            briefs,
        } => FinishOutcome::Returns {
            returns,
            assignments,
            budget_stories,
            briefs,
        },
        Finished::Makeup(makeup) => {
            let articles = finals(day, &active, &output, &makeup)?;
            let edition = edition(
                day,
                &active,
                &budget.join("snapshot.md"),
                &makeup,
                &articles,
            )?;
            let corrected = active
                .corrections()
                .into_iter()
                .map(|(notice, article, _, _)| {
                    let bytes = fs::read(day.at(article))
                        .context(|| format!("cannot read the correction of {notice}"))?;
                    Ok((notice.to_string(), bytes))
                })
                .collect::<Result<BTreeMap<_, _>>>()?;
            let selection = candidate::record_edition(&store, &edition, &articles, &corrected)?;
            hold(day, &active, &makeup, &articles)?;
            FinishOutcome::Makeup {
                makeup: day.reference(&output.join("makeup.json"))?,
                candidate: candidate::sealed_edition(&store, &selection)?,
                held: makeup.held.clone(),
            }
        }
    };
    complete(day, &work, Done::Finish { note, decision })
}

/// The slugs of the articles a finish changed, from `articles/<slug>/`.
fn revised(output: &Path) -> std::result::Result<Vec<Slug>, String> {
    let directory = output.join("articles");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("cannot read articles/: {error}")),
    };
    let mut slugs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read articles/: {error}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "a name in articles/ is not UTF-8".to_string())?;
        let slug = Slug::new(&name).map_err(|problem| format!("articles/{name}: {problem}"))?;
        slugs.push(slug);
    }
    slugs.sort();
    Ok(slugs)
}

/// The final article of every story and brief the makeup names: the
/// finish's own revision when it filed one, otherwise the current version.
fn finals(
    day: &Day,
    active: &ActiveDay,
    output: &Path,
    makeup: &Makeup,
) -> Result<BTreeMap<Slug, Vec<u8>>> {
    let briefs = active.briefs();
    let mut articles = BTreeMap::new();
    let placed = std::iter::once(&makeup.lead)
        .chain(&makeup.talker)
        .chain(&makeup.stories)
        .chain(&makeup.briefs)
        .chain(&makeup.held);
    for slug in placed {
        let revised = output
            .join("articles")
            .join(slug.as_str())
            .join("article.json");
        let current = if briefs.contains(slug) {
            current_brief(day, active, slug)
        } else {
            current_story(day, active, slug).map(|(article, _)| article)
        };
        let path = if revised.is_file() {
            Some(revised)
        } else {
            current
        };
        if let Some(path) = path {
            let bytes = fs::read(&path).context(|| format!("cannot read {}", path.display()))?;
            articles.insert(slug.clone(), bytes);
        }
    }
    Ok(articles)
}

fn placed(day: &Day, slug: &Slug, articles: &BTreeMap<Slug, Vec<u8>>) -> Result<Placed> {
    let bytes = articles
        .get(slug)
        .ok_or_else(|| Error::new(format!("the article for {slug} is missing")))?;
    Ok(Placed {
        slug: slug.clone(),
        story: StoryId::of(&day.date, slug),
        article: Ref::new("unrecorded.json")?,
        article_sha256: String::new(),
        sources: citations(bytes)?,
    })
}

fn citations(bytes: &[u8]) -> Result<Vec<Ref>> {
    Article::parse(bytes)
        .map_err(Error::new)?
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect()
}

/// The dated edition the makeup describes, with the snapshot and every
/// correction made today.
fn edition(
    day: &Day,
    active: &ActiveDay,
    snapshot: &Path,
    makeup: &Makeup,
    articles: &BTreeMap<Slug, Vec<u8>>,
) -> Result<Edition> {
    let store = day.newsroom.store();
    let snapshot = match active
        .collected()
        .and_then(|collected| collected.statistics)
    {
        Some(current) => {
            let text =
                fs::read_to_string(snapshot).context(|| "cannot read snapshot.md".to_string())?;
            Some(Snapshot {
                line: snapshot_line(&text),
                current,
                previous: collect::previous_statistics(store, &day.date)?,
            })
        }
        None => None,
    };
    let mut corrections = Vec::new();
    for (notice, _, sources, text) in active.corrections() {
        corrections.push(Corrected {
            notice_id: notice.to_string(),
            story: corrections::queued(store, notice)?.story_id,
            article: Ref::new("unrecorded.json")?,
            article_sha256: String::new(),
            sources: sources.to_vec(),
            notice: text.to_string(),
        });
    }
    Ok(Edition {
        date: day.date,
        lead: placed(day, &makeup.lead, articles)?,
        talker: makeup
            .talker
            .as_ref()
            .map(|slug| placed(day, slug, articles))
            .transpose()?,
        stories: makeup
            .stories
            .iter()
            .map(|slug| placed(day, slug, articles))
            .collect::<Result<_>>()?,
        briefs: makeup
            .briefs
            .iter()
            .map(|slug| placed(day, slug, articles))
            .collect::<Result<_>>()?,
        snapshot,
        corrections,
    })
}

/// The observer's line for the snapshot: the first nonblank line of
/// `snapshot.md` that is not a source line, since the page prints its own.
fn snapshot_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| {
            let bare = line
                .trim_start_matches(['*', '_', '>', '-', ' '])
                .to_ascii_lowercase();
            !line.is_empty() && !bare.starts_with("source:") && !bare.starts_with("sources:")
        })
        .unwrap_or_default()
        .to_string()
}

/// Keeps each held story's or brief's commission, latest reporting and
/// latest article in `days/<date>/held/<slug>/` for tomorrow's budget.
fn hold(
    day: &Day,
    active: &ActiveDay,
    makeup: &Makeup,
    articles: &BTreeMap<Slug, Vec<u8>>,
) -> Result<()> {
    let store = day.newsroom.store();
    for slug in &makeup.held {
        let held = day_dir(&day.date)?.join(&format!("held/{slug}"))?;
        let mut files: Vec<(&str, PathBuf)> = Vec::new();
        match commission(day, active, slug) {
            Some(("assignment", file)) => files.push(("assignment.md", file)),
            Some(("brief", file)) => files.push(("brief.md", file)),
            Some((_, file)) => files.push(("budget-story.md", file)),
            None => return Err(Error::new(format!("{slug} has no commission"))),
        }
        if let Some(reporting) = active.latest_reporting(slug) {
            files.push(("reporting.md", day.at(&reporting.reporting)));
        }
        for (name, file) in files {
            let bytes = fs::read(&file).context(|| format!("cannot read {}", file.display()))?;
            store.replace(&held.join(name)?, &bytes)?;
        }
        if let Some(bytes) = articles.get(slug) {
            store.replace(&held.join("article.json")?, bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::snapshot_line;

    #[test]
    fn the_snapshot_line_skips_a_source_line_the_page_prints_itself() {
        assert_eq!(
            snapshot_line("\nThree repositories, no releases yet.\nMore.\n"),
            "Three repositories, no releases yet."
        );
        assert_eq!(
            snapshot_line(
                "Source: WeForge's published statistics.\n\n*Sources:* the seed.\nPatches doubled.\n"
            ),
            "Patches doubled."
        );
        assert_eq!(
            snapshot_line("Source: WeForge's published statistics.\n"),
            ""
        );
    }
}
