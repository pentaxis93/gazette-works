use super::{Step, Work, hold};
use crate::error::Result;
use crate::handover::{self, MeetingDecision};
use crate::ids::StoryId;
use crate::record::{Assigned, Done, MeetingOutcome, Observed, Outcome, Pitches, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(
    day: &mut Day,
    observed: Observed,
    round: Round,
    pitches: Pitches,
    first_note: Option<Ref>,
) -> Result<Step> {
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
    if let (Round::Second, Some(note)) = (round, &first_note) {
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
        Handed::Failed(problem) => return Ok(hold(Some(observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let meeting = day.reference(&output.join("meeting.md"))?;
    let (outcome, next) = match decision {
        MeetingDecision::Assign { pitch } => {
            let assignment = pitches.output.join(&format!("pitches/{pitch}"))?;
            (
                MeetingOutcome::Assign {
                    pitch: assignment.clone(),
                },
                Stage::Reporting {
                    assigned: Assigned {
                        observed,
                        meeting: meeting.clone(),
                        assignment,
                        story: StoryId::from(&day.newsroom.active()?.id),
                        held_sources: Vec::new(),
                    },
                    round: Round::First,
                    send_back: None,
                },
            )
        }
        MeetingDecision::SendBack {} => (
            MeetingOutcome::SendBack {},
            Stage::Pitching {
                observed,
                round: Round::Second,
                challenge: Some(meeting.clone()),
            },
        ),
        MeetingDecision::Hold {} => (
            MeetingOutcome::Hold {},
            Stage::Review {
                outcome: Outcome::Hold,
                observed: Some(observed),
                failure: None,
            },
        ),
    };
    Ok(Step::Done(
        Work::Meet(round),
        Done::Meet {
            meeting,
            decision: outcome,
        },
        next,
    ))
}
