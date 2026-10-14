use super::{Step, Work, complete, held_sources, need};
use crate::article::Article;
use crate::corrections;
use crate::coverage::{Coverage, VersionKind};
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::render;
use crate::roles::TaskKind;
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use time::OffsetDateTime;

/// Hands a pending notice to the editor and seals the corrected article.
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
    let task = format!("{}-{notice}", TaskKind::EditorCorrection.name());
    let story = pending.story_id.clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorCorrection, &task, &inputs, |output| {
        let notice = handover::prose(&output.join("notice.md"), "notice.md")?;
        let article = fs::read(output.join("article.json"))
            .map_err(|error| format!("article.json cannot be read: {error}"))?;
        Article::parse(&article)?;
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &story,
            &output.join("preview"),
            &base_url,
            Some(&notice),
        )?;
        Ok(notice)
    })?;
    let (output, public_notice) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let bytes = fs::read(output.join("article.json"))
        .context(|| "cannot read the corrected article".to_string())?;
    let article = Article::parse(&bytes).map_err(Error::new)?;
    let sources = article
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect::<Result<Vec<_>>>()?;
    let selection = candidate::record(
        &store,
        &candidate::correction_name(notice, &day.newsroom.active()?.id),
        story,
        VersionKind::Correction,
        &bytes,
        sources,
        Some(public_notice.trim().to_string()),
    )?;
    let candidate = candidate::sealed(&store, &selection)?;
    complete(
        day,
        &Work::Correct(notice.to_string()),
        Done::Correct { candidate },
    )
}

/// Delivers the corrected page and resolves its notice.
pub fn deliver(day: &mut Day, notice: &str) -> Result<Step> {
    let work = Work::DeliverCorrection(notice.to_string());
    let sealed = need(
        day.newsroom.active()?.corrected(notice).cloned(),
        &work,
        "the corrected article",
    )?;
    candidate::verify(day.newsroom.store(), &sealed)?;
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), &sealed.reference, &receipted)?;
            corrections::resolve(day.newsroom.store(), notice, &receipted)?;
            Ok(Step::Completed)
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
