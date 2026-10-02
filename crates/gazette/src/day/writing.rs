use super::{Step, Work, held_sources, hold, render_command};
use crate::error::Result;
use crate::handover;
use crate::record::{Done, Reported, SendBack, Stage, Written};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(
    day: &mut Day,
    reported: Reported,
    round: Round,
    send_back: Option<SendBack>,
) -> Result<Step> {
    let story = reported.assigned.story.clone();
    let root = day.root();
    let task = TaskKind::Writer.round(round);
    let output = root
        .join("work")
        .join(day.newsroom.active()?.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&reported.assigned.assignment))
        .path("meeting account", &day.at(&reported.assigned.meeting))
        .path("delivered coverage", &root.join("coverage.json"))
        .path(
            "reporting",
            &day.at(&reported.reporting).join("reporting.md"),
        )
        .text(
            "held source descriptors",
            held_sources(day, &reported.assigned.held_sources),
        )
        .text("render command", render_command(day, &story, &output));
    if let Some(send_back) = &send_back {
        inputs = inputs
            .path("editor's finishing send-back", &day.at(&send_back.note))
            .path("current article", &day.at(&send_back.article))
            .path("current page", &day.at(&send_back.page));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::Writer, &task, &inputs, |output| {
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &story,
            &output.join("preview"),
            &base_url,
            None,
        )?;
        let note = output.join("note.md");
        if fs::symlink_metadata(&note).is_err() {
            return Ok(false);
        }
        handover::prose(&note, "note.md").map(|_| true)
    })?;
    let (output, has_note) = match handed {
        Handed::Failed(problem) => return Ok(hold(Some(reported.assigned.observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let written = Written {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        note: if has_note {
            Some(day.reference(&output.join("note.md"))?)
        } else {
            None
        },
        reported,
    };
    Ok(Step::Done(
        Work::Write(round),
        Done::Write {
            article: written.article.clone(),
            page: written.page.clone(),
            note: written.note.clone(),
        },
        Stage::Standards {
            written,
            round,
            first_note: send_back.map(|send_back| send_back.note),
        },
    ))
}
