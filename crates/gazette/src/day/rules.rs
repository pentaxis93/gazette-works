//! The one module that touches the rule engine. It takes Gazette's facts and
//! returns Gazette's work requests; it holds no handle on the newsroom, the
//! roles or the publication target.

use super::facts::{Facts, Kind, Snapshot, Value};
use super::work::Work;
use crate::error::{Error, Result};
use crate::json;
use crate::record::Outcome;
use crate::roles::Round;
use rust_rule_engine::engine::rule::{Condition, ConditionExpression, ConditionGroup, Rule};
use rust_rule_engine::{
    ActionType, EngineConfig, Facts as EngineFacts, GRLParser, KnowledgeBase, LogicalOperator,
    Operator, RuleEngineError, RustRuleEngine, Value as EngineValue,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

/// The order of the day, compiled into the binary.
pub const SOURCE: &str = include_str!("../../rules/day.grl");

/// The engine that evaluates it.
pub const ENGINE: &str = "rust-rule-engine 1.21.7";

/// A `no-loop` rule fires in the first engine cycle and the second finds
/// nothing to fire, so an evaluation that reaches this bound is looping.
const MAX_CYCLES: usize = 3;

/// A validated rule file.
pub struct Rules {
    rules: Vec<Compiled>,
    sha256: String,
}

struct Compiled {
    rule: Rule,
    proposal: Proposal,
}

/// The work a rule proposes, built when the file is loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Proposal {
    Work(Work),
    /// `Propose("correct", Correction.id)`.
    Correct,
    /// `Propose("deliver-correction", Correction.id)`.
    DeliverCorrection,
}

impl Proposal {
    fn proposes(&self, work: &Work) -> bool {
        match (self, work) {
            (Proposal::Work(proposed), _) => proposed == work,
            (Proposal::Correct, Work::Correct(_))
            | (Proposal::DeliverCorrection, Work::DeliverCorrection(_)) => true,
            _ => false,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Proposal::Work(work) => work.kind(),
            Proposal::Correct => "correct",
            Proposal::DeliverCorrection => "deliver-correction",
        }
    }
}

/// The work the rules propose for one snapshot, each with the rules that
/// proposed it, in a fixed order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    pub proposals: BTreeMap<Work, Vec<String>>,
}

impl Decision {
    /// The names of the rules that fired, sorted.
    pub fn fired(&self) -> Vec<&str> {
        let names: BTreeSet<&str> = self
            .proposals
            .values()
            .flatten()
            .map(String::as_str)
            .collect();
        names.into_iter().collect()
    }
}

/// One rule's `when` and any correction notice comparison, with the value
/// each comparison read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Explanation {
    pub rule: String,
    pub when: Clause,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Clause {
    Comparison {
        fact: String,
        operator: &'static str,
        literal: Value,
        value: Value,
        held: bool,
    },
    All(Vec<Clause>),
    Any(Vec<Clause>),
}

impl Clause {
    pub fn held(&self) -> bool {
        match self {
            Clause::Comparison { held, .. } => *held,
            Clause::All(clauses) => clauses.iter().all(Clause::held),
            Clause::Any(clauses) => clauses.iter().any(Clause::held),
        }
    }
}

impl Rules {
    /// The compiled `day.grl`.
    pub fn compiled() -> Result<Self> {
        Self::parse(SOURCE)
    }

    /// Parses and validates a rule file, accounting for every character of it.
    pub fn parse(source: &str) -> Result<Self> {
        if quoted_whitespace_would_change(source) {
            return Err(Error::new(
                "day.grl: quoted text contains whitespace the adapter would alter",
            ));
        }
        let mut rules: Vec<Compiled> = Vec::new();
        for block in blocks(source) {
            let rule = GRLParser::parse_rule(&block)
                .map_err(|error| Error::new(format!("day.grl: {error}")))?;
            let refuse =
                |problem: String| Error::new(format!("day.grl: rule {:?}: {problem}", rule.name));
            if !rule.no_loop {
                return Err(refuse("is not no-loop".into()));
            }
            check_conditions(&rule.conditions).map_err(&refuse)?;
            let proposal = proposal(&rule.actions).map_err(&refuse)?;
            let written = write_back(&rule).ok_or_else(|| {
                refuse("uses a construct outside the ones day.grl is written in".into())
            })?;
            if written != block {
                return Err(refuse(format!(
                    "the file holds text the parser did not read; it reads as:\n{written}\nbut the file says:\n{block}"
                )));
            }
            if rules.iter().any(|known| known.rule.name == rule.name) {
                return Err(refuse("is defined twice".into()));
            }
            rules.push(Compiled { rule, proposal });
        }
        if rules.is_empty() {
            return Err(Error::new("day.grl holds no rule"));
        }
        for kind in Work::KINDS {
            if !rules.iter().any(|rule| rule.proposal.kind() == kind) {
                return Err(Error::new(format!("day.grl: no rule proposes {kind}")));
            }
        }
        Ok(Self {
            rules,
            sha256: json::sha256_hex(source.as_bytes()),
        })
    }

    /// The SHA-256 of the rule file.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// The rules' names, in file order.
    pub fn names(&self) -> Vec<&str> {
        self.rules
            .iter()
            .map(|compiled| compiled.rule.name.as_str())
            .collect()
    }

    /// The work the rules propose for `snapshot`: a whole decision, or an error.
    pub fn evaluate(&self, snapshot: &Snapshot) -> Result<Decision> {
        let mut decision = Decision::default();
        for compiled in &self.rules {
            if let Some(work) = fire(&compiled.rule, &snapshot.facts)? {
                decision
                    .proposals
                    .entry(work)
                    .or_default()
                    .push(compiled.rule.name.clone());
            }
        }
        for rules in decision.proposals.values_mut() {
            rules.sort();
        }
        Ok(decision)
    }

    /// Each rule that proposes `work`, with every comparison in its `when`,
    /// the value read and whether it held. Correction work also compares
    /// `Correction.id` with the named notice.
    pub fn explain(&self, snapshot: &Snapshot, work: &Work) -> Vec<Explanation> {
        let facts = engine_facts(&snapshot.facts);
        let values: HashMap<&str, Value> = snapshot.facts.values().into_iter().collect();
        self.rules
            .iter()
            .filter(|compiled| compiled.proposal.proposes(work))
            .map(|compiled| {
                let mut when = clause(&compiled.rule.conditions, &facts, &values);
                if let Work::Correct(notice) | Work::DeliverCorrection(notice) = work {
                    let value = values["Correction.id"].clone();
                    let literal = Value::Text(notice.clone());
                    let comparison = Clause::Comparison {
                        fact: "Correction.id".into(),
                        operator: "==",
                        held: value == literal,
                        literal,
                        value,
                    };
                    when = match when {
                        Clause::All(mut clauses) => {
                            clauses.push(comparison);
                            Clause::All(clauses)
                        }
                        other => Clause::All(vec![other, comparison]),
                    };
                }
                Explanation {
                    rule: compiled.rule.name.clone(),
                    when,
                }
            })
            .collect()
    }
}

/// The file's rules, each on one line with single spaces: comment lines are
/// removed and the rest is split at blank lines.
fn blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in source.lines().chain([""]) {
        if line.trim_start().starts_with("//") {
            continue;
        }
        if line.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(current.join(" "));
                current.clear();
            }
        } else {
            current.extend(line.split_whitespace());
        }
    }
    blocks
}

/// Whether splitting a rule file into normalized lines would change quoted
/// text. A single ASCII space between characters remains unchanged.
fn quoted_whitespace_would_change(source: &str) -> bool {
    let mut quoted = false;
    let mut escaped = false;
    let mut has_content = false;
    let mut pending_space = false;

    for raw_line in source.split_inclusive('\n') {
        let has_newline = raw_line.ends_with('\n');
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        if !quoted && line.trim_start().starts_with("//") {
            continue;
        }
        for character in line.chars() {
            if !quoted {
                if character == '"' {
                    quoted = true;
                    escaped = false;
                    has_content = false;
                    pending_space = false;
                }
                continue;
            }
            if !escaped && character == '"' {
                if pending_space {
                    return true;
                }
                quoted = false;
                continue;
            }
            if !escaped && character == '\\' {
                escaped = true;
                has_content = true;
                continue;
            }
            escaped = false;
            if character.is_whitespace() {
                if character != ' ' || pending_space || !has_content {
                    return true;
                }
                pending_space = true;
            } else {
                has_content = true;
                pending_space = false;
            }
        }
        if has_newline && quoted {
            return true;
        }
    }
    false
}

/// Checks every comparison against the declared facts.
fn check_conditions(group: &ConditionGroup) -> std::result::Result<(), String> {
    match group {
        ConditionGroup::Single(condition) => {
            let fact = field(condition)
                .ok_or_else(|| "its when holds something other than a comparison".to_string())?;
            let kind =
                Facts::kind(fact).ok_or_else(|| format!("{fact} is not a fact of the day"))?;
            let literal = literal(&condition.value)
                .ok_or_else(|| format!("{fact} is compared with something other than a literal"))?;
            if !literal.fits(kind) {
                return Err(format!(
                    "{fact} is compared with {}, which it never holds",
                    written_value(&literal)
                ));
            }
            match (&condition.operator, kind) {
                (Operator::Equal, _) | (Operator::GreaterThan, Kind::Integer) => Ok(()),
                _ => Err(format!(
                    "{fact} is compared with an operator it does not support"
                )),
            }
        }
        ConditionGroup::Compound { left, right, .. } => {
            check_conditions(left)?;
            check_conditions(right)
        }
        _ => Err("its when holds something other than comparisons joined by && and ||".into()),
    }
}

fn field(condition: &Condition) -> Option<&str> {
    match &condition.expression {
        ConditionExpression::Field(name) => Some(name),
        _ => None,
    }
}

fn literal(value: &EngineValue) -> Option<Value> {
    match value {
        EngineValue::Boolean(value) => Some(Value::Boolean(*value)),
        EngineValue::Integer(value) => Some(Value::Integer(*value)),
        EngineValue::String(value) => Some(Value::Text(value.clone())),
        _ => None,
    }
}

/// Builds a rule's one action into the work it proposes.
fn proposal(actions: &[ActionType]) -> std::result::Result<Proposal, String> {
    let [
        ActionType::Custom {
            action_type,
            params,
        },
    ] = actions
    else {
        return Err("its then must be one Propose".into());
    };
    if action_type != "Propose" {
        return Err(format!("its action is {action_type}, not Propose"));
    }
    let argument = |index: usize| params.get(&index.to_string());
    let Some(EngineValue::String(kind)) = argument(0) else {
        return Err("Propose must name a kind of work".into());
    };
    if params.len() > 2 {
        return Err(format!("Propose({kind:?}, …) takes at most two arguments"));
    }
    let round = || match argument(1) {
        Some(EngineValue::Integer(1)) => Ok(Round::First),
        Some(EngineValue::Integer(2)) => Ok(Round::Second),
        _ => Err(format!("Propose({kind:?}, …) needs the round 1 or 2")),
    };
    let correction = || match argument(1) {
        Some(EngineValue::Expression(fact)) if fact == "Correction.id" => Ok(()),
        _ => Err(format!("Propose({kind:?}, …) needs Correction.id")),
    };
    let alone = |work: Work| match argument(1) {
        None => Ok(Proposal::Work(work)),
        Some(_) => Err(format!("Propose({kind:?}) takes no second argument")),
    };
    match kind.as_str() {
        "correct" => correction().map(|()| Proposal::Correct),
        "deliver-correction" => correction().map(|()| Proposal::DeliverCorrection),
        "observe" => alone(Work::Observe),
        "deliver" => alone(Work::Deliver),
        "pitch" => round().map(|round| Proposal::Work(Work::Pitch(round))),
        "meet" => round().map(|round| Proposal::Work(Work::Meet(round))),
        "report" => round().map(|round| Proposal::Work(Work::Report(round))),
        "write" => round().map(|round| Proposal::Work(Work::Write(round))),
        "check" => round().map(|round| Proposal::Work(Work::Check(round))),
        "finish" => round().map(|round| Proposal::Work(Work::Finish(round))),
        "review" => match argument(1) {
            Some(EngineValue::String(outcome)) => match outcome.as_str() {
                "approved" => Ok(Proposal::Work(Work::Review(Outcome::Approved))),
                "hold" => Ok(Proposal::Work(Work::Review(Outcome::Hold))),
                "spike" => Ok(Proposal::Work(Work::Review(Outcome::Spike))),
                other => Err(format!(
                    "Propose(\"review\", {other:?}) is not a review outcome"
                )),
            },
            _ => Err("Propose(\"review\", …) needs approved, hold or spike".into()),
        },
        other => Err(format!("Propose({other:?}) names no kind of work")),
    }
}

/// Writes a parsed rule back out in the one layout `day.grl` uses, or `None`
/// when the rule uses a construct outside it.
fn write_back(rule: &Rule) -> Option<String> {
    let [
        ActionType::Custom {
            action_type,
            params,
        },
    ] = rule.actions.as_slice()
    else {
        return None;
    };
    let mut arguments = Vec::new();
    for index in 0..params.len() {
        arguments.push(match params.get(&index.to_string())? {
            EngineValue::Expression(fact) => fact.clone(),
            other => written_value(&literal(other)?),
        });
    }
    Some(format!(
        "rule {:?} no-loop {} {{ when {} then {action_type}({}); }}",
        rule.name,
        rule.no_loop,
        written_group(&rule.conditions, None)?,
        arguments.join(", ")
    ))
}

fn written_group(group: &ConditionGroup, around: Option<&LogicalOperator>) -> Option<String> {
    match group {
        ConditionGroup::Single(condition) => Some(format!(
            "{} {} {}",
            field(condition)?,
            written_operator(&condition.operator)?,
            written_value(&literal(&condition.value)?)
        )),
        ConditionGroup::Compound {
            left,
            operator,
            right,
        } => {
            let word = match operator {
                LogicalOperator::And => "&&",
                LogicalOperator::Or => "||",
                LogicalOperator::Not => return None,
            };
            let text = format!(
                "{} {word} {}",
                written_group(left, Some(operator))?,
                written_group(right, Some(operator))?
            );
            Some(if around.is_some_and(|around| around != operator) {
                format!("({text})")
            } else {
                text
            })
        }
        _ => None,
    }
}

fn written_operator(operator: &Operator) -> Option<&'static str> {
    match operator {
        Operator::Equal => Some("=="),
        Operator::GreaterThan => Some(">"),
        _ => None,
    }
}

fn written_value(value: &Value) -> String {
    match value {
        Value::Boolean(value) => value.to_string(),
        Value::Integer(value) => value.to_string(),
        Value::Text(value) => format!("{value:?}"),
    }
}

/// A copy of the facts in the engine's form: one object per subject.
fn engine_facts(facts: &Facts) -> EngineFacts {
    let mut subjects: BTreeMap<&str, HashMap<String, EngineValue>> = BTreeMap::new();
    for (name, value) in facts.values() {
        let (subject, attribute) = name.split_once('.').expect("a fact is Subject.attribute");
        let value = match value {
            Value::Boolean(value) => EngineValue::Boolean(value),
            Value::Integer(value) => EngineValue::Integer(value),
            Value::Text(value) => EngineValue::String(value),
        };
        subjects
            .entry(subject)
            .or_default()
            .insert(attribute.to_string(), value);
    }
    let engine = EngineFacts::new();
    for (subject, attributes) in subjects {
        engine.set(subject, EngineValue::Object(attributes));
    }
    engine
}

/// Evaluates one rule in a fresh engine, at a fixed timestamp, over a copy of
/// the facts, and returns the work it proposed.
fn fire(rule: &Rule, facts: &Facts) -> Result<Option<Work>> {
    let refuse = |problem: String| Error::new(format!("day.grl: rule {:?}: {problem}", rule.name));
    let base = KnowledgeBase::new("day");
    base.add_rule(rule.clone())
        .map_err(|error| refuse(error.to_string()))?;
    let mut engine = RustRuleEngine::with_config(
        base,
        EngineConfig {
            max_cycles: MAX_CYCLES,
            timeout: None,
            enable_stats: false,
            debug_mode: false,
        },
    );
    let proposed: Arc<Mutex<Vec<Work>>> = Arc::default();
    let sink = Arc::clone(&proposed);
    engine.register_action_handler("Propose", move |params, _| {
        let work = proposed_work(params)
            .map_err(|message| RuleEngineError::EvaluationError { message })?;
        sink.lock()
            .expect("the proposals are not poisoned")
            .push(work);
        Ok(())
    });
    let result = engine
        .execute_at_time(&engine_facts(facts), Default::default())
        .map_err(|error| refuse(error.to_string()))?;
    if result.cycle_count >= MAX_CYCLES {
        return Err(refuse(format!(
            "was still firing after {MAX_CYCLES} engine cycles"
        )));
    }
    let mut proposed = proposed.lock().expect("the proposals are not poisoned");
    match proposed.len() {
        0 => Ok(None),
        1 => Ok(proposed.pop()),
        count => Err(refuse(format!("proposed {count} pieces of work"))),
    }
}

/// The work a fired `Propose` names, from the arguments the engine resolved.
fn proposed_work(params: &HashMap<String, EngineValue>) -> std::result::Result<Work, String> {
    let name = match (params.get("0"), params.get("1")) {
        (Some(EngineValue::String(kind)), None) => kind.clone(),
        (Some(EngineValue::String(kind)), Some(EngineValue::Integer(round))) => {
            format!("{kind}-{round}")
        }
        (Some(EngineValue::String(kind)), Some(EngineValue::String(argument)))
            if !argument.is_empty() =>
        {
            format!("{kind}-{argument}")
        }
        (Some(EngineValue::String(kind)), Some(EngineValue::String(_))) => {
            return Err(format!("proposed {kind} while no notice is pending"));
        }
        _ => return Err("proposed work the day does not know".into()),
    };
    Work::parse(&name).ok_or_else(|| format!("proposed {name}, which the day does not know"))
}

fn clause(group: &ConditionGroup, facts: &EngineFacts, values: &HashMap<&str, Value>) -> Clause {
    match group {
        ConditionGroup::Compound {
            left,
            operator,
            right,
        } => {
            let mut clauses = Vec::new();
            for side in [left, right] {
                match (clause(side, facts, values), operator) {
                    (Clause::All(inner), LogicalOperator::And)
                    | (Clause::Any(inner), LogicalOperator::Or) => clauses.extend(inner),
                    (other, _) => clauses.push(other),
                }
            }
            match operator {
                LogicalOperator::Or => Clause::Any(clauses),
                _ => Clause::All(clauses),
            }
        }
        ConditionGroup::Single(condition) => {
            let fact = field(condition).expect("a loaded rule compares facts");
            Clause::Comparison {
                fact: fact.to_string(),
                operator: written_operator(&condition.operator)
                    .expect("a loaded rule uses a written operator"),
                literal: literal(&condition.value).expect("a loaded rule compares literals"),
                value: values[fact].clone(),
                held: group.evaluate_with_facts(facts),
            }
        }
        _ => unreachable!("a loaded rule holds only comparisons joined by && and ||"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::facts::Meeting;

    /// A small day: one rule for each kind of work.
    const FIXTURE: &str = r#"// A comment is a whole line.
rule "Correct" no-loop true {
    when
        Cycle.failed == false &&
        Corrections.pending > 0 &&
        Correction.edited == false
    then
        Propose("correct", Correction.id);
}

rule "DeliverCorrection" no-loop true {
    when
        Correction.edited == true
    then
        Propose("deliver-correction", Correction.id);
}

rule "Observe" no-loop true {
    when
        Cycle.failed == false &&
        Corrections.pending == 0 &&
        Observation.done == false
    then
        Propose("observe");
}

rule "Pitch" no-loop true {
    when
        Observation.done == true && Pitch1.done == false
    then
        Propose("pitch", 1);
}

rule "Meet" no-loop true {
    when
        Pitch1.done == true && Meeting1.decision == "none"
    then
        Propose("meet", 1);
}

rule "Report" no-loop true {
    when
        Cycle.failed == false &&
        (Meeting1.decision == "assign" || Meeting2.decision == "assign") &&
        Report1.done == false
    then
        Propose("report", 1);
}

rule "Write" no-loop true {
    when
        Report1.done == true && Draft1.done == false
    then
        Propose("write", 1);
}

rule "Check" no-loop true {
    when
        Draft2.done == true && Check2.done == false
    then
        Propose("check", 2);
}

rule "Finish" no-loop true {
    when
        Check1.done == true && Finish1.decision == "none"
    then
        Propose("finish", 1);
}

rule "Deliver" no-loop true {
    when
        Finish1.decision == "approve" && Story.delivered == false
    then
        Propose("deliver");
}

rule "Review" no-loop true {
    when
        Cycle.failed == true || Meeting1.decision == "hold"
    then
        Propose("review", "hold");
}
"#;

    const ONE_RULE: &str = r#"rule "AlsoObserve" no-loop true {
    when
        Cycle.failed == false && Observation.done == false
    then
        Propose("observe");
}
"#;

    fn snapshot(facts: Facts) -> Snapshot {
        Snapshot {
            facts,
            ..Snapshot::default()
        }
    }

    /// The fixture with one piece of its text replaced.
    fn changed(from: &str, to: &str) -> String {
        assert!(FIXTURE.contains(from), "the fixture holds {from:?}");
        FIXTURE.replacen(from, to, 1)
    }

    fn refusal(source: &str) -> String {
        match Rules::parse(source) {
            Ok(_) => panic!("accepted:\n{source}"),
            Err(error) => error.to_string(),
        }
    }

    /// Runs GRL through the engine as it comes: every parsed rule in one
    /// knowledge base, and a handler that keeps each proposal's first
    /// argument. Returns what the handler saw and each run's count of fired
    /// rules.
    fn engine_alone(
        grl: &str,
        facts: &EngineFacts,
        runs: usize,
    ) -> (Vec<String>, Vec<std::result::Result<usize, String>>) {
        let base = KnowledgeBase::new("probe");
        for rule in GRLParser::parse_rules(grl).unwrap() {
            base.add_rule(rule).unwrap();
        }
        let mut engine = RustRuleEngine::with_config(
            base,
            EngineConfig {
                max_cycles: 7,
                timeout: None,
                enable_stats: false,
                debug_mode: false,
            },
        );
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = Arc::clone(&seen);
        engine.register_action_handler("Propose", move |params, _| {
            sink.lock().unwrap().push(format!("{:?}", params.get("0")));
            Ok(())
        });
        let results = (0..runs)
            .map(|_| {
                engine
                    .execute(facts)
                    .map(|result| result.rules_fired)
                    .map_err(|error| error.to_string())
            })
            .collect();
        let seen = seen.lock().unwrap().clone();
        (seen, results)
    }

    fn story(pairs: &[(&str, EngineValue)]) -> EngineFacts {
        let facts = EngineFacts::new();
        let attributes = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        facts.set("Story", EngineValue::Object(attributes));
        facts
    }

    #[test]
    fn the_engine_is_pinned_to_the_version_the_guards_were_measured_against() {
        let lock = include_str!("../../../../Cargo.lock");
        assert!(
            lock.contains("name = \"rust-rule-engine\"\nversion = \"1.21.7\""),
            "Cargo.lock holds another engine than {ENGINE}"
        );
        let manifest = include_str!("../../../../Cargo.toml");
        assert!(manifest.contains("rust-rule-engine = \"=1.21.7\""));
    }

    /// The compiled `day.grl` with one piece of its text replaced.
    fn day_with(from: &str, to: &str) -> String {
        assert!(SOURCE.contains(from), "day.grl holds {from:?}");
        SOURCE.replacen(from, to, 1)
    }

    #[test]
    fn day_grl_loads_whole() {
        let rules = Rules::compiled().unwrap();
        assert_eq!(rules.names().len(), 19);
        assert_eq!(rules.sha256(), json::sha256_hex(SOURCE.as_bytes()));
    }

    #[test]
    fn day_grl_with_a_stray_line_is_refused_wherever_the_line_goes() {
        let cases = [
            (
                "between two rules",
                day_with(
                    "}\n\nrule \"DeliverTheCorrection\"",
                    "}\n\nthis is not GRL\n\nrule \"DeliverTheCorrection\"",
                ),
            ),
            (
                "straight after a closing brace",
                day_with(
                    "Propose(\"observe\");\n}",
                    "Propose(\"observe\");\n}\nthis is not GRL",
                ),
            ),
            (
                "in a header",
                day_with(
                    "rule \"ObserveTheSeed\" no-loop true",
                    "rule \"ObserveTheSeed\" stray no-loop true",
                ),
            ),
            (
                "in a when",
                day_with(
                    "Pitch1.done == false\n",
                    "Pitch1.done == false\n        stray\n",
                ),
            ),
            (
                "in a then",
                day_with(
                    "Propose(\"deliver\");\n",
                    "Propose(\"deliver\");\n        stray\n",
                ),
            ),
            ("after the last rule", format!("{SOURCE}\njunk {{\n")),
        ];
        for (place, source) in cases {
            let text = refusal(&source);
            assert!(text.starts_with("day.grl: "), "stray text {place}: {text}");
        }
    }

    #[test]
    fn day_grl_with_a_mistyped_comparison_or_unknown_work_is_refused() {
        for (from, to, problem) in [
            (
                "Story.delivered == false",
                "Story.delivered == \"false\"",
                "Story.delivered is compared with \"false\"",
            ),
            (
                "Finish1.decision == \"spike\"",
                "Finish1.decision == \"spiked\"",
                "which it never holds",
            ),
            (
                "Propose(\"observe\")",
                "Propose(\"launch\")",
                "names no kind of work",
            ),
            (
                "Propose(\"finish\", 2)",
                "Propose(\"finish\", 3)",
                "needs the round 1 or 2",
            ),
        ] {
            let text = refusal(&day_with(from, to));
            assert!(text.contains(problem), "{to}: {text}");
        }
    }

    #[test]
    fn a_rule_file_loads_and_proposes_work_for_a_snapshot() {
        let rules = Rules::parse(FIXTURE).unwrap();
        assert_eq!(rules.names().len(), 11);
        assert_eq!(rules.sha256(), json::sha256_hex(FIXTURE.as_bytes()));

        let decision = rules.evaluate(&snapshot(Facts::default())).unwrap();
        assert_eq!(
            decision.proposals,
            BTreeMap::from([(Work::Observe, vec!["Observe".to_string()])])
        );
        assert_eq!(decision.fired(), ["Observe"]);

        let pending = Facts {
            pending: 2,
            correction: "0a1b".into(),
            ..Facts::default()
        };
        let decision = rules.evaluate(&snapshot(pending)).unwrap();
        assert_eq!(
            decision.proposals.into_keys().collect::<Vec<_>>(),
            [Work::Correct("0a1b".into())]
        );
    }

    #[test]
    fn text_that_is_not_grl_is_refused_where_the_engine_parses_no_rule() {
        assert_eq!(GRLParser::parse_rules("this is not GRL").unwrap().len(), 0);
        let trailing = format!("{ONE_RULE} junk junk {{");
        assert_eq!(GRLParser::parse_rules(&trailing).unwrap().len(), 1);

        assert!(refusal("this is not GRL").contains("Invalid GRL rule format"));
        assert!(refusal("").contains("holds no rule"));
        assert!(refusal("// only a comment\n").contains("holds no rule"));
    }

    #[test]
    fn a_stray_line_is_refused_wherever_it_goes() {
        let cases = [
            (
                "between two rules",
                changed(
                    "}\n\nrule \"Observe\"",
                    "}\n\nthis is not GRL\n\nrule \"Observe\"",
                ),
            ),
            (
                "straight after a closing brace",
                changed(
                    "Propose(\"observe\");\n}",
                    "Propose(\"observe\");\n}\nthis is not GRL",
                ),
            ),
            (
                "in a header",
                changed(
                    "rule \"Observe\" no-loop true",
                    "rule \"Observe\" stray no-loop true",
                ),
            ),
            (
                "in a when",
                changed(
                    "Report1.done == false\n",
                    "Report1.done == false\n        stray\n",
                ),
            ),
            (
                "in a then",
                changed(
                    "Propose(\"deliver\");\n",
                    "Propose(\"deliver\");\n        stray\n",
                ),
            ),
            ("after the last rule", format!("{FIXTURE}\njunk {{\n")),
        ];
        for (place, source) in cases {
            assert!(Rules::parse(&source).is_err(), "stray text {place}");
        }
    }

    #[test]
    fn a_rule_file_with_crlf_line_endings_loads_the_same_rules() {
        let crlf = FIXTURE.replace('\n', "\r\n");
        let rules = Rules::parse(&crlf).unwrap();
        assert_eq!(rules.names(), Rules::parse(FIXTURE).unwrap().names());
        let spaced = FIXTURE.replace("}\n\nrule", "}\n  \t\nrule");
        assert_eq!(Rules::parse(&spaced).unwrap().names().len(), 11);
    }

    #[test]
    fn a_rule_file_is_refused_when_quoted_whitespace_would_be_normalized() {
        let double_space = changed("rule \"Observe\"", "rule \"Observe  Today\"");
        assert!(Rules::parse(&double_space).is_err());

        let single_space = changed("rule \"Observe\"", "rule \"Observe Today\"");
        let rules = Rules::parse(&single_space).unwrap();
        assert!(rules.names().contains(&"Observe Today"));
    }

    #[test]
    fn a_comment_at_the_end_of_a_rule_line_is_refused() {
        let source = changed(
            "Propose(\"observe\");",
            "Propose(\"observe\"); // nothing is observed yet",
        );
        assert!(Rules::parse(&source).is_err());
        let source = changed(
            "Corrections.pending == 0 &&",
            "Corrections.pending == 0 && // no notice waits",
        );
        assert!(Rules::parse(&source).is_err());
    }

    #[test]
    fn two_rules_without_a_blank_line_between_them_are_refused() {
        let source = changed("}\n\nrule \"Observe\"", "}\nrule \"Observe\"");
        assert!(Rules::parse(&source).is_err());
    }

    #[test]
    fn a_comparison_with_another_type_is_refused_where_the_engine_never_holds_it() {
        let grl = r#"rule "X" no-loop true { when Story.delivered == "false" then Propose("x"); }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        assert_eq!(engine_alone(grl, &facts, 1).1, [Ok(0)]);

        let text = refusal(&changed(
            "Story.delivered == false",
            "Story.delivered == \"false\"",
        ));
        assert!(
            text.contains("Story.delivered is compared with \"false\""),
            "{text}"
        );
        let text = refusal(&changed(
            "Finish1.decision == \"approve\"",
            "Finish1.decision == \"approved\"",
        ));
        assert!(text.contains("which it never holds"), "{text}");
        let text = refusal(&changed(
            "Corrections.pending == 0",
            "Corrections.pending == false",
        ));
        assert!(text.contains("Corrections.pending"), "{text}");
        let text = refusal(&changed("Draft1.done == false", "Draft1.done > 0"));
        assert!(text.contains("Draft1.done"), "{text}");
    }

    #[test]
    fn a_propose_is_built_into_work_where_the_engine_hands_over_any_arguments() {
        let grl =
            r#"rule "X" no-loop true { when Story.delivered == false then Propose("launch", 7); }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        let (seen, results) = engine_alone(grl, &facts, 1);
        assert_eq!(results, [Ok(1)]);
        assert_eq!(seen, ["Some(String(\"launch\"))"]);

        for (from, to, problem) in [
            (
                "Propose(\"observe\")",
                "Propose(\"launch\")",
                "names no kind of work",
            ),
            (
                "Propose(\"check\", 2)",
                "Propose(\"check\", 3)",
                "needs the round 1 or 2",
            ),
            (
                "Propose(\"deliver\")",
                "Propose(\"deliver\", 1)",
                "takes no second argument",
            ),
            (
                "Propose(\"review\", \"hold\")",
                "Propose(\"review\", \"abandoned\")",
                "is not a review outcome",
            ),
            (
                "Propose(\"correct\", Correction.id)",
                "Propose(\"correct\", Cycle.failed)",
                "needs Correction.id",
            ),
            (
                "Propose(\"correct\", Correction.id)",
                "Propose(\"correct\", \"0a1b\")",
                "needs Correction.id",
            ),
        ] {
            let text = refusal(&changed(from, to));
            assert!(text.contains(problem), "{to}: {text}");
        }
    }

    #[test]
    fn a_rule_without_no_loop_is_refused_where_the_engine_fires_it_to_its_bound() {
        let grl = r#"rule "Loop" { when Story.delivered == false then Propose("x"); }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        let (seen, results) = engine_alone(grl, &facts, 1);
        assert_eq!(results, [Ok(7)]);
        assert_eq!(seen.len(), 7);

        let text = refusal(&changed(
            "rule \"Observe\" no-loop true",
            "rule \"Observe\"",
        ));
        assert!(text.contains("\"Observe\": is not no-loop"), "{text}");

        let mut looping = GRLParser::parse_rule(ONE_RULE).unwrap();
        looping.no_loop = false;
        let error = fire(&looping, &Facts::default()).unwrap_err().to_string();
        assert!(
            error.contains("still firing after 3 engine cycles"),
            "{error}"
        );
    }

    #[test]
    fn each_evaluation_is_fresh_where_the_engine_remembers_what_fired() {
        let grl = r#"rule "X" no-loop true { when Story.delivered == false then Propose("x"); }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        assert_eq!(engine_alone(grl, &facts, 2).1, [Ok(1), Ok(0)]);

        let rules = Rules::parse(FIXTURE).unwrap();
        let first = rules.evaluate(&snapshot(Facts::default())).unwrap();
        let second = rules.evaluate(&snapshot(Facts::default())).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.fired(), ["Observe"]);
    }

    #[test]
    fn a_fact_outside_the_snapshot_is_refused_where_the_engine_reads_it_as_false() {
        let grl = r#"rule "X" no-loop true { when !(Story.running == true) then Propose("x"); }"#;
        assert_eq!(engine_alone(grl, &story(&[]), 1).1, [Ok(1)]);

        let text = refusal(&changed(
            "Story.delivered == false",
            "Story.running == false",
        ));
        assert!(
            text.contains("Story.running is not a fact of the day"),
            "{text}"
        );
        let negated = changed(
            "Observation.done == true && Pitch1.done == false",
            "!(Observation.done == false) && Pitch1.done == false",
        );
        assert!(Rules::parse(&negated).is_err());
    }

    #[test]
    fn a_decision_is_whole_or_an_error_where_the_engine_keeps_earlier_proposals() {
        let grl = r#"rule "X" no-loop true { when Story.delivered == false then Propose("a"); Launch("writer"); }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        let (seen, results) = engine_alone(grl, &facts, 1);
        assert!(results[0].is_err());
        assert_eq!(seen, ["Some(String(\"a\"))"]);

        // This file proposes a correction whether or not a notice is pending,
        // beside a rule that proposes observation from the same facts.
        let source = changed(
            "Corrections.pending > 0 &&\n        Correction.edited == false",
            "Correction.edited == false",
        );
        let rules = Rules::parse(&source).unwrap();
        let error = rules
            .evaluate(&snapshot(Facts::default()))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("\"Correct\"") && error.contains("no notice is pending"),
            "{error}"
        );
    }

    #[test]
    fn only_propose_is_an_action_where_the_engine_lets_a_rule_assign_log_or_call() {
        let grl = r#"rule "X" no-loop true { when Story.delivered == false then Story.delivered = true; }"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        assert_eq!(engine_alone(grl, &facts, 1).1, [Ok(1)]);
        assert_eq!(
            facts.get_nested("Story.delivered"),
            Some(EngineValue::Boolean(true))
        );

        for action in [
            "Story.delivered = true;",
            "Log(\"delivered\");",
            "Story.setDelivered(true);",
            "Launch(\"writer\");",
            "Propose(\"deliver\"); Propose(\"observe\");",
        ] {
            let source = changed("Propose(\"deliver\");", action);
            assert!(Rules::parse(&source).is_err(), "{action}");
        }
    }

    #[test]
    fn proposals_are_a_sorted_set_where_the_engine_passes_duplicates_in_priority_order() {
        let grl = r#"
rule "Low" no-loop true salience 1 { when Story.delivered == false then Propose("low"); }
rule "High" no-loop true salience 9 { when Story.delivered == false then Propose("high"); }
rule "Again" no-loop true { when Story.delivered == false then Propose("high"); }
"#;
        let facts = story(&[("delivered", EngineValue::Boolean(false))]);
        assert_eq!(
            engine_alone(grl, &facts, 1).0,
            [
                "Some(String(\"high\"))",
                "Some(String(\"low\"))",
                "Some(String(\"high\"))"
            ]
        );

        let decision = Rules::parse(&format!("{FIXTURE}\n{ONE_RULE}"))
            .unwrap()
            .evaluate(&snapshot(Facts::default()))
            .unwrap();
        assert_eq!(
            decision.proposals,
            BTreeMap::from([(
                Work::Observe,
                vec!["AlsoObserve".to_string(), "Observe".to_string()]
            )])
        );
        let salient = changed(
            "rule \"Observe\" no-loop true",
            "rule \"Observe\" no-loop true salience 5",
        );
        assert!(Rules::parse(&salient).is_err());
    }

    #[test]
    fn a_rule_file_is_refused_without_unique_names_or_a_rule_for_every_kind_of_work() {
        let twice = format!("{FIXTURE}\n{}", ONE_RULE.replace("AlsoObserve", "Observe"));
        let text = refusal(&twice);
        assert!(text.contains("\"Observe\": is defined twice"), "{text}");
        let text = refusal(ONE_RULE);
        assert!(text.contains("no rule proposes correct"), "{text}");
    }

    #[test]
    fn an_explanation_reports_each_comparison_with_the_value_read() {
        let rules = Rules::parse(FIXTURE).unwrap();
        let facts = Facts {
            observed: true,
            pitched: [true, false],
            meetings: [Meeting::Assign, Meeting::None],
            ..Facts::default()
        };
        let explained = rules.explain(&snapshot(facts), &Work::Report(Round::First));
        assert_eq!(explained.len(), 1);
        assert_eq!(explained[0].rule, "Report");
        assert!(explained[0].when.held());
        assert_eq!(
            serde_json::to_value(&explained[0].when).unwrap(),
            serde_json::json!({"all": [
                {"comparison": {"fact": "Cycle.failed", "operator": "==", "literal": false, "value": false, "held": true}},
                {"any": [
                    {"comparison": {"fact": "Meeting1.decision", "operator": "==", "literal": "assign", "value": "assign", "held": true}},
                    {"comparison": {"fact": "Meeting2.decision", "operator": "==", "literal": "assign", "value": "none", "held": false}}
                ]},
                {"comparison": {"fact": "Report1.done", "operator": "==", "literal": false, "value": false, "held": true}}
            ]})
        );
        let correct = rules.explain(&snapshot(Facts::default()), &Work::Correct("0a1b".into()));
        assert_eq!(correct.len(), 1);
        assert!(!correct[0].when.held());
    }
}
