use super::{Step, Work, complete, held_sources, need, render_command};
use crate::article::Article;
use crate::error::Result;
use crate::handover;
use crate::ids::StoryId;
use crate::record::Done;
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Write(round);
    let cycle = day.newsroom.active()?.clone();
    let assignment = need(cycle.assignment(), &work, "the assignment")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let story = StoryId::from(&cycle.id);
    let root = day.root();
    let task = TaskKind::Writer.round(round);
    let output = root
        .join("work")
        .join(cycle.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assignment.pitch))
        .path("meeting account", &day.at(&assignment.meeting))
        .path("delivered coverage", &root.join("coverage.json"))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .text(
            "held source descriptors",
            held_sources(day, &reporting.held_sources),
        )
        .text("render command", render_command(day, &story, &output));
    if round == Round::Second {
        let send_back = need(cycle.send_back(), &work, "the first finish's send-back")?;
        inputs = inputs
            .path("editor's finishing send-back", &day.at(&send_back.note))
            .path("current article", &day.at(&send_back.article))
            .path("current page", &day.at(&send_back.page));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::Writer, &task, &inputs, |output| {
        let article = fs::read(output.join("article.json"))
            .map_err(|error| format!("article.json cannot be read: {error}"))?;
        Article::parse(&article)?;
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
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let done = Done::Write {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        note: if has_note {
            Some(day.reference(&output.join("note.md"))?)
        } else {
            None
        },
    };
    complete(day, &work, done)
}
