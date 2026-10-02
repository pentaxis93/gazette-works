//! What the rules may know about a newspaper day: states, decisions, a count
//! and an identifier. No path, prose or captured byte is a fact. Observation
//! projects them from the record, the pending corrections and the files the
//! recorded outcomes name.

use super::work::Work;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Error, Result};
use crate::handover::SendBackTarget;
use crate::ids::CycleId;
use crate::publish::candidate;
use crate::record::{
    ActiveCycle, DeliveryStatus, Done, FinishOutcome, MeetingOutcome, Record, TaskResult,
};
use crate::roles::{Round, TaskKind};
use crate::store::{Ref, Store};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

/// What a story meeting decided.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meeting {
    #[default]
    None,
    Assign,
    SendBack,
    Hold,
}

impl Meeting {
    pub const VALUES: [&'static str; 4] = ["none", "assign", "send_back", "hold"];

    pub fn as_str(self) -> &'static str {
        match self {
            Meeting::None => "none",
            Meeting::Assign => "assign",
            Meeting::SendBack => "send_back",
            Meeting::Hold => "hold",
        }
    }
}

/// What a finish decided.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finish {
    #[default]
    None,
    Approve,
    SendBackReporter,
    SendBackWriter,
    Spike,
}

impl Finish {
    pub const VALUES: [&'static str; 5] = [
        "none",
        "approve",
        "send_back_reporter",
        "send_back_writer",
        "spike",
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Finish::None => "none",
            Finish::Approve => "approve",
            Finish::SendBackReporter => "send_back_reporter",
            Finish::SendBackWriter => "send_back_writer",
            Finish::Spike => "spike",
        }
    }
}

/// The facts of one pass. Every field is always present; the arrays hold the
/// first and second round.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// A hand-over other than the reader's editor's failed after its repair.
    pub failed: bool,
    /// Notices without a resolution.
    pub pending: u32,
    /// The oldest pending notice, or empty.
    pub correction: String,
    /// That notice has its recorded candidate in this cycle.
    pub edited: bool,
    pub observed: bool,
    pub pitched: [bool; 2],
    pub meetings: [Meeting; 2],
    pub reported: [bool; 2],
    pub drafted: [bool; 2],
    pub checked: [bool; 2],
    pub finishes: [Finish; 2],
    pub delivered: bool,
}

/// The type a fact is declared with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Boolean,
    Integer,
    Text,
    /// A string that takes one of these values.
    OneOf(&'static [&'static str]),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Boolean(bool),
    Integer(i64),
    Text(String),
}

impl Value {
    pub fn fits(&self, kind: Kind) -> bool {
        match (self, kind) {
            (Value::Boolean(_), Kind::Boolean)
            | (Value::Integer(_), Kind::Integer)
            | (Value::Text(_), Kind::Text) => true,
            (Value::Text(text), Kind::OneOf(values)) => values.contains(&text.as_str()),
            _ => false,
        }
    }
}

impl Facts {
    /// Every fact a rule may read, with its declared type.
    pub const DECLARED: [(&'static str, Kind); 18] = [
        ("Cycle.failed", Kind::Boolean),
        ("Corrections.pending", Kind::Integer),
        ("Correction.id", Kind::Text),
        ("Correction.edited", Kind::Boolean),
        ("Observation.done", Kind::Boolean),
        ("Pitch1.done", Kind::Boolean),
        ("Pitch2.done", Kind::Boolean),
        ("Meeting1.decision", Kind::OneOf(&Meeting::VALUES)),
        ("Meeting2.decision", Kind::OneOf(&Meeting::VALUES)),
        ("Report1.done", Kind::Boolean),
        ("Report2.done", Kind::Boolean),
        ("Draft1.done", Kind::Boolean),
        ("Draft2.done", Kind::Boolean),
        ("Check1.done", Kind::Boolean),
        ("Check2.done", Kind::Boolean),
        ("Finish1.decision", Kind::OneOf(&Finish::VALUES)),
        ("Finish2.decision", Kind::OneOf(&Finish::VALUES)),
        ("Story.delivered", Kind::Boolean),
    ];

    /// The declared type of a fact, when the name is one.
    pub fn kind(name: &str) -> Option<Kind> {
        Self::DECLARED
            .iter()
            .find(|(declared, _)| *declared == name)
            .map(|(_, kind)| *kind)
    }

    /// Each fact's value, in declared order.
    pub fn values(&self) -> Vec<(&'static str, Value)> {
        let text = |value: &str| Value::Text(value.to_string());
        vec![
            ("Cycle.failed", Value::Boolean(self.failed)),
            (
                "Corrections.pending",
                Value::Integer(i64::from(self.pending)),
            ),
            ("Correction.id", text(&self.correction)),
            ("Correction.edited", Value::Boolean(self.edited)),
            ("Observation.done", Value::Boolean(self.observed)),
            ("Pitch1.done", Value::Boolean(self.pitched[0])),
            ("Pitch2.done", Value::Boolean(self.pitched[1])),
            ("Meeting1.decision", text(self.meetings[0].as_str())),
            ("Meeting2.decision", text(self.meetings[1].as_str())),
            ("Report1.done", Value::Boolean(self.reported[0])),
            ("Report2.done", Value::Boolean(self.reported[1])),
            ("Draft1.done", Value::Boolean(self.drafted[0])),
            ("Draft2.done", Value::Boolean(self.drafted[1])),
            ("Check1.done", Value::Boolean(self.checked[0])),
            ("Check2.done", Value::Boolean(self.checked[1])),
            ("Finish1.decision", text(self.finishes[0].as_str())),
            ("Finish2.decision", text(self.finishes[1].as_str())),
            ("Story.delivered", Value::Boolean(self.delivered)),
        ]
    }
}

impl Serialize for Facts {
    /// A map from each fact's name to its value, in declared order.
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let values = self.values();
        let mut map = serializer.serialize_map(Some(values.len()))?;
        for (name, value) in &values {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// One pass's view of the newsroom: the facts the rules read, and the
/// operational state shown beside them, which no rule reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The active cycle.
    pub cycle: Option<CycleId>,
    pub facts: Facts,
    /// The saved invocation's task.
    pub role: Option<SavedRole>,
    /// The recorded delivery.
    pub delivery: Option<RecordedDelivery>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SavedRole {
    pub task: String,
    /// Its process is still running.
    pub live: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RecordedDelivery {
    pub action: String,
    pub status: DeliveryStatus,
}

/// Reads the newsroom and projects one snapshot. It refuses a pending
/// correction of an undelivered story, an outcome under a name that is not its
/// work's, a missing file an outcome names, an outcome without the outcome it
/// was made from, and a candidate whose bytes changed. A failure to read is an
/// error, never an absent artifact.
pub fn observe(store: &Store, record: &Record) -> Result<Snapshot> {
    let pending = corrections::pending(store)?;
    let coverage = Coverage::load(store)?;
    for (id, notice) in &pending {
        if coverage.current(&notice.story_id).is_none() {
            return Err(Error::new(format!(
                "correction {id} names {}, which has no delivered version",
                notice.story_id
            )));
        }
    }
    let mut facts = Facts {
        pending: u32::try_from(pending.len())
            .map_err(|_| Error::new("more corrections are pending than can be counted"))?,
        correction: pending
            .first()
            .map(|(id, _)| id.clone())
            .unwrap_or_default(),
        ..Facts::default()
    };
    let mut role = None;
    if let Some(cycle) = &record.cycle {
        outcomes(store, cycle, &mut facts)?;
        facts.edited = !facts.correction.is_empty()
            && cycle
                .done
                .contains_key(&Work::Correct(facts.correction.clone()).name());
        facts.failed = cycle.tasks.iter().any(|(task, result)| {
            task != TaskKind::ReadersEditor.name() && matches!(result, TaskResult::Failed { .. })
        });
        role = cycle.invocation.as_ref().map(|invocation| SavedRole {
            task: invocation.task.clone(),
            live: agent_launch::liveness(&store.path(&invocation.dir)).is_some(),
        });
    }
    Ok(Snapshot {
        cycle: record.cycle.as_ref().map(|cycle| cycle.id.clone()),
        facts,
        role,
        delivery: record
            .publication
            .as_ref()
            .map(|delivery| RecordedDelivery {
                action: delivery.action.clone(),
                status: delivery.status,
            }),
    })
}

fn index(round: Round) -> usize {
    usize::from(round.number()) - 1
}

/// Projects the recorded outcomes, checking each against its files and the
/// outcome it was made from.
fn outcomes(store: &Store, cycle: &ActiveCycle, facts: &mut Facts) -> Result<()> {
    for (name, done) in &cycle.done {
        let present = |reference: &Ref| -> Result<()> {
            if store.exists(reference)? {
                Ok(())
            } else {
                Err(Error::new(format!(
                    "{name} names {reference}, which is missing"
                )))
            }
        };
        match (Work::parse(name), done) {
            (Some(Work::Correct(_)), Done::Correct { candidate }) => {
                present(&candidate.reference)?;
                candidate::verify(store, candidate)?;
            }
            (
                Some(Work::Observe),
                Done::Observe {
                    baseline,
                    comparison,
                },
            ) => {
                present(baseline)?;
                present(comparison)?;
                facts.observed = true;
            }
            (Some(Work::Pitch(round)), Done::Pitch { output, files }) => {
                present(&output.join("recommendation.md")?)?;
                for file in files {
                    present(&output.join(&format!("pitches/{file}"))?)?;
                }
                facts.pitched[index(round)] = true;
            }
            (Some(Work::Meet(round)), Done::Meet { meeting, decision }) => {
                present(meeting)?;
                facts.meetings[index(round)] = match decision {
                    MeetingOutcome::Assign { pitch } => {
                        present(pitch)?;
                        Meeting::Assign
                    }
                    MeetingOutcome::SendBack {} => Meeting::SendBack,
                    MeetingOutcome::Hold {} => Meeting::Hold,
                };
            }
            (
                Some(Work::Report(round)),
                Done::Report {
                    reporting,
                    held_sources,
                },
            ) => {
                present(&reporting.join("reporting.md")?)?;
                for source in held_sources {
                    present(source)?;
                }
                facts.reported[index(round)] = true;
            }
            (
                Some(Work::Write(round)),
                Done::Write {
                    article,
                    page,
                    note,
                },
            ) => {
                present(article)?;
                present(page)?;
                if let Some(note) = note {
                    present(note)?;
                }
                facts.drafted[index(round)] = true;
            }
            (Some(Work::Check(round)), Done::Check { findings }) => {
                present(findings)?;
                facts.checked[index(round)] = true;
            }
            (Some(Work::Finish(round)), Done::Finish { note, decision }) => {
                present(note)?;
                facts.finishes[index(round)] = match decision {
                    FinishOutcome::Approve { candidate } => {
                        present(&candidate.reference)?;
                        candidate::verify(store, candidate)?;
                        Finish::Approve
                    }
                    FinishOutcome::SendBack {
                        target,
                        article,
                        page,
                    } => {
                        present(article)?;
                        present(page)?;
                        match target {
                            SendBackTarget::Reporter => Finish::SendBackReporter,
                            SendBackTarget::Writer => Finish::SendBackWriter,
                        }
                    }
                    FinishOutcome::Spike {} => Finish::Spike,
                };
            }
            (Some(Work::Deliver), Done::Deliver { receipt }) => {
                present(receipt)?;
                facts.delivered = true;
            }
            _ => {
                return Err(Error::new(format!(
                    "the record holds an outcome under {name} that is not that work's"
                )));
            }
        }
    }
    let [first, second] = facts.finishes;
    let made_from = [
        ("pitch-1", facts.pitched[0], facts.observed, "observe"),
        (
            "meet-1",
            facts.meetings[0] != Meeting::None,
            facts.pitched[0],
            "pitch-1",
        ),
        (
            "pitch-2",
            facts.pitched[1],
            facts.meetings[0] == Meeting::SendBack,
            "the first meeting's send-back",
        ),
        (
            "meet-2",
            facts.meetings[1] != Meeting::None,
            facts.pitched[1],
            "pitch-2",
        ),
        (
            "report-1",
            facts.reported[0],
            facts.meetings.contains(&Meeting::Assign),
            "a meeting's assignment",
        ),
        ("write-1", facts.drafted[0], facts.reported[0], "report-1"),
        ("check-1", facts.checked[0], facts.drafted[0], "write-1"),
        (
            "finish-1",
            first != Finish::None,
            facts.checked[0],
            "check-1",
        ),
        (
            "report-2",
            facts.reported[1],
            first == Finish::SendBackReporter,
            "the first finish's send-back to the reporter",
        ),
        (
            "write-2",
            facts.drafted[1],
            facts.reported[1] || first == Finish::SendBackWriter,
            "the send-back that calls for it",
        ),
        ("check-2", facts.checked[1], facts.drafted[1], "write-2"),
        (
            "finish-2",
            second != Finish::None,
            facts.checked[1],
            "check-2",
        ),
        (
            "deliver",
            facts.delivered,
            facts.finishes.contains(&Finish::Approve),
            "an approving finish",
        ),
    ];
    for (name, recorded, has_source, source) in made_from {
        if recorded && !has_source {
            return Err(Error::new(format!(
                "the record holds {name} without {source}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_fact_has_a_value_of_its_type() {
        let facts = Facts {
            pending: 2,
            correction: "0a1b".into(),
            meetings: [Meeting::SendBack, Meeting::Hold],
            finishes: [Finish::SendBackReporter, Finish::Spike],
            ..Facts::default()
        };
        for facts in [Facts::default(), facts] {
            let values = facts.values();
            assert_eq!(values.len(), Facts::DECLARED.len());
            for ((name, value), (declared, kind)) in values.iter().zip(Facts::DECLARED) {
                assert_eq!(*name, declared);
                assert!(value.fits(kind), "{name}");
            }
        }
        assert_eq!(Facts::kind("Story.delivered"), Some(Kind::Boolean));
        assert_eq!(Facts::kind("Story.reported"), None);
    }

    #[test]
    fn facts_serialize_as_named_values_in_declared_order() {
        let text = serde_json::to_string(&Facts::default()).unwrap();
        assert!(
            text.starts_with(
                r#"{"Cycle.failed":false,"Corrections.pending":0,"Correction.id":"","#
            ),
            "{text}"
        );
        assert!(
            text.ends_with(r#""Finish2.decision":"none","Story.delivered":false}"#),
            "{text}"
        );
    }
}
