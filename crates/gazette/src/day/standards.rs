//! Standards' shift: the facts of the whole edition, read from an index the
//! runtime writes of every story, brief, snapshot and corrected page.

use super::{
    Step, Work, commission, complete, current_brief, current_story, day_dir, held_sources, need,
};
use crate::article::Article;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::record::{ActiveDay, Done};
use crate::roles::{Role, Round};
use crate::statistics::DAY_SERIES;
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, first_problem, run_task_prepared, task_dir};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

const FILING: Filing = Filing {
    write: "findings.md",
    tools: &[],
};

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Check(round);
    let active = day.newsroom.active()?.clone();
    let task = format!("standards-{}", round.number());
    let index = day.at(&task_dir(&day.date, &task)?.join("edition.json")?);
    let mut inputs = Inputs::default().path("edition", &index);
    if round == Round::Second {
        let first = need(active.findings(Round::First), &work, "the first findings")?;
        inputs = inputs.path("first findings", &day.at(first));
    }
    inputs = inputs.path("held evidence", &day.root().join("evidence"));
    let handed = run_task_prepared(
        day,
        Role::Standards,
        &task,
        &inputs,
        &FILING,
        None,
        |day| write_index(day, &active, &task, round),
        first_problem(|output| {
            handover::prose(&output.join("findings.md"), "findings.md").map(|_| ())
        }),
    )?;
    match handed {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted { output, .. } => {
            let findings = day.reference(&output.join("findings.md"))?;
            complete(day, &work, Done::Check { findings })
        }
    }
}

fn path(path: &Path) -> Value {
    Value::String(path.display().to_string())
}

fn paths(day: &Day, sources: &[Ref]) -> Value {
    serde_json::from_str(&held_sources(day, sources)).expect("a list of paths")
}

/// Writes `days/<date>/tasks/standards-<n>/edition.json` and the top of each
/// story's page beside it, before an attempt of the shift is launched.
fn write_index(day: &Day, active: &ActiveDay, task: &str, round: Round) -> Result<()> {
    let work = Work::Check(round);
    let store = day.newsroom.store();
    let directory = task_dir(&day.date, task)?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let mut stories = Map::new();
    let mut changed = Vec::new();
    for slug in active.stories() {
        let Some((article, page)) = current_story(day, active, &slug) else {
            continue;
        };
        if active.written(&slug, round).is_some() {
            changed.push(Value::String(slug.to_string()));
        }
        let bytes = fs::read(&article).context(|| format!("cannot read the article of {slug}"))?;
        let parsed = Article::parse(&bytes).map_err(Error::new)?;
        let top = directory.join(&format!("stories/{slug}/top.md"))?;
        store.replace(&top, parsed.top().as_bytes())?;
        let reporting = active.latest_reporting(&slug);
        let sources = reporting
            .as_ref()
            .map_or(&observed.sources, |reporting| &reporting.sources);
        let commissioned = commission(day, active, &slug);
        let file = |label: &str| match &commissioned {
            Some((kind, file)) if *kind == label => path(file),
            _ => Value::Null,
        };
        stories.insert(
            slug.to_string(),
            json!({
                "top": path(&day.at(&top)),
                "article": path(&article),
                "page": path(&page),
                "reporting": reporting.as_ref().map_or(Value::Null, |reporting| path(&day.at(&reporting.reporting))),
                "assignment": file("assignment"),
                "budget_story": file("budget story"),
                "sources": paths(day, sources),
            }),
        );
    }
    let mut briefs = Map::new();
    for slug in active.briefs() {
        let Some(article) = current_brief(day, active, &slug) else {
            continue;
        };
        let brief = commission(day, active, &slug).map_or(Value::Null, |(_, file)| path(&file));
        briefs.insert(
            slug.to_string(),
            json!({
                "article": path(&article),
                "brief": brief,
                "sources": paths(day, &observed.sources),
            }),
        );
    }
    if active.briefs_written(round).is_some() {
        changed.push(Value::String("briefs".into()));
    }
    let mut corrected = Map::new();
    let coverage = Coverage::load(store)?;
    for (notice, article, _, _) in active.corrections() {
        let queued = corrections::queued(store, notice)?;
        let published = coverage
            .current(&queued.story_id)
            .ok_or_else(|| Error::new(format!("{} has no delivered version", queued.story_id)))?;
        let article = day.at(article);
        let notice_file = article
            .parent()
            .map(|output| output.join("notice.md"))
            .unwrap_or_default();
        corrected.insert(
            notice.to_string(),
            json!({
                "article": path(&article),
                "notice": path(&notice_file),
                "published": path(&day.at(&published.article)),
            }),
        );
    }
    let series = day_dir(&day.date)?.join(DAY_SERIES)?;
    let index = json!({
        "date": day.date,
        "stories": stories,
        "briefs": briefs,
        "snapshot": path(&day.at(&observed.output).join("snapshot.md")),
        "statistics": if store.exists(&series)? { path(&day.at(&series)) } else { Value::Null },
        "corrections": corrected,
        "changed": changed,
    });
    store.replace_json(&directory.join("edition.json")?, &index)
}
