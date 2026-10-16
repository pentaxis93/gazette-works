//! The writer's shifts: one article per story, and the day's briefs.

use super::{
    Step, Work, commission, complete, current_brief, current_story, held_sources, need, notebook,
    render_command,
};
use crate::article::Article;
use crate::error::Result;
use crate::ids::{Slug, StoryId};
use crate::record::Done;
use crate::render;
use crate::roles::{Role, Round};
use crate::store::Store;
use crate::tasks::{Day, Filing, Handed, Inputs, first_problem, run_task, task_dir};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const STORY: Filing = Filing {
    write: "article.json",
    tools: &[],
};

const BRIEFS: Filing = Filing {
    write: "briefs/<slug>/article.json",
    tools: &[],
};

pub fn run(day: &mut Day, slug: &Slug, round: Round) -> Result<Step> {
    let work = Work::Write {
        story: slug.clone(),
        round,
    };
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let (label, commissioned) = need(commission(day, &active, slug), &work, "the commission")?;
    let story = StoryId::of(&day.date, slug);
    let task = format!("writer-{slug}-{}", round.number());
    let output = day
        .at(&task_dir(&day.date, &task)?)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path(label, &commissioned);
    let sources = match active.latest_reporting(slug) {
        Some(reporting) => {
            inputs = inputs.path("reporting", &day.at(&reporting.reporting));
            reporting.sources
        }
        None => {
            inputs = inputs.path("budget", &day.at(&observed.output).join("budget.md"));
            if notebook(day).is_file() {
                inputs = inputs.path("notebook", &notebook(day));
            }
            observed.sources
        }
    };
    inputs = inputs
        .text("held source descriptors", held_sources(day, &sources))
        .text("render command", render_command(day, &story, &output));
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("desk's note", &day.at(note));
        if let Some((article, page)) = current_story(day, &active, slug) {
            inputs = inputs
                .path("current article", &article)
                .path("current page", &page);
        }
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let accepted = story.clone();
    let handed = run_task(
        day,
        Role::Writer,
        &task,
        &inputs,
        &STORY,
        None,
        first_problem(|output| render_article(&store, output, &accepted, &base_url)),
    )?;
    let output = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, .. } => output,
    };
    let done = Done::Write {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
    };
    complete(day, &work, done)
}

/// `article.json` in `directory` parses and renders into `preview/` beside it.
pub(crate) fn render_article(
    store: &Store,
    directory: &Path,
    story: &StoryId,
    base_url: &str,
) -> std::result::Result<(), String> {
    let bytes = fs::read(directory.join("article.json"))
        .map_err(|error| format!("article.json cannot be read: {error}"))?;
    Article::parse(&bytes)?;
    render::render_to_directory(
        store,
        &directory.join("article.json"),
        story,
        &directory.join("preview"),
        base_url,
        None,
    )?;
    Ok(())
}

/// The article at `path` parses, and renders in memory with every citation
/// and figure it names.
pub(crate) fn check_brief(
    store: &Store,
    path: &Path,
    label: &str,
    story: &StoryId,
    base_url: &str,
) -> std::result::Result<(), String> {
    let bytes = fs::read(path).map_err(|error| format!("{label} cannot be read: {error}"))?;
    let article = Article::parse(&bytes).map_err(|problem| format!("{label}: {problem}"))?;
    render::render(store, &article, story, base_url, None, None)
        .map_err(|problem| format!("{label}: {problem}"))?;
    Ok(())
}

pub fn run_briefs(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::WriteBriefs(round);
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let briefs = active.briefs();
    let mut inputs = Inputs::default()
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("budget", &day.at(&observed.output).join("budget.md"))
        .text(
            "held source descriptors",
            held_sources(day, &observed.sources),
        );
    for slug in &briefs {
        let (_, commissioned) = need(commission(day, &active, slug), &work, "the brief")?;
        inputs = inputs.path(&format!("brief ({slug})"), &commissioned);
    }
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("desk's note", &day.at(note));
        for slug in &briefs {
            if let Some(current) = current_brief(day, &active, slug) {
                inputs = inputs.path(&format!("current brief ({slug})"), &current);
            }
        }
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let date = day.date;
    let task = format!("writer-briefs-{}", round.number());
    let accepted = briefs.clone();
    let handed = run_task(
        day,
        Role::Writer,
        &task,
        &inputs,
        &BRIEFS,
        None,
        first_problem(|output| {
            for slug in &accepted {
                let label = format!("briefs/{slug}/article.json");
                check_brief(
                    &store,
                    &output.join(&label),
                    &label,
                    &StoryId::of(&date, slug),
                    &base_url,
                )?;
            }
            Ok(())
        }),
    )?;
    let output = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, .. } => output,
    };
    let mut articles = BTreeMap::new();
    for slug in &briefs {
        let path = output
            .join("briefs")
            .join(slug.as_str())
            .join("article.json");
        articles.insert(slug.clone(), day.reference(&path)?);
    }
    complete(day, &work, Done::WriteBriefs { articles })
}
