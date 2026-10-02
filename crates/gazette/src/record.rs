//! The newsroom record and every fact the day stores in it. A stage can only
//! be constructed with the facts it needs, so a stage never finds one missing.

use crate::ids::{CycleId, StoryId};
use crate::roles::Round;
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
    pub stage: Stage,
    pub invocation: Option<Invocation>,
    /// Each settled task's accepted output or failure.
    pub tasks: BTreeMap<String, TaskResult>,
}

impl ActiveCycle {
    pub fn new(id: CycleId) -> Self {
        Self {
            id,
            stage: Stage::Corrections {},
            invocation: None,
            tasks: BTreeMap::new(),
        }
    }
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

#[allow(clippy::large_enum_variant, reason = "a stage is saved once per step")]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stage {
    Corrections {},
    CorrectionDelivery {
        correction: String,
        selection: Ref,
    },
    Observing {},
    Pitching {
        observed: Observed,
        round: Round,
        challenge: Option<Ref>,
    },
    Meeting {
        observed: Observed,
        round: Round,
        pitches: Pitches,
        first_note: Option<Ref>,
    },
    Reporting {
        assigned: Assigned,
        round: Round,
        send_back: Option<SendBack>,
    },
    Writing {
        reported: Reported,
        round: Round,
        send_back: Option<SendBack>,
    },
    Standards {
        written: Written,
        round: Round,
        first_note: Option<Ref>,
    },
    Finishing {
        checked: Checked,
        round: Round,
        first_note: Option<Ref>,
    },
    Delivering {
        checked: Checked,
        finish: Ref,
        selection: Ref,
    },
    Review {
        outcome: Outcome,
        observed: Option<Observed>,
        failure: Option<String>,
    },
}

impl Stage {
    /// The observation the day has made, once it has one.
    pub fn observed(&self) -> Option<&Observed> {
        match self {
            Stage::Corrections {} | Stage::CorrectionDelivery { .. } | Stage::Observing {} => None,
            Stage::Pitching { observed, .. } | Stage::Meeting { observed, .. } => Some(observed),
            Stage::Reporting { assigned, .. } => Some(&assigned.observed),
            Stage::Writing { reported, .. } => Some(&reported.assigned.observed),
            Stage::Standards { written, .. } => Some(&written.reported.assigned.observed),
            Stage::Finishing { checked, .. } | Stage::Delivering { checked, .. } => {
                Some(&checked.written.reported.assigned.observed)
            }
            Stage::Review { observed, .. } => observed.as_ref(),
        }
    }
}

/// The baseline and its comparison.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observed {
    pub baseline: Ref,
    pub comparison: Ref,
}

/// The reporter's pitch output and the pitch file names in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pitches {
    pub output: Ref,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assigned {
    pub observed: Observed,
    /// The editor's meeting account.
    pub meeting: Ref,
    /// The assigned pitch.
    pub assignment: Ref,
    pub story: StoryId,
    /// Retained source descriptors, in the order they were held.
    pub held_sources: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    pub assigned: Assigned,
    /// The reporter's output directory.
    pub reporting: Ref,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    pub reported: Reported,
    pub article: Ref,
    pub page: Ref,
    pub note: Option<Ref>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checked {
    pub written: Written,
    pub findings: Ref,
}

/// A finishing send-back: the editor's note and the article and page it sent back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
    fn a_stage_round_trips_with_the_facts_it_needs() {
        let observed = Observed {
            baseline: r("baselines/b.json"),
            comparison: r("work/c/changes/x.json"),
        };
        let stage = Stage::Meeting {
            observed,
            round: Round::Second,
            pitches: Pitches {
                output: r("work/c/tasks/reporter-pitch-2/attempt-1/output"),
                files: vec!["a.md".into()],
            },
            first_note: Some(r(
                "work/c/tasks/editor-meeting-1/attempt-1/output/meeting.md",
            )),
        };
        let bytes = crate::json::to_bytes(&stage);
        assert!(String::from_utf8_lossy(&bytes).contains("\"stage\": \"meeting\""));
        assert_eq!(serde_json::from_slice::<Stage>(&bytes).unwrap(), stage);
        assert!(serde_json::from_str::<Stage>(r#"{"stage":"observing","x":1}"#).is_err());
        assert!(serde_json::from_str::<Stage>(r#"{"stage":"meeting"}"#).is_err());
    }
}
