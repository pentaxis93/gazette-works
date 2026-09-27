# Gazette's Rust Runtime Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace Gazette's Python runtime with one Rust binary, `gazette`, that
runs the same newspaper day against a new typed newsroom, launches roles through
a Gazette-free `agent-launch` crate, and proves each documented guarantee with a
test at the binary's edges.

**Architecture:** A Cargo workspace of three crates. `crates/gazette` holds the
runtime as a library and the `gazette` binary: typed configuration, record and
hand-overs; a write-once store; observation; rendering with `maud`; delivery over
the unchanged host protocol; and the day as one function per stage.
`crates/agent-launch` launches one agent process behind a pre-exec gate and
recovers knowledge of it after a crash. `crates/gazette-fakes` is the test
double for every edge: a multi-call binary that plays `codex`, `claude`, `rad`
and `ssh`, plus in-process HTTP and HTTPS servers for the seed and the public
site. The doctrine in `gazette/` is compiled into the binary unchanged.

**Tech Stack:** Rust 1.98.0 (edition 2024, resolver 3); clap, serde,
serde_json, toml, thiserror, sha2, tar, tempfile, signal-hook, libc, time,
reqwest (blocking, rustls with native roots), bs58, png, crc32fast, maud; tests
add rcgen and rustls; the `git` command line.

**Spec:** `docs/superpowers/specs/2026-09-27-rust-runtime-design.md`. Read it
before any task; this plan argues from it and names where it refines it.

## Global Constraints

- Toolchain: `rust-toolchain.toml` pins `channel = "1.98.0"` with `components = ["rustfmt", "clippy"]` and `profile = "minimal"`.
- Workspace: `edition = "2024"`, `resolver = "3"`, `rust-version = "1.98.0"`, `license = "MIT"`; every shared dependency version is declared once in `[workspace.dependencies]` and inherited with `.workspace = true`.
- `unsafe_code = "deny"` for the workspace. Only `crates/agent-launch/src/sys.rs` allows it, with a `// SAFETY:` comment on every block.
- Run `cargo fmt` before every commit; the code in this plan is correct Rust but not always in rustfmt's line layout.
- Checks that must pass at the end of every task: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, all from the repository root. Until Task 19 removes it, `python3 -m unittest` must also keep passing (no task before 19 touches Python files).
- Every guarantee test is written first and run to see it fail for the reason it names before the code that satisfies it exists. Record the failing output in the task's report.
- The charter, craft, hand-over notes, `gazette/agents.toml` and `gazette/site.css` are unchanged in content and path.
- Stored JSON has one form: `gazette::json::to_bytes` (two-space pretty print, trailing newline, struct fields in declaration order, maps as `BTreeMap`). Every content hash is SHA-256 over those bytes, as lowercase hex.
- A cycle ID and a story ID match `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`.
- Any refused input or failed step prints `gazette: <reason>` on standard error and exits 2; `gazette cycle` exits 0 when the cycle completes or was complete, and 1 when delivery is pending, uncertain, blocked or in flight.
- Where clippy's `large_enum_variant` fires on a record or step enum, allow it on that type with a one-line reason; do not box record fields.
- All repository text is public copy: comments and docs state what the code does, never its history.
- Commits: `GIT_AUTHOR_NAME=pentaxis93 GIT_AUTHOR_EMAIL=git@pentaxis93.dev GIT_COMMITTER_NAME=pentaxis93 GIT_COMMITTER_EMAIL=git@pentaxis93.dev git commit …` (git config carries no identity here). Messages state what the commit makes true, in the imperative, for a reader who knows nothing of its history.
- Before Task 19, the accepted feed patch `46671ab` must be merged to `main` and this branch rebased onto it (`git fetch rad && git rebase rad/main`); stop and report if it is not merged.

## Review Focus

These five conditions follow from the spec but no guarantee in it names them;
each line's test is added to the task that owns the code.

- **A seed whose listing never ends** (every page full): observation stops at 1,000 pages and records a blocker or gap instead of looping. Test in Task 10.
- **A newsroom path containing spaces or shell metacharacters**: the render command handed to roles quotes every path so a role can paste it into a shell. Test in Task 14.
- **A delivery resumed on a later UTC day**: the release prepared first is reused from `publications/<action>/release/`, so the story keeps the date it was prepared with and the release ID never changes. Test in Task 11.
- **`gazette inspect` pointed at a missing newsroom path**: it reports that no newsroom exists and founds nothing. Test in Task 14.
- **A reporter capture named `chart.PNG`**: the suffix is matched without regard to case, so it passes the PNG check and is retained as a figure asset. Test in Task 14.

## Refinements of the spec

The plan settles five details the spec leaves open or states imprecisely; each
is recorded here so reviewers judge them once.

1. **PNG checksums.** The `png` crate skips the CRC of ancillary chunks it does
   not interpret and does not check palette indices (verified against png
   0.18.1). Gazette's own chunk walk verifies every chunk's CRC with
   `crc32fast`, and the palette check decodes with identity transformations.
2. **Stage facts.** `Standards` carries `first_note: Option<Ref>` so a second
   finish receives the first finishing note; `SendBack` passes through
   `Writing` into `Standards` that way.
3. **Tagged unit variants.** serde lets unit variants of an internally tagged
   enum ignore extra fields, so decisions and stages with no facts are empty
   struct variants (`Hold {}`), which refuse unknown fields.
4. **Signal registration.** The coordinator registers SIGTERM and SIGINT once
   per `gazette cycle` and passes the `Interrupt` to every launch; the launcher
   acts on it while it waits and the day loop checks it between stages.
   (signal-hook does not restore the default action when a registration is
   dropped, so per-launch registration would leave the coordinator ignoring
   signals between launches.)
5. **Citation numbering.** Each distinct held source is numbered at its first
   citation in reading order; a repeated citation reuses its number, and the
   sources list names each source once. Container citations of a list or
   comparison render after its items.

## Build order

The tasks build the riskiest machinery first — the launcher, the fakes and
delivery — and grow the day in increments whose guarantee tests fail for the
reason they name. Until Task 17 the runtime refuses to resume an interrupted
task, and until Task 18 it refuses to resume an unresolved delivery; those
tasks add recovery and reconciliation behind their own failing tests.

| Task | Deliverable |
| --- | --- |
| 1 | Workspace, errors, stored JSON, IDs, roles and compiled doctrine |
| 2 | Configuration and role bindings |
| 3 | Newsroom-relative references and the write-once store |
| 4 | `agent-launch`: the gate, launch, liveness and signals |
| 5 | Article, source descriptor, decisions and learning |
| 6 | The PNG check |
| 7 | The renderer and `gazette render` |
| 8 | `gazette-fakes` and the guarantee-suite harness |
| 9 | The record, founding, the marker and the lock |
| 10 | Observation and comparison |
| 11 | Candidates, releases, the host protocol and first delivery |
| 12 | Craft learning |
| 13 | The hand-over runner |
| 14 | The editorial day: `gazette cycle` and `gazette inspect` |
| 15 | Corrections |
| 16 | Abandonment |
| 17 | Recovery |
| 18 | Delivery reconciliation |
| 19 | Documents, and removal of the Python runtime |
| 20 | Live trial from zero history |

## File map

```text
Cargo.toml                                workspace
rust-toolchain.toml                       pinned toolchain
crates/agent-launch/Cargo.toml
crates/agent-launch/src/lib.rs            LaunchSpec, ExitFacts, Interrupt, launch, liveness
crates/agent-launch/src/gate.rs           gate_main
crates/agent-launch/src/sys.rs            pipe, fd inheritance, kill, start tokens (unsafe allowed)
crates/agent-launch/src/bin/agent-launch-gate.rs   gate for the crate's own tests
crates/agent-launch/tests/launch.rs
crates/gazette/Cargo.toml
crates/gazette/src/main.rs                clap entry; `__agent-gate` dispatch
crates/gazette/src/lib.rs
crates/gazette/src/cli.rs                 commands
crates/gazette/src/error.rs               Error, Result, Context
crates/gazette/src/json.rs                stored JSON form, SHA-256
crates/gazette/src/ids.rs                 CycleId, StoryId
crates/gazette/src/roles.rs               Role, TaskKind, Round
crates/gazette/src/doctrine.rs            compiled charter, craft, hand-overs, bindings, stylesheet
crates/gazette/src/config.rs              Config
crates/gazette/src/bindings.rs            role bindings and harness argv
crates/gazette/src/store.rs               Ref, Store
crates/gazette/src/article.rs             Article
crates/gazette/src/handover.rs            prose, SourceDescriptor, decisions, Learning
crates/gazette/src/png_check.rs
crates/gazette/src/render.rs
crates/gazette/src/http.rs                blocking HTTP client
crates/gazette/src/git.rs                 git command line
crates/gazette/src/record.rs              Record and every stored day type
crates/gazette/src/craft.rs               craft repository: seed, text, apply
crates/gazette/src/newsroom.rs            founding, marker, lock, Newsroom handle
crates/gazette/src/observe/mod.rs         baseline capture and read-back
crates/gazette/src/observe/compare.rs     comparison
crates/gazette/src/coverage.rs
crates/gazette/src/corrections.rs         pending corrections and resolutions
crates/gazette/src/publish/mod.rs         deliver: intent, activation, readback, receipt
crates/gazette/src/publish/candidate.rs
crates/gazette/src/publish/release.rs     release, feed, home page, archive
crates/gazette/src/publish/host.rs        ssh gazette-publish client
crates/gazette/src/publish/readback.rs
crates/gazette/src/tasks.rs               Day, Edges, Inputs, prompt, run_task
crates/gazette/src/preflight.rs           rad identity and harnesses
crates/gazette/src/day/mod.rs             run_cycle, the loop, close
crates/gazette/src/day/{corrections,observing,pitching,meeting,reporting,writing,standards,finishing,delivering,review,abandon}.rs
crates/gazette/tests/support/mod.rs       World: fakes on a private PATH, seed, target
crates/gazette/tests/*.rs                 guarantee suite and library integration tests
crates/gazette-fakes/Cargo.toml
crates/gazette-fakes/src/{main,lib,harness,host,rad,http,seed,target,tls}.rs
crates/gazette-fakes/tests/fakes.rs
```

---
### Task 1: Workspace, errors, stored JSON, IDs, roles and compiled doctrine

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`
- Create: `crates/gazette/Cargo.toml`, `crates/gazette/src/lib.rs`, `crates/gazette/src/error.rs`, `crates/gazette/src/json.rs`, `crates/gazette/src/ids.rs`, `crates/gazette/src/roles.rs`, `crates/gazette/src/doctrine.rs`
- Modify: `.gitignore` (add `/target`; the Python lines stay until Task 19)

**Interfaces:**
- Consumes: nothing.
- Produces:
  - `gazette::error::{Error, Result, Context}` — `Error::new(impl Into<String>) -> Error`; `Result<T, E = Error>`; `trait Context<T> { fn context(self, doing: impl FnOnce() -> String) -> Result<T>; }` for any `Result<T, E: Display>`.
  - `gazette::json::{to_bytes, sha256_hex, parse}` — `to_bytes<T: Serialize + ?Sized>(&T) -> Vec<u8>`; `sha256_hex(&[u8]) -> String`; `parse<T: DeserializeOwned>(&[u8], what: &str) -> std::result::Result<T, String>`.
  - `gazette::ids::{CycleId, StoryId, valid_id}` — serde as strings, `FromStr`, `Display`, `as_str()`, `StoryId::from(&CycleId)`.
  - `gazette::roles::{Role, TaskKind, Round}` — `Role::ALL`, `Role::name() -> &'static str` (`"reporter"`, `"editor"`, `"writer"`, `"standards"`, `"readers-editor"`), serde kebab-case; `TaskKind::{name, role}`; `Round::{First, Second}` serde `"first"`/`"second"`, `Round::number() -> u8`.
  - `gazette::doctrine::{CHARTER, BINDINGS, STYLESHEET, REPAIR, craft(Role), handover(TaskKind)}`.

- [ ] **Step 1: Create the workspace and the crate manifest**

`Cargo.toml`:

```toml
[workspace]
members = ["crates/*"]
resolver = "3"

[workspace.package]
edition = "2024"
rust-version = "1.98.0"
license = "MIT"

[workspace.dependencies]
bs58 = "0.5"
clap = { version = "4.5", features = ["derive"] }
crc32fast = "1.4"
libc = "0.2"
maud = "0.27"
png = "0.18"
rcgen = { version = "0.14", default-features = false, features = ["crypto", "pem", "ring"] }
reqwest = { version = "0.12", default-features = false, features = ["blocking", "rustls-tls-native-roots"] }
rustls = { version = "0.23", default-features = false, features = ["ring", "std", "tls12"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sha2 = "0.10"
signal-hook = "0.3"
tar = "0.4"
tempfile = "3.20"
thiserror = "2"
time = { version = "0.3", features = ["std", "parsing", "formatting", "macros", "serde"] }
toml = "1"

[workspace.lints.rust]
unsafe_code = "deny"

[profile.dev]
debug = "line-tables-only"
```

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.98.0"
components = ["rustfmt", "clippy"]
profile = "minimal"
```

`crates/gazette/Cargo.toml`:

```toml
[package]
name = "gazette"
version = "0.1.0"
description = "Gazette's newsroom runtime"
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
serde.workspace = true
serde_json.workspace = true
sha2.workspace = true
thiserror.workspace = true

[lints]
workspace = true
```

The crate is a library until Task 7 adds `src/main.rs` and the `[[bin]]` table.
Append `/target` to `.gitignore`.

- [ ] **Step 2: Write the failing tests**

`crates/gazette/src/lib.rs`:

```rust
//! Gazette's newsroom runtime: the machinery under the charter and craft.

pub mod doctrine;
pub mod error;
pub mod ids;
pub mod json;
pub mod roles;

pub use error::{Context, Error, Result};
```

Create each module with only its tests first. `json.rs` tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;
    use std::collections::BTreeMap;

    #[derive(Serialize)]
    struct Sample {
        zebra: u8,
        apple: BTreeMap<String, &'static str>,
    }

    #[test]
    fn stored_json_is_pretty_ordered_and_ends_with_a_newline() {
        let apple = BTreeMap::from([("b".to_string(), "é"), ("a".to_string(), "x")]);
        let text = String::from_utf8(to_bytes(&Sample { zebra: 1, apple })).unwrap();
        assert_eq!(
            text,
            "{\n  \"zebra\": 1,\n  \"apple\": {\n    \"a\": \"x\",\n    \"b\": \"é\"\n  }\n}\n"
        );
    }

    #[test]
    fn sha256_names_bytes_in_lower_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parse_names_what_did_not_parse() {
        let problem = parse::<BTreeMap<String, u8>>(b"[", "decision.json").unwrap_err();
        assert!(problem.starts_with("decision.json is not valid"), "{problem}");
    }
}
```

`ids.rs` tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_follow_the_documented_pattern() {
        for good in ["2026-10-01", "a", "A.b_c-9", &"x".repeat(128)] {
            assert!(good.parse::<CycleId>().is_ok(), "{good}");
        }
        for bad in ["", "-a", ".a", "_a", "a/b", "a b", "é", &"x".repeat(129)] {
            assert!(bad.parse::<CycleId>().is_err(), "{bad}");
        }
    }

    #[test]
    fn identifiers_serialize_as_strings_and_refuse_bad_values() {
        let id: StoryId = serde_json::from_str("\"story-1\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"story-1\"");
        assert!(serde_json::from_str::<StoryId>("\"../x\"").is_err());
    }

    #[test]
    fn a_cycle_names_its_story() {
        let cycle: CycleId = "2026-10-01".parse().unwrap();
        assert_eq!(StoryId::from(&cycle).as_str(), "2026-10-01");
    }
}
```

`roles.rs` tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_use_their_newsroom_names() {
        let names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(names, ["reporter", "editor", "writer", "standards", "readers-editor"]);
        assert_eq!(serde_json::to_string(&Role::ReadersEditor).unwrap(), "\"readers-editor\"");
    }

    #[test]
    fn each_task_belongs_to_one_role() {
        assert_eq!(TaskKind::ReporterPitch.role(), Role::Reporter);
        assert_eq!(TaskKind::EditorCorrection.role(), Role::Editor);
        assert_eq!(TaskKind::ReadersEditor.name(), "readers-editor");
        assert_eq!(Round::Second.number(), 2);
    }
}
```

`doctrine.rs` tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::roles::{Role, TaskKind};
    use std::path::Path;

    fn source(relative: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette").join(relative);
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_binary_carries_the_doctrine_unchanged() {
        assert_eq!(CHARTER, source("charter.md"));
        assert_eq!(BINDINGS, source("agents.toml"));
        assert_eq!(REPAIR, source("handover/repair.md"));
        assert_eq!(STYLESHEET, source("site.css").as_bytes());
        for role in Role::ALL {
            assert_eq!(craft(role), source(&format!("craft/{}.md", role.name())));
        }
        for kind in TaskKind::ALL {
            assert_eq!(handover(kind), source(&format!("handover/{}.md", kind.name())));
        }
    }
}
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p gazette`
Expected: FAIL to compile — `to_bytes`, `CycleId`, `Role`, `CHARTER` and the rest are not defined.

- [ ] **Step 4: Implement the modules**

`error.rs`:

```rust
//! The error every Gazette command reports as `gazette: <message>`.

use std::fmt::Display;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(String);

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Attaches what Gazette was doing to a lower-level failure.
pub trait Context<T> {
    fn context(self, doing: impl FnOnce() -> String) -> Result<T>;
}

impl<T, E: Display> Context<T> for std::result::Result<T, E> {
    fn context(self, doing: impl FnOnce() -> String) -> Result<T> {
        self.map_err(|error| Error(format!("{}: {error}", doing())))
    }
}
```

`json.rs`:

```rust
//! Gazette's one stored JSON form and its content hash.

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

/// Pretty-printed with two-space indentation and a trailing newline. Struct
/// fields keep their declaration order and maps are `BTreeMap`s, so the same
/// value always has the same bytes.
pub fn to_bytes<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"  ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value
        .serialize(&mut serializer)
        .expect("Gazette's stored types serialize to JSON");
    bytes.push(b'\n');
    bytes
}

/// SHA-256 of `bytes` as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Parses JSON, naming `what` in the problem it reports.
pub fn parse<T: DeserializeOwned>(bytes: &[u8], what: &str) -> std::result::Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("{what} is not valid: {error}"))
}
```

`ids.rs`:

```rust
//! Cycle and story identifiers: `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`.

use serde::{Deserialize, Serialize};
use std::fmt;

pub fn valid_id(value: &str) -> bool {
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    value.len() <= 128
        && first.is_ascii_alphanumeric()
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

macro_rules! identifier {
    ($name:ident, $what:literal) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = String;
            fn try_from(value: String) -> Result<Self, String> {
                if valid_id(&value) {
                    Ok(Self(value))
                } else {
                    Err(format!(
                        "{} {value:?} must match [A-Za-z0-9][A-Za-z0-9._-]{{0,127}}",
                        $what
                    ))
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(value: &str) -> Result<Self, String> {
                Self::try_from(value.to_string())
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> String {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

identifier!(CycleId, "cycle ID");
identifier!(StoryId, "story ID");

impl From<&CycleId> for StoryId {
    /// A cycle's story carries the cycle's ID.
    fn from(cycle: &CycleId) -> Self {
        StoryId(cycle.0.clone())
    }
}
```

`roles.rs`:

```rust
//! The five newsroom roles, the tasks they are handed and the day's rounds.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Reporter,
    Editor,
    Writer,
    Standards,
    ReadersEditor,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Reporter,
        Role::Editor,
        Role::Writer,
        Role::Standards,
        Role::ReadersEditor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Role::Reporter => "reporter",
            Role::Editor => "editor",
            Role::Writer => "writer",
            Role::Standards => "standards",
            Role::ReadersEditor => "readers-editor",
        }
    }
}

/// A kind of hand-over; each has one note under `gazette/handover/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    ReporterPitch,
    EditorMeeting,
    ReporterReport,
    Writer,
    Standards,
    EditorFinish,
    EditorCorrection,
    ReadersEditor,
}

impl TaskKind {
    pub const ALL: [TaskKind; 8] = [
        TaskKind::ReporterPitch,
        TaskKind::EditorMeeting,
        TaskKind::ReporterReport,
        TaskKind::Writer,
        TaskKind::Standards,
        TaskKind::EditorFinish,
        TaskKind::EditorCorrection,
        TaskKind::ReadersEditor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TaskKind::ReporterPitch => "reporter-pitch",
            TaskKind::EditorMeeting => "editor-meeting",
            TaskKind::ReporterReport => "reporter-report",
            TaskKind::Writer => "writer",
            TaskKind::Standards => "standards",
            TaskKind::EditorFinish => "editor-finish",
            TaskKind::EditorCorrection => "editor-correction",
            TaskKind::ReadersEditor => "readers-editor",
        }
    }

    pub fn role(self) -> Role {
        match self {
            TaskKind::ReporterPitch | TaskKind::ReporterReport => Role::Reporter,
            TaskKind::EditorMeeting | TaskKind::EditorFinish | TaskKind::EditorCorrection => {
                Role::Editor
            }
            TaskKind::Writer => Role::Writer,
            TaskKind::Standards => Role::Standards,
            TaskKind::ReadersEditor => Role::ReadersEditor,
        }
    }

    /// The task ID of a round: `reporter-pitch-1`, `editor-finish-2`.
    pub fn round(self, round: Round) -> String {
        format!("{}-{}", self.name(), round.number())
    }
}

/// A stage's first pass, or its one return after a send-back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Round {
    First,
    Second,
}

impl Round {
    pub fn number(self) -> u8 {
        match self {
            Round::First => 1,
            Round::Second => 2,
        }
    }
}
```

`doctrine.rs`:

```rust
//! The newsroom's doctrine, compiled into the binary from `gazette/`.

use crate::roles::{Role, TaskKind};

pub const CHARTER: &str = include_str!("../../../gazette/charter.md");
pub const BINDINGS: &str = include_str!("../../../gazette/agents.toml");
pub const STYLESHEET: &[u8] = include_bytes!("../../../gazette/site.css");
pub const REPAIR: &str = include_str!("../../../gazette/handover/repair.md");

/// A role's founding craft, copied into each new newsroom.
pub fn craft(role: Role) -> &'static str {
    match role {
        Role::Reporter => include_str!("../../../gazette/craft/reporter.md"),
        Role::Editor => include_str!("../../../gazette/craft/editor.md"),
        Role::Writer => include_str!("../../../gazette/craft/writer.md"),
        Role::Standards => include_str!("../../../gazette/craft/standards.md"),
        Role::ReadersEditor => include_str!("../../../gazette/craft/readers-editor.md"),
    }
}

/// The hand-over note for a kind of task.
pub fn handover(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::ReporterPitch => include_str!("../../../gazette/handover/reporter-pitch.md"),
        TaskKind::EditorMeeting => include_str!("../../../gazette/handover/editor-meeting.md"),
        TaskKind::ReporterReport => include_str!("../../../gazette/handover/reporter-report.md"),
        TaskKind::Writer => include_str!("../../../gazette/handover/writer.md"),
        TaskKind::Standards => include_str!("../../../gazette/handover/standards.md"),
        TaskKind::EditorFinish => include_str!("../../../gazette/handover/editor-finish.md"),
        TaskKind::EditorCorrection => {
            include_str!("../../../gazette/handover/editor-correction.md")
        }
        TaskKind::ReadersEditor => include_str!("../../../gazette/handover/readers-editor.md"),
    }
}
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check && python3 -m unittest`
Expected: all Rust tests PASS; clippy and fmt clean; the Python suite still passes.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock rust-toolchain.toml .gitignore crates/gazette
git commit -m "Found the Rust workspace with Gazette's stored JSON, IDs and compiled doctrine"
```

---

### Task 2: Configuration and role bindings

**Files:**
- Create: `crates/gazette/src/config.rs`, `crates/gazette/src/bindings.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod bindings; pub mod config;`), `crates/gazette/Cargo.toml` (add `reqwest.workspace = true`, `toml.workspace = true`; dev-dependency `tempfile.workspace = true`)

**Interfaces:**
- Consumes: `Error`, `Result` (Task 1); `doctrine::BINDINGS`; `Role`.
- Produces:
  - `gazette::config::Config { seed_url: String, node_id: String, rad_home: PathBuf, public_key: String, alias: String, newsroom: PathBuf, public_base_url: String, ssh_destination: String }` (`Clone, Debug, PartialEq, Eq`).
  - `config::load(&Path) -> Result<Config>`, `config::parse(&str) -> Result<Config>`, `config::https_origin(value: &str, key: &str) -> Result<String>` (returns the origin without a trailing slash).
  - `gazette::bindings::{Harness, Effort, Binding, Bindings, find_on_path}` — `Bindings::parse(&str) -> Result<Bindings>`, `Bindings::compiled() -> Result<Bindings>`, `Bindings::for_role(&self, Role) -> &Binding`, `Bindings::require_harnesses(&self, path: Option<&OsStr>) -> Result<()>`, `Binding::argv(&self, invocation: &Path) -> Vec<OsString>`, `Harness::program(self) -> &'static str`, `Effort::as_str(self) -> &'static str`, `find_on_path(program: &str, path: Option<&OsStr>) -> Option<PathBuf>`.

- [ ] **Step 1: Write the failing tests**

In `config.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
[seed]
base_url = "https://seed.example.invalid/"
node_id = "z6MkReplaceWithExpectedSeedNode"

[identity]
rad_home = "/srv/gazette/radicle"
public_key = "did:key:z6MkReplaceWithGazettePublicKey"
alias = "Gazette"

[newsroom]
path = "/srv/gazette/newsroom"

[publication]
public_base_url = "https://gazette.example.invalid/"
ssh_destination = "gazette-delivery@example.invalid"
"#;

    fn with(from: &str, to: &str) -> String {
        assert!(VALID.contains(from), "{from}");
        VALID.replace(from, to)
    }

    #[test]
    fn a_complete_configuration_parses_and_normalizes_its_urls() {
        let config = parse(VALID).unwrap();
        assert_eq!(config.seed_url, "https://seed.example.invalid");
        assert_eq!(config.public_base_url, "https://gazette.example.invalid");
        assert_eq!(config.newsroom, PathBuf::from("/srv/gazette/newsroom"));
        assert_eq!(config.ssh_destination, "gazette-delivery@example.invalid");
    }

    #[test]
    fn unknown_keys_and_tables_are_refused() {
        let key = with("ssh_destination =", "release_root = \"/var/www\"\nssh_destination =");
        assert!(parse(&key).unwrap_err().to_string().contains("release_root"));
        let table = format!("{VALID}\n[agents]\nreporter = \"x\"\n");
        assert!(parse(&table).unwrap_err().to_string().contains("agents"));
    }

    #[test]
    fn missing_keys_are_refused() {
        let missing = with("alias = \"Gazette\"\n", "");
        assert!(parse(&missing).unwrap_err().to_string().contains("alias"));
    }

    #[test]
    fn paths_must_be_absolute() {
        let relative = with("/srv/gazette/newsroom", "newsroom");
        assert!(parse(&relative).unwrap_err().to_string().contains("newsroom.path"));
    }

    #[test]
    fn the_public_base_url_is_an_https_origin() {
        for bad in [
            "http://gazette.example.invalid",
            "https://gazette.example.invalid/news",
            "https://gazette.example.invalid/?x=1",
            "https://gazette.example.invalid/#top",
            "https://user:secret@gazette.example.invalid",
            "gazette.example.invalid",
        ] {
            let text = with("https://gazette.example.invalid/", bad);
            assert!(parse(&text).is_err(), "{bad}");
        }
        let port = with("https://gazette.example.invalid/", "https://localhost:8443");
        assert_eq!(parse(&port).unwrap().public_base_url, "https://localhost:8443");
    }

    #[test]
    fn the_ssh_destination_is_one_safe_word() {
        for bad in ["", "-oProxyCommand=x", "a b", "a\tb"] {
            let text = with("gazette-delivery@example.invalid", bad);
            assert!(parse(&text).is_err(), "{bad:?}");
        }
    }
}
```

In `bindings.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const FIVE: &str = r#"
[reporter]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
[editor]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
[writer]
harness = "codex"
model = "gpt-6-astra"
effort = "medium"
[standards]
harness = "claude"
model = "claude-opus-5-5"
effort = "xhigh"
[readers-editor]
harness = "codex"
model = "gpt-6-astra"
effort = "low"
"#;

    #[test]
    fn the_compiled_bindings_bind_all_five_roles() {
        let bindings = Bindings::compiled().unwrap();
        for role in Role::ALL {
            assert!(!bindings.for_role(role).model.is_empty());
        }
    }

    #[test]
    fn each_role_binds_exactly_a_harness_a_model_and_an_effort() {
        let bindings = Bindings::parse(FIVE).unwrap();
        assert_eq!(bindings.for_role(Role::Standards).harness, Harness::Claude);
        assert_eq!(bindings.for_role(Role::ReadersEditor).effort, Effort::Low);
        let refusals = [
            (FIVE.replace("[writer]", "[boss]"), "boss"),
            (FIVE.replace("effort = \"low\"\n", ""), "effort"),
            (FIVE.replace("effort = \"low\"", "effort = \"low\"\nextra = 1"), "extra"),
            (FIVE.replace("harness = \"claude\"", "harness = \"gemini\""), "gemini"),
            (FIVE.replace("\"xhigh\"", "\"max\""), "max"),
            (FIVE.replace("\"claude-opus-5-5\"", "\"opus 5\""), "model"),
            (FIVE.replace("\"claude-opus-5-5\"", "\"-x\""), "model"),
        ];
        for (text, named) in refusals {
            let error = Bindings::parse(&text).unwrap_err().to_string();
            assert!(error.contains(named), "{named}: {error}");
        }
    }

    #[test]
    fn the_harness_argv_follows_the_documented_shape() {
        let bindings = Bindings::parse(FIVE).unwrap();
        let dir = Path::new("/n/work/c/tasks/writer-1/attempt-1");
        let codex: Vec<_> = bindings.for_role(Role::Writer).argv(dir);
        assert_eq!(
            codex,
            [
                "codex",
                "exec",
                "--dangerously-bypass-approvals-and-sandbox",
                "--model",
                "gpt-6-astra",
                "-c",
                "model_reasoning_effort=\"medium\"",
                "--json",
                "--output-last-message",
                "/n/work/c/tasks/writer-1/attempt-1/last-message.txt",
            ]
        );
        let claude: Vec<_> = bindings.for_role(Role::Standards).argv(dir);
        assert_eq!(
            claude,
            [
                "claude",
                "--print",
                "--dangerously-skip-permissions",
                "--model",
                "claude-opus-5-5",
                "--effort",
                "xhigh",
                "--output-format",
                "stream-json",
                "--verbose",
            ]
        );
    }

    #[test]
    fn a_harness_is_found_only_as_an_executable_on_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("codex"), "#!/bin/sh\n").unwrap();
        std::fs::write(dir.path().join("claude"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(dir.path().join("codex"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let path = dir.path().as_os_str();
        assert_eq!(find_on_path("codex", Some(path)), Some(dir.path().join("codex")));
        assert_eq!(find_on_path("claude", Some(path)), None);
        let error = Bindings::parse(FIVE).unwrap().require_harnesses(Some(path)).unwrap_err();
        assert!(error.to_string().contains("claude"), "{error}");
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette config:: bindings::`
Expected: FAIL to compile — `parse`, `Bindings` and the rest are not defined.

- [ ] **Step 3: Implement `config.rs`**

```rust
//! The operator's configuration: the seed, the Gazette identity, the newsroom
//! and the publication target. Unknown tables and keys are refused.

use crate::error::{Context, Error, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub seed_url: String,
    pub node_id: String,
    pub rad_home: PathBuf,
    pub public_key: String,
    pub alias: String,
    pub newsroom: PathBuf,
    pub public_base_url: String,
    pub ssh_destination: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    seed: RawSeed,
    identity: RawIdentity,
    newsroom: RawNewsroom,
    publication: RawPublication,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSeed {
    base_url: String,
    node_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIdentity {
    rad_home: PathBuf,
    public_key: String,
    alias: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNewsroom {
    path: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPublication {
    public_base_url: String,
    ssh_destination: String,
}

pub fn load(path: &Path) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .context(|| format!("configuration {} cannot be read", path.display()))?;
    parse(&text).map_err(|error| Error::new(format!("configuration {}: {error}", path.display())))
}

pub fn parse(text: &str) -> Result<Config> {
    let raw: Raw = toml::from_str(text).map_err(|error| Error::new(error.message().to_string()))?;
    Ok(Config {
        seed_url: seed_url(&raw.seed.base_url)?,
        node_id: nonblank(raw.seed.node_id, "seed.node_id")?,
        rad_home: absolute(raw.identity.rad_home, "identity.rad_home")?,
        public_key: nonblank(raw.identity.public_key, "identity.public_key")?,
        alias: nonblank(raw.identity.alias, "identity.alias")?,
        newsroom: absolute(raw.newsroom.path, "newsroom.path")?,
        public_base_url: https_origin(
            &raw.publication.public_base_url,
            "publication.public_base_url",
        )?,
        ssh_destination: ssh_destination(raw.publication.ssh_destination)?,
    })
}

fn nonblank(value: String, key: &str) -> Result<String> {
    if value.trim().is_empty() {
        return Err(Error::new(format!("{key} must be a non-empty string")));
    }
    Ok(value)
}

fn absolute(value: PathBuf, key: &str) -> Result<PathBuf> {
    if !value.is_absolute() {
        return Err(Error::new(format!("{key} must be an absolute path")));
    }
    Ok(value)
}

fn seed_url(value: &str) -> Result<String> {
    let url = reqwest::Url::parse(value)
        .map_err(|_| Error::new("seed.base_url must be an HTTP or HTTPS URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::new("seed.base_url must be an HTTP or HTTPS URL"));
    }
    Ok(value.trim_end_matches('/').to_string())
}

/// An HTTPS origin with no path, query, fragment or credentials, returned
/// without a trailing slash.
pub fn https_origin(value: &str, key: &str) -> Result<String> {
    let refuse = || Error::new(format!("{key} must be an HTTPS origin such as https://gazette.example"));
    let url = reqwest::Url::parse(value).map_err(|_| refuse())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(refuse());
    }
    Ok(url.origin().ascii_serialization())
}

fn ssh_destination(value: String) -> Result<String> {
    if value.is_empty()
        || value.starts_with('-')
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(Error::new(
            "publication.ssh_destination must be one SSH destination with no spaces, controls or leading '-'",
        ));
    }
    Ok(value)
}
```

- [ ] **Step 4: Implement `bindings.rs`**

```rust
//! The role bindings compiled from `gazette/agents.toml`: each of the five
//! roles is bound to a harness, a model and an effort.

use crate::doctrine;
use crate::error::{Error, Result};
use crate::roles::Role;
use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Harness {
    Codex,
    Claude,
}

impl Harness {
    pub fn program(self) -> &'static str {
        match self {
            Harness::Codex => "codex",
            Harness::Claude => "claude",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
}

impl Effort {
    pub fn as_str(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub harness: Harness,
    pub model: String,
    pub effort: Effort,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Bindings {
    reporter: Binding,
    editor: Binding,
    writer: Binding,
    standards: Binding,
    readers_editor: Binding,
}

impl Bindings {
    pub fn parse(text: &str) -> Result<Self> {
        let bindings: Bindings =
            toml::from_str(text).map_err(|error| Error::new(error.message().to_string()))?;
        for role in Role::ALL {
            let model = &bindings.for_role(role).model;
            if model.is_empty()
                || model.starts_with('-')
                || model.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return Err(Error::new(format!(
                    "the {} binding's model must be one safe model name",
                    role.name()
                )));
            }
        }
        Ok(bindings)
    }

    /// The bindings compiled into this binary.
    pub fn compiled() -> Result<Self> {
        Self::parse(doctrine::BINDINGS)
            .map_err(|error| Error::new(format!("the compiled role bindings: {error}")))
    }

    pub fn for_role(&self, role: Role) -> &Binding {
        match role {
            Role::Reporter => &self.reporter,
            Role::Editor => &self.editor,
            Role::Writer => &self.writer,
            Role::Standards => &self.standards,
            Role::ReadersEditor => &self.readers_editor,
        }
    }

    /// Fails unless every bound harness is an executable on `path`.
    pub fn require_harnesses(&self, path: Option<&OsStr>) -> Result<()> {
        for role in Role::ALL {
            let program = self.for_role(role).harness.program();
            if find_on_path(program, path).is_none() {
                return Err(Error::new(format!(
                    "{program}, bound to the {}, is not an executable on PATH",
                    role.name()
                )));
            }
        }
        Ok(())
    }
}

impl Binding {
    /// The harness command; the prompt arrives on standard input.
    pub fn argv(&self, invocation: &Path) -> Vec<OsString> {
        let words: Vec<OsString> = match self.harness {
            Harness::Codex => vec![
                "codex".into(),
                "exec".into(),
                "--dangerously-bypass-approvals-and-sandbox".into(),
                "--model".into(),
                self.model.clone().into(),
                "-c".into(),
                format!("model_reasoning_effort=\"{}\"", self.effort.as_str()).into(),
                "--json".into(),
                "--output-last-message".into(),
                invocation.join("last-message.txt").into_os_string(),
            ],
            Harness::Claude => vec![
                "claude".into(),
                "--print".into(),
                "--dangerously-skip-permissions".into(),
                "--model".into(),
                self.model.clone().into(),
                "--effort".into(),
                self.effort.as_str().into(),
                "--output-format".into(),
                "stream-json".into(),
                "--verbose".into(),
            ],
        };
        words
    }
}

/// The first executable regular file named `program` on `path`.
pub fn find_on_path(program: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .map(|directory| directory.join(program))
        .find(|candidate| {
            candidate
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Parse Gazette's configuration and role bindings strictly"
```

---

### Task 3: Newsroom-relative references and the write-once store

**Files:**
- Create: `crates/gazette/src/store.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod store;`), `crates/gazette/Cargo.toml` (move `tempfile.workspace = true` into `[dependencies]`)

**Interfaces:**
- Consumes: `Error`, `Result`, `Context`, `json::to_bytes`.
- Produces:
  - `gazette::store::Ref` — a canonical newsroom-relative path; serde as a string; `Ref::new(impl Into<String>) -> Result<Ref>`, `as_str()`, `join(&self, tail: &str) -> Result<Ref>`, `file_name(&self) -> &str`, `Display`, `Ord`.
  - `gazette::store::Store` (`Clone, Debug`) — `new(impl Into<PathBuf>)`, `root() -> &Path`, `path(&Ref) -> PathBuf`, `reference(&Path) -> Result<Ref>`, `write_once(&Ref, &[u8]) -> Result<()>`, `write_json_once<T: Serialize>(&Ref, &T) -> Result<()>`, `replace(&Ref, &[u8]) -> Result<()>`, `replace_json<T: Serialize>(&Ref, &T) -> Result<()>`, `read(&Ref) -> Result<Vec<u8>>`, `read_json<T: DeserializeOwned>(&Ref) -> Result<T>`, `exists(&Ref) -> Result<bool>`, `list(&Ref) -> Result<Vec<String>>` (names of regular files in a directory, sorted; empty when it is missing).

- [ ] **Step 1: Write the failing tests** (in `store.rs`)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    #[test]
    fn references_are_canonical_relative_paths() {
        for good in ["a", "evidence/held/abc", "work/2026-10-01/tasks/writer-1"] {
            assert!(Ref::new(good).is_ok(), "{good}");
        }
        for bad in ["", "/a", "a/", "a//b", "a/./b", "../a", "a/..", "a\0b"] {
            assert!(Ref::new(bad).is_err(), "{bad:?}");
        }
        assert_eq!(r("a/b").join("c.json").unwrap(), r("a/b/c.json"));
        assert_eq!(r("a/b/c.json").file_name(), "c.json");
    }

    #[test]
    fn a_write_once_artifact_appears_with_its_bytes_and_never_changes() {
        let (_dir, store) = store();
        let artifact = r("evidence/held/one");
        store.write_once(&artifact, b"first").unwrap();
        assert_eq!(store.read(&artifact).unwrap(), b"first");
        store.write_once(&artifact, b"first").unwrap();
        let error = store.write_once(&artifact, b"second").unwrap_err().to_string();
        assert!(error.contains("evidence/held/one"), "{error}");
        assert_eq!(store.read(&artifact).unwrap(), b"first");
        assert_eq!(store.list(&r("evidence/held")).unwrap(), ["one"]);
    }

    #[test]
    fn a_symlink_on_the_way_is_refused() {
        let (dir, store) = store();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join("evidence")).unwrap();
        assert!(store.write_once(&r("evidence/x"), b"x").is_err());
        assert!(store.read(&r("evidence/x")).is_err());
        assert!(!elsewhere.path().join("x").exists());
    }

    #[test]
    fn replacement_is_atomic_and_leaves_no_temporary_files() {
        let (dir, store) = store();
        let record = r("record.json");
        store.replace_json(&record, &serde_json::json!({"n": 1})).unwrap();
        store.replace_json(&record, &serde_json::json!({"n": 2})).unwrap();
        let value: serde_json::Value = store.read_json(&record).unwrap();
        assert_eq!(value["n"], 2);
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["record.json"]);
    }

    #[test]
    fn exists_and_reference_describe_newsroom_paths() {
        let (dir, store) = store();
        assert!(!store.exists(&r("cycles/x.json")).unwrap());
        store.write_once(&r("cycles/x.json"), b"{}\n").unwrap();
        assert!(store.exists(&r("cycles/x.json")).unwrap());
        assert_eq!(store.reference(&dir.path().join("cycles/x.json")).unwrap(), r("cycles/x.json"));
        assert!(store.reference(Path::new("/elsewhere")).is_err());
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette store::`
Expected: FAIL to compile — `Ref` and `Store` are not defined.

- [ ] **Step 3: Implement `store.rs`**

```rust
//! Newsroom-relative references, write-once artifacts and atomic replacement.
//!
//! A write-once artifact is created through a synced temporary file and a hard
//! link, so its name appears only with its complete bytes. A mutable file (the
//! record, coverage, the beat) is replaced through a synced temporary file and a
//! rename. Every path is walked component by component; a symlink anywhere on
//! the way is refused.

use crate::error::{Context, Error, Result};
use crate::json;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ref(String);

impl Ref {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        let canonical = !value.is_empty()
            && !value.contains('\0')
            && value.split('/').all(|part| !part.is_empty() && part != "." && part != "..");
        if canonical {
            Ok(Self(value))
        } else {
            Err(Error::new(format!("{value:?} is not a canonical newsroom-relative path")))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn join(&self, tail: &str) -> Result<Self> {
        Self::new(format!("{}/{tail}", self.0))
    }

    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }
}

impl TryFrom<String> for Ref {
    type Error = String;
    fn try_from(value: String) -> std::result::Result<Self, String> {
        Self::new(value).map_err(|error| error.to_string())
    }
}

impl From<Ref> for String {
    fn from(value: Ref) -> String {
        value.0
    }
}

impl std::fmt::Display for Ref {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self, reference: &Ref) -> PathBuf {
        self.root.join(&reference.0)
    }

    /// The reference naming a path inside the newsroom.
    pub fn reference(&self, path: &Path) -> Result<Ref> {
        let relative = path
            .strip_prefix(&self.root)
            .map_err(|_| Error::new(format!("{} is outside the newsroom", path.display())))?;
        let text = relative
            .to_str()
            .ok_or_else(|| Error::new(format!("{} is not a UTF-8 path", path.display())))?;
        Ref::new(text)
    }

    pub fn write_once(&self, reference: &Ref, bytes: &[u8]) -> Result<()> {
        let parent = self.parent(reference, true)?.expect("created parents exist");
        let target = parent.join(reference.file_name());
        let collision = || Error::new(format!("{reference} already holds different bytes"));
        if let Some(existing) = existing_file(&target, reference)? {
            return if existing == bytes { sync_directory(&parent) } else { Err(collision()) };
        }
        let mut temporary = tempfile::NamedTempFile::new_in(&parent)
            .context(|| format!("cannot stage {reference}"))?;
        temporary.write_all(bytes).context(|| format!("cannot write {reference}"))?;
        temporary.as_file().sync_all().context(|| format!("cannot sync {reference}"))?;
        match fs::hard_link(temporary.path(), &target) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if existing_file(&target, reference)?.as_deref() != Some(bytes) {
                    return Err(collision());
                }
            }
            Err(error) => return Err(Error::new(format!("cannot create {reference}: {error}"))),
        }
        drop(temporary);
        sync_directory(&parent)
    }

    pub fn write_json_once<T: Serialize>(&self, reference: &Ref, value: &T) -> Result<()> {
        self.write_once(reference, &json::to_bytes(value))
    }

    pub fn replace(&self, reference: &Ref, bytes: &[u8]) -> Result<()> {
        let parent = self.parent(reference, true)?.expect("created parents exist");
        let target = parent.join(reference.file_name());
        if fs::symlink_metadata(&target).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(format!("{reference} is a symlink")));
        }
        let mut temporary = tempfile::NamedTempFile::new_in(&parent)
            .context(|| format!("cannot stage {reference}"))?;
        temporary.write_all(bytes).context(|| format!("cannot write {reference}"))?;
        temporary.as_file().sync_all().context(|| format!("cannot sync {reference}"))?;
        temporary
            .persist(&target)
            .map_err(|error| Error::new(format!("cannot replace {reference}: {}", error.error)))?;
        sync_directory(&parent)
    }

    pub fn replace_json<T: Serialize>(&self, reference: &Ref, value: &T) -> Result<()> {
        self.replace(reference, &json::to_bytes(value))
    }

    pub fn read(&self, reference: &Ref) -> Result<Vec<u8>> {
        let parent = self
            .parent(reference, false)?
            .ok_or_else(|| Error::new(format!("{reference} is missing")))?;
        existing_file(&parent.join(reference.file_name()), reference)?
            .ok_or_else(|| Error::new(format!("{reference} is missing")))
    }

    pub fn read_json<T: DeserializeOwned>(&self, reference: &Ref) -> Result<T> {
        json::parse(&self.read(reference)?, reference.as_str()).map_err(Error::new)
    }

    pub fn exists(&self, reference: &Ref) -> Result<bool> {
        let Some(parent) = self.parent(reference, false)? else {
            return Ok(false);
        };
        match fs::symlink_metadata(parent.join(reference.file_name())) {
            Ok(meta) if meta.file_type().is_symlink() => {
                Err(Error::new(format!("{reference} is a symlink")))
            }
            Ok(meta) => Ok(meta.is_file()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(Error::new(format!("cannot inspect {reference}: {error}"))),
        }
    }

    /// Names of the regular files directly inside `directory`, sorted.
    pub fn list(&self, directory: &Ref) -> Result<Vec<String>> {
        let Some(parent) = self.parent(&directory.join("_")?, false)? else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for entry in fs::read_dir(&parent).context(|| format!("cannot list {directory}"))? {
            let entry = entry.context(|| format!("cannot list {directory}"))?;
            let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
            if let (true, Ok(name)) = (is_file, entry.file_name().into_string()) {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    /// Walks to `reference`'s parent directory, refusing symlinks. With
    /// `create`, missing directories are made; without it, a missing one
    /// yields `None`.
    fn parent(&self, reference: &Ref, create: bool) -> Result<Option<PathBuf>> {
        let mut current = self.root.clone();
        let parts: Vec<&str> = reference.0.split('/').collect();
        for part in &parts[..parts.len() - 1] {
            current.push(part);
            match fs::symlink_metadata(&current) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(Error::new(format!("{reference} passes through a symlink")));
                }
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => {
                    return Err(Error::new(format!("{reference} passes through a file")));
                }
                Err(error) if error.kind() == ErrorKind::NotFound && create => {
                    fs::create_dir(&current)
                        .context(|| format!("cannot create {}", current.display()))?;
                }
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) => {
                    return Err(Error::new(format!("cannot inspect {}: {error}", current.display())));
                }
            }
        }
        Ok(Some(current))
    }
}

fn existing_file(target: &Path, reference: &Ref) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            Err(Error::new(format!("{reference} is not a regular file")))
        }
        Ok(_) => fs::read(target).map(Some).context(|| format!("cannot read {reference}")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::new(format!("cannot inspect {reference}: {error}"))),
    }
}

/// Makes a directory's entries durable.
pub fn sync_directory(path: &Path) -> Result<()> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .context(|| format!("cannot sync {}", path.display()))
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Store newsroom artifacts write-once and replace mutable files atomically"
```

---
### Task 4: `agent-launch` — the gate, launch, liveness and signals

**Files:**
- Create: `crates/agent-launch/Cargo.toml`, `crates/agent-launch/src/lib.rs`, `crates/agent-launch/src/gate.rs`, `crates/agent-launch/src/sys.rs`, `crates/agent-launch/src/bin/agent-launch-gate.rs`, `crates/agent-launch/tests/launch.rs`
- Modify: `Cargo.toml` (add `agent-launch = { path = "crates/agent-launch" }` to `[workspace.dependencies]`)

**Interfaces:**
- Consumes: nothing from Gazette. The crate must never name a newsroom, role or task.
- Produces:
  - `agent_launch::LaunchSpec { gate: PathBuf, argv: Vec<OsString>, cwd: PathBuf, env: Vec<(OsString, OsString)>, stdin: PathBuf, dir: PathBuf, facts: serde_json::Value, settle_grace: Duration }`
  - `agent_launch::ExitFacts { code: Option<i32>, signal: Option<i32>, group_killed: bool, interrupted_by: Option<i32> }` (serde, `Clone, Debug, PartialEq, Eq`)
  - `agent_launch::LaunchError::{NotFound(String), Io { context, source }, GateLost(i32), GroupSurvived(i32), Interrupted(i32)}`
  - `agent_launch::Interrupt` — `new()`, `register() -> io::Result<Interrupt>`, `trigger(&self, signal: i32)`, `received(&self) -> Option<i32>`; `Default`; `Sync`.
  - `agent_launch::launch(&LaunchSpec, &Interrupt) -> Result<ExitFacts, LaunchError>`
  - `agent_launch::liveness(dir: &Path) -> Option<String>`
  - `agent_launch::gate_main(args: &[OsString]) -> !`
  - `agent_launch::start_token(pid: i32) -> Option<String>`
  - constants `GATE_COMMAND = "__agent-gate"`, `LAUNCH = "launch.json"`, `PROCESS = "process.json"`, `EXIT = "exit.json"`, `STDOUT = "stdout.jsonl"`, `STDERR = "stderr.log"`, `SETTLE_GRACE = 10 s`.

**The guarantee:** a harness runs only after its process ID, process group and
OS start token are saved in the invocation directory. The launcher starts the
gate as `<gate> __agent-gate <fd> -- <argv…>` in a new process group with the
pipe's read end inherited; it saves `process.json`, then writes `release\n`.
The gate exits 111 on end of file and 127 when the harness cannot execute.

- [ ] **Step 1: Create the crate manifest and the test gate**

`crates/agent-launch/Cargo.toml`:

```toml
[package]
name = "agent-launch"
version = "0.1.0"
description = "Launch one agent process, gated on its saved identity, and recover knowledge of it after a crash"
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[[bin]]
name = "agent-launch-gate"
path = "src/bin/agent-launch-gate.rs"
test = false

[dependencies]
libc.workspace = true
serde.workspace = true
serde_json.workspace = true
signal-hook.workspace = true
thiserror.workspace = true

[dev-dependencies]
tempfile.workspace = true

[lints]
workspace = true
```

`crates/agent-launch/src/bin/agent-launch-gate.rs`:

```rust
//! A gate program for the crate's own tests; a caller's binary dispatches
//! `__agent-gate` to `agent_launch::gate_main` the same way.

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match args.split_first() {
        Some((command, rest)) if command == agent_launch::GATE_COMMAND => {
            agent_launch::gate_main(rest)
        }
        _ => {
            eprintln!("usage: agent-launch-gate __agent-gate <fd> -- <argv...>");
            std::process::exit(2)
        }
    }
}
```

- [ ] **Step 2: Write the failing tests**

`crates/agent-launch/tests/launch.rs`:

```rust
use agent_launch::{
    ExitFacts, Interrupt, LaunchError, LaunchSpec, SETTLE_GRACE, launch, liveness, start_token,
};
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const GATE: &str = env!("CARGO_BIN_EXE_agent-launch-gate");

fn spec(dir: &Path, script: &str) -> LaunchSpec {
    fs::write(dir.join("prompt.txt"), "the prompt\n").unwrap();
    let invocation = dir.join("invocation");
    fs::create_dir_all(&invocation).unwrap();
    LaunchSpec {
        gate: PathBuf::from(GATE),
        argv: vec!["sh".into(), "-c".into(), script.into()],
        cwd: dir.to_path_buf(),
        env: vec![("INVOCATION".into(), invocation.clone().into_os_string())],
        stdin: dir.join("prompt.txt"),
        dir: invocation,
        facts: serde_json::json!({"task": "example"}),
        settle_grace: SETTLE_GRACE,
    }
}

fn json(path: PathBuf) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(Instant::now() < deadline, "{} never appeared", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_harness_runs_only_after_its_identity_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let spec = spec(
        dir.path(),
        r#"test -f "$INVOCATION/process.json" || exit 9; cat > "$INVOCATION/received"; echo out; echo err >&2"#,
    );
    let facts = launch(&spec, &Interrupt::new()).unwrap();
    assert_eq!(
        facts,
        ExitFacts { code: Some(0), signal: None, group_killed: false, interrupted_by: None }
    );
    assert_eq!(fs::read_to_string(spec.dir.join("received")).unwrap(), "the prompt\n");
    assert_eq!(fs::read_to_string(spec.dir.join("stdout.jsonl")).unwrap(), "out\n");
    assert_eq!(fs::read_to_string(spec.dir.join("stderr.log")).unwrap(), "err\n");
    let process = json(spec.dir.join("process.json"));
    assert_eq!(process["pid"], process["pgid"]);
    assert!(process["start_token"].as_str().unwrap().contains(':'));
    let launched = json(spec.dir.join("launch.json"));
    assert_eq!(launched["facts"]["task"], "example");
    assert!(launched["argv"][0].as_str().unwrap().ends_with("/sh"));
    assert_eq!(json(spec.dir.join("exit.json"))["code"], 0);
}

#[test]
fn a_nonzero_exit_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let facts = launch(&spec(dir.path(), "exit 7"), &Interrupt::new()).unwrap();
    assert_eq!(facts.code, Some(7));
}

#[test]
fn a_missing_harness_is_refused_before_anything_starts() {
    let dir = tempfile::tempdir().unwrap();
    let mut spec = spec(dir.path(), "true");
    spec.argv = vec!["no-such-harness-anywhere".into()];
    let error = launch(&spec, &Interrupt::new()).unwrap_err();
    assert!(matches!(error, LaunchError::NotFound(ref name) if name == "no-such-harness-anywhere"));
    assert!(!spec.dir.join("process.json").exists());
}

#[test]
fn the_gate_exits_111_without_running_the_harness_when_the_launcher_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("ran");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(writer);
    let status = Command::new(GATE)
        .args(["__agent-gate", "0", "--", "sh", "-c"])
        .arg(format!("touch {}", marker.display()))
        .stdin(reader)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(111));
    assert!(!marker.exists());
}

#[test]
fn the_gate_exits_127_when_the_harness_cannot_run() {
    let (reader, mut writer) = std::io::pipe().unwrap();
    writer.write_all(b"release\n").unwrap();
    drop(writer);
    let status = Command::new(GATE)
        .args(["__agent-gate", "0", "--", "/nonexistent/harness"])
        .stdin(reader)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(127));
}

#[test]
fn an_interrupt_terminates_the_agent_group_and_records_the_signal() {
    let dir = tempfile::tempdir().unwrap();
    let spec = spec(dir.path(), "sleep 30");
    let interrupt = Interrupt::new();
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_for(&spec.dir.join("process.json"));
            std::thread::sleep(Duration::from_millis(200));
            interrupt.trigger(15);
        });
        launch(&spec, &interrupt)
    });
    assert!(matches!(result, Err(LaunchError::Interrupted(15))), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(8));
    let exit = json(spec.dir.join("exit.json"));
    assert_eq!(exit["interrupted_by"], 15);
    assert_eq!(exit["signal"], 15);
    assert_eq!(liveness(&spec.dir), None);
}

#[test]
fn an_interrupt_before_release_never_runs_the_harness() {
    let dir = tempfile::tempdir().unwrap();
    let spec = spec(dir.path(), r#"touch "$INVOCATION/ran""#);
    let interrupt = Interrupt::new();
    interrupt.trigger(2);
    let result = launch(&spec, &interrupt);
    assert!(matches!(result, Err(LaunchError::Interrupted(2))), "{result:?}");
    assert!(!spec.dir.join("ran").exists());
    assert_eq!(json(spec.dir.join("exit.json"))["code"], 111);
}

#[test]
fn members_left_in_the_group_are_terminated_after_the_grace_period() {
    let dir = tempfile::tempdir().unwrap();
    let mut spec = spec(dir.path(), "sleep 30 & exit 0");
    spec.settle_grace = Duration::from_secs(1);
    let started = Instant::now();
    let facts = launch(&spec, &Interrupt::new()).unwrap();
    assert_eq!(facts.code, Some(0));
    assert!(facts.group_killed);
    assert!(started.elapsed() < Duration::from_secs(8));
}

fn save_process(dir: &Path, pid: i32, token: &str) {
    let value = serde_json::json!({"pid": pid, "pgid": pid, "start_token": token});
    fs::write(dir.join("process.json"), value.to_string()).unwrap();
}

#[test]
fn liveness_counts_a_saved_process_only_while_its_start_token_matches() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new("sleep").arg("30").process_group(0).spawn().unwrap();
    let pid = i32::try_from(child.id()).unwrap();
    let token = start_token(pid).unwrap();
    save_process(dir.path(), pid, &token);
    assert!(liveness(dir.path()).unwrap().contains("still running"));
    save_process(dir.path(), pid, "another-boot:1");
    assert_eq!(liveness(dir.path()), None);
    child.kill().unwrap();
    child.wait().unwrap();
    save_process(dir.path(), pid, &token);
    assert_eq!(liveness(dir.path()), None);
}

#[test]
fn liveness_counts_members_left_in_the_group_after_the_leader_exits() {
    let dir = tempfile::tempdir().unwrap();
    let mut leader = Command::new("sh")
        .args(["-c", "sleep 30 & exit 0"])
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = i32::try_from(leader.id()).unwrap();
    let token = start_token(pid).unwrap_or_else(|| "gone:0".into());
    leader.wait().unwrap();
    save_process(dir.path(), pid, &token);
    assert!(liveness(dir.path()).unwrap().contains("running members"));
    Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).status().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while liveness(dir.path()).is_some() {
        assert!(Instant::now() < deadline, "the group did not empty");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_directory_without_process_facts_has_settled() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(liveness(dir.path()), None);
}
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p agent-launch`
Expected: FAIL to compile — `launch`, `liveness`, `Interrupt` and the rest are not defined (create `src/lib.rs` containing only `pub fn gate_main(_: &[std::ffi::OsString]) -> ! { std::process::exit(111) }` and `pub const GATE_COMMAND: &str = "__agent-gate";` so the gate binary builds and the test crate fails on the missing names).

- [ ] **Step 4: Implement `sys.rs`**

```rust
#![allow(unsafe_code)]
//! The system calls std does not wrap: pipes with close-on-exec, descriptor
//! inheritance for the gate, process-group signals and start tokens.

use std::io;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;

/// A pipe whose two ends close on exec.
pub(crate) fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0; 2];
    // SAFETY: pipe2 writes two new descriptors into the array on success.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both descriptors were just created and nothing else owns them.
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

/// Clears close-on-exec on `fd` in the child only, so the gate inherits it.
pub(crate) fn inherit(command: &mut Command, fd: RawFd) {
    // SAFETY: fcntl is async-signal-safe and changes only the child's copy of
    // the descriptor between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

/// Takes ownership of the descriptor the launcher passed to the gate.
pub(crate) fn inherited(fd: RawFd) -> std::fs::File {
    // SAFETY: the launcher created this descriptor for the gate alone, and the
    // gate takes it exactly once.
    unsafe { std::fs::File::from_raw_fd(fd) }
}

/// Whether any process remains in the group.
pub(crate) fn group_present(pgid: i32) -> bool {
    // SAFETY: signal 0 checks for the group without delivering anything.
    if unsafe { libc::kill(-pgid, 0) } == 0 {
        return true;
    }
    io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub(crate) fn signal_group(pgid: i32, signal: i32) -> io::Result<()> {
    // SAFETY: killpg only sends a signal.
    if unsafe { libc::killpg(pgid, signal) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// `boot_id:starttime` of a live, non-zombie process: the boot ID from
/// `/proc/sys/kernel/random/boot_id` and field 22 of `/proc/<pid>/stat`.
pub fn start_token(pid: i32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_name = stat.get(stat.rfind(')')? + 2..)?;
    let fields: Vec<&str> = after_name.split_whitespace().collect();
    if *fields.first()? == "Z" {
        return None;
    }
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(format!("{}:{}", boot.trim(), fields.get(19)?))
}
```

- [ ] **Step 5: Implement `gate.rs`**

```rust
//! The pre-exec gate: `<fd> -- <argv…>`.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// Reads `release\n` from `fd`, then executes the harness in place. Exits 111
/// without running it when the launcher's end closes first or the arguments
/// are malformed, and 127 when the harness cannot be executed.
pub fn gate_main(args: &[OsString]) -> ! {
    let fd = args.first().and_then(|value| value.to_str()?.parse::<i32>().ok());
    let (Some(fd), Some(separator)) = (fd, args.get(1)) else {
        refuse("usage: __agent-gate <fd> -- <argv...>")
    };
    if separator != "--" || args.len() < 3 {
        refuse("usage: __agent-gate <fd> -- <argv...>");
    }
    let mut release = crate::sys::inherited(fd);
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while line.len() < 16 && !line.ends_with(b"\n") {
        match release.read(&mut byte) {
            Ok(0) | Err(_) => std::process::exit(111),
            Ok(_) => line.push(byte[0]),
        }
    }
    drop(release);
    if line != b"release\n" {
        std::process::exit(111);
    }
    let error = Command::new(&args[2]).args(&args[3..]).exec();
    eprintln!("agent gate: cannot execute {}: {error}", args[2].to_string_lossy());
    std::process::exit(127)
}

fn refuse(message: &str) -> ! {
    eprintln!("agent gate: {message}");
    std::process::exit(111)
}
```

- [ ] **Step 6: Implement `lib.rs`**

```rust
//! Launches one agent process and recovers knowledge of it after a crash.
//!
//! A harness runs only after its process ID, process group and OS start token
//! are saved in the invocation directory. The launcher starts a gate program in
//! a new process group; the gate waits on a pipe and executes the harness only
//! after the launcher has saved `process.json` and written `release\n`. If the
//! launcher dies first, its end of the pipe closes and the gate exits 111
//! without running the harness.

mod gate;
mod sys;

pub use gate::gate_main;
pub use sys::start_token;

use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const GATE_COMMAND: &str = "__agent-gate";
pub const LAUNCH: &str = "launch.json";
pub const PROCESS: &str = "process.json";
pub const EXIT: &str = "exit.json";
pub const STDOUT: &str = "stdout.jsonl";
pub const STDERR: &str = "stderr.log";
/// How long the agent's group may take to empty after its leader exits.
pub const SETTLE_GRACE: Duration = Duration::from_secs(10);
const SIGNALLED_GRACE: Duration = Duration::from_secs(5);
const ESCALATION_WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

/// One agent launch.
pub struct LaunchSpec {
    /// The program that runs [`gate_main`] when its first argument is `__agent-gate`.
    pub gate: PathBuf,
    /// The harness command; `argv[0]` is found on `PATH`.
    pub argv: Vec<OsString>,
    pub cwd: PathBuf,
    /// Variables added to the inherited environment; a `PATH` here also
    /// decides where `argv[0]` is found.
    pub env: Vec<(OsString, OsString)>,
    /// The file given to the harness as standard input.
    pub stdin: PathBuf,
    /// The invocation directory, which must exist.
    pub dir: PathBuf,
    /// The caller's facts, saved in `launch.json`.
    pub facts: serde_json::Value,
    /// How long the group may take to empty after its leader exits.
    pub settle_grace: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitFacts {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub group_killed: bool,
    pub interrupted_by: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Process {
    pid: i32,
    pgid: i32,
    start_token: String,
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("{0} is not an executable on PATH")]
    NotFound(String),
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("agent gate {0} exited before its identity could be saved")]
    GateLost(i32),
    #[error("agent process group {0} is still running after SIGTERM and SIGKILL")]
    GroupSurvived(i32),
    #[error("received signal {0}; the agent's process group was terminated")]
    Interrupted(i32),
}

fn io_error(context: impl Into<String>) -> impl FnOnce(io::Error) -> LaunchError {
    let context = context.into();
    move |source| LaunchError::Io { context, source }
}

/// SIGTERM and SIGINT as the coordinator sees them. Register once for the
/// coordinator's whole command and pass it to every launch.
pub struct Interrupt {
    received: Arc<AtomicUsize>,
    registrations: Vec<signal_hook::SigId>,
}

impl Interrupt {
    /// An interrupt that only [`Interrupt::trigger`] sets.
    pub fn new() -> Self {
        Self { received: Arc::new(AtomicUsize::new(0)), registrations: Vec::new() }
    }

    /// Records SIGTERM and SIGINT for as long as the value lives. While it
    /// lives, those signals no longer end the process by themselves.
    pub fn register() -> io::Result<Self> {
        let mut interrupt = Self::new();
        for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
            let value = usize::try_from(signal).expect("signal numbers are positive");
            let id = signal_hook::flag::register_usize(signal, Arc::clone(&interrupt.received), value)?;
            interrupt.registrations.push(id);
        }
        Ok(interrupt)
    }

    pub fn trigger(&self, signal: i32) {
        let value = usize::try_from(signal).expect("signal numbers are positive");
        self.received.store(value, Ordering::SeqCst);
    }

    pub fn received(&self) -> Option<i32> {
        match self.received.load(Ordering::SeqCst) {
            0 => None,
            value => Some(i32::try_from(value).expect("a stored signal number fits in i32")),
        }
    }
}

impl Default for Interrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Interrupt {
    fn drop(&mut self) {
        for id in self.registrations.drain(..) {
            signal_hook::low_level::unregister(id);
        }
    }
}

/// Runs one agent to completion and returns its saved exit facts.
pub fn launch(spec: &LaunchSpec, interrupt: &Interrupt) -> Result<ExitFacts, LaunchError> {
    let path = spec
        .env
        .iter()
        .rev()
        .find(|(key, _)| key == "PATH")
        .map(|(_, value)| value.clone())
        .or_else(|| std::env::var_os("PATH"));
    let program = spec.argv.first().ok_or_else(|| LaunchError::NotFound(String::new()))?;
    let resolved = find_on_path(program, path.as_deref())
        .ok_or_else(|| LaunchError::NotFound(program.to_string_lossy().into_owned()))?;
    let mut argv = spec.argv.clone();
    argv[0] = resolved.into_os_string();
    write_json(
        &spec.dir.join(LAUNCH),
        &serde_json::json!({
            "argv": argv.iter().map(|word| word.to_string_lossy()).collect::<Vec<_>>(),
            "cwd": spec.cwd.to_string_lossy(),
            "facts": spec.facts,
        }),
    )?;

    let (reader, writer) = sys::pipe().map_err(io_error("cannot create the release pipe"))?;
    let stdin = File::open(&spec.stdin)
        .map_err(io_error(format!("cannot open {}", spec.stdin.display())))?;
    let stdout = File::create(spec.dir.join(STDOUT)).map_err(io_error("cannot create stdout.jsonl"))?;
    let stderr = File::create(spec.dir.join(STDERR)).map_err(io_error("cannot create stderr.log"))?;
    let mut command = Command::new(&spec.gate);
    command
        .arg(GATE_COMMAND)
        .arg(reader.as_raw_fd().to_string())
        .arg("--")
        .args(&argv)
        .current_dir(&spec.cwd)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .stdin(stdin)
        .stdout(stdout)
        .stderr(stderr)
        .process_group(0);
    sys::inherit(&mut command, reader.as_raw_fd());
    let mut child = command
        .spawn()
        .map_err(io_error(format!("cannot start {}", spec.gate.display())))?;
    drop(reader);

    let pid = i32::try_from(child.id()).expect("process IDs fit in i32");
    let Some(token) = start_token(pid) else {
        let _ = sys::signal_group(pid, libc::SIGKILL);
        let _ = child.wait();
        return Err(LaunchError::GateLost(pid));
    };
    write_json(&spec.dir.join(PROCESS), &Process { pid, pgid: pid, start_token: token })?;

    let mut interrupted = interrupt.received();
    let mut writer = File::from(writer);
    if interrupted.is_none() {
        // A gate that already died leaves a broken pipe; the wait reports it.
        let _ = writer.write_all(b"release\n");
    }
    drop(writer);

    // An unreleased gate exits 111 on its own once the pipe closes.
    let mut signalled = interrupted.is_some();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io_error("cannot wait for the agent"))? {
            break status;
        }
        if let Some(signal) = interrupt.received() {
            interrupted = Some(signal);
            if !signalled {
                let _ = sys::signal_group(pid, libc::SIGTERM);
                signalled = true;
            }
        }
        std::thread::sleep(POLL);
    };
    let grace = if interrupted.is_some() { SIGNALLED_GRACE } else { spec.settle_grace };
    let group_killed = settle_group(pid, grace)?;
    let facts = ExitFacts {
        code: status.code(),
        signal: status.signal(),
        group_killed,
        interrupted_by: interrupted,
    };
    write_json(&spec.dir.join(EXIT), &facts)?;
    match interrupted {
        Some(signal) => Err(LaunchError::Interrupted(signal)),
        None => Ok(facts),
    }
}

/// Describes a still-running process of the invocation in `dir`, or `None`
/// when it has settled. A saved pid counts only while it has the saved start
/// token, so a reused pid never counts; members left in the process group
/// after the leader exits count too.
pub fn liveness(dir: &Path) -> Option<String> {
    let process: Process = serde_json::from_slice(&std::fs::read(dir.join(PROCESS)).ok()?).ok()?;
    match start_token(process.pid) {
        Some(token) if token == process.start_token => {
            Some(format!("agent pid {} is still running", process.pid))
        }
        None if sys::group_present(process.pgid) => {
            Some(format!("agent process group {} still has running members", process.pgid))
        }
        _ => None,
    }
}

/// Waits for the group to empty, then escalates to SIGTERM and SIGKILL.
/// Returns whether termination was needed.
fn settle_group(pgid: i32, grace: Duration) -> Result<bool, LaunchError> {
    if wait_until_empty(pgid, grace) {
        return Ok(false);
    }
    for signal in [libc::SIGTERM, libc::SIGKILL] {
        let _ = sys::signal_group(pgid, signal);
        if wait_until_empty(pgid, ESCALATION_WAIT) {
            return Ok(true);
        }
    }
    Err(LaunchError::GroupSurvived(pgid))
}

fn wait_until_empty(pgid: i32, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if !sys::group_present(pgid) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

fn find_on_path(program: &OsStr, path: Option<&OsStr>) -> Option<PathBuf> {
    let executable = |candidate: &Path| {
        candidate
            .metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    };
    if Path::new(program).components().count() > 1 {
        let candidate = PathBuf::from(program);
        return executable(&candidate).then_some(candidate);
    }
    std::env::split_paths(path?)
        .map(|directory| directory.join(program))
        .find(|candidate| executable(candidate))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), LaunchError> {
    let temporary = path.with_extension("json.tmp");
    let mut bytes = serde_json::to_vec_pretty(value).expect("launch facts serialize");
    bytes.push(b'\n');
    let mut file = File::create(&temporary)
        .map_err(io_error(format!("cannot create {}", temporary.display())))?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_error(format!("cannot write {}", temporary.display())))?;
    std::fs::rename(&temporary, path).map_err(io_error(format!("cannot save {}", path.display())))
}
```

- [ ] **Step 7: Run the tests to verify they pass**

Run: `cargo test -p agent-launch && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS. The two grace-period tests take a few seconds each.

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml Cargo.lock crates/agent-launch
git commit -m "Launch agents behind a gate that waits for their saved identity"
```

---
### Task 5: Article, source descriptor, decisions and learning

**Files:**
- Create: `crates/gazette/src/article.rs`, `crates/gazette/src/handover.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod article; pub mod handover;`)

**Interfaces:**
- Consumes: `Ref` (Task 3), `json::parse`, `Role`, `Round`, `StoryId`.
- Produces:
  - `gazette::article::{Article, Element, Cell, ListStyle}` — `Article { title, standfirst, body: Vec<Element>, uncertainty, disclosure }`; `Element::{Paragraph { text, citations }, Heading { text, level: u8, citations }, List { style, items: Vec<Cell>, citations }, Comparison { headers: Vec<Cell>, rows: Vec<Vec<Cell>>, citations }, Figure { asset, alt, caption, citations }}`; `Cell { text, citations }`; `citations: Vec<String>` everywhere, empty when absent.
  - `Article::parse(&[u8]) -> Result<Article, String>`; `Article::citations(&self) -> Vec<&str>` (each distinct reference once, reading order); `Article::figures(&self) -> Vec<&str>`.
  - `gazette::handover::prose(path: &Path, label: &str) -> Result<String, String>`.
  - `gazette::handover::SourceDescriptor { public_url, captured_at, description, file, revision: Option<String> }` with `parse(&[u8]) -> Result<Self, String>`.
  - `gazette::handover::{MeetingDecision, FinishDecision, SendBackTarget}` — `MeetingDecision::{Assign { pitch }, SendBack {}, Hold {}}`, `MeetingDecision::parse(&[u8], pitches: &[String], Round)`; `FinishDecision::{Approve {}, SendBack { target }, Spike {}}`, `FinishDecision::parse(&[u8], Round)`; `SendBackTarget::{Reporter, Writer}`.
  - `gazette::handover::{Learning, CorrectionRequest}` — `Learning { craft: BTreeMap<Role, String>, corrections: Vec<CorrectionRequest> }`, `CorrectionRequest { story_id: StoryId, notice: String }`, `Learning::parse(&[u8])`.

Reading order of citations is the renderer's order: an element's own text,
then a list's items or a comparison's header and row cells, then the container's
own citations; a figure's citations follow its caption.

- [ ] **Step 1: Write the failing tests**

In `article.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn article(body: &str) -> String {
        format!(r#"{{"title":"T","standfirst":"S","body":{body},"uncertainty":"U","disclosure":"D"}}"#)
    }

    const EVERY: &str = r#"[
      {"type":"paragraph","text":"P","citations":["evidence/sources/a.json"]},
      {"type":"heading","level":2,"text":"H","citations":["evidence/sources/b.json"]},
      {"type":"list","style":"unordered","items":[{"text":"I","citations":["evidence/sources/c.json"]}],"citations":["evidence/sources/d.json"]},
      {"type":"comparison","headers":[{"text":"A"}],"rows":[[{"text":"B","citations":["evidence/sources/a.json"]}]]},
      {"type":"figure","asset":"evidence/assets/x.png","alt":"Alt","caption":"C","citations":["evidence/sources/e.json"]}
    ]"#;

    #[test]
    fn every_element_parses_and_citations_follow_reading_order() {
        let parsed = Article::parse(article(EVERY).as_bytes()).unwrap();
        assert_eq!(parsed.body.len(), 5);
        assert_eq!(
            parsed.citations(),
            [
                "evidence/sources/a.json",
                "evidence/sources/b.json",
                "evidence/sources/c.json",
                "evidence/sources/d.json",
                "evidence/sources/e.json",
            ]
        );
        assert_eq!(parsed.figures(), ["evidence/assets/x.png"]);
    }

    #[test]
    fn anything_outside_the_one_shape_is_refused() {
        let refusals = [
            ("[]", "empty"),
            (r#"[{"type":"heading","level":5,"text":"H"}]"#, "level"),
            (r#"[{"type":"list","style":"ordered","items":[]}]"#, "no items"),
            (r#"[{"type":"list","style":"ordered","items":"bad"}]"#, "invalid type"),
            (r#"[{"type":"comparison","headers":[{"text":"A"}],"rows":[[]]}]"#, "cells"),
            (r#"[{"type":"comparison","headers":[],"rows":[]}]"#, "comparison"),
            (r#"[{"type":"figure","asset":"../x.png","alt":"A","caption":"C"}]"#, "asset"),
            (r#"[{"type":"figure","asset":"evidence/x.png","alt":" ","caption":"C"}]"#, "alt"),
            (r#"[{"type":"paragraph","text":"P","citations":["/abs.json"]}]"#, "citation"),
            (r#"[{"type":"paragraph","text":"  "}]"#, "nonblank"),
            (r#"[{"type":"paragraph"}]"#, "text"),
            (r#"[{"type":"quote","text":"P"}]"#, "quote"),
            (r#"[{"type":[]}]"#, "invalid"),
            (r#"[{"type":"heading","level":2,"text":"H","extra":1}]"#, "extra"),
        ];
        for (body, named) in refusals {
            let problem = Article::parse(article(body).as_bytes()).unwrap_err();
            assert!(problem.contains(named), "{body}: {problem}");
        }
        let blank_title = article(EVERY).replace(r#""title":"T""#, r#""title":" ""#);
        assert!(Article::parse(blank_title.as_bytes()).unwrap_err().contains("title"));
        let extra = article(EVERY).replace(r#""disclosure":"D""#, r#""disclosure":"D","byline":"x""#);
        assert!(Article::parse(extra.as_bytes()).unwrap_err().contains("byline"));
    }
}
```

In `handover.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTOR: &str = r#"{"public_url":"https://example.org/source","captured_at":"2026-10-01T00:00:00Z","description":"Example source","file":"sources/example.txt","revision":"abc123"}"#;

    #[test]
    fn prose_is_a_regular_nonblank_utf8_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        assert!(prose(&path, "note.md").unwrap_err().contains("missing"));
        std::fs::write(&path, " \n").unwrap();
        assert!(prose(&path, "note.md").unwrap_err().contains("empty"));
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(prose(&path, "note.md").unwrap_err().contains("UTF-8"));
        std::fs::write(&path, "The page stands.\n").unwrap();
        assert_eq!(prose(&path, "note.md").unwrap(), "The page stands.\n");
        let link = dir.path().join("link.md");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(prose(&link, "link.md").unwrap_err().contains("regular file"));
    }

    #[test]
    fn a_source_descriptor_names_an_https_source_and_a_safe_file() {
        let descriptor = SourceDescriptor::parse(DESCRIPTOR.as_bytes()).unwrap();
        assert_eq!(descriptor.revision.as_deref(), Some("abc123"));
        let without = DESCRIPTOR.replace(r#","revision":"abc123""#, "");
        assert_eq!(SourceDescriptor::parse(without.as_bytes()).unwrap().revision, None);
        let refusals = [
            ("https://example.org/source", "http://example.org/source"),
            ("https://example.org/source", "https://user:pw@example.org/source"),
            ("https://example.org/source", "https://["),
            ("https://example.org/source", "https://"),
            ("sources/example.txt", "../example.txt"),
            (r#""abc123""#, r#"" ""#),
            (r#""description":"Example source""#, r#""description":"""#),
            (r#""file""#, r#""extra":1,"file""#),
        ];
        for (from, to) in refusals {
            let text = DESCRIPTOR.replace(from, to);
            assert!(SourceDescriptor::parse(text.as_bytes()).is_err(), "{to}");
        }
    }

    #[test]
    fn a_meeting_assigns_a_known_pitch_sends_back_once_or_holds() {
        let pitches = vec!["pitch-a.md".to_string()];
        let parse = |text: &str, round| MeetingDecision::parse(text.as_bytes(), &pitches, round);
        assert_eq!(
            parse(r#"{"decision":"assign","pitch":"pitch-a.md"}"#, Round::First).unwrap(),
            MeetingDecision::Assign { pitch: "pitch-a.md".into() }
        );
        assert_eq!(parse(r#"{"decision":"send_back"}"#, Round::First).unwrap(), MeetingDecision::SendBack {});
        assert_eq!(parse(r#"{"decision":"hold"}"#, Round::Second).unwrap(), MeetingDecision::Hold {});
        for (text, round) in [
            (r#"{"decision":"assign","pitch":"absent.md"}"#, Round::First),
            (r#"{"decision":"send_back"}"#, Round::Second),
            (r#"{"decision":"hold","note":"x"}"#, Round::First),
            (r#"{"decision":[]}"#, Round::First),
            (r#"{"decision":"approve"}"#, Round::First),
        ] {
            assert!(parse(text, round).is_err(), "{text}");
        }
    }

    #[test]
    fn a_finish_approves_sends_back_once_to_reporter_or_writer_or_spikes() {
        let parse = |text: &str, round| FinishDecision::parse(text.as_bytes(), round);
        assert_eq!(parse(r#"{"decision":"approve"}"#, Round::Second).unwrap(), FinishDecision::Approve {});
        assert_eq!(
            parse(r#"{"decision":"send_back","target":"writer"}"#, Round::First).unwrap(),
            FinishDecision::SendBack { target: SendBackTarget::Writer }
        );
        assert_eq!(parse(r#"{"decision":"spike"}"#, Round::First).unwrap(), FinishDecision::Spike {});
        for (text, round) in [
            (r#"{"decision":"send_back"}"#, Round::First),
            (r#"{"decision":"send_back","target":"standards"}"#, Round::First),
            (r#"{"decision":"send_back","target":"reporter"}"#, Round::Second),
            (r#"{"decision":"approve","target":"writer"}"#, Round::First),
        ] {
            assert!(parse(text, round).is_err(), "{text}");
        }
    }

    #[test]
    fn learning_names_known_roles_and_safe_paths() {
        let learning = Learning::parse(
            br#"{"craft":{"readers-editor":"craft/re.md"},"corrections":[{"story_id":"2026-10-01","notice":"corrections/n.md"}]}"#,
        )
        .unwrap();
        assert_eq!(learning.craft[&Role::ReadersEditor], "craft/re.md");
        assert_eq!(learning.corrections[0].story_id.as_str(), "2026-10-01");
        for text in [
            r#"{"craft":{"boss":"x.md"},"corrections":[]}"#,
            r#"{"craft":{}}"#,
            r#"{"craft":{},"corrections":[],"notes":"x"}"#,
            r#"{"craft":{"writer":"../x.md"},"corrections":[]}"#,
            r#"{"craft":{},"corrections":[{"story_id":[],"notice":null}]}"#,
            r#"{"craft":{},"corrections":[{"story_id":"a","notice":"/n.md"}]}"#,
        ] {
            assert!(Learning::parse(text.as_bytes()).is_err(), "{text}");
        }
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette article:: handover::`
Expected: FAIL to compile — `Article`, `prose` and the rest are not defined.

- [ ] **Step 3: Implement `article.rs`**

```rust
//! The one article shape every writer, finishing editor and correction returns.

use crate::json;
use crate::store::Ref;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Article {
    pub title: String,
    pub standfirst: String,
    pub body: Vec<Element>,
    pub uncertainty: String,
    pub disclosure: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Element {
    Paragraph {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    Heading {
        text: String,
        level: u8,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    List {
        style: ListStyle,
        items: Vec<Cell>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    Comparison {
        headers: Vec<Cell>,
        rows: Vec<Vec<Cell>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    Figure {
        asset: String,
        alt: String,
        caption: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListStyle {
    Ordered,
    Unordered,
}

impl Article {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let article: Article = json::parse(bytes, "article.json")?;
        article.validate()?;
        Ok(article)
    }

    /// Each cited reference once, in reading order.
    pub fn citations(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        self.visit_citations(|reference| {
            if !seen.contains(&reference) {
                seen.push(reference);
            }
        });
        seen
    }

    /// Every citation occurrence, in reading order.
    pub fn visit_citations<'a>(&'a self, mut each: impl FnMut(&'a str)) {
        for element in &self.body {
            match element {
                Element::Paragraph { citations, .. }
                | Element::Heading { citations, .. }
                | Element::Figure { citations, .. } => {
                    for citation in citations {
                        each(citation);
                    }
                }
                Element::List { items, citations, .. } => {
                    for cell in items {
                        for citation in &cell.citations {
                            each(citation);
                        }
                    }
                    for citation in citations {
                        each(citation);
                    }
                }
                Element::Comparison { headers, rows, citations } => {
                    for cell in headers.iter().chain(rows.iter().flatten()) {
                        for citation in &cell.citations {
                            each(citation);
                        }
                    }
                    for citation in citations {
                        each(citation);
                    }
                }
            }
        }
    }

    pub fn figures(&self) -> Vec<&str> {
        self.body
            .iter()
            .filter_map(|element| match element {
                Element::Figure { asset, .. } => Some(asset.as_str()),
                _ => None,
            })
            .collect()
    }

    fn validate(&self) -> Result<(), String> {
        for (name, text) in [
            ("title", &self.title),
            ("standfirst", &self.standfirst),
            ("uncertainty", &self.uncertainty),
            ("disclosure", &self.disclosure),
        ] {
            nonblank(text, &format!("the article's {name}"))?;
        }
        if self.body.is_empty() {
            return Err("the article's body is empty".into());
        }
        for (index, element) in self.body.iter().enumerate() {
            element.validate(&format!("body element {index}"))?;
        }
        Ok(())
    }
}

impl Element {
    fn validate(&self, at: &str) -> Result<(), String> {
        match self {
            Element::Paragraph { text, citations } => {
                nonblank(text, at)?;
                references(citations, at)
            }
            Element::Heading { text, level, citations } => {
                nonblank(text, at)?;
                if !(2..=4).contains(level) {
                    return Err(format!("{at} is a heading of level {level}; use 2, 3 or 4"));
                }
                references(citations, at)
            }
            Element::List { items, citations, .. } => {
                if items.is_empty() {
                    return Err(format!("{at} is a list with no items"));
                }
                for (index, item) in items.iter().enumerate() {
                    item.validate(&format!("{at} item {index}"))?;
                }
                references(citations, at)
            }
            Element::Comparison { headers, rows, citations } => {
                if headers.is_empty() || rows.is_empty() {
                    return Err(format!("{at} is a comparison without headers and rows"));
                }
                for (index, header) in headers.iter().enumerate() {
                    header.validate(&format!("{at} header {index}"))?;
                }
                for (index, row) in rows.iter().enumerate() {
                    if row.len() != headers.len() {
                        return Err(format!(
                            "{at} row {index} has {} cells for {} headers",
                            row.len(),
                            headers.len()
                        ));
                    }
                    for (column, cell) in row.iter().enumerate() {
                        cell.validate(&format!("{at} row {index} cell {column}"))?;
                    }
                }
                references(citations, at)
            }
            Element::Figure { asset, alt, caption, citations } => {
                reference(asset, &format!("{at} asset"))?;
                nonblank(alt, &format!("{at} alt"))?;
                nonblank(caption, &format!("{at} caption"))?;
                references(citations, at)
            }
        }
    }
}

impl Cell {
    fn validate(&self, at: &str) -> Result<(), String> {
        nonblank(&self.text, at)?;
        references(&self.citations, at)
    }
}

fn nonblank(text: &str, what: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} must be nonblank text"));
    }
    Ok(())
}

fn references(citations: &[String], at: &str) -> Result<(), String> {
    for citation in citations {
        reference(citation, &format!("{at} citation"))?;
    }
    Ok(())
}

fn reference(value: &str, what: &str) -> Result<(), String> {
    Ref::new(value)
        .map(|_| ())
        .map_err(|_| format!("{what} {value:?} must be a newsroom-relative path without '..'"))
}
```

- [ ] **Step 4: Implement `handover.rs`**

```rust
//! The few machine-readable hand-overs: prose files, source descriptors,
//! decisions and learning. Each type refuses unknown fields, so parsing and
//! checking are one step.

use crate::ids::StoryId;
use crate::json;
use crate::roles::{Role, Round};
use crate::store::Ref;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A regular, nonblank UTF-8 file.
pub fn prose(path: &Path, label: &str) -> Result<String, String> {
    let meta = fs::symlink_metadata(path).map_err(|_| format!("{label} is missing"))?;
    if !meta.is_file() {
        return Err(format!("{label} is not a regular file"));
    }
    let bytes = fs::read(path).map_err(|error| format!("{label} cannot be read: {error}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{label} is not UTF-8"))?;
    if text.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    Ok(text)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDescriptor {
    pub public_url: String,
    pub captured_at: String,
    pub description: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl SourceDescriptor {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let descriptor: Self = json::parse(bytes, "the source descriptor")?;
        descriptor.validate()?;
        Ok(descriptor)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in [("captured_at", &self.captured_at), ("description", &self.description)] {
            if value.trim().is_empty() {
                return Err(format!("the source descriptor's {name} must be nonblank text"));
            }
        }
        let refuse = || {
            format!(
                "the source descriptor's public_url {:?} must be HTTPS with a host and no credentials",
                self.public_url
            )
        };
        if self.public_url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(refuse());
        }
        let url = reqwest::Url::parse(&self.public_url).map_err(|_| refuse())?;
        if url.scheme() != "https"
            || url.host_str().is_none_or(str::is_empty)
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(refuse());
        }
        Ref::new(self.file.as_str()).map_err(|_| {
            format!("the source descriptor's file {:?} must be a relative path without '..'", self.file)
        })?;
        if self.revision.as_ref().is_some_and(|revision| revision.trim().is_empty()) {
            return Err("the source descriptor's revision must be nonblank text".into());
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum MeetingDecision {
    Assign { pitch: String },
    SendBack {},
    Hold {},
}

impl MeetingDecision {
    pub fn parse(bytes: &[u8], pitches: &[String], round: Round) -> Result<Self, String> {
        let decision: Self = json::parse(bytes, "decision.json")?;
        match &decision {
            MeetingDecision::Assign { pitch } if !pitches.contains(pitch) => Err(format!(
                "decision.json assigns {pitch:?}, which is not one of the pitches: {}",
                pitches.join(", ")
            )),
            MeetingDecision::SendBack {} if round == Round::Second => Err(
                "decision.json sends the pitches back again; the second meeting may only assign or hold"
                    .into(),
            ),
            _ => Ok(decision),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum FinishDecision {
    Approve {},
    SendBack { target: SendBackTarget },
    Spike {},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SendBackTarget {
    Reporter,
    Writer,
}

impl FinishDecision {
    pub fn parse(bytes: &[u8], round: Round) -> Result<Self, String> {
        let decision: Self = json::parse(bytes, "decision.json")?;
        if matches!(decision, FinishDecision::SendBack { .. }) && round == Round::Second {
            return Err(
                "decision.json sends the story back again; the second finish may only approve or spike"
                    .into(),
            );
        }
        Ok(decision)
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learning {
    pub craft: BTreeMap<Role, String>,
    pub corrections: Vec<CorrectionRequest>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorrectionRequest {
    pub story_id: StoryId,
    pub notice: String,
}

impl Learning {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let learning: Self = json::parse(bytes, "learning.json")?;
        for (role, path) in &learning.craft {
            Ref::new(path.as_str()).map_err(|_| {
                format!("learning.json's {} craft path {path:?} must be relative without '..'", role.name())
            })?;
        }
        for correction in &learning.corrections {
            Ref::new(correction.notice.as_str()).map_err(|_| {
                format!("learning.json's notice path {:?} must be relative without '..'", correction.notice)
            })?;
        }
        Ok(learning)
    }
}
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette
git commit -m "Type Gazette's article, source descriptors, decisions and learning"
```

---

### Task 6: The PNG check

**Files:**
- Create: `crates/gazette/src/png_check.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod png_check;`), `crates/gazette/Cargo.toml` (add `png.workspace = true`, `crc32fast.workspace = true`)

**Interfaces:**
- Consumes: nothing.
- Produces: `gazette::png_check::check(&[u8]) -> Result<(), String>`; constants `MAX_BYTES`, `MAX_DECODED`, `MAX_DIMENSION`.

The check, in order: at most 64 MiB; the PNG signature; a walk over the chunk
lengths in which `IHDR` comes first, every chunk's CRC is verified (the `png`
crate skips the CRC of ancillary chunks it does not read) and nothing follows
`IEND`; width and height from 1 to 10,000; a decompressed size of at most
64 MiB computed from `IHDR` before decoding; complete decoding with identity
transformations; every palette index defined by the palette.

- [ ] **Step 1: Write the failing tests** (in `png_check.rs`)

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use png::{BitDepth, ColorType};

    fn encode(width: u32, height: u32, color: ColorType, palette: Option<&[u8]>, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(color);
            encoder.set_depth(BitDepth::Eight);
            if let Some(palette) = palette {
                encoder.set_palette(palette.to_vec());
            }
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(data).unwrap();
        }
        out
    }

    fn gray() -> Vec<u8> {
        encode(2, 2, ColorType::Grayscale, None, &[0, 64, 128, 255])
    }

    type Chunk = (Vec<u8>, Vec<u8>);

    fn chunks(bytes: &[u8]) -> Vec<Chunk> {
        let mut result = Vec::new();
        let mut offset = 8;
        while offset < bytes.len() {
            let length = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let kind = bytes[offset + 4..offset + 8].to_vec();
            let data = bytes[offset + 8..offset + 8 + length].to_vec();
            result.push((kind, data));
            offset += 12 + length;
        }
        result
    }

    fn assemble(chunks: &[Chunk], corrupt: Option<usize>) -> Vec<u8> {
        let mut bytes = SIGNATURE.to_vec();
        for (index, (kind, data)) in chunks.iter().enumerate() {
            bytes.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
            bytes.extend_from_slice(kind);
            bytes.extend_from_slice(data);
            let mut crc = crc32fast::Hasher::new();
            crc.update(kind);
            crc.update(data);
            let mut sum = crc.finalize();
            if corrupt == Some(index) {
                sum ^= 1;
            }
            bytes.extend_from_slice(&sum.to_be_bytes());
        }
        bytes
    }

    fn with_ihdr(bytes: &[u8], width: u32, height: u32, depth: u8, color: u8) -> Vec<u8> {
        let mut parts = chunks(bytes);
        let mut data = Vec::new();
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&[depth, color, 0, 0, 0]);
        parts[0].1 = data;
        assemble(&parts, None)
    }

    fn refused(bytes: &[u8], named: &str) {
        let problem = check(bytes).unwrap_err();
        assert!(problem.contains(named), "expected {named:?} in {problem:?}");
    }

    #[test]
    fn a_valid_png_passes() {
        check(&gray()).unwrap();
        let palette = [0, 0, 0, 255, 255, 255];
        check(&encode(1, 1, ColorType::Indexed, Some(&palette), &[1])).unwrap();
    }

    #[test]
    fn more_than_64_mib_is_refused() {
        let mut bytes = gray();
        bytes.resize(MAX_BYTES + 1, 0);
        refused(&bytes, "larger than 64 MiB");
    }

    #[test]
    fn a_file_without_the_signature_is_refused() {
        refused(b"GIF89a not a png at all", "not a PNG");
    }

    #[test]
    fn ihdr_must_come_first() {
        let mut parts = chunks(&gray());
        parts.insert(0, (b"tEXt".to_vec(), b"a\0b".to_vec()));
        refused(&assemble(&parts, None), "begin with IHDR");
    }

    #[test]
    fn nothing_may_follow_iend() {
        let mut bytes = gray();
        bytes.push(b'x');
        refused(&bytes, "after IEND");
    }

    #[test]
    fn a_bad_crc_is_refused_even_in_an_ancillary_chunk() {
        let mut parts = chunks(&gray());
        parts.insert(1, (b"tEXt".to_vec(), b"a\0b".to_vec()));
        check(&assemble(&parts, None)).unwrap();
        refused(&assemble(&parts, Some(1)), "bad CRC");
    }

    #[test]
    fn each_side_is_from_1_to_10000_pixels() {
        refused(&with_ihdr(&gray(), 0, 2, 8, 0), "each side");
        refused(&with_ihdr(&gray(), 2, 10_001, 8, 0), "each side");
    }

    #[test]
    fn a_decoded_size_over_the_bound_is_refused_before_decoding() {
        refused(&with_ihdr(&gray(), 10_000, 10_000, 16, 6), "more than 64 MiB");
    }

    #[test]
    fn image_data_that_does_not_decode_is_refused() {
        refused(&with_ihdr(&gray(), 20, 20, 8, 0), "does not decode");
    }

    #[test]
    fn an_undefined_palette_index_is_refused() {
        let palette: Vec<u8> = (0..18).collect();
        let bytes = encode(1, 1, ColorType::Indexed, Some(&palette), &[5]);
        check(&bytes).unwrap();
        let mut parts = chunks(&bytes);
        let plte = parts.iter().position(|(kind, _)| kind == b"PLTE").unwrap();
        parts[plte].1 = vec![0, 0, 0];
        refused(&assemble(&parts, None), "palette index 5");
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette png_check::`
Expected: FAIL to compile — `check` is not defined.

- [ ] **Step 3: Implement `png_check.rs`**

```rust
//! The check a captured PNG passes before Gazette keeps it as a figure.

use std::io::Cursor;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_DECODED: u64 = 64 * 1024 * 1024;
pub const MAX_DIMENSION: u32 = 10_000;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const ADAM7: [(u64, u64, u64, u64); 7] =
    [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)];

pub fn check(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_BYTES {
        return Err("the PNG is larger than 64 MiB".into());
    }
    if !bytes.starts_with(SIGNATURE) {
        return Err("the file is not a PNG".into());
    }
    let header = walk(bytes)?;
    header.check()?;
    if header.decoded_size() > MAX_DECODED {
        return Err("the PNG would decode to more than 64 MiB".into());
    }
    decode(bytes)
}

struct Header {
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    interlaced: bool,
}

/// Walks the chunk lengths from the signature to `IEND`, verifying each CRC.
fn walk(bytes: &[u8]) -> Result<Header, String> {
    let mut offset = SIGNATURE.len();
    let mut header: Option<Header> = None;
    loop {
        let rest = &bytes[offset..];
        if rest.len() < 12 {
            return Err("the PNG ends inside a chunk".into());
        }
        let length = usize::try_from(u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]))
            .map_err(|_| "the PNG has an oversized chunk".to_string())?;
        let end = length
            .checked_add(12)
            .filter(|end| *end <= rest.len())
            .ok_or_else(|| "the PNG has a chunk longer than the file".to_string())?;
        let kind = &rest[4..8];
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return Err("the PNG has an invalid chunk type".into());
        }
        let data = &rest[8..8 + length];
        let stored = u32::from_be_bytes([
            rest[8 + length],
            rest[9 + length],
            rest[10 + length],
            rest[11 + length],
        ]);
        let mut crc = crc32fast::Hasher::new();
        crc.update(kind);
        crc.update(data);
        if crc.finalize() != stored {
            return Err(format!("the PNG's {} chunk has a bad CRC", String::from_utf8_lossy(kind)));
        }
        if header.is_none() {
            if kind != b"IHDR" || length != 13 {
                return Err("the PNG does not begin with IHDR".into());
            }
            header = Some(Header {
                width: u32::from_be_bytes([data[0], data[1], data[2], data[3]]),
                height: u32::from_be_bytes([data[4], data[5], data[6], data[7]]),
                bit_depth: data[8],
                color_type: data[9],
                interlaced: data[12] == 1,
            });
        }
        offset += end;
        if kind == b"IEND" {
            return if offset == bytes.len() {
                Ok(header.expect("IHDR came first"))
            } else {
                Err("the PNG has bytes after IEND".into())
            };
        }
    }
}

impl Header {
    fn check(&self) -> Result<(), String> {
        let side = 1..=MAX_DIMENSION;
        if !side.contains(&self.width) || !side.contains(&self.height) {
            return Err(format!(
                "the PNG measures {}x{}; each side must be from 1 to 10,000 pixels",
                self.width, self.height
            ));
        }
        let depths: &[u8] = match self.color_type {
            0 => &[1, 2, 4, 8, 16],
            2 | 4 | 6 => &[8, 16],
            3 => &[1, 2, 4, 8],
            other => return Err(format!("the PNG has an unknown color type {other}")),
        };
        if !depths.contains(&self.bit_depth) {
            return Err(format!(
                "the PNG's bit depth {} does not suit its color type {}",
                self.bit_depth, self.color_type
            ));
        }
        Ok(())
    }

    /// Filter bytes plus packed rows, for the whole image or each Adam7 pass.
    fn decoded_size(&self) -> u64 {
        let channels: u64 = match self.color_type {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        };
        let bits = channels * u64::from(self.bit_depth);
        let rows = |width: u64, height: u64| {
            if width == 0 || height == 0 { 0 } else { height * (1 + (width * bits).div_ceil(8)) }
        };
        let (width, height) = (u64::from(self.width), u64::from(self.height));
        if !self.interlaced {
            return rows(width, height);
        }
        ADAM7
            .iter()
            .map(|&(x, y, dx, dy)| rows(width.saturating_sub(x).div_ceil(dx), height.saturating_sub(y).div_ceil(dy)))
            .sum()
    }
}

fn decode(bytes: &[u8]) -> Result<(), String> {
    let limit = usize::try_from(MAX_DECODED).expect("64 MiB fits in usize");
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: limit });
    decoder.set_transformations(png::Transformations::IDENTITY);
    let problem = |error: png::DecodingError| format!("the PNG does not decode: {error}");
    let mut reader = decoder.read_info().map_err(problem)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "the PNG is too large to decode".to_string())?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(problem)?;
    if frame.color_type == png::ColorType::Indexed {
        let entries = reader.info().palette.as_ref().map_or(0, |palette| palette.len() / 3);
        let depth = frame.bit_depth as usize;
        let mask = u8::try_from((1u16 << depth) - 1).expect("palette depths are at most 8 bits");
        let width = usize::try_from(frame.width).expect("width fits in usize");
        for row in buffer[..frame.buffer_size()].chunks(frame.line_size) {
            for column in 0..width {
                let bit = column * depth;
                let index = usize::from((row[bit / 8] >> (8 - depth - bit % 8)) & mask);
                if index >= entries {
                    return Err(format!(
                        "the PNG uses palette index {index}, which its palette of {entries} does not define"
                    ));
                }
            }
        }
    }
    reader.finish().map_err(problem)?;
    Ok(())
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette png_check:: && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS. If the encoder in `an_undefined_palette_index_is_refused` itself refuses index 5 with a 6-entry palette, the test is wrong, not the check: the palette has six entries, so index 5 is defined.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Check every captured PNG before it can become a figure"
```

---

### Task 7: The renderer and `gazette render`

**Files:**
- Create: `crates/gazette/src/render.rs`, `crates/gazette/src/cli.rs`, `crates/gazette/src/main.rs`, `crates/gazette/tests/render.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod cli; pub mod render;`), `crates/gazette/Cargo.toml` (add the `[[bin]]` table from Task 1's manifest, and `clap.workspace = true`, `maud.workspace = true`, `time.workspace = true`)

**Interfaces:**
- Consumes: `Article` (Task 5), `SourceDescriptor`, `png_check::check`, `Store`, `Ref`, `StoryId`, `doctrine::STYLESHEET`, `config::https_origin`, `json`.
- Produces:
  - `gazette::render::Rendered { files: BTreeMap<String, Vec<u8>>, page: String, stylesheet: String, source_urls: Vec<String> }` — `files` holds the stylesheet, the page and every figure, keyed by release path.
  - `render::render(store: &Store, article: &Article, story: &StoryId, base_url: &str, notice: Option<&str>, published: Option<time::Date>) -> Result<Rendered, String>`
  - `render::render_to_directory(store: &Store, article: &Path, story: &StoryId, output: &Path, base_url: &str, notice: Option<&str>) -> Result<Rendered, String>`
  - `render::{stylesheet_name() -> String, page_path(&StoryId) -> String, long_date(time::Date) -> String}`; `render::MARKER = ".gazette-render"`.
  - `gazette::cli::{Cli, Command, run(Cli) -> Result<u8>}` with `Command::Render { newsroom, article, story, output, base_url }`.

The page carries the title, standfirst, the byline `By Gazette` (with
`· <time datetime="YYYY-MM-DD">D Month YYYY</time>` when a publication date is
given), an optional correction notice, the body with citation markers, the
numbered sources with capture time and revision, the uncertainty and the
disclosure, and links the stylesheet at `/site-<sha256>.css`. Citations name
held descriptors under `evidence/` ending `.json` whose retained file under
`evidence/` exists; figures are PNGs under `evidence/` that pass the check.

- [ ] **Step 1: Write the failing unit tests** (in `render.rs`)

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Ref;
    use time::macros::date;

    fn pixel() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 1, 1);
            encoder.set_color(png::ColorType::Grayscale);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[128]).unwrap();
        }
        out
    }

    fn newsroom() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let r = |value: &str| Ref::new(value).unwrap();
        store.write_once(&r("evidence/held/one"), b"captured one\n").unwrap();
        store.write_once(&r("evidence/held/two"), b"captured two\n").unwrap();
        store.write_once(&r("evidence/assets/pixel.png"), &pixel()).unwrap();
        for (name, file, revision) in [("one", "evidence/held/one", Some("abc123")), ("two", "evidence/held/two", None)] {
            let descriptor = SourceDescriptor {
                public_url: format!("https://example.org/{name}"),
                captured_at: "2026-09-27T00:00:00Z".into(),
                description: format!("Source {name}"),
                file: file.into(),
                revision: revision.map(String::from),
            };
            store.write_json_once(&r(&format!("evidence/sources/{name}.json")), &descriptor).unwrap();
        }
        (dir, store)
    }

    fn article(body: &str) -> Article {
        let text = format!(
            r#"{{"title":"The code moves <house>","standfirst":"S","body":{body},"uncertainty":"U","disclosure":"D"}}"#
        );
        Article::parse(text.as_bytes()).unwrap()
    }

    fn story() -> StoryId {
        "story-1".parse().unwrap()
    }

    const BODY: &str = r#"[
      {"type":"paragraph","text":"First.","citations":["evidence/sources/one.json"]},
      {"type":"paragraph","text":"Again.","citations":["evidence/sources/one.json"]},
      {"type":"list","style":"unordered","items":[{"text":"Item"}],"citations":["evidence/sources/two.json"]},
      {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel."}
    ]"#;

    fn page(rendered: &Rendered) -> String {
        String::from_utf8(rendered.files[&rendered.page].clone()).unwrap()
    }

    #[test]
    fn a_page_carries_every_part_in_order_and_escapes_text() {
        let (_dir, store) = newsroom();
        let rendered = render(&store, &article(BODY), &story(), "https://gazette.example.invalid", None, None).unwrap();
        let html = page(&rendered);
        assert_eq!(rendered.page, "stories/story-1/index.html");
        assert!(html.contains("The code moves &lt;house&gt;"), "{html}");
        assert!(!html.contains("<house>"));
        assert!(html.contains(r#"<p class="byline">By Gazette</p>"#));
        assert!(!html.contains("<time"));
        assert!(html.contains(&format!(r#"href="/{}""#, stylesheet_name())));
        let order = ["standfirst", "First.", "Sources", "Uncertainty", "Affiliation and disclosure"];
        let positions: Vec<usize> = order.iter().map(|part| html.find(part).unwrap()).collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{positions:?}");
        assert_eq!(
            rendered.files.keys().cloned().collect::<Vec<_>>(),
            ["evidence/assets/pixel.png".to_string(), stylesheet_name(), rendered.page.clone()]
        );
    }

    #[test]
    fn a_repeated_source_keeps_its_number_and_container_citations_follow_items() {
        let (_dir, store) = newsroom();
        let rendered = render(&store, &article(BODY), &story(), "https://g.invalid", None, None).unwrap();
        let html = page(&rendered);
        assert_eq!(html.matches(r##"href="#citation-1""##).count(), 2);
        assert_eq!(html.matches(r#"id="citation-ref-1""#).count(), 1);
        assert_eq!(html.matches("<li id=\"citation-").count(), 2);
        assert!(html.find("</ul>").unwrap() < html.find(r##"href="#citation-2""##).unwrap());
        assert_eq!(rendered.source_urls, ["https://example.org/one", "https://example.org/two"]);
        assert!(html.contains("revision abc123"));
    }

    #[test]
    fn a_publication_date_and_a_correction_appear_on_the_page() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            Some("The page said Tuesday.\n"),
            Some(date!(2026 - 10 - 01)),
        )
        .unwrap();
        let html = page(&rendered);
        assert!(html.contains(r#"By Gazette · <time datetime="2026-10-01">1 October 2026</time>"#), "{html}");
        assert!(html.contains(
            r#"<aside class="correction"><h2>Correction</h2><p>The page said Tuesday.</p></aside>"#
        ));
    }

    #[test]
    fn citations_and_figures_must_resolve_to_held_evidence() {
        let (dir, store) = newsroom();
        let refusals = [
            (r#"[{"type":"paragraph","text":"P","citations":["evidence/sources/absent.json"]}]"#, "missing"),
            (r#"[{"type":"paragraph","text":"P","citations":["sources/one.json"]}]"#, "held source descriptor"),
            (r#"[{"type":"figure","asset":"evidence/held/one","alt":"A","caption":"C"}]"#, "held PNG"),
            (r#"[{"type":"figure","asset":"evidence/assets/absent.png","alt":"A","caption":"C"}]"#, "missing"),
        ];
        for (body, named) in refusals {
            let problem = render(&store, &article(body), &story(), "https://g.invalid", None, None).unwrap_err();
            assert!(problem.contains(named), "{body}: {problem}");
        }
        let outside = SourceDescriptor {
            public_url: "https://example.org/x".into(),
            captured_at: "t".into(),
            description: "d".into(),
            file: "held/x".into(),
            revision: None,
        };
        store.write_json_once(&Ref::new("evidence/sources/outside.json").unwrap(), &outside).unwrap();
        let body = r#"[{"type":"paragraph","text":"P","citations":["evidence/sources/outside.json"]}]"#;
        let problem = render(&store, &article(body), &story(), "https://g.invalid", None, None).unwrap_err();
        assert!(problem.contains("outside evidence"), "{problem}");
        std::fs::write(dir.path().join("evidence/assets/bad.png"), b"not a png").unwrap();
        let body = r#"[{"type":"figure","asset":"evidence/assets/bad.png","alt":"A","caption":"C"}]"#;
        let problem = render(&store, &article(body), &story(), "https://g.invalid", None, None).unwrap_err();
        assert!(problem.contains("not a PNG"), "{problem}");
    }
}
```

- [ ] **Step 2: Write the failing guarantee tests**

`crates/gazette/tests/render.rs`:

```rust
//! `gazette render` renders one article into a preview directory.

use gazette::handover::SourceDescriptor;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GAZETTE: &str = env!("CARGO_BIN_EXE_gazette");

fn pixel() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 1, 1);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[128]).unwrap();
    }
    out
}

fn newsroom(root: &Path) -> PathBuf {
    let newsroom = root.join("newsroom");
    fs::create_dir_all(newsroom.join("evidence/held")).unwrap();
    fs::create_dir_all(newsroom.join("evidence/sources")).unwrap();
    fs::create_dir_all(newsroom.join("evidence/assets")).unwrap();
    fs::write(newsroom.join("evidence/held/one"), "captured\n").unwrap();
    fs::write(newsroom.join("evidence/assets/pixel.png"), pixel()).unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/source".into(),
        captured_at: "2026-09-27T00:00:00Z".into(),
        description: "The source".into(),
        file: "evidence/held/one".into(),
        revision: None,
    };
    fs::write(newsroom.join("evidence/sources/one.json"), gazette::json::to_bytes(&descriptor)).unwrap();
    newsroom
}

fn article(root: &Path, title: &str) -> PathBuf {
    let path = root.join("article.json");
    let value = serde_json::json!({
        "title": title,
        "standfirst": "A standfirst.",
        "body": [
            {"type": "paragraph", "text": "A paragraph.", "citations": ["evidence/sources/one.json"]},
            {"type": "figure", "asset": "evidence/assets/pixel.png", "alt": "A pixel", "caption": "One pixel."}
        ],
        "uncertainty": "Uncertain.",
        "disclosure": "Disclosed."
    });
    fs::write(&path, value.to_string()).unwrap();
    path
}

fn render(newsroom: &Path, article: &Path, story: &str, output: &Path) -> Output {
    Command::new(GAZETTE)
        .arg("render")
        .arg("--newsroom")
        .arg(newsroom)
        .arg("--article")
        .arg(article)
        .args(["--story", story, "--output"])
        .arg(output)
        .args(["--base-url", "https://gazette.example.invalid"])
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn render_writes_a_preview_and_prints_its_file_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let output = dir.path().join("preview");
    let result = render(&newsroom, &article(dir.path(), "A <b>bold</b> title"), "story-1", &output);
    assert!(result.status.success(), "{}", stderr(&result));
    let hashes: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let page = fs::read(output.join("stories/story-1/index.html")).unwrap();
    assert_eq!(hashes["stories/story-1/index.html"], gazette::json::sha256_hex(&page));
    assert!(hashes["evidence/assets/pixel.png"].is_string());
    let html = String::from_utf8(page).unwrap();
    assert!(html.contains("A &lt;b&gt;bold&lt;/b&gt; title"));
    assert!(html.contains(r#"class="source" href="https://example.org/source""#));
    assert!(output.join("article.json").is_file());
    assert_eq!(fs::read_to_string(output.join(".gazette-render")).unwrap(), "gazette.render/1\n");
}

#[test]
fn render_replaces_its_own_output_and_refuses_anything_else() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let output = dir.path().join("preview");
    assert!(render(&newsroom, &article(dir.path(), "First"), "story-1", &output).status.success());
    assert!(render(&newsroom, &article(dir.path(), "Second"), "story-1", &output).status.success());
    let html = fs::read_to_string(output.join("stories/story-1/index.html")).unwrap();
    assert!(html.contains("Second") && !html.contains("First"));
    let foreign = dir.path().join("foreign");
    fs::create_dir(&foreign).unwrap();
    fs::write(foreign.join("keep.txt"), "mine").unwrap();
    let result = render(&newsroom, &article(dir.path(), "Third"), "story-1", &foreign);
    assert_eq!(result.status.code(), Some(2));
    assert!(stderr(&result).starts_with("gazette: "), "{}", stderr(&result));
    assert!(stderr(&result).contains("not Gazette render output"));
    assert_eq!(fs::read_to_string(foreign.join("keep.txt")).unwrap(), "mine");
}

#[test]
fn render_refuses_an_article_outside_the_one_shape() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let path = article(dir.path(), "Title");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["byline"] = "Someone".into();
    fs::write(&path, value.to_string()).unwrap();
    let result = render(&newsroom, &path, "story-1", &dir.path().join("preview"));
    assert_eq!(result.status.code(), Some(2));
    assert!(stderr(&result).contains("byline"), "{}", stderr(&result));
}

#[test]
fn render_refuses_a_story_id_outside_the_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let result = render(&newsroom, &article(dir.path(), "Title"), "../escape", &dir.path().join("preview"));
    assert_eq!(result.status.code(), Some(2));
    assert!(stderr(&result).starts_with("gazette: "), "{}", stderr(&result));
}
```

Integration tests may use the package's regular dependencies, so the test uses
`serde_json` and `png` directly.

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p gazette render`
Expected: FAIL to compile — `render`, `Rendered` and the `gazette` binary do not exist.

- [ ] **Step 4: Implement `render.rs`**

```rust
//! Renders the one article shape into a page, escaping every text by
//! construction with `maud`.

use crate::article::{Article, Cell, Element, ListStyle};
use crate::doctrine;
use crate::handover::SourceDescriptor;
use crate::ids::StoryId;
use crate::json;
use crate::png_check;
use crate::store::{Ref, Store};
use maud::{DOCTYPE, Markup, html};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use time::Date;

pub const MARKER: &str = ".gazette-render";
const MARKER_BYTES: &[u8] = b"gazette.render/1\n";

#[derive(Clone, Debug)]
pub struct Rendered {
    /// The stylesheet, the page and every figure, keyed by release path.
    pub files: BTreeMap<String, Vec<u8>>,
    pub page: String,
    pub stylesheet: String,
    /// The page's source links, in numbered order.
    pub source_urls: Vec<String>,
}

pub fn stylesheet_name() -> String {
    format!("site-{}.css", json::sha256_hex(doctrine::STYLESHEET))
}

pub fn page_path(story: &StoryId) -> String {
    format!("stories/{story}/index.html")
}

/// `1 October 2026`.
pub fn long_date(date: Date) -> String {
    format!("{} {} {}", date.day(), date.month(), date.year())
}

pub fn render(
    store: &Store,
    article: &Article,
    story: &StoryId,
    base_url: &str,
    notice: Option<&str>,
    published: Option<Date>,
) -> Result<Rendered, String> {
    let order = article.citations();
    let sources = resolve_sources(store, &order)?;
    let figures = resolve_figures(store, article)?;
    let mut numbers = Numbers { order: &order, seen: HashSet::new() };
    let mut blocks = Vec::new();
    for element in &article.body {
        blocks.push(block(element, &mut numbers));
    }
    let stylesheet = stylesheet_name();
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (article.title) " — Gazette" }
                link rel="stylesheet" href={ "/" (stylesheet) };
            }
            body {
                header { p { a href="/" { "Gazette" } " · " (base_url) } }
                main {
                    article {
                        h1 { (article.title) }
                        p class="standfirst" { (article.standfirst) }
                        p class="byline" {
                            "By Gazette"
                            @if let Some(date) = published {
                                " · " time datetime=(date) { (long_date(date)) }
                            }
                        }
                        @if let Some(notice) = notice {
                            aside class="correction" { h2 { "Correction" } p { (notice.trim()) } }
                        }
                        @for block in &blocks { (block) }
                        section {
                            h2 { "Sources" }
                            ol class="citations" {
                                @for (index, source) in sources.iter().enumerate() {
                                    li id={ "citation-" (index + 1) } {
                                        a class="source" href=(source.public_url) {
                                            "[" (index + 1) "] " (source.description)
                                        }
                                        " Captured " (source.captured_at)
                                        @if let Some(revision) = &source.revision { " · revision " (revision) }
                                        " "
                                        a href={ "#citation-ref-" (index + 1) } { "↩" }
                                    }
                                }
                            }
                        }
                        section { h2 { "Uncertainty" } p { (article.uncertainty) } }
                        section { h2 { "Affiliation and disclosure" } p { (article.disclosure) } }
                    }
                }
                footer { p { "Published by Gazette." } }
            }
        }
    };
    let page_path = page_path(story);
    let mut files = figures;
    files.insert(stylesheet.clone(), doctrine::STYLESHEET.to_vec());
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    files.insert(page_path.clone(), bytes);
    Ok(Rendered {
        files,
        page: page_path,
        stylesheet,
        source_urls: sources.into_iter().map(|source| source.public_url).collect(),
    })
}

/// Renders the article at `article` into `output`, replacing an earlier render
/// there, and copies the article beside the page.
pub fn render_to_directory(
    store: &Store,
    article: &Path,
    story: &StoryId,
    output: &Path,
    base_url: &str,
    notice: Option<&str>,
) -> Result<Rendered, String> {
    let bytes = fs::read(article).map_err(|error| format!("{} cannot be read: {error}", article.display()))?;
    let parsed = Article::parse(&bytes)?;
    let rendered = render(store, &parsed, story, base_url, notice, None)?;
    install(output, &rendered.files, &bytes)?;
    Ok(rendered)
}

struct Numbers<'a> {
    order: &'a [&'a str],
    seen: HashSet<usize>,
}

impl Numbers<'_> {
    /// The source's number and whether this is its first citation.
    fn mark(&mut self, reference: &str) -> (usize, bool) {
        let number = self
            .order
            .iter()
            .position(|known| *known == reference)
            .expect("every cited reference is in the reading order")
            + 1;
        (number, self.seen.insert(number))
    }
}

fn markers(citations: &[String], numbers: &mut Numbers) -> Markup {
    let marks: Vec<(usize, bool)> = citations.iter().map(|citation| numbers.mark(citation)).collect();
    html! {
        @for (number, first) in marks {
            sup class="citation-marker" {
                a href={ "#citation-" (number) } id=[first.then(|| format!("citation-ref-{number}"))] {
                    "[" (number) "]"
                }
            }
        }
    }
}

fn cell(cell: &Cell, numbers: &mut Numbers) -> Markup {
    let marks = markers(&cell.citations, numbers);
    html! { (cell.text) (marks) }
}

fn container(citations: &[String], numbers: &mut Numbers) -> Markup {
    if citations.is_empty() {
        return html! {};
    }
    let marks = markers(citations, numbers);
    html! { p class="citation-markers" { (marks) } }
}

fn block(element: &Element, numbers: &mut Numbers) -> Markup {
    match element {
        Element::Paragraph { text, citations } => {
            let marks = markers(citations, numbers);
            html! { p { (text) (marks) } }
        }
        Element::Heading { text, level, citations } => {
            let marks = markers(citations, numbers);
            match level {
                2 => html! { h2 { (text) (marks) } },
                3 => html! { h3 { (text) (marks) } },
                _ => html! { h4 { (text) (marks) } },
            }
        }
        Element::List { style, items, citations } => {
            let mut rendered = Vec::new();
            for item in items {
                rendered.push(cell(item, numbers));
            }
            let trailing = container(citations, numbers);
            match style {
                ListStyle::Ordered => html! { ol { @for item in &rendered { li { (item) } } } (trailing) },
                ListStyle::Unordered => html! { ul { @for item in &rendered { li { (item) } } } (trailing) },
            }
        }
        Element::Comparison { headers, rows, citations } => {
            let mut head = Vec::new();
            for header in headers {
                head.push(cell(header, numbers));
            }
            let mut body = Vec::new();
            for row in rows {
                let mut cells = Vec::new();
                for item in row {
                    cells.push(cell(item, numbers));
                }
                body.push(cells);
            }
            let trailing = container(citations, numbers);
            html! {
                div class="comparison" {
                    table {
                        thead { tr { @for header in &head { th { (header) } } } }
                        tbody { @for row in &body { tr { @for item in row { td { (item) } } } } }
                    }
                }
                (trailing)
            }
        }
        Element::Figure { asset, alt, caption, citations } => {
            let marks = markers(citations, numbers);
            html! { figure { img src={ "/" (asset) } alt=(alt); figcaption { (caption) (marks) } } }
        }
    }
}

fn resolve_sources(store: &Store, order: &[&str]) -> Result<Vec<SourceDescriptor>, String> {
    let mut sources = Vec::new();
    for reference in order {
        if !reference.starts_with("evidence/") || !reference.ends_with(".json") {
            return Err(format!("citation {reference} is not a held source descriptor under evidence/"));
        }
        let descriptor_ref = Ref::new(*reference).map_err(|error| error.to_string())?;
        let bytes = store
            .read(&descriptor_ref)
            .map_err(|_| format!("held source descriptor {reference} is missing"))?;
        let descriptor = SourceDescriptor::parse(&bytes).map_err(|problem| format!("{reference}: {problem}"))?;
        if !descriptor.file.starts_with("evidence/") {
            return Err(format!("{reference} names a file outside evidence/: {}", descriptor.file));
        }
        let file = Ref::new(descriptor.file.as_str()).map_err(|error| error.to_string())?;
        if !store.exists(&file).map_err(|error| error.to_string())? {
            return Err(format!("{reference} names {}, which is missing", descriptor.file));
        }
        sources.push(descriptor);
    }
    Ok(sources)
}

fn resolve_figures(store: &Store, article: &Article) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut figures = BTreeMap::new();
    for asset in article.figures() {
        if !asset.starts_with("evidence/") || !asset.ends_with(".png") {
            return Err(format!("figure asset {asset} must be a held PNG under evidence/"));
        }
        let reference = Ref::new(asset).map_err(|error| error.to_string())?;
        let bytes = store.read(&reference).map_err(|_| format!("figure asset {asset} is missing"))?;
        png_check::check(&bytes).map_err(|problem| format!("figure asset {asset}: {problem}"))?;
        figures.insert(asset.to_string(), bytes);
    }
    Ok(figures)
}

/// Builds the render in a staging directory beside `output`, then renames it
/// over `output`. An existing, non-empty `output` is replaced only when it
/// carries the render marker.
fn install(output: &Path, files: &BTreeMap<String, Vec<u8>>, article: &[u8]) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = output
        .file_name()
        .ok_or_else(|| format!("{} does not name a directory", output.display()))?
        .to_string_lossy()
        .into_owned();
    let fail = |error: std::io::Error| format!("cannot write the render at {}: {error}", output.display());
    let replacing = match fs::symlink_metadata(output) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err(format!("{} is not a directory", output.display()));
        }
        Ok(_) => {
            let empty = fs::read_dir(output).map_err(fail)?.next().is_none();
            let owned = fs::read(output.join(MARKER)).is_ok_and(|bytes| bytes == MARKER_BYTES);
            if !empty && !owned {
                return Err(format!("{} is not Gazette render output", output.display()));
            }
            !empty
        }
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(fail(error)),
    };
    fs::create_dir_all(parent).map_err(fail)?;
    let staging = tempfile::Builder::new()
        .prefix(&format!(".{name}.gazette-render-"))
        .tempdir_in(parent)
        .map_err(fail)?;
    for (path, bytes) in files {
        let target = staging.path().join(path);
        fs::create_dir_all(target.parent().expect("release paths have a parent")).map_err(fail)?;
        fs::write(&target, bytes).map_err(fail)?;
    }
    fs::write(staging.path().join("article.json"), article).map_err(fail)?;
    fs::write(staging.path().join(MARKER), MARKER_BYTES).map_err(fail)?;
    let staging = staging.keep();
    if replacing {
        let previous = tempfile::Builder::new()
            .prefix(&format!(".{name}.gazette-previous-"))
            .tempdir_in(parent)
            .map_err(fail)?
            .keep();
        fs::remove_dir(&previous).map_err(fail)?;
        fs::rename(output, &previous).map_err(fail)?;
        if let Err(error) = fs::rename(&staging, output) {
            let _ = fs::rename(&previous, output);
            let _ = fs::remove_dir_all(&staging);
            return Err(fail(error));
        }
        let _ = fs::remove_dir_all(&previous);
    } else if let Err(error) = fs::rename(&staging, output) {
        let _ = fs::remove_dir_all(&staging);
        return Err(fail(error));
    }
    Ok(())
}
```

`maud` renders a `time::Date` through `Display` as `2026-10-01`; if the
`(date)` splice does not compile, write `datetime=(date.to_string())`.

- [ ] **Step 5: Implement the command line**

`crates/gazette/src/cli.rs`:

```rust
//! The `gazette` commands.

use crate::config;
use crate::error::{Error, Result};
use crate::ids::StoryId;
use crate::json;
use crate::render;
use crate::store::Store;
use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "gazette", about = "Gazette's newsroom runtime")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render one article into a preview directory and print its file hashes.
    Render {
        #[arg(long)]
        newsroom: PathBuf,
        #[arg(long)]
        article: PathBuf,
        #[arg(long)]
        story: StoryId,
        #[arg(long)]
        output: PathBuf,
        #[arg(long = "base-url")]
        base_url: String,
    },
}

/// Runs one command and returns its exit status.
pub fn run(cli: Cli) -> Result<u8> {
    match cli.command {
        Command::Render { newsroom, article, story, output, base_url } => {
            let base_url = config::https_origin(&base_url, "--base-url")?;
            let rendered =
                render::render_to_directory(&Store::new(newsroom), &article, &story, &output, &base_url, None)
                    .map_err(Error::new)?;
            let hashes: BTreeMap<&str, String> = rendered
                .files
                .iter()
                .map(|(path, bytes)| (path.as_str(), json::sha256_hex(bytes)))
                .collect();
            print!("{}", String::from_utf8(json::to_bytes(&hashes)).expect("JSON is UTF-8"));
            Ok(0)
        }
    }
}
```

`crates/gazette/src/main.rs`:

```rust
use clap::Parser;
use clap::error::ErrorKind;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = match gazette::cli::Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) if matches!(error.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => error.exit(),
        Err(error) => {
            let text = error.to_string();
            eprintln!("gazette: {}", text.trim_start_matches("error: ").trim_end());
            return ExitCode::from(2);
        }
    };
    match gazette::cli::run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("gazette: {error}");
            ExitCode::from(2)
        }
    }
}
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Render the article with maud and add gazette render"
```

---
### Task 8: `gazette-fakes` and the guarantee-suite harness

**Files:**
- Create: `crates/gazette-fakes/Cargo.toml`, `crates/gazette-fakes/src/main.rs`, `crates/gazette-fakes/src/lib.rs`, `crates/gazette-fakes/src/http.rs`, `crates/gazette-fakes/src/tls.rs`, `crates/gazette-fakes/src/seed.rs`, `crates/gazette-fakes/src/target.rs`, `crates/gazette-fakes/src/rad.rs`, `crates/gazette-fakes/src/host.rs`, `crates/gazette-fakes/src/harness.rs`, `crates/gazette-fakes/tests/fakes.rs`
- Create: `crates/gazette/tests/support/mod.rs`, `crates/gazette/tests/world.rs`
- Modify: `Cargo.toml` (add `gazette-fakes = { path = "crates/gazette-fakes" }` to `[workspace.dependencies]`), `crates/gazette/Cargo.toml` (`[dev-dependencies]` add `gazette-fakes.workspace = true`)

**Interfaces:**
- Consumes: nothing from Gazette's runtime except `gazette::bindings::find_on_path` and `gazette::config::load` in the harness (`support/mod.rs`).
- Produces (library):
  - `gazette_fakes::{STATE = "GAZETTE_FAKE_STATE", TARGET = "GAZETTE_FAKE_TARGET", ONE_PIXEL_PNG: [u8; 68]}`
  - `gazette_fakes::http::{Server, Request { path, query }, Response { status, body }, Handler}` — `Server::start(tls: Option<Arc<rustls::ServerConfig>>, Handler) -> Server`, `Server::port()`.
  - `gazette_fakes::tls::Authority { certificate: PathBuf, config: Arc<rustls::ServerConfig> }` — `Authority::create(dir: &Path)`.
  - `gazette_fakes::seed::{Seed, SeedState, RID, NODE_ID}` — `Seed::start(git_root: PathBuf)`, `url()`, `update(impl FnOnce(&mut SeedState))`, `publish_repository(rid) -> String` (head commit), `commit(rid) -> String`.
  - `gazette_fakes::target::{Target, Fault}` — `Target::start(root: PathBuf, &Authority)`, `url()` (`https://localhost:<port>`), `fault(path, Fault)`, `clear()`; `Fault::{Bytes(Vec<u8>), Missing, Failure}`; the release root is `Target::root`.
  - `gazette_fakes::rad::write_profile(rad_home, did, alias)`.
  - `gazette_fakes::host::{Faults, FAULTS = "ssh-faults.json"}` — `Faults { in_flight, refuse_activation, lose_activation_reply, lose_inspection_after_activation }`.
  - `gazette_fakes::harness::{value(prompt, label) -> Option<&str>, MEETING_CHALLENGE, FINISH_CHALLENGE, LEARNED_REPORTER, CORRECTION_NOTICE, PUBLIC_NOTICE, SOURCE_BYTES, TITLE, PLAN, JOURNAL, RELEASE}`.
- Produces (binary `gazette-fakes`, run through a symlink named `codex`, `claude`, `rad` or `ssh`):
  - **harness** (`codex`, `claude`): reads the prompt from standard input; takes the task from the output directory (`…/tasks/<task>/attempt-<n>/output`); journals `{program, task, argv, prompt, pid}` to `$GAZETTE_FAKE_STATE/journal.jsonl`; follows `$GAZETTE_FAKE_STATE/plan.json`, which maps a task family (`reporter-pitch`, `editor-meeting`, `reporter-report`, `writer`, `standards`, `editor-finish`, `editor-correction`, `readers-editor`) to a mode or a list of modes used in launch order (the last repeats); modes: `default`, `crash` (exit 7), `missing` (exit 0, no output), `wait` (write `<task>.pid` and `<task>.started` in the state directory and wait for its `release` file, then behave as `default`), `send_back`, `hold`, `alternate`, `unknown-pitch`, `decision-array`, `send_reporter`, `send_writer`, `spike`, `png`, `upper-png`, `bad-source-url`, `note`, `figure`, `revise`, `bad-type`, `bad-paragraph`, `bad-list`, `bad-comparison`, `bad-citation`, `bad-figure`, `unknown-field`, `correct`, `revise-and-correct`, `malformed`. `codex` writes its closing message to `--output-last-message`; `claude` prints stream-json ending in a `result` event.
  - **rad**: `rad self --did` and `rad self --alias` print `$RAD_HOME/fake-did` and `$RAD_HOME/fake-alias`.
  - **ssh**: `ssh <destination> gazette-publish inspect|activate …` accepts exactly the words the WeForge Ops restricted shell accepts without `--root`, serves them against the release root `$GAZETTE_FAKE_TARGET` like the host's `gazette-publish` (the `inspect` report includes `staging_in_progress`), journals `{destination, words, stdin_bytes}` to `ssh.jsonl`, and applies `ssh-faults.json`.
- Produces (guarantee harness `crates/gazette/tests/support/mod.rs`): `World` with `new()`, `root()`, `config()`, `config_text()`, `write_config(&str)`, `fake_env() -> Vec<(OsString, OsString)>`, `command(&[&str]) -> Command`, `gazette(&[&str]) -> Output`, `cycle(&str) -> Output`, `spawn_cycle(&str) -> Child`, `plan(Value)`, `faults(Value)`, `launches() -> Vec<Value>`, `tasks() -> Vec<String>`, `prompts(&str) -> Vec<String>`, `prompt(&str) -> String`, `activations() -> usize`, `record() -> Value`, `result(&str) -> Value`, `read(&str) -> Vec<u8>`, `release_agents()`, `wait_for_state(&str)`, `agent_pid(&str) -> i32`, `public(&str) -> (u16, Vec<u8>)`, `craft_log() -> Vec<String>`, `https_client() -> reqwest::blocking::Client`; free functions `succeeded(&Output)`, `stderr(&Output) -> String`, `kill(pid: i32, signal: &str)`, `wait_exit(&mut Child, Duration) -> ExitStatus`; constants `GAZETTE`, `DID`.

- [ ] **Step 1: Create the crate manifest and the multi-call entry**

`crates/gazette-fakes/Cargo.toml`:

```toml
[package]
name = "gazette-fakes"
version = "0.1.0"
description = "Test doubles for Gazette's edges: agent harnesses, rad, ssh with its publication host, the seed and the public site"
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish = false

[[bin]]
name = "gazette-fakes"
path = "src/main.rs"

[dependencies]
rcgen.workspace = true
rustls.workspace = true
serde.workspace = true
serde_json.workspace = true
sha2.workspace = true
tar.workspace = true

[dev-dependencies]
reqwest.workspace = true
tempfile.workspace = true

[lints]
workspace = true
```

`crates/gazette-fakes/src/main.rs`:

```rust
//! Plays `codex`, `claude`, `rad` or `ssh`, chosen by the name it is run as.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let program = std::path::Path::new(&args[0])
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    let code = match program.as_str() {
        "codex" | "claude" => gazette_fakes::harness::main(&program, &args[1..]),
        "rad" => gazette_fakes::rad::main(&args[1..]),
        "ssh" => gazette_fakes::host::main(&args[1..]),
        other => {
            eprintln!("gazette-fakes: run as codex, claude, rad or ssh, not {other}");
            2
        }
    };
    std::process::exit(code);
}
```

`crates/gazette-fakes/src/lib.rs`:

```rust
//! Test doubles for Gazette's edges. The `gazette-fakes` binary plays `codex`,
//! `claude`, `rad` and `ssh` according to the name it is run as; the library
//! serves the seed and the public site in process.

pub mod harness;
pub mod host;
pub mod http;
pub mod rad;
pub mod seed;
pub mod target;
pub mod tls;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Names the directory where fakes read plans and faults and write journals.
pub const STATE: &str = "GAZETTE_FAKE_STATE";
/// Names the fake publication host's release root.
pub const TARGET: &str = "GAZETTE_FAKE_TARGET";

/// A valid one-pixel greyscale-and-alpha PNG.
pub const ONE_PIXEL_PNG: [u8; 68] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xb5, 0x1c, 0x0c,
    0x02, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0xf8, 0x0f, 0x00,
    0x01, 0x05, 0x01, 0x01, 0x27, 0x18, 0xe3, 0x66, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

pub(crate) fn state_dir() -> Option<PathBuf> {
    std::env::var_os(STATE).map(PathBuf::from)
}

pub(crate) fn append_line(path: &Path, value: &serde_json::Value) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{value}");
    }
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
```

- [ ] **Step 2: Write the failing tests for the fakes**

`crates/gazette-fakes/tests/fakes.rs`:

```rust
use gazette_fakes::seed::{NODE_ID, RID, Seed};
use gazette_fakes::target::{Fault, Target};
use gazette_fakes::tls::Authority;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FAKES: &str = env!("CARGO_BIN_EXE_gazette-fakes");

fn as_program(dir: &Path, name: &str) -> PathBuf {
    let link = dir.join(name);
    if !link.exists() {
        std::os::unix::fs::symlink(FAKES, &link).unwrap();
    }
    link
}

fn run(program: &Path, args: &[&str], env: &[(&str, &Path)], stdin: &[u8]) -> (i32, String) {
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().map(|(key, value)| (*key, *value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let output = child.wait_with_output().unwrap();
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).into_owned())
}

fn release(id: &str) -> Vec<u8> {
    let page = b"<p>home</p>\n".to_vec();
    let digest = {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(&page))
    };
    let manifest = json!({"release_id": id, "article": "index.html", "files": {"index.html": digest}});
    let mut builder = tar::Builder::new(Vec::new());
    for (name, bytes) in [("index.html", page), ("release.json", manifest.to_string().into_bytes())] {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_entry_type(tar::EntryType::Regular);
        builder.append_data(&mut header, name, bytes.as_slice()).unwrap();
    }
    builder.into_inner().unwrap()
}

#[test]
fn the_fake_host_inspects_and_activates_a_release_root() {
    let dir = tempfile::tempdir().unwrap();
    let (state, root) = (dir.path().join("state"), dir.path().join("root"));
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&root).unwrap();
    let ssh = as_program(dir.path(), "ssh");
    let env = [("GAZETTE_FAKE_STATE", state.as_path()), ("GAZETTE_FAKE_TARGET", root.as_path())];
    let (code, out) = run(&ssh, &["host", "gazette-publish", "inspect"], &env, b"");
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(report, json!({"initialized": true, "current": null, "releases": [], "staging_in_progress": false}));
    let (code, _) = run(&ssh, &["host", "gazette-publish", "activate", "--release-id", "release-a", "--expect-none"], &env, &release("release-a"));
    assert_eq!(code, 0);
    let (_, out) = run(&ssh, &["host", "gazette-publish", "inspect"], &env, b"");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["current"], "release-a");
    let (code, _) = run(&ssh, &["host", "gazette-publish", "inspect", "--root", "/var/www/gazette"], &env, b"");
    assert_eq!(code, 64);
    fs::write(state.join("ssh-faults.json"), json!({"in_flight": true}).to_string()).unwrap();
    let (code, out) = run(&ssh, &["host", "gazette-publish", "inspect"], &env, b"");
    assert_eq!(code, 1);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["in_flight"], true);
    fs::write(state.join("ssh-faults.json"), json!({"lose_activation_reply": true}).to_string()).unwrap();
    let args = ["host", "gazette-publish", "activate", "--release-id", "release-b", "--expect-current", "release-a"];
    let (code, out) = run(&ssh, &args, &env, &release("release-b"));
    assert_eq!((code, out.as_str()), (255, ""));
    let (_, out) = run(&ssh, &["host", "gazette-publish", "inspect"], &env, b"");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["current"], "release-b");
    assert_eq!(fs::read_to_string(state.join("ssh.jsonl")).unwrap().lines().count(), 7);
}

#[test]
fn the_fake_rad_reports_the_profile_in_rad_home() {
    let dir = tempfile::tempdir().unwrap();
    gazette_fakes::rad::write_profile(dir.path(), "did:key:z6MkFixture", "Gazette");
    let rad = as_program(dir.path(), "rad");
    assert_eq!(run(&rad, &["self", "--did"], &[("RAD_HOME", dir.path())], b""), (0, "did:key:z6MkFixture\n".into()));
    assert_eq!(run(&rad, &["self", "--alias"], &[("RAD_HOME", dir.path())], b""), (0, "Gazette\n".into()));
}

#[test]
fn the_fake_harness_follows_its_plan_and_journals_each_launch() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    fs::create_dir_all(&state).unwrap();
    let output = dir.path().join("work/c/tasks/reporter-pitch-1/attempt-1/output");
    let prompt = format!("# Charter\n\nx\n\n# Concrete paths\n\n- output directory: {}\n", output.display());
    let codex = as_program(dir.path(), "codex");
    let last = dir.path().join("last-message.txt");
    let args = ["exec", "--output-last-message", last.to_str().unwrap()];
    let (code, _) = run(&codex, &args, &[("GAZETTE_FAKE_STATE", state.as_path())], prompt.as_bytes());
    assert_eq!(code, 0);
    assert!(output.join("pitches/pitch-a.md").is_file());
    assert!(output.join("recommendation.md").is_file());
    assert!(fs::read_to_string(&last).unwrap().contains("reporter-pitch-1"));
    let journal: Value = serde_json::from_str(fs::read_to_string(state.join("journal.jsonl")).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(journal["task"], "reporter-pitch-1");
    assert_eq!(journal["program"], "codex");
    fs::write(state.join("plan.json"), json!({"reporter-pitch": ["crash", "default"]}).to_string()).unwrap();
    let claude = as_program(dir.path(), "claude");
    let (code, _) = run(&claude, &[], &[("GAZETTE_FAKE_STATE", state.as_path())], prompt.as_bytes());
    assert_eq!(code, 0, "the plan's list is consumed in launch order after the first default launch");
    let (code, out) = run(&claude, &[], &[("GAZETTE_FAKE_STATE", state.as_path())], prompt.as_bytes());
    assert_eq!(code, 0);
    assert!(out.lines().last().unwrap().contains("\"type\":\"result\""));
}

#[test]
fn the_fake_seed_serves_its_api_and_a_repository_over_dumb_http() {
    let dir = tempfile::tempdir().unwrap();
    let seed = Seed::start(dir.path().join("seed"));
    let get_json = |url: String| -> Value {
        serde_json::from_slice(&reqwest::blocking::get(url).unwrap().bytes().unwrap()).unwrap()
    };
    let node = get_json(format!("{}/api/v1/node", seed.url()));
    assert_eq!(node["id"], NODE_ID);
    let head = seed.publish_repository(RID);
    let clone = dir.path().join("clone");
    let status = Command::new("git")
        .args(["clone", "-q", &format!("{}/{RID}.git", seed.url())])
        .arg(&clone)
        .status()
        .unwrap();
    assert!(status.success());
    let cloned = Command::new("git").arg("-C").arg(&clone).args(["rev-parse", "HEAD"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&cloned.stdout).trim(), head);
    let listing = get_json(format!("{}/api/v1/repos?show=all&perPage=100&page=0", seed.url()));
    assert_eq!(listing[0]["refs"]["refs"]["refs/heads/main"], head.as_str());
}

#[test]
fn the_fake_site_serves_the_current_release_over_https_with_faults() {
    let dir = tempfile::tempdir().unwrap();
    let authority = Authority::create(dir.path());
    let root = dir.path().join("target");
    fs::create_dir_all(root.join("releases/r1")).unwrap();
    fs::write(root.join("releases/r1/index.html"), "home\n").unwrap();
    std::os::unix::fs::symlink("releases/r1", root.join("current")).unwrap();
    let target = Target::start(root, &authority);
    let certificate = reqwest::Certificate::from_pem(&fs::read(&authority.certificate).unwrap()).unwrap();
    let client = reqwest::blocking::Client::builder().add_root_certificate(certificate).build().unwrap();
    let get = |path: &str| {
        let response = client.get(format!("{}/{path}", target.url())).send().unwrap();
        (response.status().as_u16(), response.text().unwrap())
    };
    assert_eq!(get("index.html"), (200, "home\n".into()));
    assert_eq!(get("absent.html").0, 404);
    target.fault("index.html", Fault::Bytes(b"tampered".to_vec()));
    assert_eq!(get("index.html"), (200, "tampered".into()));
    target.fault("index.html", Fault::Failure);
    assert_eq!(get("index.html").0, 500);
    target.clear();
    assert_eq!(get("index.html").0, 200);
}
```

A family's launches consume its plan list in order, counting every launch
recorded in the state directory: in the harness test the codex run is launch 0,
so the first claude run takes index 1 of `["crash", "default"]` and succeeds.
`World::plan` restarts the counts whenever a test sets a new plan.

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p gazette-fakes`
Expected: FAIL to compile — the modules `harness`, `host`, `http`, `rad`, `seed`, `target` and `tls` do not exist.

- [ ] **Step 4: Implement `http.rs` and `tls.rs`**

`http.rs`:

```rust
//! A minimal HTTP/1.1 server for tests: GET only, one request per connection.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

pub struct Request {
    pub path: String,
    pub query: String,
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self { status: 200, body: body.into() }
    }

    pub fn json(value: &serde_json::Value) -> Self {
        Self::ok(value.to_string())
    }

    pub fn status(status: u16) -> Self {
        Self { status, body: Vec::new() }
    }
}

pub type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// A server on 127.0.0.1 that runs until the test process exits.
pub struct Server {
    port: u16,
}

impl Server {
    pub fn start(tls: Option<Arc<rustls::ServerConfig>>, handler: Handler) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a test port is free");
        let port = listener.local_addr().expect("the listener has an address").port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tls, handler) = (tls.clone(), Arc::clone(&handler));
                thread::spawn(move || {
                    let _ = serve(stream, tls, &handler);
                });
            }
        });
        Self { port }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

fn serve(stream: TcpStream, tls: Option<Arc<rustls::ServerConfig>>, handler: &Handler) -> io::Result<()> {
    match tls {
        None => exchange(stream, handler),
        Some(config) => {
            let connection = rustls::ServerConnection::new(config).map_err(io::Error::other)?;
            let mut stream = rustls::StreamOwned::new(connection, stream);
            exchange(&mut stream, handler)?;
            stream.conn.send_close_notify();
            stream.flush()
        }
    }
}

fn exchange<S: Read + Write>(mut stream: S, handler: &Handler) -> io::Result<()> {
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
    }
    drop(reader);
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let response = handler(&Request { path: path.to_string(), query: query.to_string() });
    let reason = match response.status {
        200 => "OK",
        404 => "Not Found",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    };
    write!(
        stream,
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.body.len()
    )?;
    stream.write_all(&response.body)?;
    stream.flush()
}
```

`tls.rs`:

```rust
//! A self-signed certificate for `localhost`, trusted by the code under test
//! through `SSL_CERT_FILE`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Authority {
    /// The PEM certificate to trust.
    pub certificate: PathBuf,
    pub config: Arc<rustls::ServerConfig>,
}

impl Authority {
    pub fn create(dir: &Path) -> Self {
        let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])
            .expect("rcgen makes a certificate");
        let certificate = dir.join("test-ca.pem");
        std::fs::write(&certificate, key.cert.pem()).expect("the certificate is written");
        let private = rustls::pki_types::PrivateKeyDer::try_from(key.signing_key.serialize_der())
            .expect("rcgen's key is DER");
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring supports the default versions")
            .with_no_client_auth()
            .with_single_cert(vec![key.cert.der().clone()], private)
            .expect("the certificate and key match");
        Self { certificate, config: Arc::new(config) }
    }
}
```

- [ ] **Step 5: Implement `seed.rs` and `target.rs`**

`seed.rs`:

```rust
//! The fake seed: canned Radicle HTTP API responses and bare repositories
//! served over Git's static ("dumb") HTTP protocol.

use crate::http::{Request, Response, Server};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const RID: &str = "rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5";
pub const NODE_ID: &str = "z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2";

#[derive(Clone, Debug)]
pub struct SeedState {
    pub node_id: String,
    pub inventory: Value,
    pub policies: Value,
    /// Listing pages; a page past the end is empty.
    pub listing: Vec<Value>,
    /// Activity pages keyed `<rid>/<issues|patches>`.
    pub activity: BTreeMap<String, Vec<Value>>,
    /// Paths answered with HTTP 503.
    pub failing: Vec<String>,
    /// Answers every listing page with 100 entries.
    pub endless_listing: bool,
}

pub struct Seed {
    server: Server,
    state: Arc<Mutex<SeedState>>,
    git: PathBuf,
}

impl Seed {
    pub fn start(git: PathBuf) -> Self {
        fs::create_dir_all(&git).expect("the seed's git root is created");
        let state = Arc::new(Mutex::new(SeedState {
            node_id: NODE_ID.to_string(),
            inventory: json!([]),
            policies: json!([]),
            listing: vec![json!([])],
            activity: BTreeMap::new(),
            failing: Vec::new(),
            endless_listing: false,
        }));
        let (shared, root) = (Arc::clone(&state), git.clone());
        let server = Server::start(
            None,
            Arc::new(move |request: &Request| answer(&shared.lock().expect("seed state"), &root, request)),
        );
        Self { server, state, git }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.server.port())
    }

    pub fn update(&self, change: impl FnOnce(&mut SeedState)) {
        change(&mut self.state.lock().expect("seed state"));
    }

    /// Creates a repository with one commit, lists it in the inventory, the
    /// policies and the listing, and returns its head commit.
    pub fn publish_repository(&self, rid: &str) -> String {
        let work = self.git.join(".work").join(rid);
        fs::create_dir_all(&work).expect("a working clone");
        git(&work, &["init", "-q", "-b", "main"]);
        fs::write(work.join("README.md"), "fixture\n").expect("a file");
        git(&work, &["add", "README.md"]);
        git(&work, &["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-q", "-m", "Start the fixture"]);
        let bare = self.git.join(format!("{rid}.git"));
        git(&self.git, &["clone", "-q", "--bare", work.to_str().expect("UTF-8"), bare.to_str().expect("UTF-8")]);
        let head = refresh(&bare);
        self.update(|state| {
            state.inventory.as_array_mut().expect("an array").push(json!(rid));
            state.policies.as_array_mut().expect("an array").push(json!({"rid": rid, "policy": {"policy": "allow", "scope": "all"}}));
            state.listing[0].as_array_mut().expect("an array").push(listing(rid, &head));
        });
        head
    }

    /// Adds a commit to the repository and returns the new head.
    pub fn commit(&self, rid: &str) -> String {
        let work = self.git.join(".work").join(rid);
        let readme = work.join("README.md");
        let text = fs::read_to_string(&readme).expect("the fixture file") + "more\n";
        fs::write(&readme, text).expect("a change");
        git(&work, &["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-q", "-am", "Continue the fixture"]);
        let bare = self.git.join(format!("{rid}.git"));
        git(&work, &["push", "-q", bare.to_str().expect("UTF-8"), "main"]);
        let head = refresh(&bare);
        self.update(|state| {
            for entry in state.listing[0].as_array_mut().expect("an array") {
                if entry["rid"] == rid {
                    *entry = listing(rid, &head);
                }
            }
        });
        head
    }
}

pub fn listing(rid: &str, head: &str) -> Value {
    json!({"rid": rid, "refs": {"refs": {"refs/heads/main": head}}})
}

fn answer(state: &SeedState, git: &Path, request: &Request) -> Response {
    let path = request.path.as_str();
    if state.failing.iter().any(|failing| failing == path) {
        return Response { status: 503, body: b"upstream unavailable".to_vec() };
    }
    let page = request
        .query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page="))
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if path == "/api/v1/node" {
        return Response::json(&json!({"id": state.node_id}));
    }
    if path == format!("/api/v1/nodes/{}/inventory", state.node_id) {
        return Response::json(&state.inventory);
    }
    if path == "/api/v1/node/policies/repos" {
        return Response::json(&state.policies);
    }
    if path == "/api/v1/repos" {
        if state.endless_listing {
            return Response::json(&Value::Array(vec![json!({"rid": "rad:not-a-repository"}); 100]));
        }
        return Response::json(state.listing.get(page).unwrap_or(&json!([])));
    }
    if let Some(rest) = path.strip_prefix("/api/v1/repos/") {
        let items = state.activity.get(rest).and_then(|pages| pages.get(page)).cloned().unwrap_or(json!([]));
        return Response::json(&items);
    }
    let file = git.join(path.trim_start_matches('/'));
    match fs::read(&file) {
        Ok(bytes) if file.is_file() => Response::ok(bytes),
        _ => Response::status(404),
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output().expect("git runs");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn refresh(bare: &Path) -> String {
    git(bare, &["update-server-info"]);
    git(bare, &["rev-parse", "main"])
}
```

`target.rs`:

```rust
//! The public site: serves the fake host's `current` release over HTTPS, with
//! faults that serve different bytes, nothing, or an error.

use crate::http::{Request, Response, Server};
use crate::tls::Authority;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub enum Fault {
    Bytes(Vec<u8>),
    Missing,
    Failure,
}

pub struct Target {
    server: Server,
    faults: Arc<Mutex<BTreeMap<String, Fault>>>,
    /// The release root the fake `ssh` writes and this site serves.
    pub root: PathBuf,
}

impl Target {
    pub fn start(root: PathBuf, authority: &Authority) -> Self {
        fs::create_dir_all(&root).expect("the release root is created");
        let faults: Arc<Mutex<BTreeMap<String, Fault>>> = Arc::new(Mutex::new(BTreeMap::new()));
        let (served, shared) = (root.clone(), Arc::clone(&faults));
        let server = Server::start(
            Some(Arc::clone(&authority.config)),
            Arc::new(move |request: &Request| {
                let path = request.path.trim_start_matches('/');
                match shared.lock().expect("faults").get(path) {
                    Some(Fault::Bytes(bytes)) => return Response::ok(bytes.clone()),
                    Some(Fault::Missing) => return Response::status(404),
                    Some(Fault::Failure) => return Response::status(500),
                    None => {}
                }
                match fs::read(served.join("current").join(path)) {
                    Ok(bytes) => Response::ok(bytes),
                    Err(_) => Response::status(404),
                }
            }),
        );
        Self { server, faults, root }
    }

    pub fn url(&self) -> String {
        format!("https://localhost:{}", self.server.port())
    }

    pub fn fault(&self, path: &str, fault: Fault) {
        self.faults.lock().expect("faults").insert(path.to_string(), fault);
    }

    pub fn clear(&self) {
        self.faults.lock().expect("faults").clear();
    }
}
```

- [ ] **Step 6: Implement `rad.rs` and `host.rs`**

`rad.rs`:

```rust
//! The fake `rad`: `rad self --did` and `rad self --alias` from `RAD_HOME`.

use std::path::Path;

pub fn main(args: &[String]) -> i32 {
    let Some(home) = std::env::var_os("RAD_HOME") else {
        eprintln!("rad: RAD_HOME is not set");
        return 1;
    };
    let file = match args {
        [command, flag] if command == "self" && flag == "--did" => "fake-did",
        [command, flag] if command == "self" && flag == "--alias" => "fake-alias",
        _ => {
            eprintln!("rad: the fake answers only self --did and self --alias");
            return 1;
        }
    };
    match std::fs::read_to_string(Path::new(&home).join(file)) {
        Ok(value) => {
            println!("{}", value.trim());
            0
        }
        Err(_) => {
            eprintln!("rad: no profile in {}", Path::new(&home).display());
            1
        }
    }
}

pub fn write_profile(rad_home: &Path, did: &str, alias: &str) {
    std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
    std::fs::write(rad_home.join("fake-did"), did).expect("the DID is written");
    std::fs::write(rad_home.join("fake-alias"), alias).expect("the alias is written");
}
```

`host.rs`:

```rust
//! The fake `ssh` and the `gazette-publish` program it reaches: inspect and
//! activate against a local release root, with switchable faults. It accepts
//! exactly the commands the WeForge Ops restricted shell accepts without
//! `--root`.

use crate::{STATE, TARGET, append_line, sha256_hex, state_dir};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const FAULTS: &str = "ssh-faults.json";
const LOSE_NEXT_INSPECTION: &str = "ssh-lose-next-inspection";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Faults {
    /// Every command reports another action in flight.
    pub in_flight: bool,
    /// Activation is refused without changing the target.
    pub refuse_activation: bool,
    /// The next activation completes but its reply is lost.
    pub lose_activation_reply: bool,
    /// After the next activation, the next inspection gets no reply.
    pub lose_inspection_after_activation: bool,
}

pub fn main(args: &[String]) -> i32 {
    let (Some(state), Some(root)) = (state_dir(), std::env::var_os(TARGET).map(PathBuf::from)) else {
        eprintln!("ssh: the fake needs {STATE} and {TARGET}");
        return 255;
    };
    let Some((destination, command)) = args.split_first() else {
        eprintln!("ssh: no destination");
        return 255;
    };
    let words: Vec<String> =
        command.iter().flat_map(|word| word.split_whitespace().map(String::from)).collect();
    let mut stdin = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin);
    append_line(
        &state.join("ssh.jsonl"),
        &json!({"destination": destination, "words": words, "stdin_bytes": stdin.len()}),
    );
    let mut faults: Faults = fs::read(state.join(FAULTS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if words.first() != Some(&"gazette-publish") {
        eprintln!("gazette delivery refused: only gazette-publish is available");
        return 64;
    }
    if faults.in_flight {
        return report(&json!({"error": "in-flight action", "in_flight": true}), 1);
    }
    match &words[1..] {
        ["inspect"] => {
            if fs::remove_file(state.join(LOSE_NEXT_INSPECTION)).is_ok() {
                return 255;
            }
            report(&inspect(&root), 0)
        }
        ["activate", "--release-id", release, "--expect-none"] => {
            activate(&state, &root, release, None, &stdin, &mut faults)
        }
        ["activate", "--release-id", release, "--expect-current", current] => {
            activate(&state, &root, release, Some(current), &stdin, &mut faults)
        }
        _ => {
            eprintln!("gazette delivery refused: invalid publication command");
            64
        }
    }
}

fn report(value: &Value, code: i32) -> i32 {
    println!("{value}");
    code
}

fn inspect(root: &Path) -> Value {
    let current = fs::read_link(root.join("current"))
        .ok()
        .and_then(|target| target.file_name().map(|name| name.to_string_lossy().into_owned()));
    let mut releases: Vec<String> = fs::read_dir(root.join("releases"))
        .map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    releases.sort();
    json!({"initialized": root.is_dir(), "current": current, "releases": releases, "staging_in_progress": false})
}

fn activate(state: &Path, root: &Path, release: &str, expect: Option<&str>, archive: &[u8], faults: &mut Faults) -> i32 {
    if faults.refuse_activation {
        return report(&json!({"error": "refused by the fake host"}), 1);
    }
    let staging = root.join(".staging-fake");
    let _ = fs::remove_dir_all(&staging);
    if let Err(error) = unpack(archive, &staging).and_then(|()| validate(&staging, release)) {
        let _ = fs::remove_dir_all(&staging);
        return report(&json!({"error": error}), 1);
    }
    let destination = root.join("releases").join(release);
    if destination.exists() {
        let _ = fs::remove_dir_all(&staging);
    } else {
        fs::create_dir_all(root.join("releases")).expect("the releases directory");
        fs::rename(&staging, &destination).expect("the release is retained");
    }
    let previous = inspect(root)["current"].as_str().map(String::from);
    if previous.as_deref() != expect {
        return report(&json!({"error": "current release does not match expectation"}), 1);
    }
    let link = root.join(".current-fake");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(format!("releases/{release}"), &link).expect("a link");
    fs::rename(&link, root.join("current")).expect("current is switched");
    if std::mem::take(&mut faults.lose_inspection_after_activation) {
        fs::write(state.join(LOSE_NEXT_INSPECTION), "").expect("the fault is armed");
    }
    let lost = std::mem::take(&mut faults.lose_activation_reply);
    fs::write(state.join(FAULTS), serde_json::to_vec(faults).expect("faults serialize")).expect("faults are saved");
    if lost {
        return 255;
    }
    report(&json!({"current": release, "previous": previous, "recognized": false, "switched": true}), 0)
}

fn unpack(archive: &[u8], staging: &Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(archive);
    for entry in archive.entries().map_err(|error| error.to_string())? {
        let mut entry = entry.map_err(|error| error.to_string())?;
        if entry.header().entry_type() != tar::EntryType::Regular {
            return Err("archive entry is not a regular file".into());
        }
        let path = entry.path().map_err(|error| error.to_string())?.into_owned();
        if path.components().any(|part| !matches!(part, Component::Normal(_))) {
            return Err("unsafe release path".into());
        }
        let target = staging.join(&path);
        fs::create_dir_all(target.parent().expect("inside staging")).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        fs::write(&target, bytes).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn validate(staging: &Path, release: &str) -> Result<(), String> {
    let bytes = fs::read(staging.join("release.json")).map_err(|_| "invalid release manifest".to_string())?;
    let manifest: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid release manifest".to_string())?;
    if manifest["release_id"] != release {
        return Err("manifest release ID does not match request".into());
    }
    let files = manifest["files"].as_object().ok_or("manifest file inventory is invalid")?;
    for (name, digest) in files {
        let bytes = fs::read(staging.join(name)).map_err(|_| format!("release lacks {name}"))?;
        if Some(sha256_hex(&bytes).as_str()) != digest.as_str() {
            return Err("release file hash does not match manifest".into());
        }
    }
    Ok(())
}
```

- [ ] **Step 7: Implement `harness.rs`**

```rust
//! The fake `codex` and `claude`: read the prompt, find the task from the
//! output directory, follow the plan for the task's family, write the
//! hand-over and journal the launch.

use crate::{ONE_PIXEL_PNG, append_line, state_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FAMILIES: [&str; 8] = [
    "reporter-pitch",
    "reporter-report",
    "editor-meeting",
    "editor-finish",
    "editor-correction",
    "writer",
    "standards",
    "readers-editor",
];
pub const MEETING_NOTE: &str = "The meeting compared both pitches.";
pub const MEETING_CHALLENGE: &str = "The reporter must compare the public consequences of both pitches.";
pub const FINISH_NOTE: &str = "The finished page answers the assignment.";
pub const FINISH_CHALLENGE: &str = "The next version must make the central consequence visible.";
pub const LEARNED_REPORTER: &str = "# Reporter\n\nA learned fixture lesson.\n";
pub const CORRECTION_NOTICE: &str = "A material statement needs correction.\n";
pub const PUBLIC_NOTICE: &str = "Gazette corrected the material statement.\n";
pub const SOURCE_BYTES: &[u8] = b"retained public source\n";
pub const SOURCE_URL: &str = "https://source.invalid/item";
pub const TITLE: &str = "The code moves house. Its memory stays behind.";
pub const PLAN: &str = "plan.json";
pub const JOURNAL: &str = "journal.jsonl";
pub const RELEASE: &str = "release";

pub fn main(program: &str, args: &[String]) -> i32 {
    let mut prompt = String::new();
    if std::io::stdin().read_to_string(&mut prompt).is_err() {
        eprintln!("fake {program}: the prompt is not UTF-8");
        return 3;
    }
    let Some(state) = state_dir() else {
        eprintln!("fake {program}: {} is not set", crate::STATE);
        return 3;
    };
    let Some(output) = value(&prompt, "output directory").map(PathBuf::from) else {
        eprintln!("fake {program}: the prompt names no output directory");
        return 3;
    };
    let task = output
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let family = FAMILIES.iter().copied().find(|family| task.starts_with(family)).unwrap_or("unknown");
    append_line(
        &state.join(JOURNAL),
        &json!({"program": program, "task": task, "argv": args, "prompt": prompt, "pid": std::process::id()}),
    );
    let mode = next_mode(&state, family);
    let result = run(&state, &task, family, &mode, &prompt, &output);
    let closing = format!("Fake {task} finished in mode {mode}.");
    if program == "claude" {
        println!("{}", json!({"type": "system", "subtype": "init"}));
        println!("{}", json!({"type": "result", "result": closing}));
    } else {
        println!("{}", json!({"type": "turn.completed"}));
        if let Some(position) = args.iter().position(|arg| arg == "--output-last-message")
            && let Some(file) = args.get(position + 1)
        {
            let _ = fs::write(file, &closing);
        }
    }
    match result {
        Ok(code) => code,
        Err(problem) => {
            eprintln!("fake {task}: {problem}");
            4
        }
    }
}

/// The value of the prompt's `- <label>: <value>` line.
pub fn value<'a>(prompt: &'a str, label: &str) -> Option<&'a str> {
    let prefix = format!("- {label}: ");
    prompt.lines().find_map(|line| line.strip_prefix(prefix.as_str()))
}

fn next_mode(state: &Path, family: &str) -> String {
    let read = |path: PathBuf| fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let plan = read(state.join(PLAN)).unwrap_or_else(|| json!({}));
    let counts_path = state.join("counts.json");
    let mut counts = read(counts_path.clone()).unwrap_or_else(|| json!({}));
    let index = counts[family].as_u64().unwrap_or(0);
    counts[family] = json!(index + 1);
    let _ = fs::write(&counts_path, counts.to_string());
    match &plan[family] {
        Value::String(mode) => mode.clone(),
        Value::Array(modes) if !modes.is_empty() => {
            let position = usize::try_from(index).unwrap_or(usize::MAX).min(modes.len() - 1);
            modes[position].as_str().unwrap_or("default").to_string()
        }
        _ => "default".to_string(),
    }
}

fn run(state: &Path, task: &str, family: &str, mode: &str, prompt: &str, output: &Path) -> Result<i32, String> {
    let mode = if mode == "wait" {
        wait_for_release(state, task)?;
        "default"
    } else {
        mode
    };
    match mode {
        "crash" => return Ok(7),
        "missing" => return Ok(0),
        _ => {}
    }
    let newsroom = std::env::current_dir().map_err(|error| error.to_string())?;
    let out = Out(output);
    match family {
        "reporter-pitch" => {
            out.write("pitches/pitch-a.md", "# The containing story\n\nReport the bounded observation.\n")?;
            out.write("pitches/pitch-b.md", "# The alternate story\n\nReport the visible detail.\n")?;
            out.write("recommendation.md", "Recommend pitch-a.md.\n")?;
        }
        "editor-meeting" => meeting(&out, mode)?,
        "reporter-report" => report(&out, mode)?,
        "writer" => writer(&out, &newsroom, prompt, mode)?,
        "standards" => out.write("findings.md", "The page was read first and its source was examined.\n")?,
        "editor-finish" => finish(&out, prompt, mode)?,
        "editor-correction" => correction(&out, prompt, mode)?,
        "readers-editor" => review(&out, prompt, mode)?,
        other => return Err(format!("unknown task family {other}")),
    }
    Ok(0)
}

struct Out<'a>(&'a Path);

impl Out<'_> {
    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> Result<(), String> {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("inside the output")).map_err(|error| error.to_string())?;
        fs::write(&path, contents).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn json(&self, name: &str, value: &Value) -> Result<(), String> {
        self.write(name, value.to_string())
    }
}

fn wait_for_release(state: &Path, task: &str) -> Result<(), String> {
    fs::write(state.join(format!("{task}.pid")), std::process::id().to_string()).map_err(|error| error.to_string())?;
    fs::write(state.join(format!("{task}.started")), "").map_err(|error| error.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(120);
    while !state.join(RELEASE).exists() {
        if Instant::now() > deadline {
            return Err("the test never released this agent".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn meeting(out: &Out, mode: &str) -> Result<(), String> {
    let mut note = MEETING_NOTE.to_string();
    let decision = match mode {
        "send_back" => {
            note = format!("{note} {MEETING_CHALLENGE}");
            json!({"decision": "send_back"})
        }
        "hold" => json!({"decision": "hold"}),
        "alternate" => json!({"decision": "assign", "pitch": "pitch-b.md"}),
        "unknown-pitch" => json!({"decision": "assign", "pitch": "absent.md"}),
        "decision-array" => json!({"decision": []}),
        _ => json!({"decision": "assign", "pitch": "pitch-a.md"}),
    };
    out.write("meeting.md", format!("{note}\n"))?;
    out.json("decision.json", &decision)
}

fn report(out: &Out, mode: &str) -> Result<(), String> {
    out.write("reporting.md", "The retained source supports the assigned account.\n")?;
    out.write("beat.md", "The beat remembers the bounded observation and its source.\n")?;
    out.write("sources/source.txt", SOURCE_BYTES)?;
    let url = if mode == "bad-source-url" { "https://[" } else { SOURCE_URL };
    out.json(
        "sources/source.json",
        &json!({"public_url": url, "captured_at": "2026-09-23T00:00:00+00:00",
                "description": "retained public source", "revision": "abc123", "file": "sources/source.txt"}),
    )?;
    if mode == "png" || mode == "upper-png" {
        let name = if mode == "png" { "figure.png" } else { "chart.PNG" };
        out.write(&format!("sources/{name}"), ONE_PIXEL_PNG)?;
        out.json(
            "sources/figure.json",
            &json!({"public_url": "https://source.invalid/figure.png", "captured_at": "2026-09-23T00:00:00+00:00",
                    "description": "retained public figure", "file": format!("sources/{name}")}),
        )?;
    }
    Ok(())
}

fn base_article() -> Value {
    json!({
        "title": TITLE,
        "standfirst": "A trial export leaves the reasons for code changes on the old host.",
        "body": [{"type": "paragraph", "text": "In this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind."}],
        "uncertainty": "The trial covers one export; whether the discussions can travel separately is still unknown.",
        "disclosure": "Gazette reports on the forge of which it is a part."
    })
}

fn corrupt(article: &mut Value, mode: &str) {
    match mode {
        "bad-type" => article["body"] = json!([{"type": []}]),
        "bad-paragraph" => article["body"] = json!([{"type": "paragraph"}]),
        "bad-list" => article["body"] = json!([{"type": "list", "style": "ordered", "items": "bad"}]),
        "bad-comparison" => {
            article["body"] = json!([{"type": "comparison", "headers": [{"text": "A"}], "rows": [[]]}]);
        }
        "bad-citation" => article["body"][0]["citations"] = json!(["evidence/sources/missing.json"]),
        "bad-figure" => {
            article["body"] = json!([{"type": "figure", "asset": "evidence/assets/missing.png", "alt": "Missing", "caption": "Missing."}]);
        }
        "unknown-field" => article["byline"] = json!("Someone"),
        _ => {}
    }
}

fn writer(out: &Out, newsroom: &Path, prompt: &str, mode: &str) -> Result<(), String> {
    let mut article = match value(prompt, "current article") {
        Some(current) => read_json(Path::new(current))?,
        None => base_article(),
    };
    let listed = value(prompt, "held source descriptors").ok_or("the prompt lists no held source descriptors")?;
    let held: Vec<PathBuf> = serde_json::from_str::<Vec<String>>(listed)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if let Some(first) = held.first() {
        let relative = first.strip_prefix(newsroom).unwrap_or(first).to_string_lossy().into_owned();
        article["body"][0]["citations"] = json!([relative]);
    }
    match mode {
        "note" => out.write("note.md", "The assignment keeps the reader outside.\n")?,
        "figure" => {
            let figure = held
                .iter()
                .filter_map(|descriptor| read_json(descriptor).ok())
                .filter_map(|descriptor| descriptor["file"].as_str().map(String::from))
                .find(|file| file.ends_with(".png"))
                .ok_or("no held figure")?;
            article["body"]
                .as_array_mut()
                .expect("the body is a list")
                .push(json!({"type": "figure", "asset": figure, "alt": "One pixel", "caption": "A retained chart."}));
        }
        "revise" => article["standfirst"] = json!("The returning writer made the requested narrow revision."),
        other => corrupt(&mut article, other),
    }
    out.json("article.json", &article)
}

fn finish(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    let mut note = FINISH_NOTE.to_string();
    let decision = match mode {
        "send_reporter" => {
            note = format!("{note} {FINISH_CHALLENGE}");
            json!({"decision": "send_back", "target": "reporter"})
        }
        "send_writer" => {
            note = format!("{note} {FINISH_CHALLENGE}");
            json!({"decision": "send_back", "target": "writer"})
        }
        "spike" => json!({"decision": "spike"}),
        "decision-array" => json!({"decision": []}),
        _ => json!({"decision": "approve"}),
    };
    out.write("finish.md", format!("{note}\n"))?;
    let writer_article = value(prompt, "writer article").ok_or("the prompt names no writer article")?;
    let mut article = read_json(Path::new(writer_article))?;
    corrupt(&mut article, mode);
    out.json("article.json", &article)?;
    out.json("decision.json", &decision)
}

fn correction(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    let published = value(prompt, "published article").ok_or("the prompt names no published article")?;
    let mut article = read_json(Path::new(published))?;
    corrupt(&mut article, mode);
    out.json("article.json", &article)?;
    out.write("notice.md", PUBLIC_NOTICE)
}

fn review(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    out.write("critique.md", "The cycle's consequential choices were reviewed.\n")?;
    let mut learning = json!({"craft": {}, "corrections": []});
    if mode == "revise" || mode == "revise-and-correct" {
        out.write("craft/reporter.md", LEARNED_REPORTER)?;
        learning["craft"] = json!({"reporter": "craft/reporter.md"});
    }
    if mode == "correct" || mode == "revise-and-correct" {
        let coverage = read_json(Path::new(value(prompt, "delivered coverage").ok_or("no delivered coverage")?))?;
        let story = coverage["stories"][0]["story_id"].as_str().ok_or("no delivered story")?.to_string();
        out.write("corrections/notice.md", CORRECTION_NOTICE)?;
        learning["corrections"] = json!([{"story_id": story, "notice": "corrections/notice.md"}]);
    }
    if mode == "malformed" {
        learning["corrections"] = json!([{"story_id": [], "notice": null}]);
    }
    out.json("learning.json", &learning)
}
```

- [ ] **Step 8: Run the fakes' tests to verify they pass**

Run: `cargo test -p gazette-fakes && cargo clippy --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 9: Write the guarantee harness and its smoke test**

`crates/gazette/tests/support/mod.rs`:

```rust
//! The guarantee suite's world: the `gazette` binary run on a private `PATH`
//! with a fake at every edge, each test in its own temporary directory.

#![allow(dead_code)]

use gazette_fakes::seed::{NODE_ID, Seed};
use gazette_fakes::target::Target;
use gazette_fakes::tls::Authority;
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const GAZETTE: &str = env!("CARGO_BIN_EXE_gazette");
pub const DID: &str = "did:key:z6MkGazetteFixtureIdentity";

pub struct World {
    pub dir: tempfile::TempDir,
    pub bin: PathBuf,
    pub state: PathBuf,
    pub rad_home: PathBuf,
    pub newsroom: PathBuf,
    pub config: PathBuf,
    pub seed: Seed,
    pub target: Target,
    pub authority: Authority,
}

impl World {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let root = dir.path().to_path_buf();
        let bin = root.join("bin");
        fs::create_dir(&bin).expect("the private bin");
        let fakes = fakes();
        for name in ["codex", "claude", "rad", "ssh"] {
            std::os::unix::fs::symlink(&fakes, bin.join(name)).expect("a fake on PATH");
        }
        let git = gazette::bindings::find_on_path("git", std::env::var_os("PATH").as_deref())
            .expect("git is installed");
        std::os::unix::fs::symlink(git, bin.join("git")).expect("git on PATH");
        let state = root.join("state");
        fs::create_dir(&state).expect("the fake state");
        fs::create_dir(root.join("home")).expect("a home");
        let rad_home = root.join("radicle");
        gazette_fakes::rad::write_profile(&rad_home, DID, "Gazette");
        let authority = Authority::create(&root);
        let seed = Seed::start(root.join("seed"));
        let target = Target::start(root.join("target"), &authority);
        let world = Self {
            newsroom: root.join("newsroom"),
            config: root.join("gazette.toml"),
            dir,
            bin,
            state,
            rad_home,
            seed,
            target,
            authority,
        };
        world.write_config(&world.config_text());
        world
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn config_text(&self) -> String {
        format!(
            "[seed]\nbase_url = \"{}\"\nnode_id = \"{NODE_ID}\"\n\n[identity]\nrad_home = \"{}\"\npublic_key = \"{DID}\"\nalias = \"Gazette\"\n\n[newsroom]\npath = \"{}\"\n\n[publication]\npublic_base_url = \"{}\"\nssh_destination = \"gazette-publication\"\n",
            self.seed.url(),
            self.rad_home.display(),
            self.newsroom.display(),
            self.target.url(),
        )
    }

    pub fn write_config(&self, text: &str) {
        fs::write(&self.config, text).expect("the configuration is written");
    }

    pub fn config(&self) -> gazette::config::Config {
        gazette::config::load(&self.config).expect("the world's configuration parses")
    }

    /// The variables a fake needs, for a launch made by library code.
    pub fn fake_env(&self) -> Vec<(OsString, OsString)> {
        vec![
            ("PATH".into(), self.bin.clone().into_os_string()),
            (gazette_fakes::STATE.into(), self.state.clone().into_os_string()),
            (gazette_fakes::TARGET.into(), self.target.root.clone().into_os_string()),
        ]
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(GAZETTE);
        command
            .args(args)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", self.root().join("home"))
            .env("SSL_CERT_FILE", &self.authority.certificate)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(gazette_fakes::STATE, &self.state)
            .env(gazette_fakes::TARGET, &self.target.root);
        command
    }

    pub fn gazette(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("gazette runs")
    }

    fn config_arg(&self) -> &str {
        self.config.to_str().expect("a UTF-8 path")
    }

    pub fn cycle(&self, id: &str) -> Output {
        self.gazette(&["cycle", "--config", self.config_arg(), "--cycle", id])
    }

    pub fn spawn_cycle(&self, id: &str) -> Child {
        self.command(&["cycle", "--config", self.config_arg(), "--cycle", id])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("gazette starts")
    }

    /// Replaces the fake harness's plan and restarts its launch counts.
    pub fn plan(&self, plan: Value) {
        fs::write(self.state.join(gazette_fakes::harness::PLAN), plan.to_string()).expect("the plan is written");
        let _ = fs::remove_file(self.state.join("counts.json"));
    }

    pub fn faults(&self, faults: Value) {
        fs::write(self.state.join(gazette_fakes::host::FAULTS), faults.to_string()).expect("faults are written");
    }

    fn lines(&self, name: &str) -> Vec<Value> {
        fs::read_to_string(self.state.join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a journal line is JSON"))
            .collect()
    }

    pub fn launches(&self) -> Vec<Value> {
        self.lines(gazette_fakes::harness::JOURNAL)
    }

    pub fn tasks(&self) -> Vec<String> {
        self.launches().iter().map(|launch| launch["task"].as_str().unwrap_or_default().to_string()).collect()
    }

    pub fn prompts(&self, task: &str) -> Vec<String> {
        self.launches()
            .iter()
            .filter(|launch| launch["task"] == task)
            .map(|launch| launch["prompt"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    pub fn prompt(&self, task: &str) -> String {
        self.prompts(task).pop().unwrap_or_else(|| panic!("{task} was never launched"))
    }

    pub fn activations(&self) -> usize {
        self.lines("ssh.jsonl").iter().filter(|call| call["words"][1] == "activate").count()
    }

    pub fn read(&self, relative: &str) -> Vec<u8> {
        fs::read(self.newsroom.join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
    }

    pub fn record(&self) -> Value {
        serde_json::from_slice(&self.read("record.json")).expect("the record is JSON")
    }

    pub fn result(&self, cycle: &str) -> Value {
        serde_json::from_slice(&self.read(&format!("cycles/{cycle}.json"))).expect("a cycle result is JSON")
    }

    /// Lets every fake agent waiting in `wait` mode continue.
    pub fn release_agents(&self) {
        fs::write(self.state.join(gazette_fakes::harness::RELEASE), "").expect("agents are released");
    }

    pub fn wait_for_state(&self, name: &str) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !self.state.join(name).exists() {
            assert!(Instant::now() < deadline, "{name} never appeared");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn agent_pid(&self, task: &str) -> i32 {
        fs::read_to_string(self.state.join(format!("{task}.pid")))
            .expect("the waiting agent saved its pid")
            .trim()
            .parse()
            .expect("a pid")
    }

    pub fn https_client(&self) -> reqwest::blocking::Client {
        let pem = fs::read(&self.authority.certificate).expect("the test certificate");
        reqwest::blocking::Client::builder()
            .add_root_certificate(reqwest::Certificate::from_pem(&pem).expect("a PEM certificate"))
            .build()
            .expect("an HTTPS client")
    }

    pub fn public(&self, path: &str) -> (u16, Vec<u8>) {
        let response = self.https_client().get(format!("{}/{path}", self.target.url())).send().expect("the site answers");
        let status = response.status().as_u16();
        (status, response.bytes().expect("a body").to_vec())
    }

    pub fn craft_log(&self) -> Vec<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.newsroom.join("craft"))
            .args(["log", "--format=%s"])
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&output.stdout).lines().map(String::from).collect()
    }
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn succeeded(output: &Output) -> &Output {
    assert!(output.status.success(), "gazette failed: {}", stderr(output));
    output
}

pub fn kill(pid: i32, signal: &str) {
    Command::new("kill").args([signal, "--", &pid.to_string()]).status().expect("kill runs");
}

pub fn wait_exit(child: &mut Child, limit: Duration) -> ExitStatus {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().expect("the child can be waited for") {
            return status;
        }
        assert!(Instant::now() < deadline, "gazette did not exit in time");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Builds the `gazette-fakes` binary once per test binary and returns its path.
fn fakes() -> PathBuf {
    static FAKES: OnceLock<PathBuf> = OnceLock::new();
    FAKES
        .get_or_init(|| {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let output = Command::new(env!("CARGO"))
                .args(["build", "--quiet", "-p", "gazette-fakes", "--bin", "gazette-fakes", "--message-format=json"])
                .current_dir(&workspace)
                .output()
                .expect("cargo runs");
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter(|message| message["reason"] == "compiler-artifact" && message["target"]["name"] == "gazette-fakes")
                .find_map(|message| message["executable"].as_str().map(PathBuf::from))
                .expect("cargo reports the fakes executable")
        })
        .clone()
}
```

`crates/gazette/tests/world.rs`:

```rust
mod support;

use support::{DID, World, succeeded};

#[test]
fn the_world_puts_the_fakes_and_git_on_a_private_path() {
    let world = World::new();
    for name in ["codex", "claude", "rad", "ssh", "git"] {
        assert!(world.bin.join(name).exists(), "{name}");
    }
    let rad = std::process::Command::new(world.bin.join("rad"))
        .args(["self", "--did"])
        .env("RAD_HOME", &world.rad_home)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&rad.stdout).trim(), DID);
    succeeded(&world.gazette(&["--help"]));
    assert_eq!(world.config().node_id, gazette_fakes::seed::NODE_ID);
}
```

- [ ] **Step 10: Run the smoke test**

Run: `cargo test -p gazette --test world && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 11: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gazette-fakes crates/gazette
git commit -m "Add fakes for every edge of the gazette binary and the guarantee harness"
```

---
### Task 9: The record, founding, the marker and the lock

**Files:**
- Create: `crates/gazette/src/record.rs`, `crates/gazette/src/newsroom.rs`, `crates/gazette/src/craft.rs`, `crates/gazette/src/git.rs`, `crates/gazette/src/http.rs`, `crates/gazette/tests/newsroom_lib.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod craft; pub mod git; pub mod http; pub mod newsroom; pub mod record;`)

**Interfaces:**
- Consumes: `Store`, `Ref`, `Config`, `CycleId`, `StoryId`, `Round`, `Role`, `doctrine::craft`, `json`.
- Produces:
  - `gazette::record::{Record, ActiveCycle, Invocation, TaskResult, Stage, Observed, Pitches, Assigned, Reported, Written, Checked, SendBack, Outcome, Delivery, DeliveryStatus, CycleResult}` exactly as in Step 3 (all `Clone, Debug, PartialEq, Serialize, Deserialize`, `deny_unknown_fields`).
  - `Record::unresolved_delivery(&self) -> Option<&Delivery>`; `ActiveCycle::new(CycleId) -> ActiveCycle` (starts at `Stage::Observing {}`; Task 15 moves the start to `Corrections`); `Outcome::as_str()`; `DeliveryStatus: Display` (`pending`, `uncertain`, `blocked`, `delivered`).
  - `gazette::newsroom::{Newsroom, FORMAT = "gazette-newsroom/1", read_record(&Path) -> Result<Record>, check_seed(&Config) -> Result<()>}` — `Newsroom::open_or_found(&Config) -> Result<Newsroom>`, `Newsroom::open(&Path) -> Result<Newsroom>`, `store(&self) -> &Store`, `root(&self) -> &Path`, `record(&self) -> &Record`, `save(&mut self, Record) -> Result<()>`, `update(&mut self, impl FnOnce(&mut Record)) -> Result<()>`, `active(&self) -> Result<&ActiveCycle>`.
  - `gazette::git::{git(dir, &[&str]) -> Result<Vec<u8>>, git_with(dir, &[&str], env: &[(&str, &OsStr)], stdin: Option<&[u8]>) -> Result<Vec<u8>>}` — every call carries `-c user.name=Gazette -c user.email=gazette@weforge.build -c maintenance.auto=false -c gc.auto=0`, so no background git process outlives a call.
  - `gazette::craft::{seed(craft_dir: &Path) -> Result<()>, text(newsroom_root: &Path, Role) -> Result<String>}`.
  - `gazette::http::{client() -> Result<reqwest::blocking::Client>, get(&Client, url: &str) -> Result<Fetched, String>, Fetched { status: u16, body: Vec<u8> }}` (20-second timeout).

The newsroom layout: `newsroom.json` (the marker), `record.json`,
`.gazette.lock`, `craft/` (a Git repository), `beats/`, `sources/`,
`baselines/`, `evidence/`, `publications/`, `corrections/`, `cycles/`, `work/`
and `coverage.json`. Gazette founds a newsroom only at a missing path or an
empty directory: it checks that the seed's `/api/v1/node` reports the
configured node ID, takes a founding lock beside the target
(`.<name>.gazette-founding.lock`), builds the newsroom in
`.<name>.gazette-founding`, seeds the craft repository with one commit
(`Founding craft`) of the five role files, writes coverage, the record and last
the marker, syncs the tree and renames it into place. Any other directory
without the marker, or with another format, is refused with the instruction to
configure a new newsroom path.

- [ ] **Step 1: Write the failing tests**

`crates/gazette/tests/newsroom_lib.rs`:

```rust
mod support;

use gazette::doctrine;
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveCycle, Record};
use gazette::roles::Role;
use serde_json::{Value, json};
use std::fs;
use support::World;

fn json_at(path: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn founding_builds_a_marked_newsroom_with_one_craft_commit() {
    let world = World::new();
    let newsroom = Newsroom::open_or_found(&world.config()).unwrap();
    assert_eq!(json_at(&world.newsroom.join("newsroom.json")), json!({"format": "gazette-newsroom/1"}));
    assert_eq!(newsroom.record(), &Record::default());
    assert_eq!(json_at(&world.newsroom.join("coverage.json")), json!({"stories": []}));
    assert_eq!(world.craft_log(), ["Founding craft"]);
    for role in Role::ALL {
        let file = world.newsroom.join("craft").join(format!("{}.md", role.name()));
        assert_eq!(fs::read_to_string(file).unwrap(), doctrine::craft(role));
    }
    for directory in ["beats", "sources", "baselines", "evidence", "publications", "corrections", "cycles", "work"] {
        assert!(world.newsroom.join(directory).is_dir(), "{directory}");
    }
    let leftovers: Vec<_> = fs::read_dir(world.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".gazette-founding"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn founding_accepts_an_existing_empty_directory() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    Newsroom::open_or_found(&world.config()).unwrap();
    assert!(world.newsroom.join("newsroom.json").is_file());
}

#[test]
fn a_directory_without_the_marker_is_refused() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    fs::write(world.newsroom.join("notes.txt"), "mine").unwrap();
    let error = Newsroom::open_or_found(&world.config()).err().unwrap().to_string();
    assert!(error.contains("is not a Gazette newsroom"), "{error}");
    assert!(error.contains("configure a new newsroom path"), "{error}");
    assert_eq!(fs::read_to_string(world.newsroom.join("notes.txt")).unwrap(), "mine");
}

#[test]
fn a_newsroom_of_another_format_is_refused() {
    let world = World::new();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    fs::write(world.newsroom.join("newsroom.json"), r#"{"format": "gazette-newsroom/0"}"#).unwrap();
    assert!(Newsroom::open(&world.newsroom).is_err());
}

#[test]
fn founding_is_refused_when_the_seed_reports_another_node() {
    let world = World::new();
    world.seed.update(|state| state.node_id = "z6MkSomeOtherNode".into());
    let error = Newsroom::open_or_found(&world.config()).err().unwrap().to_string();
    assert!(error.contains("z6MkSomeOtherNode"), "{error}");
    assert!(!world.newsroom.exists());
}

#[test]
fn a_second_command_is_refused_while_the_lock_is_held() {
    let world = World::new();
    let first = Newsroom::open_or_found(&world.config()).unwrap();
    let error = Newsroom::open(&world.newsroom).err().unwrap().to_string();
    assert_eq!(error, "an in-flight Gazette command holds the newsroom lock");
    drop(first);
    Newsroom::open(&world.newsroom).unwrap();
}

#[test]
fn a_second_founding_is_refused_while_the_founding_lock_is_held() {
    let world = World::new();
    let lock = fs::File::create(world.root().join(".newsroom.gazette-founding.lock")).unwrap();
    lock.try_lock().unwrap();
    let error = Newsroom::open_or_found(&world.config()).err().unwrap().to_string();
    assert!(error.contains("founding"), "{error}");
}

#[test]
fn the_record_survives_a_save_and_a_reopen() {
    let world = World::new();
    let mut newsroom = Newsroom::open_or_found(&world.config()).unwrap();
    newsroom.update(|record| record.cycle = Some(ActiveCycle::new("2026-10-01".parse().unwrap()))).unwrap();
    drop(newsroom);
    let reopened = Newsroom::open(&world.newsroom).unwrap();
    assert_eq!(reopened.active().unwrap().id.as_str(), "2026-10-01");
    assert_eq!(gazette::newsroom::read_record(&world.newsroom).unwrap(), *reopened.record());
}

#[test]
fn a_record_that_does_not_parse_is_refused_as_a_whole() {
    let world = World::new();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    fs::write(world.newsroom.join("record.json"), r#"{"cycle": null, "publication": null, "last_receipt": null, "extra": 1}"#).unwrap();
    let error = Newsroom::open(&world.newsroom).err().unwrap().to_string();
    assert!(error.contains("extra"), "{error}");
}

#[test]
fn craft_text_reads_the_committed_role_file() {
    let world = World::new();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    assert_eq!(gazette::craft::text(&world.newsroom, Role::Writer).unwrap(), doctrine::craft(Role::Writer));
}
```

In `record.rs`, a round-trip test:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    #[test]
    fn a_stage_round_trips_with_the_facts_it_needs() {
        let observed = Observed { baseline: r("baselines/b.json"), comparison: r("work/c/changes/x.json") };
        let stage = Stage::Meeting {
            observed,
            round: Round::Second,
            pitches: Pitches { output: r("work/c/tasks/reporter-pitch-2/attempt-1/output"), files: vec!["a.md".into()] },
            first_note: Some(r("work/c/tasks/editor-meeting-1/attempt-1/output/meeting.md")),
        };
        let bytes = crate::json::to_bytes(&stage);
        assert!(String::from_utf8_lossy(&bytes).contains("\"stage\": \"meeting\""));
        assert_eq!(serde_json::from_slice::<Stage>(&bytes).unwrap(), stage);
        assert!(serde_json::from_str::<Stage>(r#"{"stage":"observing","x":1}"#).is_err());
        assert!(serde_json::from_str::<Stage>(r#"{"stage":"meeting"}"#).is_err());
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test newsroom_lib`
Expected: FAIL to compile — `gazette::newsroom`, `gazette::record` and `gazette::craft` do not exist.

- [ ] **Step 3: Implement `record.rs`**

```rust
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
        self.publication.as_ref().filter(|delivery| delivery.status != DeliveryStatus::Delivered)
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
        Self { id, stage: Stage::Observing {}, invocation: None, tasks: BTreeMap::new() }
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
    Observing {},
    Pitching { observed: Observed, round: Round, challenge: Option<Ref> },
    Meeting { observed: Observed, round: Round, pitches: Pitches, first_note: Option<Ref> },
    Reporting { assigned: Assigned, round: Round, send_back: Option<SendBack> },
    Writing { reported: Reported, round: Round, send_back: Option<SendBack> },
    Standards { written: Written, round: Round, first_note: Option<Ref> },
    Finishing { checked: Checked, round: Round, first_note: Option<Ref> },
    Delivering { checked: Checked, finish: Ref, selection: Ref },
    Review { outcome: Outcome, observed: Option<Observed>, failure: Option<String> },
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
```

- [ ] **Step 4: Implement `git.rs`, `http.rs` and `craft.rs`**

`git.rs`:

```rust
//! The `git` command line, with Gazette's commit identity on every call and
//! no automatic maintenance, so no git process outlives the call.

use crate::error::{Context, Error, Result};
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SETTINGS: [&str; 8] = [
    "-c",
    "user.name=Gazette",
    "-c",
    "user.email=gazette@weforge.build",
    "-c",
    "maintenance.auto=false",
    "-c",
    "gc.auto=0",
];

pub fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    git_with(dir, args, &[], None)
}

pub fn git_with(dir: &Path, args: &[&str], env: &[(&str, &OsStr)], stdin: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(SETTINGS)
        .args(args)
        .envs(env.iter().copied())
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(|| "git cannot be started".to_string())?;
    if let Some(bytes) = stdin {
        child
            .stdin
            .take()
            .expect("stdin is piped")
            .write_all(bytes)
            .context(|| format!("git {}", args.join(" ")))?;
    }
    let output = child.wait_with_output().context(|| format!("git {}", args.join(" ")))?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "git {} in {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}
```

`http.rs`:

```rust
//! The blocking HTTP client for the seed and the public site. HTTPS trusts the
//! system's roots, or the file named by `SSL_CERT_FILE`.

use crate::error::{Context, Result};
use std::time::Duration;

pub struct Fetched {
    pub status: u16,
    pub body: Vec<u8>,
}

pub fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .context(|| "the HTTP client cannot be built".to_string())
}

pub fn get(client: &reqwest::blocking::Client, url: &str) -> std::result::Result<Fetched, String> {
    let response = client.get(url).send().map_err(|error| error.to_string())?;
    let status = response.status().as_u16();
    let body = response.bytes().map_err(|error| error.to_string())?.to_vec();
    Ok(Fetched { status, body })
}
```

`craft.rs`:

```rust
//! The newsroom-owned craft repository: five role files in Git.

use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::git;
use crate::roles::Role;
use std::fs;
use std::path::Path;

/// Creates the repository with one founding commit of the five role files.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    for role in Role::ALL {
        fs::write(craft.join(format!("{}.md", role.name())), doctrine::craft(role))
            .context(|| format!("cannot write the {} craft", role.name()))?;
    }
    let files: Vec<String> = Role::ALL.iter().map(|role| format!("{}.md", role.name())).collect();
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(craft, &add)?;
    git(craft, &["commit", "--quiet", "-m", "Founding craft"])?;
    Ok(())
}

/// A role's craft at the repository's `HEAD`.
pub fn text(root: &Path, role: Role) -> Result<String> {
    let bytes = git(&root.join("craft"), &["show", &format!("HEAD:{}.md", role.name())])?;
    String::from_utf8(bytes).map_err(|_| Error::new(format!("the {} craft is not UTF-8", role.name())))
}
```

- [ ] **Step 5: Implement `newsroom.rs`**

```rust
//! Founding, the format marker, the lock and the one handle that writes the record.

use crate::config::Config;
use crate::craft;
use crate::error::{Context, Error, Result};
use crate::http;
use crate::json;
use crate::record::{ActiveCycle, Record};
use crate::store::{Ref, Store, sync_directory};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::Path;

pub const FORMAT: &str = "gazette-newsroom/1";
const LAYOUT: [&str; 8] = ["beats", "sources", "baselines", "evidence", "publications", "corrections", "cycles", "work"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    format: String,
}

/// A locked newsroom. Only this handle writes `record.json`.
pub struct Newsroom {
    store: Store,
    record: Record,
    _lock: File,
}

impl Newsroom {
    /// Opens the configured newsroom, founding it first at a missing path or
    /// an empty directory.
    pub fn open_or_found(config: &Config) -> Result<Self> {
        if vacant(&config.newsroom)? {
            check_seed(config)?;
            found(&config.newsroom)?;
        }
        Self::open(&config.newsroom)
    }

    pub fn open(path: &Path) -> Result<Self> {
        require_marker(path)?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(path.join(".gazette.lock"))
            .context(|| format!("cannot open the lock in {}", path.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(Error::new("an in-flight Gazette command holds the newsroom lock"));
            }
            Err(TryLockError::Error(error)) => {
                return Err(Error::new(format!("cannot lock {}: {error}", path.display())));
            }
        }
        let store = Store::new(path);
        let record = read_record_file(&store)?;
        Ok(Self { store, record, _lock: lock })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn root(&self) -> &Path {
        self.store.root()
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    /// Replaces `record.json` through a synced temporary file.
    pub fn save(&mut self, record: Record) -> Result<()> {
        self.store.replace_json(&Ref::new("record.json")?, &record)?;
        self.record = record;
        Ok(())
    }

    pub fn update(&mut self, change: impl FnOnce(&mut Record)) -> Result<()> {
        let mut record = self.record.clone();
        change(&mut record);
        self.save(record)
    }

    pub fn active(&self) -> Result<&ActiveCycle> {
        self.record.cycle.as_ref().ok_or_else(|| Error::new("no cycle is active"))
    }
}

/// Reads a newsroom's record without taking its lock.
pub fn read_record(path: &Path) -> Result<Record> {
    require_marker(path)?;
    read_record_file(&Store::new(path))
}

/// Confirms that the seed reports the configured node ID.
pub fn check_seed(config: &Config) -> Result<()> {
    #[derive(Deserialize)]
    struct Node {
        id: String,
    }
    let url = format!("{}/api/v1/node", config.seed_url);
    let fetched = http::get(&http::client()?, &url)
        .map_err(|problem| Error::new(format!("cannot verify the seed node at {url}: {problem}")))?;
    let node: Node = (fetched.status == 200)
        .then(|| serde_json::from_slice(&fetched.body).ok())
        .flatten()
        .ok_or_else(|| Error::new(format!("{url} did not describe a seed node")))?;
    if node.id != config.node_id {
        return Err(Error::new(format!(
            "the seed at {} is node {}, not the configured {}",
            config.seed_url, node.id, config.node_id
        )));
    }
    Ok(())
}

fn read_record_file(store: &Store) -> Result<Record> {
    let bytes = store.read(&Ref::new("record.json")?)?;
    json::parse(&bytes, "record.json")
        .map_err(|problem| Error::new(format!("newsroom {}: {problem}", store.root().display())))
}

fn vacant(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(Error::new(format!("cannot inspect {}: {error}", path.display()))),
        Ok(meta) if meta.is_dir() => Ok(fs::read_dir(path)
            .context(|| format!("cannot read {}", path.display()))?
            .next()
            .is_none()),
        Ok(_) => Ok(false),
    }
}

fn require_marker(path: &Path) -> Result<()> {
    let refuse = || {
        Error::new(format!(
            "{} is not a Gazette newsroom ({FORMAT}); configure a new newsroom path",
            path.display()
        ))
    };
    let bytes = Store::new(path).read(&Ref::new("newsroom.json")?).map_err(|_| refuse())?;
    let marker: Marker = serde_json::from_slice(&bytes).map_err(|_| refuse())?;
    if marker.format != FORMAT {
        return Err(refuse());
    }
    Ok(())
}

fn found(target: &Path) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| Error::new("the newsroom path has no parent directory"))?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::new("the newsroom path does not end in a UTF-8 name"))?;
    fs::create_dir_all(parent).context(|| format!("cannot create {}", parent.display()))?;
    let lock = File::create(parent.join(format!(".{name}.gazette-founding.lock")))
        .context(|| "cannot create the founding lock".to_string())?;
    if lock.try_lock().is_err() {
        return Err(Error::new("another Gazette command is founding this newsroom"));
    }
    if !vacant(target)? {
        return Ok(());
    }
    let staging = parent.join(format!(".{name}.gazette-founding"));
    if fs::symlink_metadata(&staging).is_ok() {
        fs::remove_dir_all(&staging).context(|| format!("cannot clear {}", staging.display()))?;
    }
    fs::create_dir(&staging).context(|| format!("cannot create {}", staging.display()))?;
    if let Err(error) = build(&staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    fs::rename(&staging, target).context(|| format!("cannot move the new newsroom to {}", target.display()))?;
    sync_directory(parent)
}

fn build(staging: &Path) -> Result<()> {
    for directory in LAYOUT {
        fs::create_dir(staging.join(directory)).context(|| format!("cannot create {directory}"))?;
    }
    fs::create_dir(staging.join("craft")).context(|| "cannot create craft".to_string())?;
    craft::seed(&staging.join("craft"))?;
    let store = Store::new(staging);
    store.replace_json(&Ref::new("coverage.json")?, &serde_json::json!({"stories": []}))?;
    store.replace_json(&Ref::new("record.json")?, &Record::default())?;
    store.replace_json(&Ref::new("newsroom.json")?, &Marker { format: FORMAT.into() })?;
    sync_tree(staging)
}

fn sync_tree(path: &Path) -> Result<()> {
    for entry in fs::read_dir(path).context(|| format!("cannot read {}", path.display()))? {
        let entry = entry.context(|| format!("cannot read {}", path.display()))?;
        let kind = entry.file_type().context(|| "cannot inspect a new file".to_string())?;
        if kind.is_dir() {
            sync_tree(&entry.path())?;
        } else if kind.is_file() {
            match File::open(entry.path()).and_then(|file| file.sync_all()) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(Error::new(format!("cannot sync {}: {error}", entry.path().display()))),
            }
        }
    }
    sync_directory(path)
}
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Found marked newsrooms with a typed record and a single lock"
```

---

### Task 10: Observation and comparison

**Files:**
- Create: `crates/gazette/src/observe/mod.rs`, `crates/gazette/src/observe/compare.rs`, `crates/gazette/tests/observation.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod observe;`)

**Interfaces:**
- Consumes: `Config`, `Store`, `Ref`, `git::git`, `http::{get, Fetched}`, `json`.
- Produces:
  - `gazette::observe::{Baseline, Manifest, SeedIdentity, Captured, Repository, Membership, Head, Retrieval, RetrievalOutcome, Activity, Gap, MAX_PAGES}` as in Step 3.
  - `observe::capture(&Config, &Store, &reqwest::blocking::Client) -> Result<Ref>` — writes `baselines/<sha256>.json` and returns its reference.
  - `observe::read_baseline(&Store, &Ref) -> Result<Baseline>` — checks the name, the content hash and every evidence file's hash.
  - `observe::baselines(&Store) -> Result<Vec<Ref>>`.
  - `observe::valid_rid(&str) -> bool`.
  - `gazette::observe::compare::{Comparison, Mode, Change, RepositoryChange, HeadsChange, ActivityChange, Gaps, LIMITS}` and `observe::compare(&Store, current: &Ref) -> Result<Comparison>`.

A baseline records what the seed showed and what it could not show:
`GET /api/v1/node`, `/api/v1/nodes/<nid>/inventory`,
`/api/v1/node/policies/repos` and `/api/v1/repos?show=all&perPage=100&page=N`
until a short page; for each repository named anywhere, a mirror fetch of
`<seed>/<rid>.git` with `+refs/*:refs/*` and `--prune` into `sources/<rid>` and
the author and committer dates of each listed head; each repository's issues
and patches with `status=all`, page by page. Every response body is retained at
`evidence/<sha256>`. Gaps are explicit. A failure of the node, inventory,
policy or listing requests — or a listing that does not end within
`MAX_PAGES` — yields a baseline marked unusable with the blocker. The baseline
is named by the SHA-256 of its manifest's stored JSON.

- [ ] **Step 1: Write the failing tests**

Unit tests at the end of `observe/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_ids_are_rad_z_and_base58_of_twenty_bytes() {
        assert!(valid_rid("rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5"));
        for bad in ["", "rad:z", "z3gqcJUoA1n9HaHKufZs5FCSGazv5", "rad:z3gqcJUo", "rad:z0OIl", "rad:not-a-repository"] {
            assert!(!valid_rid(bad), "{bad}");
        }
    }

    #[test]
    fn head_refs_and_object_ids_are_checked() {
        assert!(head_ref("refs/heads/main"));
        for bad in ["refs/tags/v1", "refs/heads/", "refs/heads/.x", "refs/heads/a..b", "refs/heads/a b", "refs/heads/x.lock"] {
            assert!(!head_ref(bad), "{bad}");
        }
        assert!(object_id(&"a".repeat(40)));
        assert!(!object_id(&"A".repeat(40)));
        assert!(!object_id("abc"));
    }

    #[test]
    fn listed_activity_counts_come_from_either_place_a_listing_reports_them() {
        let item = serde_json::json!({
            "issues": {"open": 2, "closed": 1},
            "payloads": {"xyz.radicle.project": {"meta": {"issues": {"open": 3}, "patches": {}}}}
        });
        assert_eq!(listed_counts(&item, "issues"), [3, 3]);
        assert!(listed_counts(&item, "patches").is_empty());
    }
}
```

`crates/gazette/tests/observation.rs`:

```rust
mod support;

use gazette::newsroom::Newsroom;
use gazette::observe::compare::{Change, Mode};
use gazette::observe::{self, Gap, RetrievalOutcome};
use gazette_fakes::seed::RID;
use serde_json::json;
use std::process::Command;
use support::World;

fn open(world: &World) -> (gazette::config::Config, Newsroom) {
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    (config, newsroom)
}

fn capture(config: &gazette::config::Config, newsroom: &Newsroom) -> gazette::store::Ref {
    observe::capture(config, newsroom.store(), &gazette::http::client().unwrap()).unwrap()
}

#[test]
fn a_usable_baseline_mirrors_each_repository_and_dates_its_heads() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let reference = capture(&config, &newsroom);
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    let manifest = &baseline.manifest;
    assert!(manifest.usable);
    assert!(manifest.gaps.is_empty(), "{:?}", manifest.gaps);
    let repository = &manifest.repositories[RID];
    assert_eq!(repository.retrieval.outcome, RetrievalOutcome::Fetched);
    assert_eq!(repository.retrieval.heads["refs/heads/main"], head);
    assert_eq!(repository.heads[0].commit, head);
    assert!(repository.heads[0].authored_at.is_some());
    assert!(repository.activity["issues"].complete);
    let mirrored = Command::new("git")
        .arg("-C")
        .arg(world.newsroom.join("sources").join(RID))
        .args(["cat-file", "-e", &format!("{head}^{{commit}}")])
        .status()
        .unwrap();
    assert!(mirrored.success());
    for response in &manifest.responses {
        assert!(newsroom.store().exists(&response.evidence).unwrap());
    }
    assert_eq!(reference.as_str(), format!("baselines/{}.json", baseline.id));
}

#[test]
fn a_failed_listing_marks_the_baseline_unusable() {
    let world = World::new();
    world.seed.update(|state| state.failing.push("/api/v1/repos".into()));
    let (config, newsroom) = open(&world);
    let baseline = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom)).unwrap();
    assert!(!baseline.manifest.usable);
    assert!(baseline.manifest.blocker.unwrap().contains("503"));
}

#[test]
fn a_listing_that_never_ends_is_cut_off() {
    let world = World::new();
    world.seed.update(|state| state.endless_listing = true);
    let (config, newsroom) = open(&world);
    let baseline = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom)).unwrap();
    assert!(!baseline.manifest.usable);
    assert!(baseline.manifest.blocker.unwrap().contains("1000 pages"));
    assert_eq!(baseline.manifest.responses.len(), 3 + observe::MAX_PAGES);
}

#[test]
fn disagreements_and_missing_activity_are_recorded_as_gaps() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.policies = json!([]);
        state.inventory.as_array_mut().unwrap().push(json!("rad:not-a-repository"));
        state.failing.push(format!("/api/v1/repos/{RID}/patches"));
        state.listing[0][0]["issues"] = json!({"open": 2});
    });
    let (config, newsroom) = open(&world);
    let manifest = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom)).unwrap().manifest;
    let gaps = &manifest.gaps;
    assert!(gaps.iter().any(|gap| matches!(gap, Gap::MembershipDisagreement { rid, .. } if rid == RID)), "{gaps:?}");
    assert!(gaps.iter().any(|gap| matches!(gap, Gap::InvalidRepositoryId { source, .. } if source == "inventory")));
    assert!(gaps.iter().any(|gap| matches!(gap, Gap::ActivityUnavailable { activity, .. } if activity == "patches")));
    assert!(gaps.iter().any(|gap| matches!(gap, Gap::ActivityCountMismatch { activity, listed: 2, returned: 0, .. } if activity == "issues")));
    assert!(!manifest.repositories[RID].activity["issues"].complete);
}

#[test]
fn reading_back_checks_every_evidence_hash() {
    let world = World::new();
    let (config, newsroom) = open(&world);
    let reference = capture(&config, &newsroom);
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    let evidence = newsroom.store().path(&baseline.manifest.responses[0].evidence);
    std::fs::write(evidence, b"tampered").unwrap();
    let error = observe::read_baseline(newsroom.store(), &reference).unwrap_err().to_string();
    assert!(error.contains("evidence"), "{error}");
}

#[test]
fn a_comparison_pairs_the_latest_earlier_usable_baseline() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let first = capture(&config, &newsroom);
    let initial = observe::compare(newsroom.store(), &first).unwrap();
    assert_eq!(initial.mode, Mode::InitialSurvey);
    assert_eq!(initial.repositories[0].membership, Change::InitiallyObserved);
    assert_eq!(initial.gaps.previous, None);
    world.seed.commit(RID);
    let second = capture(&config, &newsroom);
    let changed = observe::compare(newsroom.store(), &second).unwrap();
    assert_eq!(changed.mode, Mode::Comparison);
    assert_eq!(changed.previous.as_ref(), Some(&first));
    assert_eq!(changed.repositories[0].membership, Change::Unchanged);
    assert_eq!(changed.repositories[0].heads.comparison, Change::Changed);
    let third = capture(&config, &newsroom);
    let steady = observe::compare(newsroom.store(), &third).unwrap();
    assert_eq!(steady.previous.as_ref(), Some(&second));
    assert_eq!(steady.repositories[0].heads.comparison, Change::Unchanged);
    assert!(steady.limits.contains("not event dates"));
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test observation`
Expected: FAIL to compile — `gazette::observe` does not exist.

- [ ] **Step 3: Implement `observe/mod.rs`**

```rust
//! Observation of the configured seed: what it showed and what it could not
//! show, retained as evidence and summarized in a baseline.

pub mod compare;

pub use compare::compare;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::git::git;
use crate::http;
use crate::json;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use time::OffsetDateTime;

/// A listing that has not ended after this many pages is cut off.
pub const MAX_PAGES: usize = 1000;
const PAGE: usize = 100;

/// A stored baseline: its ID is the SHA-256 of the manifest's stored JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub id: String,
    pub manifest: Manifest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub seed: SeedIdentity,
    pub usable: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ended_at: OffsetDateTime,
    pub responses: Vec<Captured>,
    pub repositories: BTreeMap<String, Repository>,
    pub gaps: Vec<Gap>,
    pub blocker: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedIdentity {
    pub base_url: String,
    pub node_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {
    pub url: String,
    pub status: u16,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    pub evidence: Ref,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub membership: Membership,
    pub heads: Vec<Head>,
    pub retrieval: Retrieval,
    /// `issues` and `patches`.
    pub activity: BTreeMap<String, Activity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub inventory: bool,
    pub policy: bool,
    pub listing: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub name: String,
    pub commit: String,
    /// The listing response that named this head.
    pub evidence: Ref,
    pub authored_at: Option<String>,
    pub committed_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retrieval {
    pub outcome: RetrievalOutcome,
    pub source: Option<Ref>,
    /// The mirror's heads after the fetch.
    pub heads: BTreeMap<String, String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrievalOutcome {
    Fetched,
    FetchedWithGaps,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activity {
    pub complete: bool,
    pub returned: u64,
    /// The SHA-256 of each page's retained response.
    pub responses: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Gap {
    InvalidRepositoryId { source: String, value: Value },
    InvalidRepositoryEntry { source: String, value: Value },
    MembershipDisagreement { rid: String, membership: Membership },
    HeadChangedDuringCollection { rid: String, name: String, commits: Vec<String> },
    InvalidHeadRef { rid: String, name: String, commit: Value },
    RetrievalFailed { rid: String, error: String },
    HeadNotRetrieved { rid: String, name: String, commit: String },
    ActivityUnavailable { rid: String, activity: String, url: String, error: String },
    ActivityCountMismatch { rid: String, activity: String, listed: u64, returned: u64 },
}

/// Observes the seed and writes a baseline, usable or not.
pub fn capture(config: &Config, store: &Store, client: &reqwest::blocking::Client) -> Result<Ref> {
    let started_at = OffsetDateTime::now_utc();
    let mut capture = Capture { config, store, client, responses: Vec::new(), gaps: Vec::new() };
    let (repositories, blocker) = match capture.surface()? {
        Ok(surface) => (capture.repositories(&surface)?, None),
        Err(blocker) => (BTreeMap::new(), Some(blocker)),
    };
    let manifest = Manifest {
        seed: SeedIdentity { base_url: config.seed_url.clone(), node_id: config.node_id.clone() },
        usable: blocker.is_none(),
        started_at,
        ended_at: OffsetDateTime::now_utc(),
        responses: capture.responses,
        repositories,
        gaps: capture.gaps,
        blocker,
    };
    let id = json::sha256_hex(&json::to_bytes(&manifest));
    let reference = Ref::new(format!("baselines/{id}.json"))?;
    store.write_json_once(&reference, &Baseline { id, manifest })?;
    Ok(reference)
}

/// Reads a baseline back, checking its name, its content hash and the hash of
/// every evidence file it cites.
pub fn read_baseline(store: &Store, reference: &Ref) -> Result<Baseline> {
    let stem = reference
        .as_str()
        .strip_prefix("baselines/")
        .and_then(|name| name.strip_suffix(".json"))
        .filter(|stem| stem.len() == 64 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
        .ok_or_else(|| Error::new(format!("{reference} does not name a baseline")))?;
    let baseline: Baseline = store.read_json(reference)?;
    if baseline.id != stem || json::sha256_hex(&json::to_bytes(&baseline.manifest)) != stem {
        return Err(Error::new(format!("{reference} does not match its content")));
    }
    for response in &baseline.manifest.responses {
        let named = response.evidence.as_str() == format!("evidence/{}", response.sha256);
        let bytes = store.read(&response.evidence)?;
        if !named || json::sha256_hex(&bytes) != response.sha256 {
            return Err(Error::new(format!("{reference} cites evidence {} whose bytes changed", response.evidence)));
        }
    }
    Ok(baseline)
}

pub fn baselines(store: &Store) -> Result<Vec<Ref>> {
    store
        .list(&Ref::new("baselines")?)?
        .into_iter()
        .filter(|name| name.ends_with(".json"))
        .map(|name| Ref::new(format!("baselines/{name}")))
        .collect()
}

/// `rad:z` followed by base58 of 20 bytes that round-trips.
pub fn valid_rid(value: &str) -> bool {
    let Some(encoded) = value.strip_prefix("rad:z") else {
        return false;
    };
    bs58::decode(encoded)
        .into_vec()
        .is_ok_and(|bytes| bytes.len() == 20 && bs58::encode(&bytes).into_string() == encoded)
}

fn object_id(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn head_ref(value: &str) -> bool {
    value.starts_with("refs/heads/")
        && value.split('/').all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
        && !value.ends_with('.')
        && !value.contains("..")
        && !value.contains("@{")
        && !value.chars().any(|c| c.is_control() || " ~^:?*[\\".contains(c))
}

/// The issue or patch counts a listing entry reports, from either place it
/// may report them.
fn listed_counts(item: &Value, kind: &str) -> Vec<u64> {
    [item.get(kind), item.pointer(&format!("/payloads/xyz.radicle.project/meta/{kind}"))]
        .into_iter()
        .flatten()
        .filter_map(|counts| {
            let map = counts.as_object().filter(|map| !map.is_empty())?;
            map.values().map(Value::as_u64).sum::<Option<u64>>()
        })
        .collect()
}

struct Surface {
    inventory: Vec<Value>,
    policies: Vec<Value>,
    listing: Vec<(Value, Ref)>,
}

enum Fetch {
    Json(Value, Ref),
    Failed(String),
}

struct Capture<'a> {
    config: &'a Config,
    store: &'a Store,
    client: &'a reqwest::blocking::Client,
    responses: Vec<Captured>,
    gaps: Vec<Gap>,
}

impl Capture<'_> {
    /// Fetches `path` from the seed and retains the body as evidence.
    fn get(&mut self, path: &str) -> Result<Fetch> {
        let url = format!("{}{path}", self.config.seed_url);
        let requested_at = OffsetDateTime::now_utc();
        let fetched = match http::get(self.client, &url) {
            Ok(fetched) => fetched,
            Err(problem) => return Ok(Fetch::Failed(format!("{url}: {problem}"))),
        };
        let sha256 = json::sha256_hex(&fetched.body);
        let evidence = Ref::new(format!("evidence/{sha256}"))?;
        self.store.write_once(&evidence, &fetched.body)?;
        self.responses.push(Captured {
            url: url.clone(),
            status: fetched.status,
            requested_at,
            captured_at: OffsetDateTime::now_utc(),
            evidence: evidence.clone(),
            sha256,
        });
        if fetched.status != 200 {
            return Ok(Fetch::Failed(format!("{url} returned HTTP {}", fetched.status)));
        }
        Ok(match serde_json::from_slice(&fetched.body) {
            Ok(value) => Fetch::Json(value, evidence),
            Err(_) => Fetch::Failed(format!("{url} did not return JSON")),
        })
    }

    fn array(&mut self, path: &str) -> Result<std::result::Result<(Vec<Value>, Ref), String>> {
        Ok(match self.get(path)? {
            Fetch::Json(Value::Array(items), evidence) => Ok((items, evidence)),
            Fetch::Json(..) => Err(format!("{}{path} is not a JSON array", self.config.seed_url)),
            Fetch::Failed(problem) => Err(problem),
        })
    }

    /// The node, inventory, policies and listing; any failure is a blocker.
    fn surface(&mut self) -> Result<std::result::Result<Surface, String>> {
        let node = match self.get("/api/v1/node")? {
            Fetch::Json(node, _) => node.get("id").and_then(Value::as_str).map(String::from),
            Fetch::Failed(problem) => return Ok(Err(problem)),
        };
        if node.as_deref() != Some(self.config.node_id.as_str()) {
            return Ok(Err(format!(
                "the seed reports node {}, not the configured {}",
                node.unwrap_or_default(),
                self.config.node_id
            )));
        }
        let inventory = match self.array(&format!("/api/v1/nodes/{}/inventory", self.config.node_id))? {
            Ok((items, _)) => items,
            Err(problem) => return Ok(Err(problem)),
        };
        let policies = match self.array("/api/v1/node/policies/repos")? {
            Ok((items, _)) => items,
            Err(problem) => return Ok(Err(problem)),
        };
        let mut listing = Vec::new();
        for page in 0..MAX_PAGES {
            match self.array(&format!("/api/v1/repos?show=all&perPage={PAGE}&page={page}"))? {
                Ok((items, evidence)) => {
                    let last = items.len() < PAGE;
                    listing.extend(items.into_iter().map(|item| (item, evidence.clone())));
                    if last {
                        return Ok(Ok(Surface { inventory, policies, listing }));
                    }
                }
                Err(problem) => return Ok(Err(problem)),
            }
        }
        Ok(Err(format!("the repository listing did not end within {MAX_PAGES} pages")))
    }

    fn repositories(&mut self, surface: &Surface) -> Result<BTreeMap<String, Repository>> {
        let inventory = self.collect(surface.inventory.iter(), "inventory", false);
        let policy = self.collect(surface.policies.iter(), "policy", true);
        let listed = self.collect(surface.listing.iter().map(|(item, _)| item), "listing", true);
        let all: BTreeSet<String> = inventory.iter().chain(&policy).chain(&listed).cloned().collect();
        let mut repositories = BTreeMap::new();
        for rid in all {
            let entries: Vec<&(Value, Ref)> = surface
                .listing
                .iter()
                .filter(|(item, _)| item.get("rid").and_then(Value::as_str) == Some(rid.as_str()))
                .collect();
            let membership = Membership {
                inventory: inventory.contains(&rid),
                policy: policy.contains(&rid),
                listing: listed.contains(&rid),
            };
            if !(membership.inventory && membership.policy && membership.listing) {
                self.gaps.push(Gap::MembershipDisagreement { rid: rid.clone(), membership });
            }
            let heads = self.heads(&rid, &entries);
            let (heads, retrieval) = self.retrieve(&rid, heads)?;
            let mut activity = BTreeMap::new();
            for kind in ["issues", "patches"] {
                activity.insert(kind.to_string(), self.activity(&rid, kind, &entries)?);
            }
            repositories.insert(rid, Repository { membership, heads, retrieval, activity });
        }
        Ok(repositories)
    }

    fn collect<'v>(&mut self, values: impl Iterator<Item = &'v Value>, source: &str, objects: bool) -> BTreeSet<String> {
        let mut accepted = BTreeSet::new();
        for value in values {
            let candidate = if objects {
                match value.as_object() {
                    Some(object) => object.get("rid").cloned().unwrap_or(Value::Null),
                    None => {
                        self.gaps.push(Gap::InvalidRepositoryEntry { source: source.into(), value: value.clone() });
                        continue;
                    }
                }
            } else {
                value.clone()
            };
            match candidate.as_str().filter(|rid| valid_rid(rid)) {
                Some(rid) => {
                    accepted.insert(rid.to_string());
                }
                None => self.gaps.push(Gap::InvalidRepositoryId { source: source.into(), value: candidate }),
            }
        }
        accepted
    }

    fn heads(&mut self, rid: &str, entries: &[&(Value, Ref)]) -> Vec<Head> {
        let mut heads: Vec<Head> = Vec::new();
        for (item, evidence) in entries {
            let Some(refs) = item.pointer("/refs/refs").and_then(Value::as_object) else {
                continue;
            };
            for (name, commit) in refs {
                match commit.as_str().filter(|commit| object_id(commit)) {
                    Some(commit) if head_ref(name) => {
                        if !heads.iter().any(|head| head.name == *name && head.commit == commit) {
                            heads.push(Head {
                                name: name.clone(),
                                commit: commit.to_string(),
                                evidence: evidence.clone(),
                                authored_at: None,
                                committed_at: None,
                            });
                        }
                    }
                    _ => self.gaps.push(Gap::InvalidHeadRef { rid: rid.into(), name: name.clone(), commit: commit.clone() }),
                }
            }
        }
        let names: BTreeSet<String> = heads.iter().map(|head| head.name.clone()).collect();
        for name in names {
            let commits: Vec<String> =
                heads.iter().filter(|head| head.name == name).map(|head| head.commit.clone()).collect();
            if commits.len() > 1 {
                self.gaps.push(Gap::HeadChangedDuringCollection { rid: rid.into(), name, commits });
            }
        }
        heads
    }

    fn retrieve(&mut self, rid: &str, mut heads: Vec<Head>) -> Result<(Vec<Head>, Retrieval)> {
        let source = Ref::new(format!("sources/{rid}"))?;
        let sources = self.store.path(&Ref::new("sources")?);
        let path = self.store.path(&source);
        let url = format!("{}/{rid}.git", self.config.seed_url);
        let fetched = (|| -> Result<BTreeMap<String, String>> {
            for checked in [&sources, &path] {
                if fs::symlink_metadata(checked).is_ok_and(|meta| meta.file_type().is_symlink()) {
                    return Err(Error::new(format!("{} is a symlink", checked.display())));
                }
            }
            if !path.exists() {
                git(&sources, &["init", "--quiet", "--bare", rid])?;
            }
            git(&path, &["fetch", "--quiet", "--prune", &url, "+refs/*:refs/*"])?;
            let listed = git(&path, &["for-each-ref", "--format=%(refname) %(objectname)", "refs/heads"])?;
            Ok(String::from_utf8_lossy(&listed)
                .lines()
                .filter_map(|line| line.split_once(' '))
                .map(|(name, commit)| (name.to_string(), commit.to_string()))
                .collect())
        })();
        let delivered = match fetched {
            Ok(delivered) => delivered,
            Err(error) => {
                self.gaps.push(Gap::RetrievalFailed { rid: rid.into(), error: error.to_string() });
                let retrieval = Retrieval {
                    outcome: RetrievalOutcome::Failed,
                    source: None,
                    heads: BTreeMap::new(),
                    error: Some(error.to_string()),
                };
                return Ok((heads, retrieval));
            }
        };
        let mut missing = false;
        for head in &mut heads {
            let dates = git(&path, &["show", "-s", "--format=%aI%x00%cI", "--end-of-options", &format!("{}^{{commit}}", head.commit)]);
            if let Ok(bytes) = dates {
                let text = String::from_utf8_lossy(&bytes);
                let mut parts = text.trim().split('\0');
                head.authored_at = parts.next().filter(|part| !part.is_empty()).map(String::from);
                head.committed_at = parts.next().filter(|part| !part.is_empty()).map(String::from);
            }
            if head.authored_at.is_none() || head.committed_at.is_none() {
                missing = true;
                self.gaps.push(Gap::HeadNotRetrieved { rid: rid.into(), name: head.name.clone(), commit: head.commit.clone() });
            }
        }
        let outcome = if missing { RetrievalOutcome::FetchedWithGaps } else { RetrievalOutcome::Fetched };
        Ok((heads, Retrieval { outcome, source: Some(source), heads: delivered, error: None }))
    }

    fn activity(&mut self, rid: &str, kind: &str, entries: &[&(Value, Ref)]) -> Result<Activity> {
        let mut activity = Activity { complete: false, returned: 0, responses: Vec::new() };
        let mut ended = false;
        for page in 0..MAX_PAGES {
            let path = format!("/api/v1/repos/{rid}/{kind}?status=all&perPage={PAGE}&page={page}");
            match self.array(&path)? {
                Ok((items, evidence)) => {
                    activity.responses.push(evidence.file_name().to_string());
                    activity.returned += u64::try_from(items.len()).expect("a page length fits in u64");
                    if items.len() < PAGE {
                        activity.complete = true;
                        ended = true;
                        break;
                    }
                }
                Err(error) => {
                    let url = format!("{}{path}", self.config.seed_url);
                    self.gaps.push(Gap::ActivityUnavailable { rid: rid.into(), activity: kind.into(), url, error });
                    ended = true;
                    break;
                }
            }
        }
        if !ended {
            self.gaps.push(Gap::ActivityUnavailable {
                rid: rid.into(),
                activity: kind.into(),
                url: format!("{}/api/v1/repos/{rid}/{kind}", self.config.seed_url),
                error: format!("the listing did not end within {MAX_PAGES} pages"),
            });
        }
        for (item, _) in entries {
            for listed in listed_counts(item, kind) {
                if listed != activity.returned {
                    activity.complete = false;
                    self.gaps.push(Gap::ActivityCountMismatch {
                        rid: rid.into(),
                        activity: kind.into(),
                        listed,
                        returned: activity.returned,
                    });
                }
            }
        }
        Ok(activity)
    }
}
```

- [ ] **Step 4: Implement `observe/compare.rs`**

```rust
//! Pairs a baseline with the latest earlier usable baseline from the same seed
//! and reports, for each repository, what the two observations show.

use super::{Baseline, Gap, Repository, baselines, read_baseline};
use crate::error::Result;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const LIMITS: &str = "Observation differences are not event dates. Stable refs or listings do not establish that nothing else happened.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub mode: Mode,
    pub current: Ref,
    pub previous: Option<Ref>,
    pub repositories: Vec<RepositoryChange>,
    pub gaps: Gaps,
    pub limits: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    InitialSurvey,
    Comparison,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    InitiallyObserved,
    NewlyObserved,
    NoLongerObserved,
    Unchanged,
    Changed,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryChange {
    pub rid: String,
    pub membership: Change,
    pub heads: HeadsChange,
    pub activity: BTreeMap<String, ActivityChange>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadsChange {
    pub previous: Option<Vec<(String, String)>>,
    pub current: Option<Vec<(String, String)>>,
    pub comparison: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityChange {
    pub previous: Vec<String>,
    pub current: Vec<String>,
    pub comparison: Change,
}

/// Both baselines' gaps; `previous` is `None` when no comparable prior
/// observation exists and prior territory is unknown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gaps {
    pub previous: Option<Vec<Gap>>,
    pub current: Vec<Gap>,
}

pub fn compare(store: &Store, current_ref: &Ref) -> Result<Comparison> {
    let current = read_baseline(store, current_ref)?;
    let mut previous: Option<(Ref, Baseline)> = None;
    for reference in baselines(store)? {
        if reference == *current_ref {
            continue;
        }
        let Ok(candidate) = read_baseline(store, &reference) else {
            continue;
        };
        let comparable = candidate.manifest.usable
            && candidate.manifest.seed == current.manifest.seed
            && candidate.manifest.ended_at <= current.manifest.started_at;
        let later = previous
            .as_ref()
            .is_none_or(|(known, best)| (candidate.manifest.ended_at, &reference) > (best.manifest.ended_at, known));
        if comparable && later {
            previous = Some((reference, candidate));
        }
    }
    let before = previous.as_ref().map(|(_, baseline)| &baseline.manifest.repositories);
    let after = &current.manifest.repositories;
    let rids: BTreeSet<&String> = after.keys().chain(before.into_iter().flat_map(BTreeMap::keys)).collect();
    let repositories = rids
        .into_iter()
        .map(|rid| change(rid, before.map(|repositories| repositories.get(rid)), after.get(rid)))
        .collect();
    Ok(Comparison {
        mode: if previous.is_some() { Mode::Comparison } else { Mode::InitialSurvey },
        current: current_ref.clone(),
        previous: previous.as_ref().map(|(reference, _)| reference.clone()),
        repositories,
        gaps: Gaps {
            previous: previous.as_ref().map(|(_, baseline)| baseline.manifest.gaps.clone()),
            current: current.manifest.gaps.clone(),
        },
        limits: LIMITS.into(),
    })
}

/// `before` is `None` without a previous baseline, `Some(None)` when the
/// previous baseline did not name the repository.
fn change(rid: &str, before: Option<Option<&Repository>>, after: Option<&Repository>) -> RepositoryChange {
    let membership = match (before, after) {
        (None, _) => Change::InitiallyObserved,
        (Some(None), _) => Change::NewlyObserved,
        (Some(Some(_)), None) => Change::NoLongerObserved,
        (Some(Some(prior)), Some(now)) if prior.membership == now.membership => Change::Unchanged,
        (Some(Some(_)), Some(_)) => Change::Changed,
    };
    let prior = before.flatten();
    let heads = HeadsChange {
        previous: prior.map(head_pairs),
        current: after.map(head_pairs),
        comparison: match (prior, after) {
            (Some(prior), Some(now)) if head_pairs(prior) == head_pairs(now) => Change::Unchanged,
            (Some(_), Some(_)) => Change::Changed,
            _ => Change::Unavailable,
        },
    };
    let activity = ["issues", "patches"]
        .into_iter()
        .map(|kind| {
            let was = prior.and_then(|repository| repository.activity.get(kind));
            let is = after.and_then(|repository| repository.activity.get(kind));
            let comparison = match (was, is) {
                (Some(was), Some(is)) if was.complete && is.complete => {
                    if was.responses == is.responses { Change::Unchanged } else { Change::Changed }
                }
                _ => Change::Unavailable,
            };
            let change = ActivityChange {
                previous: was.map(|activity| activity.responses.clone()).unwrap_or_default(),
                current: is.map(|activity| activity.responses.clone()).unwrap_or_default(),
                comparison,
            };
            (kind.to_string(), change)
        })
        .collect();
    RepositoryChange { rid: rid.to_string(), membership, heads, activity }
}

fn head_pairs(repository: &Repository) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> =
        repository.heads.iter().map(|head| (head.name.clone(), head.commit.clone())).collect();
    pairs.sort();
    pairs.dedup();
    pairs
}
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS. The endless-listing test makes about a thousand local requests and takes a few seconds.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Observe the seed into verified baselines and compare them"
```

---
### Task 11: Candidates, releases, the host protocol and first delivery

**Files:**
- Create: `crates/gazette/src/coverage.rs`, `crates/gazette/src/publish/mod.rs`, `crates/gazette/src/publish/candidate.rs`, `crates/gazette/src/publish/release.rs`, `crates/gazette/src/publish/host.rs`, `crates/gazette/src/publish/readback.rs`, `crates/gazette/tests/delivery_lib.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod coverage; pub mod publish;`)

**Interfaces:**
- Consumes: `Newsroom`, `Record`, `Delivery`, `DeliveryStatus`, `Store`, `Ref`, `Config`, `Article`, `render::{render, long_date, page_path}`, `http`, `json`, `StoryId`, `CycleId`.
- Produces:
  - `gazette::coverage::{Coverage, Story, Version, VersionKind, COVERAGE}` — `Coverage::{load(&Store), save(&self, &Store), current(&self, &StoryId) -> Option<&Version>, record(&mut self, &StoryId, Version)}`; `Version { kind, article, sources, receipt, release, page }`; `VersionKind::{Article, Correction}`.
  - `gazette::publish::candidate::{Candidate, story_name(&CycleId) -> String, record(store, name, story, kind, article: &[u8], sources: Vec<Ref>, notice: Option<String>) -> Result<Ref>, load(store, selection: &Ref) -> Result<(Candidate, String)>}` — `load` returns the candidate and the SHA-256 of `candidate.json`.
  - `gazette::publish::release::{Release, Manifest, Feed, FeedEntry, Build, build(&Build) -> Result<Release>, archive(&Release) -> Vec<u8>, action_id(selection_sha256, public_base_url, ssh_destination, predecessor: Option<&str>) -> String, source_urls(page: &[u8]) -> Vec<String>}`; `Release::{from_files, manifest_sha256, page, source_urls}`.
  - `gazette::publish::host::{Host, Inspection, Activation, HOST_LIMIT}` — `Host::new(destination)`, `Host::with_program(program, destination, env)`, `inspect() -> Result<Inspection>`, `activate(release, expect: Option<&str>, archive: &[u8]) -> Result<Activation>`.
  - `gazette::publish::readback::{Readback, readback(&Client, base_url, &Release) -> Readback}`.
  - `gazette::publish::{Publisher { host, client }, Publisher::new(&Config), deliver(&mut Newsroom, &Config, &Publisher, selection: &Ref, today: time::Date) -> Result<DeliveryResult>, DeliveryResult::{Delivered(Receipted), Pending(String), Uncertain(String), Blocked(String), InFlight}, DeliveryResult::describe(&self) -> String, Receipted { receipt, release, page }, record_coverage(&Store, selection: &Ref, &Receipted) -> Result<()>, Intent, Receipt, Pair, Target, Public}`.

**Release.** A release is the previous release's pages and figures (everything
but `index.html`, `feed.json` and `release.json`), the candidate rendered with
its date (story page, stylesheet and figures), a home page, `feed.json` and
`release.json`. The next release reads the previous `feed.json` to carry each
story's title, standfirst and first-publication date; a new story is dated today
in UTC, a corrected story keeps its first date. A new page that would overwrite
a different preserved file is refused, except the story page being corrected.
`release.json` is `{"release_id", "article", "files": {path: sha256},
"previous_release"?}`; the release ID is `release-` and the SHA-256 of
`{"selection", "files"}`; the action ID is `action-` and the SHA-256 of
`{"selection", "target": {"public_base_url", "ssh_destination"},
"predecessor"}`. The release is written once under
`publications/<action>/release/`; a delivery that finds it there reuses it.

**Host protocol.** `ssh <destination> gazette-publish inspect` and
`ssh <destination> gazette-publish activate --release-id ID --expect-none` or
`--expect-current ID`, with a 30-second limit, each reading one JSON object
from standard output. `{"in_flight": true}` means another action holds the
target; other fields of the report (such as `staging_in_progress`) are ignored.
The archive holds the release's files sorted by path, each mode 0644 with zero
owner and time.

**Sequence (this task).** Inspect. A first delivery requires an initialized,
empty target; a later one requires `current` to be the last verified release —
otherwise refuse before any intent. Write `publications/<action>/intent.json`,
record the delivery `pending`, activate, inspect again. When `current` is the
new release, read back every manifest file and `release.json` over HTTPS and
check the page's source links; only then write `publications/<action>/receipt.json`
and record `delivered` with `last_receipt`. A readback that finds different or
missing bytes blocks; one that cannot complete leaves the delivery `uncertain`;
a target still selecting the predecessor leaves it `pending`; a target
selecting anything else blocks. A delivery already recorded `delivered` for the
same selection returns its receipt. Any other unresolved delivery is refused
with a message naming it; Task 18 resolves it on rerun.

- [ ] **Step 1: Write the failing tests**

`crates/gazette/tests/delivery_lib.rs`:

```rust
mod support;

use gazette::config::Config;
use gazette::coverage::{Coverage, VersionKind};
use gazette::handover::SourceDescriptor;
use gazette::newsroom::Newsroom;
use gazette::publish::host::Host;
use gazette::publish::release::{self, Build, Feed, Release};
use gazette::publish::{self, DeliveryResult, Publisher, candidate};
use gazette::record::DeliveryStatus;
use gazette::store::{Ref, Store};
use serde_json::json;
use std::fs;
use support::World;
use time::Date;
use time::macros::date;

struct Desk {
    world: World,
    config: Config,
    newsroom: Newsroom,
    publisher: Publisher,
}

fn desk() -> Desk {
    let world = World::new();
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let publisher = Publisher {
        host: Host::with_program(world.bin.join("ssh"), &config.ssh_destination, world.fake_env()),
        client: world.https_client(),
    };
    Desk { world, config, newsroom, publisher }
}

fn hold_source(store: &Store) -> Ref {
    let held = Ref::new("evidence/held/one").unwrap();
    store.write_once(&held, b"captured\n").unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/source".into(),
        captured_at: "2026-09-27T00:00:00Z".into(),
        description: "The source".into(),
        file: held.to_string(),
        revision: None,
    };
    let reference = Ref::new("evidence/sources/one.json").unwrap();
    store.write_json_once(&reference, &descriptor).unwrap();
    reference
}

fn candidate_for(store: &Store, story: &str, kind: VersionKind, notice: Option<&str>) -> Ref {
    let source = hold_source(store);
    let article = json!({
        "title": format!("Story {story}"),
        "standfirst": format!("About {story}."),
        "body": [{"type": "paragraph", "text": "A paragraph.", "citations": [source.as_str()]}],
        "uncertainty": "Uncertain.",
        "disclosure": "Disclosed."
    });
    let name = match kind {
        VersionKind::Article => format!("story-{story}"),
        VersionKind::Correction => format!("correction-{story}"),
    };
    candidate::record(store, &name, story.parse().unwrap(), kind, article.to_string().as_bytes(), vec![source], notice.map(String::from))
        .unwrap()
}

fn built(store: &Store, selection: &Ref, previous: Option<&Release>, today: Date) -> Release {
    let (candidate, sha) = candidate::load(store, selection).unwrap();
    release::build(&Build {
        store,
        candidate: &candidate,
        selection_sha256: &sha,
        previous,
        base_url: "https://gazette.example.invalid",
        today,
    })
    .unwrap()
}

fn feed(release: &Release) -> Feed {
    serde_json::from_slice(&release.files["feed.json"]).unwrap()
}

#[test]
fn release_construction_is_deterministic() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = candidate_for(store, "a", VersionKind::Article, None);
    let first = built(store, &selection, None, date!(2026 - 10 - 01));
    let again = built(store, &selection, None, date!(2026 - 10 - 01));
    assert_eq!(first.id, again.id);
    assert_eq!(first.files, again.files);
    assert!(first.id.starts_with("release-"));
    for path in ["index.html", "feed.json", "release.json", "stories/a/index.html"] {
        assert!(first.files.contains_key(path), "{path}");
    }
    assert!(!first.manifest.files.contains_key("release.json"));
    assert_eq!(feed(&first).stories[0].published, "2026-10-01");
    assert_eq!(feed(&first).stories[0].url, "https://gazette.example.invalid/stories/a/");
    assert_eq!(release::archive(&first), release::archive(&again));
    let bytes = release::archive(&first);
    let mut archive = tar::Archive::new(bytes.as_slice());
    let entries: Vec<(String, u32, u64)> = archive
        .entries()
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.path().unwrap().to_string_lossy().into_owned(), entry.header().mode().unwrap(), entry.header().mtime().unwrap())
        })
        .collect();
    let mut sorted = entries.clone();
    sorted.sort();
    assert_eq!(entries, sorted);
    assert!(entries.iter().all(|(_, mode, mtime)| *mode == 0o644 && *mtime == 0));
}

#[test]
fn a_later_release_carries_earlier_pages_and_orders_the_feed_newest_first() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = built(store, &candidate_for(store, "a", VersionKind::Article, None), None, date!(2026 - 10 - 01));
    let second = built(store, &candidate_for(store, "b", VersionKind::Article, None), Some(&first), date!(2026 - 10 - 02));
    assert_eq!(second.files["stories/a/index.html"], first.files["stories/a/index.html"]);
    let urls: Vec<String> = feed(&second).stories.into_iter().map(|story| story.url).collect();
    assert_eq!(urls, ["https://gazette.example.invalid/stories/b/", "https://gazette.example.invalid/stories/a/"]);
    assert_eq!(second.manifest.previous_release.as_deref(), Some(first.id.as_str()));
    let home = String::from_utf8(second.files["index.html"].clone()).unwrap();
    assert!(home.find("Story b").unwrap() < home.find("Story a").unwrap());
}

#[test]
fn a_correction_keeps_the_first_date_and_replaces_its_page() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = built(store, &candidate_for(store, "a", VersionKind::Article, None), None, date!(2026 - 10 - 01));
    let correction = candidate_for(store, "a", VersionKind::Correction, Some("The page misnamed the host."));
    let corrected = built(store, &correction, Some(&first), date!(2026 - 10 - 05));
    let page = String::from_utf8(corrected.files["stories/a/index.html"].clone()).unwrap();
    assert!(page.contains("The page misnamed the host."));
    assert!(page.contains(r#"datetime="2026-10-01""#));
    let stories = feed(&corrected).stories;
    assert_eq!(stories.len(), 1);
    assert_eq!(stories[0].published, "2026-10-01");
}

#[test]
fn a_new_page_that_would_overwrite_a_different_preserved_file_is_refused() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut first = built(store, &candidate_for(store, "a", VersionKind::Article, None), None, date!(2026 - 10 - 01));
    let stylesheet = gazette::render::stylesheet_name();
    first.files.insert(stylesheet, b"another stylesheet".to_vec());
    let (candidate, sha) = candidate::load(store, &candidate_for(store, "b", VersionKind::Article, None)).unwrap();
    let error = release::build(&Build {
        store,
        candidate: &candidate,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://gazette.example.invalid",
        today: date!(2026 - 10 - 02),
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("overwrite"), "{error}");
}

#[test]
fn the_first_delivery_reaches_an_empty_target_and_is_read_back() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    let DeliveryResult::Delivered(receipted) = result else { panic!("{result:?}") };
    let current = fs::read_link(desk.world.target.root.join("current")).unwrap();
    assert_eq!(current.file_name().unwrap().to_string_lossy(), receipted.release);
    let (status, page) = desk.world.public("stories/a/index.html");
    assert_eq!(status, 200);
    assert!(String::from_utf8(page).unwrap().contains("Story a"));
    let record = desk.newsroom.record();
    assert_eq!(record.last_receipt.as_ref(), Some(&receipted.receipt));
    assert_eq!(record.publication.as_ref().unwrap().status, DeliveryStatus::Delivered);
    let receipt: serde_json::Value = desk.newsroom.store().read_json(&receipted.receipt).unwrap();
    assert!(receipt["verified_at"].is_string());
    publish::record_coverage(desk.newsroom.store(), &selection, &receipted).unwrap();
    let coverage = Coverage::load(desk.newsroom.store()).unwrap();
    assert_eq!(coverage.current(&"a".parse().unwrap()).unwrap().release, receipted.release);
}

#[test]
fn a_first_delivery_refuses_a_target_that_is_not_empty() {
    let mut desk = desk();
    fs::create_dir_all(desk.world.target.root.join("releases/release-old")).unwrap();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let error = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01))
        .unwrap_err()
        .to_string();
    assert!(error.contains("empty"), "{error}");
    assert_eq!(desk.newsroom.record().publication, None);
    assert_eq!(desk.world.activations(), 0);
}

#[test]
fn an_in_flight_target_records_nothing() {
    let mut desk = desk();
    desk.world.faults(json!({"in_flight": true}));
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    assert_eq!(result, DeliveryResult::InFlight);
    assert_eq!(desk.newsroom.record().publication, None);
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let mut desk = desk();
    desk.world.target.fault("stories/a/index.html", gazette_fakes::target::Fault::Bytes(b"tampered".to_vec()));
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    assert!(matches!(result, DeliveryResult::Blocked(ref reason) if reason.contains("different bytes")), "{result:?}");
    assert_eq!(desk.newsroom.record().publication.as_ref().unwrap().status, DeliveryStatus::Blocked);
    assert_eq!(desk.newsroom.record().last_receipt, None);
}

#[test]
fn an_unverifiable_readback_leaves_the_delivery_uncertain() {
    let mut desk = desk();
    desk.world.target.fault("stories/a/index.html", gazette_fakes::target::Fault::Failure);
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    assert!(matches!(result, DeliveryResult::Uncertain(_)), "{result:?}");
    assert_eq!(desk.newsroom.record().publication.as_ref().unwrap().status, DeliveryStatus::Uncertain);
}

#[test]
fn a_second_delivery_names_its_predecessor() {
    let mut desk = desk();
    let a = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let DeliveryResult::Delivered(first) =
        publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &a, date!(2026 - 10 - 01)).unwrap()
    else {
        panic!("the first delivery did not complete")
    };
    let b = candidate_for(desk.newsroom.store(), "b", VersionKind::Article, None);
    let DeliveryResult::Delivered(second) =
        publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &b, date!(2026 - 10 - 02)).unwrap()
    else {
        panic!("the second delivery did not complete")
    };
    let manifest: serde_json::Value = serde_json::from_slice(&desk.world.public("release.json").1).unwrap();
    assert_eq!(manifest["release_id"], second.release.as_str());
    assert_eq!(manifest["previous_release"], first.release.as_str());
    assert_eq!(desk.world.activations(), 2);
}

#[test]
fn a_delivery_resumed_on_a_later_day_reuses_its_prepared_release() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    desk.world.faults(json!({"in_flight": true}));
    let waiting = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    assert_eq!(waiting, DeliveryResult::InFlight);
    desk.world.faults(json!({}));
    let result = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 03)).unwrap();
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    let feed: Feed = serde_json::from_slice(&desk.world.public("feed.json").1).unwrap();
    assert_eq!(feed.stories[0].published, "2026-10-01");
}

#[test]
fn a_recorded_delivery_returns_its_receipt_without_another_upload() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let first = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    let again = publish::deliver(&mut desk.newsroom, &desk.config, &desk.publisher, &selection, date!(2026 - 10 - 01)).unwrap();
    assert_eq!(first, again);
    assert_eq!(desk.world.activations(), 1);
}
```

Add `tar.workspace = true` to `crates/gazette/Cargo.toml`'s `[dependencies]` (the runtime builds archives with it).

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test delivery_lib`
Expected: FAIL to compile — `gazette::publish` and `gazette::coverage` do not exist.

- [ ] **Step 3: Implement `coverage.rs`**

```rust
//! What the paper has told its readers: each delivered story and its versions.

use crate::error::Result;
use crate::ids::StoryId;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};

pub const COVERAGE: &str = "coverage.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Article,
    Correction,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub stories: Vec<Story>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub story_id: StoryId,
    /// The index of the version readers now see.
    pub current: usize,
    pub versions: Vec<Version>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub kind: VersionKind,
    /// The candidate's approved article.
    pub article: Ref,
    pub sources: Vec<Ref>,
    pub receipt: Ref,
    pub release: String,
    pub page: String,
}

impl Coverage {
    pub fn load(store: &Store) -> Result<Self> {
        store.read_json(&Ref::new(COVERAGE)?)
    }

    pub fn save(&self, store: &Store) -> Result<()> {
        store.replace_json(&Ref::new(COVERAGE)?, self)
    }

    pub fn current(&self, story: &StoryId) -> Option<&Version> {
        let entry = self.stories.iter().find(|entry| &entry.story_id == story)?;
        entry.versions.get(entry.current)
    }

    /// Adds a delivered version and marks it current; a receipt already
    /// recorded only becomes current again.
    pub fn record(&mut self, story: &StoryId, version: Version) {
        let index = match self.stories.iter().position(|entry| &entry.story_id == story) {
            Some(index) => index,
            None => {
                self.stories.push(Story { story_id: story.clone(), current: 0, versions: Vec::new() });
                self.stories.len() - 1
            }
        };
        let entry = &mut self.stories[index];
        if let Some(position) = entry.versions.iter().position(|known| known.receipt == version.receipt) {
            entry.current = position;
            return;
        }
        entry.versions.push(version);
        entry.current = entry.versions.len() - 1;
    }
}
```

- [ ] **Step 4: Implement `publish/candidate.rs`**

```rust
//! The immutable record of what the editor approved for readers.

use crate::coverage::VersionKind;
use crate::error::{Error, Result};
use crate::ids::{CycleId, StoryId};
use crate::json;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub story: StoryId,
    pub kind: VersionKind,
    pub article: Ref,
    pub article_sha256: String,
    /// The held source descriptors the article cites.
    pub sources: Vec<Ref>,
    /// A correction's public notice.
    pub notice: Option<String>,
}

/// `story-<first 20 hex of sha256(cycle)>`.
pub fn story_name(cycle: &CycleId) -> String {
    format!("story-{}", &json::sha256_hex(cycle.as_str().as_bytes())[..20])
}

/// Writes `publications/candidates/<name>/article.json` and `candidate.json`
/// and returns the candidate's reference.
pub fn record(
    store: &Store,
    name: &str,
    story: StoryId,
    kind: VersionKind,
    article: &[u8],
    sources: Vec<Ref>,
    notice: Option<String>,
) -> Result<Ref> {
    let base = Ref::new(format!("publications/candidates/{name}"))?;
    let article_ref = base.join("article.json")?;
    store.write_once(&article_ref, article)?;
    let candidate = Candidate {
        story,
        kind,
        article: article_ref,
        article_sha256: json::sha256_hex(article),
        sources,
        notice,
    };
    let reference = base.join("candidate.json")?;
    store.write_json_once(&reference, &candidate)?;
    Ok(reference)
}

/// The candidate and the SHA-256 of its stored bytes, after checking that its
/// article and sources are intact.
pub fn load(store: &Store, selection: &Ref) -> Result<(Candidate, String)> {
    let bytes = store.read(selection)?;
    let candidate: Candidate = json::parse(&bytes, selection.as_str()).map_err(Error::new)?;
    if json::sha256_hex(&store.read(&candidate.article)?) != candidate.article_sha256 {
        return Err(Error::new(format!("the article of {selection} changed")));
    }
    for source in &candidate.sources {
        store.read(source)?;
    }
    Ok((candidate, json::sha256_hex(&bytes)))
}
```

- [ ] **Step 5: Implement `publish/release.rs`**

```rust
//! A release: the previous release's pages and figures, the candidate rendered
//! with its date, the home page, `feed.json` and the `release.json` manifest.

use super::candidate::Candidate;
use crate::article::Article;
use crate::error::{Error, Result};
use crate::json;
use crate::render;
use crate::store::Store;
use maud::{DOCTYPE, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;
use time::macros::format_description;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub release_id: String,
    pub article: String,
    pub files: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_release: Option<String>,
}

/// The story index each release carries forward. Readers may rely on these
/// fields; later fields are added, never renamed or removed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    pub stories: Vec<FeedEntry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedEntry {
    pub title: String,
    pub standfirst: String,
    pub url: String,
    pub published: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub id: String,
    pub manifest: Manifest,
    /// Every file, `release.json` included, keyed by path.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Release {
    /// Checks that the files are exactly the manifest's, with its hashes.
    pub fn from_files(files: BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let bytes = files.get("release.json").ok_or_else(|| Error::new("the release has no release.json"))?;
        let manifest: Manifest = json::parse(bytes, "release.json").map_err(Error::new)?;
        let declared: BTreeSet<&str> =
            manifest.files.keys().map(String::as_str).chain(["release.json"]).collect();
        let present: BTreeSet<&str> = files.keys().map(String::as_str).collect();
        if declared != present {
            return Err(Error::new(format!("release {} holds files its manifest does not list", manifest.release_id)));
        }
        for (path, digest) in &manifest.files {
            if json::sha256_hex(&files[path]) != *digest {
                return Err(Error::new(format!("{path} differs from release {}", manifest.release_id)));
            }
        }
        Ok(Self { id: manifest.release_id.clone(), manifest, files })
    }

    pub fn manifest_sha256(&self) -> String {
        json::sha256_hex(&self.files["release.json"])
    }

    pub fn page(&self) -> &str {
        &self.manifest.article
    }

    pub fn source_urls(&self) -> Vec<String> {
        source_urls(&self.files[&self.manifest.article])
    }
}

pub struct Build<'a> {
    pub store: &'a Store,
    pub candidate: &'a Candidate,
    pub selection_sha256: &'a str,
    pub previous: Option<&'a Release>,
    pub base_url: &'a str,
    pub today: Date,
}

pub fn build(input: &Build) -> Result<Release> {
    let candidate = input.candidate;
    let article = Article::parse(&input.store.read(&candidate.article)?).map_err(Error::new)?;
    let page = render::page_path(&candidate.story);
    let url = format!("{}/stories/{}/", input.base_url, candidate.story);
    let previous_feed: Feed = match input.previous {
        Some(previous) => {
            let bytes = previous.files.get("feed.json").ok_or_else(|| Error::new("the previous release has no feed.json"))?;
            json::parse(bytes, "the previous feed.json").map_err(Error::new)?
        }
        None => Feed::default(),
    };
    let published = previous_feed
        .stories
        .iter()
        .find(|entry| entry.url == url)
        .map_or_else(|| input.today.to_string(), |entry| entry.published.clone());
    let rendered = render::render(
        input.store,
        &article,
        &candidate.story,
        input.base_url,
        candidate.notice.as_deref(),
        Some(parse_date(&published)?),
    )
    .map_err(Error::new)?;
    let mut files: BTreeMap<String, Vec<u8>> = input
        .previous
        .map(|previous| {
            previous
                .files
                .iter()
                .filter(|(path, _)| !matches!(path.as_str(), "index.html" | "feed.json" | "release.json"))
                .map(|(path, bytes)| (path.clone(), bytes.clone()))
                .collect()
        })
        .unwrap_or_default();
    for (path, bytes) in rendered.files {
        if files.get(&path).is_some_and(|kept| *kept != bytes) && path != page {
            return Err(Error::new(format!(
                "the new page's {path} would overwrite a different file kept from the previous release"
            )));
        }
        files.insert(path, bytes);
    }
    let mut stories: Vec<FeedEntry> = previous_feed.stories.into_iter().filter(|entry| entry.url != url).collect();
    stories.push(FeedEntry { title: article.title, standfirst: article.standfirst, url, published });
    stories.sort_by(|a, b| b.published.cmp(&a.published).then_with(|| a.url.cmp(&b.url)));
    let feed = Feed { stories };
    files.insert("index.html".into(), home(&feed, &rendered.stylesheet));
    files.insert("feed.json".into(), json::to_bytes(&feed));
    let hashes: BTreeMap<String, String> =
        files.iter().map(|(path, bytes)| (path.clone(), json::sha256_hex(bytes))).collect();
    let id = format!(
        "release-{}",
        json::sha256_hex(&json::to_bytes(&json!({"selection": input.selection_sha256, "files": hashes})))
    );
    let manifest = Manifest {
        release_id: id.clone(),
        article: page,
        files: hashes,
        previous_release: input.previous.map(|previous| previous.id.clone()),
    };
    files.insert("release.json".into(), json::to_bytes(&manifest));
    Ok(Release { id, manifest, files })
}

pub fn action_id(selection_sha256: &str, public_base_url: &str, ssh_destination: &str, predecessor: Option<&str>) -> String {
    let value = json!({
        "selection": selection_sha256,
        "target": {"public_base_url": public_base_url, "ssh_destination": ssh_destination},
        "predecessor": predecessor,
    });
    format!("action-{}", json::sha256_hex(&json::to_bytes(&value)))
}

/// The release's files sorted by path, each mode 0644 with zero owner and time.
pub fn archive(release: &Release) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, bytes) in &release.files {
        let mut header = tar::Header::new_gnu();
        header.set_size(u64::try_from(bytes.len()).expect("a file length fits in u64"));
        header.set_mode(0o644);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        header.set_entry_type(tar::EntryType::Regular);
        builder
            .append_data(&mut header, path, bytes.as_slice())
            .expect("an in-memory archive accepts a release path");
    }
    builder.into_inner().expect("an in-memory archive finishes")
}

/// The `href` of each `<a class="source">` in a rendered page, in order.
pub fn source_urls(page: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(page);
    let marker = r#"<a class="source" href=""#;
    text.match_indices(marker)
        .filter_map(|(start, _)| {
            let rest = &text[start + marker.len()..];
            rest.find('"').map(|end| unescape(&rest[..end]))
        })
        .collect()
}

fn unescape(value: &str) -> String {
    value.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn parse_date(value: &str) -> Result<Date> {
    Date::parse(value, format_description!("[year]-[month]-[day]"))
        .map_err(|_| Error::new(format!("{value:?} is not a publication date")))
}

fn home(feed: &Feed, stylesheet: &str) -> Vec<u8> {
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Gazette" }
                link rel="stylesheet" href={ "/" (stylesheet) };
            }
            body {
                main {
                    h1 { "Gazette" }
                    @for story in &feed.stories {
                        article {
                            h2 { a href=(story.url) { (story.title) } }
                            p class="standfirst" { (story.standfirst) }
                            p class="byline" {
                                time datetime=(story.published) {
                                    (parse_date(&story.published).map_or_else(|_| story.published.clone(), render::long_date))
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    bytes
}
```

- [ ] **Step 6: Implement `publish/host.rs` and `publish/readback.rs`**

`host.rs`:

```rust
//! The publication host: `ssh <destination> gazette-publish inspect|activate`.

use crate::error::{Context, Error, Result};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const HOST_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct Host {
    program: OsString,
    destination: String,
    env: Vec<(OsString, OsString)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    InFlight,
    Target { initialized: bool, current: Option<String>, releases: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activation {
    InFlight,
    Reported,
    Refused(String),
    /// No report arrived; the activation may or may not have happened.
    Unanswered(String),
}

/// The host's report; fields Gazette does not use are ignored.
#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    in_flight: bool,
    initialized: Option<bool>,
    current: Option<String>,
    releases: Option<Vec<String>>,
    error: Option<String>,
}

struct Answer {
    status: Option<ExitStatus>,
    stdout: Vec<u8>,
    stderr: String,
}

impl Host {
    pub fn new(destination: &str) -> Self {
        Self::with_program("ssh", destination, Vec::new())
    }

    /// A host reached through `program`, with `env` added to its environment.
    pub fn with_program(program: impl Into<OsString>, destination: &str, env: Vec<(OsString, OsString)>) -> Self {
        Self { program: program.into(), destination: destination.to_string(), env }
    }

    pub fn inspect(&self) -> Result<Inspection> {
        let answer = self.call(&["inspect"], &[])?;
        let Some(status) = answer.status else {
            return Err(Error::new("the publication host did not answer inspect within 30 seconds"));
        };
        let report: Report = serde_json::from_slice(&answer.stdout).map_err(|_| {
            Error::new(format!("the publication host gave no inspect report ({status}): {}", answer.stderr))
        })?;
        if report.in_flight {
            return Ok(Inspection::InFlight);
        }
        if !status.success() {
            return Err(Error::new(format!(
                "the publication host refused inspect: {}",
                report.error.unwrap_or(answer.stderr)
            )));
        }
        let (Some(initialized), Some(mut releases)) = (report.initialized, report.releases) else {
            return Err(Error::new("the publication host's inspect report lacks initialized or releases"));
        };
        if releases.iter().any(|release| !release_id(release))
            || report.current.as_deref().is_some_and(|current| !release_id(current))
        {
            return Err(Error::new("the publication host reported an invalid release ID"));
        }
        releases.sort();
        if releases.iter().collect::<BTreeSet<_>>().len() != releases.len() {
            return Err(Error::new("the publication host reported a release twice"));
        }
        if report.current.as_ref().is_some_and(|current| !releases.contains(current)) {
            return Err(Error::new("the publication host's current release is not in its inventory"));
        }
        Ok(Inspection::Target { initialized, current: report.current, releases })
    }

    pub fn activate(&self, release: &str, expect: Option<&str>, archive: &[u8]) -> Result<Activation> {
        let mut words = vec!["activate", "--release-id", release];
        match expect {
            None => words.push("--expect-none"),
            Some(current) => words.extend(["--expect-current", current]),
        }
        let answer = self.call(&words, archive)?;
        let Some(status) = answer.status else {
            return Ok(Activation::Unanswered("the publication host did not answer within 30 seconds".into()));
        };
        Ok(match serde_json::from_slice::<Report>(&answer.stdout) {
            Err(_) => Activation::Unanswered(format!("the publication host sent no report ({status}): {}", answer.stderr)),
            Ok(report) if report.in_flight => Activation::InFlight,
            Ok(_) if status.success() => Activation::Reported,
            Ok(report) => Activation::Refused(report.error.unwrap_or(answer.stderr)),
        })
    }

    fn call(&self, words: &[&str], stdin: &[u8]) -> Result<Answer> {
        let mut child = Command::new(&self.program)
            .arg(&self.destination)
            .arg("gazette-publish")
            .args(words)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context(|| format!("{} cannot be started", self.program.to_string_lossy()))?;
        let mut input = child.stdin.take().expect("stdin is piped");
        let bytes = stdin.to_vec();
        let writer = thread::spawn(move || {
            let _ = input.write_all(&bytes);
        });
        let mut output = child.stdout.take().expect("stdout is piped");
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = output.read_to_end(&mut bytes);
            bytes
        });
        let mut errors = child.stderr.take().expect("stderr is piped");
        let error_reader = thread::spawn(move || {
            let mut text = String::new();
            let _ = errors.read_to_string(&mut text);
            text
        });
        let deadline = Instant::now() + HOST_LIMIT;
        let status = loop {
            if let Some(status) = child.try_wait().context(|| "cannot wait for ssh".to_string())? {
                break Some(status);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            thread::sleep(Duration::from_millis(20));
        };
        let _ = writer.join();
        let stdout = reader.join().unwrap_or_default();
        let stderr = error_reader.join().unwrap_or_default().trim().to_string();
        Ok(Answer { status, stdout, stderr })
    }
}

fn release_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && value.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
```

`readback.rs`:

```rust
//! Reads every file of a release back from the public site over HTTPS.

use super::release::{Release, source_urls};
use crate::http;
use time::OffsetDateTime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readback {
    Verified(OffsetDateTime),
    /// The site serves different or missing bytes.
    Mismatch(String),
    /// The readback could not be completed.
    Unverifiable(String),
}

pub fn readback(client: &reqwest::blocking::Client, base_url: &str, release: &Release) -> Readback {
    let links = release.source_urls();
    for (path, bytes) in &release.files {
        let url = format!("{base_url}/{path}");
        match http::get(client, &url) {
            Err(problem) => return Readback::Unverifiable(format!("{url}: {problem}")),
            Ok(fetched) if fetched.status == 404 => return Readback::Mismatch(format!("{url} is missing")),
            Ok(fetched) if fetched.status != 200 => {
                return Readback::Unverifiable(format!("{url} returned HTTP {}", fetched.status));
            }
            Ok(fetched) if fetched.body != *bytes => {
                return Readback::Mismatch(format!("{url} serves different bytes"));
            }
            Ok(fetched) => {
                if *path == release.manifest.article && source_urls(&fetched.body) != links {
                    return Readback::Mismatch(format!("{url} links different sources"));
                }
            }
        }
    }
    Readback::Verified(OffsetDateTime::now_utc())
}
```

- [ ] **Step 7: Implement `publish/mod.rs`**

```rust
//! Delivery: an intent before the target changes, conditional activation
//! against the verified predecessor, and HTTPS readback before a receipt.

pub mod candidate;
pub mod host;
pub mod readback;
pub mod release;

use self::host::{Activation, Host, Inspection};
use self::readback::Readback;
use self::release::{Build, Release};
use crate::config::Config;
use crate::coverage::{Coverage, Version};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::json;
use crate::newsroom::Newsroom;
use crate::record::{Delivery, DeliveryStatus};
use crate::store::{Ref, Store, sync_directory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use time::{Date, OffsetDateTime};

pub struct Publisher {
    pub host: Host,
    pub client: reqwest::blocking::Client,
}

impl Publisher {
    pub fn new(config: &Config) -> Result<Self> {
        Ok(Self { host: Host::new(&config.ssh_destination), client: http::client()? })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipted {
    pub receipt: Ref,
    pub release: String,
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryResult {
    Delivered(Receipted),
    Pending(String),
    Uncertain(String),
    Blocked(String),
    InFlight,
}

impl DeliveryResult {
    pub fn describe(&self) -> String {
        match self {
            DeliveryResult::Delivered(receipted) => format!("delivered {}", receipted.release),
            DeliveryResult::Pending(reason) => {
                format!("delivery is pending: {reason}; run the cycle again to resolve it")
            }
            DeliveryResult::Uncertain(reason) => {
                format!("delivery is uncertain: {reason}; run the cycle again to read it back")
            }
            DeliveryResult::Blocked(reason) => format!(
                "delivery is blocked: {reason}; examine the intent, the local release, the target and the public bytes, then run the cycle again"
            ),
            DeliveryResult::InFlight => {
                "another action holds the publication target; run the cycle again".to_string()
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub public_base_url: String,
    pub ssh_destination: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub action: String,
    pub release_id: String,
    pub selection: Pair,
    pub manifest_sha256: String,
    pub expected_current: Option<String>,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub action: String,
    pub release_id: String,
    pub manifest_sha256: String,
    #[serde(with = "time::serde::rfc3339")]
    pub verified_at: OffsetDateTime,
    pub intent: Pair,
    pub public: Public,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Public {
    pub article_url: String,
    pub manifest_url: String,
    pub source_urls: Vec<String>,
}

struct Prepared {
    action: String,
    selection_sha256: String,
    release: Release,
    predecessor: Option<Release>,
}

impl Prepared {
    fn expected(&self) -> Option<&str> {
        self.predecessor.as_ref().map(|release| release.id.as_str())
    }

    fn intent_ref(&self) -> Result<Ref> {
        Ref::new(format!("publications/{}/intent.json", self.action))
    }

    fn receipt_ref(&self) -> Result<Ref> {
        Ref::new(format!("publications/{}/receipt.json", self.action))
    }
}

/// Delivers the candidate at `selection` and returns what the target shows.
pub fn deliver(newsroom: &mut Newsroom, config: &Config, publisher: &Publisher, selection: &Ref, today: Date) -> Result<DeliveryResult> {
    if let Some(saved) = newsroom.record().publication.clone() {
        if saved.status == DeliveryStatus::Delivered && saved.selection == *selection {
            let receipt = saved
                .receipt
                .ok_or_else(|| Error::new(format!("delivery {} is recorded delivered without a receipt", saved.action)))?;
            return receipted(newsroom.store(), &receipt).map(DeliveryResult::Delivered);
        }
        if saved.status != DeliveryStatus::Delivered {
            if saved.selection != *selection {
                return Err(Error::new(format!("delivery {} of another selection is {}", saved.action, saved.status)));
            }
            return Err(Error::new(format!(
                "delivery {} is {}; this runtime does not resume an unresolved delivery",
                saved.action, saved.status
            )));
        }
    }
    let prepared = prepare(newsroom, config, selection, today)?;
    let Inspection::Target { initialized, current, releases } = publisher.host.inspect()? else {
        return Ok(DeliveryResult::InFlight);
    };
    if !initialized {
        return Err(Error::new("the publication target is not initialized"));
    }
    match prepared.expected() {
        None if current.is_some() || !releases.is_empty() => {
            return Err(Error::new(
                "a newsroom's first delivery needs an empty publication target; empty the target first",
            ));
        }
        Some(expected) if current.as_deref() != Some(expected) => {
            return Err(Error::new(format!(
                "the publication target selects {}, not the last verified release {expected}",
                current.as_deref().unwrap_or("nothing")
            )));
        }
        _ => {}
    }
    let intent_ref = prepared.intent_ref()?;
    let intent = Intent {
        action: prepared.action.clone(),
        release_id: prepared.release.id.clone(),
        selection: Pair { reference: selection.clone(), sha256: prepared.selection_sha256.clone() },
        manifest_sha256: prepared.release.manifest_sha256(),
        expected_current: prepared.expected().map(String::from),
        target: Target {
            public_base_url: config.public_base_url.clone(),
            ssh_destination: config.ssh_destination.clone(),
        },
    };
    newsroom.store().write_json_once(&intent_ref, &intent)?;
    newsroom.update(|record| {
        record.publication = Some(Delivery {
            action: prepared.action.clone(),
            selection: selection.clone(),
            status: DeliveryStatus::Pending,
            intent: intent_ref.clone(),
            receipt: None,
            reason: None,
        });
    })?;
    activate_and_verify(newsroom, config, publisher, &prepared, DeliveryStatus::Pending)
}

/// Adds the delivered candidate to coverage.
pub fn record_coverage(store: &Store, selection: &Ref, receipted: &Receipted) -> Result<()> {
    let (candidate, _) = candidate::load(store, selection)?;
    let mut coverage = Coverage::load(store)?;
    coverage.record(
        &candidate.story,
        Version {
            kind: candidate.kind,
            article: candidate.article,
            sources: candidate.sources,
            receipt: receipted.receipt.clone(),
            release: receipted.release.clone(),
            page: receipted.page.clone(),
        },
    );
    coverage.save(store)
}

fn prepare(newsroom: &Newsroom, config: &Config, selection: &Ref, today: Date) -> Result<Prepared> {
    let store = newsroom.store();
    let (candidate, selection_sha256) = candidate::load(store, selection)?;
    let predecessor = match &newsroom.record().last_receipt {
        Some(receipt) => Some(receipted_release(store, receipt)?),
        None => None,
    };
    let action = release::action_id(
        &selection_sha256,
        &config.public_base_url,
        &config.ssh_destination,
        predecessor.as_ref().map(|release| release.id.as_str()),
    );
    let release = match load_release(store, &action)? {
        Some(release) => release,
        None => {
            let built = release::build(&Build {
                store,
                candidate: &candidate,
                selection_sha256: &selection_sha256,
                previous: predecessor.as_ref(),
                base_url: &config.public_base_url,
                today,
            })?;
            write_release(store, &action, &built)?;
            built
        }
    };
    Ok(Prepared { action, selection_sha256, release, predecessor })
}

fn activate_and_verify(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    prepared: &Prepared,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    let archive = release::archive(&prepared.release);
    let note = match publisher.host.activate(&prepared.release.id, prepared.expected(), &archive)? {
        Activation::InFlight => return Ok(DeliveryResult::InFlight),
        Activation::Reported => None,
        Activation::Refused(error) => Some(format!("the target refused activation: {error}")),
        Activation::Unanswered(problem) => Some(problem),
    };
    match publisher.host.inspect()? {
        Inspection::InFlight => Ok(DeliveryResult::InFlight),
        Inspection::Target { current, .. } if current.as_deref() == Some(prepared.release.id.as_str()) => {
            verify(newsroom, config, publisher, prepared, prior)
        }
        Inspection::Target { current, .. } if current.as_deref() == prepared.expected() => Ok(DeliveryResult::Pending(
            note.unwrap_or_else(|| "the target still selects the previous release".to_string()),
        )),
        Inspection::Target { current, .. } => block(
            newsroom,
            format!(
                "the target selects {}, neither {} nor the previous release",
                current.as_deref().unwrap_or("nothing"),
                prepared.release.id
            ),
        ),
    }
}

fn verify(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    prepared: &Prepared,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    match readback::readback(&publisher.client, &config.public_base_url, &prepared.release) {
        Readback::Verified(verified_at) => {
            let receipt_ref = prepared.receipt_ref()?;
            if !newsroom.store().exists(&receipt_ref)? {
                let intent_ref = prepared.intent_ref()?;
                let intent_sha256 = json::sha256_hex(&newsroom.store().read(&intent_ref)?);
                let receipt = Receipt {
                    action: prepared.action.clone(),
                    release_id: prepared.release.id.clone(),
                    manifest_sha256: prepared.release.manifest_sha256(),
                    verified_at,
                    intent: Pair { reference: intent_ref, sha256: intent_sha256 },
                    public: Public {
                        article_url: format!("{}/{}", config.public_base_url, prepared.release.page()),
                        manifest_url: format!("{}/release.json", config.public_base_url),
                        source_urls: prepared.release.source_urls(),
                    },
                };
                newsroom.store().write_json_once(&receipt_ref, &receipt)?;
            }
            newsroom.update(|record| {
                if let Some(delivery) = record.publication.as_mut() {
                    delivery.status = DeliveryStatus::Delivered;
                    delivery.receipt = Some(receipt_ref.clone());
                    delivery.reason = None;
                }
                record.last_receipt = Some(receipt_ref.clone());
            })?;
            Ok(DeliveryResult::Delivered(Receipted {
                receipt: receipt_ref,
                release: prepared.release.id.clone(),
                page: prepared.release.page().to_string(),
            }))
        }
        Readback::Mismatch(reason) => block(newsroom, reason),
        Readback::Unverifiable(reason) if matches!(prior, DeliveryStatus::Uncertain | DeliveryStatus::Blocked) => {
            block(newsroom, format!("the target remains unverifiable: {reason}"))
        }
        Readback::Unverifiable(reason) => {
            mark(newsroom, DeliveryStatus::Uncertain, &reason)?;
            Ok(DeliveryResult::Uncertain(reason))
        }
    }
}

fn block(newsroom: &mut Newsroom, reason: String) -> Result<DeliveryResult> {
    mark(newsroom, DeliveryStatus::Blocked, &reason)?;
    Ok(DeliveryResult::Blocked(reason))
}

fn mark(newsroom: &mut Newsroom, status: DeliveryStatus, reason: &str) -> Result<()> {
    newsroom.update(|record| {
        if let Some(delivery) = record.publication.as_mut() {
            delivery.status = status;
            delivery.reason = Some(reason.to_string());
        }
    })
}

fn receipted(store: &Store, receipt_ref: &Ref) -> Result<Receipted> {
    let release = receipted_release(store, receipt_ref)?;
    Ok(Receipted { receipt: receipt_ref.clone(), release: release.id.clone(), page: release.page().to_string() })
}

/// The release a receipt verified, checked against the receipt.
fn receipted_release(store: &Store, receipt_ref: &Ref) -> Result<Release> {
    let receipt: Receipt = store.read_json(receipt_ref)?;
    let release = load_release(store, &receipt.action)?
        .ok_or_else(|| Error::new(format!("the release of {receipt_ref} is missing")))?;
    if release.id != receipt.release_id || release.manifest_sha256() != receipt.manifest_sha256 {
        return Err(Error::new(format!("{receipt_ref} disagrees with its local release")));
    }
    Ok(release)
}

fn release_dir(store: &Store, action: &str) -> Result<PathBuf> {
    Ok(store.path(&Ref::new(format!("publications/{action}/release"))?))
}

fn load_release(store: &Store, action: &str) -> Result<Option<Release>> {
    let dir = release_dir(store, action)?;
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut files = BTreeMap::new();
    collect(&dir, &dir, &mut files)?;
    Release::from_files(files).map(Some)
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(dir).context(|| format!("cannot read {}", dir.display()))? {
        let entry = entry.context(|| format!("cannot read {}", dir.display()))?;
        let kind = entry.file_type().context(|| "cannot inspect a release file".to_string())?;
        let path = entry.path();
        if kind.is_symlink() {
            return Err(Error::new(format!("{} is a symlink", path.display())));
        }
        if kind.is_dir() {
            collect(root, &path, files)?;
        } else {
            let relative = path.strip_prefix(root).expect("inside the release").to_string_lossy().into_owned();
            files.insert(relative, fs::read(&path).context(|| format!("cannot read {}", path.display()))?);
        }
    }
    Ok(())
}

/// Writes the release once: into a staging directory, then renamed into place.
fn write_release(store: &Store, action: &str, release: &Release) -> Result<()> {
    let dir = release_dir(store, action)?;
    let parent = dir.parent().expect("a release directory has a parent");
    fs::create_dir_all(parent).context(|| format!("cannot create {}", parent.display()))?;
    let staging = tempfile::Builder::new()
        .prefix(".release-")
        .tempdir_in(parent)
        .context(|| format!("cannot stage a release in {}", parent.display()))?;
    for (path, bytes) in &release.files {
        let target = staging.path().join(path);
        fs::create_dir_all(target.parent().expect("inside staging")).context(|| format!("cannot stage {path}"))?;
        let mut file = File::create(&target).context(|| format!("cannot stage {path}"))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .context(|| format!("cannot stage {path}"))?;
    }
    fs::rename(staging.keep(), &dir).context(|| format!("cannot place the release at {}", dir.display()))?;
    sync_directory(parent)
}
```

- [ ] **Step 8: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Build releases with feed.json and deliver them with intent, activation and readback"
```

---

### Task 12: Craft learning

**Files:**
- Modify: `crates/gazette/src/craft.rs` (add `apply` and its tests)

**Interfaces:**
- Consumes: `git::{git, git_with}`, `handover::prose`, `Role`.
- Produces: `gazette::craft::apply(root: &Path, proposals: &BTreeMap<Role, PathBuf>) -> Result<bool>` — commits the proposed role files as one commit on `main` and returns `true`, or returns `false` when every proposal is already at `HEAD` (after rematerializing those files) or there are none.

Accepted learning commits the proposed role files as one commit on `main`,
built with a private index (`GIT_INDEX_FILE`), `hash-object`, `update-index`,
`write-tree`, `commit-tree` and a compare-and-swap `update-ref`. A restart that
finds the proposal already at `HEAD` rematerializes the files without a second
commit. The message states what changed: `Revise the reporter's craft`,
`Revise the reader's editor's craft`, or `Revise newsroom craft` for several.
A craft worktree with uncommitted changes is refused; committed `HEAD` stays
authoritative.

- [ ] **Step 1: Write the failing tests** (append to `craft.rs`)

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn newsroom() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("craft")).unwrap();
        seed(&dir.path().join("craft")).unwrap();
        dir
    }

    fn log(root: &Path) -> Vec<String> {
        let bytes = git(&root.join("craft"), &["log", "--format=%s"]).unwrap();
        String::from_utf8(bytes).unwrap().lines().map(String::from).collect()
    }

    fn proposal(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn learning_commits_once_and_a_repeat_changes_nothing() {
        let root = newsroom();
        let proposals = BTreeMap::from([(Role::Reporter, proposal(root.path(), "reporter.md", "# Reporter\n\nLearned.\n"))]);
        assert!(apply(root.path(), &proposals).unwrap());
        assert_eq!(log(root.path()), ["Revise the reporter's craft", "Founding craft"]);
        assert_eq!(text(root.path(), Role::Reporter).unwrap(), "# Reporter\n\nLearned.\n");
        assert_eq!(fs::read_to_string(root.path().join("craft/reporter.md")).unwrap(), "# Reporter\n\nLearned.\n");
        fs::write(root.path().join("craft/reporter.md"), "# Reporter\n\nLearned.\n").unwrap();
        assert!(!apply(root.path(), &proposals).unwrap());
        assert_eq!(log(root.path()).len(), 2);
        assert!(git(&root.path().join("craft"), &["status", "--porcelain"]).unwrap().is_empty());
    }

    #[test]
    fn several_roles_make_one_commit_and_the_readers_editor_is_named_plainly() {
        let root = newsroom();
        let one = BTreeMap::from([(Role::ReadersEditor, proposal(root.path(), "re.md", "# Reader's editor\n\nLearned.\n"))]);
        apply(root.path(), &one).unwrap();
        let two = BTreeMap::from([
            (Role::Writer, proposal(root.path(), "w.md", "# Writer\n\nLearned.\n")),
            (Role::Editor, proposal(root.path(), "e.md", "# Editor\n\nLearned.\n")),
        ]);
        apply(root.path(), &two).unwrap();
        assert_eq!(
            log(root.path()),
            ["Revise newsroom craft", "Revise the reader's editor's craft", "Founding craft"]
        );
    }

    #[test]
    fn a_dirty_worktree_keeps_committed_head_authoritative() {
        let root = newsroom();
        fs::write(root.path().join("craft/editor.md"), "edited by hand\n").unwrap();
        let proposals = BTreeMap::from([(Role::Writer, proposal(root.path(), "w.md", "# Writer\n\nLearned.\n"))]);
        let error = apply(root.path(), &proposals).unwrap_err().to_string();
        assert!(error.contains("uncommitted"), "{error}");
        assert_eq!(log(root.path()).len(), 1);
    }

    #[test]
    fn a_proposal_that_is_not_prose_is_refused() {
        let root = newsroom();
        let path = root.path().join("bad.md");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let proposals = BTreeMap::from([(Role::Writer, path)]);
        assert!(apply(root.path(), &proposals).unwrap_err().to_string().contains("UTF-8"));
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette craft::`
Expected: FAIL to compile — `apply` is not defined.

- [ ] **Step 3: Implement `apply`** (add to `craft.rs`, with `use crate::git::git_with; use crate::handover; use std::collections::BTreeMap; use std::path::PathBuf;`)

```rust
/// Commits the proposed role files at `HEAD` as one commit, or rematerializes
/// them when `HEAD` already holds every proposal. Git's ref update is the
/// authority: the commit lands only if `main` still names the parent it was
/// built on.
pub fn apply(root: &Path, proposals: &BTreeMap<Role, PathBuf>) -> Result<bool> {
    let craft = root.join("craft");
    let mut contents = BTreeMap::new();
    for (role, path) in proposals {
        let text = handover::prose(path, &format!("the {} craft replacement", role.name())).map_err(Error::new)?;
        contents.insert(*role, text.into_bytes());
    }
    if contents.is_empty() {
        return Ok(false);
    }
    let mut at_head = true;
    for (role, bytes) in &contents {
        at_head &= git(&craft, &["show", &format!("HEAD:{}.md", role.name())])? == *bytes;
    }
    if at_head {
        materialize(&craft, contents.keys())?;
        return Ok(false);
    }
    if !git(&craft, &["status", "--porcelain"])?.is_empty() {
        return Err(Error::new("the craft worktree has uncommitted changes; its committed HEAD stays authoritative"));
    }
    let parent = line(git(&craft, &["rev-parse", "HEAD"])?);
    let index = tempfile::tempdir().context(|| "cannot create a private index".to_string())?;
    let index_file = index.path().join("index");
    let env = [("GIT_INDEX_FILE", index_file.as_os_str())];
    git_with(&craft, &["read-tree", "HEAD"], &env, None)?;
    for (role, bytes) in &contents {
        let blob = line(git_with(&craft, &["hash-object", "-w", "--stdin"], &[], Some(bytes))?);
        let entry = format!("100644,{blob},{}.md", role.name());
        git_with(&craft, &["update-index", "--add", "--cacheinfo", &entry], &env, None)?;
    }
    let tree = line(git_with(&craft, &["write-tree"], &env, None)?);
    let commit = line(git(&craft, &["commit-tree", &tree, "-p", &parent, "-m", &message(contents.keys())])?);
    git(&craft, &["update-ref", "refs/heads/main", &commit, &parent])?;
    materialize(&craft, contents.keys())?;
    Ok(true)
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

fn message<'a>(roles: impl Iterator<Item = &'a Role>) -> String {
    let roles: Vec<&Role> = roles.collect();
    match roles.as_slice() {
        [Role::ReadersEditor] => "Revise the reader's editor's craft".to_string(),
        [only] => format!("Revise the {}'s craft", only.name()),
        _ => "Revise newsroom craft".to_string(),
    }
}

/// Writes each role file from `HEAD` into the worktree and refreshes the index.
fn materialize<'a>(craft: &Path, roles: impl Iterator<Item = &'a Role>) -> Result<()> {
    for role in roles {
        let bytes = git(craft, &["show", &format!("HEAD:{}.md", role.name())])?;
        let store = crate::store::Store::new(craft);
        store.replace(&crate::store::Ref::new(format!("{}.md", role.name()))?, &bytes)?;
    }
    git(craft, &["read-tree", "HEAD"])?;
    Ok(())
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette craft:: && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette
git commit -m "Commit the reader's editor's craft revisions once, with a compare-and-swap"
```

---
### Task 13: The hand-over runner

**Files:**
- Create: `crates/gazette/src/tasks.rs`, `crates/gazette/tests/runner.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod tasks;`), `crates/gazette/src/main.rs` (dispatch `__agent-gate`), `crates/gazette/Cargo.toml` (add `agent-launch.workspace = true`), `crates/gazette/tests/support/mod.rs` (add `World::edges`)

**Interfaces:**
- Consumes: `agent_launch::{launch, LaunchSpec, Interrupt, ExitFacts, SETTLE_GRACE, STDOUT, GATE_COMMAND, gate_main}`; `Newsroom`, `Invocation`, `TaskResult`, `Bindings`, `Harness`, `Config`, `craft::text`, `doctrine::{CHARTER, REPAIR, handover}`, `TaskKind`, `Publisher`, `http::client`.
- Produces:
  - `gazette::tasks::Edges { gazette: PathBuf, env: Vec<(OsString, OsString)>, client: reqwest::blocking::Client, publisher: Publisher }`, `Edges::production(&Config) -> Result<Edges>`.
  - `gazette::tasks::Day { newsroom: Newsroom, config: Config, bindings: Bindings, edges: Edges, interrupt: Interrupt }` with `root() -> PathBuf`, `at(&Ref) -> PathBuf`, `reference(&Path) -> Result<Ref>`.
  - `gazette::tasks::{Inputs, Input}` — `Inputs::default().path(label, &Path).text(label, impl Into<String>)`, `Inputs::get(label) -> Option<&str>`; saved to `inputs.json` as an ordered list of `{label, value}`.
  - `gazette::tasks::Handed<T>::{Accepted { output: PathBuf, value: T }, Failed(String)}`.
  - `gazette::tasks::prompt(craft: &str, TaskKind, &Inputs, output: &Path, repair: Option<&str>) -> String`.
  - `gazette::tasks::run_task<T>(&mut Day, TaskKind, task: &str, &Inputs, accept: impl Fn(&Path) -> Result<T, String>) -> Result<Handed<T>>`.
  - support: `World::edges(&self) -> gazette::tasks::Edges`.

Each role task runs in `work/<cycle>/tasks/<task>/attempt-<n>/`, its output in
`output/`. The prompt is, in order: `# Charter` with the compiled charter;
`# Current <role> craft` with the role's file at the craft repository's `HEAD`;
`# Hand-over` with the task's note, followed on a repair by `repair.md` and
`Problem: <reason>`; and `# Concrete paths` with one `- <label>: <path>` line
per input and last the output directory. Inputs are saved to `inputs.json`
before the first attempt; a later run whose inputs differ is refused. The
invocation is saved in the record before launch. A settled attempt is accepted
when it exited 0 and `accept` finds its output usable; an unusable return or a
nonzero exit receives one repair attempt carrying the problem; a second
unusable return is recorded as the task's failure. For `claude`, the last
`result` event in `stdout.jsonl` is copied to `last-message.txt`. In this task
a recorded invocation or task result found at the start is refused with a
message naming it; Task 17 adds recovery.

- [ ] **Step 1: Dispatch the gate in `main.rs`**

Add at the top of `main()`, before clap parses anything:

```rust
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|arg| arg == agent_launch::GATE_COMMAND) {
        agent_launch::gate_main(&args[2..]);
    }
```

- [ ] **Step 2: Add `World::edges` to the harness**

```rust
    /// The day's edges for library tests: this build's `gazette` as the gate,
    /// the fakes on `PATH` and the test certificate trusted.
    pub fn edges(&self) -> gazette::tasks::Edges {
        let config = self.config();
        gazette::tasks::Edges {
            gazette: PathBuf::from(GAZETTE),
            env: self.fake_env(),
            client: gazette::http::client().expect("an HTTP client"),
            publisher: gazette::publish::Publisher {
                host: gazette::publish::host::Host::with_program(self.bin.join("ssh"), &config.ssh_destination, self.fake_env()),
                client: self.https_client(),
            },
        }
    }
```

- [ ] **Step 3: Write the failing tests**

`crates/gazette/tests/runner.rs`:

```rust
mod support;

use gazette::bindings::Bindings;
use gazette::doctrine;
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveCycle, TaskResult};
use gazette::roles::TaskKind;
use gazette::tasks::{Day, Handed, Inputs, run_task};
use serde_json::json;
use std::fs;
use std::path::Path;
use support::World;

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom.update(|record| record.cycle = Some(ActiveCycle::new("2026-10-01".parse().unwrap()))).unwrap();
    Day { newsroom, config, bindings: Bindings::compiled().unwrap(), edges: world.edges(), interrupt: agent_launch::Interrupt::new() }
}

fn inputs(world: &World) -> Inputs {
    Inputs::default().path("beat notes", &world.newsroom.join("beats"))
}

fn pitches(output: &Path) -> Result<usize, String> {
    gazette::handover::prose(&output.join("recommendation.md"), "recommendation.md")?;
    let count = fs::read_dir(output.join("pitches")).map_err(|_| "pitches/ is missing".to_string())?.count();
    if count == 0 { Err("pitches/ is empty".into()) } else { Ok(count) }
}

#[test]
fn a_usable_return_is_accepted_on_the_first_attempt() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &inputs(&world), pitches).unwrap();
    let Handed::Accepted { output, value } = handed else { panic!("the pitch was not accepted") };
    assert_eq!(value, 2);
    assert!(output.ends_with("work/2026-10-01/tasks/reporter-pitch-1/attempt-1/output"));
    let cycle = day.newsroom.active().unwrap();
    assert_eq!(cycle.invocation, None);
    assert!(matches!(cycle.tasks["reporter-pitch-1"], TaskResult::Accepted { .. }));
    let task_dir = world.newsroom.join("work/2026-10-01/tasks/reporter-pitch-1");
    let saved: Inputs = serde_json::from_slice(&fs::read(task_dir.join("inputs.json")).unwrap()).unwrap();
    assert_eq!(saved, inputs(&world));
    let prompt = fs::read_to_string(task_dir.join("attempt-1/prompt.txt")).unwrap();
    assert!(prompt.starts_with(&format!("# Charter\n\n{}", doctrine::CHARTER.trim())));
    let launched: serde_json::Value = serde_json::from_slice(&fs::read(task_dir.join("attempt-1/launch.json")).unwrap()).unwrap();
    assert_eq!(launched["facts"]["role"], "reporter");
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn an_unusable_return_gets_one_repair_that_names_its_problem() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["missing", "default"]}));
    let mut day = day(&world);
    let handed = run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &inputs(&world), pitches).unwrap();
    let Handed::Accepted { output, .. } = handed else { panic!("the repair was not accepted") };
    assert!(output.ends_with("attempt-2/output"));
    let prompts = world.prompts("reporter-pitch-1");
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains(doctrine::REPAIR.trim()));
    assert!(prompts[1].contains("Problem: recommendation.md is missing"), "{}", prompts[1]);
}

#[test]
fn a_second_unusable_return_is_recorded_as_the_tasks_failure() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["missing", "missing"]}));
    let mut day = day(&world);
    let handed = run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &inputs(&world), pitches).unwrap();
    let Handed::Failed(problem) = handed else { panic!("the task was accepted") };
    assert!(problem.contains("recommendation.md"));
    let recorded = &day.newsroom.active().unwrap().tasks["reporter-pitch-1"];
    assert!(matches!(recorded, TaskResult::Failed { attempt: 2, .. }), "{recorded:?}");
}

#[test]
fn a_nonzero_exit_receives_the_repair() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["crash", "default"]}));
    let mut day = day(&world);
    run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &inputs(&world), pitches).unwrap();
    assert!(world.prompt("reporter-pitch-1").contains("Problem: the agent exited with status 7"));
}

#[test]
fn a_claude_role_leaves_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(&mut day, TaskKind::Standards, "standards-1", &inputs(&world), |output| {
        gazette::handover::prose(&output.join("findings.md"), "findings.md")
    })
    .unwrap();
    assert!(matches!(handed, Handed::Accepted { .. }));
    let message = fs::read_to_string(world.newsroom.join("work/2026-10-01/tasks/standards-1/attempt-1/last-message.txt")).unwrap();
    assert!(message.contains("Fake standards-1 finished"), "{message}");
}

#[test]
fn changed_inputs_are_refused() {
    let world = World::new();
    let mut day = day(&world);
    run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &inputs(&world), pitches).unwrap();
    let other = Inputs::default().path("beat notes", &world.root().join("elsewhere"));
    let error = run_task(&mut day, TaskKind::ReporterPitch, "reporter-pitch-1", &other, pitches).err().unwrap().to_string();
    assert!(error.contains("changed"), "{error}");
}
```

- [ ] **Step 4: Run the tests to verify they fail**

Run: `cargo test -p gazette --test runner`
Expected: FAIL to compile — `gazette::tasks` does not exist.

- [ ] **Step 5: Implement `tasks.rs`**

```rust
//! Hand-overs: the prompt, the saved inputs, the attempts and their acceptance.

use crate::bindings::{Bindings, Harness};
use crate::config::Config;
use crate::craft;
use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::http;
use crate::newsroom::Newsroom;
use crate::publish::Publisher;
use crate::record::{Invocation, TaskResult};
use crate::roles::TaskKind;
use crate::store::Ref;
use agent_launch::{ExitFacts, Interrupt, LaunchSpec};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// What the day reaches beyond the newsroom.
pub struct Edges {
    /// This executable: the agent gate, and the render command roles run.
    pub gazette: PathBuf,
    /// Variables added to each harness's environment.
    pub env: Vec<(OsString, OsString)>,
    /// The client for the seed.
    pub client: reqwest::blocking::Client,
    pub publisher: Publisher,
}

impl Edges {
    pub fn production(config: &Config) -> Result<Self> {
        Ok(Self {
            gazette: std::env::current_exe().context(|| "cannot find the running gazette binary".to_string())?,
            env: Vec::new(),
            client: http::client()?,
            publisher: Publisher::new(config)?,
        })
    }
}

/// One newspaper day in progress.
pub struct Day {
    pub newsroom: Newsroom,
    pub config: Config,
    pub bindings: Bindings,
    pub edges: Edges,
    pub interrupt: Interrupt,
}

impl Day {
    pub fn root(&self) -> PathBuf {
        self.newsroom.root().to_path_buf()
    }

    pub fn at(&self, reference: &Ref) -> PathBuf {
        self.newsroom.store().path(reference)
    }

    pub fn reference(&self, path: &Path) -> Result<Ref> {
        self.newsroom.store().reference(path)
    }
}

/// A task's concrete inputs, in prompt order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs(Vec<Input>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub label: String,
    pub value: String,
}

impl Inputs {
    #[must_use]
    pub fn path(self, label: &str, path: &Path) -> Self {
        self.text(label, path.display().to_string())
    }

    #[must_use]
    pub fn text(mut self, label: &str, value: impl Into<String>) -> Self {
        self.0.push(Input { label: label.to_string(), value: value.into() });
        self
    }

    pub fn get(&self, label: &str) -> Option<&str> {
        self.0.iter().find(|input| input.label == label).map(|input| input.value.as_str())
    }
}

pub enum Handed<T> {
    Accepted { output: PathBuf, value: T },
    Failed(String),
}

pub fn prompt(craft: &str, kind: TaskKind, inputs: &Inputs, output: &Path, repair: Option<&str>) -> String {
    let mut handover = doctrine::handover(kind).trim().to_string();
    if let Some(problem) = repair {
        handover = format!("{handover}\n\n{}\n\nProblem: {problem}", doctrine::REPAIR.trim());
    }
    let mut paths: Vec<String> = inputs.0.iter().map(|input| format!("- {}: {}", input.label, input.value)).collect();
    paths.push(format!("- output directory: {}", output.display()));
    format!(
        "# Charter\n\n{}\n\n# Current {} craft\n\n{}\n\n# Hand-over\n\n{handover}\n\n# Concrete paths\n\n{}\n",
        doctrine::CHARTER.trim(),
        kind.role().name(),
        craft.trim(),
        paths.join("\n")
    )
}

/// Runs one hand-over to acceptance or recorded failure.
pub fn run_task<T>(
    day: &mut Day,
    kind: TaskKind,
    task: &str,
    inputs: &Inputs,
    accept: impl Fn(&Path) -> std::result::Result<T, String>,
) -> Result<Handed<T>> {
    let cycle = day.newsroom.active()?.clone();
    let store = day.newsroom.store().clone();
    let task_dir = Ref::new(format!("work/{}/tasks/{task}", cycle.id))?;
    let inputs_ref = task_dir.join("inputs.json")?;
    if store.exists(&inputs_ref)? {
        let saved: Inputs = store.read_json(&inputs_ref)?;
        if saved != *inputs {
            return Err(Error::new(format!("the inputs of {task} changed after it was first launched")));
        }
    } else {
        store.replace_json(&inputs_ref, inputs)?;
    }
    if cycle.tasks.contains_key(task) || cycle.invocation.is_some() {
        return Err(Error::new(format!(
            "{task} was left unresolved by an interrupted command; this runtime does not resume an interrupted task"
        )));
    }
    let (mut attempt, mut repair) = (0, None::<String>);
    loop {
        attempt += 1;
        let (output, facts) = launch_attempt(day, kind, task, &task_dir, attempt, repair.as_deref(), inputs)?;
        let judged = judge(&facts, &output, &accept);
        if let Some(handed) = conclude(day, task, attempt, &mut repair, output, judged)? {
            return Ok(handed);
        }
    }
}

/// Settles a judged return: accepted, or failed when it was already the
/// repair; otherwise keeps its problem for the one repair and returns `None`.
fn conclude<T>(
    day: &mut Day,
    task: &str,
    attempt: u32,
    repair: &mut Option<String>,
    output: PathBuf,
    judged: std::result::Result<T, String>,
) -> Result<Option<Handed<T>>> {
    match judged {
        Ok(value) => {
            let reference = day.reference(&output)?;
            settle(day, task, TaskResult::Accepted { output: reference })?;
            Ok(Some(Handed::Accepted { output, value }))
        }
        Err(problem) if repair.is_some() => {
            settle(day, task, TaskResult::Failed { attempt, problem: problem.clone() })?;
            Ok(Some(Handed::Failed(problem)))
        }
        Err(problem) => {
            *repair = Some(problem);
            Ok(None)
        }
    }
}

/// Whether a settled attempt's return is usable.
fn judge<T>(
    facts: &ExitFacts,
    output: &Path,
    accept: &impl Fn(&Path) -> std::result::Result<T, String>,
) -> std::result::Result<T, String> {
    match (facts.code, facts.signal) {
        (Some(0), _) => accept(output),
        (Some(code), _) => Err(format!("the agent exited with status {code}")),
        (None, Some(signal)) => Err(format!("the agent was killed by signal {signal}")),
        (None, None) => Err("the agent's exit status is unknown".to_string()),
    }
}

fn settle(day: &mut Day, task: &str, result: TaskResult) -> Result<()> {
    day.newsroom.update(|record| {
        if let Some(cycle) = record.cycle.as_mut() {
            cycle.invocation = None;
            cycle.tasks.insert(task.to_string(), result);
        }
    })
}

fn launch_attempt(
    day: &mut Day,
    kind: TaskKind,
    task: &str,
    task_dir: &Ref,
    attempt: u32,
    repair: Option<&str>,
    inputs: &Inputs,
) -> Result<(PathBuf, ExitFacts)> {
    let store = day.newsroom.store().clone();
    let dir_ref = task_dir.join(&format!("attempt-{attempt}"))?;
    let dir = store.path(&dir_ref);
    if dir.exists() {
        fs::remove_dir_all(&dir).context(|| format!("cannot clear {}", dir.display()))?;
    }
    let output = dir.join("output");
    fs::create_dir_all(&output).context(|| format!("cannot create {}", output.display()))?;
    let craft = craft::text(store.root(), kind.role())?;
    fs::write(dir.join("prompt.txt"), prompt(&craft, kind, inputs, &output, repair))
        .context(|| format!("cannot write the prompt for {task}"))?;
    day.newsroom.update(|record| {
        if let Some(cycle) = record.cycle.as_mut() {
            cycle.invocation = Some(Invocation {
                task: task.to_string(),
                attempt,
                dir: dir_ref.clone(),
                repair: repair.map(String::from),
            });
        }
    })?;
    let binding = day.bindings.for_role(kind.role()).clone();
    let spec = LaunchSpec {
        gate: day.edges.gazette.clone(),
        argv: binding.argv(&dir),
        cwd: store.root().to_path_buf(),
        env: day.edges.env.clone(),
        stdin: dir.join("prompt.txt"),
        dir: dir.clone(),
        facts: serde_json::json!({
            "role": kind.role().name(),
            "task": task,
            "harness": binding.harness,
            "model": binding.model,
            "effort": binding.effort,
        }),
        settle_grace: agent_launch::SETTLE_GRACE,
    };
    let facts = agent_launch::launch(&spec, &day.interrupt).map_err(|error| Error::new(format!("{task}: {error}")))?;
    if binding.harness == Harness::Claude {
        copy_last_result(&dir)?;
    }
    Ok((output, facts))
}

/// Keeps a `claude` role's closing message beside its invocation.
fn copy_last_result(dir: &Path) -> Result<()> {
    let Ok(stream) = fs::read_to_string(dir.join(agent_launch::STDOUT)) else {
        return Ok(());
    };
    let last = stream
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "result" && event["result"].is_string())
        .and_then(|event| event["result"].as_str().map(String::from));
    if let Some(message) = last {
        fs::write(dir.join("last-message.txt"), message).context(|| "cannot keep the closing message".to_string())?;
    }
    Ok(())
}
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p gazette && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Run each hand-over through the gate with saved inputs and one repair"
```

---

### Task 14: The editorial day: `gazette cycle` and `gazette inspect`

**Files:**
- Create: `crates/gazette/src/preflight.rs`, `crates/gazette/src/corrections.rs`, `crates/gazette/src/day/mod.rs`, `crates/gazette/src/day/observing.rs`, `crates/gazette/src/day/pitching.rs`, `crates/gazette/src/day/meeting.rs`, `crates/gazette/src/day/reporting.rs`, `crates/gazette/src/day/writing.rs`, `crates/gazette/src/day/standards.rs`, `crates/gazette/src/day/finishing.rs`, `crates/gazette/src/day/delivering.rs`, `crates/gazette/src/day/review.rs`
- Create (guarantee suite): `crates/gazette/tests/day.rs`, `crates/gazette/tests/handovers.rs`, `crates/gazette/tests/newsroom.rs`, `crates/gazette/tests/configuration.rs`, `crates/gazette/tests/learning.rs`, `crates/gazette/tests/delivery.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod corrections; pub mod day; pub mod preflight;`), `crates/gazette/src/cli.rs` (add `Cycle` and `Inspect`)

**Interfaces:**
- Consumes: everything above.
- Produces:
  - `gazette::day::{run_cycle(Config, CycleId) -> Result<u8>, run(&mut Day) -> Result<u8>, Step::{Next(Stage), Stop(u8)}}`; crate-internal `close(&mut Newsroom, &CycleResult)`, `remove_work(&Store, &CycleId)`, `hold(Option<Observed>, String) -> Step`, `render_command(&Day, &StoryId) -> String`, `quote(&str) -> String`, `held_sources(&Day, &[Ref]) -> String`.
  - `gazette::preflight::check(&Config, &Bindings) -> Result<()>`.
  - `gazette::corrections::{PendingCorrection, queue(store, cycle, story, notice: &str, queued_at, position) -> Result<String>}` (returns the correction ID).
  - `Command::Cycle { config, cycle }`, `Command::Inspect { config, cycle: Option<CycleId> }`.

| Stage | Work | Next |
| --- | --- | --- |
| Observing | Capture a baseline and compare it with the latest comparable one | Pitching, round 1 |
| Pitching | The reporter writes pitches and a recommendation | Meeting |
| Meeting | The editor assigns a pitch, sends back once, or holds | Reporting; Pitching round 2; Review with hold |
| Reporting | The reporter reports, captures sources and updates the beat | Writing |
| Writing | The writer makes `article.json`, rendered in a preview | Standards |
| Standards | Standards reads the page against the reporting | Finishing |
| Finishing | The editor finishes and approves, sends back once to reporter or writer, or spikes | Delivering; Reporting or Writing round 2; Review with spike |
| Delivering | Deliver the approved page | Review with approved |
| Review | The reader's editor reviews; learning and corrections are applied | the cycle's result |

A second unusable return at any stage holds the cycle and goes to Review with
the failure recorded. The story ID is the cycle ID. Before a cycle claims its
ID, Gazette validates the configuration, confirms through `rad self --did` and
`rad self --alias` that `RAD_HOME` holds the Gazette identity with the alias
`Gazette`, parses the role bindings and finds every bound harness on `PATH`.
`gazette cycle` takes the lock, settles a cycle whose result already exists,
and refuses to start while another cycle is active. This task starts a new
cycle at `Observing`; Task 15 puts `Corrections` first.

The input labels are part of the hand-over notes' contract and must be exactly
these, in this order:

| Task | Inputs |
| --- | --- |
| `reporter-pitch-N` | observation, observation comparison, beat notes, delivered coverage, [editor's challenge] |
| `editor-meeting-N` | pitches, recommendation, pitch reporting, observation, observation comparison, beat notes, delivered coverage, [first meeting note] |
| `reporter-report-N` | assignment, meeting account, observation, beat notes, delivered coverage, held evidence, [editor's finishing send-back] |
| `writer-N` | assignment, meeting account, delivered coverage, reporting, held source descriptors, render command, [editor's finishing send-back, current article, current page] |
| `standards-N` | page, reporting, held evidence |
| `editor-finish-N` | assignment, reporting, writer article, writer page, held source descriptors, standards findings, meeting account, beat notes, delivered coverage, render command, [writer's note], [first finishing note] |
| `readers-editor` | completed cycle, cycle outcome, delivered coverage, published releases, newsroom craft repository, beat notes, [observation, observation comparison] |

`held source descriptors` is a JSON array of absolute descriptor paths. The
render command is `<gazette> render --newsroom <newsroom> --article
<output>/article.json --story <story> --output <output>/preview --base-url
<public_base_url>`, with `<gazette>` the absolute path of the running binary and
every path quoted for a POSIX shell when it needs quoting.

- [ ] **Step 1: Write the failing guarantee tests**

`crates/gazette/tests/day.rs`:

```rust
//! The newspaper day routes every decision to the right successor.

mod support;

use gazette_fakes::harness::{TITLE, value};
use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn tasks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn an_approved_story_is_delivered_and_reviewed() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks(),
        tasks(&["reporter-pitch-1", "editor-meeting-1", "reporter-report-1", "writer-1", "standards-1", "editor-finish-1", "readers-editor"])
    );
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "approved");
    assert_eq!(result["reviewed"], true);
    assert!(result["receipt"].is_string() && result["baseline"].is_string());
    let (status, page) = world.public(&format!("stories/{CYCLE}/index.html"));
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(page.contains(TITLE));
    assert!(page.contains("By Gazette · <time datetime="));
    let record = world.record();
    assert!(record["cycle"].is_null());
    assert_eq!(record["publication"]["status"], "delivered");
    assert!(!world.newsroom.join("work").join(CYCLE).exists());
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    assert_eq!(coverage["stories"][0]["story_id"], CYCLE);
    assert!(world.newsroom.join("beats/beat.md").is_file());
}

#[test]
fn a_meeting_send_back_returns_the_reporter_with_the_editors_note() {
    let world = World::new();
    world.plan(json!({"editor-meeting": ["send_back", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[..5],
        tasks(&["reporter-pitch-1", "editor-meeting-1", "reporter-pitch-2", "editor-meeting-2", "reporter-report-1"])
    );
    let challenge = value(&world.prompt("reporter-pitch-2"), "editor's challenge").unwrap().to_string();
    assert!(challenge.ends_with("tasks/editor-meeting-1/attempt-1/output/meeting.md"), "{challenge}");
    let first_note = value(&world.prompt("editor-meeting-2"), "first meeting note").unwrap().to_string();
    assert_eq!(first_note, challenge);
    assert!(value(&world.prompt("editor-meeting-1"), "first meeting note").is_none());
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_meeting_hold_goes_straight_to_review() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.tasks(), tasks(&["reporter-pitch-1", "editor-meeting-1", "readers-editor"]));
    assert_eq!(world.result(CYCLE)["outcome"], "hold");
    assert_eq!(world.activations(), 0);
}

#[test]
fn a_finishing_send_back_to_the_reporter_reruns_reporting_writing_and_standards() {
    let world = World::new();
    world.plan(json!({"editor-finish": ["send_reporter", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[5..],
        tasks(&["editor-finish-1", "reporter-report-2", "writer-2", "standards-2", "editor-finish-2", "readers-editor"])
    );
    let note = value(&world.prompt("reporter-report-2"), "editor's finishing send-back").unwrap().to_string();
    assert!(note.ends_with("tasks/editor-finish-1/attempt-1/output/finish.md"), "{note}");
    let writer = world.prompt("writer-2");
    assert!(value(&writer, "current article").unwrap().ends_with("tasks/editor-finish-1/attempt-1/output/article.json"));
    assert!(value(&writer, "current page").unwrap().ends_with(&format!("output/preview/stories/{CYCLE}/index.html")));
    assert_eq!(value(&writer, "editor's finishing send-back").unwrap(), note);
    assert_eq!(value(&world.prompt("editor-finish-2"), "first finishing note").unwrap(), note);
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_finishing_send_back_to_the_writer_skips_reporting() {
    let world = World::new();
    world.plan(json!({"editor-finish": ["send_writer", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[5..],
        tasks(&["editor-finish-1", "writer-2", "standards-2", "editor-finish-2", "readers-editor"])
    );
}

#[test]
fn a_spike_goes_to_review_without_delivery() {
    let world = World::new();
    world.plan(json!({"editor-finish": "spike"}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.result(CYCLE)["outcome"], "spike");
    assert_eq!(world.activations(), 0);
}

#[test]
fn an_uppercase_png_capture_becomes_a_published_figure() {
    let world = World::new();
    world.plan(json!({"reporter-report": "upper-png", "writer": "figure"}));
    succeeded(&world.cycle(CYCLE));
    let assets: Vec<String> = fs::read_dir(world.target.root.join("current/evidence/assets"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(assets.len(), 1);
    assert!(assets[0].ends_with(".png"));
    let page = String::from_utf8(world.public(&format!("stories/{CYCLE}/index.html")).1).unwrap();
    assert!(page.contains(r#"<img src="/evidence/assets/"#));
}

#[test]
fn a_completed_cycle_is_reported_complete_without_running_again() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle(CYCLE));
    let launched = world.tasks().len();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.tasks().len(), launched);
}

#[test]
fn another_cycle_waits_for_an_unfinished_one() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    let first = world.cycle(CYCLE);
    assert_eq!(first.status.code(), Some(1), "{}", stderr(&first));
    let second = world.cycle("2026-10-02");
    assert_eq!(second.status.code(), Some(2));
    assert!(stderr(&second).contains("cycle 2026-10-01 is unfinished"), "{}", stderr(&second));
}
```

`crates/gazette/tests/handovers.rs`:

```rust
//! Every role receives the charter, its craft, its hand-over and concrete paths.

mod support;

use gazette::doctrine;
use gazette::roles::{Role, TaskKind};
use gazette_fakes::harness::value;
use serde_json::json;
use support::{GAZETTE, World, succeeded};

const CYCLE: &str = "2026-10-01";

#[test]
fn a_prompt_carries_charter_craft_hand_over_and_paths_in_order() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    let prompt = world.prompt("reporter-pitch-1");
    assert!(prompt.starts_with(&format!("# Charter\n\n{}\n\n", doctrine::CHARTER.trim())));
    let parts = [
        "# Current reporter craft",
        doctrine::craft(Role::Reporter).trim(),
        "# Hand-over",
        doctrine::handover(TaskKind::ReporterPitch).trim(),
        "# Concrete paths",
        "- observation: ",
        "- observation comparison: ",
        "- beat notes: ",
        "- delivered coverage: ",
        "- output directory: ",
    ];
    let positions: Vec<usize> = parts.iter().map(|part| prompt.find(part).unwrap_or_else(|| panic!("{part}"))).collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{positions:?}");
    assert!(prompt.trim_end().lines().last().unwrap().ends_with("tasks/reporter-pitch-1/attempt-1/output"));
    assert!(world.prompt("standards-1").contains("# Current standards craft"));
    assert!(world.prompt("readers-editor").contains("# Current readers-editor craft"));
    let command = value(&world.prompt("writer-1"), "render command").unwrap().to_string();
    assert!(command.starts_with(&format!("{GAZETTE} render --newsroom ")), "{command}");
    assert!(command.contains(&format!("--story {CYCLE} ")));
}

#[test]
fn a_repair_carries_its_problem() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "default"]}));
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("writer-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains(doctrine::REPAIR.trim()));
    assert!(prompts[1].contains("Problem: ") && prompts[1].contains("evidence/sources/missing.json"), "{}", prompts[1]);
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_second_unusable_return_holds_the_cycle() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "bad-citation"]}));
    succeeded(&world.cycle(CYCLE));
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "hold");
    assert!(result["failure"].as_str().unwrap().contains("missing.json"));
    let tasks = world.tasks();
    assert!(!tasks.iter().any(|task| task.starts_with("editor-finish")));
    assert_eq!(tasks.last().unwrap(), "readers-editor");
}

#[test]
fn a_nonzero_exit_is_repaired() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["crash", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert!(world.prompt("reporter-pitch-1").contains("Problem: the agent exited with status 7"));
}

#[test]
fn each_malformed_article_receives_its_repair() {
    for mode in ["bad-type", "bad-paragraph", "bad-list", "bad-comparison", "bad-figure", "unknown-field"] {
        let world = World::new();
        world.plan(json!({"writer": [mode, "default"]}));
        succeeded(&world.cycle(CYCLE));
        let prompts = world.prompts("writer-1");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(prompts[1].contains("Problem: "), "{mode}");
    }
}

#[test]
fn the_render_command_quotes_a_newsroom_path_with_spaces() {
    let world = World::new();
    let spaced = world.root().join("news room");
    let text = world.config_text().replace(&world.newsroom.display().to_string(), &spaced.display().to_string());
    world.write_config(&text);
    succeeded(&world.cycle(CYCLE));
    let command = value(&world.prompt("writer-1"), "render command").unwrap().to_string();
    assert!(command.contains(&format!("--newsroom '{}' ", spaced.display())), "{command}");
}
```

`crates/gazette/tests/newsroom.rs`:

```rust
//! Founding, the marker, the lock and inspection through the binary.

mod support;

use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

#[test]
fn the_first_cycle_founds_a_marked_newsroom_atomically() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let marker: Value = serde_json::from_slice(&world.read("newsroom.json")).unwrap();
    assert_eq!(marker, json!({"format": "gazette-newsroom/1"}));
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert!(!world.root().join(".newsroom.gazette-founding").exists());
}

#[test]
fn an_unmarked_directory_is_refused() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    fs::write(world.newsroom.join("notes.txt"), "mine").unwrap();
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).starts_with("gazette: "));
    assert!(stderr(&output).contains("configure a new newsroom path"), "{}", stderr(&output));
    assert!(world.tasks().is_empty());
}

#[test]
fn a_held_lock_refuses_a_second_command() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let lock = fs::File::options().append(true).open(world.newsroom.join(".gazette.lock")).unwrap();
    lock.try_lock().unwrap();
    let output = world.cycle("2026-10-02");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("an in-flight Gazette command holds the newsroom lock"));
}

#[test]
fn the_seed_must_report_the_configured_node_before_founding() {
    let world = World::new();
    world.seed.update(|state| state.node_id = "z6MkSomeOtherNode".into());
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(!world.newsroom.exists());
}

#[test]
fn inspect_prints_the_record_and_a_finished_result() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let config = world.config.to_str().unwrap().to_string();
    let record: Value = serde_json::from_slice(&succeeded(&world.gazette(&["inspect", "--config", &config])).stdout).unwrap();
    assert!(record["cycle"].is_null());
    let result: Value =
        serde_json::from_slice(&succeeded(&world.gazette(&["inspect", "--config", &config, "--cycle", "2026-10-01"])).stdout).unwrap();
    assert_eq!(result["outcome"], "hold");
    let missing = world.gazette(&["inspect", "--config", &config, "--cycle", "2026-10-09"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr(&missing).contains("no result"), "{}", stderr(&missing));
}

#[test]
fn inspect_founds_nothing_at_a_missing_path() {
    let world = World::new();
    let output = world.gazette(&["inspect", "--config", world.config.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("no newsroom exists"), "{}", stderr(&output));
    assert!(!world.newsroom.exists());
}
```

`crates/gazette/tests/configuration.rs`:

```rust
//! Configuration and the checks made before a cycle claims its ID.

mod support;

use std::fs;
use support::{World, stderr};

#[test]
fn unknown_configuration_keys_and_tables_are_refused() {
    let world = World::new();
    let with_key = world.config_text().replace("ssh_destination", "release_root = \"/var/www/gazette\"\nssh_destination");
    world.write_config(&with_key);
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("release_root"), "{}", stderr(&output));
    world.write_config(&format!("{}\n[agents]\nreporter = \"advanced\"\n", world.config_text()));
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("agents"), "{}", stderr(&output));
}

#[test]
fn a_missing_harness_fails_before_the_cycle_is_claimed() {
    let world = World::new();
    fs::remove_file(world.bin.join("claude")).unwrap();
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("claude"), "{}", stderr(&output));
    assert!(!world.newsroom.exists());
}

#[test]
fn rad_home_must_hold_the_gazette_identity() {
    let world = World::new();
    gazette_fakes::rad::write_profile(&world.rad_home, support::DID, "Someone");
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("alias"), "{}", stderr(&output));
    gazette_fakes::rad::write_profile(&world.rad_home, "did:key:z6MkAnotherIdentity", "Gazette");
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("did:key:z6MkAnotherIdentity"), "{}", stderr(&output));
    assert!(!world.newsroom.exists());
}

#[test]
fn a_cycle_id_outside_the_pattern_is_refused() {
    let world = World::new();
    let output = world.cycle("../escape");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).starts_with("gazette: "), "{}", stderr(&output));
}
```

`crates/gazette/tests/learning.rs`:

```rust
//! The reader's editor's learning reaches the craft repository and the corrections queue.

mod support;

use gazette_fakes::harness::{CORRECTION_NOTICE, LEARNED_REPORTER};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

#[test]
fn a_craft_revision_is_committed_and_used_by_the_next_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["revise", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    assert_eq!(world.craft_log(), ["Revise the reporter's craft", "Founding craft"]);
    assert_eq!(fs::read_to_string(world.newsroom.join("craft/reporter.md")).unwrap(), LEARNED_REPORTER);
    succeeded(&world.cycle("2026-10-02"));
    let prompts = world.prompts("reporter-pitch-1");
    assert!(!prompts[0].contains("A learned fixture lesson."));
    assert!(prompts[1].contains("A learned fixture lesson."));
}

#[test]
fn a_failed_review_is_retained_and_the_outcome_stands() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["malformed", "malformed"]}));
    succeeded(&world.cycle("2026-10-01"));
    let result = world.result("2026-10-01");
    assert_eq!(result["outcome"], "approved");
    assert_eq!(result["reviewed"], false);
    assert!(result["review_failure"].is_string());
    let diagnostic = String::from_utf8(world.read("cycles/2026-10-01-review-failure.txt")).unwrap();
    assert!(diagnostic.starts_with("The reader's editor's hand-over failed after its repair: "));
    assert_eq!(world.craft_log().len(), 1);
}

#[test]
fn a_correction_notice_is_queued_for_the_next_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle("2026-10-01"));
    let pending: Vec<_> = fs::read_dir(world.newsroom.join("corrections"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    assert_eq!(pending.len(), 1);
    let record: Value = serde_json::from_slice(&fs::read(&pending[0]).unwrap()).unwrap();
    assert_eq!(record["story_id"], "2026-10-01");
    let id = pending[0].file_stem().unwrap().to_string_lossy().into_owned();
    assert_eq!(id.len(), 24);
    assert_eq!(fs::read_to_string(world.newsroom.join(format!("corrections/notices/{id}.md"))).unwrap(), CORRECTION_NOTICE);
}
```

`crates/gazette/tests/delivery.rs`:

```rust
//! Delivery through the binary: the release, its readback and its statuses.

mod support;

use gazette_fakes::target::Fault;
use serde_json::Value;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

#[test]
fn the_first_delivery_publishes_the_page_the_feed_and_the_manifest() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    let feed: Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    assert_eq!(feed["stories"][0]["url"], format!("{}/stories/{CYCLE}/", world.target.url()));
    assert_eq!(feed["stories"][0]["published"], time::OffsetDateTime::now_utc().date().to_string());
    let manifest: Value = serde_json::from_slice(&world.public("release.json").1).unwrap();
    assert_eq!(manifest["article"], format!("stories/{CYCLE}/index.html"));
    let receipt = world.record()["last_receipt"].as_str().unwrap().to_string();
    let receipt: Value = serde_json::from_slice(&world.read(&receipt)).unwrap();
    assert_eq!(receipt["release_id"], manifest["release_id"]);
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let world = World::new();
    world.target.fault(&format!("stories/{CYCLE}/index.html"), Fault::Bytes(b"tampered".to_vec()));
    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("blocked"), "{}", stderr(&output));
    let record = world.record();
    assert_eq!(record["publication"]["status"], "blocked");
    assert_eq!(record["cycle"]["stage"]["stage"], "delivering");
    assert!(!world.tasks().contains(&"readers-editor".to_string()));
}
```

Each guarantee test must be run now and seen to fail — the binary has no
`cycle` or `inspect` command, so every cycle exits 2 without launching a role.
Record that output in the task report.

- [ ] **Step 2: Run the guarantee tests to verify they fail**

Run: `cargo test -p gazette --test day --test handovers --test newsroom --test configuration --test learning --test delivery`
Expected: FAIL — `gazette: unrecognized subcommand 'cycle'` for every cycle; assertions on routes, prompts and results fail.

- [ ] **Step 3: Implement `preflight.rs` and `corrections.rs`**

`preflight.rs`:

```rust
//! What a cycle checks before it claims its ID: the Gazette identity in
//! `RAD_HOME` and every bound harness on `PATH`.

use crate::bindings::Bindings;
use crate::config::Config;
use crate::error::{Context, Error, Result};
use std::process::Command;

pub fn check(config: &Config, bindings: &Bindings) -> Result<()> {
    identity(config)?;
    bindings.require_harnesses(std::env::var_os("PATH").as_deref())
}

fn identity(config: &Config) -> Result<()> {
    if !config.rad_home.is_dir() {
        return Err(Error::new(format!("RAD_HOME {} does not exist", config.rad_home.display())));
    }
    let did = rad(config, "--did")?;
    if did != config.public_key {
        return Err(Error::new(format!(
            "RAD_HOME {} holds {did}, not the configured {}",
            config.rad_home.display(),
            config.public_key
        )));
    }
    let alias = rad(config, "--alias")?;
    if alias != "Gazette" || alias != config.alias {
        return Err(Error::new(format!(
            "the identity in RAD_HOME has the alias {alias:?}; Gazette's identity and identity.alias must both be Gazette"
        )));
    }
    Ok(())
}

fn rad(config: &Config, flag: &str) -> Result<String> {
    let output = Command::new("rad")
        .args(["self", flag])
        .env("RAD_HOME", &config.rad_home)
        .output()
        .context(|| "rad cannot be started; install it on PATH".to_string())?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "rad self {flag} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
```

`corrections.rs`:

```rust
//! Correction notices the reader's editor issues. Each waits under
//! `corrections/` until the next cycle's editor corrects the published story.

use crate::error::Result;
use crate::ids::{CycleId, StoryId};
use crate::json;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingCorrection {
    pub story_id: StoryId,
    pub notice: Ref,
    pub cycle: CycleId,
    #[serde(with = "time::serde::rfc3339")]
    pub queued_at: OffsetDateTime,
    /// The notice's place among the review's corrections.
    pub position: usize,
}

/// Stores the notice at `corrections/notices/<id>.md` and its pending record
/// at `corrections/<id>.json`. The ID is the first 24 hex of the SHA-256 of the
/// cycle, the story ID and the notice, so a repeated review writes the same files.
pub fn queue(
    store: &Store,
    cycle: &CycleId,
    story: &StoryId,
    notice: &str,
    queued_at: OffsetDateTime,
    position: usize,
) -> Result<String> {
    let identity = json!({"cycle": cycle, "story_id": story, "notice": notice});
    let id = json::sha256_hex(&json::to_bytes(&identity))[..24].to_string();
    let notice_ref = Ref::new(format!("corrections/notices/{id}.md"))?;
    store.write_once(&notice_ref, notice.as_bytes())?;
    let pending = PendingCorrection { story_id: story.clone(), notice: notice_ref, cycle: cycle.clone(), queued_at, position };
    store.write_json_once(&Ref::new(format!("corrections/{id}.json"))?, &pending)?;
    Ok(id)
}
```

- [ ] **Step 4: Implement `day/mod.rs`**

```rust
//! The newspaper day. Each stage is one function that owns its hand-over
//! paths, its acceptance and its successor; the loop saves each successor
//! before running it.

mod delivering;
mod finishing;
mod meeting;
mod observing;
mod pitching;
mod reporting;
mod review;
mod standards;
mod writing;

use crate::bindings::Bindings;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::{CycleId, StoryId};
use crate::newsroom::Newsroom;
use crate::preflight;
use crate::record::{ActiveCycle, CycleResult, Observed, Outcome, Stage};
use crate::store::{Ref, Store};
use crate::tasks::{Day, Edges};
use agent_launch::Interrupt;
use std::fs;
use std::io::ErrorKind;

#[allow(clippy::large_enum_variant, reason = "a step is consumed as soon as it is returned")]
pub enum Step {
    Next(Stage),
    Stop(u8),
}

/// Runs or resumes the newspaper day `id`.
pub fn run_cycle(config: Config, id: CycleId) -> Result<u8> {
    let bindings = Bindings::compiled()?;
    preflight::check(&config, &bindings)?;
    let mut newsroom = Newsroom::open_or_found(&config)?;
    if settle_completed(&mut newsroom, &id)? {
        return Ok(0);
    }
    claim(&mut newsroom, &id)?;
    let edges = Edges::production(&config)?;
    let mut day = Day { newsroom, config, bindings, edges, interrupt: Interrupt::new() };
    run(&mut day)
}

pub fn run(day: &mut Day) -> Result<u8> {
    loop {
        let stage = day.newsroom.active()?.stage.clone();
        match advance(day, stage)? {
            Step::Next(next) => day.newsroom.update(|record| {
                if let Some(cycle) = record.cycle.as_mut() {
                    cycle.stage = next;
                }
            })?,
            Step::Stop(code) => return Ok(code),
        }
    }
}

fn advance(day: &mut Day, stage: Stage) -> Result<Step> {
    match stage {
        Stage::Observing {} => observing::run(day),
        Stage::Pitching { observed, round, challenge } => pitching::run(day, observed, round, challenge),
        Stage::Meeting { observed, round, pitches, first_note } => meeting::run(day, observed, round, pitches, first_note),
        Stage::Reporting { assigned, round, send_back } => reporting::run(day, assigned, round, send_back),
        Stage::Writing { reported, round, send_back } => writing::run(day, reported, round, send_back),
        Stage::Standards { written, round, first_note } => standards::run(day, written, round, first_note),
        Stage::Finishing { checked, round, first_note } => finishing::run(day, checked, round, first_note),
        Stage::Delivering { checked, selection, .. } => delivering::run(day, checked, &selection),
        Stage::Review { outcome, observed, failure } => review::run(day, outcome, observed, failure),
    }
}

fn claim(newsroom: &mut Newsroom, id: &CycleId) -> Result<()> {
    match &newsroom.record().cycle {
        Some(active) if active.id == *id => Ok(()),
        Some(active) => Err(Error::new(format!("cycle {} is unfinished; finish or abandon it first", active.id))),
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
    if newsroom.record().cycle.as_ref().is_some_and(|cycle| cycle.id == *id) {
        newsroom.update(|record| record.cycle = None)?;
    }
    Ok(true)
}

pub(crate) fn remove_work(store: &Store, id: &CycleId) -> Result<()> {
    let path = store.path(&Ref::new(format!("work/{id}"))?);
    match fs::remove_dir_all(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::new(format!("cannot remove {}: {error}", path.display()))),
    }
}

/// Writes the cycle's result, removes its working folder and clears it.
pub(crate) fn close(newsroom: &mut Newsroom, result: &CycleResult) -> Result<()> {
    newsroom.store().write_json_once(&result_ref(&result.cycle)?, result)?;
    remove_work(newsroom.store(), &result.cycle)?;
    newsroom.update(|record| record.cycle = None)
}

/// A second unusable return holds the cycle for review.
pub(crate) fn hold(observed: Option<Observed>, problem: String) -> Step {
    Step::Next(Stage::Review { outcome: Outcome::Hold, observed, failure: Some(problem) })
}

pub(crate) fn render_command(day: &Day, story: &StoryId) -> String {
    format!(
        "{} render --newsroom {} --article <output>/article.json --story {story} --output <output>/preview --base-url {}",
        quote(&day.edges.gazette.display().to_string()),
        quote(&day.root().display().to_string()),
        day.config.public_base_url
    )
}

/// A word as a POSIX shell reads it back.
pub(crate) fn quote(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+:=@,".contains(c));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// The JSON array of absolute descriptor paths given as `held source descriptors`.
pub(crate) fn held_sources(day: &Day, sources: &[Ref]) -> String {
    let paths: Vec<String> = sources.iter().map(|source| day.at(source).display().to_string()).collect();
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
```

- [ ] **Step 5: Implement the stages**

`day/observing.rs`:

```rust
use super::Step;
use crate::error::{Error, Result};
use crate::json;
use crate::observe;
use crate::record::{Observed, Stage};
use crate::roles::Round;
use crate::store::Ref;
use crate::tasks::Day;
use serde::{Deserialize, Serialize};

/// Observation's progress in `work/<cycle>/observation.json`, so a restart
/// reuses a baseline already written instead of observing twice.
#[derive(Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Checkpoint {
    Capturing { known: Vec<Ref> },
    Baseline { baseline: Ref },
    Complete { baseline: Ref, comparison: Ref },
}

pub fn run(day: &mut Day) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let id = day.newsroom.active()?.id.clone();
    let checkpoint_ref = Ref::new(format!("work/{id}/observation.json"))?;
    let mut checkpoint = if store.exists(&checkpoint_ref)? {
        store.read_json(&checkpoint_ref)?
    } else {
        let fresh = Checkpoint::Capturing { known: observe::baselines(&store)? };
        store.replace_json(&checkpoint_ref, &fresh)?;
        fresh
    };
    if let Checkpoint::Capturing { known } = &checkpoint {
        let unclaimed: Vec<Ref> = observe::baselines(&store)?
            .into_iter()
            .filter(|reference| !known.contains(reference) && observe::read_baseline(&store, reference).is_ok())
            .collect();
        let baseline = match unclaimed.as_slice() {
            [] => observe::capture(&day.config, &store, &day.edges.client)?,
            [one] => one.clone(),
            _ => return Err(Error::new("observation recovery found more than one unclaimed baseline")),
        };
        checkpoint = Checkpoint::Baseline { baseline };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    if let Checkpoint::Baseline { baseline } = &checkpoint {
        let comparison = observe::compare(&store, baseline)?;
        let bytes = json::to_bytes(&comparison);
        let comparison_ref = Ref::new(format!("work/{id}/changes/{}.json", json::sha256_hex(&bytes)))?;
        store.write_once(&comparison_ref, &bytes)?;
        checkpoint = Checkpoint::Complete { baseline: baseline.clone(), comparison: comparison_ref };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    let Checkpoint::Complete { baseline, comparison } = checkpoint else {
        return Err(Error::new("the observation checkpoint did not complete"));
    };
    observe::read_baseline(&store, &baseline)?;
    Ok(Step::Next(Stage::Pitching { observed: Observed { baseline, comparison }, round: Round::First, challenge: None }))
}
```

`day/pitching.rs`:

```rust
use super::{Step, hold};
use crate::error::Result;
use crate::handover;
use crate::record::{Observed, Pitches, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use std::path::Path;

pub fn run(day: &mut Day, observed: Observed, round: Round, challenge: Option<Ref>) -> Result<Step> {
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
        Handed::Failed(problem) => Ok(hold(Some(observed), problem)),
        Handed::Accepted { output, value: files } => {
            let pitches = Pitches { output: day.reference(&output)?, files };
            Ok(Step::Next(Stage::Meeting { observed, round, pitches, first_note: challenge }))
        }
    }
}

/// `recommendation.md` and at least one `pitches/*.md`, each nonblank UTF-8.
fn accept(output: &Path) -> std::result::Result<Vec<String>, String> {
    handover::prose(&output.join("recommendation.md"), "recommendation.md")?;
    let entries = fs::read_dir(output.join("pitches")).map_err(|_| "pitches/ is missing".to_string())?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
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
```

`day/meeting.rs`:

```rust
use super::{Step, hold};
use crate::error::Result;
use crate::handover::{self, MeetingDecision};
use crate::ids::StoryId;
use crate::record::{Assigned, Observed, Outcome, Pitches, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, observed: Observed, round: Round, pitches: Pitches, first_note: Option<Ref>) -> Result<Step> {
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
    if let (Round::Second, Some(note)) = (round, &first_note) {
        inputs = inputs.path("first meeting note", &day.at(note));
    }
    let task = TaskKind::EditorMeeting.round(round);
    let files = pitches.files.clone();
    let handed = run_task(day, TaskKind::EditorMeeting, &task, &inputs, |output| {
        handover::prose(&output.join("meeting.md"), "meeting.md")?;
        let bytes = fs::read(output.join("decision.json")).map_err(|_| "decision.json is missing".to_string())?;
        MeetingDecision::parse(&bytes, &files, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(problem) => return Ok(hold(Some(observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let meeting = day.reference(&output.join("meeting.md"))?;
    Ok(Step::Next(match decision {
        MeetingDecision::Assign { pitch } => Stage::Reporting {
            assigned: Assigned {
                observed,
                meeting,
                assignment: pitches.output.join(&format!("pitches/{pitch}"))?,
                story: StoryId::from(&day.newsroom.active()?.id),
                held_sources: Vec::new(),
            },
            round: Round::First,
            send_back: None,
        },
        MeetingDecision::SendBack {} => Stage::Pitching { observed, round: Round::Second, challenge: Some(meeting) },
        MeetingDecision::Hold {} => Stage::Review { outcome: Outcome::Hold, observed: Some(observed), failure: None },
    }))
}
```

`day/reporting.rs`:

```rust
use super::{Step, hold};
use crate::error::{Context, Result};
use crate::handover::{self, SourceDescriptor};
use crate::json;
use crate::png_check;
use crate::record::{Assigned, Reported, SendBack, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use std::path::Path;

pub fn run(day: &mut Day, mut assigned: Assigned, round: Round, send_back: Option<SendBack>) -> Result<Step> {
    let root = day.root();
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assigned.assignment))
        .path("meeting account", &day.at(&assigned.meeting))
        .path("observation", &day.at(&assigned.observed.baseline))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .path("held evidence", &root.join("evidence"));
    if let Some(send_back) = &send_back {
        inputs = inputs.path("editor's finishing send-back", &day.at(&send_back.note));
    }
    let task = TaskKind::ReporterReport.round(round);
    let (output, sources) = match run_task(day, TaskKind::ReporterReport, &task, &inputs, accept)? {
        Handed::Failed(problem) => return Ok(hold(Some(assigned.observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let store = day.newsroom.store().clone();
    for (descriptor, bytes) in sources {
        let digest = json::sha256_hex(&bytes);
        let file = if is_png(&descriptor.file) {
            Ref::new(format!("evidence/assets/{digest}.png"))?
        } else {
            Ref::new(format!("evidence/held/{digest}"))?
        };
        store.write_once(&file, &bytes)?;
        let durable = json::to_bytes(&SourceDescriptor { file: file.to_string(), ..descriptor });
        let reference = Ref::new(format!("evidence/sources/{}.json", json::sha256_hex(&durable)))?;
        store.write_once(&reference, &durable)?;
        if !assigned.held_sources.contains(&reference) {
            assigned.held_sources.push(reference);
        }
    }
    let beat = fs::read(output.join("beat.md")).context(|| "cannot read beat.md".to_string())?;
    store.replace(&Ref::new("beats/beat.md")?, &beat)?;
    let reported = Reported { assigned, reporting: day.reference(&output)? };
    Ok(Step::Next(Stage::Writing { reported, round, send_back }))
}

pub(crate) fn is_png(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".png")
}

/// `reporting.md` and `beat.md` are prose; each `sources/*.json` is a source
/// descriptor whose file exists, and a `.png` file passes the PNG check.
fn accept(output: &Path) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, String> {
    handover::prose(&output.join("reporting.md"), "reporting.md")?;
    handover::prose(&output.join("beat.md"), "beat.md")?;
    let directory = output.join("sources");
    let mut names: Vec<String> = fs::read_dir(&directory)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut sources = Vec::new();
    for name in names {
        let bytes = fs::read(directory.join(&name)).map_err(|error| format!("sources/{name}: {error}"))?;
        let descriptor = SourceDescriptor::parse(&bytes).map_err(|problem| format!("sources/{name}: {problem}"))?;
        let file = output.join(&descriptor.file);
        let meta = fs::symlink_metadata(&file)
            .map_err(|_| format!("sources/{name} names {}, which is missing", descriptor.file))?;
        if !meta.is_file() {
            return Err(format!("sources/{name} names {}, which is not a regular file", descriptor.file));
        }
        let captured = fs::read(&file).map_err(|error| format!("{}: {error}", descriptor.file))?;
        if is_png(&descriptor.file) {
            png_check::check(&captured).map_err(|problem| format!("{}: {problem}", descriptor.file))?;
        }
        sources.push((descriptor, captured));
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_capture_is_recognized_whatever_the_case_of_its_suffix() {
        assert!(is_png("sources/chart.PNG"));
        assert!(is_png("sources/chart.png"));
        assert!(!is_png("sources/chart.png.txt"));
    }

    #[test]
    fn an_uppercase_png_capture_must_pass_the_png_check() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        fs::write(output.join("reporting.md"), "Reported.\n").unwrap();
        fs::write(output.join("beat.md"), "Remembered.\n").unwrap();
        fs::create_dir(output.join("sources")).unwrap();
        fs::write(output.join("sources/chart.PNG"), b"not a png").unwrap();
        let descriptor = r#"{"public_url":"https://example.org/c","captured_at":"t","description":"d","file":"sources/chart.PNG"}"#;
        fs::write(output.join("sources/chart.json"), descriptor).unwrap();
        assert!(accept(output).unwrap_err().contains("not a PNG"));
    }
}
```

`day/writing.rs`:

```rust
use super::{Step, held_sources, hold, render_command};
use crate::error::Result;
use crate::handover;
use crate::record::{Reported, SendBack, Stage, Written};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, reported: Reported, round: Round, send_back: Option<SendBack>) -> Result<Step> {
    let story = reported.assigned.story.clone();
    let root = day.root();
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&reported.assigned.assignment))
        .path("meeting account", &day.at(&reported.assigned.meeting))
        .path("delivered coverage", &root.join("coverage.json"))
        .path("reporting", &day.at(&reported.reporting).join("reporting.md"))
        .text("held source descriptors", held_sources(day, &reported.assigned.held_sources))
        .text("render command", render_command(day, &story));
    if let Some(send_back) = &send_back {
        inputs = inputs
            .path("editor's finishing send-back", &day.at(&send_back.note))
            .path("current article", &day.at(&send_back.article))
            .path("current page", &day.at(&send_back.page));
    }
    let task = TaskKind::Writer.round(round);
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::Writer, &task, &inputs, |output| {
        render::render_to_directory(&store, &output.join("article.json"), &story, &output.join("preview"), &base_url, None)?;
        let note = output.join("note.md");
        if fs::symlink_metadata(&note).is_err() {
            return Ok(false);
        }
        handover::prose(&note, "note.md").map(|_| true)
    })?;
    let (output, has_note) = match handed {
        Handed::Failed(problem) => return Ok(hold(Some(reported.assigned.observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let written = Written {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
        note: if has_note { Some(day.reference(&output.join("note.md"))?) } else { None },
        reported,
    };
    Ok(Step::Next(Stage::Standards { written, round, first_note: send_back.map(|send_back| send_back.note) }))
}
```

`day/standards.rs`:

```rust
use super::{Step, hold};
use crate::error::Result;
use crate::handover;
use crate::record::{Checked, Stage, Written};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};

pub fn run(day: &mut Day, written: Written, round: Round, first_note: Option<Ref>) -> Result<Step> {
    let inputs = Inputs::default()
        .path("page", &day.at(&written.page))
        .path("reporting", &day.at(&written.reported.reporting).join("reporting.md"))
        .path("held evidence", &day.root().join("evidence"));
    let task = TaskKind::Standards.round(round);
    let handed = run_task(day, TaskKind::Standards, &task, &inputs, |output| {
        handover::prose(&output.join("findings.md"), "findings.md").map(|_| ())
    })?;
    match handed {
        Handed::Failed(problem) => Ok(hold(Some(written.reported.assigned.observed), problem)),
        Handed::Accepted { output, .. } => {
            let checked = Checked { findings: day.reference(&output.join("findings.md"))?, written };
            Ok(Step::Next(Stage::Finishing { checked, round, first_note }))
        }
    }
}
```

`day/finishing.rs`:

```rust
use super::{Step, held_sources, hold, render_command};
use crate::article::Article;
use crate::coverage::VersionKind;
use crate::error::{Context, Error, Result};
use crate::handover::{self, FinishDecision, SendBackTarget};
use crate::publish::candidate;
use crate::record::{Checked, Outcome, SendBack, Stage};
use crate::render;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, checked: Checked, round: Round, first_note: Option<Ref>) -> Result<Step> {
    let root = day.root();
    let written = &checked.written;
    let assigned = &written.reported.assigned;
    let story = assigned.story.clone();
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assigned.assignment))
        .path("reporting", &day.at(&written.reported.reporting).join("reporting.md"))
        .path("writer article", &day.at(&written.article))
        .path("writer page", &day.at(&written.page))
        .text("held source descriptors", held_sources(day, &assigned.held_sources))
        .path("standards findings", &day.at(&checked.findings))
        .path("meeting account", &day.at(&assigned.meeting))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .text("render command", render_command(day, &story));
    if let Some(note) = &written.note {
        inputs = inputs.path("writer's note", &day.at(note));
    }
    if let Some(note) = &first_note {
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let task = TaskKind::EditorFinish.round(round);
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorFinish, &task, &inputs, |output| {
        handover::prose(&output.join("finish.md"), "finish.md")?;
        render::render_to_directory(&store, &output.join("article.json"), &story, &output.join("preview"), &base_url, None)?;
        let bytes = fs::read(output.join("decision.json")).map_err(|_| "decision.json is missing".to_string())?;
        FinishDecision::parse(&bytes, round)
    })?;
    let (output, decision) = match handed {
        Handed::Failed(problem) => return Ok(hold(Some(checked.written.reported.assigned.observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let finish = day.reference(&output.join("finish.md"))?;
    match decision {
        FinishDecision::Approve {} => {
            let bytes = fs::read(output.join("article.json")).context(|| "cannot read the approved article".to_string())?;
            let article = Article::parse(&bytes).map_err(Error::new)?;
            let sources = article.citations().into_iter().map(Ref::new).collect::<Result<Vec<_>>>()?;
            let name = candidate::story_name(&day.newsroom.active()?.id);
            let selection = candidate::record(day.newsroom.store(), &name, story, VersionKind::Article, &bytes, sources, None)?;
            Ok(Step::Next(Stage::Delivering { checked, finish, selection }))
        }
        FinishDecision::Spike {} => Ok(Step::Next(Stage::Review {
            outcome: Outcome::Spike,
            observed: Some(checked.written.reported.assigned.observed),
            failure: None,
        })),
        FinishDecision::SendBack { target } => {
            let send_back = SendBack {
                note: finish,
                article: day.reference(&output.join("article.json"))?,
                page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
            };
            Ok(Step::Next(match target {
                SendBackTarget::Reporter => Stage::Reporting {
                    assigned: checked.written.reported.assigned,
                    round: Round::Second,
                    send_back: Some(send_back),
                },
                SendBackTarget::Writer => Stage::Writing {
                    reported: checked.written.reported,
                    round: Round::Second,
                    send_back: Some(send_back),
                },
            }))
        }
    }
}
```

`day/delivering.rs`:

```rust
use super::Step;
use crate::error::Result;
use crate::publish::{self, DeliveryResult};
use crate::record::{Checked, Outcome, Stage};
use crate::store::Ref;
use crate::tasks::Day;
use time::OffsetDateTime;

pub fn run(day: &mut Day, checked: Checked, selection: &Ref) -> Result<Step> {
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(&mut day.newsroom, &day.config, &day.edges.publisher, selection, today)? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), selection, &receipted)?;
            Ok(Step::Next(Stage::Review {
                outcome: Outcome::Approved,
                observed: Some(checked.written.reported.assigned.observed),
                failure: None,
            }))
        }
        other => {
            eprintln!("gazette: {}", other.describe());
            Ok(Step::Stop(1))
        }
    }
}
```

`day/review.rs`:

```rust
use super::{Step, close};
use crate::corrections;
use crate::coverage::Coverage;
use crate::craft;
use crate::error::{Error, Result};
use crate::handover::{self, Learning};
use crate::ids::CycleId;
use crate::record::{CycleResult, Observed, Outcome};
use crate::roles::TaskKind;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Handed, Inputs, run_task};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use time::OffsetDateTime;

/// Written before the reader's editor is launched, so a restart reviews the
/// same outcome and queues the same corrections.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewOutcome {
    cycle: CycleId,
    outcome: Outcome,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
}

pub fn run(day: &mut Day, outcome: Outcome, observed: Option<Observed>, failure: Option<String>) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let id = day.newsroom.active()?.id.clone();
    let root = day.root();
    let outcome_ref = Ref::new(format!("work/{id}/review-outcome.json"))?;
    let saved = if store.exists(&outcome_ref)? {
        let saved: ReviewOutcome = store.read_json(&outcome_ref)?;
        if saved.cycle != id || saved.outcome != outcome {
            return Err(Error::new("the saved review outcome no longer matches the cycle"));
        }
        saved
    } else {
        let fresh = ReviewOutcome { cycle: id.clone(), outcome, started_at: OffsetDateTime::now_utc() };
        store.replace_json(&outcome_ref, &fresh)?;
        fresh
    };
    let mut inputs = Inputs::default()
        .path("completed cycle", &root.join("work").join(id.as_str()))
        .path("cycle outcome", &store.path(&outcome_ref))
        .path("delivered coverage", &root.join("coverage.json"))
        .path("published releases", &root.join("publications"))
        .path("newsroom craft repository", &root.join("craft"))
        .path("beat notes", &root.join("beats"));
    if let Some(observed) = &observed {
        inputs = inputs
            .path("observation", &day.at(&observed.baseline))
            .path("observation comparison", &day.at(&observed.comparison));
    }
    let handed = run_task(day, TaskKind::ReadersEditor, "readers-editor", &inputs, |output| accept(&store, output))?;
    let receipt = if outcome == Outcome::Approved { day.newsroom.record().last_receipt.clone() } else { None };
    let mut result = CycleResult {
        cycle: id.clone(),
        outcome,
        baseline: observed.map(|observed| observed.baseline),
        receipt,
        reviewed: true,
        failure,
        review_failure: None,
        reason: None,
    };
    match handed {
        Handed::Failed(problem) => {
            let diagnostic = format!("The reader's editor's hand-over failed after its repair: {problem}\n");
            store.write_once(&Ref::new(format!("cycles/{id}-review-failure.txt"))?, diagnostic.as_bytes())?;
            result.reviewed = false;
            result.review_failure = Some(problem);
        }
        Handed::Accepted { output, value: learning } => {
            let proposals: BTreeMap<_, _> = learning.craft.iter().map(|(role, path)| (*role, output.join(path))).collect();
            craft::apply(&root, &proposals)?;
            for (position, request) in learning.corrections.iter().enumerate() {
                let notice = handover::prose(&output.join(&request.notice), "the correction notice").map_err(Error::new)?;
                corrections::queue(&store, &id, &request.story_id, &notice, saved.started_at, position)?;
            }
        }
    }
    close(&mut day.newsroom, &result)?;
    Ok(Step::Stop(0))
}

/// `critique.md` is prose; `learning.json` names known roles with prose
/// replacements, and corrections of delivered stories with prose notices.
fn accept(store: &Store, output: &Path) -> std::result::Result<Learning, String> {
    handover::prose(&output.join("critique.md"), "critique.md")?;
    let bytes = fs::read(output.join("learning.json")).map_err(|_| "learning.json is missing".to_string())?;
    let learning = Learning::parse(&bytes)?;
    for (role, path) in &learning.craft {
        handover::prose(&output.join(path), &format!("the {} craft replacement {path}", role.name()))?;
    }
    let coverage = Coverage::load(store).map_err(|error| error.to_string())?;
    for request in &learning.corrections {
        if coverage.current(&request.story_id).is_none() {
            return Err(format!("learning.json asks to correct {}, which has not been delivered", request.story_id));
        }
        handover::prose(&output.join(&request.notice), &format!("the correction notice {}", request.notice))?;
    }
    Ok(learning)
}
```

- [ ] **Step 6: Add `cycle` and `inspect` to the command line**

In `cli.rs`, add to `Command`:

```rust
    /// Run or resume a newspaper day.
    Cycle {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        cycle: CycleId,
    },
    /// Print the newsroom record, or a finished cycle's result.
    Inspect {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        cycle: Option<CycleId>,
    },
```

and to `run`:

```rust
        Command::Cycle { config, cycle } => crate::day::run_cycle(config::load(&config)?, cycle),
        Command::Inspect { config, cycle } => inspect(&config::load(&config)?, cycle.as_ref()),
```

with:

```rust
fn inspect(config: &crate::config::Config, cycle: Option<&CycleId>) -> Result<u8> {
    if !config.newsroom.exists() {
        return Err(Error::new(format!(
            "no newsroom exists at {}; gazette cycle founds one",
            config.newsroom.display()
        )));
    }
    let record = crate::newsroom::read_record(&config.newsroom)?;
    let bytes = match cycle {
        None => json::to_bytes(&record),
        Some(cycle) => Store::new(&config.newsroom)
            .read(&crate::store::Ref::new(format!("cycles/{cycle}.json"))?)
            .map_err(|_| Error::new(format!("no result exists for cycle {cycle}")))?,
    };
    print!("{}", String::from_utf8_lossy(&bytes));
    Ok(0)
}
```

(`use crate::ids::CycleId;` at the top of `cli.rs`.)

- [ ] **Step 7: Run the full suite to verify it passes**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS. The guarantee suite runs dozens of complete days against the fakes and takes a minute or two.

- [ ] **Step 8: Commit**

```bash
git add crates/gazette Cargo.lock
git commit -m "Run the editorial day through gazette cycle and inspect its record"
```

---
### Task 15: Corrections

**Files:**
- Create: `crates/gazette/src/day/corrections.rs`, `crates/gazette/tests/corrections.rs`
- Modify: `crates/gazette/src/record.rs` (add two stages; start a cycle at `Corrections`), `crates/gazette/src/corrections.rs` (add `pending`, `Resolution`, `resolve`), `crates/gazette/src/day/mod.rs` (route the two stages)

**Interfaces:**
- Consumes: `corrections::{PendingCorrection, queue}` (Task 14), `Coverage`, `candidate::record`, `publish::{deliver, record_coverage, DeliveryResult, Receipted}`, `render::render_to_directory`, `run_task`, `held_sources`, `hold`.
- Produces:
  - `Stage::Corrections {}` and `Stage::CorrectionDelivery { correction: String, selection: Ref }`; `ActiveCycle::new` starts at `Stage::Corrections {}`.
  - `gazette::corrections::{pending(&Store) -> Result<Vec<(String, PendingCorrection)>>, Resolution { receipt: Ref, release: String }, resolve(&Store, id: &str, &Receipted) -> Result<()>}` — pending corrections are those without `corrections/resolved/<id>.json`, oldest first by `queued_at`, then `position`, then ID.

A new cycle starts at `Corrections`. For the oldest pending notice, the editor
receives the notice, the current published article and its held sources, and
returns a corrected `article.json` and a public `notice.md`; the cycle renders
them together before accepting the hand-over. Its candidate, at
`publications/candidates/correction-<id>/`, adds the public notice; delivery
renders it at the story's URL with the story's first date and resolves the
notice at `corrections/resolved/<id>.json` only after HTTPS readback. The day
returns to `Corrections` until none is pending, then observes. A correction
whose hand-over fails twice holds the cycle and stays pending, so it is retried
before the next observation.

| Stage | Work | Next |
| --- | --- | --- |
| Corrections | For the oldest pending notice, the editor corrects the published story | CorrectionDelivery; with none pending, Observing |
| CorrectionDelivery | Deliver the corrected page and resolve the notice | Corrections |

`editor-correction-<id>` inputs, in order: correction notice, published
article, held source descriptors.

- [ ] **Step 1: Write the failing guarantee tests**

`crates/gazette/tests/corrections.rs`:

```rust
//! A pending correction is delivered before observation, and an unresolved
//! one blocks new reporting.

mod support;

use gazette_fakes::harness::{PUBLIC_NOTICE, value};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

#[test]
fn a_pending_correction_is_delivered_before_observation() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    succeeded(&world.cycle("2026-10-02"));
    let tasks = world.tasks();
    assert!(tasks[7].starts_with("editor-correction-"), "{tasks:?}");
    assert_eq!(tasks[8], "reporter-pitch-1");
    let prompt = world.prompt(&tasks[7]);
    assert!(value(&prompt, "correction notice").unwrap().contains("/corrections/notices/"));
    assert!(value(&prompt, "published article").unwrap().ends_with("article.json"));
    assert!(value(&prompt, "held source descriptors").unwrap().starts_with('['));
    let page = String::from_utf8(world.public("stories/2026-10-01/index.html").1).unwrap();
    let notice = format!(
        r#"<aside class="correction"><h2>Correction</h2><p>{}</p></aside>"#,
        PUBLIC_NOTICE.trim()
    );
    assert!(page.contains(&notice), "{page}");
    let feed: Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    assert_eq!(feed["stories"].as_array().unwrap().len(), 2);
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let first = coverage["stories"].as_array().unwrap().iter().find(|story| story["story_id"] == "2026-10-01").unwrap();
    assert_eq!(first["versions"].as_array().unwrap().len(), 2);
    assert_eq!(first["current"], 1);
    assert_eq!(first["versions"][1]["kind"], "correction");
    assert_eq!(fs::read_dir(world.newsroom.join("corrections/resolved")).unwrap().count(), 1);
}

#[test]
fn an_unresolved_correction_blocks_new_reporting() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "default", "default"],
        "editor-correction": ["bad-type", "bad-type", "default"]
    }));
    succeeded(&world.cycle("2026-10-01"));
    succeeded(&world.cycle("2026-10-02"));
    let tasks = world.tasks();
    assert!(tasks[7].starts_with("editor-correction-") && tasks[8] == tasks[7], "{tasks:?}");
    assert_eq!(tasks[9], "readers-editor");
    let held = world.result("2026-10-02");
    assert_eq!(held["outcome"], "hold");
    assert!(held["baseline"].is_null());
    succeeded(&world.cycle("2026-10-03"));
    let tasks = world.tasks();
    assert_eq!(tasks[10], tasks[7]);
    assert_eq!(tasks[11], "reporter-pitch-1");
    assert_eq!(fs::read_dir(world.newsroom.join("corrections/resolved")).unwrap().count(), 1);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test corrections`
Expected: FAIL — the second cycle starts at observation, so `tasks[7]` is `reporter-pitch-1`, not an `editor-correction-` task.

- [ ] **Step 3: Extend the record and the corrections module**

In `record.rs`, add the two variants at the top of `Stage`:

```rust
    Corrections {},
    CorrectionDelivery { correction: String, selection: Ref },
```

and start every cycle there:

```rust
impl ActiveCycle {
    pub fn new(id: CycleId) -> Self {
        Self { id, stage: Stage::Corrections {}, invocation: None, tasks: BTreeMap::new() }
    }
}
```

Append to `corrections.rs` (with `use crate::publish::Receipted;`):

```rust
/// Pending corrections, oldest first.
pub fn pending(store: &Store) -> Result<Vec<(String, PendingCorrection)>> {
    let mut found = Vec::new();
    for name in store.list(&Ref::new("corrections")?)? {
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if store.exists(&Ref::new(format!("corrections/resolved/{id}.json"))?)? {
            continue;
        }
        let pending: PendingCorrection = store.read_json(&Ref::new(format!("corrections/{name}"))?)?;
        found.push((id.to_string(), pending));
    }
    found.sort_by(|(left_id, left), (right_id, right)| {
        left.queued_at
            .cmp(&right.queued_at)
            .then(left.position.cmp(&right.position))
            .then_with(|| left_id.cmp(right_id))
    });
    Ok(found)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolution {
    pub receipt: Ref,
    pub release: String,
}

/// Records the notice resolved by a verified delivery.
pub fn resolve(store: &Store, id: &str, receipted: &Receipted) -> Result<()> {
    let resolution = Resolution { receipt: receipted.receipt.clone(), release: receipted.release.clone() };
    store.write_json_once(&Ref::new(format!("corrections/resolved/{id}.json"))?, &resolution)
}
```

- [ ] **Step 4: Implement `day/corrections.rs` and route it**

```rust
use super::{Step, held_sources, hold};
use crate::article::Article;
use crate::corrections;
use crate::coverage::{Coverage, VersionKind};
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Stage;
use crate::render;
use crate::roles::TaskKind;
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use time::OffsetDateTime;

/// Hands the oldest pending notice to the editor, or moves on to observation.
pub fn run(day: &mut Day) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let Some((id, pending)) = corrections::pending(&store)?.into_iter().next() else {
        return Ok(Step::Next(Stage::Observing {}));
    };
    let version = Coverage::load(&store)?
        .current(&pending.story_id)
        .cloned()
        .ok_or_else(|| Error::new(format!("correction {id} names {}, which has no delivered version", pending.story_id)))?;
    let inputs = Inputs::default()
        .path("correction notice", &day.at(&pending.notice))
        .path("published article", &day.at(&version.article))
        .text("held source descriptors", held_sources(day, &version.sources));
    let task = format!("{}-{id}", TaskKind::EditorCorrection.name());
    let story = pending.story_id.clone();
    let base_url = day.config.public_base_url.clone();
    let handed = run_task(day, TaskKind::EditorCorrection, &task, &inputs, |output| {
        let notice = handover::prose(&output.join("notice.md"), "notice.md")?;
        render::render_to_directory(&store, &output.join("article.json"), &story, &output.join("preview"), &base_url, Some(&notice))?;
        Ok(notice)
    })?;
    let (output, notice) = match handed {
        Handed::Failed(problem) => return Ok(hold(None, problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let bytes = fs::read(output.join("article.json")).context(|| "cannot read the corrected article".to_string())?;
    let article = Article::parse(&bytes).map_err(Error::new)?;
    let sources = article.citations().into_iter().map(Ref::new).collect::<Result<Vec<_>>>()?;
    let selection = candidate::record(
        &store,
        &format!("correction-{id}"),
        story,
        VersionKind::Correction,
        &bytes,
        sources,
        Some(notice.trim().to_string()),
    )?;
    Ok(Step::Next(Stage::CorrectionDelivery { correction: id, selection }))
}

/// Delivers the corrected page and resolves its notice.
pub fn deliver(day: &mut Day, correction: &str, selection: &Ref) -> Result<Step> {
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(&mut day.newsroom, &day.config, &day.edges.publisher, selection, today)? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), selection, &receipted)?;
            corrections::resolve(day.newsroom.store(), correction, &receipted)?;
            Ok(Step::Next(Stage::Corrections {}))
        }
        other => {
            eprintln!("gazette: {}", other.describe());
            Ok(Step::Stop(1))
        }
    }
}
```

In `day/mod.rs`, add `mod corrections;` and the two arms of `advance`:

```rust
        Stage::Corrections {} => corrections::run(day),
        Stage::CorrectionDelivery { correction, selection } => corrections::deliver(day, &correction, &selection),
```

- [ ] **Step 5: Run the full suite to verify it passes**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, including every Task 14 guarantee test (a cycle with nothing pending moves from `Corrections` straight to `Observing`).

- [ ] **Step 6: Commit**

```bash
git add crates/gazette
git commit -m "Correct published stories before each day's observation"
```

---

### Task 16: Abandonment

**Files:**
- Create: `crates/gazette/src/day/abandon.rs`, `crates/gazette/tests/abandon.rs`
- Modify: `crates/gazette/src/record.rs` (add `Stage::observed`), `crates/gazette/src/day/mod.rs` (`mod abandon; pub use abandon::abandon;`), `crates/gazette/src/cli.rs` (add `Abandon`)

**Interfaces:**
- Consumes: `Newsroom::open`, `agent_launch::liveness`, `Record::unresolved_delivery`, `close`.
- Produces: `gazette::day::abandon(Config, CycleId, reason: &str) -> Result<u8>`; `Stage::observed(&self) -> Option<&Observed>`; `Command::Abandon { config, cycle, reason }`.

`gazette abandon --config PATH --cycle ID --reason TEXT` ends an active cycle
that has no live role and no unresolved delivery. It is refused once the
reader's editor has started (its `review-outcome.json` exists, or its task is
invoked or settled), while a launched role is live, and while a publication is
unresolved. It records the outcome `abandoned` with its reason, unreviewed,
and removes the working folder.

- [ ] **Step 1: Write the failing guarantee tests**

`crates/gazette/tests/abandon.rs`:

```rust
//! Abandonment ends an idle cycle, and only an idle one.

mod support;

use gazette_fakes::target::Fault;
use serde_json::json;
use std::time::{Duration, Instant};
use support::{World, kill, stderr, succeeded, wait_exit};

const CYCLE: &str = "2026-10-01";

fn abandon(world: &World, cycle: &str, reason: &str) -> std::process::Output {
    world.gazette(&["abandon", "--config", world.config.to_str().unwrap(), "--cycle", cycle, "--reason", reason])
}

/// Waits until `pid` has exited; a zombie awaiting its reaper counts as exited.
fn wait_gone(pid: i32) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while agent_launch::start_token(pid).is_some() {
        assert!(Instant::now() < deadline, "process {pid} did not exit");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_abandoned_cycle_records_its_reason_and_clears_the_newsroom() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    succeeded(&abandon(&world, CYCLE, "  The observation is incomplete.  "));
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "abandoned");
    assert_eq!(result["reviewed"], false);
    assert_eq!(result["reason"], "The observation is incomplete.");
    assert!(result["baseline"].is_string());
    assert!(world.record()["cycle"].is_null());
    assert!(!world.newsroom.join("work").join(CYCLE).exists());
    world.faults(json!({}));
    succeeded(&world.cycle("2026-10-02"));
}

#[test]
fn only_an_active_cycle_is_abandoned_and_only_for_a_reason() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let other = abandon(&world, "2026-10-09", "No reason needed.");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("not active"), "{}", stderr(&other));
    let blank = abandon(&world, CYCLE, "   ");
    assert_eq!(blank.status.code(), Some(2));
    assert!(stderr(&blank).contains("--reason"), "{}", stderr(&blank));
}

#[test]
fn a_live_role_prevents_abandonment() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let agent = world.agent_pid("reporter-pitch-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("live role"), "{}", stderr(&refused));
    world.release_agents();
    wait_gone(agent);
    succeeded(&abandon(&world, CYCLE, "Stop the day."));
}

#[test]
fn a_blocked_delivery_prevents_abandonment_and_new_cycles() {
    let world = World::new();
    world.target.fault(&format!("stories/{CYCLE}/index.html"), Fault::Bytes(b"tampered".to_vec()));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let refused = abandon(&world, CYCLE, "Give up.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("unresolved delivery"), "{}", stderr(&refused));
    let other = world.cycle("2026-10-02");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("unfinished"), "{}", stderr(&other));
}

#[test]
fn abandonment_is_refused_once_the_readers_editor_has_started() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    let agent = world.agent_pid("readers-editor");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    kill(-agent, "-KILL");
    wait_gone(agent);
    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("reader's editor"), "{}", stderr(&refused));
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test abandon`
Expected: FAIL — `gazette: unrecognized subcommand 'abandon'`.

- [ ] **Step 3: Implement abandonment**

In `record.rs`:

```rust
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
```

`day/abandon.rs`:

```rust
use super::close;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::CycleId;
use crate::newsroom::Newsroom;
use crate::record::{CycleResult, Outcome};
use crate::store::Ref;

/// Ends an active cycle that has no live role and no unresolved delivery.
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
    let reviewing = store.exists(&Ref::new(format!("work/{id}/review-outcome.json"))?)?
        || active.tasks.contains_key("readers-editor")
        || active.invocation.as_ref().is_some_and(|invocation| invocation.task == "readers-editor");
    if reviewing {
        return Err(Error::new(format!("the reader's editor has started reviewing cycle {id}; its outcome stands")));
    }
    if let Some(invocation) = &active.invocation
        && let Some(live) = agent_launch::liveness(&store.path(&invocation.dir))
    {
        return Err(Error::new(format!("a live role prevents abandonment: {live}")));
    }
    if let Some(delivery) = newsroom.record().unresolved_delivery() {
        return Err(Error::new(format!(
            "delivery {} is {}; an unresolved delivery prevents abandonment",
            delivery.action, delivery.status
        )));
    }
    let result = CycleResult {
        baseline: active.stage.observed().map(|observed| observed.baseline.clone()),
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

In `cli.rs`, add:

```rust
    /// End an active cycle that has no live role and no unresolved delivery.
    Abandon {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        cycle: CycleId,
        #[arg(long)]
        reason: String,
    },
```

and the arm:

```rust
        Command::Abandon { config, cycle, reason } => crate::day::abandon(config::load(&config)?, cycle, &reason),
```

- [ ] **Step 4: Run the full suite to verify it passes**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette
git commit -m "Abandon an idle cycle with its reason, never a live or reviewing one"
```

---

### Task 17: Recovery

**Files:**
- Create: `crates/gazette/tests/recovery.rs`
- Modify: `crates/gazette/src/tasks.rs` (resume a recorded task or invocation), `crates/gazette/src/day/mod.rs` (register the interrupt; check it between stages)

**Interfaces:**
- Consumes: `agent_launch::{liveness, Interrupt::register, EXIT, ExitFacts}`, `conclude`, `judge`, `settle` (Task 13).
- Produces: the recovery rules of `run_task`; `gazette cycle` registering SIGTERM and SIGINT for the whole command.

Recovery follows operations' interruption rules:

- a live saved invocation refuses a duplicate launch;
- a settled invocation that exited 0 with a usable return is accepted once, and
  its output path is recorded under the task; an accepted or failed task is
  never launched again;
- an invocation that died without exit facts, or that the coordinator's own
  signal interrupted, is rerun from the same inputs in the next attempt
  directory without using its repair — an attempt that was the repair stays the
  repair;
- an unusable return, or a nonzero exit, receives one repair attempt carrying
  the problem; a second unusable return is recorded as the task's failure.

SIGTERM or SIGINT to the coordinator terminates the agent's process group; the
coordinator writes the exit facts and exits 2. Between stages the day stops
with exit 2 when a signal has arrived.

- [ ] **Step 1: Write the failing guarantee tests**

`crates/gazette/tests/recovery.rs`:

```rust
//! A restarted cycle recovers every hand-over without duplicating or losing it.

mod support;

use gazette_fakes::harness::{CORRECTION_NOTICE, SOURCE_BYTES};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::time::{Duration, Instant};
use support::{World, kill, stderr, succeeded, wait_exit};

const CYCLE: &str = "2026-10-01";

/// Waits until `pid` has exited; a zombie awaiting its reaper counts as exited.
fn wait_gone(pid: i32) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while agent_launch::start_token(pid).is_some() {
        assert!(Instant::now() < deadline, "process {pid} did not exit");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Starts the cycle, waits for `task`'s agent, SIGKILLs the coordinator and
/// returns the waiting agent's pid.
fn crash_during(world: &World, task: &str) -> i32 {
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state(&format!("{task}.started"));
    let agent = world.agent_pid(task);
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    agent
}

#[test]
fn sigterm_to_the_coordinator_terminates_the_agents_group() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let agent = world.agent_pid("reporter-pitch-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-TERM");
    let status = wait_exit(&mut coordinator, Duration::from_secs(20));
    assert_eq!(status.code(), Some(2));
    let mut message = String::new();
    coordinator.stderr.take().unwrap().read_to_string(&mut message).unwrap();
    assert!(message.contains("signal 15"), "{message}");
    wait_gone(agent);
    let exit: Value = serde_json::from_slice(&world.read(&format!("work/{CYCLE}/tasks/reporter-pitch-1/attempt-1/exit.json"))).unwrap();
    assert_eq!(exit["interrupted_by"], 15);
}

#[test]
fn after_sigkill_a_live_agent_refuses_a_duplicate_launch() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let agent = crash_during(&world, "reporter-pitch-1");
    let refused = world.cycle(CYCLE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains("still running"), "{}", stderr(&refused));
    assert_eq!(world.prompts("reporter-pitch-1").len(), 1);
    world.release_agents();
    wait_gone(agent);
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("reporter-pitch-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem:"));
    assert!(prompts[1].contains("/attempt-2/output"));
}

#[test]
fn after_sigkill_a_dead_agent_is_rerun_from_the_same_inputs_without_its_repair() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let agent = crash_during(&world, "reporter-pitch-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    world.release_agents();
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("reporter-pitch-1");
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[1], prompts[0].replace("/attempt-1/output", "/attempt-2/output"));
}

#[test]
fn an_interruption_keeps_the_repair() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "wait", "default"]}));
    let agent = crash_during(&world, "writer-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("writer-1");
    assert_eq!(prompts.len(), 3);
    assert!(prompts[1].contains("Problem: ") && prompts[2].contains("Problem: "));
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn an_accepted_return_is_accepted_once() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-30"));
    world.plan(json!({}));
    let collision = world.newsroom.join("evidence/held").join(gazette::json::sha256_hex(SOURCE_BYTES));
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different bytes\n").unwrap();
    let stopped = world.cycle(CYCLE);
    assert_eq!(stopped.status.code(), Some(2));
    assert!(stderr(&stopped).contains("already holds different bytes"), "{}", stderr(&stopped));
    fs::remove_file(&collision).unwrap();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.prompts("reporter-report-1").len(), 1);
}

#[test]
fn a_craft_revision_commits_once_across_a_restart() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-30"));
    world.plan(json!({"readers-editor": "revise-and-correct"}));
    let identity = json!({"cycle": CYCLE, "story_id": CYCLE, "notice": CORRECTION_NOTICE});
    let id = gazette::json::sha256_hex(&gazette::json::to_bytes(&identity))[..24].to_string();
    let collision = world.newsroom.join(format!("corrections/notices/{id}.md"));
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different notice\n").unwrap();
    let stopped = world.cycle(CYCLE);
    assert_eq!(stopped.status.code(), Some(2));
    assert_eq!(world.craft_log(), ["Revise the reporter's craft", "Founding craft"]);
    fs::remove_file(&collision).unwrap();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.craft_log(), ["Revise the reporter's craft", "Founding craft"]);
    assert_eq!(fs::read_to_string(&collision).unwrap(), CORRECTION_NOTICE);
    assert_eq!(world.prompts("readers-editor").len(), 2);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test recovery`
Expected: FAIL — SIGTERM kills the coordinator by default (no exit code 2, the agent keeps waiting); every rerun is refused with "this runtime does not resume an interrupted task".

- [ ] **Step 3: Resume recorded tasks and invocations in `run_task`**

Replace the refusal in `run_task`:

```rust
    if cycle.tasks.contains_key(task) || cycle.invocation.is_some() {
        return Err(Error::new(format!(
            "{task} was left unresolved by an interrupted command; this runtime does not resume an interrupted task"
        )));
    }
    let (mut attempt, mut repair) = (0, None::<String>);
```

with:

```rust
    if let Some(result) = cycle.tasks.get(task) {
        return match result {
            TaskResult::Accepted { output } => {
                let output = store.path(output);
                let value = accept(&output).map_err(|problem| {
                    Error::new(format!("{task} was accepted, but its output no longer passes: {problem}"))
                })?;
                Ok(Handed::Accepted { output, value })
            }
            TaskResult::Failed { problem, .. } => Ok(Handed::Failed(problem.clone())),
        };
    }
    let (mut attempt, mut repair) = (0, None::<String>);
    if let Some(invocation) = cycle.invocation.clone() {
        if invocation.task != task {
            return Err(Error::new(format!("{} is unresolved, so {task} cannot start", invocation.task)));
        }
        let dir = store.path(&invocation.dir);
        if let Some(live) = agent_launch::liveness(&dir) {
            return Err(Error::new(format!("{task}: {live}; run the cycle again once it has finished")));
        }
        attempt = invocation.attempt;
        repair = invocation.repair.clone();
        let settled: Option<ExitFacts> =
            fs::read(dir.join(agent_launch::EXIT)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        if let Some(facts) = settled.filter(|facts| facts.interrupted_by.is_none()) {
            let output = dir.join("output");
            let judged = judge(&facts, &output, &accept);
            if let Some(handed) = conclude(day, task, attempt, &mut repair, output, judged)? {
                return Ok(handed);
            }
        }
        // An attempt that died without exit facts, or that the coordinator's
        // own signal stopped, is rerun from the same inputs in the next
        // attempt directory; the repair it carried stays with it.
    }
```

- [ ] **Step 4: Register the interrupt and check it between stages**

In `day/mod.rs`, `run_cycle` builds the day with a registered interrupt:

```rust
    let interrupt = Interrupt::register().map_err(|error| Error::new(format!("cannot watch for SIGTERM and SIGINT: {error}")))?;
    let mut day = Day { newsroom, config, bindings, edges, interrupt };
```

and `run` checks it at the top of every iteration:

```rust
    loop {
        if let Some(signal) = day.interrupt.received() {
            return Err(Error::new(format!("received signal {signal}; run the cycle again to resume it")));
        }
        let stage = day.newsroom.active()?.stage.clone();
```

- [ ] **Step 5: Run the full suite to verify it passes**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette
git commit -m "Recover interrupted hand-overs without duplicating or losing them"
```

---

### Task 18: Delivery reconciliation

**Files:**
- Create: `crates/gazette/tests/reconciliation.rs`
- Modify: `crates/gazette/src/publish/mod.rs` (resolve a recorded delivery on rerun)

**Interfaces:**
- Consumes: `prepare`, `activate_and_verify`, `verify`, `block` (Task 11), `Intent`, `Delivery`.
- Produces: `deliver` resolves a `pending`, `uncertain` or `blocked` delivery of the same selection instead of refusing it.

Rerunning the cycle resolves each status by inspecting the target: a release
already current is read back without another upload; a target still at the
predecessor is activated again (activation is conditional, so repeating it is
safe); a second unverifiable readback blocks; a blocked delivery whose public
bytes have been repaired is read back and delivered; a blocked delivery whose
target has not come to select its release stays blocked. The recorded intent
must match the prepared release. A blocked or unresolved delivery prevents
abandonment and new cycles.

- [ ] **Step 1: Write the failing guarantee tests**

`crates/gazette/tests/reconciliation.rs`:

```rust
//! A rerun resolves a delivery the first run could not settle.

mod support;

use gazette_fakes::target::Fault;
use serde_json::json;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn page() -> String {
    format!("stories/{CYCLE}/index.html")
}

#[test]
fn a_lost_activation_reply_is_reconciled_without_a_second_upload() {
    let world = World::new();
    world.faults(json!({"lose_activation_reply": true, "lose_inspection_after_activation": true}));
    let first = world.cycle(CYCLE);
    assert_eq!(first.status.code(), Some(2), "{}", stderr(&first));
    assert_eq!(world.record()["publication"]["status"], "pending");
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.activations(), 1);
    assert_eq!(world.public(&page()).0, 200);
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_blocked_delivery_is_delivered_once_the_public_bytes_are_repaired() {
    let world = World::new();
    world.target.fault(&page(), Fault::Bytes(b"tampered".to_vec()));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let still = world.cycle(CYCLE);
    assert_eq!(still.status.code(), Some(1));
    assert!(stderr(&still).contains("blocked"), "{}", stderr(&still));
    world.target.clear();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.activations(), 1);
    assert_eq!(world.record()["publication"]["status"], "delivered");
}

#[test]
fn a_second_unverifiable_readback_blocks() {
    let world = World::new();
    world.target.fault(&page(), Fault::Failure);
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    assert_eq!(world.record()["publication"]["status"], "uncertain");
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    assert_eq!(world.record()["publication"]["status"], "blocked");
    assert_eq!(world.activations(), 1);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test reconciliation`
Expected: FAIL — every rerun is refused with "this runtime does not resume an unresolved delivery".

- [ ] **Step 3: Reconcile a recorded delivery**

In `deliver`, replace:

```rust
            return Err(Error::new(format!(
                "delivery {} is {}; this runtime does not resume an unresolved delivery",
                saved.action, saved.status
            )));
```

with:

```rust
            return reconcile(newsroom, config, publisher, &saved, today);
```

and add:

```rust
/// Resolves a recorded delivery by inspecting the target: a release already
/// current is read back without another upload; a target still at the
/// predecessor is activated again, conditionally; a blocked delivery stays
/// blocked until its release is current and reads back.
fn reconcile(newsroom: &mut Newsroom, config: &Config, publisher: &Publisher, saved: &Delivery, today: Date) -> Result<DeliveryResult> {
    let prepared = prepare(newsroom, config, &saved.selection, today)?;
    let intent: Intent = newsroom.store().read_json(&saved.intent)?;
    if prepared.action != saved.action
        || intent.release_id != prepared.release.id
        || intent.manifest_sha256 != prepared.release.manifest_sha256()
        || intent.expected_current.as_deref() != prepared.expected()
    {
        return Err(Error::new(format!(
            "delivery {} no longer matches its recorded intent; examine publications/{}/",
            saved.action, saved.action
        )));
    }
    match publisher.host.inspect()? {
        Inspection::InFlight => Ok(DeliveryResult::InFlight),
        Inspection::Target { current, .. } if current.as_deref() == Some(prepared.release.id.as_str()) => {
            verify(newsroom, config, publisher, &prepared, saved.status)
        }
        Inspection::Target { .. } if saved.status == DeliveryStatus::Blocked => {
            Ok(DeliveryResult::Blocked(saved.reason.clone().unwrap_or_default()))
        }
        Inspection::Target { current, .. } if current.as_deref() == prepared.expected() => {
            activate_and_verify(newsroom, config, publisher, &prepared, saved.status)
        }
        Inspection::Target { current, .. } => block(
            newsroom,
            format!(
                "the target selects {}, neither {} nor the previous release",
                current.as_deref().unwrap_or("nothing"),
                prepared.release.id
            ),
        ),
    }
}
```

- [ ] **Step 4: Run the full suite to verify it passes**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette
git commit -m "Resolve pending, uncertain and blocked deliveries when the cycle runs again"
```

---
### Task 19: Documents, and removal of the Python runtime

**Files:**
- Delete: `gazette/__init__.py`, `gazette/__main__.py`, `gazette/agents.py`, `gazette/config.py`, `gazette/craft.py`, `gazette/cycle.py`, `gazette/handover.py`, `gazette/observe.py`, `gazette/publish.py`, `gazette/records.py`, `gazette/render.py`, `gazette/routing.py`, `tests/` (the whole directory), `pyproject.toml`, `docs/superpowers/specs/2026-09-26-role-bindings-design.md`, `docs/superpowers/plans/2026-09-26-role-bindings.md`
- Modify: `.gitignore`, `AGENTS.md`, `README.md`, `docs/operations.md`, `config/gazette.example.toml`, `docs/gazette-newsroom-design.md`, `crates/gazette/src/config.rs` (a test that parses the example)

**Interfaces:**
- Consumes: the finished runtime.
- Produces: a repository with no Python, whose documents describe the Rust runtime.

**Precondition:** the feed patch `46671ab` is merged to `main` and this branch
is rebased onto it (`git fetch rad && git rebase rad/main`, resolving
`docs/operations.md` in favour of the text below). Stop and report if it is not
merged.

- [ ] **Step 1: Write the failing test for the example configuration**

Add to `config.rs`'s tests:

```rust
    #[test]
    fn the_example_configuration_parses() {
        parse(include_str!("../../../config/gazette.example.toml")).unwrap();
    }
```

Run: `cargo test -p gazette config::tests::the_example_configuration_parses`
Expected: FAIL — `unknown field release_root`.

- [ ] **Step 2: Replace the example configuration**

`config/gazette.example.toml`:

```toml
# Replace every placeholder with absolute paths and public IDs.
[seed]
base_url = "https://seed.example.invalid"
node_id = "z6MkReplaceWithExpectedSeedNode"

[identity]
rad_home = "/srv/gazette/radicle"
public_key = "did:key:z6MkReplaceWithGazettePublicKey"
alias = "Gazette"

[newsroom]
path = "/srv/gazette/newsroom"

[publication]
public_base_url = "https://gazette.example.invalid"
ssh_destination = "gazette-delivery@example.invalid"
```

Run the test again. Expected: PASS.

- [ ] **Step 3: Remove the Python runtime**

```bash
git rm -q gazette/__init__.py gazette/__main__.py gazette/agents.py gazette/config.py \
  gazette/craft.py gazette/cycle.py gazette/handover.py gazette/observe.py \
  gazette/publish.py gazette/records.py gazette/render.py gazette/routing.py \
  pyproject.toml docs/superpowers/specs/2026-09-26-role-bindings-design.md \
  docs/superpowers/plans/2026-09-26-role-bindings.md
git rm -rq tests
printf '/target\n' > .gitignore
```

Run: `git ls-files '*.py' pyproject.toml`
Expected: no output.

- [ ] **Step 4: Update `AGENTS.md`, the README and the newsroom design**

In `AGENTS.md`, replace `Run \`python3 -m unittest\` from the repository root.`
with:

```markdown
Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and
`cargo fmt --check` from the repository root.
```

In `README.md`:

- replace "Every invocation receives, in this exact order, the installed `gazette/charter.md`," with "Every invocation receives, in this exact order, the charter compiled into the `gazette` binary from `gazette/charter.md`,";
- replace "retention and package upgrades." with "retention and upgrades.";
- replace the render example with:

````markdown
Render an article locally with the same renderer the cycle uses:

```sh
gazette render \
  --newsroom /srv/gazette/newsroom \
  --article /path/to/article.json \
  --story story-id \
  --output /path/to/page \
  --base-url https://gazette.example.invalid
```
````

- replace the test command under "Development" with:

````markdown
The runtime is a Rust workspace: `crates/gazette` is the `gazette` binary,
`crates/agent-launch` launches and recovers agent processes, and
`crates/gazette-fakes` holds the test doubles for every edge the binary
reaches. Run the tests and checks with:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
````

In `docs/gazette-newsroom-design.md`, replace "It comes from the installed
package and is supplied to every role invocation." with "It is compiled into the
`gazette` binary and supplied to every role invocation."

- [ ] **Step 5: Rewrite `docs/operations.md`**

Replace the file with:

````markdown
# Running the Gazette newsroom

Gazette runs one newspaper day at a time. The `gazette` binary observes its
configured Radicle seed, launches five newsroom roles and conditionally
delivers static releases to the public site. Editorial choices belong entirely
to those roles.

## Installed services

Gazette's Radicle identity lives in the rootless `gazette-node.service` Quadlet
on Babbie. Babbie Ops owns `recipes/gazette/`; use that recipe and its README for
preparation, startup and public-profile export. The node's persistent mount is
`/var/mnt/stores/gazette/radicle`, its alias is `Gazette`, and the reporting
runtime reads the public projection at
`/var/home/core/src/.gazette-radicle-public`. That projection contains no signing
key or node-control authority.

WeForge Ops owns the public VPS account, Caddy declaration, SELinux rules and
target-side publication command. The reporting runtime's restricted SSH alias
can inspect or conditionally activate releases in the one publication root its
shell fixes; it cannot choose another root, run arbitrary commands or forward
connections.

Inspect the target without changing it:

```sh
ssh gazette-publication gazette-publish inspect
```

Caddy serves the atomically selected `current` release. Keep the immutable
release directories intact.

## Install

Build and install the binary from a checkout:

```sh
cargo install --locked --path crates/gazette
```

The binary carries the charter, the founding craft, the hand-over notes, the
role bindings and the stylesheet; a cycle reads none of them from a checkout.
It needs `git`, `rad`, `ssh` and each bound harness on `PATH`.

## Configure and run

Copy [the example configuration](../config/gazette.example.toml) to an absolute
path. Supply the seed's URL and node ID, the full Gazette DID, absolute
`RAD_HOME` and newsroom paths, the public HTTPS origin and the SSH destination.
TOML paths do not expand `~`, and unknown tables or keys are refused. Gazette
verifies the configured DID and the alias `Gazette` through `rad self --did`
and `rad self --alias`, without reading private-key bytes.

[`gazette/agents.toml`](../gazette/agents.toml) binds each newsroom role to a
harness, model and effort, and is compiled into the binary. Model choice
belongs to that file, not to the operator configuration; a model change is a
patch to the bindings and a new build. Before starting a cycle, Gazette checks
the identity and that each bound harness is on `PATH`. A failed check leaves no
newly active cycle.

Run a cycle:

```sh
gazette cycle --config /absolute/path/gazette.toml --cycle 2026-10-01
```

A cycle ID uses letters, digits, `.`, `_` and `-`, and begins with a letter or
digit. `gazette cycle` exits 0 when the cycle completes or was already
complete, and 1 when its delivery is pending, uncertain, blocked or in flight.
A refused input or failed step prints `gazette:` and the reason, and exits 2.
Running the same cycle again resumes it.

Inspect current or completed state:

```sh
gazette inspect --config /absolute/path/gazette.toml
gazette inspect --config /absolute/path/gazette.toml --cycle 2026-10-01
```

## The newsroom

A newsroom is a directory marked by `newsroom.json`, which names its format,
`gazette-newsroom/1`. The first `gazette cycle` founds a newsroom at a
configured path that does not exist or is an empty directory, after checking
that the seed reports the configured node ID. Founding builds the newsroom
beside its path and renames it into place, so a newsroom is complete or absent.
Any other directory without the marker, or with another format, is refused;
configure a new newsroom path instead.

A newsroom's first delivery requires an empty publication target. Before a
fresh newsroom's first cycle, empty the target's `current` link and its
releases with the account that owns the target.

Every command that changes the newsroom holds `.gazette.lock`. A second command
fails at once while the lock is held.

## Corrections and the next day

Notices issued by the reader's editor are pending under `corrections/`. At the
start of the next cycle, before observation, the editor receives each notice,
the current published article and that article's held sources. The editor returns
a corrected article and public notice. There is no reporter send-back in a
correction. If the story cannot stand, the page says so.

Gazette renders and conditionally delivers the correction at the existing story
URL in a new immutable release. It records the notice resolved only after HTTPS
readback. Any unresolved correction prevents new reporting. The original release,
article and source captures remain available in the newsroom.

## Interruption and recovery

`record.json` is replaced atomically under the newsroom lock. Before launch,
Gazette saves a role's concrete inputs, prompt, invocation directory and argv;
the harness runs only after its process ID, process group and start token are
saved. A restart behaves as follows:

- a live saved process prevents a duplicate launch;
- a settled, successful process with a usable hand-over is accepted once;
- an invocation that died without exit facts, or that Gazette itself stopped,
  is rerun from the same saved inputs in a fresh attempt directory, and an
  attempt that was a repair stays the repair;
- a mechanically unusable return receives one repair attempt;
- a second unusable return, including a render failure, holds the cycle for
  reader's-editor review;
- a correction that reaches that hold remains pending and is retried before the
  next observation;
- a reader's-editor failure is retained as a diagnostic, while the cycle outcome
  stands and craft remains at its earlier committed `HEAD`.

SIGTERM or SIGINT to `gazette cycle` terminates the running role's process
group, records its exit facts and exits 2. Run the cycle again to resume it.

Delivery recovery is separate from agent recovery. A local candidate, release
and intent all exist before activation. If activation's reply is lost, rerun the
same cycle. Gazette inspects the target and, if the intended release is current,
performs HTTPS readback and writes the receipt without uploading again. Do not
delete an unresolved candidate, release, intent or working folder.

An unexpected target `current`, a readback mismatch or a second unverifiable
readback blocks delivery. The cycle cannot be abandoned while that status is
recorded. After the public bytes are repaired, rerunning the same cycle
re-inspects and reads back the selected release without another activation.
Examine the retained intent, local release, target inspection and public bytes
before changing external state.

## Abandonment

Abandon an active cycle only when it has no live role and no unresolved delivery:

```sh
gazette abandon \
  --config /absolute/path/gazette.toml \
  --cycle 2026-10-01 \
  --reason "The observation is incomplete."
```

Gazette records the abandoned cycle with its reason under `cycles/`, removes the
working folder and leaves the newsroom idle. No role runs: nothing reached a
reader, and there is no page or decision for the reader's editor to review.
Abandonment is refused once the reader's editor has started.

## Retention

Retain:

- `newsroom.json`, the format marker;
- `craft/`, the Git repository containing the five role files;
- current beat prose in `beats/`;
- bare repositories in `sources/`, observation manifests in `baselines/`, and
  captured source bytes in `evidence/`;
- `coverage.json`, and notices and resolutions in `corrections/`;
- every publication candidate, immutable release, delivery intent and receipt
  under `publications/`;
- completed `cycles/<id>.json` results.

The active `work/<cycle>/` directory contains pitches, reporting, drafts,
findings, notes, role logs, previews and the reader's editor's `critique.md`.
The folder is removed after learning and corrections have been applied, or a
review failure diagnostic has been retained, and the completed cycle record is
durable. A restart may remove a leftover working folder for an already completed
cycle.

The [learning model](gazette-newsroom-design.md#how-the-paper-learns) explains
how the reader's editor revises craft.

Source growth is not garbage-collected. Measure it before introducing an index
or retention policy.

## Upgrades

The charter, hand-over notes and role bindings come from the installed binary;
the charter is supplied on every launch and never copied into the newsroom.
The five craft files are copied only when a newsroom is founded. Upgrading
Gazette therefore changes the charter and runtime but preserves the newsroom's
craft repository. An existing newsroom keeps its learned craft when the founding
craft changes; adopting the changed guidance there takes a deliberate
reconciliation committed to its craft repository, never a reset or silent
overwrite. Assess changed founding craft on a fresh newsroom.

Finish or abandon active work before upgrading.

## Delivery invariants

The target must be initialized. The first activation expects no current release
and an empty release inventory; later activation names the last verified
predecessor. Release directories are immutable, activation is conditional, and
a successful command exit is never a substitute for HTTPS readback of the
manifest, article, homepage, feed, stylesheet and assets. Each story page
carries its publication date, set in UTC when the story's release is first
prepared and kept through corrections. The homepage and `feed.json` list
stories newest first, with URL order breaking same-day ties. `feed.json` gives
each story's title, standfirst, absolute URL and `published` date; later fields
are added, never renamed or removed. Each release carries the previous release's
`feed.json` forward as its story index. Corrections carry forward every
unrelated page and replace only their named story.
````

- [ ] **Step 6: Verify nothing names a removed mechanism**

Run:

```bash
git grep -n -i -E 'python|pyproject|unittest|release_root|publish_operation|installed package' -- . ':!docs/superpowers'
git ls-files '*.py'
```

Expected: no output from either command.

- [ ] **Step 7: Run every check**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add -A
git commit -m "Remove the Python runtime and document the gazette binary"
```

---

### Task 20: Live trial from zero history

**Files:** none in the repository. The trial's working directory lives outside
the checkout.

**Interfaces:**
- Consumes: the finished branch.
- Produces: the third acceptance condition — one full cycle with the real
  harnesses, from a fresh newsroom and an emptied publication target, that
  delivers a story reading back over HTTPS and completes the reader's editor's
  review.

Emptying the publication target takes the public site down until the trial's
first delivery. Before Step 3, the executing session asks the caller to confirm
the trial, and waits for that confirmation.

- [ ] **Step 1: Build the release binary**

```bash
cargo build --release --locked -p gazette
BIN="$PWD/target/release/gazette"
```

- [ ] **Step 2: Prepare the trial directory and configuration**

```bash
CYCLE="$(date -u +%Y%m%d)-1"
TRIAL="/var/lib/orca/.local/state/gazette-trials/$CYCLE"
mkdir -p "$TRIAL"
cat > "$TRIAL/gazette.toml" <<EOF
[seed]
base_url = "https://seed.weforge.build"
node_id = "z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2"

[identity]
rad_home = "/var/home/core/src/.gazette-radicle-public"
public_key = "did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9"
alias = "Gazette"

[newsroom]
path = "$TRIAL/newsroom"

[publication]
public_base_url = "https://gazette.weforge.build"
ssh_destination = "gazette-publication"
EOF
```

Remove earlier trial newsrooms under `/var/lib/orca/.local/state/gazette-trials/`
so no older newsroom's history is mistaken for this one's; keep retained
archives (`*.tar.gz`) and directories that are not newsrooms.

Check the tools the cycle needs: `command -v codex claude rad ssh git`. The
`codex` found must be the current one; when a directory holding `rad` also
holds an older `codex`, append that directory to `PATH` rather than prepending
it.

- [ ] **Step 3: Empty the publication target (after the caller confirms)**

With the account that owns the target on the WeForge host, remove the
publication root's `current` link and `releases/` directory, keeping the
account's `.ssh`. Then confirm through Gazette's own restricted alias:

```bash
ssh gazette-publication gazette-publish inspect
```

Expected: `{"current": null, "initialized": true, "releases": [], "staging_in_progress": false}`.

- [ ] **Step 4: Run the cycle, keeping a copy of its working material**

The working folder is removed when the cycle ends; keep a copy for assessment:

```bash
( while sleep 5; do cp -a "$TRIAL/newsroom/work/." "$TRIAL/work-copy/" 2>/dev/null; done ) &
COPIER=$!
"$BIN" cycle --config "$TRIAL/gazette.toml" --cycle "$CYCLE"; STATUS=$?
kill "$COPIER"
echo "exit $STATUS"
```

Expected: `exit 0`. On exit 1, read the `gazette:` message and rerun the same
command to resolve the delivery; on exit 2, report the message to the caller.

- [ ] **Step 5: Verify the acceptance condition**

```bash
"$BIN" inspect --config "$TRIAL/gazette.toml" --cycle "$CYCLE"
curl -fsS "https://gazette.weforge.build/stories/$CYCLE/" | head -40
curl -fsS "https://gazette.weforge.build/feed.json"
```

Expected: the result has `"outcome": "approved"` and `"reviewed": true`; the
story page and `feed.json` read back over HTTPS. If the roles held or spiked,
the runtime did its work but the acceptance condition is not met: report the
outcome and the reader's editor's critique
(`$TRIAL/work-copy/$CYCLE/tasks/readers-editor/attempt-*/output/critique.md`)
to the caller, who decides whether to run another cycle.

- [ ] **Step 6: Report**

Report the cycle ID, the exit status, the outcome, the published headline and
URL, the release ID, and where the working copy and the reader's editor's
critique are kept. The critique judges the journalism, as in every cycle.
