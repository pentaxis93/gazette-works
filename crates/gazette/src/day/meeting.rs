use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::handover::{self, MeetingDecision};
use crate::record::{Done, MeetingOutcome};
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Meet(round);
    let cycle = day.newsroom.active()?.clone();
    let observed = need(cycle.observed(), &work, "the observation")?;
    let pitches = need(cycle.pitches(round), &work, "the pitches")?;
    let root = day.root();
    let output = day.at(&pitches.output);
    let mut inputs = Inputs::default()
        .path("pitches", &output.join("pitches"))
        .path("recommendation", &output.join("recommendation.md"))
        .path("pitch reporting", &output)
        .path("observation", &day.at(&observed.baseline))
        .path("observation comparison", &day.at(&observed.comparison))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"));
    if round == Round::Second {
        let (note, _) = need(cycle.meeting(Round::First), &work, "the first meeting")?;
        inputs = inputs.path("first meeting note", &day.at(note));
    }
    let task = TaskKind::EditorMeeting.round(round);
    let files = pitches.files.clone();
    let handed = run_task(day, TaskKind::EditorMeeting, &task, &inputs, |output| {
        handover::prose(&output.join("meeting.md"), "meeting.md")?;
        let bytes = fs::read(output.join("decision.json"))
            .map_err(|_| "decision.json is missing".to_string())?;
        MeetingDecision::parse(&bytes, &files, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let meeting = day.reference(&output.join("meeting.md"))?;
    let decision = match decision {
        MeetingDecision::Assign { pitch } => MeetingOutcome::Assign {
            pitch: pitches.output.join(&format!("pitches/{pitch}"))?,
        },
        MeetingDecision::SendBack {} => MeetingOutcome::SendBack {},
        MeetingDecision::Hold {} => MeetingOutcome::Hold {},
    };
    complete(day, &work, Done::Meet { meeting, decision })
}
