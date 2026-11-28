//! The pieces of work a newspaper day is made of. The clock names one; a
//! processor performs it.

use crate::ids::Slug;
use crate::roles::Round;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Work {
    /// The desk corrects the published story a pending notice names.
    Correct(String),
    Collect,
    Observe,
    Conference,
    Report {
        story: Slug,
        round: Round,
    },
    Write {
        story: Slug,
        round: Round,
    },
    WriteBriefs(Round),
    Check(Round),
    Finish(Round),
    /// Standards reads again what the finish that made up the edition revised.
    ClosingCheck,
    /// The desk makes up the edition again without what the closing check held.
    MakeUp,
    /// The copy desk links the sealed edition's running text; the press
    /// follows it whatever it does.
    CopyDesk,
    Press,
    /// The reader's editor reads the published edition and writes the memo.
    Memo,
}

impl Work {
    /// The name an outcome is recorded under: `collect`, `report-<slug>-1`,
    /// `write-briefs-2`, `correct-<notice>`.
    pub fn name(&self) -> String {
        match self {
            Work::Correct(id) => format!("correct-{id}"),
            Work::Collect => "collect".into(),
            Work::Observe => "observe".into(),
            Work::Conference => "conference".into(),
            Work::Report { story, round } => format!("report-{story}-{}", round.number()),
            Work::Write { story, round } => format!("write-{story}-{}", round.number()),
            Work::WriteBriefs(round) => format!("write-briefs-{}", round.number()),
            Work::Check(round) => format!("check-{}", round.number()),
            Work::Finish(round) => format!("finish-{}", round.number()),
            Work::ClosingCheck => "closing-check".into(),
            Work::MakeUp => "make-up".into(),
            Work::CopyDesk => "copy-desk".into(),
            Work::Press => "press".into(),
            Work::Memo => "memo".into(),
        }
    }

    /// The work a name denotes.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "collect" => return Some(Work::Collect),
            "observe" => return Some(Work::Observe),
            "conference" => return Some(Work::Conference),
            "closing-check" => return Some(Work::ClosingCheck),
            "make-up" => return Some(Work::MakeUp),
            "copy-desk" => return Some(Work::CopyDesk),
            "press" => return Some(Work::Press),
            "memo" => return Some(Work::Memo),
            _ => {}
        }
        if let Some(id) = name.strip_prefix("correct-") {
            return (!id.is_empty()).then(|| Work::Correct(id.to_string()));
        }
        let (kind, number) = name.rsplit_once('-')?;
        let round = Round::parse(number)?;
        match kind {
            "write-briefs" => Some(Work::WriteBriefs(round)),
            "check" => Some(Work::Check(round)),
            "finish" => Some(Work::Finish(round)),
            _ => {
                let (kind, story) = kind.split_once('-')?;
                let story = Slug::new(story).ok()?;
                match kind {
                    "report" => Some(Work::Report { story, round }),
                    "write" => Some(Work::Write { story, round }),
                    _ => None,
                }
            }
        }
    }
}

impl fmt::Display for Work {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name())
    }
}
