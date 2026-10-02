//! The newsroom record. An active cycle stores what each completed piece of
//! work produced, under the work's name; the work that is eligible next is
//! derived from those outcomes.

use crate::handover::SendBackTarget;
use crate::ids::CycleId;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub cycle: Option<ActiveCycle>,
    /// The unresolved or last delivery action.
    pub publication: Option<Delivery>,
    /// The receipt of the latest verified delivery.
    pub last_receipt: Option<Ref>,
}

impl Record {
    pub fn unresolved_delivery(&self) -> Option<&Delivery> {
        self.publication
            .as_ref()
            .filter(|delivery| delivery.status != DeliveryStatus::Delivered)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveCycle {
    pub id: CycleId,
    pub invocation: Option<Invocation>,
    /// Each settled task's accepted output or failure.
    pub tasks: BTreeMap<String, TaskResult>,
    /// What each completed piece of work produced, keyed by the work's name.
    pub done: BTreeMap<String, Done>,
}

impl ActiveCycle {
    pub fn new(id: CycleId) -> Self {
        Self {
            id,
            invocation: None,
            tasks: BTreeMap::new(),
            done: BTreeMap::new(),
        }
    }

    fn outcome(&self, name: &str, round: Round) -> Option<&Done> {
        self.done.get(&format!("{name}-{}", round.number()))
    }

    /// The baseline and its comparison, once the cycle has observed.
    pub fn observed(&self) -> Option<Observed> {
        match self.done.get("observe")? {
            Done::Observe {
                baseline,
                comparison,
            } => Some(Observed {
                baseline: baseline.clone(),
                comparison: comparison.clone(),
            }),
            _ => None,
        }
    }

    /// A round's pitch output and the pitch files in it.
    pub fn pitches(&self, round: Round) -> Option<Pitches> {
        match self.outcome("pitch", round)? {
            Done::Pitch { output, files } => Some(Pitches {
                output: output.clone(),
                files: files.clone(),
            }),
            _ => None,
        }
    }

    /// A round's meeting account and what the meeting decided.
    pub fn meeting(&self, round: Round) -> Option<(&Ref, &MeetingOutcome)> {
        match self.outcome("meet", round)? {
            Done::Meet { meeting, decision } => Some((meeting, decision)),
            _ => None,
        }
    }

    /// The meeting that assigned the story, and the pitch it assigned.
    pub fn assignment(&self) -> Option<Assignment> {
        [Round::First, Round::Second]
            .into_iter()
            .find_map(|round| match self.meeting(round)? {
                (meeting, MeetingOutcome::Assign { pitch }) => Some(Assignment {
                    meeting: meeting.clone(),
                    pitch: pitch.clone(),
                }),
                _ => None,
            })
    }

    /// A round's reporting and every source descriptor held up to it.
    pub fn reporting(&self, round: Round) -> Option<Reporting> {
        match self.outcome("report", round)? {
            Done::Report {
                reporting,
                held_sources,
            } => Some(Reporting {
                reporting: reporting.clone(),
                held_sources: held_sources.clone(),
            }),
            _ => None,
        }
    }

    /// The latest recorded reporting.
    pub fn latest_reporting(&self) -> Option<Reporting> {
        self.reporting(Round::Second)
            .or_else(|| self.reporting(Round::First))
    }

    /// A round's article, page and writer's note.
    pub fn written(&self, round: Round) -> Option<Written> {
        match self.outcome("write", round)? {
            Done::Write {
                article,
                page,
                note,
            } => Some(Written {
                article: article.clone(),
                page: page.clone(),
                note: note.clone(),
            }),
            _ => None,
        }
    }

    /// A round's standards findings.
    pub fn findings(&self, round: Round) -> Option<&Ref> {
        match self.outcome("check", round)? {
            Done::Check { findings } => Some(findings),
            _ => None,
        }
    }

    /// A round's finishing note and what the finish decided.
    pub fn finish(&self, round: Round) -> Option<(&Ref, &FinishOutcome)> {
        match self.outcome("finish", round)? {
            Done::Finish { note, decision } => Some((note, decision)),
            _ => None,
        }
    }

    /// The first finish's send-back: its note and the article and page it
    /// sent back.
    pub fn send_back(&self) -> Option<SendBack> {
        match self.finish(Round::First)? {
            (note, FinishOutcome::SendBack { article, page, .. }) => Some(SendBack {
                note: note.clone(),
                article: article.clone(),
                page: page.clone(),
            }),
            _ => None,
        }
    }

    /// The candidate sealed by the finish that approved the story.
    pub fn approved(&self) -> Option<&Sealed> {
        [Round::First, Round::Second]
            .into_iter()
            .find_map(|round| match self.finish(round)? {
                (_, FinishOutcome::Approve { candidate }) => Some(candidate),
                _ => None,
            })
    }

    /// The candidate sealed by the correction of a notice.
    pub fn corrected(&self, notice: &str) -> Option<&Sealed> {
        match self.done.get(&format!("correct-{notice}"))? {
            Done::Correct { candidate } => Some(candidate),
            _ => None,
        }
    }

    /// The problem of the hand-over that failed after its repair, when one
    /// other than the reader's editor's did.
    pub fn failure(&self) -> Option<&str> {
        self.tasks.iter().find_map(|(task, result)| match result {
            TaskResult::Failed { problem, .. } if task != TaskKind::ReadersEditor.name() => {
                Some(problem.as_str())
            }
            _ => None,
        })
    }
}

/// What a completed piece of work produced. It is recorded once the work's
/// hand-over was accepted and its effects were applied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "work", rename_all = "snake_case", deny_unknown_fields)]
pub enum Done {
    /// `correct-<notice>`: the delivery candidate for the corrected article.
    Correct { candidate: Sealed },
    /// `observe`: the baseline and its comparison.
    Observe { baseline: Ref, comparison: Ref },
    /// `pitch-1`, `pitch-2`: the pitch output and the pitch files in it.
    Pitch { output: Ref, files: Vec<String> },
    /// `meet-1`, `meet-2`: the meeting account and what it decided.
    Meet {
        meeting: Ref,
        decision: MeetingOutcome,
    },
    /// `report-1`, `report-2`: the reporting and every source descriptor held
    /// so far, in the order they were held.
    Report {
        reporting: Ref,
        held_sources: Vec<Ref>,
    },
    /// `write-1`, `write-2`: the article, its page and the writer's note.
    Write {
        article: Ref,
        page: Ref,
        note: Option<Ref>,
    },
    /// `check-1`, `check-2`: the findings.
    Check { findings: Ref },
    /// `finish-1`, `finish-2`: the finishing note and what it decided.
    Finish { note: Ref, decision: FinishOutcome },
    /// `deliver`: the receipt.
    Deliver { receipt: Ref },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum MeetingOutcome {
    /// The assigned pitch.
    Assign {
        pitch: Ref,
    },
    SendBack {},
    Hold {},
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum FinishOutcome {
    /// The delivery candidate sealed from the approved article.
    Approve {
        candidate: Sealed,
    },
    /// The article and page sent back with the note.
    SendBack {
        target: SendBackTarget,
        article: Ref,
        page: Ref,
    },
    Spike {},
}

/// A delivery candidate and the SHA-256 of its `candidate.json`, so the bytes
/// an approval covers stay tied to the approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub sha256: String,
}

/// The launched attempt of a task, saved before its launch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invocation {
    pub task: String,
    pub attempt: u32,
    pub dir: Ref,
    /// The problem this attempt repairs, when it is the one repair.
    pub repair: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum TaskResult {
    Accepted { output: Ref },
    Failed { attempt: u32, problem: String },
}

/// The baseline and its comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    pub baseline: Ref,
    pub comparison: Ref,
}

/// The reporter's pitch output and the pitch file names in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pitches {
    pub output: Ref,
    pub files: Vec<String>,
}

/// The meeting account that assigned the story, and the assigned pitch.
#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    pub meeting: Ref,
    pub pitch: Ref,
}

/// The reporter's output directory and the source descriptors held so far,
/// in the order they were held.
#[derive(Clone, Debug, PartialEq)]
pub struct Reporting {
    pub reporting: Ref,
    pub held_sources: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub article: Ref,
    pub page: Ref,
    pub note: Option<Ref>,
}

/// A finishing send-back: the editor's note and the article and page it sent back.
#[derive(Clone, Debug, PartialEq)]
pub struct SendBack {
    pub note: Ref,
    pub article: Ref,
    pub page: Ref,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Approved,
    Hold,
    Spike,
    Abandoned,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Approved => "approved",
            Outcome::Hold => "hold",
            Outcome::Spike => "spike",
            Outcome::Abandoned => "abandoned",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub action: String,
    /// The candidate being delivered.
    pub selection: Ref,
    pub status: DeliveryStatus,
    pub intent: Ref,
    pub receipt: Option<Ref>,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    /// Activation's outcome is unknown.
    Pending,
    /// The target selects the release but readback could not be completed.
    Uncertain,
    /// The target diverged or readback found different bytes.
    Blocked,
    Delivered,
}

impl fmt::Display for DeliveryStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            DeliveryStatus::Pending => "pending",
            DeliveryStatus::Uncertain => "uncertain",
            DeliveryStatus::Blocked => "blocked",
            DeliveryStatus::Delivered => "delivered",
        })
    }
}

/// A finished cycle, stored at `cycles/<cycle>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CycleResult {
    pub cycle: CycleId,
    pub outcome: Outcome,
    pub baseline: Option<Ref>,
    pub receipt: Option<Ref>,
    pub reviewed: bool,
    /// The task failure that held the cycle.
    pub failure: Option<String>,
    pub review_failure: Option<String>,
    /// Why the cycle was abandoned.
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    #[test]
    fn an_outcome_round_trips_under_its_works_name() {
        let done = BTreeMap::from([
            (
                "meet-1".to_string(),
                Done::Meet {
                    meeting: r("work/c/tasks/editor-meeting-1/attempt-1/output/meeting.md"),
                    decision: MeetingOutcome::Assign {
                        pitch: r("work/c/tasks/reporter-pitch-1/attempt-1/output/pitches/a.md"),
                    },
                },
            ),
            (
                "finish-1".to_string(),
                Done::Finish {
                    note: r("work/c/tasks/editor-finish-1/attempt-1/output/finish.md"),
                    decision: FinishOutcome::Approve {
                        candidate: Sealed {
                            reference: r("publications/candidates/story-0a1b/candidate.json"),
                            sha256: "ab".repeat(32),
                        },
                    },
                },
            ),
        ]);
        let bytes = crate::json::to_bytes(&done);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("\"work\": \"finish\""), "{text}");
        assert!(text.contains("\"decision\": \"approve\""), "{text}");
        assert!(
            text.contains("\"ref\": \"publications/candidates/"),
            "{text}"
        );
        assert_eq!(
            serde_json::from_slice::<BTreeMap<String, Done>>(&bytes).unwrap(),
            done
        );
        assert!(serde_json::from_str::<Done>(r#"{"work":"check"}"#).is_err());
        assert!(
            serde_json::from_str::<Done>(r#"{"work":"deliver","receipt":"r.json","x":1}"#).is_err()
        );
    }
}
