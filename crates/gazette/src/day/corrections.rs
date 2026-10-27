//! The desk corrects a published story a pending notice names; the corrected
//! page publishes with the day's edition. A correction that fails after its
//! repair leaves the day running and its notice pending for the next day.

use super::{Step, Work, complete, held_sources};
use crate::article::Article;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::filing::Problem;
use crate::handover;
use crate::record::{Done, correction_task};
use crate::render;
use crate::roles::Role;
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task};
use crate::tools::ShiftKind;
use std::fs;

const FILING: Filing = Filing {
    write: "notice.md",
    tools: &["file_article"],
    shapes: &[],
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
    let task = correction_task(notice);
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
    let held = corrections::held_findings(notice)?;
    if store.exists(&held)? {
        inputs = inputs.path("earlier findings", &day.at(&held));
    }
    let base_url = day.config.public_base_url.clone();
    let accepted = story.clone();
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Correct,
            story: Some(story.clone()),
        }),
        |output| {
            let mut problems = Vec::new();
            let notice = match handover::prose(&output.join("notice.md"), "notice.md") {
                Ok(notice) => Some(notice),
                Err(problem) => {
                    problems.push(problem);
                    None
                }
            };
            let article = match fs::read(output.join("article.json")) {
                Ok(bytes) => Article::parse(&bytes).map(Some).unwrap_or_else(|problem| {
                    problems.push(problem);
                    None
                }),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    problems
                        .push("article.json is missing; file it with the file_article tool".into());
                    None
                }
                Err(error) => {
                    problems.push(format!("article.json cannot be read: {error}"));
                    None
                }
            };
            if let Some(article) = &article {
                problems.extend(
                    super::finishing::pointer_problems(&store, accepted.as_str(), article)
                        .into_iter()
                        .map(|problem| {
                            let cause = problem
                                .strip_suffix("; hold the story or return it to reporting")
                                .unwrap_or(&problem);
                            format!("{cause}; cite a source that resolves")
                        }),
                );
            }
            if let (Some(notice), Some(_)) = (&notice, &article)
                && let Err(problem) = render::render_to_directory(
                    &store,
                    &output.join("article.json"),
                    &accepted,
                    &output.join("preview"),
                    &base_url,
                    Some(notice),
                )
            {
                problems.push(problem);
            }
            match notice {
                Some(notice) if problems.is_empty() => Ok(notice),
                _ => Err(problems.into_iter().map(Problem::other).collect()),
            }
        },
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
