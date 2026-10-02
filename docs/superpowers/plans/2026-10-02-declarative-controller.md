# Gazette's Declarative Controller Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** State the order of Gazette's newspaper day as rules in one GRL file
that a reader can open and a test can evaluate, run the day from those rules
over recorded outcomes, and give the newsroom `gazette decide`, which shows why
the day is where it is.

**Architecture:** The record stores what each completed piece of work
produced, under the work's name. Each pass of `gazette cycle` observes the
newsroom into a snapshot of typed facts, evaluates `crates/gazette/rules/day.grl`
through one adapter module over `rust-rule-engine`, and dispatches the one
proposed piece of work to its processor, which records its outcome and
returns. The work arrives in seven commits that each keep Gazette working: the
adapter, outcomes recorded beside the stage cursor, the rules, observation,
the rules compared with the cursor across the whole suite, the cut-over, and
the documents.

**Tech Stack:** Rust 1.98.0 (edition 2024); `rust-rule-engine` pinned at
exactly 1.21.7 (its native engine and GRL parser); serde, serde_json, clap,
sha2; the existing `gazette-fakes` test doubles.

**Spec:** `docs/superpowers/specs/2026-10-02-declarative-controller-design.md`.
Read it before any task; this plan argues from it and names where it refines
it.

## Global Constraints

- Checks that pass at the end of every task, run from the repository root: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. The whole suite takes about four minutes.
- Build with little disk: `export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/mnt/scratch/work/gazette-declarative-controller/target` before every `cargo` command. The root disk has little room; the target directory lives under the workspace's scratch directory. Add `--offline` when the registry cannot be reached; `rust-rule-engine` 1.21.7 and its dependencies are in the local registry cache.
- `rust-rule-engine` is pinned as `"=1.21.7"`. Only `crates/gazette/src/day/rules.rs` names `rust_rule_engine`. The engine's workflow, agenda-group, streaming, backward-chaining, plugin and RETE features are unused.
- One commit per task, in task order. The spec's order of work is the commit order: Task 1 is step 1, Task 2 is step 2, Tasks 3 to 5 are step 3, Task 6 is step 4 and Task 7 is step 5.
- A code block headed by a path is a whole file: create or replace the file with exactly that content. A `diff` block is a unified diff against the state the preceding task leaves: apply it by saving it under the scratch directory and running `git apply <file>`, or by editing the file to match. Every block is in rustfmt's layout.
- Applied in order to commit `69445a6`, each task's blocks pass the three checks. When a step fails, look first for a difference between the file and the block, then for a base that has moved; change the design only after both are ruled out, and report the change.
- Each test is run and seen to fail for the reason its step names before the code that satisfies it exists. Where a step says a test passes before and after, it characterizes behaviour the change must keep.
- Task names, attempt directories, saved inputs and every file under `work/` keep their paths. The inputs each role receives are unchanged, label for label and value for value.
- Stored JSON has one form, `gazette::json::to_bytes`. An outcome is written in one replacement of `record.json` through `Newsroom::update`.
- A refused input or failed step prints `gazette: <reason>` on standard error and exits 2. `gazette cycle` exits 0 when the review closed the cycle or the cycle was complete, and 1 when a delivery is pending, uncertain, blocked or in flight.
- All repository text is public copy, governed by `AGENTS.md`: comments, messages, documents and commit messages state what is here and what it does, for a reader who knows nothing of its history.
- Commit with the message each task gives. The repository's git identity is configured.

## Review Focus

These five conditions follow from the spec, and no test the spec lists names
them. Each line's test is in the task that owns the code.

- **A rule file saved with CRLF line endings, or with spaces on its blank lines**: it loads the same rules as the file with plain newlines. Test `a_rule_file_with_crlf_line_endings_loads_the_same_rules` in Task 1.
- **A comment at the end of a rule's line**: the file is refused, because a comment is a whole line and every other character must be accounted for. Test `a_comment_at_the_end_of_a_rule_line_is_refused` in Task 1.
- **An outcome recorded under a name that is no work of the day**: observation refuses the record by that name instead of ignoring the entry. The `launch-1` case of `an_outcome_without_the_outcome_it_was_made_from_is_refused` in Task 4.
- **A cycle that observation refuses**, such as one whose approved candidate was changed: `gazette abandon` still ends it, so the newsroom is never left with a cycle it can neither run nor abandon. Test `a_cycle_that_can_no_longer_be_observed_can_still_be_abandoned` in Task 6.
- **A reader's editor whose hand-over failed, in a command stopped before the cycle closed**: running the cycle again launches no role and carries the review's failure into the result. Test `a_failed_review_stopped_before_the_close_is_carried_into_the_result` in Task 6.

## Refinements of the spec

The plan settles these details the spec leaves open; each is recorded once
here so reviewers judge it once.

1. **Work names.** A piece of work is named `observe`, `pitch-1` … `finish-2`, `deliver`, `correct-<notice>`, `deliver-correction-<notice>` and `review-approved`, `review-hold` or `review-spike`. Outcomes are recorded under the first four forms; `--work` accepts all of them.
2. **One engine per rule.** The engine's action handler is not told which rule fired, and the engine's callback that is told evaluates at the wall clock. The adapter therefore evaluates each rule in its own fresh engine at a fixed timestamp, which attributes every proposal to its rule and keeps the engine's memory of `no-loop` firings out of the next evaluation.
3. **The fixed timestamp** is the engine's default timestamp value, the Unix epoch, passed to `execute_at_time`. The adapter names no date type.
4. **The guard tests' rule file.** Step 1 lands the adapter before `day.grl` exists, so its guard tests load a small rule file kept in the test module, with one rule for each kind of work. The tests the spec lists under "The whole source" run against the complete `day.grl` in Task 3.
5. **Operators.** A rule compares a fact with `==`, and an integer fact also with `>`. `day.grl` needs no other.
6. **One write for outcome and cursor.** While the stage cursor still drives the day (Tasks 2 to 5), a stage returns its outcome together with its successor, and the loop saves both in one replacement of the record. The comparison in Task 5 then never meets a record whose cursor and outcomes disagree.
7. **What the comparison checks** is stated stage by stage in Task 5.
8. **Step 3 in three commits.** The rules (Task 3), observation (Task 4) and the comparison with `gazette decide` (Task 5) are separate commits in that order, each passing the checks.
9. **`gazette abandon` reads recorded outcomes and the record's operational state directly.** It does not run observation's checks, so a cycle observation refuses can still be abandoned. Its refusals are the ones it has.
10. **Tests that read the cursor.** The spec changes tests that construct a `stage` by hand. Four more assertions read `record.cycle.stage`; in Task 6 they read `done` instead, asserting the same state.
11. **Every pending notice is checked.** Observation refuses when any pending correction names a story with no delivered version.
12. **`decide`'s fields** are `cycle`, `facts`, `rules` (`sha256`, `engine`), `proposed`, `fired`, `role` (the saved role's task and whether it is live), `delivery` (the recorded delivery's action and status) and, with `--work`, `explanation`. A `when` is reported as nested `all` and `any` groups of `comparison` entries.
13. **The record of another version.** A record whose active cycle carries a `stage` is refused before parsing with a message that names `stage`. A version that keeps a `stage` refuses `done` through the record's unknown-field check.
14. **Acceptance 3, the live cycle on a fresh newsroom,** is outside these tasks. It resets the public site and spends real role invocations, so the session that supervises the work runs it once the tasks are complete. Task 7 ends with acceptance 1 and 2 verified.

## Design research

The spec's design research stands: Burns on idempotency, Ford and others on
workflow state, Newman on the parallel run and Khononov on the process
manager. One passage was read for the order of the commits.

Neal Ford, Rebecca Parsons, Patrick Kua and Pramod Sadalage, *Building
Evolutionary Architectures*, 2nd edition (O'Reilly, 2022),
`buildingevolutionaryarchitectures2ndedition.epub`, SHA-256 `c5ff5ad9`.
`OEBPS/ch06.html#idm45887149045424`, "Shared Database Integration", read in
full. The authors describe the Expand/Contract pattern: "developers have a
starting state and an ending state, maintaining both the old and new states
during the transition", and call it "a subset of a pattern called Parallel
Change, a broad pattern used to safely implement backward-incompatible changes
to an interface." Their case is a database column shared by several
applications. Tasks 2 to 5 are the expanded state: the record carries both the
cursor and the outcomes, written together. Task 6 contracts it.

## File structure

| File | Responsibility | Task |
| --- | --- | --- |
| `crates/gazette/src/day/work.rs` | `Work`: the pieces of work, their names and kinds | 1 |
| `crates/gazette/src/day/facts.rs` | `Facts`, their declared types and `Snapshot`; `observe` | 1, 4 |
| `crates/gazette/src/day/rules.rs` | The adapter: `Rules`, `Decision`, `Explanation`; the only module naming the engine | 1, 3 |
| `crates/gazette/src/record.rs` | `Done` and its decisions; then `ActiveCycle` without `Stage`, with accessors over `done` | 2, 6 |
| `crates/gazette/src/publish/candidate.rs` | `sealed` and `verify` for a recorded candidate | 2, 4 |
| `crates/gazette/rules/day.grl` | The order of the day | 3 |
| `crates/gazette/src/day/decide.rs` | `gazette decide` | 5 |
| `crates/gazette/src/day/mod.rs` | The comparison; then the controller and dispatcher | 2, 5, 6 |
| `crates/gazette/src/day/corrections.rs` … `review.rs` | Stage functions that return outcomes; then processors | 2, 6 |
| `crates/gazette/src/day/abandon.rs` | Abandonment's guards over `done` | 6 |
| `crates/gazette/src/newsroom.rs` | Refusal of a record that carries a `stage` | 6 |
| `crates/gazette/src/cli.rs` | The `decide` command | 5 |
| `crates/gazette/tests/outcomes.rs` | Outcomes in the record | 2, 5, 6 |
| `crates/gazette/tests/decisions.rs` | The day, branch by branch, over snapshots | 3 |
| `crates/gazette/tests/facts.rs` | Observation over a newsroom on disk | 4 |
| `crates/gazette/tests/decide.rs` | `gazette decide` through the binary | 5 |
| `crates/gazette/tests/controller.rs` | The controller with changed rule files | 6 |
| `docs/gazette-controller.md` and three edited documents | The controller explained | 7 |

---

### Task 1: The adapter and its guards

Spec step 1, "Qualify". The adapter loads a rule file, refuses everything the
adapter table names, evaluates a snapshot and explains a rule. Nothing in the
day calls it yet.

**Files:**
- Modify: `Cargo.toml`, `crates/gazette/Cargo.toml`, `Cargo.lock`
- Modify: `crates/gazette/src/roles.rs`, `crates/gazette/src/record.rs` (one derive each)
- Modify: `crates/gazette/src/day/mod.rs`
- Create: `crates/gazette/src/day/work.rs`, `crates/gazette/src/day/facts.rs`, `crates/gazette/src/day/rules.rs`

**Interfaces:**
- Consumes: `crate::error::{Error, Result}`, `crate::json::sha256_hex`, `crate::record::{Outcome, DeliveryStatus}`, `crate::roles::Round`, `crate::ids::CycleId`.
- Produces:
  - `day::work::Work` (`Correct(String)`, `DeliverCorrection(String)`, `Observe`, `Pitch(Round)`, `Meet(Round)`, `Report(Round)`, `Write(Round)`, `Check(Round)`, `Finish(Round)`, `Deliver`, `Review(Outcome)`), deriving `Clone, Debug, PartialEq, Eq, PartialOrd, Ord`, with `Work::KINDS: [&'static str; 11]`, `kind(&self) -> &'static str`, `name(&self) -> String`, `Work::parse(&str) -> Option<Work>` and `Display`.
  - `day::facts::{Facts, Meeting, Finish, Kind, Value, Snapshot, SavedRole, RecordedDelivery}`. `Facts` has public fields `failed: bool`, `pending: u32`, `correction: String`, `edited: bool`, `observed: bool`, `pitched`, `reported`, `drafted`, `checked: [bool; 2]`, `meetings: [Meeting; 2]`, `finishes: [Finish; 2]`, `delivered: bool`; `Facts::DECLARED`, `Facts::kind(&str) -> Option<Kind>`, `Facts::values(&self) -> Vec<(&'static str, Value)>`; it derives `Default` and serializes as a map of fact names. `Snapshot { cycle: Option<CycleId>, facts: Facts, role: Option<SavedRole>, delivery: Option<RecordedDelivery> }` derives `Default`.
  - `day::rules::{Rules, Decision, Explanation, Clause, ENGINE}`: `Rules::parse(&str) -> Result<Rules>`, `Rules::sha256(&self) -> &str`, `Rules::names(&self) -> Vec<&str>`, `Rules::evaluate(&self, &Snapshot) -> Result<Decision>`, `Rules::explain(&self, &Snapshot, &Work) -> Vec<Explanation>`; `Decision { proposals: BTreeMap<Work, Vec<String>> }` with `fired(&self) -> Vec<&str>`; `Clause::held(&self) -> bool`.
  - Re-exports `gazette::day::{Facts, Snapshot, Rules, Work}`.

- [ ] **Step 1: Pin the engine**

```diff
diff --git a/Cargo.toml b/Cargo.toml
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -18,6 +18,7 @@ maud = "0.27"
 png = "0.18"
 rcgen = { version = "0.14", default-features = false, features = ["crypto", "pem", "ring"] }
 reqwest = { version = "0.12", default-features = false, features = ["blocking", "rustls-tls-native-roots"] }
+rust-rule-engine = "=1.21.7"
 rustls = { version = "0.23", default-features = false, features = ["ring", "std", "tls12"] }
 serde = { version = "1", features = ["derive"] }
 serde_json = "1"
diff --git a/crates/gazette/Cargo.toml b/crates/gazette/Cargo.toml
--- a/crates/gazette/Cargo.toml
+++ b/crates/gazette/Cargo.toml
@@ -23,6 +23,7 @@ serde_json.workspace = true
 sha2.workspace = true
 thiserror.workspace = true
 reqwest.workspace = true
+rust-rule-engine.workspace = true
 toml.workspace = true
 tempfile.workspace = true
 tar.workspace = true
```

Run: `cargo build -p gazette`
Expected: it compiles, and `Cargo.lock` gains `rust-rule-engine` 1.21.7 with `chrono`, `nom`, `rexile` and their dependencies.

- [ ] **Step 2: Order rounds and outcomes, and declare the modules**

`Work` is a map key, so `Round` and `Outcome` are ordered.

```diff
diff --git a/crates/gazette/src/day/mod.rs b/crates/gazette/src/day/mod.rs
--- a/crates/gazette/src/day/mod.rs
+++ b/crates/gazette/src/day/mod.rs
@@ -5,13 +5,16 @@
 mod abandon;
 mod corrections;
 mod delivering;
+pub mod facts;
 mod finishing;
 mod meeting;
 mod observing;
 mod pitching;
 mod reporting;
 mod review;
+pub mod rules;
 mod standards;
+pub mod work;
 mod writing;
 
 use crate::bindings::Bindings;
@@ -28,6 +31,9 @@ use std::fs;
 use std::io::ErrorKind;
 
 pub use abandon::abandon;
+pub use facts::{Facts, Snapshot};
+pub use rules::Rules;
+pub use work::Work;
 
 #[allow(
     clippy::large_enum_variant,
diff --git a/crates/gazette/src/record.rs b/crates/gazette/src/record.rs
--- a/crates/gazette/src/record.rs
+++ b/crates/gazette/src/record.rs
@@ -197,7 +197,7 @@ pub struct SendBack {
     pub page: Ref,
 }
 
-#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
 #[serde(rename_all = "snake_case")]
 pub enum Outcome {
     Approved,
diff --git a/crates/gazette/src/roles.rs b/crates/gazette/src/roles.rs
--- a/crates/gazette/src/roles.rs
+++ b/crates/gazette/src/roles.rs
@@ -89,7 +89,7 @@ impl TaskKind {
 }
 
 /// A stage's first pass, or its one return after a send-back.
-#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
+#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
 #[serde(rename_all = "snake_case")]
 pub enum Round {
     First,
```

- [ ] **Step 3: Create `work.rs` and `facts.rs`, each with its test**

`crates/gazette/src/day/work.rs`:

```rust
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
```

`crates/gazette/src/day/facts.rs`:

```rust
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
```

- [ ] **Step 4: Write the adapter's failing tests**

Create `crates/gazette/src/day/rules.rs` holding only this test module. Each
test whose name contains `where_the_engine` first shows the engine's own
behaviour through `engine_alone`, then the adapter's answer to it.

```rust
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
```

- [ ] **Step 5: Run the tests to see them fail**

Run: `cargo test -p gazette --lib day::`
Expected: the build fails with unresolved names in `day/rules.rs`, among them `Rules`, `Facts`, `EngineFacts` and `fire`.

- [ ] **Step 6: Write the adapter**

Put this above the test module in `crates/gazette/src/day/rules.rs`.

```rust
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

/// One rule's `when`, with the value each comparison read.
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
    /// Parses and validates a rule file, accounting for every character of it.
    pub fn parse(source: &str) -> Result<Self> {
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
    /// the value read and whether it held.
    pub fn explain(&self, snapshot: &Snapshot, work: &Work) -> Vec<Explanation> {
        let facts = engine_facts(&snapshot.facts);
        let values: HashMap<&str, Value> = snapshot.facts.values().into_iter().collect();
        self.rules
            .iter()
            .filter(|compiled| compiled.proposal.proposes(work))
            .map(|compiled| Explanation {
                rule: compiled.rule.name.clone(),
                when: clause(&compiled.rule.conditions, &facts, &values),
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
```

- [ ] **Step 7: Run the tests to see them pass**

Run: `cargo test -p gazette --lib day::`
Expected: 28 tests pass, 17 of them in `day::rules::tests`.

- [ ] **Step 8: Run the three checks and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add Cargo.toml Cargo.lock crates/gazette
git commit -m "Evaluate rule files through a guarded adapter over rust-rule-engine 1.21.7"
```

---

### Task 2: Outcomes in the record

Spec step 2, "Record outcomes". Every stage function returns what its work
produced, and the loop saves it under the work's name in the same write that
moves the cursor.

**Files:**
- Create: `crates/gazette/tests/outcomes.rs`
- Modify: `crates/gazette/src/record.rs`, `crates/gazette/src/publish/candidate.rs`
- Modify: `crates/gazette/src/day/mod.rs` and the stage functions `corrections.rs`, `observing.rs`, `pitching.rs`, `meeting.rs`, `reporting.rs`, `writing.rs`, `standards.rs`, `finishing.rs`, `delivering.rs`

**Interfaces:**
- Consumes: `day::Work` and `Work::name` from Task 1.
- Produces:
  - `record::Done`, serialized with a `work` tag: `Correct { candidate: Sealed }`, `Observe { baseline: Ref, comparison: Ref }`, `Pitch { output: Ref, files: Vec<String> }`, `Meet { meeting: Ref, decision: MeetingOutcome }`, `Report { reporting: Ref, held_sources: Vec<Ref> }`, `Write { article: Ref, page: Ref, note: Option<Ref> }`, `Check { findings: Ref }`, `Finish { note: Ref, decision: FinishOutcome }`, `Deliver { receipt: Ref }`.
  - `record::MeetingOutcome` (`Assign { pitch: Ref }`, `SendBack {}`, `Hold {}`) and `record::FinishOutcome` (`Approve { candidate: Sealed }`, `SendBack { target: SendBackTarget, article: Ref, page: Ref }`, `Spike {}`), each with a `decision` tag.
  - `record::Sealed { reference: Ref, sha256: String }`, whose `reference` serializes as `ref`.
  - `ActiveCycle::done: BTreeMap<String, Done>`.
  - `publish::candidate::sealed(store: &Store, selection: &Ref) -> Result<Sealed>`.
  - `day::Step::Done(Work, Done, Stage)`.

The outcome recorded for each piece of work:

| Work | `done` key | Recorded when |
| --- | --- | --- |
| the editor's correction | `correct-<notice>` | the corrected article is sealed as a candidate |
| observation | `observe` | the baseline is read back |
| pitches | `pitch-1`, `pitch-2` | the pitch hand-over is accepted |
| the meeting | `meet-1`, `meet-2` | the meeting hand-over is accepted |
| reporting | `report-1`, `report-2` | the sources are held and the beat note replaced |
| writing | `write-1`, `write-2` | the writer's hand-over is accepted |
| standards | `check-1`, `check-2` | the findings are accepted |
| the finish | `finish-1`, `finish-2` | the decision is accepted, and an approved article is sealed |
| delivery | `deliver` | coverage records the verified delivery |

A corrected page's delivery stays recorded in `corrections/resolved/<notice>.json`
and the review's completion in the cycle's result, so those two stages return
`Step::Next` and `Step::Stop` as they do now.

- [ ] **Step 1: Write the failing tests**

`crates/gazette/tests/outcomes.rs`:

```rust
//! Each completed piece of work leaves its outcome in the record.

mod support;

use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn names(done: &Value) -> Vec<&str> {
    done.as_object()
        .expect("done is a map")
        .keys()
        .map(String::as_str)
        .collect()
}

/// Runs the cycle until its delivery finds the target busy.
fn stop_before_delivery(world: &World, cycle: &str) -> Value {
    world.faults(json!({"in_flight": true}));
    let output = world.cycle(cycle);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    world.record()["cycle"]["done"].clone()
}

#[test]
fn an_approved_story_has_an_outcome_for_each_piece_of_work_before_delivery() {
    let world = World::new();
    let done = stop_before_delivery(&world, CYCLE);
    assert_eq!(
        names(&done),
        [
            "check-1", "finish-1", "meet-1", "observe", "pitch-1", "report-1", "write-1"
        ]
    );
    assert_eq!(done["observe"]["work"], "observe");
    assert!(
        done["observe"]["baseline"]
            .as_str()
            .unwrap()
            .starts_with("baselines/")
    );
    assert_eq!(
        done["pitch-1"]["files"],
        json!(["pitch-a.md", "pitch-b.md"])
    );
    assert_eq!(done["meet-1"]["decision"]["decision"], "assign");
    assert!(
        done["meet-1"]["decision"]["pitch"]
            .as_str()
            .unwrap()
            .ends_with("reporter-pitch-1/attempt-1/output/pitches/pitch-a.md")
    );
    assert_eq!(
        done["report-1"]["held_sources"].as_array().unwrap().len(),
        1
    );
    assert!(
        done["write-1"]["page"]
            .as_str()
            .unwrap()
            .ends_with(&format!("preview/stories/{CYCLE}/index.html"))
    );
    assert!(done["write-1"]["note"].is_null());
    assert!(
        done["check-1"]["findings"]
            .as_str()
            .unwrap()
            .ends_with("findings.md")
    );
    let finish = &done["finish-1"];
    assert_eq!(finish["decision"]["decision"], "approve");
    let candidate = finish["decision"]["candidate"]["ref"].as_str().unwrap();
    assert!(candidate.starts_with("publications/candidates/story-"));
    assert_eq!(
        finish["decision"]["candidate"]["sha256"],
        gazette::json::sha256_hex(&world.read(candidate))
    );
}

#[test]
fn a_send_back_leaves_both_rounds_and_what_was_sent_back() {
    let world = World::new();
    world.plan(json!({
        "editor-meeting": ["send_back", "default"],
        "editor-finish": ["send_reporter", "default"]
    }));
    let done = stop_before_delivery(&world, CYCLE);
    assert_eq!(
        names(&done),
        [
            "check-1", "check-2", "finish-1", "finish-2", "meet-1", "meet-2", "observe", "pitch-1",
            "pitch-2", "report-1", "report-2", "write-1", "write-2"
        ]
    );
    assert_eq!(done["meet-1"]["decision"], json!({"decision": "send_back"}));
    assert_eq!(done["meet-2"]["decision"]["decision"], "assign");
    let sent = &done["finish-1"]["decision"];
    assert_eq!(sent["decision"], "send_back");
    assert_eq!(sent["target"], "reporter");
    assert!(
        sent["article"]
            .as_str()
            .unwrap()
            .ends_with("editor-finish-1/attempt-1/output/article.json")
    );
    assert!(
        done["report-2"]["held_sources"].as_array().unwrap().len()
            >= done["report-1"]["held_sources"].as_array().unwrap().len()
    );
    assert_eq!(done["finish-2"]["decision"]["decision"], "approve");
}

#[test]
fn a_hold_and_a_spike_are_recorded_as_decisions() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    assert_eq!(
        world.record()["cycle"]["done"]["meet-1"]["decision"],
        json!({"decision": "hold"})
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());

    let world = World::new();
    world.plan(json!({"editor-finish": "spike", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    assert_eq!(
        world.record()["cycle"]["done"]["finish-1"]["decision"],
        json!({"decision": "spike"})
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn a_correction_records_its_sealed_candidate_and_a_delivery_its_receipt() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "wait"]}));
    succeeded(&world.cycle(CYCLE));
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
    let done = world.record()["cycle"]["done"].clone();
    let [name] = names(&done)[..] else {
        panic!("one outcome is recorded: {done}");
    };
    assert!(name.starts_with("correct-"), "{name}");
    let candidate = &done[name]["candidate"];
    assert_eq!(
        candidate["sha256"],
        gazette::json::sha256_hex(&world.read(candidate["ref"].as_str().unwrap()))
    );

    world.target.clear();
    let mut coordinator = world.spawn_cycle("2026-10-02");
    world.wait_for_state("readers-editor.started");
    let record = world.record();
    assert_eq!(record["cycle"]["done"]["deliver"]["work"], "deliver");
    assert_eq!(
        record["cycle"]["done"]["deliver"]["receipt"],
        record["last_receipt"]
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p gazette --test outcomes`
Expected: all four fail. The record's cycle has no `done`: `done is a map` in the first two and the last, and a null where a decision is expected in the third.

- [ ] **Step 3: Add the outcome types and seal a candidate**

The diff adds `Done`, its decisions and `Sealed` to the record, `done` to the
active cycle, a round-trip test, and `candidate::sealed`.

```diff
diff --git a/crates/gazette/src/publish/candidate.rs b/crates/gazette/src/publish/candidate.rs
--- a/crates/gazette/src/publish/candidate.rs
+++ b/crates/gazette/src/publish/candidate.rs
@@ -5,6 +5,7 @@ use crate::coverage::VersionKind;
 use crate::error::{Error, Result};
 use crate::ids::{CycleId, StoryId};
 use crate::json;
+use crate::record::Sealed;
 use crate::store::{Ref, Store};
 use serde::{Deserialize, Serialize};
 
@@ -79,3 +80,13 @@ pub fn load(store: &Store, selection: &Ref) -> Result<(Candidate, String)> {
     }
     Ok((candidate, json::sha256_hex(&bytes)))
 }
+
+/// The candidate at `selection` with the SHA-256 of its `candidate.json`, as
+/// an outcome records it.
+pub fn sealed(store: &Store, selection: &Ref) -> Result<Sealed> {
+    let (_, sha256) = load(store, selection)?;
+    Ok(Sealed {
+        reference: selection.clone(),
+        sha256,
+    })
+}
diff --git a/crates/gazette/src/record.rs b/crates/gazette/src/record.rs
--- a/crates/gazette/src/record.rs
+++ b/crates/gazette/src/record.rs
@@ -1,6 +1,8 @@
 //! The newsroom record and every fact the day stores in it. A stage can only
 //! be constructed with the facts it needs, so a stage never finds one missing.
+//! Each completed piece of work leaves its outcome under the work's name.
 
+use crate::handover::SendBackTarget;
 use crate::ids::{CycleId, StoryId};
 use crate::roles::Round;
 use crate::store::Ref;
@@ -34,6 +36,8 @@ pub struct ActiveCycle {
     pub invocation: Option<Invocation>,
     /// Each settled task's accepted output or failure.
     pub tasks: BTreeMap<String, TaskResult>,
+    /// What each completed piece of work produced, keyed by the work's name.
+    pub done: BTreeMap<String, Done>,
 }
 
 impl ActiveCycle {
@@ -43,10 +47,84 @@ impl ActiveCycle {
             stage: Stage::Corrections {},
             invocation: None,
             tasks: BTreeMap::new(),
+            done: BTreeMap::new(),
         }
     }
 }
 
+/// What a completed piece of work produced. It is recorded once the work's
+/// hand-over was accepted and its effects were applied.
+#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
+#[serde(tag = "work", rename_all = "snake_case", deny_unknown_fields)]
+pub enum Done {
+    /// `correct-<notice>`: the delivery candidate for the corrected article.
+    Correct { candidate: Sealed },
+    /// `observe`: the baseline and its comparison.
+    Observe { baseline: Ref, comparison: Ref },
+    /// `pitch-1`, `pitch-2`: the pitch output and the pitch files in it.
+    Pitch { output: Ref, files: Vec<String> },
+    /// `meet-1`, `meet-2`: the meeting account and what it decided.
+    Meet {
+        meeting: Ref,
+        decision: MeetingOutcome,
+    },
+    /// `report-1`, `report-2`: the reporting and every source descriptor held
+    /// so far, in the order they were held.
+    Report {
+        reporting: Ref,
+        held_sources: Vec<Ref>,
+    },
+    /// `write-1`, `write-2`: the article, its page and the writer's note.
+    Write {
+        article: Ref,
+        page: Ref,
+        note: Option<Ref>,
+    },
+    /// `check-1`, `check-2`: the findings.
+    Check { findings: Ref },
+    /// `finish-1`, `finish-2`: the finishing note and what it decided.
+    Finish { note: Ref, decision: FinishOutcome },
+    /// `deliver`: the receipt.
+    Deliver { receipt: Ref },
+}
+
+#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
+#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
+pub enum MeetingOutcome {
+    /// The assigned pitch.
+    Assign {
+        pitch: Ref,
+    },
+    SendBack {},
+    Hold {},
+}
+
+#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
+#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
+pub enum FinishOutcome {
+    /// The delivery candidate sealed from the approved article.
+    Approve {
+        candidate: Sealed,
+    },
+    /// The article and page sent back with the note.
+    SendBack {
+        target: SendBackTarget,
+        article: Ref,
+        page: Ref,
+    },
+    Spike {},
+}
+
+/// A delivery candidate and the SHA-256 of its `candidate.json`, so the bytes
+/// an approval covers stay tied to the approval.
+#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(deny_unknown_fields)]
+pub struct Sealed {
+    #[serde(rename = "ref")]
+    pub reference: Ref,
+    pub sha256: String,
+}
+
 /// The launched attempt of a task, saved before its launch.
 #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
 #[serde(deny_unknown_fields)]
@@ -299,4 +377,47 @@ mod tests {
         assert!(serde_json::from_str::<Stage>(r#"{"stage":"observing","x":1}"#).is_err());
         assert!(serde_json::from_str::<Stage>(r#"{"stage":"meeting"}"#).is_err());
     }
+
+    #[test]
+    fn an_outcome_round_trips_under_its_works_name() {
+        let done = BTreeMap::from([
+            (
+                "meet-1".to_string(),
+                Done::Meet {
+                    meeting: r("work/c/tasks/editor-meeting-1/attempt-1/output/meeting.md"),
+                    decision: MeetingOutcome::Assign {
+                        pitch: r("work/c/tasks/reporter-pitch-1/attempt-1/output/pitches/a.md"),
+                    },
+                },
+            ),
+            (
+                "finish-1".to_string(),
+                Done::Finish {
+                    note: r("work/c/tasks/editor-finish-1/attempt-1/output/finish.md"),
+                    decision: FinishOutcome::Approve {
+                        candidate: Sealed {
+                            reference: r("publications/candidates/story-0a1b/candidate.json"),
+                            sha256: "ab".repeat(32),
+                        },
+                    },
+                },
+            ),
+        ]);
+        let bytes = crate::json::to_bytes(&done);
+        let text = String::from_utf8_lossy(&bytes);
+        assert!(text.contains("\"work\": \"finish\""), "{text}");
+        assert!(text.contains("\"decision\": \"approve\""), "{text}");
+        assert!(
+            text.contains("\"ref\": \"publications/candidates/"),
+            "{text}"
+        );
+        assert_eq!(
+            serde_json::from_slice::<BTreeMap<String, Done>>(&bytes).unwrap(),
+            done
+        );
+        assert!(serde_json::from_str::<Done>(r#"{"work":"check"}"#).is_err());
+        assert!(
+            serde_json::from_str::<Done>(r#"{"work":"deliver","receipt":"r.json","x":1}"#).is_err()
+        );
+    }
 }
```

- [ ] **Step 4: Save an outcome with its successor**

```diff
diff --git a/crates/gazette/src/day/mod.rs b/crates/gazette/src/day/mod.rs
--- a/crates/gazette/src/day/mod.rs
+++ b/crates/gazette/src/day/mod.rs
@@ -1,6 +1,6 @@
 //! The newspaper day. Each stage is one function that owns its hand-over
 //! paths, its acceptance and its successor; the loop saves each successor
-//! before running it.
+//! before running it, together with the outcome of the work just completed.
 
 mod abandon;
 mod corrections;
@@ -23,7 +23,7 @@ use crate::error::{Error, Result};
 use crate::ids::{CycleId, StoryId};
 use crate::newsroom::Newsroom;
 use crate::preflight;
-use crate::record::{ActiveCycle, CycleResult, Observed, Outcome, Stage};
+use crate::record::{ActiveCycle, CycleResult, Done, Observed, Outcome, Stage};
 use crate::store::{Ref, Store};
 use crate::tasks::{Day, Edges};
 use agent_launch::Interrupt;
@@ -40,7 +40,11 @@ pub use work::Work;
     reason = "a step is consumed as soon as it is returned"
 )]
 pub enum Step {
+    /// The day moves on without a piece of work having completed.
     Next(Stage),
+    /// A piece of work completed: its outcome and the next stage are saved
+    /// in one replacement of the record.
+    Done(Work, Done, Stage),
     Stop(u8),
 }
 
@@ -80,6 +84,12 @@ pub fn run(day: &mut Day) -> Result<u8> {
                     cycle.stage = next;
                 }
             })?,
+            Step::Done(work, done, next) => day.newsroom.update(|record| {
+                if let Some(cycle) = record.cycle.as_mut() {
+                    cycle.done.insert(work.name(), done);
+                    cycle.stage = next;
+                }
+            })?,
             Step::Stop(code) => return Ok(code),
         }
     }
```

- [ ] **Step 5: Return an outcome from each stage**

```diff
diff --git a/crates/gazette/src/day/corrections.rs b/crates/gazette/src/day/corrections.rs
--- a/crates/gazette/src/day/corrections.rs
+++ b/crates/gazette/src/day/corrections.rs
@@ -1,11 +1,11 @@
-use super::{Step, held_sources, hold};
+use super::{Step, Work, held_sources, hold};
 use crate::article::Article;
 use crate::corrections;
 use crate::coverage::{Coverage, VersionKind};
 use crate::error::{Context, Error, Result};
 use crate::handover;
 use crate::publish::{self, DeliveryResult, candidate};
-use crate::record::Stage;
+use crate::record::{Done, Stage};
 use crate::render;
 use crate::roles::TaskKind;
 use crate::store::Ref;
@@ -71,10 +71,16 @@ pub fn run(day: &mut Day) -> Result<Step> {
         sources,
         Some(notice.trim().to_string()),
     )?;
-    Ok(Step::Next(Stage::CorrectionDelivery {
-        correction: id,
-        selection,
-    }))
+    Ok(Step::Done(
+        Work::Correct(id.clone()),
+        Done::Correct {
+            candidate: candidate::sealed(&store, &selection)?,
+        },
+        Stage::CorrectionDelivery {
+            correction: id,
+            selection,
+        },
+    ))
 }
 
 /// Delivers the corrected page and resolves its notice.
diff --git a/crates/gazette/src/day/delivering.rs b/crates/gazette/src/day/delivering.rs
--- a/crates/gazette/src/day/delivering.rs
+++ b/crates/gazette/src/day/delivering.rs
@@ -1,7 +1,7 @@
-use super::Step;
+use super::{Step, Work};
 use crate::error::Result;
 use crate::publish::{self, DeliveryResult};
-use crate::record::{Checked, Outcome, Stage};
+use crate::record::{Checked, Done, Outcome, Stage};
 use crate::store::Ref;
 use crate::tasks::Day;
 use time::OffsetDateTime;
@@ -17,11 +17,17 @@ pub fn run(day: &mut Day, checked: Checked, selection: &Ref) -> Result<Step> {
     )? {
         DeliveryResult::Delivered(receipted) => {
             publish::record_coverage(day.newsroom.store(), selection, &receipted)?;
-            Ok(Step::Next(Stage::Review {
-                outcome: Outcome::Approved,
-                observed: Some(checked.written.reported.assigned.observed),
-                failure: None,
-            }))
+            Ok(Step::Done(
+                Work::Deliver,
+                Done::Deliver {
+                    receipt: receipted.receipt,
+                },
+                Stage::Review {
+                    outcome: Outcome::Approved,
+                    observed: Some(checked.written.reported.assigned.observed),
+                    failure: None,
+                },
+            ))
         }
         other => {
             eprintln!("gazette: {}", other.describe());
diff --git a/crates/gazette/src/day/finishing.rs b/crates/gazette/src/day/finishing.rs
--- a/crates/gazette/src/day/finishing.rs
+++ b/crates/gazette/src/day/finishing.rs
@@ -1,10 +1,10 @@
-use super::{Step, held_sources, hold, render_command};
+use super::{Step, Work, held_sources, hold, render_command};
 use crate::article::Article;
 use crate::coverage::VersionKind;
 use crate::error::{Context, Error, Result};
 use crate::handover::{self, FinishDecision, SendBackTarget};
 use crate::publish::candidate;
-use crate::record::{Checked, Outcome, SendBack, Stage};
+use crate::record::{Checked, Done, FinishOutcome, Outcome, SendBack, Stage};
 use crate::render;
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
@@ -72,7 +72,7 @@ pub fn run(day: &mut Day, checked: Checked, round: Round, first_note: Option<Ref
         Handed::Accepted { output, value } => (output, value),
     };
     let finish = day.reference(&output.join("finish.md"))?;
-    match decision {
+    let (outcome, next) = match decision {
         FinishDecision::Approve {} => {
             let bytes = fs::read(output.join("article.json"))
                 .context(|| "cannot read the approved article".to_string())?;
@@ -92,24 +92,37 @@ pub fn run(day: &mut Day, checked: Checked, round: Round, first_note: Option<Ref
                 sources,
                 None,
             )?;
-            Ok(Step::Next(Stage::Delivering {
-                checked,
-                finish,
-                selection,
-            }))
+            (
+                FinishOutcome::Approve {
+                    candidate: candidate::sealed(day.newsroom.store(), &selection)?,
+                },
+                Stage::Delivering {
+                    checked,
+                    finish: finish.clone(),
+                    selection,
+                },
+            )
         }
-        FinishDecision::Spike {} => Ok(Step::Next(Stage::Review {
-            outcome: Outcome::Spike,
-            observed: Some(checked.written.reported.assigned.observed),
-            failure: None,
-        })),
+        FinishDecision::Spike {} => (
+            FinishOutcome::Spike {},
+            Stage::Review {
+                outcome: Outcome::Spike,
+                observed: Some(checked.written.reported.assigned.observed),
+                failure: None,
+            },
+        ),
         FinishDecision::SendBack { target } => {
             let send_back = SendBack {
-                note: finish,
+                note: finish.clone(),
                 article: day.reference(&output.join("article.json"))?,
                 page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
             };
-            Ok(Step::Next(match target {
+            let outcome = FinishOutcome::SendBack {
+                target,
+                article: send_back.article.clone(),
+                page: send_back.page.clone(),
+            };
+            let next = match target {
                 SendBackTarget::Reporter => Stage::Reporting {
                     assigned: checked.written.reported.assigned,
                     round: Round::Second,
@@ -120,7 +133,16 @@ pub fn run(day: &mut Day, checked: Checked, round: Round, first_note: Option<Ref
                     round: Round::Second,
                     send_back: Some(send_back),
                 },
-            }))
+            };
+            (outcome, next)
         }
-    }
+    };
+    Ok(Step::Done(
+        Work::Finish(round),
+        Done::Finish {
+            note: finish,
+            decision: outcome,
+        },
+        next,
+    ))
 }
diff --git a/crates/gazette/src/day/meeting.rs b/crates/gazette/src/day/meeting.rs
--- a/crates/gazette/src/day/meeting.rs
+++ b/crates/gazette/src/day/meeting.rs
@@ -1,8 +1,8 @@
-use super::{Step, hold};
+use super::{Step, Work, hold};
 use crate::error::Result;
 use crate::handover::{self, MeetingDecision};
 use crate::ids::StoryId;
-use crate::record::{Assigned, Observed, Outcome, Pitches, Stage};
+use crate::record::{Assigned, Done, MeetingOutcome, Observed, Outcome, Pitches, Stage};
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -41,27 +41,49 @@ pub fn run(
         Handed::Accepted { output, value } => (output, value),
     };
     let meeting = day.reference(&output.join("meeting.md"))?;
-    Ok(Step::Next(match decision {
-        MeetingDecision::Assign { pitch } => Stage::Reporting {
-            assigned: Assigned {
+    let (outcome, next) = match decision {
+        MeetingDecision::Assign { pitch } => {
+            let assignment = pitches.output.join(&format!("pitches/{pitch}"))?;
+            (
+                MeetingOutcome::Assign {
+                    pitch: assignment.clone(),
+                },
+                Stage::Reporting {
+                    assigned: Assigned {
+                        observed,
+                        meeting: meeting.clone(),
+                        assignment,
+                        story: StoryId::from(&day.newsroom.active()?.id),
+                        held_sources: Vec::new(),
+                    },
+                    round: Round::First,
+                    send_back: None,
+                },
+            )
+        }
+        MeetingDecision::SendBack {} => (
+            MeetingOutcome::SendBack {},
+            Stage::Pitching {
                 observed,
-                meeting,
-                assignment: pitches.output.join(&format!("pitches/{pitch}"))?,
-                story: StoryId::from(&day.newsroom.active()?.id),
-                held_sources: Vec::new(),
+                round: Round::Second,
+                challenge: Some(meeting.clone()),
             },
-            round: Round::First,
-            send_back: None,
-        },
-        MeetingDecision::SendBack {} => Stage::Pitching {
-            observed,
-            round: Round::Second,
-            challenge: Some(meeting),
-        },
-        MeetingDecision::Hold {} => Stage::Review {
-            outcome: Outcome::Hold,
-            observed: Some(observed),
-            failure: None,
+        ),
+        MeetingDecision::Hold {} => (
+            MeetingOutcome::Hold {},
+            Stage::Review {
+                outcome: Outcome::Hold,
+                observed: Some(observed),
+                failure: None,
+            },
+        ),
+    };
+    Ok(Step::Done(
+        Work::Meet(round),
+        Done::Meet {
+            meeting,
+            decision: outcome,
         },
-    }))
+        next,
+    ))
 }
diff --git a/crates/gazette/src/day/observing.rs b/crates/gazette/src/day/observing.rs
--- a/crates/gazette/src/day/observing.rs
+++ b/crates/gazette/src/day/observing.rs
@@ -1,8 +1,8 @@
-use super::Step;
+use super::{Step, Work};
 use crate::error::{Error, Result};
 use crate::json;
 use crate::observe;
-use crate::record::{Observed, Stage};
+use crate::record::{Done, Observed, Stage};
 use crate::roles::Round;
 use crate::store::Ref;
 use crate::tasks::Day;
@@ -73,12 +73,19 @@ pub fn run(day: &mut Day) -> Result<Step> {
         return Err(Error::new("the observation checkpoint did not complete"));
     };
     observe::read_baseline(&store, &baseline)?;
-    Ok(Step::Next(Stage::Pitching {
-        observed: Observed {
-            baseline,
-            comparison,
+    Ok(Step::Done(
+        Work::Observe,
+        Done::Observe {
+            baseline: baseline.clone(),
+            comparison: comparison.clone(),
+        },
+        Stage::Pitching {
+            observed: Observed {
+                baseline,
+                comparison,
+            },
+            round: Round::First,
+            challenge: None,
         },
-        round: Round::First,
-        challenge: None,
-    }))
+    ))
 }
diff --git a/crates/gazette/src/day/pitching.rs b/crates/gazette/src/day/pitching.rs
--- a/crates/gazette/src/day/pitching.rs
+++ b/crates/gazette/src/day/pitching.rs
@@ -1,7 +1,7 @@
-use super::{Step, hold};
+use super::{Step, Work, hold};
 use crate::error::Result;
 use crate::handover;
-use crate::record::{Observed, Pitches, Stage};
+use crate::record::{Done, Observed, Pitches, Stage};
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -35,12 +35,19 @@ pub fn run(
                 output: day.reference(&output)?,
                 files,
             };
-            Ok(Step::Next(Stage::Meeting {
-                observed,
-                round,
-                pitches,
-                first_note: challenge,
-            }))
+            Ok(Step::Done(
+                Work::Pitch(round),
+                Done::Pitch {
+                    output: pitches.output.clone(),
+                    files: pitches.files.clone(),
+                },
+                Stage::Meeting {
+                    observed,
+                    round,
+                    pitches,
+                    first_note: challenge,
+                },
+            ))
         }
     }
 }
diff --git a/crates/gazette/src/day/reporting.rs b/crates/gazette/src/day/reporting.rs
--- a/crates/gazette/src/day/reporting.rs
+++ b/crates/gazette/src/day/reporting.rs
@@ -1,9 +1,9 @@
-use super::{Step, hold};
+use super::{Step, Work, hold};
 use crate::error::{Context, Result};
 use crate::handover::{self, SourceDescriptor};
 use crate::json;
 use crate::png_check;
-use crate::record::{Assigned, Reported, SendBack, Stage};
+use crate::record::{Assigned, Done, Reported, SendBack, Stage};
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -61,11 +61,18 @@ pub fn run(
         assigned,
         reporting: day.reference(&output)?,
     };
-    Ok(Step::Next(Stage::Writing {
-        reported,
-        round,
-        send_back,
-    }))
+    Ok(Step::Done(
+        Work::Report(round),
+        Done::Report {
+            reporting: reported.reporting.clone(),
+            held_sources: reported.assigned.held_sources.clone(),
+        },
+        Stage::Writing {
+            reported,
+            round,
+            send_back,
+        },
+    ))
 }
 
 pub(crate) fn is_png(file: &str) -> bool {
diff --git a/crates/gazette/src/day/standards.rs b/crates/gazette/src/day/standards.rs
--- a/crates/gazette/src/day/standards.rs
+++ b/crates/gazette/src/day/standards.rs
@@ -1,7 +1,7 @@
-use super::{Step, hold};
+use super::{Step, Work, hold};
 use crate::error::Result;
 use crate::handover;
-use crate::record::{Checked, Stage, Written};
+use crate::record::{Checked, Done, Stage, Written};
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -25,11 +25,17 @@ pub fn run(day: &mut Day, written: Written, round: Round, first_note: Option<Ref
                 findings: day.reference(&output.join("findings.md"))?,
                 written,
             };
-            Ok(Step::Next(Stage::Finishing {
-                checked,
-                round,
-                first_note,
-            }))
+            Ok(Step::Done(
+                Work::Check(round),
+                Done::Check {
+                    findings: checked.findings.clone(),
+                },
+                Stage::Finishing {
+                    checked,
+                    round,
+                    first_note,
+                },
+            ))
         }
     }
 }
diff --git a/crates/gazette/src/day/writing.rs b/crates/gazette/src/day/writing.rs
--- a/crates/gazette/src/day/writing.rs
+++ b/crates/gazette/src/day/writing.rs
@@ -1,7 +1,7 @@
-use super::{Step, held_sources, hold, render_command};
+use super::{Step, Work, held_sources, hold, render_command};
 use crate::error::Result;
 use crate::handover;
-use crate::record::{Reported, SendBack, Stage, Written};
+use crate::record::{Done, Reported, SendBack, Stage, Written};
 use crate::render;
 use crate::roles::{Round, TaskKind};
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -72,9 +72,17 @@ pub fn run(
         },
         reported,
     };
-    Ok(Step::Next(Stage::Standards {
-        written,
-        round,
-        first_note: send_back.map(|send_back| send_back.note),
-    }))
+    Ok(Step::Done(
+        Work::Write(round),
+        Done::Write {
+            article: written.article.clone(),
+            page: written.page.clone(),
+            note: written.note.clone(),
+        },
+        Stage::Standards {
+            written,
+            round,
+            first_note: send_back.map(|send_back| send_back.note),
+        },
+    ))
 }
```

- [ ] **Step 6: Run the tests to see them pass**

Run: `cargo test -p gazette --test outcomes && cargo test -p gazette --lib record`
Expected: 4 tests pass in `outcomes`, and `an_outcome_round_trips_under_its_works_name` passes.

- [ ] **Step 7: Run the three checks and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add crates/gazette
git commit -m "Record what each piece of the day's work produced"
```

---

### Task 3: The order of the day as rules

Spec step 3, first commit. `day.grl` holds nineteen rules; decision tests walk
every branch of the day over snapshots built in the test, launching no role
and writing no newsroom.

**Files:**
- Create: `crates/gazette/rules/day.grl`, `crates/gazette/tests/decisions.rs`
- Modify: `crates/gazette/src/day/rules.rs`

**Interfaces:**
- Consumes: `Rules::parse`, `Rules::evaluate`, `Rules::explain`, `Rules::names`, `Facts`, `Snapshot`, `Work` from Task 1.
- Produces: `day::rules::SOURCE: &str`, the compiled rule file, and `Rules::compiled() -> Result<Rules>`.

The whole day, one rule to a row. Each rule also requires that its own work
has no outcome yet and, except `ReviewTheHold`, that no hand-over has failed.

| Rule | Proposes | When |
| --- | --- | --- |
| `CorrectTheOldestNotice` | `correct` the oldest notice | nothing is observed, and a notice is pending and not yet edited |
| `DeliverTheCorrection` | `deliver-correction` | nothing is observed, and the oldest notice is edited |
| `ObserveTheSeed` | `observe` | no notice is pending and nothing is observed |
| `PitchWhatWasObserved` | `pitch 1` | observed |
| `MeetOnThePitches` | `meet 1` | pitched |
| `PitchAgainAfterTheSendBack` | `pitch 2` | the first meeting sent the pitches back |
| `MeetOnTheSecondPitches` | `meet 2` | pitched again |
| `ReportTheAssignment` | `report 1` | either meeting assigned |
| `WriteTheReporting` | `write 1` | reported |
| `CheckTheDraft` | `check 1` | written |
| `FinishTheCheckedDraft` | `finish 1` | checked |
| `ReportAgainAfterTheSendBack` | `report 2` | the first finish sent the story back to the reporter |
| `WriteAgainAfterTheSendBack` | `write 2` | the first finish sent it back to the writer, or the second reporting is done |
| `CheckTheSecondDraft` | `check 2` | written again |
| `FinishTheSecondDraft` | `finish 2` | checked again |
| `DeliverTheApprovedStory` | `deliver` | either finish approved |
| `ReviewTheDeliveredStory` | `review approved` | the story is delivered |
| `ReviewTheHold` | `review hold` | either meeting held, or a hand-over failed |
| `ReviewTheSpike` | `review spike` | either finish spiked |

- [ ] **Step 1: Write the failing decision tests**

`crates/gazette/tests/decisions.rs`. `walk` plays one path through the day:
it evaluates the rules, requires exactly one request, applies to the facts what
that work's outcome would show, and repeats until a review is proposed.

```rust
//! The order of the day, decided by the compiled rules over snapshots built
//! here. No role is launched and no newsroom is written.

use gazette::day::facts::{Facts, Finish, Meeting};
use gazette::day::{Rules, Snapshot, Work};
use gazette::record::Outcome;
use gazette::roles::Round;

/// What the roles return on one path through the day.
#[derive(Clone, Copy)]
struct Script {
    /// Notices pending when the cycle starts.
    notices: u32,
    meetings: [Meeting; 2],
    finishes: [Finish; 2],
}

const APPROVED: Script = Script {
    notices: 0,
    meetings: [Meeting::Assign, Meeting::None],
    finishes: [Finish::Approve, Finish::None],
};

fn snapshot(facts: &Facts) -> Snapshot {
    Snapshot {
        facts: facts.clone(),
        ..Snapshot::default()
    }
}

fn index(round: Round) -> usize {
    usize::from(round.number()) - 1
}

/// The facts after `work` is done, as its processor's outcome would show them.
fn done(facts: &mut Facts, work: &Work, script: &Script, remaining: &mut u32) {
    match work {
        Work::Correct(_) => facts.edited = true,
        Work::DeliverCorrection(_) => {
            *remaining -= 1;
            facts.pending = *remaining;
            facts.correction = if *remaining == 0 {
                String::new()
            } else {
                format!("notice-{remaining}")
            };
            facts.edited = false;
        }
        Work::Observe => facts.observed = true,
        Work::Pitch(round) => facts.pitched[index(*round)] = true,
        Work::Meet(round) => facts.meetings[index(*round)] = script.meetings[index(*round)],
        Work::Report(round) => facts.reported[index(*round)] = true,
        Work::Write(round) => facts.drafted[index(*round)] = true,
        Work::Check(round) => facts.checked[index(*round)] = true,
        Work::Finish(round) => facts.finishes[index(*round)] = script.finishes[index(*round)],
        Work::Deliver => facts.delivered = true,
        Work::Review(_) => {}
    }
}

/// Walks the day from its start to its review, asserting one request at
/// every step. Returns the work in order and the facts each step was decided from.
fn walk(rules: &Rules, script: &Script) -> (Vec<String>, Vec<Facts>) {
    let mut remaining = script.notices;
    let mut facts = Facts {
        pending: remaining,
        correction: if remaining == 0 {
            String::new()
        } else {
            format!("notice-{remaining}")
        },
        ..Facts::default()
    };
    let (mut order, mut states) = (Vec::new(), Vec::new());
    loop {
        let decision = rules.evaluate(&snapshot(&facts)).unwrap();
        let proposed: Vec<&Work> = decision.proposals.keys().collect();
        let [work] = proposed.as_slice() else {
            panic!("after {order:?} the rules propose {proposed:?}");
        };
        order.push(work.name());
        states.push(facts.clone());
        if matches!(work, Work::Review(_)) {
            return (order, states);
        }
        assert!(order.len() < 30, "the day does not end: {order:?}");
        done(&mut facts, work, script, &mut remaining);
    }
}

fn paths() -> Vec<(&'static str, Script, Vec<&'static str>)> {
    let first = ["observe", "pitch-1", "meet-1"];
    let story = ["report-1", "write-1", "check-1", "finish-1"];
    let ending = ["deliver", "review-approved"];
    let join = |parts: &[&[&'static str]]| parts.concat();
    vec![
        (
            "the approved story",
            APPROVED,
            join(&[&first, &story, &ending]),
        ),
        (
            "the meeting send-back",
            Script {
                meetings: [Meeting::SendBack, Meeting::Assign],
                ..APPROVED
            },
            join(&[&first, &["pitch-2", "meet-2"], &story, &ending]),
        ),
        (
            "the meeting hold",
            Script {
                meetings: [Meeting::Hold, Meeting::None],
                ..APPROVED
            },
            join(&[&first, &["review-hold"]]),
        ),
        (
            "the second meeting's hold",
            Script {
                meetings: [Meeting::SendBack, Meeting::Hold],
                ..APPROVED
            },
            join(&[&first, &["pitch-2", "meet-2", "review-hold"]]),
        ),
        (
            "the finishing send-back to the reporter",
            Script {
                finishes: [Finish::SendBackReporter, Finish::Approve],
                ..APPROVED
            },
            join(&[
                &first,
                &story,
                &["report-2", "write-2", "check-2", "finish-2"],
                &ending,
            ]),
        ),
        (
            "the finishing send-back to the writer",
            Script {
                finishes: [Finish::SendBackWriter, Finish::Approve],
                ..APPROVED
            },
            join(&[&first, &story, &["write-2", "check-2", "finish-2"], &ending]),
        ),
        (
            "the spike",
            Script {
                finishes: [Finish::Spike, Finish::None],
                ..APPROVED
            },
            join(&[&first, &story, &["review-spike"]]),
        ),
        (
            "the second finish's spike",
            Script {
                finishes: [Finish::SendBackWriter, Finish::Spike],
                ..APPROVED
            },
            join(&[
                &first,
                &story,
                &["write-2", "check-2", "finish-2", "review-spike"],
            ]),
        ),
        (
            "two pending corrections ahead of observation",
            Script {
                notices: 2,
                ..APPROVED
            },
            join(&[
                &[
                    "correct-notice-2",
                    "deliver-correction-notice-2",
                    "correct-notice-1",
                    "deliver-correction-notice-1",
                ],
                &first,
                &story,
                &ending,
            ]),
        ),
    ]
}

/// Every state the paths pass through.
fn states(rules: &Rules) -> Vec<Facts> {
    let mut all: Vec<Facts> = Vec::new();
    for (_, script, _) in paths() {
        for facts in walk(rules, &script).1 {
            if !all.contains(&facts) {
                all.push(facts);
            }
        }
    }
    all
}

fn every_work() -> Vec<Work> {
    let mut all = vec![
        Work::Correct("notice-1".into()),
        Work::DeliverCorrection("notice-1".into()),
        Work::Observe,
        Work::Deliver,
        Work::Review(Outcome::Approved),
        Work::Review(Outcome::Hold),
        Work::Review(Outcome::Spike),
    ];
    for round in [Round::First, Round::Second] {
        all.extend([
            Work::Pitch(round),
            Work::Meet(round),
            Work::Report(round),
            Work::Write(round),
            Work::Check(round),
            Work::Finish(round),
        ]);
    }
    all
}

#[test]
fn the_day_runs_branch_by_branch() {
    let rules = Rules::compiled().unwrap();
    for (name, script, expected) in paths() {
        assert_eq!(walk(&rules, &script).0, expected, "{name}");
    }
}

#[test]
fn a_failed_hand_over_at_any_stage_goes_to_the_holds_review() {
    let rules = Rules::compiled().unwrap();
    for mut facts in states(&rules) {
        facts.failed = true;
        let decision = rules.evaluate(&snapshot(&facts)).unwrap();
        let proposed: Vec<String> = decision.proposals.keys().map(Work::name).collect();
        assert_eq!(proposed, ["review-hold"], "{facts:?}");
        assert_eq!(decision.fired(), ["ReviewTheHold"]);
    }
}

#[test]
fn every_state_yields_at_most_one_request_whatever_notices_are_pending() {
    let rules = Rules::compiled().unwrap();
    for state in states(&rules) {
        let own: Vec<Work> = rules
            .evaluate(&snapshot(&state))
            .unwrap()
            .proposals
            .into_keys()
            .collect();
        for failed in [false, true] {
            for (pending, edited) in [(0, false), (1, false), (1, true), (2, false), (2, true)] {
                let facts = Facts {
                    failed,
                    pending,
                    edited,
                    correction: if pending == 0 {
                        String::new()
                    } else {
                        "notice-1".into()
                    },
                    ..state.clone()
                };
                let proposed: Vec<Work> = rules
                    .evaluate(&snapshot(&facts))
                    .unwrap()
                    .proposals
                    .into_keys()
                    .collect();
                assert!(proposed.len() <= 1, "{facts:?} proposes {proposed:?}");
                if state.observed && !failed {
                    assert_eq!(
                        proposed, own,
                        "a notice pending after observation: {facts:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_explanation_agrees_with_the_evaluation_for_every_rule_and_state() {
    let rules = Rules::compiled().unwrap();
    let mut explained_rules = std::collections::BTreeSet::new();
    for mut facts in states(&rules) {
        for failed in [false, true] {
            facts.failed = failed;
            if facts.correction.is_empty() {
                facts.correction = "notice-1".into();
            }
            let snapshot = snapshot(&facts);
            let decision = rules.evaluate(&snapshot).unwrap();
            for work in every_work() {
                let work = match work {
                    Work::Correct(_) => Work::Correct(facts.correction.clone()),
                    Work::DeliverCorrection(_) => Work::DeliverCorrection(facts.correction.clone()),
                    other => other,
                };
                for explanation in rules.explain(&snapshot, &work) {
                    let fired = decision
                        .proposals
                        .get(&work)
                        .is_some_and(|names| names.contains(&explanation.rule));
                    assert_eq!(
                        explanation.when.held(),
                        fired,
                        "{}: {facts:?}",
                        explanation.rule
                    );
                    explained_rules.insert(explanation.rule);
                }
            }
        }
    }
    let names: std::collections::BTreeSet<String> =
        rules.names().into_iter().map(String::from).collect();
    assert_eq!(explained_rules, names);
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p gazette --test decisions`
Expected: the build fails: `Rules` has no function `compiled`.

- [ ] **Step 3: Write `day.grl`**

`crates/gazette/rules/day.grl`. The layout is the one the adapter writes back:
rules separated by blank lines, whole-line `//` comments, one space around
each operator, and parentheses where a group's operator differs from the one
around it.

```grl
// The order of Gazette's newspaper day.
//
// Each rule reads facts about the cycle and proposes one piece of work.
// Rules are separated by blank lines; a comment is a whole line.

// Corrections come first: every pending notice is corrected and delivered
// before the cycle observes.
rule "CorrectTheOldestNotice" no-loop true {
    when
        Cycle.failed == false &&
        Observation.done == false &&
        Corrections.pending > 0 &&
        Correction.edited == false
    then
        Propose("correct", Correction.id);
}

rule "DeliverTheCorrection" no-loop true {
    when
        Cycle.failed == false &&
        Observation.done == false &&
        Correction.edited == true
    then
        Propose("deliver-correction", Correction.id);
}

rule "ObserveTheSeed" no-loop true {
    when
        Cycle.failed == false &&
        Corrections.pending == 0 &&
        Observation.done == false
    then
        Propose("observe");
}

// The reporter pitches and the story meeting decides, with one send-back.
rule "PitchWhatWasObserved" no-loop true {
    when
        Cycle.failed == false &&
        Observation.done == true &&
        Pitch1.done == false
    then
        Propose("pitch", 1);
}

rule "MeetOnThePitches" no-loop true {
    when
        Cycle.failed == false &&
        Pitch1.done == true &&
        Meeting1.decision == "none"
    then
        Propose("meet", 1);
}

rule "PitchAgainAfterTheSendBack" no-loop true {
    when
        Cycle.failed == false &&
        Meeting1.decision == "send_back" &&
        Pitch2.done == false
    then
        Propose("pitch", 2);
}

rule "MeetOnTheSecondPitches" no-loop true {
    when
        Cycle.failed == false &&
        Pitch2.done == true &&
        Meeting2.decision == "none"
    then
        Propose("meet", 2);
}

// The assigned story is reported, written, checked and finished.
rule "ReportTheAssignment" no-loop true {
    when
        Cycle.failed == false &&
        (Meeting1.decision == "assign" || Meeting2.decision == "assign") &&
        Report1.done == false
    then
        Propose("report", 1);
}

rule "WriteTheReporting" no-loop true {
    when
        Cycle.failed == false &&
        Report1.done == true &&
        Draft1.done == false
    then
        Propose("write", 1);
}

rule "CheckTheDraft" no-loop true {
    when
        Cycle.failed == false &&
        Draft1.done == true &&
        Check1.done == false
    then
        Propose("check", 1);
}

rule "FinishTheCheckedDraft" no-loop true {
    when
        Cycle.failed == false &&
        Check1.done == true &&
        Finish1.decision == "none"
    then
        Propose("finish", 1);
}

// The first finish may send the story back once, to the reporter or the writer.
rule "ReportAgainAfterTheSendBack" no-loop true {
    when
        Cycle.failed == false &&
        Finish1.decision == "send_back_reporter" &&
        Report2.done == false
    then
        Propose("report", 2);
}

rule "WriteAgainAfterTheSendBack" no-loop true {
    when
        Cycle.failed == false &&
        (Finish1.decision == "send_back_writer" || Report2.done == true) &&
        Draft2.done == false
    then
        Propose("write", 2);
}

rule "CheckTheSecondDraft" no-loop true {
    when
        Cycle.failed == false &&
        Draft2.done == true &&
        Check2.done == false
    then
        Propose("check", 2);
}

rule "FinishTheSecondDraft" no-loop true {
    when
        Cycle.failed == false &&
        Check2.done == true &&
        Finish2.decision == "none"
    then
        Propose("finish", 2);
}

// An approved story is delivered, and the reader's editor reviews every ending.
rule "DeliverTheApprovedStory" no-loop true {
    when
        Cycle.failed == false &&
        (Finish1.decision == "approve" || Finish2.decision == "approve") &&
        Story.delivered == false
    then
        Propose("deliver");
}

rule "ReviewTheDeliveredStory" no-loop true {
    when
        Cycle.failed == false &&
        Story.delivered == true
    then
        Propose("review", "approved");
}

rule "ReviewTheHold" no-loop true {
    when
        Cycle.failed == true || Meeting1.decision == "hold" || Meeting2.decision == "hold"
    then
        Propose("review", "hold");
}

rule "ReviewTheSpike" no-loop true {
    when
        Cycle.failed == false &&
        (Finish1.decision == "spike" || Finish2.decision == "spike")
    then
        Propose("review", "spike");
}
```

- [ ] **Step 4: Compile the file into the adapter, with the whole-source tests**

The diff adds `SOURCE` and `Rules::compiled`, and three tests over the
complete `day.grl`: it loads whole; a stray line is refused between two rules,
after a closing brace, in a header, in a `when`, in a `then` and after the
last rule; and a boolean compared with `"false"`, a decision compared with a
value its fact never takes, unknown work and a third round are refused.

```diff
diff --git a/crates/gazette/src/day/rules.rs b/crates/gazette/src/day/rules.rs
--- a/crates/gazette/src/day/rules.rs
+++ b/crates/gazette/src/day/rules.rs
@@ -17,6 +17,9 @@ use serde::Serialize;
 use std::collections::{BTreeMap, BTreeSet, HashMap};
 use std::sync::{Arc, Mutex};
 
+/// The order of the day, compiled into the binary.
+pub const SOURCE: &str = include_str!("../../rules/day.grl");
+
 /// The engine that evaluates it.
 pub const ENGINE: &str = "rust-rule-engine 1.21.7";
 
@@ -116,6 +119,11 @@ impl Clause {
 }
 
 impl Rules {
+    /// The compiled `day.grl`.
+    pub fn compiled() -> Result<Self> {
+        Self::parse(SOURCE)
+    }
+
     /// Parses and validates a rule file, accounting for every character of it.
     pub fn parse(source: &str) -> Result<Self> {
         let mut rules: Vec<Compiled> = Vec::new();
@@ -707,6 +715,94 @@ rule "Review" no-loop true {
         assert!(manifest.contains("rust-rule-engine = \"=1.21.7\""));
     }
 
+    /// The compiled `day.grl` with one piece of its text replaced.
+    fn day_with(from: &str, to: &str) -> String {
+        assert!(SOURCE.contains(from), "day.grl holds {from:?}");
+        SOURCE.replacen(from, to, 1)
+    }
+
+    #[test]
+    fn day_grl_loads_whole() {
+        let rules = Rules::compiled().unwrap();
+        assert_eq!(rules.names().len(), 19);
+        assert_eq!(rules.sha256(), json::sha256_hex(SOURCE.as_bytes()));
+    }
+
+    #[test]
+    fn day_grl_with_a_stray_line_is_refused_wherever_the_line_goes() {
+        let cases = [
+            (
+                "between two rules",
+                day_with(
+                    "}\n\nrule \"DeliverTheCorrection\"",
+                    "}\n\nthis is not GRL\n\nrule \"DeliverTheCorrection\"",
+                ),
+            ),
+            (
+                "straight after a closing brace",
+                day_with(
+                    "Propose(\"observe\");\n}",
+                    "Propose(\"observe\");\n}\nthis is not GRL",
+                ),
+            ),
+            (
+                "in a header",
+                day_with(
+                    "rule \"ObserveTheSeed\" no-loop true",
+                    "rule \"ObserveTheSeed\" stray no-loop true",
+                ),
+            ),
+            (
+                "in a when",
+                day_with(
+                    "Pitch1.done == false\n",
+                    "Pitch1.done == false\n        stray\n",
+                ),
+            ),
+            (
+                "in a then",
+                day_with(
+                    "Propose(\"deliver\");\n",
+                    "Propose(\"deliver\");\n        stray\n",
+                ),
+            ),
+            ("after the last rule", format!("{SOURCE}\njunk {{\n")),
+        ];
+        for (place, source) in cases {
+            let text = refusal(&source);
+            assert!(text.starts_with("day.grl: "), "stray text {place}: {text}");
+        }
+    }
+
+    #[test]
+    fn day_grl_with_a_mistyped_comparison_or_unknown_work_is_refused() {
+        for (from, to, problem) in [
+            (
+                "Story.delivered == false",
+                "Story.delivered == \"false\"",
+                "Story.delivered is compared with \"false\"",
+            ),
+            (
+                "Finish1.decision == \"spike\"",
+                "Finish1.decision == \"spiked\"",
+                "which it never holds",
+            ),
+            (
+                "Propose(\"observe\")",
+                "Propose(\"launch\")",
+                "names no kind of work",
+            ),
+            (
+                "Propose(\"finish\", 2)",
+                "Propose(\"finish\", 3)",
+                "needs the round 1 or 2",
+            ),
+        ] {
+            let text = refusal(&day_with(from, to));
+            assert!(text.contains(problem), "{to}: {text}");
+        }
+    }
+
     #[test]
     fn a_rule_file_loads_and_proposes_work_for_a_snapshot() {
         let rules = Rules::parse(FIXTURE).unwrap();
```

- [ ] **Step 5: Run the tests to see them pass**

Run: `cargo test -p gazette --test decisions && cargo test -p gazette --lib day::rules`
Expected: 4 tests pass in `decisions` and 20 in `day::rules::tests`.

- [ ] **Step 6: Run the three checks and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add crates/gazette
git commit -m "State the order of the newspaper day as rules in day.grl"
```

---

### Task 4: Observation

Spec step 3, second commit. `observe` reads the record, the pending
corrections and the files the outcomes name, and projects the snapshot, or
refuses the newsroom.

**Files:**
- Create: `crates/gazette/tests/facts.rs`
- Modify: `crates/gazette/src/day/facts.rs`, `crates/gazette/src/publish/candidate.rs`

**Interfaces:**
- Consumes: `record::{ActiveCycle, Done, FinishOutcome, MeetingOutcome, Record, Sealed, TaskResult}` from Task 2; `Work::parse`; `corrections::pending`; `Coverage::load`; `agent_launch::liveness`.
- Produces:
  - `day::facts::observe(store: &Store, record: &Record) -> Result<Snapshot>`.
  - `publish::candidate::verify(store: &Store, sealed: &Sealed) -> Result<Candidate>`.

How each fact is projected:

| Fact | From |
| --- | --- |
| `Cycle.failed` | a `tasks` entry other than `readers-editor` holds a failure |
| `Corrections.pending`, `Correction.id` | `corrections::pending`: its count and its first notice |
| `Correction.edited` | `done` holds `correct-<that notice>` |
| `Observation.done` … `Check2.done`, `Story.delivered` | `done` holds the work's outcome |
| `Meeting1.decision` … `Finish2.decision` | the decision in the work's outcome, or `none` |

What observation refuses, with the message each refusal carries:

| Refusal | Message |
| --- | --- |
| the record does not parse | the record's own parse error, from the caller that read it |
| a file an outcome names is missing | `<work> names <ref>, which is missing` |
| an outcome under another work's name, or under no work's name | `the record holds an outcome under <name> that is not that work's` |
| an outcome without the outcome it was made from | `the record holds <work> without <source>` |
| `candidate.json` changed | `<ref> changed after it was recorded` |
| a sealed article changed | `the article of <ref> changed` |
| a pending correction of an undelivered story | `correction <id> names <story>, which has no delivered version` |

- [ ] **Step 1: Write the failing tests**

`crates/gazette/tests/facts.rs`. Each test runs the binary against the fakes
until the target is busy, which leaves an approved, undelivered story on disk,
then observes that newsroom through the library.

```rust
//! Observation projects the facts from a newsroom on disk, and refuses a
//! newsroom whose outcomes do not hold together.

mod support;

use gazette::day::Snapshot;
use gazette::day::facts::{Facts, Finish, Meeting, observe};
use gazette::newsroom::read_record;
use gazette::store::Store;
use gazette_fakes::harness::TITLE;
use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";
const MARKER: &str = "MARKER-7f3a-only-in-the-roles-work";

/// A newsroom stopped mid-day: the story is approved and not yet delivered.
fn mid_day() -> World {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    world
}

fn observed(world: &World) -> gazette::Result<Snapshot> {
    let record = read_record(&world.newsroom)?;
    observe(&Store::new(&world.newsroom), &record)
}

fn refusal(world: &World) -> String {
    observed(world).unwrap_err().to_string()
}

fn save_record(world: &World, change: impl FnOnce(&mut Value)) {
    let mut record = world.record();
    change(&mut record);
    fs::write(
        world.newsroom.join("record.json"),
        gazette::json::to_bytes(&record),
    )
    .unwrap();
}

fn done(world: &World, name: &str) -> Value {
    world.record()["cycle"]["done"][name].clone()
}

fn approved() -> Facts {
    Facts {
        observed: true,
        pitched: [true, false],
        meetings: [Meeting::Assign, Meeting::None],
        reported: [true, false],
        drafted: [true, false],
        checked: [true, false],
        finishes: [Finish::Approve, Finish::None],
        ..Facts::default()
    }
}

#[test]
fn a_newsroom_mid_day_projects_its_outcomes_and_its_operational_state() {
    let world = mid_day();
    let snapshot = observed(&world).unwrap();
    assert_eq!(snapshot.cycle.as_ref().unwrap().as_str(), CYCLE);
    assert_eq!(snapshot.facts, approved());
    assert_eq!(snapshot.role, None);
    assert_eq!(snapshot.delivery, None);
}

#[test]
fn an_idle_newsroom_projects_its_pending_corrections_and_recorded_delivery() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    let snapshot = observed(&world).unwrap();
    assert_eq!(snapshot.cycle, None);
    assert_eq!(snapshot.facts.pending, 1);
    assert_eq!(snapshot.facts.correction.len(), 24);
    assert!(!snapshot.facts.edited);
    assert_eq!(
        Facts {
            pending: 0,
            correction: String::new(),
            ..snapshot.facts.clone()
        },
        Facts::default()
    );
    let delivery = snapshot.delivery.unwrap();
    assert_eq!(delivery.status.to_string(), "delivered");
}

#[test]
fn a_failed_hand_over_and_an_edited_correction_are_facts() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        gazette_fakes::target::Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
    let snapshot = observed(&world).unwrap();
    assert!(snapshot.facts.edited && !snapshot.facts.observed);
    assert_eq!(snapshot.delivery.unwrap().status.to_string(), "blocked");

    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "bad-citation"], "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    let snapshot = observed(&world).unwrap();
    assert!(snapshot.facts.failed);
    assert!(snapshot.facts.reported[0] && !snapshot.facts.drafted[0]);
    let role = snapshot.role.unwrap();
    assert_eq!((role.task.as_str(), role.live), ("readers-editor", true));
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn an_attempt_with_files_and_no_outcome_is_not_done() {
    let world = mid_day();
    save_record(&world, |record| {
        let done = record["cycle"]["done"].as_object_mut().unwrap();
        for name in ["write-1", "check-1", "finish-1"] {
            done.remove(name);
        }
    });
    assert!(
        world
            .newsroom
            .join(format!(
                "work/{CYCLE}/tasks/writer-1/attempt-1/output/article.json"
            ))
            .is_file()
    );
    let facts = observed(&world).unwrap().facts;
    assert_eq!(
        facts,
        Facts {
            drafted: [false, false],
            checked: [false, false],
            finishes: [Finish::None, Finish::None],
            ..approved()
        }
    );
}

#[test]
fn a_record_that_does_not_parse_is_refused() {
    let world = mid_day();
    fs::write(world.newsroom.join("record.json"), "{").unwrap();
    assert!(refusal(&world).contains("record.json"));
}

#[test]
fn a_missing_file_an_outcome_names_is_refused() {
    let world = mid_day();
    let findings = done(&world, "check-1")["findings"]
        .as_str()
        .unwrap()
        .to_string();
    fs::remove_file(world.newsroom.join(&findings)).unwrap();
    let text = refusal(&world);
    assert!(
        text.contains("check-1 names") && text.contains("which is missing"),
        "{text}"
    );
}

#[test]
fn an_outcome_without_the_outcome_it_was_made_from_is_refused() {
    for (removed, problem) in [
        ("check-1", "the record holds finish-1 without check-1"),
        ("write-1", "the record holds check-1 without write-1"),
        ("report-1", "the record holds write-1 without report-1"),
        (
            "meet-1",
            "the record holds report-1 without a meeting's assignment",
        ),
        ("observe", "the record holds pitch-1 without observe"),
    ] {
        let world = mid_day();
        save_record(&world, |record| {
            record["cycle"]["done"]
                .as_object_mut()
                .unwrap()
                .remove(removed);
        });
        assert_eq!(refusal(&world), problem);
    }

    let world = mid_day();
    save_record(&world, |record| {
        let written = record["cycle"]["done"]["write-1"].clone();
        record["cycle"]["done"]["write-2"] = written;
    });
    assert_eq!(
        refusal(&world),
        "the record holds write-2 without the send-back that calls for it"
    );

    let world = mid_day();
    save_record(&world, |record| {
        let findings = record["cycle"]["done"]["check-1"].clone();
        record["cycle"]["done"]["launch-1"] = findings;
    });
    assert_eq!(
        refusal(&world),
        "the record holds an outcome under launch-1 that is not that work's"
    );

    let world = mid_day();
    save_record(&world, |record| {
        let findings = record["cycle"]["done"]["check-1"].clone();
        record["cycle"]["done"]["write-1"] = findings;
    });
    assert_eq!(
        refusal(&world),
        "the record holds an outcome under write-1 that is not that work's"
    );
}

#[test]
fn a_changed_candidate_or_sealed_article_is_refused() {
    let world = mid_day();
    let candidate = done(&world, "finish-1")["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap()
        .to_string();
    let path = world.newsroom.join(&candidate);
    let mut changed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    changed["notice"] = json!("A notice nobody approved.");
    fs::write(&path, gazette::json::to_bytes(&changed)).unwrap();
    assert_eq!(
        refusal(&world),
        format!("{candidate} changed after it was recorded")
    );

    let world = mid_day();
    let article = world
        .newsroom
        .join(candidate.replace("candidate.json", "article.json"));
    let text = fs::read_to_string(&article).unwrap();
    fs::write(&article, text.replace(TITLE, "Another title.")).unwrap();
    assert_eq!(
        refusal(&world),
        format!("the article of {candidate} changed")
    );
}

#[test]
fn a_pending_correction_of_an_undelivered_story_is_refused() {
    let world = mid_day();
    fs::write(
        world.newsroom.join("corrections/0a1b.json"),
        gazette::json::to_bytes(&json!({
            "story_id": "never-delivered",
            "notice": "corrections/notices/0a1b.md",
            "cycle": "2026-09-30",
            "queued_at": "2026-09-30T00:00:00Z",
            "position": 0
        })),
    )
    .unwrap();
    assert_eq!(
        refusal(&world),
        "correction 0a1b names never-delivered, which has no delivered version"
    );
}

#[test]
fn nothing_a_role_wrote_reaches_the_facts() {
    let world = mid_day();
    let reporting = done(&world, "report-1")["reporting"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(
        world.newsroom.join(&reporting).join("reporting.md"),
        format!("{MARKER}\n"),
    )
    .unwrap();
    let evidence = world.newsroom.join("evidence/held");
    for entry in fs::read_dir(&evidence).unwrap() {
        fs::write(entry.unwrap().path(), MARKER).unwrap();
    }
    let snapshot = observed(&world).unwrap();
    let shown = format!(
        "{snapshot:?} {}",
        serde_json::to_string(&snapshot.facts).unwrap()
    );
    assert!(!shown.contains(MARKER) && !shown.contains(TITLE), "{shown}");
    assert!(!shown.contains("work/"), "{shown}");
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p gazette --test facts`
Expected: the build fails: `observe` is not found in `gazette::day::facts`.

- [ ] **Step 3: Verify a recorded candidate**

```diff
diff --git a/crates/gazette/src/publish/candidate.rs b/crates/gazette/src/publish/candidate.rs
--- a/crates/gazette/src/publish/candidate.rs
+++ b/crates/gazette/src/publish/candidate.rs
@@ -90,3 +90,16 @@ pub fn sealed(store: &Store, selection: &Ref) -> Result<Sealed> {
         sha256,
     })
 }
+
+/// The candidate an outcome recorded, after checking that `candidate.json`
+/// still has the SHA-256 the outcome holds and that its article is intact.
+pub fn verify(store: &Store, sealed: &Sealed) -> Result<Candidate> {
+    let bytes = store.read(&sealed.reference)?;
+    if json::sha256_hex(&bytes) != sealed.sha256 {
+        return Err(Error::new(format!(
+            "{} changed after it was recorded",
+            sealed.reference
+        )));
+    }
+    Ok(load(store, &sealed.reference)?.0)
+}
```

- [ ] **Step 4: Write `observe`**

```diff
diff --git a/crates/gazette/src/day/facts.rs b/crates/gazette/src/day/facts.rs
--- a/crates/gazette/src/day/facts.rs
+++ b/crates/gazette/src/day/facts.rs
@@ -1,8 +1,20 @@
 //! What the rules may know about a newspaper day: states, decisions, a count
-//! and an identifier. No path, prose or captured byte is a fact.
+//! and an identifier. No path, prose or captured byte is a fact. Observation
+//! projects them from the record, the pending corrections and the files the
+//! recorded outcomes name.
 
+use super::work::Work;
+use crate::corrections;
+use crate::coverage::Coverage;
+use crate::error::{Error, Result};
+use crate::handover::SendBackTarget;
 use crate::ids::CycleId;
-use crate::record::DeliveryStatus;
+use crate::publish::candidate;
+use crate::record::{
+    ActiveCycle, DeliveryStatus, Done, FinishOutcome, MeetingOutcome, Record, TaskResult,
+};
+use crate::roles::{Round, TaskKind};
+use crate::store::{Ref, Store};
 use serde::ser::SerializeMap;
 use serde::{Serialize, Serializer};
 
@@ -174,7 +186,7 @@ impl Facts {
 
 impl Serialize for Facts {
     /// A map from each fact's name to its value, in declared order.
-    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
+    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
         let values = self.values();
         let mut map = serializer.serialize_map(Some(values.len()))?;
         for (name, value) in &values {
@@ -210,6 +222,246 @@ pub struct RecordedDelivery {
     pub status: DeliveryStatus,
 }
 
+/// Reads the newsroom and projects one snapshot. It refuses a pending
+/// correction of an undelivered story, an outcome under a name that is not its
+/// work's, a missing file an outcome names, an outcome without the outcome it
+/// was made from, and a candidate whose bytes changed. A failure to read is an
+/// error, never an absent artifact.
+pub fn observe(store: &Store, record: &Record) -> Result<Snapshot> {
+    let pending = corrections::pending(store)?;
+    let coverage = Coverage::load(store)?;
+    for (id, notice) in &pending {
+        if coverage.current(&notice.story_id).is_none() {
+            return Err(Error::new(format!(
+                "correction {id} names {}, which has no delivered version",
+                notice.story_id
+            )));
+        }
+    }
+    let mut facts = Facts {
+        pending: u32::try_from(pending.len())
+            .map_err(|_| Error::new("more corrections are pending than can be counted"))?,
+        correction: pending
+            .first()
+            .map(|(id, _)| id.clone())
+            .unwrap_or_default(),
+        ..Facts::default()
+    };
+    let mut role = None;
+    if let Some(cycle) = &record.cycle {
+        outcomes(store, cycle, &mut facts)?;
+        facts.edited = !facts.correction.is_empty()
+            && cycle
+                .done
+                .contains_key(&Work::Correct(facts.correction.clone()).name());
+        facts.failed = cycle.tasks.iter().any(|(task, result)| {
+            task != TaskKind::ReadersEditor.name() && matches!(result, TaskResult::Failed { .. })
+        });
+        role = cycle.invocation.as_ref().map(|invocation| SavedRole {
+            task: invocation.task.clone(),
+            live: agent_launch::liveness(&store.path(&invocation.dir)).is_some(),
+        });
+    }
+    Ok(Snapshot {
+        cycle: record.cycle.as_ref().map(|cycle| cycle.id.clone()),
+        facts,
+        role,
+        delivery: record
+            .publication
+            .as_ref()
+            .map(|delivery| RecordedDelivery {
+                action: delivery.action.clone(),
+                status: delivery.status,
+            }),
+    })
+}
+
+fn index(round: Round) -> usize {
+    usize::from(round.number()) - 1
+}
+
+/// Projects the recorded outcomes, checking each against its files and the
+/// outcome it was made from.
+fn outcomes(store: &Store, cycle: &ActiveCycle, facts: &mut Facts) -> Result<()> {
+    for (name, done) in &cycle.done {
+        let present = |reference: &Ref| -> Result<()> {
+            if store.exists(reference)? {
+                Ok(())
+            } else {
+                Err(Error::new(format!(
+                    "{name} names {reference}, which is missing"
+                )))
+            }
+        };
+        match (Work::parse(name), done) {
+            (Some(Work::Correct(_)), Done::Correct { candidate }) => {
+                candidate::verify(store, candidate)?;
+            }
+            (
+                Some(Work::Observe),
+                Done::Observe {
+                    baseline,
+                    comparison,
+                },
+            ) => {
+                present(baseline)?;
+                present(comparison)?;
+                facts.observed = true;
+            }
+            (Some(Work::Pitch(round)), Done::Pitch { output, files }) => {
+                present(&output.join("recommendation.md")?)?;
+                for file in files {
+                    present(&output.join(&format!("pitches/{file}"))?)?;
+                }
+                facts.pitched[index(round)] = true;
+            }
+            (Some(Work::Meet(round)), Done::Meet { meeting, decision }) => {
+                present(meeting)?;
+                facts.meetings[index(round)] = match decision {
+                    MeetingOutcome::Assign { pitch } => {
+                        present(pitch)?;
+                        Meeting::Assign
+                    }
+                    MeetingOutcome::SendBack {} => Meeting::SendBack,
+                    MeetingOutcome::Hold {} => Meeting::Hold,
+                };
+            }
+            (
+                Some(Work::Report(round)),
+                Done::Report {
+                    reporting,
+                    held_sources,
+                },
+            ) => {
+                present(&reporting.join("reporting.md")?)?;
+                for source in held_sources {
+                    present(source)?;
+                }
+                facts.reported[index(round)] = true;
+            }
+            (
+                Some(Work::Write(round)),
+                Done::Write {
+                    article,
+                    page,
+                    note,
+                },
+            ) => {
+                present(article)?;
+                present(page)?;
+                if let Some(note) = note {
+                    present(note)?;
+                }
+                facts.drafted[index(round)] = true;
+            }
+            (Some(Work::Check(round)), Done::Check { findings }) => {
+                present(findings)?;
+                facts.checked[index(round)] = true;
+            }
+            (Some(Work::Finish(round)), Done::Finish { note, decision }) => {
+                present(note)?;
+                facts.finishes[index(round)] = match decision {
+                    FinishOutcome::Approve { candidate } => {
+                        candidate::verify(store, candidate)?;
+                        Finish::Approve
+                    }
+                    FinishOutcome::SendBack {
+                        target,
+                        article,
+                        page,
+                    } => {
+                        present(article)?;
+                        present(page)?;
+                        match target {
+                            SendBackTarget::Reporter => Finish::SendBackReporter,
+                            SendBackTarget::Writer => Finish::SendBackWriter,
+                        }
+                    }
+                    FinishOutcome::Spike {} => Finish::Spike,
+                };
+            }
+            (Some(Work::Deliver), Done::Deliver { receipt }) => {
+                present(receipt)?;
+                facts.delivered = true;
+            }
+            _ => {
+                return Err(Error::new(format!(
+                    "the record holds an outcome under {name} that is not that work's"
+                )));
+            }
+        }
+    }
+    let [first, second] = facts.finishes;
+    let made_from = [
+        ("pitch-1", facts.pitched[0], facts.observed, "observe"),
+        (
+            "meet-1",
+            facts.meetings[0] != Meeting::None,
+            facts.pitched[0],
+            "pitch-1",
+        ),
+        (
+            "pitch-2",
+            facts.pitched[1],
+            facts.meetings[0] == Meeting::SendBack,
+            "the first meeting's send-back",
+        ),
+        (
+            "meet-2",
+            facts.meetings[1] != Meeting::None,
+            facts.pitched[1],
+            "pitch-2",
+        ),
+        (
+            "report-1",
+            facts.reported[0],
+            facts.meetings.contains(&Meeting::Assign),
+            "a meeting's assignment",
+        ),
+        ("write-1", facts.drafted[0], facts.reported[0], "report-1"),
+        ("check-1", facts.checked[0], facts.drafted[0], "write-1"),
+        (
+            "finish-1",
+            first != Finish::None,
+            facts.checked[0],
+            "check-1",
+        ),
+        (
+            "report-2",
+            facts.reported[1],
+            first == Finish::SendBackReporter,
+            "the first finish's send-back to the reporter",
+        ),
+        (
+            "write-2",
+            facts.drafted[1],
+            facts.reported[1] || first == Finish::SendBackWriter,
+            "the send-back that calls for it",
+        ),
+        ("check-2", facts.checked[1], facts.drafted[1], "write-2"),
+        (
+            "finish-2",
+            second != Finish::None,
+            facts.checked[1],
+            "check-2",
+        ),
+        (
+            "deliver",
+            facts.delivered,
+            facts.finishes.contains(&Finish::Approve),
+            "an approving finish",
+        ),
+    ];
+    for (name, recorded, has_source, source) in made_from {
+        if recorded && !has_source {
+            return Err(Error::new(format!(
+                "the record holds {name} without {source}"
+            )));
+        }
+    }
+    Ok(())
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 5: Run the tests to see them pass**

Run: `cargo test -p gazette --test facts`
Expected: 10 tests pass.

- [ ] **Step 6: Run the three checks and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add crates/gazette
git commit -m "Observe the newsroom as a snapshot of typed facts"
```

---

### Task 5: The comparison and `gazette decide`

Spec step 3, third commit. Before the cursor runs a stage, the loop observes,
evaluates the rules and requires the one proposal to be that stage's work. The
comparison reads and evaluates; it writes nothing. The whole existing suite
runs under it. `gazette decide` prints the same observation and evaluation.

**Files:**
- Create: `crates/gazette/src/day/decide.rs`, `crates/gazette/tests/decide.rs`
- Modify: `crates/gazette/src/day/mod.rs`, `crates/gazette/src/cli.rs`
- Modify: `crates/gazette/tests/support/mod.rs`, `crates/gazette/tests/outcomes.rs`

**Interfaces:**
- Consumes: `Rules::compiled`, `Rules::evaluate`, `Rules::explain`, `Rules::sha256`, `rules::ENGINE`, `facts::observe`, `Work::parse`, `newsroom::read_record`.
- Produces:
  - `day::decide(config: &Config, work: Option<&str>) -> Result<String>`, the report as stored JSON.
  - `day::run(day: &mut Day, rules: &Rules) -> Result<u8>`; `run_cycle` compiles the rules before it claims the cycle.
  - The command `gazette decide --config <path> [--work <name>]`.
  - `World::decide(&self, work: Option<&str>) -> Output` in the test support.

What the comparison checks at each stage. The work named is the only proposal
the rules may make; any other proposal, a second proposal or none fails the
command with `the day is at <work>, but the rules propose <what they propose>`
and exits 2.

| The cursor is at | The rules must propose |
| --- | --- |
| `Corrections`, with a notice pending | `correct-<the oldest notice>` |
| `Corrections`, with no notice pending | nothing is compared: the stage only moves the cursor to `Observing`, where `observe` is compared |
| `CorrectionDelivery`, its notice unresolved | `deliver-correction-<that notice>` |
| `CorrectionDelivery`, its notice already resolved | nothing is compared: the stage reads the recorded delivery and moves the cursor back to `Corrections` |
| `Observing` | `observe` |
| `Pitching`, round *n* | `pitch-<n>` |
| `Meeting`, round *n* | `meet-<n>` |
| `Reporting`, round *n* | `report-<n>` |
| `Writing`, round *n* | `write-<n>` |
| `Standards`, round *n* | `check-<n>` |
| `Finishing`, round *n* | `finish-<n>` |
| `Delivering` | `deliver` |
| `Review`, with its outcome | `review-<outcome>` |

A failed observation or evaluation fails the command in the same way: the
comparison is the rules' side of the day, and it has to hold on every record
the suite produces.

- [ ] **Step 1: Write the failing tests**

Add `decide` to the test world:

```diff
diff --git a/crates/gazette/tests/support/mod.rs b/crates/gazette/tests/support/mod.rs
--- a/crates/gazette/tests/support/mod.rs
+++ b/crates/gazette/tests/support/mod.rs
@@ -128,6 +128,14 @@ impl World {
         self.gazette(&["cycle", "--config", self.config_arg(), "--cycle", id])
     }
 
+    pub fn decide(&self, work: Option<&str>) -> Output {
+        let mut args = vec!["decide", "--config", self.config_arg()];
+        if let Some(work) = work {
+            args.extend(["--work", work]);
+        }
+        self.gazette(&args)
+    }
+
     pub fn spawn_cycle(&self, id: &str) -> Child {
         self.command(&["cycle", "--config", self.config_arg(), "--cycle", id])
             .stdout(Stdio::null())
```

`crates/gazette/tests/decide.rs`:

```rust
//! `gazette decide` shows why the day is where it is, and changes nothing.

mod support;

use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn decided(world: &World, work: Option<&str>) -> Value {
    let output = world.decide(work);
    serde_json::from_slice(&succeeded(&output).stdout).expect("decide prints JSON")
}

/// Every file under `root` with its bytes.
fn bytes_under(root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            bytes_under(&path, files);
        } else {
            files.insert(path.display().to_string(), fs::read(&path).unwrap());
        }
    }
}

#[test]
fn decide_prints_the_facts_the_rules_and_the_proposed_work() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, None);
    assert_eq!(report["cycle"], CYCLE);
    assert_eq!(report["facts"]["Finish1.decision"], "approve");
    assert_eq!(report["facts"]["Story.delivered"], false);
    assert_eq!(report["facts"].as_object().unwrap().len(), 18);
    assert_eq!(report["proposed"], json!(["deliver"]));
    assert_eq!(report["fired"], json!(["DeliverTheApprovedStory"]));
    assert_eq!(report["rules"]["engine"], "rust-rule-engine 1.21.7");
    let source = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("rules/day.grl")).unwrap();
    assert_eq!(
        report["rules"]["sha256"],
        gazette::json::sha256_hex(&source)
    );
    assert!(report["role"].is_null() && report["delivery"].is_null());
    assert!(report.get("explanation").is_none());
}

#[test]
fn decide_explains_a_named_piece_of_work() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, Some("review-approved"));
    let explanation = report["explanation"].as_array().unwrap();
    assert_eq!(explanation.len(), 1);
    assert_eq!(explanation[0]["rule"], "ReviewTheDeliveredStory");
    assert_eq!(
        explanation[0]["when"]["all"][1]["comparison"],
        json!({"fact": "Story.delivered", "operator": "==", "literal": true, "value": false, "held": false})
    );
    let report = decided(&world, Some("deliver"));
    let comparisons = report["explanation"][0]["when"]["all"].as_array().unwrap();
    assert_eq!(comparisons[1]["any"][0]["comparison"]["held"], true);

    let refused = world.decide(Some("finish-3"));
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("names no work of the day"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn decide_shows_the_live_role_and_the_unresolved_delivery() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let report = decided(&world, None);
    assert_eq!(
        report["role"],
        json!({"task": "reporter-pitch-1", "live": true})
    );
    assert_eq!(report["proposed"], json!(["pitch-1"]));
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());

    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, None);
    assert_eq!(report["delivery"]["status"], "blocked");
    assert_eq!(report["proposed"], json!(["deliver"]));
}

#[test]
fn decide_on_an_idle_newsroom_prints_the_pending_corrections_and_the_recorded_delivery() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    let report = decided(&world, None);
    assert!(report["cycle"].is_null());
    assert_eq!(report["facts"]["Corrections.pending"], 1);
    assert_eq!(report["facts"]["Correction.id"].as_str().unwrap().len(), 24);
    assert_eq!(report["delivery"]["status"], "delivered");
    assert_eq!(report["proposed"], json!([]));
    assert_eq!(report["fired"], json!([]));
}

#[test]
fn decide_leaves_every_byte_of_the_newsroom_as_it_was() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let mut before = BTreeMap::new();
    bytes_under(&world.newsroom, &mut before);
    decided(&world, None);
    decided(&world, Some("finish-2"));
    let mut after = BTreeMap::new();
    bytes_under(&world.newsroom, &mut after);
    assert!(before == after, "decide changed the newsroom");
}

#[test]
fn decide_prints_nothing_a_role_wrote() {
    const MARKER: &str = "MARKER-7f3a-only-in-the-roles-work";
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let reporting = world.record()["cycle"]["done"]["report-1"]["reporting"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(
        world.newsroom.join(reporting).join("reporting.md"),
        format!("{MARKER}\n"),
    )
    .unwrap();
    for work in [None, Some("deliver"), Some("review-approved")] {
        let output = world.decide(work);
        let printed = String::from_utf8_lossy(&succeeded(&output).stdout).into_owned();
        assert!(!printed.contains(MARKER), "{printed}");
        assert!(
            !printed.contains(gazette_fakes::harness::TITLE),
            "{printed}"
        );
        assert!(!printed.contains("work/"), "{printed}");
    }
}

#[test]
fn decide_founds_nothing_and_refuses_a_newsroom_it_cannot_observe() {
    let world = World::new();
    let missing = world.decide(None);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no newsroom exists"),
        "{}",
        stderr(&missing)
    );
    assert!(!world.newsroom.exists());

    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let findings = world.record()["cycle"]["done"]["check-1"]["findings"]
        .as_str()
        .unwrap()
        .to_string();
    fs::remove_file(world.newsroom.join(findings)).unwrap();
    let refused = world.decide(None);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("which is missing"),
        "{}",
        stderr(&refused)
    );
}
```

Add a test that the comparison runs, to `crates/gazette/tests/outcomes.rs`:

```diff
diff --git a/crates/gazette/tests/outcomes.rs b/crates/gazette/tests/outcomes.rs
--- a/crates/gazette/tests/outcomes.rs
+++ b/crates/gazette/tests/outcomes.rs
@@ -170,3 +170,23 @@ fn a_correction_records_its_sealed_candidate_and_a_delivery_its_receipt() {
     world.release_agents();
     assert!(coordinator.wait().unwrap().success());
 }
+
+#[test]
+fn a_stage_the_rules_do_not_propose_stops_the_cycle() {
+    let world = World::new();
+    stop_before_delivery(&world, CYCLE);
+    let path = world.newsroom.join("record.json");
+    let mut record = world.record();
+    record["cycle"]["stage"] = json!({"stage": "observing"});
+    std::fs::write(&path, gazette::json::to_bytes(&record)).unwrap();
+    let before = std::fs::read(&path).unwrap();
+
+    let output = world.cycle(CYCLE);
+    assert_eq!(output.status.code(), Some(2));
+    assert!(
+        stderr(&output).contains("the day is at observe, but the rules propose deliver"),
+        "{}",
+        stderr(&output)
+    );
+    assert_eq!(std::fs::read(&path).unwrap(), before);
+}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p gazette --test decide --test outcomes`
Expected: the seven `decide` tests fail because `gazette` has no `decide` command, and `a_stage_the_rules_do_not_propose_stops_the_cycle` fails with exit status 1 where it expects 2: the cursor runs observation again without consulting the rules.

- [ ] **Step 3: Write `gazette decide`**

`crates/gazette/src/day/decide.rs`:

```rust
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
```

```diff
diff --git a/crates/gazette/src/cli.rs b/crates/gazette/src/cli.rs
--- a/crates/gazette/src/cli.rs
+++ b/crates/gazette/src/cli.rs
@@ -43,6 +43,14 @@ pub enum Command {
         #[arg(long)]
         cycle: Option<CycleId>,
     },
+    /// Print the facts, the proposed work and why, and change nothing.
+    Decide {
+        #[arg(long)]
+        config: PathBuf,
+        /// A piece of work to explain: `observe`, `finish-2`, `review-hold`.
+        #[arg(long)]
+        work: Option<String>,
+    },
     /// Render one article into a preview directory and print its file hashes.
     Render {
         #[arg(long)]
@@ -68,6 +76,13 @@ pub fn run(cli: Cli) -> Result<u8> {
             reason,
         } => crate::day::abandon(config::load(&config)?, cycle, &reason),
         Command::Inspect { config, cycle } => inspect(&config::load(&config)?, cycle.as_ref()),
+        Command::Decide { config, work } => {
+            print!(
+                "{}",
+                crate::day::decide(&config::load(&config)?, work.as_deref())?
+            );
+            Ok(0)
+        }
         Command::Render {
             newsroom,
             article,
```

- [ ] **Step 4: Compare the rules with the cursor**

```diff
diff --git a/crates/gazette/src/day/mod.rs b/crates/gazette/src/day/mod.rs
--- a/crates/gazette/src/day/mod.rs
+++ b/crates/gazette/src/day/mod.rs
@@ -1,9 +1,12 @@
 //! The newspaper day. Each stage is one function that owns its hand-over
 //! paths, its acceptance and its successor; the loop saves each successor
 //! before running it, together with the outcome of the work just completed.
+//! Before a stage runs, the rules are evaluated over the same record and must
+//! propose that stage's work.
 
 mod abandon;
 mod corrections;
+mod decide;
 mod delivering;
 pub mod facts;
 mod finishing;
@@ -31,6 +34,7 @@ use std::fs;
 use std::io::ErrorKind;
 
 pub use abandon::abandon;
+pub use decide::decide;
 pub use facts::{Facts, Snapshot};
 pub use rules::Rules;
 pub use work::Work;
@@ -51,6 +55,7 @@ pub enum Step {
 /// Runs or resumes the newspaper day `id`.
 pub fn run_cycle(config: Config, id: CycleId) -> Result<u8> {
     let bindings = Bindings::compiled()?;
+    let rules = Rules::compiled()?;
     preflight::check(&config, &bindings)?;
     let mut newsroom = Newsroom::open_or_found(&config)?;
     if settle_completed(&mut newsroom, &id)? {
@@ -67,10 +72,10 @@ pub fn run_cycle(config: Config, id: CycleId) -> Result<u8> {
         edges,
         interrupt,
     };
-    run(&mut day)
+    run(&mut day, &rules)
 }
 
-pub fn run(day: &mut Day) -> Result<u8> {
+pub fn run(day: &mut Day, rules: &Rules) -> Result<u8> {
     loop {
         if let Some(signal) = day.interrupt.received() {
             return Err(Error::new(format!(
@@ -78,6 +83,7 @@ pub fn run(day: &mut Day) -> Result<u8> {
             )));
         }
         let stage = day.newsroom.active()?.stage.clone();
+        compare(day, rules, &stage)?;
         match advance(day, stage)? {
             Step::Next(next) => day.newsroom.update(|record| {
                 if let Some(cycle) = record.cycle.as_mut() {
@@ -95,6 +101,54 @@ pub fn run(day: &mut Day) -> Result<u8> {
     }
 }
 
+/// The work a stage is about to do. Two stages do none: corrections with no
+/// pending notice only moves on to observation, and a correction delivery
+/// whose notice is already resolved only moves back to corrections.
+fn stage_work(store: &Store, stage: &Stage) -> Result<Option<Work>> {
+    Ok(match stage {
+        Stage::Corrections {} => crate::corrections::pending(store)?
+            .into_iter()
+            .next()
+            .map(|(id, _)| Work::Correct(id)),
+        Stage::CorrectionDelivery { correction, .. } => {
+            let resolved = Ref::new(format!("corrections/resolved/{correction}.json"))?;
+            (!store.exists(&resolved)?).then(|| Work::DeliverCorrection(correction.clone()))
+        }
+        Stage::Observing {} => Some(Work::Observe),
+        Stage::Pitching { round, .. } => Some(Work::Pitch(*round)),
+        Stage::Meeting { round, .. } => Some(Work::Meet(*round)),
+        Stage::Reporting { round, .. } => Some(Work::Report(*round)),
+        Stage::Writing { round, .. } => Some(Work::Write(*round)),
+        Stage::Standards { round, .. } => Some(Work::Check(*round)),
+        Stage::Finishing { round, .. } => Some(Work::Finish(*round)),
+        Stage::Delivering { .. } => Some(Work::Deliver),
+        Stage::Review { outcome, .. } => Some(Work::Review(*outcome)),
+    })
+}
+
+/// Requires the rules to propose exactly the work the stage is about to do.
+/// It observes and evaluates, and changes nothing.
+fn compare(day: &Day, rules: &Rules, stage: &Stage) -> Result<()> {
+    let store = day.newsroom.store();
+    let Some(expected) = stage_work(store, stage)? else {
+        return Ok(());
+    };
+    let snapshot = facts::observe(store, day.newsroom.record())?;
+    let decision = rules.evaluate(&snapshot)?;
+    if decision.proposals.keys().ne([&expected]) {
+        let proposed: Vec<String> = decision.proposals.keys().map(Work::name).collect();
+        return Err(Error::new(format!(
+            "the day is at {expected}, but the rules propose {}",
+            if proposed.is_empty() {
+                "nothing".to_string()
+            } else {
+                proposed.join(" and ")
+            }
+        )));
+    }
+    Ok(())
+}
+
 fn advance(day: &mut Day, stage: Stage) -> Result<Step> {
     match stage {
         Stage::Corrections {} => corrections::run(day),
```

- [ ] **Step 5: Run the tests to see them pass**

Run: `cargo test -p gazette --test decide --test outcomes`
Expected: 7 tests pass in `decide` and 5 in `outcomes`.

- [ ] **Step 6: Run the whole suite under the comparison**

Run: `cargo test`
Expected: every test passes. The suites that drive the binary, `day`, `handovers`, `recovery`, `corrections`, `delivery`, `reconciliation`, `abandon` and `learning`, are unchanged, so the rules agree with the cursor through every branch, restart and recovery they cover. A failure that reads `the day is at …, but the rules propose …` is a disagreement between `day.grl` and the cursor: report it with the record that produced it.

- [ ] **Step 7: Run the remaining checks and commit**

```bash
cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add crates/gazette
git commit -m "Compare the rules with the day's cursor and add gazette decide"
```

---

### Task 6: The cut-over

Spec step 4. The controller dispatches from proposals. `Stage`, the successor
each stage returned and the comparison are removed in this one commit, so one
authority orders the day.

**Files:**
- Create: `crates/gazette/tests/controller.rs`
- Modify: `crates/gazette/src/record.rs`, `crates/gazette/src/roles.rs`, `crates/gazette/src/newsroom.rs`
- Modify: `crates/gazette/src/day/mod.rs`, `abandon.rs`, `corrections.rs`, `observing.rs`, `pitching.rs`, `meeting.rs`, `reporting.rs`, `writing.rs`, `standards.rs`, `finishing.rs`, `delivering.rs`, `review.rs`
- Modify: `crates/gazette/tests/abandon.rs`, `corrections.rs`, `delivery.rs`, `newsroom.rs`, `recovery.rs`, `outcomes.rs`

**Interfaces:**
- Consumes: everything Tasks 1 to 5 produce.
- Produces:
  - `ActiveCycle { id, invocation, tasks, done }` with `observed() -> Option<Observed>`, `pitches(Round) -> Option<Pitches>`, `meeting(Round) -> Option<(&Ref, &MeetingOutcome)>`, `assignment() -> Option<Assignment>`, `reporting(Round) -> Option<Reporting>`, `latest_reporting() -> Option<Reporting>`, `written(Round) -> Option<Written>`, `findings(Round) -> Option<&Ref>`, `finish(Round) -> Option<(&Ref, &FinishOutcome)>`, `send_back() -> Option<SendBack>`, `approved() -> Option<&Sealed>`, `corrected(&str) -> Option<&Sealed>`, `failure() -> Option<&str>`.
  - `record::{Assignment { meeting, pitch }, Reporting { reporting, held_sources }, Written { article, page, note }, SendBack { note, article, page }, Observed, Pitches}` as plain views over `done`.
  - `day::Step { Completed, Waiting(String) }`; `day::run(day: &mut Day, rules: &Rules) -> Result<u8>`, the controller.
  - `pub(crate)` helpers in `day/mod.rs`: `complete(day: &mut Day, work: &Work, done: Done) -> Result<Step>` and `need<T>(input: Option<T>, work: &Work, what: &str) -> Result<T>`.
  - Processors: `corrections::run(day, notice: &str)`, `corrections::deliver(day, notice: &str)`, `observing::run(day)`, `pitching::run(day, Round)`, `meeting::run(day, Round)`, `reporting::run(day, Round)`, `writing::run(day, Round)`, `standards::run(day, Round)`, `finishing::run(day, Round)`, `delivering::run(day)`, `review::run(day, Outcome)`, each returning `Result<Step>`.

How a pass settles:

| The pass finds | The controller |
| --- | --- |
| one request | dispatches it and observes again |
| no active cycle | returns 0 |
| a processor returning `Step::Waiting(reason)` | prints `gazette: <reason>` and returns 1 |
| two different requests | fails: `the rules propose <work> (<rules>) and <work> (<rules>); the day runs one piece of work at a time` |
| an active cycle and no request | fails: `no rule proposes work for cycle <id>` |
| the same snapshot after a completed dispatch | fails: `<work> completed and changed nothing` |
| a request whose work has an outcome | fails: `<work> already has an outcome` |
| a failed observation or evaluation, or a signal | fails; nothing is dispatched |

Where each processor finds its inputs. The labels and values a role receives
are the ones it receives now.

| Processor | Reads from `done` |
| --- | --- |
| `pitch` | `observe`; round 2 adds the first meeting's account as the editor's challenge |
| `meet` | `observe`, the round's pitches; round 2 adds the first meeting's account |
| `report` | `observe`, the assigning meeting; round 2 adds the first finish's note and starts from the first reporting's held sources |
| `write` | the assigning meeting, the latest reporting and its held sources; round 2 adds the first finish's note and the article and page it sent back |
| `check` | the round's draft, the latest reporting |
| `finish` | the assigning meeting, the latest reporting and its held sources, the round's draft and findings; round 2 adds the first finish's note |
| `deliver` | the approving finish's sealed candidate, verified before delivery |
| `deliver-correction` | the notice's sealed candidate, verified before delivery |
| `review` | `observe` when it exists, and the failed hand-over's problem from `tasks` |

A hand-over that failed after its repair is already recorded in `tasks` by
`run_task`; its processor returns `Step::Completed`, and the next pass sees
`Cycle.failed` and proposes the hold's review.

- [ ] **Step 1: Write the controller's failing tests**

`crates/gazette/tests/controller.rs` runs the controller through the library
with rule files changed in the test:

```rust
//! The controller dispatches only what the rules propose: with a changed rule
//! file it stops instead of guessing.

mod support;

use gazette::bindings::Bindings;
use gazette::day::rules::SOURCE;
use gazette::day::{Rules, run};
use gazette::newsroom::Newsroom;
use gazette::record::ActiveCycle;
use gazette::tasks::Day;
use support::World;

const CYCLE: &str = "2026-10-01";

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.cycle = Some(ActiveCycle::new(CYCLE.parse().unwrap())))
        .unwrap();
    Day {
        newsroom,
        config,
        bindings: Bindings::compiled().unwrap(),
        edges: world.edges(),
        interrupt: agent_launch::Interrupt::new(),
    }
}

/// `day.grl` without the rule of that name.
fn without(source: &str, rule: &str) -> String {
    let start = source
        .find(&format!("rule \"{rule}\""))
        .unwrap_or_else(|| panic!("day.grl holds {rule}"));
    let end = start + source[start..].find("\n}\n").unwrap() + 3;
    format!("{}{}", &source[..start], &source[end..])
}

fn failure(world: &World, source: &str) -> String {
    let rules = Rules::parse(source).unwrap();
    run(&mut day(world), &rules).unwrap_err().to_string()
}

#[test]
fn a_day_with_no_rule_for_its_state_launches_nothing_and_fails_as_stuck() {
    let world = World::new();
    let error = failure(&world, &without(SOURCE, "MeetOnThePitches"));
    assert_eq!(error, format!("no rule proposes work for cycle {CYCLE}"));
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn two_different_requests_fail_naming_both_and_their_rules() {
    let world = World::new();
    let hasty = r#"
rule "PitchAgainAtOnce" no-loop true {
    when
        Cycle.failed == false &&
        Pitch1.done == true &&
        Pitch2.done == false
    then
        Propose("pitch", 2);
}
"#;
    let error = failure(&world, &format!("{SOURCE}{hasty}"));
    assert_eq!(
        error,
        "the rules propose pitch-2 (PitchAgainAtOnce) and meet-1 (MeetOnThePitches); the day runs one piece of work at a time"
    );
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn a_request_for_work_that_has_its_outcome_is_refused() {
    let world = World::new();
    let source = without(SOURCE, "MeetOnThePitches").replacen(
        "Observation.done == true &&\n        Pitch1.done == false",
        "Observation.done == true",
        1,
    );
    assert_ne!(source, without(SOURCE, "MeetOnThePitches"));
    let error = failure(&world, &source);
    assert_eq!(error, "pitch-1 already has an outcome");
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}
```

- [ ] **Step 2: Change the tests that read or construct a `stage`, and add the new integration tests**

Four assertions that read `record.cycle.stage` read `done` instead, and the
test that constructs a review stage constructs a `deliver` outcome. The
comparison's own test leaves `outcomes.rs` with the comparison. The additions
are the spec's: repeated cycles while a role is live, an unresolved delivery,
a command stopped after the notices are queued, an article replaced after its
approval, a changed sealed article and a changed `candidate.json`, an active
cycle saved with a `stage`, and the two Review Focus tests.

```diff
diff --git a/crates/gazette/tests/abandon.rs b/crates/gazette/tests/abandon.rs
--- a/crates/gazette/tests/abandon.rs
+++ b/crates/gazette/tests/abandon.rs
@@ -132,7 +132,9 @@ fn a_verified_story_waiting_for_coverage_cannot_be_abandoned() {
         Fault::Bytes(b"tampered".to_vec()),
     );
     assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
-    assert_eq!(world.record()["cycle"]["stage"]["stage"], "delivering");
+    let done = world.record()["cycle"]["done"].clone();
+    assert_eq!(done["finish-1"]["decision"]["decision"], "approve");
+    assert!(done.get("deliver").is_none());
     save_record(&world, |record| {
         record["publication"]["status"] = json!("delivered")
     });
@@ -157,9 +159,13 @@ fn a_verified_correction_waiting_for_resolution_cannot_be_abandoned() {
         Fault::Bytes(b"tampered".to_vec()),
     );
     assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
-    assert_eq!(
-        world.record()["cycle"]["stage"]["stage"],
-        "correction_delivery"
+    let done = world.record()["cycle"]["done"].clone();
+    assert!(
+        done.as_object()
+            .unwrap()
+            .keys()
+            .all(|name| name.starts_with("correct-")),
+        "{done}"
     );
     save_record(&world, |record| {
         record["publication"]["status"] = json!("delivered")
@@ -180,8 +186,8 @@ fn an_approved_review_waiting_to_be_saved_cannot_be_abandoned() {
     world.faults(json!({"in_flight": true}));
     assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
     save_record(&world, |record| {
-        record["cycle"]["stage"] =
-            json!({"stage": "review", "outcome": "approved", "observed": null, "failure": null});
+        record["cycle"]["done"]["deliver"] =
+            json!({"work": "deliver", "receipt": "publications/action/receipt.json"});
     });
 
     let refused = abandon(&world, CYCLE, "Stop the day.");
@@ -231,3 +237,28 @@ fn a_settled_readers_editor_task_prevents_abandonment() {
         stderr(&refused)
     );
 }
+
+#[test]
+fn a_cycle_that_can_no_longer_be_observed_can_still_be_abandoned() {
+    let world = World::new();
+    world.faults(json!({"in_flight": true}));
+    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
+    world.faults(json!({}));
+    let record = world.record();
+    let candidate = record["cycle"]["done"]["finish-1"]["decision"]["candidate"]["ref"]
+        .as_str()
+        .unwrap();
+    fs::write(world.newsroom.join(candidate), b"{}\n").unwrap();
+    let stopped = world.cycle(CYCLE);
+    assert_eq!(stopped.status.code(), Some(2));
+    assert!(
+        stderr(&stopped).contains("changed after it was recorded"),
+        "{}",
+        stderr(&stopped)
+    );
+
+    succeeded(&abandon(&world, CYCLE, "The candidate was changed."));
+    assert_eq!(world.result(CYCLE)["outcome"], "abandoned");
+    assert!(world.result(CYCLE)["baseline"].is_string());
+    assert_eq!(world.activations(), 0);
+}
diff --git a/crates/gazette/tests/corrections.rs b/crates/gazette/tests/corrections.rs
--- a/crates/gazette/tests/corrections.rs
+++ b/crates/gazette/tests/corrections.rs
@@ -108,14 +108,10 @@ fn an_abandoned_correction_attempt_can_be_delivered_in_a_later_cycle() {
         "{}",
         stderr(&stopped)
     );
-    let first_selection = world.record()["cycle"]["stage"]["selection"]
-        .as_str()
-        .unwrap()
-        .to_string();
-    assert_eq!(
-        world.record()["cycle"]["stage"]["stage"],
-        "correction_delivery"
-    );
+    let done = world.record()["cycle"]["done"].clone();
+    let (name, corrected) = done.as_object().unwrap().iter().next().unwrap();
+    assert!(name.starts_with("correct-"), "{name}");
+    let first_selection = corrected["candidate"]["ref"].as_str().unwrap().to_string();
     assert_ne!(world.record()["publication"]["selection"], first_selection);
     let abandoned = world.gazette(&[
         "abandon",
diff --git a/crates/gazette/tests/delivery.rs b/crates/gazette/tests/delivery.rs
--- a/crates/gazette/tests/delivery.rs
+++ b/crates/gazette/tests/delivery.rs
@@ -2,8 +2,9 @@
 
 mod support;
 
+use gazette_fakes::harness::TITLE;
 use gazette_fakes::target::Fault;
-use serde_json::Value;
+use serde_json::{Value, json};
 use support::{World, stderr, succeeded};
 
 const CYCLE: &str = "2026-10-01";
@@ -40,6 +41,97 @@ fn a_readback_mismatch_blocks_the_delivery() {
     assert!(stderr(&output).contains("blocked"), "{}", stderr(&output));
     let record = world.record();
     assert_eq!(record["publication"]["status"], "blocked");
-    assert_eq!(record["cycle"]["stage"]["stage"], "delivering");
+    assert_eq!(
+        record["cycle"]["done"]["finish-1"]["decision"]["decision"],
+        "approve"
+    );
+    assert!(record["cycle"]["done"].get("deliver").is_none());
     assert!(!world.tasks().contains(&"readers-editor".to_string()));
 }
+
+/// Runs the cycle until its delivery finds the target busy, then frees the target.
+fn stop_before_delivery(world: &World) {
+    world.faults(json!({"in_flight": true}));
+    let output = world.cycle(CYCLE);
+    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
+    world.faults(json!({}));
+}
+
+fn candidate(world: &World) -> std::path::PathBuf {
+    let record = world.record();
+    let reference = record["cycle"]["done"]["finish-1"]["decision"]["candidate"]["ref"]
+        .as_str()
+        .unwrap();
+    world.newsroom.join(reference)
+}
+
+#[test]
+fn an_unresolved_delivery_exits_1_once_per_command_without_a_second_activation() {
+    let world = World::new();
+    world.target.fault(
+        &format!("stories/{CYCLE}/index.html"),
+        Fault::Bytes(b"tampered".to_vec()),
+    );
+    for _ in 0..2 {
+        let output = world.cycle(CYCLE);
+        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
+        assert_eq!(stderr(&output).matches("gazette:").count(), 1);
+        assert_eq!(world.activations(), 1);
+    }
+}
+
+#[test]
+fn an_article_replaced_after_its_approval_does_not_reach_the_page() {
+    let world = World::new();
+    stop_before_delivery(&world);
+    let returned = world.newsroom.join(format!(
+        "work/{CYCLE}/tasks/editor-finish-1/attempt-1/output/article.json"
+    ));
+    let text = std::fs::read_to_string(&returned).unwrap();
+    assert!(text.contains(TITLE));
+    std::fs::write(&returned, text.replace(TITLE, "A title nobody approved.")).unwrap();
+
+    succeeded(&world.cycle(CYCLE));
+    let page = String::from_utf8(world.public(&format!("stories/{CYCLE}/index.html")).1).unwrap();
+    assert!(page.contains(TITLE), "{page}");
+    assert!(!page.contains("A title nobody approved."), "{page}");
+}
+
+#[test]
+fn a_replaced_sealed_article_is_refused_before_it_reaches_the_target() {
+    let world = World::new();
+    stop_before_delivery(&world);
+    let article = candidate(&world).with_file_name("article.json");
+    let text = std::fs::read_to_string(&article).unwrap();
+    std::fs::write(&article, text.replace(TITLE, "A title nobody approved.")).unwrap();
+
+    let refused = world.cycle(CYCLE);
+    assert_eq!(refused.status.code(), Some(2));
+    assert!(
+        stderr(&refused).contains("the article of publications/candidates/"),
+        "{}",
+        stderr(&refused)
+    );
+    assert_eq!(world.activations(), 0);
+    assert!(world.record()["publication"].is_null());
+}
+
+#[test]
+fn a_replaced_candidate_is_refused_before_it_reaches_the_target() {
+    let world = World::new();
+    stop_before_delivery(&world);
+    let path = candidate(&world);
+    let mut changed: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
+    changed["notice"] = json!("A notice nobody approved.");
+    std::fs::write(&path, gazette::json::to_bytes(&changed)).unwrap();
+
+    let refused = world.cycle(CYCLE);
+    assert_eq!(refused.status.code(), Some(2));
+    assert!(
+        stderr(&refused).contains("candidate.json changed after it was recorded"),
+        "{}",
+        stderr(&refused)
+    );
+    assert_eq!(world.activations(), 0);
+    assert!(world.record()["publication"].is_null());
+}
diff --git a/crates/gazette/tests/newsroom.rs b/crates/gazette/tests/newsroom.rs
--- a/crates/gazette/tests/newsroom.rs
+++ b/crates/gazette/tests/newsroom.rs
@@ -175,3 +175,43 @@ fn inspect_refuses_invalid_utf8_in_a_stored_result() {
     assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
     assert!(output.stdout.is_empty());
 }
+
+#[test]
+fn an_active_cycle_saved_with_a_stage_is_refused_by_name() {
+    let world = World::new();
+    world.plan(json!({"editor-meeting": "hold"}));
+    succeeded(&world.cycle("2026-10-01"));
+    let idle = world.read("record.json");
+    fs::write(
+        world.newsroom.join("record.json"),
+        gazette::json::to_bytes(&json!({
+            "cycle": {
+                "id": "2026-10-02",
+                "stage": {"stage": "observing"},
+                "invocation": null,
+                "tasks": {}
+            },
+            "publication": null,
+            "last_receipt": null
+        })),
+    )
+    .unwrap();
+    let config = world.config.to_str().unwrap().to_string();
+    for args in [
+        vec!["cycle", "--config", &config, "--cycle", "2026-10-02"],
+        vec!["inspect", "--config", &config],
+        vec!["decide", "--config", &config],
+    ] {
+        let refused = world.gazette(&args);
+        assert_eq!(refused.status.code(), Some(2), "{args:?}");
+        assert!(
+            stderr(&refused).contains("holds an active cycle with a stage"),
+            "{}",
+            stderr(&refused)
+        );
+    }
+    assert_eq!(
+        String::from_utf8(idle).unwrap(),
+        "{\n  \"cycle\": null,\n  \"publication\": null,\n  \"last_receipt\": null\n}\n"
+    );
+}
diff --git a/crates/gazette/tests/outcomes.rs b/crates/gazette/tests/outcomes.rs
--- a/crates/gazette/tests/outcomes.rs
+++ b/crates/gazette/tests/outcomes.rs
@@ -170,23 +170,3 @@ fn a_correction_records_its_sealed_candidate_and_a_delivery_its_receipt() {
     world.release_agents();
     assert!(coordinator.wait().unwrap().success());
 }
-
-#[test]
-fn a_stage_the_rules_do_not_propose_stops_the_cycle() {
-    let world = World::new();
-    stop_before_delivery(&world, CYCLE);
-    let path = world.newsroom.join("record.json");
-    let mut record = world.record();
-    record["cycle"]["stage"] = json!({"stage": "observing"});
-    std::fs::write(&path, gazette::json::to_bytes(&record)).unwrap();
-    let before = std::fs::read(&path).unwrap();
-
-    let output = world.cycle(CYCLE);
-    assert_eq!(output.status.code(), Some(2));
-    assert!(
-        stderr(&output).contains("the day is at observe, but the rules propose deliver"),
-        "{}",
-        stderr(&output)
-    );
-    assert_eq!(std::fs::read(&path).unwrap(), before);
-}
diff --git a/crates/gazette/tests/recovery.rs b/crates/gazette/tests/recovery.rs
--- a/crates/gazette/tests/recovery.rs
+++ b/crates/gazette/tests/recovery.rs
@@ -151,3 +151,89 @@ fn a_craft_revision_commits_once_across_a_restart() {
     assert_eq!(fs::read_to_string(&collision).unwrap(), CORRECTION_NOTICE);
     assert_eq!(world.prompts("readers-editor").len(), 2);
 }
+
+#[test]
+fn repeated_cycles_launch_nothing_while_a_role_is_live() {
+    let world = World::new();
+    world.plan(json!({"reporter-pitch": "wait"}));
+    let agent = crash_during(&world, "reporter-pitch-1");
+    for _ in 0..3 {
+        let refused = world.cycle(CYCLE);
+        assert_eq!(refused.status.code(), Some(2));
+        assert!(
+            stderr(&refused).contains("still running"),
+            "{}",
+            stderr(&refused)
+        );
+    }
+    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
+    world.release_agents();
+    wait_gone(agent);
+}
+
+/// Makes `cycles/` read-only, so a cycle's result cannot be written.
+fn lock_results(world: &World, locked: bool) {
+    use std::os::unix::fs::PermissionsExt;
+    let mode = if locked { 0o555 } else { 0o755 };
+    fs::set_permissions(
+        world.newsroom.join("cycles"),
+        fs::Permissions::from_mode(mode),
+    )
+    .unwrap();
+}
+
+#[test]
+fn a_cycle_stopped_after_its_notices_are_queued_closes_without_another_role() {
+    let world = World::new();
+    world.plan(json!({"editor-meeting": "hold"}));
+    succeeded(&world.cycle("2026-09-29"));
+    world.plan(json!({"readers-editor": ["correct", "default"]}));
+    lock_results(&world, true);
+    let stopped = world.cycle(CYCLE);
+    lock_results(&world, false);
+    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
+    assert!(world.record()["cycle"].is_object());
+    assert_eq!(
+        world.record()["cycle"]["done"]["deliver"]["work"],
+        "deliver"
+    );
+    let queued = fs::read_dir(world.newsroom.join("corrections/notices"))
+        .unwrap()
+        .count();
+    assert_eq!(queued, 1);
+    let launched = world.tasks().len();
+
+    succeeded(&world.cycle(CYCLE));
+    assert_eq!(world.tasks().len(), launched);
+    assert!(world.record()["cycle"].is_null());
+    assert_eq!(world.result(CYCLE)["outcome"], "approved");
+
+    succeeded(&world.cycle("2026-10-02"));
+    let tasks = world.tasks();
+    assert!(
+        tasks[launched].starts_with("editor-correction-"),
+        "{tasks:?}"
+    );
+    assert_eq!(tasks[launched + 1], "reporter-pitch-1");
+}
+
+#[test]
+fn a_failed_review_stopped_before_the_close_is_carried_into_the_result() {
+    let world = World::new();
+    world.plan(json!({"editor-meeting": "hold"}));
+    succeeded(&world.cycle("2026-09-29"));
+    world.plan(json!({"editor-meeting": "hold", "readers-editor": ["missing", "missing"]}));
+    lock_results(&world, true);
+    let stopped = world.cycle(CYCLE);
+    lock_results(&world, false);
+    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
+    assert_eq!(world.prompts("readers-editor").len(), 3);
+
+    succeeded(&world.cycle(CYCLE));
+    assert_eq!(world.prompts("readers-editor").len(), 3);
+    let result = world.result(CYCLE);
+    assert_eq!(result["outcome"], "hold");
+    assert_eq!(result["reviewed"], false);
+    assert!(result["review_failure"].is_string());
+    assert!(result["failure"].is_null());
+}
```

- [ ] **Step 3: Run the tests to see which fail**

Run: `cargo test -p gazette --no-fail-fast --test controller --test abandon --test newsroom --test corrections --test delivery --test recovery`
Expected: five tests fail.
- `controller`: all three. The cursor's comparison stops each run with `the day is at meet-1, but the rules propose …` instead of the controller's own message.
- `abandon`: `an_approved_review_waiting_to_be_saved_cannot_be_abandoned`, because abandonment does not yet read the `deliver` outcome.
- `newsroom`: `an_active_cycle_saved_with_a_stage_is_refused_by_name`, because a record with a `stage` still parses.

Every other test in those files passes before and after this task: the
changed assertions and the remaining additions describe behaviour the cut-over
keeps.

- [ ] **Step 4: Replace the record's cursor with accessors over the outcomes**

`crates/gazette/src/record.rs`:

```rust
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
```

```diff
diff --git a/crates/gazette/src/newsroom.rs b/crates/gazette/src/newsroom.rs
--- a/crates/gazette/src/newsroom.rs
+++ b/crates/gazette/src/newsroom.rs
@@ -143,6 +143,14 @@ pub fn check_seed(config: &Config) -> Result<()> {
 
 fn read_record_file(store: &Store) -> Result<Record> {
     let bytes = store.read(&Ref::new("record.json")?)?;
+    let staged = serde_json::from_slice::<serde_json::Value>(&bytes)
+        .is_ok_and(|record| record["cycle"].get("stage").is_some());
+    if staged {
+        return Err(Error::new(format!(
+            "newsroom {}: record.json holds an active cycle with a stage, which another version of gazette saved; finish or abandon the cycle with that version",
+            store.root().display()
+        )));
+    }
     json::parse(&bytes, "record.json")
         .map_err(|problem| Error::new(format!("newsroom {}: {problem}", store.root().display())))
 }
diff --git a/crates/gazette/src/roles.rs b/crates/gazette/src/roles.rs
--- a/crates/gazette/src/roles.rs
+++ b/crates/gazette/src/roles.rs
@@ -88,7 +88,7 @@ impl TaskKind {
     }
 }
 
-/// A stage's first pass, or its one return after a send-back.
+/// A piece of work's first pass, or its one return after a send-back.
 #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
 #[serde(rename_all = "snake_case")]
 pub enum Round {
```

- [ ] **Step 5: Write the controller and the dispatcher**

`crates/gazette/src/day/mod.rs`:

```rust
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
/// processor is waiting (1), or the pass failed.
pub fn run(day: &mut Day, rules: &Rules) -> Result<u8> {
    let mut last: Option<(Work, Snapshot)> = None;
    loop {
        if let Some(signal) = day.interrupt.received() {
            return Err(Error::new(format!(
                "received signal {signal}; run the cycle again to resume it"
            )));
        }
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
```

- [ ] **Step 6: Turn each stage function into a processor**

Each processor gathers its inputs from `done`, runs its hand-over through
`run_task`, applies its effects, records its outcome with `complete` and
returns.

`crates/gazette/src/day/corrections.rs`:

```rust
use super::{Step, Work, complete, held_sources, need};
use crate::article::Article;
use crate::corrections;
use crate::coverage::{Coverage, VersionKind};
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::render;
use crate::roles::TaskKind;
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use time::OffsetDateTime;

/// Hands a pending notice to the editor and seals the corrected article.
pub fn run(day: &mut Day, notice: &str) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let pending = corrections::pending(&store)?
        .into_iter()
        .find(|(id, _)| id == notice)
        .map(|(_, pending)| pending)
        .ok_or_else(|| Error::new(format!("correction {notice} is not pending")))?;
    let version = Coverage::load(&store)?
        .current(&pending.story_id)
        .cloned()
        .ok_or_else(|| {
            Error::new(format!(
                "correction {notice} names {}, which has no delivered version",
                pending.story_id
            ))
        })?;
    let inputs = Inputs::default()
        .path("correction notice", &day.at(&pending.notice))
        .path("published article", &day.at(&version.article))
        .text(
            "held source descriptors",
            held_sources(day, &version.sources),
        );
    let task = format!("{}-{notice}", TaskKind::EditorCorrection.name());
    let story = pending.story_id.clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorCorrection, &task, &inputs, |output| {
        let notice = handover::prose(&output.join("notice.md"), "notice.md")?;
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &story,
            &output.join("preview"),
            &base_url,
            Some(&notice),
        )?;
        Ok(notice)
    })?;
    let (output, public_notice) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let bytes = fs::read(output.join("article.json"))
        .context(|| "cannot read the corrected article".to_string())?;
    let article = Article::parse(&bytes).map_err(Error::new)?;
    let sources = article
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect::<Result<Vec<_>>>()?;
    let selection = candidate::record(
        &store,
        &candidate::correction_name(notice, &day.newsroom.active()?.id),
        story,
        VersionKind::Correction,
        &bytes,
        sources,
        Some(public_notice.trim().to_string()),
    )?;
    let candidate = candidate::sealed(&store, &selection)?;
    complete(
        day,
        &Work::Correct(notice.to_string()),
        Done::Correct { candidate },
    )
}

/// Delivers the corrected page and resolves its notice.
pub fn deliver(day: &mut Day, notice: &str) -> Result<Step> {
    let work = Work::DeliverCorrection(notice.to_string());
    let sealed = need(
        day.newsroom.active()?.corrected(notice).cloned(),
        &work,
        "the corrected article",
    )?;
    candidate::verify(day.newsroom.store(), &sealed)?;
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), &sealed.reference, &receipted)?;
            corrections::resolve(day.newsroom.store(), notice, &receipted)?;
            Ok(Step::Completed)
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
```

```diff
diff --git a/crates/gazette/src/day/observing.rs b/crates/gazette/src/day/observing.rs
--- a/crates/gazette/src/day/observing.rs
+++ b/crates/gazette/src/day/observing.rs
@@ -1,9 +1,8 @@
-use super::{Step, Work};
+use super::{Step, Work, complete};
 use crate::error::{Error, Result};
 use crate::json;
 use crate::observe;
-use crate::record::{Done, Observed, Stage};
-use crate::roles::Round;
+use crate::record::Done;
 use crate::store::Ref;
 use crate::tasks::Day;
 use serde::{Deserialize, Serialize};
@@ -73,19 +72,12 @@ pub fn run(day: &mut Day) -> Result<Step> {
         return Err(Error::new("the observation checkpoint did not complete"));
     };
     observe::read_baseline(&store, &baseline)?;
-    Ok(Step::Done(
-        Work::Observe,
+    complete(
+        day,
+        &Work::Observe,
         Done::Observe {
-            baseline: baseline.clone(),
-            comparison: comparison.clone(),
-        },
-        Stage::Pitching {
-            observed: Observed {
-                baseline,
-                comparison,
-            },
-            round: Round::First,
-            challenge: None,
+            baseline,
+            comparison,
         },
-    ))
+    )
 }
```

`crates/gazette/src/day/pitching.rs`:

```rust
use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::handover;
use crate::record::Done;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use std::io;
use std::path::Path;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Pitch(round);
    let cycle = day.newsroom.active()?.clone();
    let observed = need(cycle.observed(), &work, "the observation")?;
    let challenge = match round {
        Round::First => None,
        Round::Second => Some(
            need(cycle.meeting(Round::First), &work, "the first meeting")?
                .0
                .clone(),
        ),
    };
    let root = day.root();
    let mut inputs = Inputs::default()
        .path("observation", &day.at(&observed.baseline))
        .path("observation comparison", &day.at(&observed.comparison))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"));
    if let Some(challenge) = &challenge {
        inputs = inputs.path("editor's challenge", &day.at(challenge));
    }
    let task = TaskKind::ReporterPitch.round(round);
    match run_task(day, TaskKind::ReporterPitch, &task, &inputs, accept)? {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted {
            output,
            value: files,
        } => {
            let output = day.reference(&output)?;
            complete(day, &work, Done::Pitch { output, files })
        }
    }
}

/// `recommendation.md` and at least one `pitches/*.md`, each nonblank UTF-8.
fn accept(output: &Path) -> std::result::Result<Vec<String>, String> {
    handover::prose(&output.join("recommendation.md"), "recommendation.md")?;
    let entries = fs::read_dir(output.join("pitches")).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            "pitches/ is missing".to_string()
        } else {
            format!("cannot read pitches/: {error}")
        }
    })?;
    pitch_files(entries)
}

fn pitch_files(
    entries: impl Iterator<Item = io::Result<fs::DirEntry>>,
) -> std::result::Result<Vec<String>, String> {
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read pitches/: {error}"))?;
        let Ok(name) = entry.file_name().into_string() else {
            return Err("a pitch file name is not UTF-8".into());
        };
        if name.ends_with(".md") {
            handover::prose(&entry.path(), &format!("pitches/{name}"))?;
            files.push(name);
        }
    }
    if files.is_empty() {
        return Err("pitches/ holds no .md pitch".into());
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_pitch_directory_entry_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("pitch.md"), "A pitch.\n").unwrap();
        let entry = fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap();
        let entries = [Ok(entry), Err(io::Error::other("the pitch listing failed"))];
        let problem = pitch_files(entries.into_iter()).unwrap_err();
        assert!(problem.contains("the pitch listing failed"), "{problem}");
    }

    #[test]
    fn an_unreadable_pitch_directory_reports_its_read_error() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let pitches = dir.path().join("pitches");
        fs::create_dir(&pitches).unwrap();
        fs::write(dir.path().join("recommendation.md"), "Recommend a pitch.\n").unwrap();
        fs::set_permissions(&pitches, fs::Permissions::from_mode(0o000)).unwrap();
        let problem = accept(dir.path()).unwrap_err();
        fs::set_permissions(&pitches, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(problem.contains("cannot read pitches/"), "{problem}");
    }
}
```

`crates/gazette/src/day/meeting.rs`:

```rust
use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::handover::{self, MeetingDecision};
use crate::record::{Done, MeetingOutcome};
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Meet(round);
    let cycle = day.newsroom.active()?.clone();
    let observed = need(cycle.observed(), &work, "the observation")?;
    let pitches = need(cycle.pitches(round), &work, "the pitches")?;
    let root = day.root();
    let output = day.at(&pitches.output);
    let mut inputs = Inputs::default()
        .path("pitches", &output.join("pitches"))
        .path("recommendation", &output.join("recommendation.md"))
        .path("pitch reporting", &output)
        .path("observation", &day.at(&observed.baseline))
        .path("observation comparison", &day.at(&observed.comparison))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"));
    if round == Round::Second {
        let (note, _) = need(cycle.meeting(Round::First), &work, "the first meeting")?;
        inputs = inputs.path("first meeting note", &day.at(note));
    }
    let task = TaskKind::EditorMeeting.round(round);
    let files = pitches.files.clone();
    let handed = run_task(day, TaskKind::EditorMeeting, &task, &inputs, |output| {
        handover::prose(&output.join("meeting.md"), "meeting.md")?;
        let bytes = fs::read(output.join("decision.json"))
            .map_err(|_| "decision.json is missing".to_string())?;
        MeetingDecision::parse(&bytes, &files, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let meeting = day.reference(&output.join("meeting.md"))?;
    let decision = match decision {
        MeetingDecision::Assign { pitch } => MeetingOutcome::Assign {
            pitch: pitches.output.join(&format!("pitches/{pitch}"))?,
        },
        MeetingDecision::SendBack {} => MeetingOutcome::SendBack {},
        MeetingDecision::Hold {} => MeetingOutcome::Hold {},
    };
    complete(day, &work, Done::Meet { meeting, decision })
}
```

```diff
diff --git a/crates/gazette/src/day/reporting.rs b/crates/gazette/src/day/reporting.rs
--- a/crates/gazette/src/day/reporting.rs
+++ b/crates/gazette/src/day/reporting.rs
@@ -1,9 +1,9 @@
-use super::{Step, Work, hold};
+use super::{Step, Work, complete, need};
 use crate::error::{Context, Result};
 use crate::handover::{self, SourceDescriptor};
 use crate::json;
 use crate::png_check;
-use crate::record::{Assigned, Done, Reported, SendBack, Stage};
+use crate::record::Done;
 use crate::roles::{Round, TaskKind};
 use crate::store::Ref;
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -11,26 +11,29 @@ use std::fs;
 use std::io;
 use std::path::Path;
 
-pub fn run(
-    day: &mut Day,
-    mut assigned: Assigned,
-    round: Round,
-    send_back: Option<SendBack>,
-) -> Result<Step> {
+pub fn run(day: &mut Day, round: Round) -> Result<Step> {
+    let work = Work::Report(round);
+    let cycle = day.newsroom.active()?.clone();
+    let observed = need(cycle.observed(), &work, "the observation")?;
+    let assignment = need(cycle.assignment(), &work, "the assignment")?;
     let root = day.root();
     let mut inputs = Inputs::default()
-        .path("assignment", &day.at(&assigned.assignment))
-        .path("meeting account", &day.at(&assigned.meeting))
-        .path("observation", &day.at(&assigned.observed.baseline))
+        .path("assignment", &day.at(&assignment.pitch))
+        .path("meeting account", &day.at(&assignment.meeting))
+        .path("observation", &day.at(&observed.baseline))
         .path("beat notes", &root.join("beats"))
         .path("delivered coverage", &root.join("coverage.json"))
         .path("held evidence", &root.join("evidence"));
-    if let Some(send_back) = &send_back {
+    let mut held_sources = Vec::new();
+    if round == Round::Second {
+        let send_back = need(cycle.send_back(), &work, "the first finish's send-back")?;
         inputs = inputs.path("editor's finishing send-back", &day.at(&send_back.note));
+        held_sources =
+            need(cycle.reporting(Round::First), &work, "the first reporting")?.held_sources;
     }
     let task = TaskKind::ReporterReport.round(round);
     let (output, sources) = match run_task(day, TaskKind::ReporterReport, &task, &inputs, accept)? {
-        Handed::Failed(problem) => return Ok(hold(Some(assigned.observed), problem)),
+        Handed::Failed(_) => return Ok(Step::Completed),
         Handed::Accepted { output, value } => (output, value),
     };
     let store = day.newsroom.store().clone();
@@ -51,28 +54,21 @@ pub fn run(
             json::sha256_hex(&durable)
         ))?;
         store.write_once(&reference, &durable)?;
-        if !assigned.held_sources.contains(&reference) {
-            assigned.held_sources.push(reference);
+        if !held_sources.contains(&reference) {
+            held_sources.push(reference);
         }
     }
     let beat = fs::read(output.join("beat.md")).context(|| "cannot read beat.md".to_string())?;
     store.replace(&Ref::new("beats/beat.md")?, &beat)?;
-    let reported = Reported {
-        assigned,
-        reporting: day.reference(&output)?,
-    };
-    Ok(Step::Done(
-        Work::Report(round),
+    let reporting = day.reference(&output)?;
+    complete(
+        day,
+        &work,
         Done::Report {
-            reporting: reported.reporting.clone(),
-            held_sources: reported.assigned.held_sources.clone(),
-        },
-        Stage::Writing {
-            reported,
-            round,
-            send_back,
+            reporting,
+            held_sources,
         },
-    ))
+    )
 }
 
 pub(crate) fn is_png(file: &str) -> bool {
```

`crates/gazette/src/day/writing.rs`:

```rust
use super::{Step, Work, complete, held_sources, need, render_command};
use crate::error::Result;
use crate::handover;
use crate::ids::StoryId;
use crate::record::Done;
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Write(round);
    let cycle = day.newsroom.active()?.clone();
    let assignment = need(cycle.assignment(), &work, "the assignment")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let story = StoryId::from(&cycle.id);
    let root = day.root();
    let task = TaskKind::Writer.round(round);
    let output = root
        .join("work")
        .join(cycle.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assignment.pitch))
        .path("meeting account", &day.at(&assignment.meeting))
        .path("delivered coverage", &root.join("coverage.json"))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .text(
            "held source descriptors",
            held_sources(day, &reporting.held_sources),
        )
        .text("render command", render_command(day, &story, &output));
    if round == Round::Second {
        let send_back = need(cycle.send_back(), &work, "the first finish's send-back")?;
        inputs = inputs
            .path("editor's finishing send-back", &day.at(&send_back.note))
            .path("current article", &day.at(&send_back.article))
            .path("current page", &day.at(&send_back.page));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::Writer, &task, &inputs, |output| {
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &story,
            &output.join("preview"),
            &base_url,
            None,
        )?;
        let note = output.join("note.md");
        if fs::symlink_metadata(&note).is_err() {
            return Ok(false);
        }
        handover::prose(&note, "note.md").map(|_| true)
    })?;
    let (output, has_note) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let done = Done::Write {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        note: if has_note {
            Some(day.reference(&output.join("note.md"))?)
        } else {
            None
        },
    };
    complete(day, &work, done)
}
```

`crates/gazette/src/day/standards.rs`:

```rust
use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::handover;
use crate::record::Done;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Check(round);
    let cycle = day.newsroom.active()?.clone();
    let written = need(cycle.written(round), &work, "the draft")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let inputs = Inputs::default()
        .path("page", &day.at(&written.page))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .path("held evidence", &day.root().join("evidence"));
    let task = TaskKind::Standards.round(round);
    let handed = run_task(day, TaskKind::Standards, &task, &inputs, |output| {
        handover::prose(&output.join("findings.md"), "findings.md").map(|_| ())
    })?;
    match handed {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted { output, .. } => {
            let findings = day.reference(&output.join("findings.md"))?;
            complete(day, &work, Done::Check { findings })
        }
    }
}
```

`crates/gazette/src/day/finishing.rs`:

```rust
use super::{Step, Work, complete, held_sources, need, render_command};
use crate::article::Article;
use crate::coverage::VersionKind;
use crate::error::{Context, Error, Result};
use crate::handover::{self, FinishDecision};
use crate::ids::StoryId;
use crate::publish::candidate;
use crate::record::{Done, FinishOutcome};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Finish(round);
    let cycle = day.newsroom.active()?.clone();
    let assignment = need(cycle.assignment(), &work, "the assignment")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let written = need(cycle.written(round), &work, "the draft")?;
    let findings = need(cycle.findings(round), &work, "the standards findings")?;
    let story = StoryId::from(&cycle.id);
    let root = day.root();
    let task = TaskKind::EditorFinish.round(round);
    let output = root
        .join("work")
        .join(cycle.id.as_str())
        .join("tasks")
        .join(&task)
        .join("attempt-1/output");
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assignment.pitch))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .path("writer article", &day.at(&written.article))
        .path("writer page", &day.at(&written.page))
        .text(
            "held source descriptors",
            held_sources(day, &reporting.held_sources),
        )
        .path("standards findings", &day.at(findings))
        .path("meeting account", &day.at(&assignment.meeting))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .text("render command", render_command(day, &story, &output));
    if let Some(note) = &written.note {
        inputs = inputs.path("writer's note", &day.at(note));
    }
    if round == Round::Second {
        let (note, _) = need(cycle.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let accepted_story = story.clone();
    let handed = run_task(day, TaskKind::EditorFinish, &task, &inputs, |output| {
        handover::prose(&output.join("finish.md"), "finish.md")?;
        render::render_to_directory(
            &store,
            &output.join("article.json"),
            &accepted_story,
            &output.join("preview"),
            &base_url,
            None,
        )?;
        let bytes = fs::read(output.join("decision.json"))
            .map_err(|_| "decision.json is missing".to_string())?;
        FinishDecision::parse(&bytes, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let note = day.reference(&output.join("finish.md"))?;
    let decision = match decision {
        FinishDecision::Approve {} => {
            let bytes = fs::read(output.join("article.json"))
                .context(|| "cannot read the approved article".to_string())?;
            let article = Article::parse(&bytes).map_err(Error::new)?;
            let sources = article
                .citations()
                .into_iter()
                .map(Ref::new)
                .collect::<Result<Vec<_>>>()?;
            let selection = candidate::record(
                &store,
                &candidate::story_name(&cycle.id),
                story,
                VersionKind::Article,
                &bytes,
                sources,
                None,
            )?;
            FinishOutcome::Approve {
                candidate: candidate::sealed(&store, &selection)?,
            }
        }
        FinishDecision::Spike {} => FinishOutcome::Spike {},
        FinishDecision::SendBack { target } => FinishOutcome::SendBack {
            target,
            article: day.reference(&output.join("article.json"))?,
            page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        },
    };
    complete(day, &work, Done::Finish { note, decision })
}
```

`crates/gazette/src/day/delivering.rs`:

```rust
use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::tasks::Day;
use time::OffsetDateTime;

/// Delivers the approved story. Delivery reads the sealed candidate alone.
pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Deliver;
    let sealed = need(
        day.newsroom.active()?.approved().cloned(),
        &work,
        "the approved story",
    )?;
    candidate::verify(day.newsroom.store(), &sealed)?;
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), &sealed.reference, &receipted)?;
            complete(
                day,
                &work,
                Done::Deliver {
                    receipt: receipted.receipt,
                },
            )
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
```

```diff
diff --git a/crates/gazette/src/day/review.rs b/crates/gazette/src/day/review.rs
--- a/crates/gazette/src/day/review.rs
+++ b/crates/gazette/src/day/review.rs
@@ -5,7 +5,7 @@ use crate::craft;
 use crate::error::{Error, Result};
 use crate::handover::{self, Learning};
 use crate::ids::CycleId;
-use crate::record::{CycleResult, Observed, Outcome};
+use crate::record::{CycleResult, Outcome};
 use crate::roles::TaskKind;
 use crate::store::{Ref, Store};
 use crate::tasks::{Day, Handed, Inputs, run_task};
@@ -26,14 +26,15 @@ struct ReviewOutcome {
     started_at: OffsetDateTime,
 }
 
-pub fn run(
-    day: &mut Day,
-    outcome: Outcome,
-    observed: Option<Observed>,
-    failure: Option<String>,
-) -> Result<Step> {
+/// Hands the day's outcome to the reader's editor, applies what the review
+/// returns and closes the cycle. A failed hand-over is carried into the
+/// cycle's result.
+pub fn run(day: &mut Day, outcome: Outcome) -> Result<Step> {
     let store = day.newsroom.store().clone();
-    let id = day.newsroom.active()?.id.clone();
+    let cycle = day.newsroom.active()?.clone();
+    let observed = cycle.observed();
+    let failure = cycle.failure().map(String::from);
+    let id = cycle.id;
     let root = day.root();
     let outcome_ref = Ref::new(format!("work/{id}/review-outcome.json"))?;
     let saved = if store.exists(&outcome_ref)? {
@@ -124,7 +125,7 @@ pub fn run(
         }
     }
     close(&mut day.newsroom, &result)?;
-    Ok(Step::Stop(0))
+    Ok(Step::Completed)
 }
 
 /// `critique.md` is prose; `learning.json` names known roles with prose
```

- [ ] **Step 7: Read abandonment's guards from the outcomes**

`crates/gazette/src/day/abandon.rs`. The refusals and their order are the ones
abandonment has: a delivery waiting to be recorded, a review that has started,
a live role, an unresolved delivery, and a verified delivery of a candidate
this cycle sealed.

```rust
use super::{Work, close};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::CycleId;
use crate::newsroom::Newsroom;
use crate::record::{CycleResult, Done, Outcome};
use crate::store::Ref;

/// Ends an active cycle before its delivery or review is committed.
pub fn abandon(config: Config, id: CycleId, reason: &str) -> Result<u8> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::new("--reason must say why the cycle is abandoned"));
    }
    let mut newsroom = Newsroom::open(&config.newsroom)?;
    let active = newsroom
        .record()
        .cycle
        .clone()
        .filter(|cycle| cycle.id == id)
        .ok_or_else(|| Error::new(format!("cycle {id} is not active")))?;
    let store = newsroom.store().clone();
    let waiting =
        || Error::new("run the cycle again to finish recording the delivery before abandoning it");
    if active.done.contains_key(&Work::Deliver.name()) {
        return Err(waiting());
    }
    let reviewing = store.exists(&Ref::new(format!("work/{id}/review-outcome.json"))?)?
        || active.tasks.contains_key("readers-editor")
        || active
            .invocation
            .as_ref()
            .is_some_and(|invocation| invocation.task == "readers-editor");
    if reviewing {
        return Err(Error::new(format!(
            "the reader's editor has started reviewing cycle {id}; its outcome stands"
        )));
    }
    if let Some(invocation) = &active.invocation
        && let Some(live) = agent_launch::liveness(&store.path(&invocation.dir))
    {
        return Err(Error::new(format!(
            "a live role prevents abandonment: {live}"
        )));
    }
    if let Some(delivery) = newsroom.record().unresolved_delivery() {
        return Err(Error::new(format!(
            "delivery {} is {}; an unresolved delivery prevents abandonment; run the cycle again to finish recording the delivery",
            delivery.action, delivery.status
        )));
    }
    // A candidate this cycle sealed whose verified delivery the cycle has not
    // yet recorded: the approved story, or a correction still unresolved.
    let mut undelivered: Vec<&Ref> = active
        .approved()
        .map(|sealed| &sealed.reference)
        .into_iter()
        .collect();
    for (name, done) in &active.done {
        if let (Some(Work::Correct(notice)), Done::Correct { candidate }) =
            (Work::parse(name), done)
            && !store.exists(&Ref::new(format!("corrections/resolved/{notice}.json"))?)?
        {
            undelivered.push(&candidate.reference);
        }
    }
    if newsroom
        .record()
        .publication
        .as_ref()
        .is_some_and(|delivery| undelivered.contains(&&delivery.selection))
    {
        return Err(waiting());
    }
    let result = CycleResult {
        baseline: active.observed().map(|observed| observed.baseline),
        cycle: id,
        outcome: Outcome::Abandoned,
        receipt: None,
        reviewed: false,
        failure: None,
        review_failure: None,
        reason: Some(reason.to_string()),
    };
    close(&mut newsroom, &result)?;
    Ok(0)
}
```

- [ ] **Step 8: Run the tests to see them pass**

Run: `cargo test -p gazette --no-fail-fast --test controller --test abandon --test newsroom --test corrections --test delivery --test recovery --test outcomes`
Expected: every test passes: 3 in `controller`, 11 in `abandon`, 10 in `newsroom`, 3 in `corrections`, 6 in `delivery`, 9 in `recovery`, 4 in `outcomes`.

- [ ] **Step 9: Confirm one authority orders the day**

```bash
grep -rn "Stage" crates/ ; grep -rln "rust_rule_engine" crates/
```

Expected: the first command prints nothing, and the second prints only `crates/gazette/src/day/rules.rs`.

- [ ] **Step 10: Run the three checks and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
git add crates/gazette
git commit -m "Order the newspaper day by its rules"
```

---

### Task 7: The documents

Spec step 5. One new document explains the controller; operations, the
newsroom design and the README point to it.

**REQUIRED SUB-SKILL:** use `weforge:documentation` for this task. The text
below is the content to land; the skill's checks apply to it against the
built binary.

**Files:**
- Create: `docs/gazette-controller.md`
- Modify: `docs/operations.md`, `docs/gazette-newsroom-design.md`, `README.md`

**Interfaces:**
- Consumes: the commands, file paths, fact names, rule names and messages of Tasks 1 to 6.
- Produces: the anchors `docs/gazette-controller.md#inspecting-a-decision`, linked from operations.

- [ ] **Step 1: Write `docs/gazette-controller.md`**

````markdown
# Gazette's controller

Nineteen rules in one file decide what Gazette's newsroom does next. Open
[`crates/gazette/rules/day.grl`](../crates/gazette/rules/day.grl) and the whole
order of the newspaper day is there to read: corrections before observation,
one send-back at the story meeting, one at the finish, the reader's editor at
every ending. Ask `gazette decide` and it shows which rule fired and what each
comparison in it read.

> Triggers wake the controller. Observed state determines eligible work. Rules
> propose actions. Processors perform the work.

Editorial judgment stays with the five roles. A rule says when a judgment is
needed and what its recorded result makes eligible. The
[newsroom design](gazette-newsroom-design.md) describes the day the rules
order, and [operations](operations.md) describes running it.

## A pass

`gazette cycle --cycle <id>` names a cycle and holds the newsroom lock while
the controller runs passes:

```text
gazette cycle
     ↓
observe the newsroom  →  project the snapshot
     ↓
evaluate day.grl      →  work requests
     ↓
dispatch one request  →  processor runs, records its outcome
     ↓
observe again
```

| Layer | Where | Owns |
| --- | --- | --- |
| Trigger | `gazette cycle --cycle <id>` | Naming the cycle and asking the controller to reconsider it. |
| Observation | `day/facts.rs` | Reading the record, the pending corrections and the files the outcomes name, and projecting the snapshot. |
| Rules | `rules/day.grl`, `day/rules.rs` | Evaluating the snapshot and returning work requests, or failing as a whole. |
| Controller | `day/mod.rs` | The pass: observe, evaluate, dispatch, repeat until the day settles. |
| Dispatcher | `day/mod.rs` | Accepting one request and calling its processor. |
| Processors | `day/corrections.rs` … `day/review.rs` | The bounded work, its effects and its recorded outcome. |

A pass settles in one of these ways:

| The pass finds | The command |
| --- | --- |
| one request | dispatches it and observes again |
| no active cycle | exits 0: the review closed the day |
| a processor waiting on the publication target | exits 1 with the processor's reason |
| two different requests | exits 2, naming both and the rules that proposed them |
| an active cycle and no request | exits 2: no rule proposes work for this state |
| the same snapshot after a completed dispatch | exits 2, naming the work that changed nothing |
| a failed observation or evaluation | exits 2; nothing is dispatched |

A processor's return wakes nothing by itself. It goes back to the controller,
which observes and evaluates again, and a restarted `gazette cycle` enters at
the same place.

## Outcomes

The record stores what each completed piece of work produced, under the work's
name, in the active cycle's `done`:

| Work | Outcome recorded |
| --- | --- |
| `correct-<notice>` | the delivery candidate for the corrected article, with the SHA-256 of its `candidate.json` |
| `observe` | the baseline and its comparison |
| `pitch-1`, `pitch-2` | the pitch output and its pitch files |
| `meet-1`, `meet-2` | the meeting account and the decision: assign with its pitch, send back, or hold |
| `report-1`, `report-2` | the reporting and the held source descriptors, accumulated |
| `write-1`, `write-2` | the article, its page and the optional note |
| `check-1`, `check-2` | the findings |
| `finish-1`, `finish-2` | the finishing note and the decision: approve with its sealed candidate; send back to reporter or writer with the article and page sent back; or spike |
| `deliver` | the receipt |

A corrected page's delivery is recorded in `corrections/resolved/<notice>.json`,
and the review's completion is the cycle's result under `cycles/`.

A processor writes its outcome after its hand-over was accepted and its effects
were applied, in one atomic replacement of `record.json`. Work without an
outcome is not done, whatever files its attempt left behind: the next pass
proposes it again, the accepted hand-over is returned without a launch, and the
effects are applied again. Each effect is a write-once file or a whole-file
replacement.

## Facts

Observation projects one snapshot per pass. Every fact is always present and
typed.

| Fact | Type | Meaning |
| --- | --- | --- |
| `Cycle.failed` | boolean | A hand-over other than the reader's editor's failed after its repair. |
| `Corrections.pending` | integer | Notices without a resolution. |
| `Correction.id` | string | The oldest pending notice, or empty. |
| `Correction.edited` | boolean | That notice has its recorded candidate in this cycle. |
| `Observation.done` | boolean | |
| `Pitch1.done`, `Pitch2.done` | boolean | |
| `Meeting1.decision`, `Meeting2.decision` | string | `none`, `assign`, `send_back`, `hold` |
| `Report1.done`, `Report2.done` | boolean | |
| `Draft1.done`, `Draft2.done` | boolean | |
| `Check1.done`, `Check2.done` | boolean | |
| `Finish1.decision`, `Finish2.decision` | string | `none`, `approve`, `send_back_reporter`, `send_back_writer`, `spike` |
| `Story.delivered` | boolean | |

Facts are states, decisions, a count and an identifier. A path, a role's prose
and a reporter's captured bytes stay in the newsroom; `gazette decide` prints
none of them. The rules read no clock: the adapter evaluates at a fixed
timestamp.

The snapshot also carries the saved role with whether its process is live, and
the status of the recorded delivery. `gazette decide` shows them; the rules do
not read them.

Observation refuses the newsroom, and nothing is dispatched, when:

- the record does not parse;
- a file an outcome names is missing;
- an outcome exists without the outcome it was made from: a finish without its
  standards reading, a reading without its draft, a draft without its
  reporting, a second round without the send-back that calls for it;
- a recorded candidate's `candidate.json` no longer has the SHA-256 its outcome
  recorded, or its sealed article no longer has the SHA-256 the candidate
  records;
- a pending correction names a story with no delivered version.

## Reading `day.grl`

A rule has a name, one `when` and one action:

```grl
rule "ReportTheAssignment" no-loop true {
    when
        Cycle.failed == false &&
        (Meeting1.decision == "assign" || Meeting2.decision == "assign") &&
        Report1.done == false
    then
        Propose("report", 1);
}
```

Read it aloud: when no hand-over has failed, either meeting assigned a story
and the first reporting is not done, propose the first reporting. Each rule
states all of its own prerequisites, so the order of the rules in the file
carries no meaning.

`Propose` names a kind of work and, where the kind has one, its round, its
correction or its review outcome:

| `Propose` | Work |
| --- | --- |
| `Propose("correct", Correction.id)` | the editor corrects the oldest pending notice's story |
| `Propose("deliver-correction", Correction.id)` | the corrected page is delivered and the notice resolved |
| `Propose("observe")` | the seed is observed |
| `Propose("pitch", 1)`, `Propose("pitch", 2)` | the reporter pitches |
| `Propose("meet", 1)`, `Propose("meet", 2)` | the story meeting |
| `Propose("report", 1)`, `Propose("report", 2)` | the reporter reports |
| `Propose("write", 1)`, `Propose("write", 2)` | the writer writes |
| `Propose("check", 1)`, `Propose("check", 2)` | standards reads the page |
| `Propose("finish", 1)`, `Propose("finish", 2)` | the editor finishes |
| `Propose("deliver")` | the approved story is delivered |
| `Propose("review", "approved")`, `"hold"`, `"spike"` | the reader's editor reviews the ending and closes the cycle |

The one-send-back limits are visible as absences: the file holds no rule for a
third meeting or a third finish.

The file's layout is fixed. Rules are separated by blank lines, a comment is a
whole line beginning `//`, comparisons use `==` (and `>` for the count), and a
group is parenthesized where its operator differs from the one around it.

## The adapter's guards

`day/rules.rs` is the only module that names `rust_rule_engine`, pinned at
exactly 1.21.7. It offers `Rules::compiled()`, `evaluate` and `explain`, and
it answers behaviour measured against that version:

| The engine | The adapter |
| --- | --- |
| parses text that is not GRL into zero rules, and skips text between and around rules | accounts for the whole source |
| accepts a comparison between a fact and a literal of another type, which then never holds | checks every comparison against the fact's declared type, and a string literal against the fact's declared values |
| hands any arguments to an action handler | builds each `Propose` into a piece of Gazette work at load |
| fires a rule without `no-loop` on every cycle up to its bound and reports success | refuses a rule without `no-loop`, and fails an evaluation that reaches the bound |
| remembers `no-loop` firings across evaluations | builds a fresh engine for each evaluation |
| reads a missing or mistyped fact as false | builds facts from the typed snapshot, and refuses a rule naming a fact outside it |
| keeps the proposals collected before an action fails | returns either a whole decision or an error |
| lets a rule assign to facts, log to stdout or call a method | refuses any action other than `Propose`, and evaluates a copy of the facts |
| passes duplicates through in priority order | returns a sorted set |

The file a reader opens is the policy the engine evaluates. The adapter gives
each rule to the engine's parser, writes the parsed rule back out in the fixed
layout and requires that text to equal the file's, whitespace aside. A
character the parser skipped is missing from what it parsed, so the comparison
fails and the file is refused.

`gazette cycle` validates the rules before it claims a cycle.

## Inspecting a decision

```sh
gazette decide --config /absolute/path/gazette.toml
gazette decide --config /absolute/path/gazette.toml --work deliver
```

`decide` reads the newsroom without taking its lock and changes nothing. It
prints the cycle, the facts, the SHA-256 of `day.grl` with the engine's
version, the proposed work, the rules that fired, the saved role and the
recorded delivery. With `--work` it adds each rule that proposes that work
and, for every comparison in it, the value read and whether it held:

```json
{
  "cycle": "2026-10-01",
  "facts": {
    "Cycle.failed": false,
    "Finish1.decision": "approve",
    "Finish2.decision": "none",
    "Story.delivered": false
  },
  "rules": {
    "sha256": "f55b99428351f39b27cb1bd928119516bb0a22b57f3d4a6d110534d6c12299b8",
    "engine": "rust-rule-engine 1.21.7"
  },
  "proposed": ["deliver"],
  "fired": ["DeliverTheApprovedStory"],
  "role": null,
  "delivery": null,
  "explanation": [
    {
      "rule": "DeliverTheApprovedStory",
      "when": {
        "all": [
          {"comparison": {"fact": "Cycle.failed", "operator": "==", "literal": false, "value": false, "held": true}},
          {"any": [
            {"comparison": {"fact": "Finish1.decision", "operator": "==", "literal": "approve", "value": "approve", "held": true}},
            {"comparison": {"fact": "Finish2.decision", "operator": "==", "literal": "approve", "value": "none", "held": false}}
          ]},
          {"comparison": {"fact": "Story.delivered", "operator": "==", "literal": false, "value": false, "held": true}}
        ]
      }
    }
  ]
}
```

The example shows four of the eighteen facts and is laid out compactly; the
command prints every fact, one value to a line. Work is named as it is
recorded: `observe`, `pitch-1`, `finish-2`, `deliver`, `review-hold`,
`correct-<notice>`. On an idle newsroom `cycle` is `null`, the facts carry the
pending corrections, and `delivery` is the recorded delivery.

## Three decisions in Rust

- The one repair a hand-over receives belongs to executing a hand-over.
- The decisions a role may return in each round belong to accepting its
  return: the second meeting may only assign or hold, and the second finish
  may only approve or spike.
- The guards on `gazette abandon` read the recorded outcomes directly, so a
  cycle that observation refuses can still be abandoned.

## Where another engine would fit

Three seams bound the rule engine. Another engine, or plain Rust, replaces
`day/rules.rs` by meeting them:

- **The adapter's guards.** The table above is the contract: a whole source,
  typed comparisons, `Propose` as the only action, and a whole decision or an
  error.
- **The pass and its settling conditions.** The controller needs a set of work
  requests with the rules that proposed them. One request is dispatched; none,
  or two, stops the command.
- **The shape of `decide`.** The facts, the proposals, the rules that fired
  and, per rule, its comparisons with the value read and whether each held.
````

- [ ] **Step 2: Check the document against the binary**

```bash
sha256sum crates/gazette/rules/day.grl
grep -c '^rule "' crates/gazette/rules/day.grl
```

Expected: the hash equals the `sha256` in the document's `decide` example, and the count is 19. If `day.grl` differs by a byte from Task 3's block, the hash differs: put the hash the command prints into the example.

- [ ] **Step 3: Update operations, the newsroom design and the README**

````diff
diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -26,6 +26,17 @@ the cycle and its decisions. To configure and run it, follow
 [operations](docs/operations.md#configure-and-run), which also covers recovery,
 retention and upgrades.
 
+The order of the day is nineteen rules in
+[`crates/gazette/rules/day.grl`](crates/gazette/rules/day.grl), compiled into
+the binary. `gazette decide` prints the facts the rules read, the work they
+propose and, for a named piece of work, what holds it back:
+
+```sh
+gazette decide --config /absolute/path/gazette.toml --work finish-2
+```
+
+The [controller](docs/gazette-controller.md) explains how to read the rules.
+
 ## Hand-overs
 
 Every invocation receives, in this exact order, the charter compiled into the
diff --git a/docs/gazette-newsroom-design.md b/docs/gazette-newsroom-design.md
--- a/docs/gazette-newsroom-design.md
+++ b/docs/gazette-newsroom-design.md
@@ -128,7 +128,11 @@ editor; a craft revision alone cannot correct the public page.
 ## What the code does
 
 The runtime observes and retains sources, launches roles, routes decisions,
-renders articles and delivers immutable releases. It checks that cited
+renders articles and delivers immutable releases. The order of the day is
+stated as rules in one file, `crates/gazette/rules/day.grl`: each rule reads
+what the day's completed work recorded and proposes the next piece of work.
+The [controller](gazette-controller.md) describes the rules, the facts they
+read and `gazette decide`, which shows why the day is where it is. It checks that cited
 descriptors and captured bytes exist and retains valid PNG captures as figure
 assets. Writer, finishing and correction articles must render before acceptance.
 These are mechanical checks; they do not judge what a source proves or whether
diff --git a/docs/operations.md b/docs/operations.md
--- a/docs/operations.md
+++ b/docs/operations.md
@@ -54,9 +54,11 @@ and `rad self --alias`, without reading private-key bytes.
 [`gazette/agents.toml`](../gazette/agents.toml) binds each newsroom role to a
 harness, model and effort, and is compiled into the binary. Model choice
 belongs to that file, not to the configuration; a model change is a patch to
-the bindings and a new build. Before starting a cycle, Gazette checks the
-identity and that each bound harness is on `PATH`. A failed check leaves no
-newly active cycle.
+the bindings and a new build. The order of the day is compiled in the same
+way, from [`crates/gazette/rules/day.grl`](../crates/gazette/rules/day.grl).
+Before starting a cycle, Gazette validates those rules and checks the identity
+and that each bound harness is on `PATH`. A failed check leaves no newly
+active cycle.
 
 Run a cycle:
 
@@ -79,6 +81,23 @@ gazette inspect --config /absolute/path/gazette.toml
 gazette inspect --config /absolute/path/gazette.toml --cycle 2026-10-01
 ```
 
+The record's active cycle lists, under `done`, what each completed piece of
+work produced.
+
+See why the day is where it is:
+
+```sh
+gazette decide --config /absolute/path/gazette.toml
+gazette decide --config /absolute/path/gazette.toml --work finish-2
+```
+
+`gazette decide` prints the facts Gazette observes, the work the rules propose
+from them, the rules that fired, the saved role and the recorded delivery. With
+`--work` it adds each rule that proposes that work and what every comparison
+in it read. It takes no lock and changes nothing, so it can run beside a
+cycle. The [controller](gazette-controller.md#inspecting-a-decision) describes
+its output.
+
 ## The newsroom
 
 A newsroom is a directory marked by `newsroom.json`, which names its format,
@@ -111,10 +130,16 @@ article and source captures remain available in the newsroom.
 
 ## Interruption and recovery
 
-`record.json` is replaced atomically under the newsroom lock. Before launch,
-Gazette saves a role's concrete inputs, prompt, invocation directory and argv;
-the harness runs only after its process ID, process group and start token are
-saved. A restart behaves as follows:
+`record.json` is replaced atomically under the newsroom lock. It stores what
+each completed piece of work produced. Running a cycle again observes those
+outcomes and proposes the work that is eligible from them, so a restart enters
+the day where every other pass does. Work whose outcome was not recorded is
+proposed again: an accepted hand-over is returned without another launch, and
+its effects are applied again.
+
+Before launch, Gazette saves a role's concrete inputs, prompt, invocation
+directory and argv; the harness runs only after its process ID, process group
+and start token are saved. A restart behaves as follows:
 
 - a live saved process prevents a duplicate launch;
 - a settled, successful process with a usable hand-over is accepted once;
@@ -132,6 +157,11 @@ saved. A restart behaves as follows:
 SIGTERM or SIGINT to `gazette cycle` terminates the running role's process
 group, records its exit facts and exits 2. Run the cycle again to resume it.
 
+A cycle also exits 2, and launches nothing, when a recorded outcome no longer
+holds together: a file it names is missing, an outcome lacks the outcome it
+was made from, or an approved candidate's bytes changed after its approval.
+The message names the outcome. Restore the file, or abandon the cycle.
+
 Delivery recovery is separate from agent recovery. A local candidate, release
 and intent all exist before activation. If activation's reply is lost, rerun the
 same cycle. Gazette inspects the target and, if the intended release is current,
@@ -201,7 +231,11 @@ craft changes; adopting the changed guidance there takes a deliberate
 reconciliation committed to its craft repository, never a reset or silent
 overwrite. Assess changed founding craft on a fresh newsroom.
 
-Finish or abandon active work before upgrading.
+Finish or abandon active work before upgrading or rolling back. An idle
+newsroom's record is the same bytes under either version. A record that holds
+an active cycle belongs to the version that saved it: a version that orders the
+day by rules refuses an active cycle that carries a `stage`, and a version that
+keeps a `stage` refuses one that carries `done`.
 
 ## Delivery invariants
 
````

- [ ] **Step 4: Check every link and name**

```bash
ls crates/gazette/rules/day.grl docs/gazette-controller.md
grep -n "gazette-controller.md" README.md docs/operations.md docs/gazette-newsroom-design.md
```

Expected: both files exist, and each of the three documents links the controller document. Read `docs/gazette-controller.md` once more against `crates/gazette/src/day/facts.rs` (`Facts::DECLARED`) and `crates/gazette/src/day/mod.rs` (the settling messages): every fact, type and settling condition in the document matches the code.

- [ ] **Step 5: Run the three checks, confirm acceptance 1 and 2, and commit**

```bash
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
grep -rn "Stage" crates/ ; grep -rln "rust_rule_engine" crates/
git add README.md docs
git commit -m "Document the controller, day.grl and gazette decide"
```

Expected: the checks pass, no `Stage` remains and only `crates/gazette/src/day/rules.rs` names the rule engine. Report that acceptance 3, the live cycle on a fresh newsroom with `gazette decide` asked at each step, remains for the supervising session.
