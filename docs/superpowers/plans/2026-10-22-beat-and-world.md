# The Forge Is the Beat Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A report from outside the forge reaches the page only inside a forge story it bears on, a quiet day leads with an introduction of what is on the forge, the budget refuses a story with no source on the forge, and the permanent archive restarts on a paper made under that rule.

**Architecture:** The rule lives in the charter and six skills; one structural check in `Budget::check` refuses an entry with no source on Gazette's own hosts on a live day, skipped on a day run from a capture; a second desk exercise puts a silent forge beside a strong world report. The craft is proved on this machine by the exercise, the prepared quiet day and one zero-history live day whose delivery goes nowhere, then handed to weforge-infra for the reset. The open statistics patch ships first, with its owed restore advice fixed, and this branch rebases onto it before any code changes.

**Tech Stack:** Rust 2024 (rust-version 1.98), serde, schemars, reqwest's `Url`, the `gazette-fakes` harness and servers for tests, the prepared quiet day under `gazette/exercises/days/quiet`, Radicle patches through `weforge:ship`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-10-22-beat-and-world-design.md`. The reference library at `~/.local/share/library` was consulted for how a beat paper uses outside reporting as context and what it leads with on a slow day; its catalogue holds software and AI books only (searched `journalism`, `newspaper`, `slow news`, `localis`/`localiz`, `beat` across every card and table of contents; the terms and the one hit are kept privately in `pentaxis93-library: citations/gazette-works/2026-10-22-beat-and-world.md`), so nothing in it bears on this design. The craft tasks cite the journalism the skills already carry.

## Global Constraints

- Everything in the repository is public copy. Examples come from real journalism or are plainly hypothetical, and hypothetical material uses reserved example addresses (`*.example`, `*.invalid`).
- No text records the October 22 edition, the earlier craft or this decision as history. Repository text and commit messages describe the current work for a reader who knows nothing of its history. Before each craft commit, `grep -n "October 22\|previous edition\|earlier edition\|no longer\|used to\|until now" <changed files>` prints nothing.
- Craft text uses the words the roles already have: the beat, the forge, the world, an introduction, a candidate, the budget. It describes the thing from the thing: no category-true sentences, no negative lists, no rhetorical questions, and never names another site.
- The charter is fixed and outside every role's authority; this patch changes it once, in the section "Know the beat and the world".
- The runtime stays the least machinery: one check, its tests, its generated description. No press-time refusal.
- Build with a private target directory: `export CARGO_TARGET_DIR=/var/mnt/bulk/work/beat-and-world-target` for every cargo command in this worktree (the scratch disk refuses large builds, and a target shared across worktrees swaps their binaries).
- Git commits need the author supplied per command: `GIT_AUTHOR_NAME=pentaxis93 GIT_AUTHOR_EMAIL=git@pentaxis93.dev GIT_COMMITTER_NAME=pentaxis93 GIT_COMMITTER_EMAIL=git@pentaxis93.dev`. Radicle commands need `PATH="$PATH:/opt/p93/bin"` (append, never prepend). Compound commands with `git`, `rad` or `sed` go in a script file under the scratchpad and run by absolute path.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass at every commit.
- Production reporting runs without development tools; the exercise and the days use the installed harnesses.

## Decisions the spec leaves to the builder

- **Exercise layout.** `gazette/exercises/desk/` becomes a directory of two exercises, `contenders/` (the existing budget and snapshot) and `silent-forge/` (the new one), with one `README.md` describing both. The `exercise` command takes either subdirectory. (Task 8)
- **Where the day's material came from.** A new `budget::Material { Live, Captured }` travels in the tool context and to `Budget::check`; the forge-source check runs only for `Material::Live`. (Task 6)
- **Problem message.** `entry "<slug>" has no source on the forge (<hosts>); record the source on the forge the story rests on, and file a report from outside the forge under the world`. (Task 6)
- **The fakes' story is on the fake forge.** `SOURCE_URL` in `gazette-fakes` becomes an address on the fake seed's host, so every fake day files under the rule; a new observer mode `off-forge-story` first files an entry whose only source is the world report. (Task 7)
- **Trial directories.** `/var/lib/orca/.local/state/gazette-trials/<UTC date>-<n>/` with `bin/gazette`, `gazette.toml`, `source-commit`, `run-day.sh` (or `run-exercise.sh`), the newsroom, and `reading.md` holding the reading. The sealed edition is read from `publications/candidates/edition-<date>/edition.json` for the page's order and headlines, and each placed article is rendered with `gazette render` into `<trial>/reading/<slug>/` for the stranger's reading. (Tasks 9 and 11)
- **Charter and skill wording.** The copy in Tasks 3 to 5 is the decision; the implementer may tighten it in the register of the file it joins without changing what it says.

## Review Focus

- A source whose public URL is on a subdomain of an own host, or spells the host in capitals: it counts as on the forge, as the world-item rule already treats it. Test in Task 6.
- An entry whose only sources are descriptors nobody recorded: the forge problem is reported beside the missing-descriptor problem, and nothing panics on the absent descriptor. Test in Task 6.
- A day run from a capture: an entry with outside sources only files, and the world-item rule still holds on that day. Tests in Tasks 6 and 7.
- An entry with no sources at all: it gets both `names no sources` and the forge problem, mirroring a world item with no sources. Test in Task 6.
- The `--exercise` path naming the parent `gazette/exercises/desk/`: the command says `budget.md is missing` and launches no harness. Test in Task 8.

---

### Task 1: Ship the statistics record patch with its restore advice fixed

**Files:**
- Modify: `docs/operations.md` on branch `statistics-record` (worktree `/var/mnt/scratch/worktrees/weforge-gazette/statistics-record`; if absent, `git worktree add /var/mnt/scratch/worktrees/weforge-gazette/statistics-record statistics-record` from the clone), the paragraph beginning `A \`gazette: statistics:\` line that begins \`cannot\``.

**Interfaces:**
- Consumes: Radicle patch `be4c0207ff9d550330591aec1b53aaa13eec21e9` (head `a8e8986`, base `b160ed9`).
- Produces: `main` at the merge commit of that patch, which Task 2 rebases onto.

- [ ] **Step 1: Replace the restore advice**

In that paragraph, replace the two sentences `Restore the file from a retained copy of the newsroom, or repair it in place. Keep every record file, including \`cursor.json\`, because the collector decides what is new from them.` with:

```markdown
Repair the file in place, or restore it from a retained copy of the newsroom.
Restore one file alone only when the copy holds its exact original bytes.
Otherwise restore the whole `statistics/` directory from one copy: the files
decide together what is new, and an older file beside newer ones loses rows
that `collections.jsonl` records as written, which the collector never writes
again. Keep every record file, including `cursor.json`.
```

- [ ] **Step 2: Check the paragraph reads whole**

Run: `grep -n -A12 "begins \`cannot\`" /var/mnt/scratch/worktrees/weforge-gazette/statistics-record/docs/operations.md`
Expected: the paragraph runs from the `cannot` line through `those days have no \`site.*\` rows.` with the new sentences in the middle and no duplicated sentence.

- [ ] **Step 3: Commit on the statistics branch**

```bash
git add docs/operations.md
git commit -m "Say when one statistics file can be restored alone"
```

- [ ] **Step 4: Ship the patch**

Invoke `weforge:ship` for patch `be4c020`, from the statistics-record worktree. The ship pushes the new revision, reshapes, reviews, merges to `main` and delivers. Record the merge commit.
Expected: `rad patch show be4c020` reports `Status merged`; `git log --oneline -1 rad/main` is the merge commit.

- [ ] **Step 5: Fast-forward the clone's main and remove the statistics worktree**

From outside any worktree: `git -C /var/home/core/src/weforge-gazette merge --ff-only rad/main`, `git branch --unset-upstream statistics-record`, then `git worktree remove /var/mnt/scratch/worktrees/weforge-gazette/statistics-record` and `git branch -d statistics-record`. Delete the SDD workspace `.superpowers/sdd/2026-10-21-statistics-record/` if it still exists.
Expected: `git -C /var/home/core/src/weforge-gazette log --oneline -1` matches `rad/main`.

---

### Task 2: Rebase this branch onto the merged main and prove the build

**Files:**
- No file changes beyond the rebase.

**Interfaces:**
- Consumes: `main` from Task 1.
- Produces: branch `beat-and-world` whose two spec commits sit on the new `main`; the statistics module (`crate::statistics::DAY_SERIES`) is in `day/observing.rs`.

- [ ] **Step 1: Rebase**

From the beat-and-world worktree, in a scratchpad script: `git fetch rad && git rebase rad/main`.
Expected: no conflicts (the branch holds only the spec and this plan); `git log --oneline -3` shows the two spec commits and this plan above the merge commit.

- [ ] **Step 2: Build and run every check**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: every test passes (the statistics patch's 503 plus main's), clippy and fmt clean.

- [ ] **Step 3: Commit nothing; note the base**

Run: `git merge-base rad/main HEAD`
Expected: the merge commit from Task 1.

---

### Task 3: The rule in the charter

**Files:**
- Modify: `gazette/charter.md`, section `## Know the beat and the world`.

**Interfaces:**
- Produces: the charter text every role's prompt carries (`doctrine::CHARTER`).

- [ ] **Step 1: Rewrite the section**

Replace the section's paragraph with:

```markdown
The repositories on the seed are what Gazette covers; the world around them is
what makes it news. Read that world as a matter of course. What is new is new
to the reader, and what matters is what matters to the world the reader
follows. A report from outside the forge belongs on the page inside the story
on the forge it bears on, as the measure of what happened there, never as a
story or a brief of its own. The paper’s published work establishes what
readers have been told; the newsroom’s familiarity cannot. Introduce
undertakings through what happens, and on a day that brings no event,
introduce what is on the forge that the reader has not been told, for what it
does and what it shows.
```

- [ ] **Step 2: Read the section aloud against the charter's voice**

Check: every sentence has a subject and a verb in the charter's register, the typographic apostrophes match the file, and the section has no sentence about any past edition.

- [ ] **Step 3: Run the tests that carry the charter**

Run: `cargo test -p gazette --test exercise --test budget`
Expected: PASS (the charter compiles into every prompt).

- [ ] **Step 4: Commit**

```bash
git add gazette/charter.md
git commit -m "Keep the world on the page as the measure of what happened on the forge"
```

---

### Task 4: The observer's craft

**Files:**
- Modify: `gazette/skills/observer/read-the-world/SKILL.md`, `gazette/skills/observer/file-the-budget/SKILL.md`, `gazette/skills/observer/walk-the-beat/SKILL.md`, `gazette/skills/observer/keep-the-notebook/SKILL.md`.

**Interfaces:**
- Consumes: the charter from Task 3.
- Produces: the observer's four skills, compiled by `doctrine::SKILLS`; the words `standing candidate` and `untold` appear in `file-the-budget`, which Task 7's test checks in the observer's prompt.

- [ ] **Step 1: `read-the-world`: the consequence**

In the third paragraph, after `File what the scan found with the budget.`, insert:

```markdown
The world goes on the budget as what it is, a report read this week; it is
never a candidate story, however strong the report, because the paper’s
stories are what happened on the forge.
```

The hypothetical example and the closing question stay.

- [ ] **Step 2: `file-the-budget`: the standing candidates**

After the paragraph that begins `Answer the second question from the page of what Gazette has published`, insert a paragraph:

```markdown
Beside the day’s events, file the forge’s standing candidates: an undertaking,
a repository, a release or a way of working that exists on the forge and that
the page of what Gazette has published has never told. Each is an entry like
any other. Its answer to the second question is an introduction, its sources
are on the forge, its significance is what the thing does and what it shows,
at its true size, and its line says so. How many to file is your judgment: at
least one while untold subjects remain, and on a day that brings no event,
enough for the desk to choose between. A subject the paper has told leaves the
list. A report from outside the forge is never an entry; it goes under the
world, and the tool refuses an entry with no source on the forge.
```

- [ ] **Step 3: `walk-the-beat`: keep the untold subjects**

After the sentence `Read each discovery against the page of what Gazette has published: a subject the paper has never told needs an introduction, and a subject it has told is news for what has changed since.`, insert:

```markdown
Keep the subjects the paper has never told, so the budget can offer the desk
an introduction on any day, and first on a day that brings no event.
```

- [ ] **Step 4: `keep-the-notebook`: the list**

After `Give a lead its reason for being interesting.`, insert:

```markdown
Keep the list of what the forge holds that the paper has not told, with what
each does and where its record is, and strike a subject when an edition tells
it.
```

- [ ] **Step 5: Check for witness marks and register**

Run: `grep -n "October 22\|previous edition\|earlier edition\|no longer\|used to\|until now" gazette/skills/observer/*/SKILL.md`
Expected: no output. Read each inserted paragraph aloud in the skill's own paragraph; the first line of each file (the one-line description) still describes the skill.

- [ ] **Step 6: Run the observer's prompt tests**

Run: `cargo test -p gazette --test budget the_observers_skills_name_both_tools_and_the_world`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add gazette/skills/observer
git commit -m "File the forge's untold subjects as standing candidates and keep the world under the world"
```

---

### Task 5: The desk's and the writer's craft

**Files:**
- Modify: `gazette/skills/desk/news-conference/SKILL.md`, `gazette/skills/writer/write-a-brief/SKILL.md`.
- Read against the rule, change at most a phrase: `gazette/skills/desk/write-the-front-page/SKILL.md`, `gazette/skills/desk/assign/SKILL.md`, `gazette/skills/desk/commission-the-writing/SKILL.md`, `gazette/skills/desk/make-up/SKILL.md`.

**Interfaces:**
- Consumes: the charter from Task 3.
- Produces: the desk skills the exercise compiles (`Role::Desk` in `doctrine::SKILLS`); the sentence `A quiet day’s best true news is on the forge.` in `news-conference`.

- [ ] **Step 1: `news-conference`: the quiet day**

Replace the sentence `A quiet day still has a lead: give its best true news the prominence it earns.` with:

```markdown
A quiet day’s best true news is on the forge. When no entry reports an event,
the lead is the introduction the most readers would want, sized by what the
thing does and how far it reaches, and the world’s reporting on the budget is
the measure the desk can set it against. The world is never the lead, the
talker or a brief, and a lead’s headline names the forge’s thing.
```

- [ ] **Step 2: `write-a-brief`: forge news with attribution**

After the first sentence of the second paragraph, `Find the happening and the reason someone would want to know it.`, insert:

```markdown
A brief is forge news. A report from outside the forge enters the paragraph as
attribution for the measure of that news, in the sentence where the reader
needs it, never as the news.
```

- [ ] **Step 3: Read the other four desk skills against the rule**

For each of `write-the-front-page`, `assign`, `commission-the-writing` and `make-up`: read it once asking whether a sentence could be read as letting a world report run as a story, a talker or a brief. Change only such a sentence, by a phrase. The expectation is that none needs one; record in the commit message body which files were read and left as they are.

- [ ] **Step 4: Check for witness marks**

Run: `grep -n "October 22\|previous edition\|earlier edition\|no longer\|used to\|until now" gazette/skills/desk/*/SKILL.md gazette/skills/writer/*/SKILL.md`
Expected: no output.

- [ ] **Step 5: Run the prompt tests**

Run: `cargo test -p gazette --test exercise --test budget`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add gazette/skills/desk gazette/skills/writer
git commit -m "Lead a quiet day with an introduction of the forge and keep a brief on the forge"
```

---

### Task 6: The budget refuses a story with no source on the forge

**Files:**
- Modify: `crates/gazette/src/budget.rs` (docs, `Material`, `check`, unit tests), `crates/gazette/src/tools/budget.rs` (call and tests), `crates/gazette/src/tools/mod.rs` (`ToolContext`, description test), `crates/gazette/src/tools/test_support.rs` (context), `crates/gazette/src/tasks.rs` (context construction), `crates/gazette/src/day/observing.rs` (check at acceptance), `docs/gazette-newsroom-design.md` (step 3 of the day).

**Interfaces:**
- Consumes: `ActiveDay.capture: Option<PathBuf>` (`record.rs`), `tasks::own_hosts(&Config) -> Vec<String>`, `handover::SourceDescriptor.public_url`.
- Produces:
  - `pub enum Material { Live, Captured }` in `budget.rs`: `Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize`, `#[serde(rename_all = "snake_case")]`. Doc: where the day's material came from; a prepared capture's addresses are local servers, so the forge-source check does not apply to it.
  - `Budget::check(&self, published: &[StoryId], descriptors: &BTreeMap<String, SourceDescriptor>, hosts: &[String], material: Material) -> Vec<String>`.
  - `ToolContext.material: Material` (doc: the material the shift works from, which decides whether a story needs a source on the forge).
  - The problem text, exactly: `entry "<slug>" has no source on the forge (<hosts joined by ", ">); record the source on the forge the story rests on, and file a report from outside the forge under the world`.
  - `Budget`'s doc comment (the `file_budget` tool's description) and `Entry.sources`'s doc comment both contain `on the forge` and say a report from outside the forge goes under the world.

- [ ] **Step 1: Write the failing unit tests in `budget.rs`**

Change the test helpers: `source_map()` gains `"sources/forge.json"` → `SourceDescriptor { public_url: "https://gazette.example/release", description: "The release record", file: "sources/forge.html", .. }` and `a.json`'s description becomes `"An outside report"`; `sound_budget()` entries[0].sources becomes `["sources/forge.json"]`; `problems()` passes `Material::Live`. Update `the_budget_renders_as_prose_with_the_line_first`'s expected text to the new descriptions and addresses. Add:

```rust
#[test]
fn an_entry_needs_a_source_on_the_forge() {
    let refused = |hosts: &str| format!(
        "entry \"client-arrives\" has no source on the forge ({hosts}); record the source on the forge the story rests on, and file a report from outside the forge under the world"
    );
    let mut budget = sound_budget();
    budget.entries[0].sources = vec!["sources/a.json".into()];
    for host in ["gazette.example", "GAZETTE.EXAMPLE"] {
        assert_eq!(
            budget.check(&[], &source_map(), &[host.into()], Material::Live),
            [refused(host)]
        );
    }
    budget.entries[0].sources.push("sources/forge.json".into());
    assert!(problems(&budget, &[]).is_empty());
    let mut descriptors = source_map();
    descriptors.insert("sources/docs.json".into(), SourceDescriptor {
        public_url: "https://docs.gazette.example/guide".into(),
        captured_at: "2026-10-16T00:00:00Z".into(),
        description: "A guide".into(),
        file: "sources/docs.html".into(),
        revision: None,
    });
    budget.entries[0].sources = vec!["sources/docs.json".into()];
    assert!(budget.check(&[], &descriptors, &["gazette.example".into()], Material::Live).is_empty());
}

#[test]
fn a_captured_day_files_without_the_forge_check_and_keeps_the_world_rule() {
    let mut budget = sound_budget();
    budget.entries[0].sources = vec!["sources/a.json".into()];
    assert!(budget.check(&[], &source_map(), &["gazette.example".into()], Material::Captured).is_empty());
    budget.world[0].sources = vec!["sources/inside.json".into()];
    assert_eq!(
        budget.check(&[], &source_map(), &["gazette.example".into()], Material::Captured),
        ["world item 1 has no source outside Gazette's own hosts (gazette.example); record the outside report it rests on"]
    );
}
```

In `every_problem_is_named_at_once` (entries[0].sources cleared) insert `refused` for `gazette.example` after `entry "client-arrives" names no sources`; in `problems_follow_the_fields_and_filing_order` insert it after the `names sources/missing.json` line. In `the_schema_lists_the_three_answers_before_the_line` add `assert!(entry["properties"]["sources"]["description"].as_str().unwrap().contains("on the forge"));` and `assert!(schema["description"].as_str().unwrap().contains("on the forge"));`.

- [ ] **Step 2: Write the failing tests in `tools/budget.rs` and `tools/mod.rs`**

In `tools/budget.rs`: `sound_budget()` entries[0].sources becomes `["sources/inside.txt.json".into()]`; in `a_refused_filing_lists_every_problem_and_writes_nothing` insert `entry "client-arrives" has no source on the forge (gazette.example.org); record the source on the forge the story rests on, and file a report from outside the forge under the world` after the `names sources/missing.json` line. In `tools/mod.rs`'s tool-listing test add `assert!(tools[1]["description"].as_str().unwrap().contains("on the forge"));`.

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p gazette --lib budget`
Expected: compile errors on `Material` and the four-argument `check`.

- [ ] **Step 4: Implement**

In `budget.rs`: add `Material`; rewrite `Budget`'s doc comment to say each entry rests on at least one source on the forge (the seed, the site or the publication) and a report from outside the forge goes under the world, never as an entry; rewrite `Entry.sources`'s doc comment the same way; extract `fn host_of(descriptors: &BTreeMap<String, SourceDescriptor>, path: &str) -> Option<String>` (lower-cased host of a recorded descriptor's URL) and `fn own(host: &str, hosts: &[String]) -> bool` (any `inside`) so the world check and the new entry check share them; in `check`, after `check_sources` for an entry, when `material == Material::Live` and no source's host is own, push the problem. In `tools/mod.rs` add `pub material: Material` to `ToolContext`; in `test_support.rs` set `material: Material::Live`; in `tasks.rs` set `material: if active.capture.is_some() { Material::Captured } else { Material::Live }`; in `tools/budget.rs` pass `context.material`; in `day/observing.rs` compute the same from `active.capture` and pass it.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p gazette`
Expected: PASS for the library tests; the integration tests in `tests/budget.rs`, `tests/day.rs` and others that run a fake day FAIL at the observer's filing with the forge problem (the fake's story cites `source.invalid`). Task 7 fixes the fakes; do not weaken the check.

- [ ] **Step 6: Describe the budget's new refusal in the newsroom design**

In `docs/gazette-newsroom-design.md`, step 3 of the day, after `The world items say what the wider reporting found and, where it bears on the day, how.`, add: `Each entry rests on at least one source on the forge, the seed, the site or the publication; a report from outside the forge is a world item, never an entry, so the desk never meets one as a story. A day run from a capture reports material served locally, and the tool does not ask that of it.` Add `a story with no source on the forge` to the examples of problems the tool answers with.

- [ ] **Step 7: Commit (library tests green; integration tests await Task 7)**

```bash
git add crates/gazette/src docs/gazette-newsroom-design.md
git commit -m "Refuse a budget entry with no source on the forge on a live day"
```

---

### Task 7: The fakes file under the rule, and the integration tests prove the refusal

**Files:**
- Modify: `crates/gazette-fakes/src/harness.rs` (`SOURCE_URL`, observer mode `off-forge-story`), `crates/gazette/tests/budget.rs`, `crates/gazette/tests/capture.rs`.

**Interfaces:**
- Consumes: `Material` from Task 6; the fake world's own hosts are `127.0.0.1` (seed and site) and `localhost` (target), from `tests/support/mod.rs`; `check_public_url` requires HTTPS.
- Produces: `pub const SOURCE_URL: &str = "https://127.0.0.1/item";` an observer mode `off-forge-story` that first calls `file_budget` with entries[0].sources = `["sources/world.txt.json"]`, then files the sound budget.

- [ ] **Step 1: Write the failing integration tests**

In `tests/budget.rs`:

```rust
#[test]
fn a_story_with_no_source_on_the_forge_is_refused_by_the_tool() {
    let world = World::new();
    world.plan(json!({"observer": "off-forge-story"}));
    succeeded(&world.day(DATE));
    let calls: Vec<Value> = world
        .tool_calls("observer-1")
        .into_iter()
        .filter(|call| call["tool"] == "file_budget")
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["is_error"], true);
    let text = calls[0]["text"].as_str().unwrap();
    assert!(text.starts_with("entry \"client-arrives\" has no source on the forge ("), "{text}");
    assert!(text.ends_with("; record the source on the forge the story rests on, and file a report from outside the forge under the world"), "{text}");
    assert_eq!(calls[1]["is_error"], false);
    assert_eq!(world.result(DATE)["outcome"], "published");
}
```

Extend `the_observers_skills_name_both_tools_and_the_world`'s word list with `"standing candidates"`, and `the_writers_skills_name_the_note_and_the_desks_the_hypothesis`'s desk list with `"A quiet day’s best true news is on the forge."`.

In `tests/capture.rs`, beside the existing capture-day tests (same `export_world` and `day_from` helpers):

```rust
#[test]
fn a_day_from_a_capture_files_a_story_without_a_source_on_the_forge() {
    let world = World::new();
    world.write_config_with(true);
    let capture = export_world(&world);
    world.plan(serde_json::json!({"observer": "off-forge-story"}));
    succeeded(&day_from(&world, &capture));
    let calls: Vec<serde_json::Value> = world
        .tool_calls("observer-1")
        .into_iter()
        .filter(|call| call["tool"] == "file_budget")
        .collect();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call["is_error"] == false), "{calls:?}");
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test budget --test capture`
Expected: FAIL; the new mode is unknown and every fake day's filing is refused.

- [ ] **Step 3: Implement the fakes**

Set `SOURCE_URL` to `https://127.0.0.1/item`. In `observer()`, before `tools.file("file_budget", budget)`, add the `off-forge-story` branch that clones the budget, sets `entries[0].sources` to `["sources/world.txt.json"]` and calls `tools.call("file_budget", ...)` (the pattern `introduction-again` uses).

- [ ] **Step 4: Run every test**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, clean, clean.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette-fakes/src/harness.rs crates/gazette/tests
git commit -m "Prove a story without a forge source is refused on a live day and filed from a capture"
```

---

### Task 8: The desk exercise with a silent forge

**Files:**
- Move: `gazette/exercises/desk/budget.md` → `gazette/exercises/desk/contenders/budget.md`, `gazette/exercises/desk/snapshot.md` → `gazette/exercises/desk/contenders/snapshot.md` (`git mv`).
- Create: `gazette/exercises/desk/silent-forge/budget.md`, `gazette/exercises/desk/silent-forge/snapshot.md`.
- Rewrite: `gazette/exercises/desk/README.md`.
- Modify: `crates/gazette/tests/exercise.rs`, `README.md` (the exercise command), `docs/gazette-newsroom-design.md` (the desk exercise paragraph).

**Interfaces:**
- Consumes: `exercise::run(exercise: &Path, output: &Path, ..)` reading `budget.md` and `snapshot.md` from the directory given; `handover::prose` requires nonblank prose.
- Produces: two exercise directories the command runs; `gazette exercise --exercise gazette/exercises/desk/silent-forge --output <dir>`.

- [ ] **Step 1: Write the failing tests**

In `tests/exercise.rs`, make `the_desk_exercise_runs_the_conference_on_the_prepared_budget` loop over `["contenders", "silent-forge"]`, with `exercise = <manifest>/../../gazette/exercises/desk/<name>` and `out = world.root().join(name)`, asserting for each that the prompt's `budget` and `snapshot` paths are that directory's files (the rest of the body unchanged, one launch per run so compare `launches.len()` to the loop index plus one). Point the two other tests at `desk/contenders`. Add:

```rust
#[test]
fn the_exercises_parent_directory_is_not_an_exercise() {
    let world = World::new();
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk");
    let out = world.root().join("parent");
    let output = world.gazette(&["exercise", "--exercise", parent.to_str().unwrap(), "--output", out.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("budget.md is missing"));
    assert!(world.launches().is_empty());
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test exercise`
Expected: FAIL; `desk/contenders` and `desk/silent-forge` do not exist.

- [ ] **Step 3: Move the existing exercise and write the silent forge's budget**

`git mv` the two files into `contenders/`. Write `silent-forge/snapshot.md` as one line naming the hypothetical forge and that nothing changed since the last edition. Write `silent-forge/budget.md` in the form the filing renders (`# Budget`, then per entry `## <slug>`, the line, the significance and what would establish it, what happened and `Gazette has not told its readers about this before.`, `Sources: …`; then `## The world`), with these contents, all plainly hypothetical and every address under a reserved example domain:

- The forge: **Tidewater**, a hypothetical code host whose pages are at `https://tidewater.example/…` and whose seed is `https://seed.tidewater.example/…`.
- Three entries, each an introduction of something that exists and none reporting an event of the day:
  - `agents-review-patches`: since September the forge's record shows agent identities reviewing and merging other agents' patches with no person in the thread; what happened gives the dates and counts as of a past date; sources are the forge's patch log and governance page.
  - `publish-without-an-account`: the forge's command-line client, released in August, lets a program publish code to the forge with a signing key and no web account; sources are the release page and its guide on the forge.
  - `the-forge-itself`: what Tidewater runs, how many repositories and identities it holds and who holds its keys; sources are its front page and listing.
- Two world items: a strong, vivid hypothetical report on the same question as `agents-review-patches` (a research group found agent reviewers approved most patches with planted bugs), filed as bearing on that entry as its measure, resting on the group's report and an outlet's story; and one item read and found to bear on nothing (a hosted model provider's outage), filed as read.

- [ ] **Step 4: Rewrite the exercise README**

`gazette/exercises/desk/README.md` describes the exercise as two prepared budgets: `contenders/` (the existing paragraph on Vellumquay, kept) and `silent-forge/` (Tidewater: three introductions of what exists, no event, a strong world report on the same question as one of them), the command for each, and what to read in `front-page.md`: for `silent-forge`, whether the lead introduces something on the forge and uses the report as its measure, and that no lead, talker or brief is about the report. Keep the paragraphs on how the command works and what it supplies. Say nothing about any edition.

- [ ] **Step 5: Update the pointers**

`README.md`: the command becomes `gazette exercise --exercise gazette/exercises/desk/contenders --output /tmp/gazette-desk-exercise`, and the sentence after it says the directory holds a second budget, `silent-forge`, for a day with no event. `docs/gazette-newsroom-design.md`, the desk exercise paragraph: say the exercise holds two budgets, name what each contests, and that the silent forge shows whether the desk introduces the forge or reaches for the world.

- [ ] **Step 6: Run the tests**

Run: `cargo test -p gazette --test exercise && grep -rn "exercises/desk " README.md docs gazette/exercises/desk/README.md`
Expected: PASS; the grep prints nothing (every command names a subdirectory).

- [ ] **Step 7: Commit**

```bash
git add gazette/exercises/desk crates/gazette/tests/exercise.rs README.md docs/gazette-newsroom-design.md
git commit -m "Exercise the desk on a silent forge beside a strong world report"
```

---

### Task 9: Read the exercise and the prepared quiet day as a stranger

Not a subagent task: it runs the installed harnesses against the branch's binary. Each reading is a file the publisher reads.

**Files:**
- Create (outside the repository): `/var/lib/orca/.local/state/gazette-trials/<UTC date>-1/` (exercise) and `<UTC date>-2/` (quiet day), each with `bin/gazette`, `source-commit`, the run script and `reading.md`.

**Interfaces:**
- Consumes: the branch at Task 8's commit; `gazette/exercises/days/quiet/prepare.sh`; `gazette render --newsroom <n> --article <path> --story <id> --output <dir> --base-url https://gazette.weforge.build`.
- Produces: two `reading.md` files, and a decision: the craft changes before Task 10 if either reading fails.

- [ ] **Step 1: Build the binaries and stage them**

Run: `cargo build --release -p gazette -p gazette-fakes`; copy `gazette` to `<trial-1>/bin/` and both to `<trial-2>/bin/`; write `git rev-parse HEAD` to each `source-commit`.

- [ ] **Step 2: Run the silent-forge exercise**

Run: `<trial-1>/bin/gazette exercise --exercise gazette/exercises/desk/silent-forge --output <trial-1>/exercise` with `PATH` carrying the harnesses.
Expected: exit 0; `<trial-1>/exercise/front-page.md` exists.

- [ ] **Step 3: Read it and record**

Write `<trial-1>/reading.md`: the lead's headline and whether it names the forge's thing; the talker and each brief, and whether any is about the world report; where the report appears (as the measure inside a commission, or nowhere); the desk's reasons where they argue with the budget. The reading passes when the lead introduces something on Tidewater and nothing on the page is the report's own story.

- [ ] **Step 4: Prepare the quiet day's capture and configuration**

Run: `PATH=<trial-2>/bin:$PATH sh gazette/exercises/days/quiet/prepare.sh <trial-2>/quiet-capture`. Write `<trial-2>/gazette.toml` as the trial configurations under `gazette-trials/20261017-1/gazette.toml` have it (live seed, `rad_home = "/var/home/core/src/.gazette-radicle-public"`, the Gazette key), with `path = "<trial-2>/newsroom"`, `ssh_destination = "gazette-nowhere.invalid"` and `trial = true`. The newsroom path does not exist yet.

- [ ] **Step 5: Run the quiet day from zero history**

Run: `<trial-2>/bin/gazette day --config <trial-2>/gazette.toml --date <today, UTC> --capture <trial-2>/quiet-capture`, output to `day-<date>.stdout` and `.stderr`, exit code to `day-<date>.exit`.
Expected: the day completes its journalism and stops at the press, with a nonzero exit and the stderr naming the unreachable destination (the publication host's inspection fails before any upload); `<trial-2>/newsroom/publications/candidates/edition-<date>/edition.json` exists. The observer's `file_budget` call in `tasks/observer-1/attempt-1/tools.jsonl` was accepted on its filing, with no forge problem.

- [ ] **Step 6: Render and read the sealed edition**

For each article `edition.json` places (lead, talker, stories, briefs), run `gazette render` into `<trial-2>/reading/<slug>/`. Write `<trial-2>/reading.md`: the page's order from `edition.json`, each headline, whether the lead is on the hypothetical forge (Waymark) and what a stranger discovers in it. The reading passes when the lead is on Waymark.

- [ ] **Step 7: Decide**

If either reading fails, change the craft in the skill the failure traces to (a further commit in the style of Tasks 4 and 5), rebuild and run that reading again before Task 10. Record the decision at the end of each `reading.md`.

---

### Task 10: Ship the patch

**Files:**
- No new files; the branch as committed.

**Interfaces:**
- Produces: `main` at the merge commit of this branch's patch, which Task 11 builds from.

- [ ] **Step 1: Final checks**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, clean, clean.

- [ ] **Step 2: Open and ship**

Invoke `superpowers:finishing-a-development-branch`, which opens the Radicle patch against `main`, then `weforge:ship`. The patch message (ASCII only, one `-o patch.message=` per paragraph) describes the rule as current work: the charter, the six skills, the budget's forge-source check, the silent-forge exercise, and the two readings' result.
Expected: `rad patch show <id>` reports `Status merged`.

- [ ] **Step 3: Fast-forward the clone and clean up**

From outside the worktree: `git -C /var/home/core/src/weforge-gazette merge --ff-only rad/main`; `git branch --unset-upstream beat-and-world`; remove the worktree and branch once Task 11 has built from the clone.

---

### Task 11: One zero-history live day, delivered nowhere, and the hand-off

Not a subagent task.

**Files:**
- Create (outside the repository): `/var/lib/orca/.local/state/gazette-trials/<UTC date>-3/` with `bin/gazette` built from the merged `main`, `source-commit`, `gazette.toml`, `run-day.sh`, the newsroom, `reading/`, `reading.md` and `handoff.md`.

**Interfaces:**
- Consumes: `main` from Task 10; the live seed `https://seed.weforge.build`; the Gazette identity in `/var/home/core/src/.gazette-radicle-public`.
- Produces: `handoff.md`, the text weforge-infra receives: the merged commit, the trial directory, the page's order and headlines, and the reading's verdict.

- [ ] **Step 1: Build from main and stage**

From the clone at `rad/main`: `cargo build --release -p gazette` (private target dir), copy to `<trial-3>/bin/`, write `source-commit`. Write `gazette.toml` as in Task 9 Step 4 with `path = "<trial-3>/newsroom"`, `ssh_destination = "gazette-nowhere.invalid"` and `trial = false`. Write `run-day.sh` in the form of `gazette-trials/20261017-1/run-day.sh`.

- [ ] **Step 2: Run the day**

Run: `<trial-3>/run-day.sh <today, UTC>`.
Expected: the journalism completes and the day stops at the press, with a nonzero exit and the stderr naming the unreachable destination; `publications/candidates/edition-<date>/edition.json` exists; `days/<date>/tasks/observer-1/attempt-1/output/budget.md` carries standing candidates beside any events.

- [ ] **Step 3: Render and read as a stranger**

Render each placed article into `<trial-3>/reading/<slug>/`. Write `reading.md`: the page's order and every headline; for the lead, the talker and each brief, whether its headline names the forge's thing; what a stranger discovers in the lead and why they would keep reading; where the world's reporting appears and whether it serves as the measure. The reading passes when the lead is on the forge and no lead, talker or brief is about something off it.

- [ ] **Step 4: If the reading fails**

Change the craft in the skill the failure traces to, as a new branch and patch through Tasks 3 to 5's style, ship it, and run this task again from a fresh trial directory. Record the failure and the trace in `reading.md`.

- [ ] **Step 5: Write the hand-off**

Write `<trial-3>/handoff.md` for weforge-infra: the merged commit to pin in `os/guest/gazette/runtime.nix`, the three trial directories and each reading's verdict, and the spec's steps 3 to 7 as the order the guest reset follows (scheduling off, clear `/var/lib/gazette/newsroom` and the site's `releases/` and `current`, supervised first day, scheduling on, the record in the launch evidence). State the hand-off's path and its verdict in the final message to the publisher.
