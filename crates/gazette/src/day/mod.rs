//! The newspaper day. Each stage is one function that owns its hand-over
//! paths, its acceptance and its successor; the loop saves each successor
//! before running it, together with the outcome of the work just completed.
//! Before a stage runs, the rules are evaluated over the same record and must
//! propose that stage's work.

mod abandon;
mod corrections;
mod decide;
mod delivering;
pub mod facts;
mod finishing;
mod meeting;
mod observing;
mod pitching;
mod reporting;
mod review;
pub mod rules;
mod standards;
pub mod work;
mod writing;

use crate::bindings::Bindings;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::{CycleId, StoryId};
use crate::newsroom::Newsroom;
use crate::preflight;
use crate::record::{ActiveCycle, CycleResult, Done, Observed, Outcome, Stage};
use crate::store::{Ref, Store};
use crate::tasks::{Day, Edges};
use agent_launch::Interrupt;
use std::fs;
use std::io::ErrorKind;

pub use abandon::abandon;
pub use decide::decide;
pub use facts::{Facts, Snapshot};
pub use rules::Rules;
pub use work::Work;

#[allow(
    clippy::large_enum_variant,
    reason = "a step is consumed as soon as it is returned"
)]
pub enum Step {
    /// The day moves on without a piece of work having completed.
    Next(Stage),
    /// A piece of work completed: its outcome and the next stage are saved
    /// in one replacement of the record.
    Done(Work, Done, Stage),
    Stop(u8),
}

/// Runs or resumes the newspaper day `id`.
pub fn run_cycle(config: Config, id: CycleId) -> Result<u8> {
    let bindings = Bindings::compiled()?;
    let rules = Rules::compiled()?;
    preflight::check(&config, &bindings)?;
    let mut newsroom = Newsroom::open_or_found(&config)?;
    if settle_completed(&mut newsroom, &id)? {
        return Ok(0);
    }
    claim(&mut newsroom, &id)?;
    let edges = Edges::production(&config)?;
    let interrupt = Interrupt::register()
        .map_err(|error| Error::new(format!("cannot watch for SIGTERM and SIGINT: {error}")))?;
    let mut day = Day {
        newsroom,
        config,
        bindings,
        edges,
        interrupt,
    };
    run(&mut day, &rules)
}

pub fn run(day: &mut Day, rules: &Rules) -> Result<u8> {
    loop {
        if let Some(signal) = day.interrupt.received() {
            return Err(Error::new(format!(
                "received signal {signal}; run the cycle again to resume it"
            )));
        }
        let stage = day.newsroom.active()?.stage.clone();
        compare(day, rules, &stage)?;
        match advance(day, stage)? {
            Step::Next(next) => day.newsroom.update(|record| {
                if let Some(cycle) = record.cycle.as_mut() {
                    cycle.stage = next;
                }
            })?,
            Step::Done(work, done, next) => day.newsroom.update(|record| {
                if let Some(cycle) = record.cycle.as_mut() {
                    cycle.done.insert(work.name(), done);
                    cycle.stage = next;
                }
            })?,
            Step::Stop(code) => return Ok(code),
        }
    }
}

/// The work a stage is about to do. Two stages do none: corrections with no
/// pending notice only moves on to observation, and a correction delivery
/// whose notice is already resolved only moves back to corrections.
fn stage_work(store: &Store, stage: &Stage) -> Result<Option<Work>> {
    Ok(match stage {
        Stage::Corrections {} => crate::corrections::pending(store)?
            .into_iter()
            .next()
            .map(|(id, _)| Work::Correct(id)),
        Stage::CorrectionDelivery { correction, .. } => {
            let resolved = Ref::new(format!("corrections/resolved/{correction}.json"))?;
            (!store.exists(&resolved)?).then(|| Work::DeliverCorrection(correction.clone()))
        }
        Stage::Observing {} => Some(Work::Observe),
        Stage::Pitching { round, .. } => Some(Work::Pitch(*round)),
        Stage::Meeting { round, .. } => Some(Work::Meet(*round)),
        Stage::Reporting { round, .. } => Some(Work::Report(*round)),
        Stage::Writing { round, .. } => Some(Work::Write(*round)),
        Stage::Standards { round, .. } => Some(Work::Check(*round)),
        Stage::Finishing { round, .. } => Some(Work::Finish(*round)),
        Stage::Delivering { .. } => Some(Work::Deliver),
        Stage::Review { outcome, .. } => Some(Work::Review(*outcome)),
    })
}

/// Requires the rules to propose exactly the work the stage is about to do.
/// It observes and evaluates, and changes nothing.
fn compare(day: &Day, rules: &Rules, stage: &Stage) -> Result<()> {
    let store = day.newsroom.store();
    let Some(expected) = stage_work(store, stage)? else {
        return Ok(());
    };
    let snapshot = facts::observe(store, day.newsroom.record())?;
    let decision = rules.evaluate(&snapshot)?;
    if decision.proposals.keys().ne([&expected]) {
        let proposed: Vec<String> = decision.proposals.keys().map(Work::name).collect();
        return Err(Error::new(format!(
            "the day is at {expected}, but the rules propose {}",
            if proposed.is_empty() {
                "nothing".to_string()
            } else {
                proposed.join(" and ")
            }
        )));
    }
    Ok(())
}

fn advance(day: &mut Day, stage: Stage) -> Result<Step> {
    match stage {
        Stage::Corrections {} => corrections::run(day),
        Stage::CorrectionDelivery {
            correction,
            selection,
        } => corrections::deliver(day, &correction, &selection),
        Stage::Observing {} => observing::run(day),
        Stage::Pitching {
            observed,
            round,
            challenge,
        } => pitching::run(day, observed, round, challenge),
        Stage::Meeting {
            observed,
            round,
            pitches,
            first_note,
        } => meeting::run(day, observed, round, pitches, first_note),
        Stage::Reporting {
            assigned,
            round,
            send_back,
        } => reporting::run(day, assigned, round, send_back),
        Stage::Writing {
            reported,
            round,
            send_back,
        } => writing::run(day, reported, round, send_back),
        Stage::Standards {
            written,
            round,
            first_note,
        } => standards::run(day, written, round, first_note),
        Stage::Finishing {
            checked,
            round,
            first_note,
        } => finishing::run(day, checked, round, first_note),
        Stage::Delivering {
            checked, selection, ..
        } => delivering::run(day, checked, &selection),
        Stage::Review {
            outcome,
            observed,
            failure,
        } => review::run(day, outcome, observed, failure),
    }
}

fn claim(newsroom: &mut Newsroom, id: &CycleId) -> Result<()> {
    match &newsroom.record().cycle {
        Some(active) if active.id == *id => Ok(()),
        Some(active) => Err(Error::new(format!(
            "cycle {} is unfinished; finish or abandon it first",
            active.id
        ))),
        None => {
            if let Some(delivery) = newsroom.record().unresolved_delivery() {
                return Err(Error::new(format!(
                    "delivery {} is {}; resolve it before a new cycle",
                    delivery.action, delivery.status
                )));
            }
            newsroom.update(|record| record.cycle = Some(ActiveCycle::new(id.clone())))
        }
    }
}

fn result_ref(id: &CycleId) -> Result<Ref> {
    Ref::new(format!("cycles/{id}.json"))
}

/// Settles a cycle whose result already exists: removes a leftover working
/// folder and clears the cycle.
fn settle_completed(newsroom: &mut Newsroom, id: &CycleId) -> Result<bool> {
    if !newsroom.store().exists(&result_ref(id)?)? {
        return Ok(false);
    }
    remove_work(newsroom.store(), id)?;
    if newsroom
        .record()
        .cycle
        .as_ref()
        .is_some_and(|cycle| cycle.id == *id)
    {
        newsroom.update(|record| record.cycle = None)?;
    }
    Ok(true)
}

pub(crate) fn remove_work(store: &Store, id: &CycleId) -> Result<()> {
    let path = store.path(&Ref::new(format!("work/{id}"))?);
    match fs::remove_dir_all(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::new(format!(
            "cannot remove {}: {error}",
            path.display()
        ))),
    }
}

/// Writes the cycle's result, removes its working folder and clears it.
pub(crate) fn close(newsroom: &mut Newsroom, result: &CycleResult) -> Result<()> {
    newsroom
        .store()
        .write_json_once(&result_ref(&result.cycle)?, result)?;
    remove_work(newsroom.store(), &result.cycle)?;
    newsroom.update(|record| record.cycle = None)
}

/// A second unusable return holds the cycle for review.
pub(crate) fn hold(observed: Option<Observed>, problem: String) -> Step {
    Step::Next(Stage::Review {
        outcome: Outcome::Hold,
        observed,
        failure: Some(problem),
    })
}

pub(crate) fn render_command(day: &Day, story: &StoryId, output: &std::path::Path) -> String {
    format!(
        "{} render --newsroom {} --article {} --story {story} --output {} --base-url {}",
        quote(&day.edges.gazette.display().to_string()),
        quote(&day.root().display().to_string()),
        quote(&output.join("article.json").display().to_string()),
        quote(&output.join("preview").display().to_string()),
        day.config.public_base_url
    )
}

/// A word as a POSIX shell reads it back.
pub(crate) fn quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:=@,".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The JSON array of absolute descriptor paths given as `held source descriptors`.
pub(crate) fn held_sources(day: &Day, sources: &[Ref]) -> String {
    let paths: Vec<String> = sources
        .iter()
        .map(|source| day.at(source).display().to_string())
        .collect();
    serde_json::to_string(&paths).expect("paths serialize")
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn words_are_quoted_only_when_a_shell_needs_it() {
        assert_eq!(quote("/srv/gazette/newsroom"), "/srv/gazette/newsroom");
        assert_eq!(quote("/srv/news room"), "'/srv/news room'");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote(""), "''");
    }
}
