//! The pieces of work a newspaper day is made of. A rule proposes one; a
//! processor performs it.

use crate::record::Outcome;
use crate::roles::Round;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Work {
    /// The editor corrects the published story a notice names.
    Correct(String),
    /// The corrected page is delivered and its notice resolved.
    DeliverCorrection(String),
    Observe,
    Pitch(Round),
    Meet(Round),
    Report(Round),
    Write(Round),
    Check(Round),
    Finish(Round),
    Deliver,
    /// The reader's editor reviews the day's outcome and closes the cycle.
    Review(Outcome),
}

impl Work {
    /// Every kind of work, as `Propose` names it.
    pub const KINDS: [&'static str; 11] = [
        "correct",
        "deliver-correction",
        "observe",
        "pitch",
        "meet",
        "report",
        "write",
        "check",
        "finish",
        "deliver",
        "review",
    ];

    pub fn kind(&self) -> &'static str {
        match self {
            Work::Correct(_) => "correct",
            Work::DeliverCorrection(_) => "deliver-correction",
            Work::Observe => "observe",
            Work::Pitch(_) => "pitch",
            Work::Meet(_) => "meet",
            Work::Report(_) => "report",
            Work::Write(_) => "write",
            Work::Check(_) => "check",
            Work::Finish(_) => "finish",
            Work::Deliver => "deliver",
            Work::Review(_) => "review",
        }
    }

    /// The name an outcome is recorded under and `--work` accepts:
    /// `observe`, `finish-2`, `correct-<notice>`, `review-hold`.
    pub fn name(&self) -> String {
        match self {
            Work::Correct(id) | Work::DeliverCorrection(id) => format!("{}-{id}", self.kind()),
            Work::Observe | Work::Deliver => self.kind().to_string(),
            Work::Pitch(round)
            | Work::Meet(round)
            | Work::Report(round)
            | Work::Write(round)
            | Work::Check(round)
            | Work::Finish(round) => format!("{}-{}", self.kind(), round.number()),
            Work::Review(outcome) => format!("review-{}", outcome.as_str()),
        }
    }

    /// The work a name denotes.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "observe" => return Some(Work::Observe),
            "deliver" => return Some(Work::Deliver),
            "review-approved" => return Some(Work::Review(Outcome::Approved)),
            "review-hold" => return Some(Work::Review(Outcome::Hold)),
            "review-spike" => return Some(Work::Review(Outcome::Spike)),
            _ => {}
        }
        if let Some(id) = name.strip_prefix("deliver-correction-") {
            return (!id.is_empty()).then(|| Work::DeliverCorrection(id.to_string()));
        }
        if let Some(id) = name.strip_prefix("correct-") {
            return (!id.is_empty()).then(|| Work::Correct(id.to_string()));
        }
        let (kind, number) = name.rsplit_once('-')?;
        let round = match number {
            "1" => Round::First,
            "2" => Round::Second,
            _ => return None,
        };
        Some(match kind {
            "pitch" => Work::Pitch(round),
            "meet" => Work::Meet(round),
            "report" => Work::Report(round),
            "write" => Work::Write(round),
            "check" => Work::Check(round),
            "finish" => Work::Finish(round),
            _ => return None,
        })
    }
}

impl fmt::Display for Work {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_work_is_named_and_read_back_by_that_name() {
        let all = [
            Work::Correct("0a1b".into()),
            Work::DeliverCorrection("0a1b".into()),
            Work::Observe,
            Work::Pitch(Round::First),
            Work::Meet(Round::Second),
            Work::Report(Round::First),
            Work::Write(Round::Second),
            Work::Check(Round::First),
            Work::Finish(Round::Second),
            Work::Deliver,
            Work::Review(Outcome::Approved),
            Work::Review(Outcome::Hold),
            Work::Review(Outcome::Spike),
        ];
        for work in &all {
            assert_eq!(Work::parse(&work.name()).as_ref(), Some(work), "{work}");
            assert!(Work::KINDS.contains(&work.kind()), "{work}");
        }
        assert_eq!(Work::Finish(Round::Second).name(), "finish-2");
        assert_eq!(Work::Correct("0a1b".into()).name(), "correct-0a1b");
        for name in ["finish-3", "review-abandoned", "correct-", "launch", ""] {
            assert_eq!(Work::parse(name), None, "{name}");
        }
    }
}
