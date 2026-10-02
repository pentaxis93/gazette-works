use super::{Step, Work, held_sources, hold};
use crate::article::Article;
use crate::corrections;
use crate::coverage::{Coverage, VersionKind};
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::{Done, Stage};
use crate::render;
use crate::roles::TaskKind;
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use time::OffsetDateTime;

/// Hands the oldest pending notice to the editor, or moves on to observation.
pub fn run(day: &mut Day) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let Some((id, pending)) = corrections::pending(&store)?.into_iter().next() else {
        return Ok(Step::Next(Stage::Observing {}));
    };
    let version = Coverage::load(&store)?
        .current(&pending.story_id)
        .cloned()
        .ok_or_else(|| {
            Error::new(format!(
                "correction {id} names {}, which has no delivered version",
                pending.story_id
            ))
        })?;
    let inputs = Inputs::default()
        .path("correction notice", &day.at(&pending.notice))
        .path("published article", &day.at(&version.article))
        .text(
            "held source descriptors",
            held_sources(day, &version.sources),
        );
    let task = format!("{}-{id}", TaskKind::EditorCorrection.name());
    let story = pending.story_id.clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorCorrection, &task, &inputs, |output| {
        let notice = handover::prose(&output.join("notice.md"), "notice.md")?;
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
    let (output, notice) = match handed {
        Handed::Failed(problem) => return Ok(hold(None, problem)),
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
        &candidate::correction_name(&id, &day.newsroom.active()?.id),
        story,
        VersionKind::Correction,
        &bytes,
        sources,
        Some(notice.trim().to_string()),
    )?;
    Ok(Step::Done(
        Work::Correct(id.clone()),
        Done::Correct {
            candidate: candidate::sealed(&store, &selection)?,
        },
        Stage::CorrectionDelivery {
            correction: id,
            selection,
        },
    ))
}

/// Delivers the corrected page and resolves its notice.
pub fn deliver(day: &mut Day, correction: &str, selection: &Ref) -> Result<Step> {
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        selection,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), selection, &receipted)?;
            corrections::resolve(day.newsroom.store(), correction, &receipted)?;
            Ok(Step::Next(Stage::Corrections {}))
        }
        other => {
            eprintln!("gazette: {}", other.describe());
            Ok(Step::Stop(1))
        }
    }
}
