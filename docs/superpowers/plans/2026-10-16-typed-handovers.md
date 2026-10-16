# Hand-overs Filed Through Tools Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Roles file source descriptors, articles, the makeup and the returns through tools the gazette binary serves for one shift, with schemas generated from the Rust types, answers at once, and a day that fails loudly.

**Architecture:** A new `tools` module in the `gazette` crate holds the argument types (with `schemars` schemas), a hand-written JSON-RPC stdio loop for the protocol subset both harnesses send, and one handler per tool that validates, writes into the shift's output directory and logs to `tools.jsonl`. `tasks.rs` writes a per-attempt tool context, launches each harness with the server, judges an attempt as accepted, unacceptable, a launch failure or a missing server, and lists every problem in the one repair. The shifts declare their tools, gather every acceptance problem, and the finish adds implied returns at acceptance. The fake harness speaks the protocol so the launch flags and the server are tested end to end.

**Tech Stack:** Rust 2024 (rust-version 1.98), serde, serde_json, `schemars` 1 (new workspace dependency, cached locally as 1.2.2), clap, existing `agent-launch` and `gazette-fakes` crates.

**Spec:** `docs/superpowers/specs/2026-10-16-typed-handovers-design.md`

## Global Constraints

- Everything in the repository is public copy: doc comments that become tool and field descriptions, skill text and commit messages follow the publisher's prose rules (describe the thing from the thing, no sentence true of every case, state positively, no rhetorical questions, examples from real journalism or plainly hypothetical, never name another site or product in WeForge documentation).
- No description of a hand-over field exists outside the Rust types. `gazette/handover/` and `doctrine::Shape` are removed.
- The only new dependency is `schemars = "1"` in `[workspace.dependencies]`; the protocol loop is hand-written.
- Production runs without development tools: the server is the running `gazette` binary (`std::env::current_exe()`, already used for the agent gate).
- Build and test with `CARGO_TARGET_DIR=/tmp/cargo-target-gazette`; run one cargo process at a time (memory and `/tmp` limits). `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass at every commit.
- Skill text (Task 11) is written by the most capable tier (`claude-opus-5-5`); route that task's implementer accordingly.
- Commit messages describe the current work for a reader who knows nothing of its history; no references to trials, past failures or this plan.

## Review Focus

- A `record_source` call whose `file` is a directory or a symlink: the tool refuses with one sentence naming the path, and files nothing (Task 3 tests it).
- A second `record_source` call for the same `file`: the earlier descriptor is replaced, not duplicated (Task 3 tests it).
- A `tools/call` whose `arguments` is not a JSON object, or a request without an `id` for a method that needs one: the loop answers a JSON-RPC error and keeps serving (Task 2 tests it).
- A newsroom path containing a space and an apostrophe: the Codex `-c` TOML values and the Claude JSON config still name the right command (Task 4 tests it).
- An interruption during the relaunch of a launch failure: the resumed day knows the attempt was a relaunch and fails rather than relaunching again (Task 5 tests it).

---

### Task 1: Argument types and generated schemas

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`: add `schemars = "1"`), `crates/gazette/Cargo.toml` (`schemars.workspace = true`)
- Modify: `crates/gazette/src/ids.rs` (`Slug` schema), `crates/gazette/src/handover.rs`, `crates/gazette/src/article.rs` (derive `JsonSchema`, doc comments on every field)
- Create: `crates/gazette/src/tools/mod.rs` (declares `pub mod args; pub mod protocol;`, rest filled by Task 3), `crates/gazette/src/tools/args.rs`
- Modify: `crates/gazette/src/lib.rs` (`pub mod tools;`)
- Test: unit tests in `crates/gazette/src/tools/args.rs`

**Interfaces:**
- Produces:
  - `impl schemars::JsonSchema for Slug` (a string, `pattern` `^[a-z0-9][a-z0-9-]{0,63}$`, description: a lowercase name with digits and hyphens, at most 64 characters, never `briefs`).
  - `#[derive(JsonSchema)]` on `Makeup`, `Shift`, `Return`, `Returns`, `SourceDescriptor`, `Article`, `Element`, `Cell`, `ListStyle`, each field documented with one sentence.
  - In `tools/args.rs`, all `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)] #[serde(deny_unknown_fields)]`:
    - `pub struct RecordSource { pub public_url: String, pub description: String, pub file: String, #[serde(default)] pub revision: Option<String> }`
    - `pub struct FileArticle { pub article: Article }`
    - `pub struct FileBrief { pub slug: Slug, pub article: Article }`
    - `pub struct ReviseArticle { pub slug: Slug, pub article: Article }`
    - `pub type MakeUp = Makeup;` and `pub type ReturnWork = Returns;` (no runtime-supplied fields, so the persisted type is the argument type)
  - `impl RecordSource { pub fn into_descriptor(self, captured_at: String, file: String) -> SourceDescriptor }`
  - `pub fn schema_for<T: JsonSchema>() -> serde_json::Value` returning `schemars::schema_for!(T)` as a `Value` with `$schema` removed.
  - `pub fn property_names(schema: &serde_json::Value) -> BTreeSet<String>`: the keys of the top-level `properties`.

- [ ] **Step 1: Write the failing tests** in `tools/args.rs`:

```rust
#[test]
fn every_persisted_field_is_an_argument_or_runtime_supplied() {
    let persisted = property_names(&schema_for::<SourceDescriptor>());
    let mut arguments = property_names(&schema_for::<RecordSource>());
    arguments.insert("captured_at".into());
    assert_eq!(persisted, arguments);
    assert_eq!(property_names(&schema_for::<FileArticle>()), ["article"].into_iter().map(String::from).collect());
    assert_eq!(property_names(&schema_for::<Makeup>()), ["lead","talker","stories","briefs","held","folded"].into_iter().map(String::from).collect());
}

#[test]
fn argument_schemas_refuse_unknown_fields_and_document_every_field() {
    for schema in [schema_for::<RecordSource>(), schema_for::<FileArticle>(), schema_for::<FileBrief>(), schema_for::<ReviseArticle>(), schema_for::<Makeup>(), schema_for::<Returns>()] {
        assert_eq!(schema["additionalProperties"], serde_json::json!(false), "{schema}");
        for (name, property) in schema["properties"].as_object().unwrap() {
            assert!(property["description"].as_str().is_some_and(|d| !d.trim().is_empty()), "{name} has no description");
        }
    }
    let slug = schema_for::<Slug>();
    assert_eq!(slug["pattern"], "^[a-z0-9][a-z0-9-]{0,63}$");
}

#[test]
fn a_recorded_source_becomes_a_descriptor_with_the_runtime_fields() {
    let args = RecordSource { public_url: "https://example.org/a".into(), description: "A record".into(), file: "/tmp/a".into(), revision: None };
    let descriptor = args.into_descriptor("2026-10-16T00:00:00Z".into(), "sources/a".into());
    assert_eq!(descriptor.captured_at, "2026-10-16T00:00:00Z");
    assert_eq!(descriptor.file, "sources/a");
    assert_eq!(descriptor.public_url, "https://example.org/a");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::args`
Expected: compile error (module and types missing).

- [ ] **Step 3: Add the dependency, derive the schemas, write the types.** Doc comments are the agent-facing descriptions; for example on `RecordSource::description`: `/// The source as a reader would name it, such as the migration guide or the release record.` On `Element`, the serde tag `type` stays; schemars renders the internally tagged enum as `oneOf` with `additionalProperties: false` on each variant because of `deny_unknown_fields`. `schema_for` uses `schemars::schema_for!(T)` then `serde_json::to_value` and removes `$schema`.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::args`
Expected: 3 passed.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gazette/Cargo.toml crates/gazette/src/lib.rs crates/gazette/src/ids.rs crates/gazette/src/handover.rs crates/gazette/src/article.rs crates/gazette/src/tools
git commit -m "Describe each hand-over's arguments as a schema generated from its type"
```

---

### Task 2: The protocol loop

**Files:**
- Create: `crates/gazette/src/tools/protocol.rs`
- Test: unit tests in the same file

**Interfaces:**
- Produces:
  - `pub struct Tool { pub name: String, pub description: String, pub input_schema: serde_json::Value }`
  - `pub struct CallResult { pub text: String, pub is_error: bool }`
  - `pub trait Handler { fn tools(&self) -> Vec<Tool>; fn call(&mut self, name: &str, arguments: serde_json::Value) -> CallResult; fn log(&mut self, line: &serde_json::Value); }`
  - `pub fn serve(input: impl BufRead, output: impl Write, handler: &mut impl Handler) -> std::io::Result<()>`: reads one JSON-RPC message per line until EOF.
  - `pub const PROTOCOL_VERSION: &str = "2025-06-18";`

Behaviour: `initialize` answers `{protocolVersion: <the client's if given, else PROTOCOL_VERSION>, capabilities: {tools: {}}, serverInfo: {name: "gazette", version: env!("CARGO_PKG_VERSION")}}`; `notifications/initialized` and any other notification (no `id`) get no reply; `ping` answers `{}`; `tools/list` answers `{tools: [{name, description, inputSchema}]}`; `tools/call` with `params.name` and `params.arguments` (an object; absent means `{}`) answers `{content: [{type: "text", text}], isError}`; an unknown tool name is `CallResult { is_error: true, text: "no tool named <name> in this shift" }`; `arguments` that is not an object answers error `-32602`; an unknown method with an `id` answers error `-32601`; a line that is not JSON answers error `-32700` with `id: null`. Every request and every reply passes to `handler.log` as `{"direction": "in"|"out", "message": <value>}` before the reply is written.

- [ ] **Step 1: Write the failing tests** with a `Recording` handler holding one tool `echo` whose `call` returns the arguments as text, and `serve` driven by `Cursor<Vec<u8>>`:

```rust
#[test]
fn the_loop_answers_initialize_list_call_and_ping() { /* feed four lines; assert four replies in order; the initialize reply has protocolVersion "2025-11-25" echoed from the request, capabilities.tools, serverInfo.name "gazette"; tools/list names "echo" with inputSchema; tools/call answers content[0].text == arguments text and isError false; ping answers {} */ }

#[test]
fn notifications_get_no_reply_and_unknown_methods_an_error() { /* "notifications/initialized" and a notification "foo" → no output; {"id":1,"method":"bar"} → error.code -32601 */ }

#[test]
fn bad_arguments_and_bad_json_are_errors_not_panics() { /* tools/call with "arguments": [] → error -32602; a line "{" → error -32700 with id null; the loop continues to answer a following ping */ }

#[test]
fn an_unknown_tool_is_an_error_result() { /* tools/call name "nope" → result.isError true, text "no tool named nope in this shift" */ }

#[test]
fn every_message_is_logged_in_order() { /* handler.lines alternates in/out */ }
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::protocol`
Expected: compile error.

- [ ] **Step 3: Implement `serve` and the types** in `tools/protocol.rs` (plain `serde_json::Value` handling, no new crate).

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::protocol`
Expected: 5 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/tools/protocol.rs crates/gazette/src/tools/mod.rs
git commit -m "Serve a shift's tools over standard input and output"
```

---

### Task 3: The shift's tools and their handlers

**Files:**
- Modify: `crates/gazette/src/tools/mod.rs`
- Create: `crates/gazette/src/tools/sources.rs`, `crates/gazette/src/tools/articles.rs`, `crates/gazette/src/tools/finish.rs`
- Modify: `crates/gazette/src/handover.rs` (`Makeup::check` collecting problems; `Returns::check` likewise)
- Test: unit tests in each new file, and `crates/gazette/src/tools/mod.rs`

**Interfaces:**
- Consumes: Task 1 types; Task 2 `Handler`, `Tool`, `CallResult`; `render::render_to_directory(store, article_path, story, output, base_url, notice)` and `render::render(store, &article, story, base_url, None, None)`; `reporting::is_png`, `png_check::check`, `interview::MARKER`; `git::git(dir, args)`.
- Produces, in `tools/mod.rs`:
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields, rename_all = "snake_case")] pub enum ShiftKind { Observe, Report, Write, WriteBriefs, Finish, Correct }`
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct ToolContext { pub shift: ShiftKind, pub tools: Vec<String>, pub newsroom: PathBuf, pub output: PathBuf, pub base_url: String, pub date: EditionDate, pub story: Option<StoryId>, pub stories: Vec<Slug>, pub briefs: Vec<Slug>, pub assignments: Vec<Slug>, pub round: Option<Round> }` where `tools` is copied from the shift's `Filing.tools` (Task 5), so the filing line and the server share one list.
  - `pub const CONTEXT: &str = "tools.json";` and `pub const LOG: &str = "tools.jsonl";` (both in the invocation directory)
  - `pub struct Server { context: ToolContext, log: PathBuf, store: Store }` with `pub fn new(context: ToolContext, invocation: &Path) -> Server` and `impl Handler for Server`.
  - `Server::tools()` offers exactly `context.tools`, each with the description and schema of its argument type; a call to any other name is `"no tool named <name> in this shift"`.
  - `pub fn started(invocation: &Path) -> bool`: `tools.jsonl` exists and holds a line whose `message.method == "initialize"`.
  - `pub fn run(newsroom: PathBuf, invocation: PathBuf) -> Result<u8>`: reads `invocation/tools.json`, builds the server, calls `protocol::serve` on locked stdin/stdout, returns 0.
  - `pub(crate) type Problems = Vec<String>;` and `pub(crate) fn answer(result: Result<String, Problems>) -> CallResult`: accepted text as is; refused text is the problems joined by `\n`, `is_error: true`.
- Produces, in `tools/sources.rs`: `pub fn record_source(context: &ToolContext, args: RecordSource) -> Result<String, Problems>`:
  - resolves a relative `file` against the output directory first and, when nothing is there, against the server's working directory (the harness's, which for a day shift is the newsroom root); refuses if not a regular file (symlinks are followed with `fs::metadata` only when the resolved path stays inside `context.newsroom` or the output; a dangling link or a directory is refused: `"<file> is not a regular file"`);
  - refuses interview material (an ancestor holding `interview::MARKER`), a bad PNG, a URL that `SourceDescriptor::validate` refuses, blank description; all problems collected;
  - when the file is not already under the output's `sources/`, copies it to `sources/<stem>` where `<stem>` is the file name, and on collision with a different source `sources/<stem>-<first 8 hex of sha256>`; a repeat call for the same original path reuses its name;
  - derives `revision` when absent and the original file lies inside a git work tree: `git -C <dir> rev-parse HEAD` trimmed (errors leave it `None`);
  - stamps `captured_at` as RFC 3339 UTC seconds (`time::OffsetDateTime::now_utc()` formatted `Rfc3339`);
  - writes `sources/<name>.json` where `<name>` is the retained file's name, through `json::to_bytes`;
  - returns `"recorded <description> as sources/<name>.json"` followed, when any regular file under `sources/` (recursively, excluding `*.json` descriptors) has no descriptor naming it, by `"\nfiles under sources/ with no descriptor yet: a, b"`.
- Produces, in `tools/articles.rs`: `pub fn file_article(context, args: FileArticle) -> Result<String, Problems>` (writes `article.json`, renders `preview/` with `context.story`, answer `"filed article.json; preview at <output>/preview/<page_path>"`); `pub fn file_brief(context, args: FileBrief) -> Result<String, Problems>` (slug must be in `context.briefs`; writes `briefs/<slug>/article.json`; renders in memory; answer names the file then `"\nbriefs still to file: x, y"` when any of `context.briefs` has no `briefs/<slug>/article.json`); `pub fn revise_article(context, args: ReviseArticle) -> Result<String, Problems>` (slug in `context.stories` → `articles/<slug>/article.json` plus `articles/<slug>/preview/`; in `context.briefs` → the file and an in-memory render; otherwise refused `"<slug> names neither a story nor a brief of the day"`).
- Produces, in `tools/finish.rs`: `pub fn make_up(context, args: Makeup) -> Result<String, Problems>` (every problem from `Makeup::check(&makeup, &articles)` where `articles = stories ++ briefs`; writes `makeup.json`; removes `returns.json` if present and appends `"; withdrew returns.json"`); `pub fn return_work(context, args: Returns) -> Result<String, Problems>` (checks each return against `Returnable { assignments, stories, briefs }` of the context, collecting problems, allowing an empty list; writes `returns.json`; removes `makeup.json` if present and says so; answer ends with `"new commissions filed beside this get their returns without being named"`). The second finish's filing lists no `return_work`, so the server never offers it there.
- Produces, in `handover.rs`: `pub fn Makeup::check(&self, articles: &[Slug]) -> Problems` (the existing checks, every problem) with `Makeup::parse` keeping its signature by joining; `pub fn Returns::check(&self, returnable: &Returnable) -> Problems` likewise, without the nonempty rule, which moves to the finish acceptance (Task 6).

- [ ] **Step 1: Write the failing tests.** In `tools/sources.rs` with a tempdir newsroom and output:

```rust
#[test] fn a_source_inside_the_output_is_recorded_with_a_stamped_time() { /* write output/sources/a.txt; record_source → Ok text starts "recorded A record as sources/a.txt.json"; the descriptor parses with SourceDescriptor::parse; captured_at parses as Rfc3339 */ }
#[test] fn a_source_outside_the_output_is_copied_in_and_its_revision_derived() { /* init a git repo with a committed README.md in the tempdir; record it → sources/README.md exists with the same bytes; descriptor.revision == rev-parse HEAD */ }
#[test] fn two_sources_sharing_a_basename_keep_distinct_copies() { /* two README.md from different dirs → sources/README.md and sources/README.md-<8 hex>; both descriptors name their own file */ }
#[test] fn recording_the_same_file_twice_replaces_its_descriptor() { /* same path, two descriptions → one descriptor file, the later description */ }
#[test] fn a_directory_a_dangling_link_and_interview_material_are_refused() { /* three calls, each Err with one sentence naming the path or "interview material" */ }
#[test] fn every_problem_is_listed_at_once() { /* http URL + blank description + missing file → Err with 3 lines */ }
#[test] fn the_answer_names_files_without_descriptors() { /* output/sources/b.txt present but unrecorded → text ends with "files under sources/ with no descriptor yet: b.txt" */ }
```

In `tools/articles.rs`:

```rust
#[test] fn an_article_is_filed_and_previewed() { /* a held descriptor under newsroom/evidence/sources/x.json cited; Ok; article.json and preview/stories/<story>/index.html exist */ }
#[test] fn an_article_with_two_problems_is_refused_with_both() { /* empty title and a missing citation → Err of 2 lines; article.json absent */ }
#[test] fn a_brief_answer_names_the_briefs_still_owed() { /* context.briefs = [a, b]; file a → text ends "briefs still to file: b"; file b → no such line */ }
#[test] fn revising_a_name_that_is_neither_story_nor_brief_is_refused() {}
```

In `tools/finish.rs`:

```rust
#[test] fn a_makeup_lists_every_misplaced_and_unplaced_slug() { /* lead unknown + brief unplaced → 2 problems */ }
#[test] fn make_up_and_return_work_supersede_each_other() { /* return_work then make_up → returns.json gone, text contains "withdrew returns.json"; and the reverse */ }
#[test] fn return_work_accepts_an_empty_list() {}
```

In `tools/mod.rs`:

```rust
#[test] fn the_server_offers_exactly_the_contexts_tools() { /* context.tools = ["record_source"]; tools/list names only record_source, with a nonempty description and an inputSchema whose additionalProperties is false */ }
#[test] fn the_server_logs_and_reports_whether_it_started() { /* Server with Observe; drive protocol::serve with initialize + tools/list; started(invocation) == true; a fresh dir → false */ }
#[test] fn a_tool_of_another_shift_is_refused_by_name() { /* Observe server, tools/call make_up → isError, "no tool named make_up in this shift" */ }
#[test] fn an_unknown_field_is_refused_by_name() { /* Observe server, tools/call record_source with {"public_url":…, "description":…, "file":…, "repository": "x"} → isError, text contains "unknown field `repository`" */ }
#[test] fn a_file_inside_the_output_but_outside_sources_is_copied_in() { /* output/note.txt recorded as "note.txt" → sources/note.txt and sources/note.txt.json exist; "output/note.txt" relative to the working directory resolves too */ }
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::`
Expected: compile errors.

- [ ] **Step 3: Implement the handlers, `Server`, `tools_for`, `started`, `run`, and the `check` methods.** `Server::call` deserializes the arguments with `serde_json::from_value` and turns a serde error into one problem `"<tool>'s arguments are not valid: <error>"`. Tool descriptions come from the argument type's schema `description` (the struct doc comment); `input_schema` from `args::schema_for`.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette tools::`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/tools crates/gazette/src/handover.rs
git commit -m "File sources, articles, the makeup and the returns through a shift's tools"
```

---

### Task 4: The `tools` subcommand and the harness launch lines

**Files:**
- Modify: `crates/gazette/src/cli.rs` (add `Command::Tools { newsroom: PathBuf, invocation: PathBuf }` → `crate::tools::run`)
- Modify: `crates/gazette/src/bindings.rs`
- Test: `crates/gazette/src/bindings.rs` tests

**Interfaces:**
- Produces:
  - `pub struct ToolServer { pub command: PathBuf, pub args: Vec<String> }` in `bindings.rs`, with `pub fn for_invocation(gazette: &Path, newsroom: &Path, invocation: &Path) -> ToolServer` (`args = ["tools", "--newsroom", <newsroom>, "--invocation", <invocation>]`) and `pub fn claude_config(&self) -> serde_json::Value` = `{"mcpServers": {"gazette": {"type": "stdio", "command": <command>, "args": [...]}}}`.
  - `pub const CLAUDE_TOOLS_CONFIG: &str = "mcp.json";` (written into the invocation directory by Task 5).
  - `Binding::argv(&self, invocation: &Path, tools: Option<&ToolServer>) -> Vec<OsString>`: with tools, Codex appends `-c mcp_servers.gazette.command=<json string of command>`, `-c mcp_servers.gazette.args=<json array of args>`, `-c mcp_servers.gazette.required=true`; Claude appends `--mcp-config <invocation>/mcp.json --strict-mcp-config`. Without tools, the lines are as today.

- [ ] **Step 1: Write the failing test** extending `the_harness_argv_follows_the_documented_shape`: with `ToolServer::for_invocation(Path::new("/opt/gaz ette's/bin/gazette"), Path::new("/n"), dir)`, the Codex argv ends with

```rust
"-c", "mcp_servers.gazette.command=\"/opt/gaz ette's/bin/gazette\"",
"-c", "mcp_servers.gazette.args=[\"tools\",\"--newsroom\",\"/n\",\"--invocation\",\"/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1\"]",
"-c", "mcp_servers.gazette.required=true",
```

and the Claude argv ends with `"--mcp-config", "/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1/mcp.json", "--strict-mcp-config"`; and a new test `the_claude_config_names_the_server` asserting `claude_config()["mcpServers"]["gazette"]["args"][0] == "tools"`.

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette bindings`
Expected: compile error (new signature).

- [ ] **Step 3: Implement** `ToolServer`, the argv extension (TOML basic strings written with `serde_json::to_string`, which escapes `"` and `\` the way TOML reads them), and the `Tools` subcommand. Update the existing `argv` callers in `tasks.rs` to pass `None` for now.

- [ ] **Step 4: Run to verify pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette bindings`
Expected: pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/cli.rs crates/gazette/src/bindings.rs crates/gazette/src/tasks.rs
git commit -m "Start a shift's tool server from each harness's launch line"
```

---

### Task 5: Launching with tools, judging an attempt, the repair and the exit code

**Files:**
- Modify: `crates/gazette/src/tasks.rs`, `crates/gazette/src/record.rs` (`Invocation`), `crates/gazette/src/day/mod.rs`, `crates/gazette/src/doctrine.rs` (remove `Shape`, `shape`)
- Delete: `gazette/handover/article.md`, `gazette/handover/makeup.md`, `gazette/handover/returns.md`
- Test: `crates/gazette/tests/runner.rs`, `crates/gazette/tests/handovers.rs`, `crates/gazette/tests/day.rs`

**Interfaces:**
- Consumes: `tools::{ToolContext, ShiftKind, CONTEXT, started}`, `bindings::{ToolServer, CLAUDE_TOOLS_CONFIG}`.
- Produces:
  - `pub struct Filing { pub write: &'static str, pub tools: &'static [&'static str] }` (tool names); the prompt line becomes `Write in the output directory: <write>.` when `tools` is empty, else `Write in the output directory: <write>. File through the tools: <a>, <b>.`
  - `pub struct ToolShift { pub kind: ShiftKind, pub story: Option<StoryId> }`; `run_task(day, role, task, inputs, filing, tools: Option<ToolShift>, accept: impl Fn(&Path) -> Result<T, Vec<String>>)`. With `Some`, `launch_attempt` writes `<attempt>/tools.json` (a `ToolContext` with `stories = active.stories()`, `briefs = active.briefs()`, `assignments = active.assignments()`, `round` parsed from the task's trailing `-<n>`), writes `<attempt>/mcp.json` from `ToolServer::claude_config` when the harness is Claude, and passes `Some(&server)` to `argv`.
  - `Invocation` gains `#[serde(default)] pub relaunched: bool`.
  - `enum Judged<T> { Accepted(T), Unacceptable(Vec<String>), LaunchFailed(String), ServerMissing(String) }` and `fn judge(facts, dir, had_tools, harness, accept) -> Judged<T>`: exit 0 with `had_tools` and `!tools::started(dir)` → `ServerMissing("the tool server did not start for this shift")`; exit 0 and, for Claude, a `system` event in `stdout.jsonl` whose `mcp_servers` names `gazette` with a status other than `connected` or whose `mcp_server_errors` is a nonempty array → `ServerMissing(...)`; exit 0 otherwise → `accept`; non-zero or signal → `LaunchFailed("the agent exited with status N" | "was killed by signal S" | "exit status is unknown")`.
  - `conclude`: `Accepted` → settle accepted; `ServerMissing(p)` → settle `Failed { attempt, problem: p }`; `LaunchFailed(p)` when `!relaunched && repair.is_none()` → `relaunched = true`, loop; `LaunchFailed(p)` otherwise → `Failed { attempt, problem }`, where `problem` adds `"; the tool server was never initialized"` when `had_tools` and no attempt's `tools.jsonl` has an initialize record; `Unacceptable(ps)` when `repair.is_none()` → `repair = Some(ps)`, loop; else `Failed { problem: ps.join("\n") }`.
  - `REPAIR` text unchanged; the prompt ends with `Problem: <p>` for one problem and `Problems:\n- <p1>\n- <p2>` for several.
  - `pub const FAILED_DAY: u8 = 3;` in `day/mod.rs`: `run` returns `Ok(FAILED_DAY)` when `conclude` recorded `Outcome::Failed`; `run_day` returns `Ok(FAILED_DAY)` when `settle_completed` finds an existing result with `outcome == Failed`, `Ok(0)` for other existing results.
  - The `render command` rewrite in `launch_attempt` is removed; `day::render_command` is removed in Task 6.

- [ ] **Step 1: Write the failing tests.** In `tests/handovers.rs` replace `a_nonzero_exit_is_repaired` with:

```rust
#[test]
fn a_nonzero_exit_is_relaunched_once_without_repair_text() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0], prompts[1].replace("attempt-2", "attempt-1"));
    assert!(!prompts[1].contains("Problem"));
}

#[test]
fn two_launch_failures_fail_the_day_with_the_failed_exit_code() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "crash"]}));
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "failed");
    assert!(result["failure"].as_str().unwrap().starts_with("the agent exited with status 7"));
    assert_eq!(world.day(DATE).status.code(), Some(3));
}
```

Update `a_second_unusable_return_fails_the_day` to assert `world.day(DATE).status.code() == Some(3)` instead of `succeeded`; update `tests/day.rs:375-378`, `tests/newsroom.rs:29,97` and `tests/corrections.rs:158` the same way (a failed day exits 3). Update `the_finish_receives_the_makeup_and_returns_shapes_and_the_writer_the_article_shape` into `the_filing_line_names_each_shifts_tools`: the first finish prompt contains `"Write in the output directory: finish.md, articles/<slug>/article.json, makeup.json or returns.json, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md. File through the tools: revise_article, make_up, return_work."`, the second finish names `revise_article, make_up` only, the writer's `file_article`, the observer's `record_source`, standards no tool line, and no prompt contains `"citations"` (the shape text is gone). Add to `tests/runner.rs`:

```rust
#[test]
fn a_repair_lists_every_problem() { /* run_task with an accept returning Err(vec!["budget.md is missing".into(), "snapshot.md is missing".into()]) in mode "missing" then "default"; prompt 2 contains "Problems:\n- budget.md is missing\n- snapshot.md is missing" */ }

#[test]
fn an_interrupted_relaunch_resumes_as_a_relaunch() { /* save a record with invocation {attempt: 2, relaunched: true, repair: null} and a settled exit.json with code 7 in attempt-2; run_task → Handed::Failed, no third launch */ }
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette --test handovers --test runner`
Expected: compile errors and failures.

- [ ] **Step 3: Implement.** Remove `Shape` and the three prose files; `Filing.tools`; `ToolShift` and the context in `launch_attempt`; `Judged`, `judge`, `conclude` with `relaunched`; the problems list; `FAILED_DAY`. Every `run_task` caller passes `None` and wraps its accept errors in `vec![]` for now (Task 6 reworks them).

- [ ] **Step 4: Run the whole suite**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette`
Expected: pass, apart from tests that name the `render command`, which Task 6 removes; list them in the commit message body if any remain red, or complete Task 6 before committing.

- [ ] **Step 5: Commit**

```bash
git add -A crates/gazette/src crates/gazette/tests gazette/handover
git commit -m "Launch each shift with its tool server, relaunch a failed harness once and list every problem"
```

---

### Task 6: The shifts declare their tools and gather every problem

**Files:**
- Create: `crates/gazette-fakes/src/tools.rs` (the client described in Task 7; this task needs it so the suite stays green)
- Modify: `crates/gazette-fakes/src/lib.rs`, `crates/gazette-fakes/src/harness.rs` (`main` starts the client from argv before `run` whenever a server is configured, journals nothing yet), `crates/gazette/src/day/observing.rs`, `reporting.rs`, `writing.rs`, `finishing.rs`, `corrections.rs`, `day/mod.rs` (remove `render_command`)
- Test: `crates/gazette/tests/handovers.rs`, `crates/gazette/tests/day.rs`

Once the shifts pass `Some(ToolShift)`, `judge` requires an initialize record in every attempt, so the fake harness must start and initialize the server from this task on; its hand-written files stay as they are until Task 7 moves the filings onto the tools.

**Interfaces:**
- Consumes: Task 5 `run_task` signature, `ToolShift`, `ShiftKind`; Task 3 `Makeup::check`, `Returns::check`; the Task 7 `Client::from_argv`.
- Produces:
  - Filings: observer `write: "budget.md, snapshot.md, notebook.md", tools: &["record_source"]`; reporter `write: "reporting.md", tools: &["record_source"]`; writer story `write: "article.json", tools: &["file_article"]`; briefs `write: "briefs/<slug>/article.json", tools: &["file_brief"]`; finish first `write: "finish.md, articles/<slug>/article.json, makeup.json or returns.json, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md", tools: &["revise_article", "make_up", "return_work"]`; finish second `write: "finish.md, articles/<slug>/article.json, makeup.json", tools: &["revise_article", "make_up"]`; correction `write: "article.json, notice.md", tools: &["file_article"]`.
  - Each `run_task` call passes `Some(ToolShift { kind, story })`: Observe/Report/Finish/WriteBriefs with `story: None`; Write with `Some(StoryId::of(&date, slug))`; Correct with `Some(pending.story_id)`.
  - Every acceptance closure returns `Result<T, Vec<String>>` and continues past a failure to collect the rest: `accept_sources` reports every bad descriptor; the briefs acceptance reports every missing or bad brief; the finish acceptance reports the finish note, every revised article, and the makeup or returns problems together. A missing hand-over names its tool: `"article.json is missing; file it with the file_article tool"`, `"makeup.json is missing; file it with the make_up tool"`, `"briefs/<slug>/article.json is missing; file it with the file_brief tool"`.
  - Finish, first round, `returns.json` present: `Returns` parsed without the nonempty rule; the new commissions are read; the implied returns (`report` per new assignment, `write` per new budget story, `{"shift":"write","story":"briefs"}` when any new brief) are appended when absent; the combined list must be nonempty (`"returns.json returns nothing and the finish commissions nothing"`); `Finished::Returns.returns` carries the combined list, so `FinishOutcome::Returns` and the clock are unchanged.
  - The `render command` inputs are removed from the writer, finish and correction shifts; `day::render_command` is deleted.

- [ ] **Step 1: Write the failing tests.** In `tests/handovers.rs`:

```rust
#[test]
fn a_missing_hand_over_names_its_tool() {
    let world = World::new();
    world.plan(json!({"writer": ["missing", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("writer-client-arrives-1");
    assert!(prompts[1].contains("Problem: article.json is missing; file it with the file_article tool"), "{}", prompts[1]);
}

#[test]
fn the_implied_returns_of_new_commissions_are_added_at_acceptance() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["commission-only", "default"]}));
    succeeded(&world.day(DATE));
    let returns: Value = serde_json::from_slice(&world.read(&format!("days/{DATE}/tasks/desk-finish-1/attempt-1/output/returns.json"))).unwrap();
    assert_eq!(returns["returns"], json!([]));
    assert!(world.tasks().contains(&"reporter-late-release-2".to_string()), "{:?}", world.tasks());
    assert_eq!(world.result(DATE)["outcome"], "published");
}
```

Remove `the_render_command_quotes_a_newsroom_path_with_spaces` and `a_repaired_render_command_names_the_current_output`; assert in `a_prompt_carries_charter_reader_skills_memo_and_paths_in_order` that `value(&prompt, "render command").is_none()` for the writer. (The fake's `commission-only` mode is added in Task 7; write the test now, it goes green there.)

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette --test handovers`
Expected: failures on the new tests.

- [ ] **Step 3: Implement the filings, the tool shifts, the collecting acceptances and the returns synthesis.** Keep the acceptance file-based so a hand-written file in the right shape still passes.

- [ ] **Step 4: Run to verify**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette`
Expected: pass except the two tests awaiting Task 7's fake modes.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day crates/gazette/tests
git commit -m "Give each shift its tools and name every problem of a hand-over at once"
```

---

### Task 7: The fake harness files through the tools

**Files:**
- Modify: `crates/gazette-fakes/src/tools.rs` (created in Task 6), `crates/gazette-fakes/src/harness.rs`
- Test: `crates/gazette/tests/handovers.rs` (new scenarios), `crates/gazette/tests/day.rs`

**Interfaces:**
- Produces, in `gazette-fakes/src/tools.rs`:
  - `pub struct Client { child: Child, reader: BufReader<ChildStdout>, writer: ChildStdin, next_id: u64 }`
  - `pub fn from_argv(program: &str, args: &[String]) -> Result<Option<Client>, String>`: for `claude`, reads the file after `--mcp-config` and takes `mcpServers.gazette.{command,args}`; for `codex`, parses `-c mcp_servers.gazette.command=<toml string>` and `-c mcp_servers.gazette.args=<toml array>` (both JSON-compatible); `None` when no server is configured. Spawns the command with piped stdio, sends `initialize` (protocolVersion `"2025-06-18"`) then `notifications/initialized`.
  - `pub fn list(&mut self) -> Result<Vec<String>, String>` (tool names) and `pub fn call(&mut self, name: &str, arguments: Value) -> Result<(bool, String), String>` returning `(isError, text)`.
  - Each call is journaled by the harness as a line in the state's `tools.jsonl`: `{"task", "tool", "arguments", "is_error", "text"}`.
- Modify `harness.rs`:
  - `main` builds the client from argv, before `run`, whenever a server is configured, so every mode including `missing` and `crash` initializes the server; mode `no-tools` alone skips starting the server, prints for `claude` `{"type":"system","subtype":"init","mcp_servers":[{"name":"gazette","status":"failed"}]}` and exits 0 after writing its usual files by hand.
  - `conference` gains mode `two-briefs`, writing `briefs/cache-rules.md` and `briefs/cache-notes.md`.
  - `observer` and `report` write `sources/source.txt` then call `record_source {public_url: SOURCE_URL, description: "retained public source", file: "sources/source.txt", revision: "abc123"}`; mode `outside-source` records a file written under the state directory instead and asserts the answer names `sources/source.txt`; `bad-source-url` and `interview-source` keep writing descriptors by hand (an unacceptable hand-over); new mode `refused-source` calls the tool with `"https://["` and a blank description, exits 0 without filing.
  - `writer`, `briefs`, `finish` (revisions, makeup, returns) and `correction` call `file_article`, `file_brief`, `revise_article`, `make_up`, `return_work`; the `corrupt` modes keep writing by hand; new modes: `refused-article` (calls `file_article` with an empty title and a missing citation, journals the answer, exits 0 without filing), `owed-brief` (files only the first brief through the tool and exits 0), `commission-only` (first finish writes `assignments/late-release.md` and calls `return_work {"returns": []}`), `two-filings` (calls `return_work` then `make_up`, the day proceeds on the makeup).
  - Existing `World` helpers gain `pub fn tool_calls(&self, task: &str) -> Vec<Value>` reading the state's `tools.jsonl`.

- [ ] **Step 1: Write the failing tests** in `tests/handovers.rs`:

```rust
#[test]
fn a_filing_through_the_tools_is_accepted_and_logged() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("reporter-client-arrives-1");
    assert_eq!(calls[0]["tool"], "record_source");
    assert_eq!(calls[0]["is_error"], false);
    assert!(calls[0]["text"].as_str().unwrap().starts_with("recorded retained public source as sources/source.txt.json"));
    let log = world.newsroom.join(format!("days/{DATE}/tasks/reporter-client-arrives-1/attempt-1/tools.jsonl"));
    assert!(fs::read_to_string(log).unwrap().contains("\"initialize\""));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_refused_filing_lists_two_problems_and_files_nothing() {
    let world = World::new();
    world.plan(json!({"writer": ["refused-article", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("writer-client-arrives-1");
    assert_eq!(calls[0]["is_error"], true);
    assert_eq!(calls[0]["text"].as_str().unwrap().lines().count(), 2);
    assert!(world.prompts("writer-client-arrives-1")[1].contains("article.json is missing; file it with the file_article tool"));
}

#[test]
fn an_accepted_filing_names_the_work_still_owed() {
    let world = World::new();
    world.plan(json!({"desk-conference": "two-briefs", "writer-briefs": ["owed-brief", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("writer-briefs-1");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["is_error"], false);
    assert!(calls[0]["text"].as_str().unwrap().ends_with("briefs still to file: cache-notes"), "{}", calls[0]);
    assert!(world.prompts("writer-briefs-1")[1].contains("briefs/cache-notes/article.json is missing; file it with the file_brief tool"));
}

#[test]
fn a_server_that_never_started_fails_the_day() {
    let world = World::new();
    world.plan(json!({"observer": "no-tools"}));
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(world.result(DATE)["failure"], "the tool server did not start for this shift");
    assert_eq!(world.prompts("observer-1").len(), 1);
}

#[test]
fn a_source_copied_from_outside_the_output_is_retained() {
    let world = World::new();
    world.plan(json!({"reporter": "outside-source"}));
    succeeded(&world.day(DATE));
    assert!(world.newsroom.join(format!("days/{DATE}/tasks/reporter-client-arrives-1/attempt-1/output/sources/source.txt")).is_file());
}

#[test]
fn the_later_finish_filing_supersedes_the_earlier() {
    let world = World::new();
    world.plan(json!({"desk-finish": "two-filings"}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("desk-finish-1");
    assert!(calls.last().unwrap()["text"].as_str().unwrap().contains("withdrew returns.json"));
    assert_eq!(world.result(DATE)["outcome"], "published");
}
```

- [ ] **Step 2: Run to verify failure**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette --test handovers`
Expected: failures.

- [ ] **Step 3: Implement the fake client and the modes.** The client is line-delimited JSON over the child's stdio; `from_argv` must handle both harness spellings exactly as Task 4 emits them.

- [ ] **Step 4: Run the whole suite**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test`
Expected: all pass, including the two tests left red by Task 6.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette-fakes crates/gazette/tests
git commit -m "Let the fake harnesses file through a shift's tools"
```

---

### Task 8: Each structured input is introduced in prose

**Files:**
- Create: `crates/gazette/src/day/introductions.rs`
- Modify: `crates/gazette/src/tasks.rs` (`prompt`), `crates/gazette/src/day/mod.rs` (`pub(crate) mod introductions;`)
- Test: unit test in `introductions.rs`, `crates/gazette/tests/handovers.rs`

**Interfaces:**
- Produces: `pub(crate) fn introduce(label: &str) -> Option<&'static str>`: matches the label, or its prefix before ` (` for labels such as `brief (slug)`, against a table of `(label, sentence)`. Labels to cover: `capture`, `changes`, `site`, `statistics series`, `delivered coverage`, `edition`, `held source descriptors`, `held evidence`, `held stories`, `makeup`, `current article`, `current page`, `current brief`, `published article`, `earlier uncertainty`, `day folder`, `edition page`, `last edition`. Prose inputs (`budget`, `snapshot`, `notebook`, `front page`, `assignment`, `budget story`, `brief`, `reporting`, `desk's note`, `first reporting`, `standards findings`, `first findings`, `first finishing note`, `correction notice`, `craft repository`, `interview command`) are not introduced.
- The prompt line becomes `- <label>, <sentence>: <value>` when a sentence exists, `- <label>: <value>` otherwise. Sentences follow the prose rules; for example `delivered coverage, every story Gazette has published, with each version's article, sources and page`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_structured_input_has_an_introduction() { /* for each label in the list above, introduce(label).is_some(); introduce("brief (cache-rules)").is_none(); introduce("current brief (cache-rules)").is_some() */ }
```

and in `tests/handovers.rs` extend `a_prompt_carries_charter_reader_skills_memo_and_paths_in_order` to assert the observer prompt contains `"- capture, "` and `"- budget: "` is unchanged in the reporter prompt; `value(&prompt, "capture")` must still find the path, so update `gazette_fakes::harness::value` to accept a label followed by `, ` as well as `: `.

- [ ] **Step 2: Run to verify failure**; **Step 3: Implement**; **Step 4: Run** `cargo test -p gazette`; expected pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day crates/gazette/src/tasks.rs crates/gazette-fakes/src/harness.rs crates/gazette/tests
git commit -m "Introduce each structured input in a sentence beside its path"
```

---

### Task 9: Server-start detection from the Claude stream, and the fakes' claude stream

**Files:**
- Modify: `crates/gazette/src/tasks.rs` (`fn claude_server_failed(dir: &Path) -> Option<String>`), `crates/gazette-fakes/src/harness.rs` (the fake `claude` prints `{"type":"system","subtype":"init","mcp_servers":[{"name":"gazette","status":"connected"}]}` when it started a server)
- Test: `crates/gazette/src/tasks.rs` unit tests

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_claude_init_event_naming_a_failed_server_is_detected() { /* stdout.jsonl with status "failed" → Some(text containing "gazette"); with status "connected" → None; with "mcp_server_errors": ["x"] → Some */ }
```

- [ ] **Step 2–4:** fail, implement (`judge` consults it for Claude attempts with tools), pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/tasks.rs crates/gazette-fakes/src/harness.rs
git commit -m "Read a failed tool server from the harness's first event"
```

---

### Task 10: Documentation of the runtime

**Files:**
- Modify: `docs/gazette-design.md` (lines near 117–120 and wherever the render command or prose shapes are described)

- [ ] **Step 1: Rewrite the hand-over paragraph**: the observer and reporter record sources with the shift's `record_source` tool, which stamps the capture time and retains the copy; writers and the desk file articles, the makeup and the returns through tools whose schemas come from the runtime's types; every structured input is introduced in prose; a failed day exits 3.

- [ ] **Step 2: Check** `grep -n "render command\|handover/" docs/*.md` returns nothing.

- [ ] **Step 3: Commit**

```bash
git add docs/gazette-design.md
git commit -m "Describe how roles file hand-overs through tools"
```

---

### Task 11: Skills name the tools, and two desk craft fixes (most capable tier)

**Files:**
- Modify: `gazette/skills/reporter/shift/SKILL.md:11`, `reporter/establish-the-story/SKILL.md:55`, `reporter/give-the-desk-the-news/SKILL.md:14`, `observer/shift/SKILL.md:13`, `observer/file-the-budget/SKILL.md:12`, `observer/keep-the-notebook/SKILL.md:11`, `observer/walk-the-beat/SKILL.md:42`, `observer/read-the-numbers/SKILL.md:19`, `writer/shift/SKILL.md:21-22`, `writer/use-the-page/SKILL.md:17-18`, `writer/write-a-brief/SKILL.md:53`, `desk/shift/SKILL.md:17-21`, `desk/finish/SKILL.md:66-67,79-83`, `desk/make-up/SKILL.md:13,18`, `desk/write-the-front-page/SKILL.md`, `desk/commission-the-writing/SKILL.md`
- Test: `crates/gazette/tests/handovers.rs` (a prompt never contains a field name)

Rules: say what the hand-over is for and name the tool that files it; no field names, no file format; the writer's articles are filed with `file_article` (briefs with `file_brief`); the desk revises with `revise_article`, makes up with `make_up`, returns work with `return_work`, and commissions stay markdown files whose returns follow automatically; sources are recorded with `record_source`, which keeps the copy and stamps the time, so the reporter supplies the public address and what the source is to a reader. The two craft fixes: in `write-the-front-page`, the brief slot carries the brief's headline and standfirst and the folding note goes to the commission; in `commission-the-writing`, a commission says what the piece says and where its facts come from, and states the record's limits once as facts about the subject, with no list of what the piece must not claim.

- [ ] **Step 1: Write the failing test** in `tests/handovers.rs`:

```rust
#[test]
fn no_prompt_describes_a_field() {
    let world = World::new();
    succeeded(&world.day(DATE));
    for task in world.tasks() {
        let prompt = world.prompt(&task);
        for word in ["captured_at", "public_url", "\"citations\"", "standfirst\":", "sources/<name>.json", "supplied shape"] {
            assert!(!prompt.contains(word), "{task} says {word}");
        }
    }
}
```

- [ ] **Step 2: Run to verify failure** (`supplied shape` still appears).

- [ ] **Step 3: Edit the skills** under the prose rules, reading each skill whole before changing it, and regenerating a paragraph rather than patching a clause when its direction changes.

- [ ] **Step 4: Run** `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette --test handovers --test learning`; expected pass. Read the three edited desk skills aloud once.

- [ ] **Step 5: Commit**

```bash
git add gazette/skills crates/gazette/tests/handovers.rs
git commit -m "Point each role at the tool that files its hand-over"
```

---

### Task 12: Whole-suite verification and a real-harness probe

**Files:** none new.

- [ ] **Step 1:** `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test` → all pass; `cargo clippy --all-targets -- -D warnings` → clean; `cargo fmt --check` → clean.

- [ ] **Step 2: Probe the real server with each harness once.** Build `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo build -p gazette`. In a scratch directory make a fake invocation: `tools.json` with `shift: "report"`, `output: <scratch>/output`, `newsroom: <scratch>` (containing an empty `evidence/`), `base_url: "https://gazette.weforge.build"`, `date: "2026-10-16"`, `story: null`, empty slug lists, `round: 1`; put a file `output/note.txt`. Then, with `PATH="$PATH:/opt/p93/bin"` and a git repository as the working directory:

```bash
echo "Record output/note.txt (from https://example.org/note, described as 'a greeting') with record_source and report its answer in one line." \
| codex exec --dangerously-bypass-approvals-and-sandbox --model gpt-6-luna -c 'mcp_servers.gazette.command="<target>/debug/gazette"' -c 'mcp_servers.gazette.args=["tools","--newsroom","<scratch>","--invocation","<scratch>"]' -c mcp_servers.gazette.required=true --json
```

and the same prompt through `claude -p --model haiku --dangerously-skip-permissions --mcp-config <scratch>/mcp.json --strict-mcp-config --output-format stream-json --verbose < /dev/null`, with `mcp.json` from `ToolServer::claude_config`. Expected for both: `output/sources/note.txt.json` exists with a `captured_at`, and `<scratch>/tools.jsonl` holds `initialize`, `tools/list`, `tools/call`.

- [ ] **Step 3:** Record the probe's outcome in the final report, not in the repository.
