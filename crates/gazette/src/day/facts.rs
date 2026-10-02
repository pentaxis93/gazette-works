//! What the rules may know about a newspaper day: states, decisions, a count
//! and an identifier. No path, prose or captured byte is a fact.

use crate::ids::CycleId;
use crate::record::DeliveryStatus;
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
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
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
