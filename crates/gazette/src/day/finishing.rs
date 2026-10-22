//! The desk's finish: it answers the findings, finishes the pages and either
//! makes up the edition or, once a day, returns work for a second round.

use super::conference::commissions;
use super::writing::{check_brief, render_article};
use super::{
    Step, Work, commission, complete, current_brief, current_story, day_dir, need, output_of,
};
use crate::article::Article;
use crate::corrections;
use crate::error::{Context, Error, Result};
use crate::handover::{self, Makeup, Return, Returnable, Returns, Shift};
use crate::ids::{Slug, StoryId};
use crate::publish::candidate::{self, Corrected, Edition, Placed, Snapshot};
use crate::published;
use crate::record::{ActiveDay, Done, FinishOutcome};
use crate::roles::{Role, Round};
use crate::statistics;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task, task_dir};
use crate::tools::ShiftKind;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const FIRST: Filing = Filing {
    write: "finish.md, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md",
    tools: &["revise_article", "make_up", "return_work"],
};

const SECOND: Filing = Filing {
    write: "finish.md",
    tools: &["revise_article", "make_up"],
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

/// What the acceptance judges a finish against.
struct Judging {
    store: Store,
    base_url: String,
    date: crate::ids::EditionDate,
    round: Round,
    stories: Vec<Slug>,
    briefs: Vec<Slug>,
    assignments: Vec<Slug>,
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
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("edition", &index)
        .path("standards findings", &day.at(findings))
        .path("budget", &budget.join("budget.md"))
        .path("snapshot", &budget.join("snapshot.md"));
    for slug in active.stories() {
        if let Some(written) = active.latest_written(&slug) {
            inputs = inputs.path(
                &format!("writer's note ({slug})"),
                &output_of(day, &written.article).join("writing.md"),
            );
        }
    }
    let task = format!("desk-finish-{}", round.number());
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let filing = if round == Round::First { FIRST } else { SECOND };
    let store = day.newsroom.store().clone();
    let judging = Judging {
        store: store.clone(),
        base_url: day.config.public_base_url.clone(),
        date: day.date,
        round,
        stories: active.stories(),
        briefs: active.briefs(),
        assignments: active.assignments(),
    };
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &filing,
        Some(ToolShift {
            kind: ShiftKind::Finish,
            story: None,
        }),
        |output| accept(output, &judging),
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
            hold(day, &active, &makeup, &articles, &observed.sources)?;
            FinishOutcome::Makeup {
                makeup: day.reference(&output.join("makeup.json"))?,
                candidate: candidate::sealed_edition(&store, &selection)?,
                held: makeup.held.clone(),
            }
        }
    };
    complete(day, &work, Done::Finish { note, decision })
}

/// Every problem with a finish: the note, each revised article, and the
/// makeup or the returns, judged together.
fn accept(output: &Path, judging: &Judging) -> std::result::Result<Finished, Vec<String>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("finish.md"), "finish.md") {
        problems.push(problem);
    }
    match revised(output) {
        Ok(slugs) => {
            for slug in slugs {
                if let Err(problem) = check_revision(output, judging, &slug) {
                    problems.push(problem);
                }
            }
        }
        Err(problem) => problems.push(problem),
    }
    let finished = match decision(output, judging) {
        Ok(finished) => Some(finished),
        Err(more) => {
            problems.extend(more);
            None
        }
    };
    match finished {
        Some(finished) if problems.is_empty() => Ok(finished),
        _ => Err(problems),
    }
}

fn check_revision(
    output: &Path,
    judging: &Judging,
    slug: &Slug,
) -> std::result::Result<(), String> {
    let story = StoryId::of(&judging.date, slug);
    let directory = output.join("articles").join(slug.as_str());
    if judging.stories.contains(slug) {
        render_article(
            &judging.store,
            &directory,
            &story,
            &judging.base_url,
            "revise_article",
        )
        .map_err(|problem| format!("articles/{slug}: {problem}"))
    } else if judging.briefs.contains(slug) {
        let label = format!("articles/{slug}/article.json");
        check_brief(
            &judging.store,
            &directory.join("article.json"),
            &label,
            &story,
            &judging.base_url,
            "revise_article",
        )
    } else {
        Err(format!(
            "articles/{slug}/ names neither a story nor a brief of the day"
        ))
    }
}

/// The makeup or the returns, with every problem of the one filed.
fn decision(output: &Path, judging: &Judging) -> std::result::Result<Finished, Vec<String>> {
    let makeup = output.join("makeup.json");
    let returns = output.join("returns.json");
    match (makeup.exists(), returns.exists()) {
        (true, true) => Err(vec!["file makeup.json or returns.json, not both".into()]),
        (false, true) if judging.round == Round::Second => {
            Err(vec!["the second finish makes up the edition".into()])
        }
        (false, true) => accept_returns(output, judging, &returns),
        (true, false) => {
            let bytes = fs::read(&makeup)
                .map_err(|error| vec![format!("makeup.json cannot be read: {error}")])?;
            let parsed: Makeup = crate::json::parse(&bytes, "makeup.json").map_err(|p| vec![p])?;
            let articles: Vec<Slug> = judging
                .stories
                .iter()
                .chain(&judging.briefs)
                .cloned()
                .collect();
            let mut problems = parsed.check(&articles);
            problems.extend(commissions_beside_makeup(
                output,
                judging.round == Round::First,
            ));
            if problems.is_empty() {
                Ok(Finished::Makeup(parsed))
            } else {
                Err(problems)
            }
        }
        (false, false) if judging.round == Round::First => Err(vec![
            "the finish files neither makeup.json nor returns.json; make up the edition with the make_up tool, or return work with the return_work tool".into(),
        ]),
        (false, false) => Err(vec![
            "makeup.json is missing; file it with the make_up tool".into(),
        ]),
    }
}

/// The directories a finish files new commissions in.
const COMMISSIONS: [&str; 3] = ["assignments", "budget-stories", "briefs"];

/// The problem with commission files beside a makeup, which publishes the
/// edition and commissions nothing, when there are any. `can_return` says
/// whether the finish may return work instead.
pub(crate) fn commissions_beside_makeup(output: &Path, can_return: bool) -> Vec<String> {
    let mut files = Vec::new();
    for directory in COMMISSIONS {
        let Ok(entries) = fs::read_dir(output.join(directory)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                files.push(format!("{directory}/{name}"));
            }
        }
    }
    if files.is_empty() {
        return Vec::new();
    }
    files.sort();
    let them = if files.len() == 1 { "it" } else { "them" };
    let mut problem = format!(
        "a makeup commissions nothing, so {} would be dropped; remove {them}",
        files.join(", "),
    );
    if can_return {
        problem.push_str(&format!(
            ", or return work with the return_work tool to commission {them}"
        ));
    }
    vec![problem]
}

/// What returns are judged against: the day's stories, briefs and
/// assignments.
pub(crate) struct Commissioned<'a> {
    pub stories: &'a [Slug],
    pub briefs: &'a [Slug],
    pub assignments: &'a [Slug],
}

/// The commissions a finish filed beside its returns, by directory.
#[derive(Debug, Default)]
pub(crate) struct NewCommissions {
    pub assignments: Vec<Slug>,
    pub budget_stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
}

/// The new commissions in a finish's output, with every problem in them and
/// in `returns`, judged as the acceptance judges them: a commission must be
/// a prose file with a slug for a name, new today, and in one directory; a
/// return must name work that exists, counting the new commissions.
pub(crate) fn judge_returns(
    output: &Path,
    returns: &Returns,
    day: &Commissioned,
) -> (NewCommissions, Vec<String>) {
    let mut problems = Vec::new();
    let mut new: BTreeMap<Slug, &str> = BTreeMap::new();
    let mut found = Vec::new();
    for directory in COMMISSIONS {
        let slugs = match commissions(output, directory) {
            Ok(slugs) => slugs,
            Err(problem) => {
                problems.push(problem);
                Vec::new()
            }
        };
        for slug in &slugs {
            if day.stories.contains(slug) || day.briefs.contains(slug) {
                problems.push(format!("\"{slug}\" is already commissioned today"));
            }
            if let Some(first) = new.insert(slug.clone(), directory) {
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
    let eligible: Vec<Slug> = day
        .assignments
        .iter()
        .chain(&assignments)
        .cloned()
        .collect();
    let writable: Vec<Slug> = day.stories.iter().chain(&budget_stories).cloned().collect();
    let all_briefs: Vec<Slug> = day.briefs.iter().chain(&briefs).cloned().collect();
    problems.extend(returns.check(&Returnable {
        assignments: &eligible,
        stories: &writable,
        briefs: &all_briefs,
    }));
    (
        NewCommissions {
            assignments,
            budget_stories,
            briefs,
        },
        problems,
    )
}

/// The returns the desk named, with the returns its new commissions imply
/// added, so the desk names only returns of work that already existed.
fn accept_returns(
    output: &Path,
    judging: &Judging,
    returns: &Path,
) -> std::result::Result<Finished, Vec<String>> {
    let bytes =
        fs::read(returns).map_err(|error| vec![format!("returns.json cannot be read: {error}")])?;
    let parsed: Returns = crate::json::parse(&bytes, "returns.json").map_err(|p| vec![p])?;
    let (
        NewCommissions {
            assignments: added,
            budget_stories: written,
            briefs: new_briefs,
        },
        mut problems,
    ) = judge_returns(
        output,
        &parsed,
        &Commissioned {
            stories: &judging.stories,
            briefs: &judging.briefs,
            assignments: &judging.assignments,
        },
    );
    let mut combined = parsed.returns;
    let implied = added
        .iter()
        .map(|slug| (Shift::Report, slug.to_string()))
        .chain(written.iter().map(|slug| (Shift::Write, slug.to_string())))
        .chain(
            new_briefs
                .first()
                .map(|_| (Shift::Write, "briefs".to_string())),
        );
    for (shift, story) in implied {
        if !combined
            .iter()
            .any(|item| item.shift == shift && item.story == story)
        {
            combined.push(Return { shift, story });
        }
    }
    if combined.is_empty() {
        problems.push("returns.json returns nothing and the finish commissions nothing".into());
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Finished::Returns {
        returns: combined,
        assignments: added,
        budget_stories: written,
        briefs: new_briefs,
    })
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
                previous: statistics::previous_statistics(store, &day.date)?,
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
/// `snapshot.md` that is neither a heading nor a source line, since the page
/// prints its own.
fn snapshot_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| {
            let bare = line
                .trim_start_matches(['*', '_', '>', '-', ' '])
                .to_ascii_lowercase();
            !line.is_empty()
                && !line.starts_with('#')
                && !bare.starts_with("source:")
                && !bare.starts_with("sources:")
        })
        .unwrap_or_default()
        .to_string()
}

/// Keeps each held story's or brief's commission, latest reporting, latest
/// article and the held sources behind it in `days/<date>/held/<slug>/` for
/// tomorrow's budget. The sources are the reporting's, or the observer's
/// `budgeted` sources for work written from the budget; `sources.json` lists
/// their descriptors by their paths within the newsroom.
fn hold(
    day: &Day,
    active: &ActiveDay,
    makeup: &Makeup,
    articles: &BTreeMap<Slug, Vec<u8>>,
    budgeted: &[Ref],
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
        let reporting = active.latest_reporting(slug);
        if let Some(reporting) = &reporting {
            files.push(("reporting.md", day.at(&reporting.reporting)));
        }
        for (name, file) in files {
            let bytes = fs::read(&file).context(|| format!("cannot read {}", file.display()))?;
            store.replace(&held.join(name)?, &bytes)?;
        }
        let sources = reporting.map_or_else(|| budgeted.to_vec(), |reporting| reporting.sources);
        store.replace(
            &held.join("sources.json")?,
            &crate::json::to_bytes(&sources),
        )?;
        if let Some(bytes) = articles.get(slug) {
            store.replace(&held.join("article.json")?, bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(name: &str) -> Slug {
        Slug::new(name).unwrap()
    }

    fn judging(dir: &Path, round: Round) -> Judging {
        Judging {
            store: Store::new(dir),
            base_url: "https://gazette.example.org".into(),
            date: "2026-10-16".parse().unwrap(),
            round,
            stories: vec![slug("client-arrives")],
            briefs: vec![slug("cache-rules")],
            assignments: vec![slug("client-arrives")],
        }
    }

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn problems(output: &Path, judging: &Judging) -> Vec<String> {
        match decision(output, judging) {
            Ok(_) => Vec::new(),
            Err(problems) => problems,
        }
    }

    #[test]
    fn a_first_finish_filing_neither_decision_names_both_tools() {
        let dir = tempfile::tempdir().unwrap();
        let problems = problems(dir.path(), &judging(dir.path(), Round::First));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("make_up"), "{problems:?}");
        assert!(problems[0].contains("return_work"), "{problems:?}");
        let problems = super::tests::problems(dir.path(), &judging(dir.path(), Round::Second));
        assert_eq!(
            problems,
            ["makeup.json is missing; file it with the make_up tool"]
        );
    }

    #[test]
    fn a_makeup_beside_commission_files_names_them() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(
            output,
            "makeup.json",
            r#"{"lead":"client-arrives","talker":null,"stories":[],"briefs":["cache-rules"],"held":[]}"#,
        );
        assert!(problems(output, &judging(output, Round::First)).is_empty());
        write(output, "assignments/late-release.md", "Establish it.\n");
        let problems = problems(output, &judging(output, Round::First));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("assignments/late-release.md")
                && problems[0].contains("return_work"),
            "{problems:?}"
        );
    }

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

    #[test]
    fn the_snapshot_line_skips_a_heading() {
        assert_eq!(
            snapshot_line("## Snapshot\n\nNo release yet.\n"),
            "No release yet."
        );
    }
}
