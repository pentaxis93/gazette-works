//! `gazette decide`: the facts, the rules' version, the proposed work and the
//! conditions behind a named piece of work. It reads the newsroom without
//! taking its lock and changes nothing.

use super::facts::{self, Facts, RecordedDelivery, SavedRole};
use super::rules::{self, Decision, Explanation, Rules};
use super::work::Work;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::CycleId;
use crate::json;
use crate::newsroom;
use crate::store::Store;
use serde::Serialize;

#[derive(Serialize)]
struct Report<'a> {
    cycle: Option<&'a CycleId>,
    facts: &'a Facts,
    rules: RuleFile<'a>,
    /// The work the rules propose for the active cycle.
    proposed: Vec<String>,
    /// The rules that fired.
    fired: Vec<&'a str>,
    /// The saved role, and whether its process is live.
    role: Option<&'a SavedRole>,
    /// The recorded delivery and its status.
    delivery: Option<&'a RecordedDelivery>,
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<Vec<Explanation>>,
}

#[derive(Serialize)]
struct RuleFile<'a> {
    sha256: &'a str,
    engine: &'static str,
}

/// The decision for the configured newsroom as stored JSON. With `work`, it
/// adds each rule proposing that work and what every comparison in it read.
pub fn decide(config: &Config, work: Option<&str>) -> Result<String> {
    if !config.newsroom.exists() {
        return Err(Error::new(format!(
            "no newsroom exists at {}; gazette cycle founds one",
            config.newsroom.display()
        )));
    }
    let work = work
        .map(|name| {
            Work::parse(name)
                .ok_or_else(|| Error::new(format!("--work {name:?} names no work of the day")))
        })
        .transpose()?;
    let rules = Rules::compiled()?;
    let record = newsroom::read_record(&config.newsroom)?;
    let snapshot = facts::observe(&Store::new(&config.newsroom), &record)?;
    let decision = if snapshot.cycle.is_some() {
        rules.evaluate(&snapshot)?
    } else {
        Decision::default()
    };
    let report = Report {
        cycle: snapshot.cycle.as_ref(),
        facts: &snapshot.facts,
        rules: RuleFile {
            sha256: rules.sha256(),
            engine: rules::ENGINE,
        },
        proposed: decision.proposals.keys().map(Work::name).collect(),
        fired: decision.fired(),
        role: snapshot.role.as_ref(),
        delivery: snapshot.delivery.as_ref(),
        explanation: work.map(|work| rules.explain(&snapshot, &work)),
    };
    Ok(String::from_utf8(json::to_bytes(&report)).expect("JSON is UTF-8"))
}
