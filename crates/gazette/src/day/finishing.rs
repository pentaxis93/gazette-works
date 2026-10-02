use super::{Step, Work, held_sources, hold, render_command};
use crate::article::Article;
use crate::coverage::VersionKind;
use crate::error::{Context, Error, Result};
use crate::handover::{self, FinishDecision, SendBackTarget};
use crate::publish::candidate;
use crate::record::{Checked, Done, FinishOutcome, Outcome, SendBack, Stage};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, checked: Checked, round: Round, first_note: Option<Ref>) -> Result<Step> {
    let root = day.root();
    let written = &checked.written;
    let assigned = &written.reported.assigned;
    let story = assigned.story.clone();
    let task = TaskKind::EditorFinish.round(round);
    let output = root
        .join("work")
        .join(day.newsroom.active()?.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assigned.assignment))
        .path(
            "reporting",
            &day.at(&written.reported.reporting).join("reporting.md"),
        )
        .path("writer article", &day.at(&written.article))
        .path("writer page", &day.at(&written.page))
        .text(
            "held source descriptors",
            held_sources(day, &assigned.held_sources),
        )
        .path("standards findings", &day.at(&checked.findings))
        .path("meeting account", &day.at(&assigned.meeting))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .text("render command", render_command(day, &story, &output));
    if let Some(note) = &written.note {
        inputs = inputs.path("writer's note", &day.at(note));
    }
    if let Some(note) = &first_note {
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorFinish, &task, &inputs, |output| {
        handover::prose(&output.join("finish.md"), "finish.md")?;
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &story,
            &output.join("preview"),
            &base_url,
            None,
        )?;
        let bytes = fs::read(output.join("decision.json"))
            .map_err(|_| "decision.json is missing".to_string())?;
        FinishDecision::parse(&bytes, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(problem) => {
            return Ok(hold(
                Some(checked.written.reported.assigned.observed),
                problem,
            ));
        }
        Handed::Accepted { output, value } => (output, value),
    };
    let finish = day.reference(&output.join("finish.md"))?;
    let (outcome, next) = match decision {
        FinishDecision::Approve {} => {
            let bytes = fs::read(output.join("article.json"))
                .context(|| "cannot read the approved article".to_string())?;
            let article = Article::parse(&bytes).map_err(Error::new)?;
            let sources = article
                .citations()
                .into_iter()
                .map(Ref::new)
                .collect::<Result<Vec<_>>>()?;
            let name = candidate::story_name(&day.newsroom.active()?.id);
            let selection = candidate::record(
                day.newsroom.store(),
                &name,
                story,
                VersionKind::Article,
                &bytes,
                sources,
                None,
            )?;
            (
                FinishOutcome::Approve {
                    candidate: candidate::sealed(day.newsroom.store(), &selection)?,
                },
                Stage::Delivering {
                    checked,
                    finish: finish.clone(),
                    selection,
                },
            )
        }
        FinishDecision::Spike {} => (
            FinishOutcome::Spike {},
            Stage::Review {
                outcome: Outcome::Spike,
                observed: Some(checked.written.reported.assigned.observed),
                failure: None,
            },
        ),
        FinishDecision::SendBack { target } => {
            let send_back = SendBack {
                note: finish.clone(),
                article: day.reference(&output.join("article.json"))?,
                page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
            };
            let outcome = FinishOutcome::SendBack {
                target,
                article: send_back.article.clone(),
                page: send_back.page.clone(),
            };
            let next = match target {
                SendBackTarget::Reporter => Stage::Reporting {
                    assigned: checked.written.reported.assigned,
                    round: Round::Second,
                    send_back: Some(send_back),
                },
                SendBackTarget::Writer => Stage::Writing {
                    reported: checked.written.reported,
                    round: Round::Second,
                    send_back: Some(send_back),
                },
            };
            (outcome, next)
        }
    };
    Ok(Step::Done(
        Work::Finish(round),
        Done::Finish {
            note: finish,
            decision: outcome,
        },
        next,
    ))
}
