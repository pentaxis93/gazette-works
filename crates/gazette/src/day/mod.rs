//! The newspaper day's controller. A pass observes the newsroom, evaluates
//! the rules over the snapshot and dispatches the one piece of work they
//! propose to its processor; it repeats until the day settles. A processor
//! gathers its inputs from recorded outcomes, performs its work, records its
//! outcome and returns to the controller.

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
use crate::record::{ActiveCycle, CycleResult, Done};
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

/// How a processor returned.
pub enum Step {
    /// The work completed, or its hand-over failed after its repair; either
    /// is recorded, and the next pass observes it.
    Completed,
    /// The work is waiting on something outside the command, for this reason.
    Waiting(String),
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

/// Runs passes until the day settles: the review closed the cycle (0), a
/// processor is waiting (1), or the pass failed. A signalled pass dispatches
/// nothing.
pub fn run(day: &mut Day, rules: &Rules) -> Result<u8> {
    let mut last: Option<(Work, Snapshot)> = None;
    loop {
        let snapshot = facts::observe(day.newsroom.store(), day.newsroom.record())?;
        let Some(cycle) = &snapshot.cycle else {
            return Ok(0);
        };
        changed(last.as_ref(), &snapshot)?;
        let decision = rules.evaluate(&snapshot)?;
        let mut proposals = decision.proposals.iter();
        let work = match (proposals.next(), proposals.next()) {
            (Some((work, _)), None) => work.clone(),
            (None, _) => {
                return Err(Error::new(format!(
                    "no rule proposes work for cycle {cycle}"
                )));
            }
            _ => {
                let requests: Vec<String> = decision
                    .proposals
                    .iter()
                    .map(|(work, rules)| format!("{work} ({})", rules.join(", ")))
                    .collect();
                return Err(Error::new(format!(
                    "the rules propose {}; the day runs one piece of work at a time",
                    requests.join(" and ")
                )));
            }
        };
        if let Some(signal) = day.interrupt.received() {
            return Err(Error::new(format!(
                "received signal {signal}; run the cycle again to resume it"
            )));
        }
        match dispatch(day, &work)? {
            Step::Completed => last = Some((work, snapshot)),
            Step::Waiting(reason) => {
                eprintln!("gazette: {reason}");
                return Ok(1);
            }
        }
    }
}

/// Refuses a pass that finds the newsroom exactly as the last dispatch found it.
fn changed(last: Option<&(Work, Snapshot)>, snapshot: &Snapshot) -> Result<()> {
    match last {
        Some((work, before)) if before == snapshot => {
            Err(Error::new(format!("{work} completed and changed nothing")))
        }
        _ => Ok(()),
    }
}

/// Accepts one request and calls its processor. A request whose work already
/// has an outcome is refused.
fn dispatch(day: &mut Day, work: &Work) -> Result<Step> {
    if day.newsroom.active()?.done.contains_key(&work.name()) {
        return Err(Error::new(format!("{work} already has an outcome")));
    }
    match work {
        Work::Correct(notice) => corrections::run(day, notice),
        Work::DeliverCorrection(notice) => corrections::deliver(day, notice),
        Work::Observe => observing::run(day),
        Work::Pitch(round) => pitching::run(day, *round),
        Work::Meet(round) => meeting::run(day, *round),
        Work::Report(round) => reporting::run(day, *round),
        Work::Write(round) => writing::run(day, *round),
        Work::Check(round) => standards::run(day, *round),
        Work::Finish(round) => finishing::run(day, *round),
        Work::Deliver => delivering::run(day),
        Work::Review(outcome) => review::run(day, *outcome),
    }
}

/// Records a completed piece of work's outcome in one replacement of the record.
pub(crate) fn complete(day: &mut Day, work: &Work, done: Done) -> Result<Step> {
    day.newsroom.update(|record| {
        if let Some(cycle) = record.cycle.as_mut() {
            cycle.done.insert(work.name(), done);
        }
    })?;
    Ok(Step::Completed)
}

/// An input a processor gathers from recorded outcomes.
pub(crate) fn need<T>(input: Option<T>, work: &Work, what: &str) -> Result<T> {
    input.ok_or_else(|| Error::new(format!("{work} needs {what}, which has no outcome")))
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

pub fn interview_command(day: &Day) -> String {
    format!(
        "{} interview --newsroom {}",
        quote(&day.edges.gazette.display().to_string()),
        quote(&day.root().display().to_string()),
    )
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
    use super::{Snapshot, Work, changed, quote};

    #[test]
    fn a_pass_that_finds_nothing_changed_names_the_work_that_changed_nothing() {
        let before = Snapshot::default();
        changed(None, &before).unwrap();
        let mut after = Snapshot::default();
        after.facts.observed = true;
        changed(Some(&(Work::Observe, before.clone())), &after).unwrap();
        let error = changed(Some(&(Work::Observe, before.clone())), &before).unwrap_err();
        assert_eq!(error.to_string(), "observe completed and changed nothing");
    }

    #[test]
    fn words_are_quoted_only_when_a_shell_needs_it() {
        assert_eq!(quote("/srv/gazette/newsroom"), "/srv/gazette/newsroom");
        assert_eq!(quote("/srv/news room"), "'/srv/news room'");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote(""), "''");
    }
}
