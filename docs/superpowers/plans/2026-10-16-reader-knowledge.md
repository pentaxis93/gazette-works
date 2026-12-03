# Measure the News Against the Reader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The observer files a budget through a tool that asks what happened, what readers have been told and why it matters to a reader following the agentic internet; every role reads a prose page of what Gazette has published; the writer leaves the desk a note instead of explaining on the page; and the craft, the reader page and the desk exercise are rewritten around those questions.

**Architecture:** A new `budget` module holds the filing's types, its checks and its prose rendering; a new `published` module renders the coverage record as a prose page the collector writes for the day. A `file_budget` tool joins `record_source` in the observer's shift and refuses a filing that leaves a question unanswered or names a published story wrongly. The shifts hand the published page to five roles, the finish receives each writer's note, and the fake harness files the budget through the tool so the day's tests cover it. Skills, the charter's sentences, the reader page and the exercise are written last, by the most capable tier, from the finished runtime.

**Tech Stack:** Rust 2024 (rust-version 1.98), serde, serde_json (gaining `preserve_order`), schemars 1, the existing `gazette`, `gazette-fakes` and `agent-launch` crates.

**Spec:** `docs/superpowers/specs/2026-10-16-reader-knowledge-design.md`

**Design research:** The library was read for how a filed message is
validated at a tool's edge; the passage cited is kept privately in
`pentaxis93-library: citations/gazette-works/2026-10-16-reader-knowledge.md`. The record lists no corrections to the
catalogue. The reading splits validation into syntax (the shape of a message,
checked at the edge, on the message type), semantics (whether a well-formed
message is meaningful against what the system knows, checked before the handler
runs) and pragmatics (what the business rules make of it, left to the domain)
(library record, 1). This plan follows that split: the filing's shape is the
schema the tool generates from the type; the tool refuses a semantic problem
such as a follow-up to a story Gazette never published; whether a subject has
been told, by substance, is judgment the spec leaves to the desk and the
reader's editor, and no code decides it. The reading's advice to accept
fields one does not need is for integration between services that evolve
apart; a role's hand-over to its own runtime keeps `deny_unknown_fields`, as
the typed hand-overs design decided. The library holds nothing on journalism;
the spec's own citations stand for the craft.

## Global Constraints

- Everything in the repository is public copy. Doc comments become the tool's and each field's description and are the role's only description of the filing; they, the skills, the reader page, the exercise and every commit message follow the publisher's prose rules: describe the thing from the thing, no sentence true of every case, state positively, no rhetorical questions, examples from real journalism or plainly hypothetical, never name another site or product in WeForge documentation.
- Skills carry no field names, file formats or tool argument names: a skill names the tool that files a hand-over and says what the hand-over is for. The prompt test `no_prompt_describes_a_field` enforces the list it holds.
- Skills are open questions from the tradition with worked examples from real journalism or plainly hypothetical cases; they carry no record of past trials and no lists of what not to do.
- The branch rebases onto `main` at `5895d7d` before any task (Task 0); the three design commits are the only ones carried.
- Build and test with a private target directory: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target`. Run one cargo process at a time. `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass at every commit.
- `serde_json` gains the `preserve_order` feature so a generated schema lists properties in declaration order; the three identities hashed from JSON values are rewritten as structs that serialize in their present key order, so no stored id changes (Task 1).
- The reader page, the charter's sentences, every skill and the exercise's budget (Tasks 9 and 10) are written by the most capable tier, `claude-opus-5-5`; route those tasks' implementers accordingly.
- Commit messages describe the current work for a reader who knows nothing of its history; no references to trials, past failures or this plan.
- One change per live test: the live day in Task 12 tests this change alone.

## Review Focus

- An entry whose `told` names a published brief's id as the earlier story: accepted, since a brief tells the reader as much as a story (Task 2 tests it).
- An introduction whose slug matches the slug of a published brief: refused like a published story's, since the floor covers everything readers were told (Task 2 tests it).
- A world item whose only source's host is Gazette's own publication host written in capitals: counted as inside, since hosts compare case-insensitively (Task 2 tests it).
- A `budget.md` the role edits by hand after the tool rendered it: replaced at acceptance from `budget.json`, so the desk never reads a budget that differs from the filing (Task 6 tests it).
- A second `file_budget` call in one shift: the first filing is replaced in full, both files, with no entry of the first surviving (Task 4 tests it).

---

### Task 0: Rebase onto main and prove the baseline green

**Files:** none changed.

- [ ] **Step 1: Rebase the three design commits onto main.** From the worktree, in a scratchpad script (the worktree guard refuses compound git commands typed inline):

```bash
git rebase --onto main 853ff5e reader-knowledge
git log --oneline main..HEAD
```

Expected: exactly three commits above `5895d7d`, the newest "Hand the published record to every role and give the writer a note to the desk".

- [ ] **Step 2: Build and test once on the private target.**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test`
Expected: all pass.

- [ ] **Step 3: Confirm the coverage record already carries briefs and brief corrections**, which the spec asks for and the ship delivered:

Run: `grep -n "briefs" crates/gazette/src/publish/mod.rs`
Expected: `record_edition_coverage` chains `edition.briefs` with the dated edition page as each brief's `page`. No task builds this.

---

### Task 1: Property order in schemas, with every stored id unchanged

**Files:**
- Modify: `Cargo.toml` (`serde_json = { version = "1", features = ["preserve_order"] }`)
- Modify: `crates/gazette/src/corrections.rs:38-39`, `crates/gazette/src/publish/release.rs:338-346,366-374`
- Modify: `crates/gazette/src/json.rs` (doc comment on `to_bytes`)
- Test: unit tests in `corrections.rs`, `release.rs`, `crates/gazette/src/tools/args.rs`

**Interfaces:**
- Produces: in `corrections.rs`, `#[derive(Serialize)] struct Identity<'a> { date: &'a EditionDate, notice: &'a str, story_id: &'a StoryId }` (fields in this order, the order the sorted map serialized them in); in `release.rs`, `#[derive(Serialize)] struct ReleaseIdentity<'a> { files: &'a BTreeMap<String, String>, selection: &'a str }` and `#[derive(Serialize)] struct ActionIdentity<'a> { predecessor: Option<&'a str>, selection: &'a str, target: TargetIdentity<'a> }` with `#[derive(Serialize)] struct TargetIdentity<'a> { public_base_url: &'a str, ssh_destination: &'a str }`. `queue`, `finish` and `action_id` hash `json::to_bytes` of these instead of a `json!` value.
- The `to_bytes` doc comment says maps are typed `BTreeMap`s and a `serde_json::Value` keeps the order its keys were inserted in.

- [ ] **Step 1: Capture the present ids before changing anything.** Add three tests and fill their expected strings from a one-off run of the present code: a temporary test that prints `action_id("abc", "https://gazette.example", "gazette-publication", Some("release-1"))`, the `release.id` of `finish(BTreeMap::from([("a".into(), b"a".to_vec())]), "p".into(), None, "abc", None)`, and `queue(&store, &"2026-10-15".parse().unwrap(), &"2026-10-15-x".parse().unwrap(), "Wrong.\n", OffsetDateTime::UNIX_EPOCH, 0)` in a tempdir store. Then delete the printing test and keep:

```rust
#[test]
fn the_action_id_keeps_its_bytes() {
    assert_eq!(action_id("abc", "https://gazette.example", "gazette-publication", Some("release-1")), "action-<captured>");
}

#[test]
fn the_release_id_keeps_its_bytes() { /* finish(...) as above; assert_eq!(release.id, "release-<captured>") */ }

#[test]
fn a_notice_id_keeps_its_bytes() { /* queue(...) as above; assert_eq!(id, "<captured 24 hex>") */ }
```

- [ ] **Step 2: Run to verify they pass on the present code**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette keeps_its_bytes`
Expected: 3 passed.

- [ ] **Step 3: Enable `preserve_order` and rewrite the three identities as the structs above.** Add to `tools/args.rs`:

```rust
#[test]
fn a_schema_lists_properties_in_declaration_order() {
    let keys: Vec<&String> = schema_for::<RecordSource>()["properties"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["public_url", "description", "file", "revision"]);
}
```

- [ ] **Step 4: Run the whole suite**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test`
Expected: all pass, the three id tests included.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gazette/src/corrections.rs crates/gazette/src/publish/release.rs crates/gazette/src/json.rs crates/gazette/src/tools/args.rs
git commit -m "Keep a schema's properties in the order the type declares them"
```

---

### Task 2: The budget filing: types, checks and the rendered budget

**Files:**
- Create: `crates/gazette/src/budget.rs`
- Modify: `crates/gazette/src/lib.rs` (`pub mod budget;`), `crates/gazette/src/ids.rs` (`StoryId` schema, `date`, `slug`), `crates/gazette/src/tools/args.rs` (`pub type FileBudget = Budget;`)
- Test: unit tests in `budget.rs` and `ids.rs`

**Interfaces:**
- Produces, in `ids.rs`: `impl schemars::JsonSchema for StoryId` (a string with pattern `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`, description "A published story's id: its edition date and its slug, such as 2026-10-15-client-arrives."); `impl StoryId { pub fn date(&self) -> Option<EditionDate>; pub fn slug(&self) -> Option<Slug> }` reading the first ten characters as the date and the rest after the hyphen as the slug, `None` for an id of another shape.
- Produces, in `budget.rs`, all `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)] #[serde(deny_unknown_fields)]`, fields in exactly this order:
  - `pub struct Budget { pub entries: Vec<Entry>, pub world: Vec<WorldItem> }` whose doc comment is the tool's description: file the budget, the stories the desk chooses between and what the world's reporting said this week, each entry answering apart what happened, what readers have been told and why it matters to a reader following the agentic internet; the runtime writes the filing and renders the budget the desk reads.
  - `pub struct Entry { pub slug: Slug, pub happened: String, pub told: Told, pub significance: String, pub establish: String, pub line: String, pub sources: Vec<String> }`. Doc comments carry the spec's sentences: `happened` is what changed in the world, with dates; `significance` is why it matters to a reader following the agentic internet, what it enables, demonstrates, complicates or calls into question; `establish` is the evidence in hand or the reporting that would establish that significance; `line` is one sentence a stranger would repeat, saying what happened and why it matters, written last; `sources` are the descriptors `record_source` answered with, such as `sources/release.html.json`, at least one.
  - `#[serde(tag = "kind", rename_all = "snake_case")] pub enum Told { Introduction, FollowUp { earlier: Vec<StoryId> }, Overturns { earlier: Vec<StoryId> } }`, documented as the spec defines them: an introduction when Gazette has told readers nothing of this; a follow-up naming the earlier stories or briefs; overturns when new events change what an earlier story led the reader to expect, and the page then says what the earlier story said and what the record now shows; an error in an earlier story is a correction, which the reader's editor files.
  - `pub struct WorldItem { pub development: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub bears_on: Option<String>, pub sources: Vec<String> }`; `bears_on` is a sentence stating the question the development raises for WeForge or how it bears on today's news, naming the entry's slug when it bears on a particular entry, left out for an item read and found not to bear on today's candidates; `sources` at least one, one of them from outside Gazette's own hosts.
  - `pub fn descriptors(output: &Path) -> BTreeMap<String, SourceDescriptor>`: every top-level `sources/*.json` in the output that parses, keyed `sources/<name>.json`.
  - `impl Budget { pub fn parse(bytes: &[u8]) -> Result<Budget, String>` (through `json::parse`, labelled `budget.json`); `pub fn check(&self, published: &[StoryId], descriptors: &BTreeMap<String, SourceDescriptor>, hosts: &[String]) -> Vec<String>`; `pub fn render(&self, descriptors: &BTreeMap<String, SourceDescriptor>) -> String }`.
- `check` reports every problem, with these sentences, entries by slug and world items by position from 1:
  - `the budget has no entries`; `the budget has no world items`
  - `entry "<slug>" appears twice`
  - `entry "<slug>": <happened|significance|establish|line> must be nonblank text`
  - `entry "<slug>" names no sources`; `entry "<slug>" names <path>, which is not a recorded source descriptor; record it with record_source`
  - `entry "<slug>" is an introduction, but Gazette published <id>` when any published id's slug equals the entry's slug
  - `nothing has been published, so entry "<slug>" cannot follow up or overturn an earlier story` when `published` is empty
  - `entry "<slug>" follows up nothing; name the earlier story` / `entry "<slug>" overturns nothing; name the earlier story` for an empty `earlier`
  - `entry "<slug>" follows up <id>, which Gazette has not published` / `… overturns <id>, which …`
  - `world item <n>: development must be nonblank text`; `world item <n>: bears_on must be nonblank text when given`; `world item <n> names no sources`; `world item <n> names <path>, which is not a recorded source descriptor; record it with record_source`; `world item <n> has no source outside Gazette's own hosts (<hosts joined by ", ">); record the outside report it rests on`. A source is inside when its `public_url` host, lowercased, is one of `hosts`.
- `render` produces, exactly, `# Budget\n\n` then for each entry `## <slug>\n\n<line>\n\n<significance> <establish>\n\n<happened> <told>\n\nSources: <description> (<public_url>); <description> (<public_url>).\n\n` with a descriptor missing from the map rendered as its path alone, then `## The world\n\n` and for each item `<development> <bears_on>\n\nSources: ….\n\n` (no space and nothing after the development when `bears_on` is absent). The told sentence is `Gazette has not told its readers about this before.` / `Gazette has told readers about this in <ids>.` / `What happened overturns what Gazette told readers in <ids>.` with ids joined by `, ` and the last by ` and `.

- [ ] **Step 1: Write the failing tests** in `budget.rs`, with a helper building a `Budget` of two sound entries and one world item, and a descriptors map of `sources/a.json` (host `source.invalid`) and `sources/inside.json` (host `gazette.example`):

```rust
#[test] fn a_sound_budget_has_no_problems() { /* check(&[], &descriptors, &["gazette.example".into()]) is empty; with told Introduction */ }
#[test] fn every_problem_is_named_at_once() { /* blank happened, empty sources, follow_up while nothing published, no world items → 4 problems with the sentences above, in entry then world order */ }
#[test] fn an_introduction_of_a_published_slug_is_refused() { /* published ["2026-10-15-client-arrives"], entry slug client-arrives Introduction → one problem naming the id; a published brief id refuses the same way */ }
#[test] fn a_follow_up_names_published_stories_or_briefs() { /* earlier [brief id] accepted; earlier [unknown id] → "which Gazette has not published"; earlier [] → "follows up nothing" */ }
#[test] fn a_world_item_needs_an_outside_source() { /* sources [inside] → "no source outside"; hosts given as "GAZETTE.EXAMPLE" and url host lowercase → still inside; sources [inside, a] → accepted */ }
#[test] fn the_budget_renders_as_prose_with_the_line_first() { /* render == the exact text for the helper budget; told sentences for each variant; an item without bears_on ends at the development */ }
#[test] fn the_schema_lists_the_three_answers_before_the_line() { /* schema_for::<Budget>()["properties"]["entries"]["items"]["properties"] keys == ["slug","happened","told","significance","establish","line","sources"]; the told schema is a oneOf tagged by kind; every property has a description */ }
#[test] fn a_filing_outside_the_shape_is_refused() { /* Budget::parse of an entry with "byline", and of a told {"kind":"introduction","extra":1}, and of a told {"kind":"sequel"} → Err; serde's deny_unknown_fields on Told, or an adjacently tagged form if serde refuses it there, whichever the test proves */ }
```

In `ids.rs`:

```rust
#[test] fn a_story_id_splits_into_its_date_and_slug() { /* "2026-10-15-client-arrives" → date 2026-10-15, slug client-arrives; "story-1" → None, None */ }
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette budget:: ids::`
Expected: compile errors.

- [ ] **Step 3: Implement** the types, `check`, `render`, `descriptors` and the `StoryId` additions. `render` reads descriptions and addresses from the map; `check` takes the published ids as a slice so callers decide where they come from. Add `schema_for::<Budget>()` to the list in `argument_schemas_refuse_unknown_fields_and_document_every_field` and `schemas_are_inlined_so_a_harness_needs_no_references`.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette budget:: ids:: tools::args`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/budget.rs crates/gazette/src/lib.rs crates/gazette/src/ids.rs crates/gazette/src/tools/args.rs
git commit -m "Describe the budget as a filing that answers what happened, what readers were told and why it matters"
```

---

### Task 3: The published-stories page

**Files:**
- Create: `crates/gazette/src/published.rs`
- Modify: `crates/gazette/src/lib.rs`, `crates/gazette/src/day/collecting.rs`, `crates/gazette/src/exercise.rs`
- Test: unit tests in `published.rs`; `crates/gazette/tests/exercise.rs`

**Interfaces:**
- Consumes: `Coverage`, `Version`, `VersionKind` (`coverage.rs`); `Article::parse_retained`; `render::long_date`; `corrections::queued` and the `corrections/resolved/<id>.json` records; `StoryId::date`.
- Produces, in `published.rs`:
  - `pub const PAGE: &str = "published.md";`
  - `pub fn render(store: &Store, coverage: &Coverage) -> Result<String>`: with no stories, exactly `# What Gazette has published\n\nGazette has published nothing yet.\n`; otherwise the title then, for each story in record order, `## <id>\n\n<A story|A brief> published on <long date>. <headline> <standfirst>\n\n` and, when the current version's kind is `Correction`, `Corrected: <notice>\n\n` where the notice is the text of the resolved correction whose receipt is the version's receipt and whose story is this one. A brief is a version whose `page` starts with `editions/`. The date is the id's date; an id of another shape prints without a date sentence.
  - `pub fn ids(coverage: &Coverage) -> Vec<StoryId>`: every story id in the record.
  - `pub fn write_day_page(store: &Store, date: &EditionDate) -> Result<Ref>`: renders the current coverage to `days/<date>/published.md` through `store.replace` and returns the reference.
- `collecting::run` calls `write_day_page` after writing `changes.json`, before `complete`.
- `exercise::run` writes `<output>/published.md` with `render(&Store::new(&output), &Coverage::default())` and hands it as the input `published stories` in place of `delivered coverage`; it writes no `coverage.json`.

- [ ] **Step 1: Write the failing tests** in `published.rs` with a tempdir store holding two retained articles and a coverage record of a story (page `stories/…`), a brief (page `editions/2026-10-15/index.html`) and a corrected story (two versions, `current: 1`, the second `Correction` with receipt `publications/a/receipt.json`, a queued notice `Wrong.\n` resolved with that receipt):

```rust
#[test] fn nothing_published_is_one_sentence() { /* render(store, &Coverage::default()) == "# What Gazette has published\n\nGazette has published nothing yet.\n" */ }
#[test] fn each_story_and_brief_prints_its_id_date_headline_and_standfirst() { /* contains "## 2026-10-15-client-arrives", "A story published on 15 October 2026.", the headline, the standfirst, "A brief published on" for the brief, in record order */ }
#[test] fn a_corrected_story_carries_its_notice() { /* contains "Corrected: Wrong." */ }
#[test] fn the_day_page_is_written_under_the_day() { /* write_day_page → days/2026-10-16/published.md exists with the rendered text */ }
```

Update `tests/exercise.rs`: `value(prompt, "published stories")` equals `out.join("published.md")`, whose text is the nothing-published page; `value(prompt, "delivered coverage")` is `None`; `out.join("coverage.json")` does not exist.

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette published:: --test exercise`
Expected: compile errors and failures.

- [ ] **Step 3: Implement** `published.rs`, the collector's call and the exercise's page.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette published:: --test exercise --test day`
Expected: pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/published.rs crates/gazette/src/lib.rs crates/gazette/src/day/collecting.rs crates/gazette/src/exercise.rs crates/gazette/tests/exercise.rs
git commit -m "Render what Gazette has published as a page every role can read"
```

---

### Task 4: The `file_budget` tool

**Files:**
- Create: `crates/gazette/src/tools/budget.rs`
- Modify: `crates/gazette/src/tools/mod.rs` (`pub mod budget;`, `ToolContext.hosts`, `describe`, `call`), `crates/gazette/src/tools/test_support.rs`, `crates/gazette/src/tasks.rs` (`launch_attempt` fills `hosts`)
- Test: unit tests in `tools/budget.rs` and `tools/mod.rs`

**Interfaces:**
- Consumes: Task 2 `Budget`, `descriptors`; Task 3 `published::ids`; `Coverage::load`.
- Produces:
  - `ToolContext` gains `/// The hosts whose addresses are Gazette's own: the seed, the site and the publication. pub hosts: Vec<String>`, lowercase host names. `pub fn own_hosts(config: &Config) -> Vec<String>` in `tasks.rs` reads them from `seed_url`, `site_url` and `public_base_url` through `reqwest::Url::parse(..).host_str()`, lowercased; `launch_attempt` fills the context with it, and Task 5's observer acceptance calls it too.
  - `pub fn file_budget(context: &ToolContext, budget: Budget) -> Result<String, Problems>` in `tools/budget.rs`: loads the coverage record from `context.newsroom`, reads `budget::descriptors(&context.output)`, runs `budget.check(&published, &descriptors, &context.hosts)` and returns every problem; otherwise writes `budget.json` (`json::to_bytes`) and `budget.md` (`render`) through `write_output`, replacing any earlier filing, and answers `filed budget.json and rendered budget.md`.
  - `Server::describe` and `Server::call` know `file_budget`; `test_support::context` offers `["record_source", "file_budget"]` for `Observe` and sets `hosts: vec!["gazette.example.org".into()]`.

- [ ] **Step 1: Write the failing tests.** In `tools/budget.rs`, with `test_support::context(ShiftKind::Observe)`, an empty `coverage.json` written in the newsroom, and descriptors recorded by writing `sources/a.txt` and calling `sources::record_source` (one with `https://source.invalid/a`, one with `https://gazette.example.org/x`):

```rust
#[test] fn a_sound_filing_writes_both_files() { /* Ok text == "filed budget.json and rendered budget.md"; budget.json parses to the same Budget; budget.md starts with "# Budget\n\n## client-arrives\n\n" */ }
#[test] fn a_refused_filing_lists_every_problem_and_writes_nothing() { /* 4 problems; neither file exists */ }
#[test] fn a_second_filing_replaces_the_first() { /* file two entries, then one; budget.json has one entry; budget.md has no "## registration-delay" */ }
#[test] fn the_published_record_decides_what_a_follow_up_may_name() { /* coverage.json with 2026-10-15-client-arrives → Introduction of client-arrives refused; FollowUp earlier [that id] accepted */ }
```

In `tools/mod.rs`: extend `the_server_offers_exactly_the_contexts_tools` to name `record_source` and `file_budget` for `Observe`, `file_budget` described with a nonblank description and an `inputSchema` whose `properties` keys are `["entries", "world"]` in that order.

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette tools::`
Expected: compile errors.

- [ ] **Step 3: Implement** the handler, the context field, the server wiring and the hosts in `launch_attempt`.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette tools::`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/tools crates/gazette/src/tasks.rs
git commit -m "File the budget through a tool that refuses an unanswered question"
```

---

### Task 5: The shifts: the budget filed, the page handed round, the writer's note

**Files:**
- Modify: `crates/gazette/src/day/observing.rs`, `conference.rs`, `reporting.rs`, `writing.rs`, `finishing.rs`, `memo.rs`, `introductions.rs`, `crates/gazette/src/handover.rs` (`note`)
- Modify: `crates/gazette-fakes/src/harness.rs` (so the suite stays green: the fake observer files through `file_budget`, the fake writer writes `writing.md`)
- Test: `crates/gazette/tests/handovers.rs`, `crates/gazette/tests/day.rs`, a new `crates/gazette/tests/budget.rs`, unit test in `introductions.rs` and `handover.rs`

**Interfaces:**
- Consumes: Task 2 `Budget::{parse, check, render}`, `budget::descriptors`; Task 3 `published::{PAGE, ids}`; Task 4 `file_budget`.
- Produces:
  - `handover::note(path: &Path, label: &str) -> Result<String, String>`: a regular UTF-8 file that may be blank; `"<label> is missing"`, `"<label> is not a regular file"`, `"<label> is not UTF-8"`.
  - The day page path: `day.at(&day_dir(&day.date)?.join(published::PAGE)?)`, handed as the input `published stories` to the observer, the conference, every reporter, every writer (stories and briefs), both finishes and the reader's editor. The conference no longer receives `delivered coverage`; the reader's editor keeps it beside the page (its correction notices are checked against the record).
  - Observer: `FILING = Filing { write: "snapshot.md, notebook.md", tools: &["record_source", "file_budget"] }`. Acceptance: `snapshot.md` and `notebook.md` prose; `budget.json` parsed with `Budget::parse` (`"budget.json is missing; file it with the file_budget tool"` when absent) and checked with `check(&published::ids(&coverage), &descriptors(output), &tasks::own_hosts(&day.config))`; every problem together with the source problems from `accept_sources`; on acceptance `budget.md` is rewritten from `budget.json` with `Budget::render`, so the desk's budget is always the filing's rendering.
  - Writer, story shift: `STORY = Filing { write: "writing.md", tools: &["file_article"] }`; acceptance adds `handover::note(output.join("writing.md"), "writing.md")` to the article's problems. The briefs shift is unchanged (the spec's note is the story writer's, and a brief is one paragraph).
  - Finish, both rounds: for each slug in `active.stories()` with `active.latest_written(slug)`, the input `writer's note (<slug>)` at `output_of(day, &written.article).join("writing.md")`.
  - `introductions.rs` gains `("published stories", "Every story and brief Gazette has published, in order of publication, each with its id, date, headline and standfirst, and the notice of a corrected one; this is what readers have been told.")` and `("writer's note", "The writer's note to the desk, saying where the piece departs from its commission and why; empty when it does not depart.")`.
  - Fake harness: the observer writes `snapshot.md`, `notebook.md`, records `sources/source.txt` (`SOURCE_URL`) and `sources/world.txt` (`WORLD_URL = "https://world.invalid/report"`, description `WORLD_DESCRIPTION = "an outside report"`), then calls `file_budget` with entries `client-arrives` (line "A downloadable client arrives.") and `registration-delay` (line "Registration waits three days."), each told `introduction` unless the `published stories` input's text holds an id ending in `-<slug>`, in which case `follow_up` naming every such id; `world` holds one item ("Reports this week describe agents registering with services without a person present.", `bears_on` naming `client-arrives`) with `sources/world.txt.json`. Mode `by-hand` writes a valid `budget.json` by hand with the hand-written descriptors. The writer writes an empty `writing.md` in every mode but `missing`; mode `departs` writes `DEPARTURE` instead, a `pub const` of the harness: `"The reporting found the wait is three minutes, not three days; the headline says so.\n"`.

- [ ] **Step 1: Write the failing tests.** New `crates/gazette/tests/budget.rs`:

```rust
#[test]
fn the_observer_files_the_budget_through_its_tool_and_the_desk_reads_the_rendering() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let filed = calls.iter().find(|call| call["tool"] == "file_budget").unwrap();
    assert_eq!(filed["is_error"], false);
    assert_eq!(filed["text"], "filed budget.json and rendered budget.md");
    let output = format!("days/{DATE}/tasks/observer-1/attempt-1/output");
    let budget = String::from_utf8(world.read(&format!("{output}/budget.md"))).unwrap();
    assert!(budget.starts_with("# Budget\n\n## client-arrives\n\nA downloadable client arrives.\n"), "{budget}");
    assert!(budget.contains("Gazette has not told its readers about this before."));
    assert!(budget.contains("## The world"));
    let page = value(&world.prompt("desk-conference-1"), "published stories").unwrap().to_string();
    assert!(page.ends_with(&format!("days/{DATE}/published.md")), "{page}");
    assert_eq!(fs::read_to_string(&page).unwrap(), "# What Gazette has published\n\nGazette has published nothing yet.\n");
    assert!(value(&world.prompt("desk-conference-1"), "delivered coverage").is_none());
    for task in ["observer-1", "reporter-client-arrives-1", "writer-client-arrives-1", "writer-briefs-1", "desk-finish-1", "readers-editor"] {
        assert!(value(&world.prompt(task), "published stories").is_some(), "{task}");
    }
    assert!(world.prompt("observer-1").contains("- published stories: "));
    assert!(world.prompt("observer-1").contains("\n  Every story and brief Gazette has published"));
}

#[test]
fn a_second_day_reads_the_published_record_and_files_follow_ups() {
    let world = World::new();
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    let page = fs::read_to_string(world.newsroom.join(format!("days/{NEXT}/published.md"))).unwrap();
    assert!(page.contains(&format!("## {DATE}-client-arrives\n\nA story published on 15 October 2026. {TITLE}")), "{page}");
    assert!(page.contains(&format!("## {DATE}-cache-rules\n\nA brief published on")), "{page}");
    let budget: Value = serde_json::from_slice(&world.read(&format!("days/{NEXT}/tasks/observer-1/attempt-1/output/budget.json"))).unwrap();
    assert_eq!(budget["entries"][0]["told"], json!({"kind": "follow_up", "earlier": [format!("{DATE}-client-arrives")]}));
    let rendered = String::from_utf8(world.read(&format!("days/{NEXT}/tasks/observer-1/attempt-1/output/budget.md"))).unwrap();
    assert!(rendered.contains(&format!("Gazette has told readers about this in {DATE}-client-arrives.")), "{rendered}");
}

#[test]
fn the_writers_note_reaches_the_finish_and_stays_off_the_page() {
    let world = World::new();
    world.plan(json!({"writer": "departs"}));
    succeeded(&world.day(DATE));
    let note = value(&world.prompt("desk-finish-1"), "writer's note (client-arrives)").unwrap().to_string();
    assert!(note.ends_with("tasks/writer-client-arrives-1/attempt-1/output/writing.md"), "{note}");
    assert_eq!(fs::read_to_string(&note).unwrap(), DEPARTURE);
    assert!(world.prompt("desk-finish-1").contains("\n  The writer's note to the desk"));
    let (status, body) = world.public(&format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(status, 200);
    assert!(!String::from_utf8(body).unwrap().contains(DEPARTURE));
}
```

In `tests/handovers.rs`: `the_filing_line_names_each_shifts_tools` expects the observer line `Write in the output directory: snapshot.md, notebook.md. File through the tools: record_source, file_budget.\n` and the story writer's `Write in the output directory: writing.md. File through the tools: file_article.\n` (the briefs writer still has no `Write in the output directory`); `a_missing_hand_over_names_its_tool` asserts `prompts[1].contains("article.json is missing; file it with the file_article tool")` and `prompts[1].contains("writing.md is missing")`. In `introductions.rs`, add `"published stories"` and `"writer's note (client-arrives)"` (resolved by its stem) to the introduced list; the prose list is unchanged. In `handover.rs`:

```rust
#[test] fn a_note_may_be_blank_but_must_exist_as_a_regular_utf8_file() { /* missing → "writing.md is missing"; "" → Ok(""); symlink → "not a regular file"; [0xff] → "not UTF-8" */ }
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette --test budget --test handovers`
Expected: failures (the fake does not file a budget yet, so the observer is repaired and the day fails).

- [ ] **Step 3: Implement** the shifts, the introductions, `handover::note`, and the fake harness's observer and writer as described.

- [ ] **Step 4: Run the whole suite**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src crates/gazette-fakes/src crates/gazette/tests
git commit -m "Hand every role what Gazette has published and give the desk the writer's note"
```

---

### Task 6: Refusals the fake harness exercises end to end

**Files:**
- Modify: `crates/gazette-fakes/src/harness.rs` (observer modes `refused-budget`, `introduction-again`, `edit-budget-md`)
- Test: `crates/gazette/tests/budget.rs`

**Interfaces:**
- `refused-budget`: calls `file_budget` with `{"entries": [{"slug": "client-arrives", "happened": " ", "told": {"kind": "follow_up", "earlier": ["2026-10-01-nothing"]}, "significance": "s", "establish": "e", "line": "l", "sources": []}], "world": []}`, journals the answer and exits 0 without filing.
- `introduction-again`: files the default budget with every entry told `introduction` regardless of the page, journals the refusal, then files the default budget.
- `edit-budget-md`: files the default budget, then overwrites `budget.md` with `tampered\n`.

- [ ] **Step 1: Write the failing tests** in `tests/budget.rs`:

```rust
#[test]
fn a_refused_budget_lists_every_problem_and_the_repair_names_the_tool() {
    let world = World::new();
    world.plan(json!({"observer": ["refused-budget", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let refused = calls.iter().find(|call| call["tool"] == "file_budget").unwrap();
    assert_eq!(refused["is_error"], true);
    let text = refused["text"].as_str().unwrap();
    for problem in ["entry \"client-arrives\": happened must be nonblank text", "nothing has been published, so entry \"client-arrives\" cannot follow up or overturn an earlier story", "entry \"client-arrives\" names no sources", "the budget has no world items"] {
        assert!(text.contains(problem), "{text}");
    }
    assert!(world.prompts("observer-1")[1].contains("budget.json is missing; file it with the file_budget tool"));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn an_introduction_of_a_published_slug_is_refused_by_the_tool() {
    let world = World::new();
    succeeded(&world.day(DATE));
    world.plan(json!({"observer": "introduction-again"}));
    succeeded(&world.day(NEXT));
    let calls: Vec<Value> = world.tool_calls("observer-1").into_iter().filter(|call| call["tool"] == "file_budget").collect();
    let refused = calls.iter().find(|call| call["is_error"] == true).unwrap();
    assert!(refused["text"].as_str().unwrap().contains(&format!("entry \"client-arrives\" is an introduction, but Gazette published {DATE}-client-arrives")), "{refused}");
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_hand_edited_budget_is_rerendered_at_acceptance() {
    let world = World::new();
    world.plan(json!({"observer": "edit-budget-md"}));
    succeeded(&world.day(DATE));
    let budget = String::from_utf8(world.read(&format!("days/{DATE}/tasks/observer-1/attempt-1/output/budget.md"))).unwrap();
    assert!(budget.starts_with("# Budget\n"), "{budget}");
}
```

- [ ] **Step 2: Run to verify failure**; **Step 3: Implement the modes**; **Step 4: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette --test budget`; expected pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette-fakes/src/harness.rs crates/gazette/tests/budget.rs
git commit -m "Let the fake observer file a budget the tool refuses"
```

---

### Task 7: The runtime documented

**Files:**
- Modify: `docs/gazette-design.md` (sections "The reader" and "Sources and territory"), `docs/gazette-newsroom-design.md` (roles table: observer skills gain `read-the-world`; step 3 observer; step 4 conference; step 6 writing; the paragraph on hand-overs filed through tools)

- [ ] **Step 1: Rewrite** the observer step: the observer files the snapshot line and the notebook, records sources with `record_source`, and files the budget with `file_budget`, whose answer is the filing or every problem; the runtime writes `budget.json` and renders `budget.md`, the prose the desk, standards and the reader's editor read, each entry's line first. The collector writes `days/<date>/published.md`, what Gazette has published, from the coverage record; the observer, desk, reporters, writers and reader's editor receive it. The writer files `writing.md`, its note to the desk, beside the article; each finish receives every story's note. The reader section says who the reader is as the new reader page finds them.

- [ ] **Step 2: Check**: `grep -n "delivered coverage" docs/*.md` names only the reader's editor; `grep -n "read-the-world" docs/gazette-newsroom-design.md` finds the roles table.

- [ ] **Step 3: Commit**

```bash
git add docs/gazette-design.md docs/gazette-newsroom-design.md
git commit -m "Describe the budget filing, the published page and the writer's note"
```

---

### Task 8: The whole suite and a real-harness probe of the tool and the web

**Files:** none new.

- [ ] **Step 1:** `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test` → all pass; `cargo clippy --all-targets -- -D warnings` → clean; `cargo fmt --check` → clean.

- [ ] **Step 2: Probe `file_budget` with each harness once**, as the typed hand-overs plan probed `record_source`: build the debug binary, make a scratch invocation whose `tools.json` has `shift: "observe"`, `tools: ["record_source", "file_budget"]`, `hosts: ["seed.weforge.build", "weforge.build", "gazette.weforge.build"]`, an empty `coverage.json` in the scratch newsroom, and a file `output/note.txt`. Prompt, for `codex exec --dangerously-bypass-approvals-and-sandbox --model gpt-6-luna -c 'mcp_servers.gazette.command=…' -c 'mcp_servers.gazette.args=[…]' -c mcp_servers.gazette.required=true --json` and for `claude -p --model haiku --dangerously-skip-permissions --mcp-config <scratch>/mcp.json --strict-mcp-config --output-format stream-json --verbose < /dev/null`: "Record output/note.txt (from https://example.org/note, described as 'a greeting') with record_source, then file a budget with one entry about it, told as an introduction, and one world item resting on the same source; report each tool's answer in one line." Expected: `output/budget.json` and `output/budget.md` exist and `tools.jsonl` holds both calls. Keep the exact arguments each harness sent for the report.

- [ ] **Step 3: Probe the observer's reach to the web.** With `PATH="$PATH:/opt/p93/bin"`, run `codex exec --dangerously-bypass-approvals-and-sandbox --model gpt-6-luna "Fetch https://example.org/ with curl and report its title in one line."` Expected: the title `Example Domain`. If the shell cannot reach the web, stop and report it; the observer's binding is the publisher's decision, not this plan's.

- [ ] **Step 4:** Record both probes' outcomes in the final report, not in the repository.

---

### Task 9: The reader page, the charter's sentences and the observer's craft (most capable tier)

**Files:**
- Modify: `gazette/reader.md`, `gazette/charter.md` ("Put the story above the fold", the sentence beginning "Its news is what it is and what it lets someone do"; "Know the beat and the world")
- Modify: `gazette/skills/observer/shift/SKILL.md`, `walk-the-beat/SKILL.md`, `file-the-budget/SKILL.md`, `keep-the-notebook/SKILL.md` (only where it names the budget)
- Create: `gazette/skills/observer/read-the-world/SKILL.md`
- Modify: `crates/gazette/src/doctrine.rs` (`SKILLS` gains `(Role::Observer, "read-the-world", include_str!(…))` between `read-the-numbers` and `walk-the-beat`)
- Modify: `gazette/exercises/desk/budget.md`, `gazette/exercises/desk/README.md`
- Test: `crates/gazette/tests/handovers.rs` (`no_prompt_describes_a_field`), the doctrine tests

Material: the spec's sections "The reader page", "What readers have been told", "The observer's scan", "The budget filed through a tool", "The exercise" and its citations (Seelye's CJR passage on the writing guide, Prichard p. 6, The News Manual chapter 24). The reader page states the publisher's finding in the spec's substance. The charter gains, in "Know the beat and the world", one or two sentences: what is new is new to the reader, what matters is what matters to the world the reader follows, and the published work establishes what readers have been told; and its sentence on what news is becomes one that tells news by what happened and what it means to the reader, so a failure, a dispute or an experiment on the forge is news for what it shows. The observer's skills say what the scan is for, that the budget is filed with `file_budget`, which asks the three questions apart and answers with every problem, that the published-stories page is the record the second answer is checked against and that a new development gets a new slug, and that each source, the world's included, is recorded with `record_source`. `read-the-world` is a skill of its own: what the scan establishes (what is circulating among the paper's readers), the question a WeForge event answers or complicates, and that a day's scan that found nothing bearing on the day still records what was read. The exercise's budget is rewritten in the rendered form (Task 2's `render` layout) with a world section, its contenders including an arrival of a new kind of thing whose significance to a reader following the agentic internet is real and established beside the vivid incident; the subject stays Vellumquay and every record hypothetical; the README says what to read the front page for.

- [ ] **Step 1: Extend the failing test** `no_prompt_describes_a_field` with the words `"bears_on"`, `"follow_up"`, `"budget.json"`, `"entries"` (as `"\"entries\""`), and add to `tests/budget.rs`:

```rust
#[test] fn the_observers_skills_name_both_tools_and_the_world() { /* the observer-1 prompt's skills section contains "file_budget", "record_source" and "# Read the world"; the desk-conference-1 prompt's does not contain "file_budget" */ }
```

- [ ] **Step 2: Run to verify failure** (`read-the-world` is missing; the doctrine test `every_role_has_its_founding_skills_in_order_with_the_shift_first` fails once the directory exists without its `SKILLS` entry).

- [ ] **Step 3: Write** the reader page, the charter's sentences, the skills, the `SKILLS` entry and the exercise, reading each file whole first and regenerating a paragraph rather than patching a clause when its direction changes. Read the reader page and the new skill aloud once.

- [ ] **Step 4: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette --test handovers --test budget --test exercise doctrine::`; expected pass.

- [ ] **Step 5: Commit**

```bash
git add gazette/reader.md gazette/charter.md gazette/skills/observer crates/gazette/src/doctrine.rs gazette/exercises/desk crates/gazette/tests
git commit -m "Measure what is new against the reader and send the observer to read the world"
```

---

### Task 10: The desk's, the reporter's, the writer's, standards' and the reader's editor's craft (most capable tier)

**Files:**
- Modify: `gazette/skills/desk/news-conference/SKILL.md`, `write-the-front-page/SKILL.md`, `assign/SKILL.md`, `commission-the-writing/SKILL.md`, `finish/SKILL.md`, `shift/SKILL.md`
- Modify: `gazette/skills/reporter/establish-the-story/SKILL.md`, `give-the-desk-the-news/SKILL.md`, `shift/SKILL.md`
- Modify: `gazette/skills/writer/write-tight/SKILL.md`, `shift/SKILL.md`
- Modify: `gazette/skills/standards/check-the-facts/SKILL.md`
- Modify: `gazette/skills/readers-editor/read-as-the-reader/SKILL.md`, `write-the-memo/SKILL.md`, `shift/SKILL.md`
- Test: `crates/gazette/tests/handovers.rs`

Material: the spec's sections "The desk", "The reporter", "The writer", "Standards" and "The reader's editor", with its citations (The News Manual on the follow-up's paragraph of background and the shrinking series; the second-day lead; Seelye's quotation of the writing guide; Prichard p. 6). In substance: the conference reads the rendered budget and the published-stories page, and `front-page.md` carries the desk's own three answers for each contender in dinner words before the headline; the headline announces the significance made concrete by what happened; the first sentence makes event and significance intelligible to a stranger whether the story is a capability, a failure, a dispute or an experiment, and `write-the-front-page` loses its rule that the first sentence introduces the subject by what someone can now do with it; the decisive reporting question is the one that would establish or defeat the significance; the headline and first sentence are the desk's hypothesis, which the finish rewrites when the reporting changed the framing and says so in `finish.md`; a commission names whether the story is an introduction or a follow-up and, for a follow-up, the earlier stories and dates. The reporter's `reporting.md` opens with its own three answers read against the published page, says where the reporting confirmed, changed or complicated the framing and proposes the headline the evidence supports; a finding that defeats the premise is the news. `write-tight` distinguishes the introduction (opens on what happened, makes the subject intelligible and its importance apparent in the first paragraphs, without the whole undertaking) from the follow-up (opens on the development, one paragraph of background naming the earlier Gazette story and its date, shrinking as the series runs, and for one that overturns, what the earlier story said and what the record shows); the writer takes the commission's headline as the desk's hypothesis and writes the headline the evidence supports where the reporting changed the framing, saying where and why in `writing.md`, which stays with the desk, the article carrying no account of the newsroom's reasoning; wider reporting appears attributed to its outlet, apart from what Gazette established. `check-the-facts` gains the two checks: outside reporting attributed as the outlet's and Gazette's findings as Gazette's; a connection between a WeForge event and a wider development supported by the sources. The reader's editor asks whether a reader following the agentic internet learns what happened and why it matters, traces whether the budget's significance reached the page or the repository's change replaced it, reads each entry's answer about what readers were told against the published page by substance, and names in the memo an introduction that was a follow-up.

- [ ] **Step 1: Write the failing test** in `tests/budget.rs`:

```rust
#[test] fn the_writers_skills_name_the_note_and_the_desks_the_hypothesis() { /* the writer-client-arrives-1 prompt's skills section contains "writing.md"; the desk-conference-1 prompt's skills section contains "published" and "hypothesis"; no prompt's skills section contains "by what someone can now do with it" */ }
```

- [ ] **Step 2: Run to verify failure.**

- [ ] **Step 3: Write** the skills under the rules above, reading each whole first; regenerate a paragraph rather than patch a clause where the direction changes. Read `write-the-front-page`, `write-tight` and `give-the-desk-the-news` aloud once.

- [ ] **Step 4: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test -p gazette --test handovers --test budget --test learning doctrine::`; expected pass.

- [ ] **Step 5: Commit**

```bash
git add gazette/skills crates/gazette/tests
git commit -m "Write the headline from the significance and tell an introduction apart from a follow-up"
```

---

### Task 11: Final verification

**Files:** none new.

- [ ] **Step 1:** `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo test` → all pass; `cargo clippy --all-targets -- -D warnings` → clean; `cargo fmt --check` → clean.

- [ ] **Step 2: Read the day's prompts once as a role would.** Run one fake day in a scratch world (`cargo test -p gazette --test budget the_observer_files_the_budget_through_its_tool -- --nocapture` with a temporary `eprintln!` of the prompt, removed before commit, or read `days/<date>/tasks/*/attempt-1/prompt.txt` from a kept tempdir): the observer's prompt names both tools, introduces the published page under its path, and no skill names a field.

- [ ] **Step 3: Run the desk exercise** with the real desk binding: `gazette exercise --exercise gazette/exercises/desk --output <scratch>/exercise`. Read `front-page.md` for whether the headline of the lead announces the arrival's significance through what happened, and whether each contender's three answers come before its headline. Record the reading in the final report.

---

### Task 12: The live test

**Files:** none in the repository.

The spec's acceptance: one zero-history day from this head, dated to its UTC slot, with the site empty, published live; it passes when the outcome is `published`, the budget filing carries world items with outside sources, and the lead's headline and first paragraph tell a reader following the agentic internet what happened on WeForge and why it matters, read by the publisher and the reader's editor's memo together.

- [ ] **Step 1: Build the binary from the branch head** with the private target: `CARGO_TARGET_DIR=/var/mnt/bulk/work/reader-knowledge-target cargo build --release -p gazette`; copy `release/gazette` to a new trial directory `/var/lib/orca/.local/state/gazette-trials/<YYYYMMDD>-1/bin/`, with `gazette.toml` and `run-day.sh` copied from `gazette-trials/20261016-2` and their paths changed to the new directory, and `source-commit` holding the head's hash.

- [ ] **Step 2: Reset to zero history.** On the weforge host (`ssh weforge`): as the `gazette` user remove `current` and `releases` under `/var/www/gazette`, keeping `.ssh`. Archive the earlier trial newsroom as a tarball beside it and delete the directory.

- [ ] **Step 3: Run the day** for today's UTC date: `run-day.sh <date>`; the exit file reads `exit 0`.

- [ ] **Step 4: Read the result.** `gazette inspect --config <trial>/gazette.toml --date <date>` reports `published`. `days/<date>/tasks/observer-1/attempt-1/output/budget.json` holds world items each with a source whose address is outside the seed, the site and the publication hosts. Open `https://gazette.weforge.build/` and read the lead's headline and first paragraph; read `craft/memos/<date>.md`. Keep the newsroom.

- [ ] **Step 5: Report** the outcome, the lead's headline and first paragraph, the memo's judgment of the lead and the budget's three answers for it, to the publisher, who reads them with the memo. The reading decides whether the patch ships.
