use super::{Step, Work, complete, held_sources, need, render_command};
use crate::article::Article;
use crate::coverage::VersionKind;
use crate::error::{Context, Error, Result};
use crate::handover::{self, FinishDecision};
use crate::ids::StoryId;
use crate::publish::candidate;
use crate::record::{Done, FinishOutcome};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Finish(round);
    let cycle = day.newsroom.active()?.clone();
    let assignment = need(cycle.assignment(), &work, "the assignment")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let written = need(cycle.written(round), &work, "the draft")?;
    let findings = need(cycle.findings(round), &work, "the standards findings")?;
    let story = StoryId::from(&cycle.id);
    let root = day.root();
    let task = TaskKind::EditorFinish.round(round);
    let output = root
        .join("work")
        .join(cycle.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assignment.pitch))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .path("writer article", &day.at(&written.article))
        .path("writer page", &day.at(&written.page))
        .text(
            "held source descriptors",
            held_sources(day, &reporting.held_sources),
        )
        .path("standards findings", &day.at(findings))
        .path("meeting account", &day.at(&assignment.meeting))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .text("render command", render_command(day, &story, &output));
    if let Some(note) = &written.note {
        inputs = inputs.path("writer's note", &day.at(note));
    }
    if round == Round::Second {
        let (note, _) = need(cycle.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let accepted_story = story.clone();
    let handed = run_task(day, TaskKind::EditorFinish, &task, &inputs, |output| {
        handover::prose(&output.join("finish.md"), "finish.md")?;
        let article = fs::read(output.join("article.json"))
            .map_err(|error| format!("article.json cannot be read: {error}"))?;
        Article::parse(&article)?;
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &accepted_story,
            &output.join("preview"),
            &base_url,
            None,
        )?;
        let bytes = fs::read(output.join("decision.json"))
            .map_err(|_| "decision.json is missing".to_string())?;
        FinishDecision::parse(&bytes, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let note = day.reference(&output.join("finish.md"))?;
    let decision = match decision {
        FinishDecision::Approve {} => {
            let bytes = fs::read(output.join("article.json"))
                .context(|| "cannot read the approved article".to_string())?;
            let article = Article::parse(&bytes).map_err(Error::new)?;
            let sources = article
                .citations()
                .into_iter()
                .map(Ref::new)
                .collect::<Result<Vec<_>>>()?;
            let selection = candidate::record(
                &store,
                &candidate::story_name(&cycle.id),
                story,
                VersionKind::Article,
                &bytes,
                sources,
                None,
            )?;
            FinishOutcome::Approve {
                candidate: candidate::sealed(&store, &selection)?,
            }
        }
        FinishDecision::Spike {} => FinishOutcome::Spike {},
        FinishDecision::SendBack { target } => FinishOutcome::SendBack {
            target,
            article: day.reference(&output.join("article.json"))?,
            page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        },
    };
    complete(day, &work, Done::Finish { note, decision })
}
