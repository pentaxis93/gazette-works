//! The desk corrects a published story a pending notice names; the corrected
//! page publishes with the day's edition.

use super::{Step, Work, complete, held_sources, render_command};
use crate::article::Article;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::record::Done;
use crate::render;
use crate::roles::Role;
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, first_problem, run_task, task_dir};
use std::fs;

const FILING: Filing = Filing {
    write: "article.json, notice.md",
    tools: &[],
};

pub fn run(day: &mut Day, notice: &str) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let pending = corrections::pending(&store)?
        .into_iter()
        .find(|(id, _)| id == notice)
        .map(|(_, pending)| pending)
        .ok_or_else(|| Error::new(format!("correction {notice} is not pending")))?;
    let version = Coverage::load(&store)?
        .current(&pending.story_id)
        .cloned()
        .ok_or_else(|| {
            Error::new(format!(
                "correction {notice} names {}, which has no delivered version",
                pending.story_id
            ))
        })?;
    let bytes = fs::read(day.at(&version.article))
        .context(|| "cannot read the published article".to_string())?;
    let (_, uncertainty) = Article::parse_retained(&bytes).map_err(Error::new)?;
    let task = format!("correction-{notice}");
    let output = day
        .at(&task_dir(&day.date, &task)?)
        .join("attempt-1/output");
    let story = pending.story_id.clone();
    let mut inputs = Inputs::default()
        .path("correction notice", &day.at(&pending.notice))
        .path("published article", &day.at(&version.article))
        .text(
            "held source descriptors",
            held_sources(day, &version.sources),
        );
    if let Some(text) = uncertainty {
        inputs = inputs.text("earlier uncertainty", text);
    }
    inputs = inputs.text("render command", render_command(day, &story, &output));
    let base_url = day.config.public_base_url.clone();
    let accepted = story.clone();
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &FILING,
        None,
        first_problem(|output| {
            let notice = handover::prose(&output.join("notice.md"), "notice.md")?;
            let article = fs::read(output.join("article.json"))
                .map_err(|error| format!("article.json cannot be read: {error}"))?;
            Article::parse(&article)?;
            render::render_to_directory(
                &store,
                &output.join("article.json"),
                &accepted,
                &output.join("preview"),
                &base_url,
                Some(&notice),
            )?;
            Ok(notice)
        }),
    )?;
    let (output, public_notice) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let bytes = fs::read(output.join("article.json"))
        .context(|| "cannot read the corrected article".to_string())?;
    let sources = Article::parse(&bytes)
        .map_err(Error::new)?
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect::<Result<Vec<_>>>()?;
    complete(
        day,
        &Work::Correct(notice.to_string()),
        Done::Correct {
            article: day.reference(&output.join("article.json"))?,
            sources,
            notice: public_notice.trim().to_string(),
        },
    )
}
