# A Newspaper Made by Skilled Roles Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Gazette publishes a dated daily edition with a lead, a talker, briefs and a snapshot, made by six skill-equipped roles whose day a fixed clock runs, collects, carries, renders and publishes.

**Architecture:** The rule engine, its facts and `gazette decide` go; a clock in code derives the next shift from the outcomes the record holds and resumes from them. Each shift is a role launched through the existing hand-over machinery (`run_task`: saved inputs, one repair, crash recovery) with a prompt assembled from the charter, the reader page, the role's skills at the craft repository's `HEAD`, yesterday's memo and concrete paths. The collector captures the seed, WeForge's statistics and site, and can import a retained capture for a trial day. The press builds one edition release from a sealed edition candidate and publishes it through the existing intent, conditional activation and HTTPS readback.

**Tech Stack:** Rust 2024 workspace (`crates/gazette`, `crates/agent-launch`, `crates/gazette-fakes`), `maud`, `clap`, `serde`/`serde_json`, `time`, Git via the `git` binary, integration tests through `tests/support::World` with fake `codex`/`claude`/`rad`/`ssh` and in-process fake seed, site and publication target.

**Spec:** `docs/superpowers/specs/2026-10-14-newspaper-day-design.md`

**Design references (read for this plan):**
- Vlad Khononov, *Learning Domain-Driven Design* (978-1-098-10013-1, `learningdomain-drivendesign.epub`, sha256 `acad9f41…`), `OEBPS/ch09.html#saga-id000122` §Saga and `#process_manager-id000115` §Process Manager, both read in full. A process manager "maintains the state of the sequence and determines the next processing steps" and must be instantiated explicitly; "if a saga contains if-else statements to choose the correct course of action, it is probably a process manager"; separating the recording of state from the execution of commands "ensures that the commands will be executed reliably, even if the process fails at any stage". The clock in Task 6 is that process manager: the record is the state, `next()` the determination, each processor the command.
- Sam Newman, *Building Microservices*, 2nd ed. (9781492034025, `buildingmicroservices2ndedition.epub`, sha256 `b5de62e5…`), `OEBPS/ch06.html#ch05-sagas` §Sagas through §Implementing Sagas (read in full) and `OEBPS/ch12.html#idm45699526182976` §Idempotency (read in full). Forward recovery means "pick up from the point where the failure occurred and keep processing", which "implies that our system is persisting enough information to allow this retry"; a saga handles business failures, not technical ones; an operation becomes idempotent when it carries the identity of the thing it is for. The press's release id and action id are that identity, and the day only ever fails forward.
- Neal Ford, Mark Richards, Pramod Sadalage and Zhamak Dehghani, *Software Architecture: The Hard Parts* (9781492086895, `softwarearchitecture_thehardparts.epub`, sha256 `d6c2b426…`), `OEBPS/ch12.html#sec-state-machines` §Saga State Machines, read in full. A state table of initiating state, transition state and action, with an explicit error state ("NO_SURVEY": the work is done but the last message was not sent) that the system keeps retrying. "Published but not recorded" is that state for the press, and `Done` is the table.

## Global Constraints

- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass from the repository root after every task. Tasks 4 and 5 add beside the old types so the old day keeps running until Task 6 replaces it in one commit. Build with `CARGO_TARGET_DIR=/tmp/cargo-target-gazette` (the worktree disk fails cargo with SIGBUS/ENOSPC; that directory already holds a warm build).
- Everything in the repository is public copy that describes the current work; no authored text refers to the trial, cycle, page or date that prompted it.
- Charter, reader page, skill, shape and exercise text is journalism: the questions of the tradition, how to do it, what to file, one worked example, never a checklist. Examples are from the spec's reference list or plainly hypothetical software situations outside Gazette's undertaking. Where this plan's executor delegates that text, it goes to the `advanced` (astra) tier.
- The charter stays fixed and outside every role's authority; the reader page and skills are the newsroom's, in its craft repository.
- Every role invocation receives, in this order and nothing else: `# Charter`, `# The reader`, `# Skills` (the role's skills in full, shift first), `# Yesterday's memo`, `# Concrete paths` (the shift's files, the output directory, what to write and, for the makeup, the returns and the article, the shape the runtime parses). The three shapes are the whole of `gazette/handover/`.
- Code checks that a file exists and parses; it never judges a word of journalism.
- Agents reach providers only through the installed `claude` and `codex` harnesses, launched through the agent gate as now.
- The public site keeps its contract: every delivered story address stays permanent, `feed.json` keeps `title`, `standfirst`, `url` and `published` and only adds fields, and every release carries every earlier page forward.
- Interview transcripts are notes, never sources; the `.gazette-interview` marker refusal stays.

## Review Focus

1. A day started with `--capture` against a configuration whose `publication.trial` is false must be refused before anything is written; pinned in Task 10.
2. A crash after the target activated the edition but before `press` was recorded: the rerun must recognise the published release, read it back and record the edition without a second activation; pinned in Task 7.
3. A reader's editor that revises a skill in a role directory that is not a role, or files a correction for a story not in coverage: refused with the one repair, nothing committed, the edition stands; pinned in Task 8.
4. A finish whose `makeup.json` places one story twice, omits a written story, or names a lead that was never written, and a second finish that returns work: each refused with the one repair; pinned in Task 6.
5. A second edition whose new story page would overwrite a different page carried forward, and a correction that replaces its own story page while every other page stays byte-identical; pinned in Task 5.

---

### Task 1: The charter and the reader page

**Files:**
- Modify: `gazette/charter.md`
- Create: `gazette/reader.md`
- Modify: `crates/gazette/src/doctrine.rs` (add `READER`; extend the doctrine test)

**Interfaces:**
- Produces: `doctrine::READER: &str` (= `include_str!("../../../gazette/reader.md")`).

- [ ] **Step 1: Change the charter in its four places**

In `gazette/charter.md`: replace the two paragraphs beginning "Choose the biggest true happening first" and "A newspaper is an act of selection" with the spec's two quoted paragraphs, verbatim. Keep the newsrack passage, "The paper reports what happens in the world; it does not make happenings to report" and the events/consequences/details/verbs sentence. Add a section `## The edition` stating that Gazette publishes an edition every day whose front page carries the lead, the talker, the briefs and the snapshot. Add a short `## The reader` section stating, with the record (Seelye, CJR 1983: "USA Today would be the result of how editors interpreted what readers told researchers they wanted"), that the paper gives readers what they want to know, and that every role reads the reader page before it judges anything. In `## The floor`, keep "Invent nothing", fairness, disclosure and correction, and add the sources sentence: identify them on the sources page; attribute in the sentence a claim, an allegation or a theory, and whoever recorded, released, wrote or reported a thing when the reader needs to know; trust the reader with the rest. Keep "When rigour and interest pull apart, lean toward interest."

- [ ] **Step 2: Write the reader page**

`gazette/reader.md` is one page in the charter's voice, titled `# The reader`, built from the spec's "The reader" section: who the reader is (an interested, intelligent stranger who may never have heard of WeForge, knows software and the people who make it, gives the paper a few minutes at a newsrack); what they want to learn (what is new on WeForge today; what they or someone they know can now do that they could not before; what is being built and by whom; what went wrong and what it cost; what is coming); what they do with the paper (tell someone about it); what they do not need (the newsroom's working, the record's hashes, the paper's doubts about itself); the desk's test (which of these will more readers want to know about?); and that this page is the newsroom's standing finding about its reader, revised by the reader's editor only on evidence about readers.

- [ ] **Step 3: Compile the reader page and check the doctrine test**

Add `pub const READER: &str = include_str!("../../../gazette/reader.md");` and `assert_eq!(READER, source("reader.md"));` in `the_binary_carries_the_doctrine_unchanged`.

Run: `cargo test -p gazette doctrine`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add gazette/charter.md gazette/reader.md crates/gazette/src/doctrine.rs
git commit -m "Choose the news first and name the reader every role writes for"
```

---

### Task 2: The founding skills of six roles

**Files:**
- Create: `gazette/skills/observer/{shift,walk-the-beat,read-the-numbers,interview,file-the-budget,keep-the-notebook}/SKILL.md`
- Create: `gazette/skills/desk/{shift,news-conference,write-the-front-page,assign,finish,make-up}/SKILL.md`
- Create: `gazette/skills/reporter/{shift,establish-the-story,interview,give-the-desk-the-news}/SKILL.md`
- Create: `gazette/skills/writer/{shift,write-tight,use-the-page,write-a-brief}/SKILL.md`
- Create: `gazette/skills/standards/{shift,check-the-facts}/SKILL.md`
- Create: `gazette/skills/readers-editor/{shift,read-as-the-reader,write-the-memo,revise-a-skill}/SKILL.md`
- Modify: `crates/gazette/src/doctrine.rs` (one test). The old `gazette/skills/interview/SKILL.md` and `gazette/craft/*.md` stay until Task 6 removes them with the code that reads them.

**Interfaces:**
- Each `SKILL.md`: `# <Title>` line, one-line description, then the questions from the tradition, how to do it, what to keep and where to file it, one worked example. Shift skills say what the role reads, does and files, in order, naming the files exactly as Task 6's filings name them (observer: `budget.md`, `snapshot.md`, `notebook.md`, `sources/`; desk conference: `front-page.md` with `## Front page`, `assignments/<slug>.md`, `budget-stories/<slug>.md`, `briefs/<slug>.md`; reporter: `reporting.md`, `sources/`; writer: `article.json` or `briefs/<slug>/article.json`; standards: `findings.md`; desk finish: `finish.md`, `articles/<slug>/article.json` for what it changes, then `makeup.json` or `returns.json`; reader's editor: `memo.md`, optional `reader.md`, `skills/<role>/<name>/SKILL.md`, `corrections/<story-id>.md`).
- The observer's and the reporter's `interview` skills carry the same text as today's interview skill, with the shift's file names.

- [ ] **Step 1: Write the six sets from the spec's "The roles and their skills"**

One file per bullet in the spec, with the worked examples the spec names (the mapping project's release page; USA Today's budget as ticket of admission; Woodhull on Princess Grace and Gemayel, Neuharth polling a hotel bar, Martin and the Washington Monument; "Miracle: 327 survive, 55 die"; "Death Rate Drops" to "We're Living Longer"; the writing guide on Love Canal and Phyllis Schlafly; Neuharth reading every edition for hours and the peach memos; "Too much prose, not enough facts"). The lengths live in the writer's `write-tight` (a lead or talker as long as its news and rarely past six hundred words; a brief is a paragraph). The desk's `finish` names the returns it may make (a story back to the reporter or writer with a sharper question, a changed assignment, a new story or brief from the budget, a move between places) and that a story not ready to run returns to tomorrow's budget. The reader's editor's `read-as-the-reader` records the first impression with nothing else open, then opens the budget, the reporting and the beat for what was missed or buried; `revise-a-skill` says the reader page changes only on evidence about readers. `file-the-budget` says each entry's sources are retained as the reporter retains sources, so a story written from the budget carries them. Standards' `check-the-facts` names the snapshot line and corrected pages in its remit and says a headline that claims more than the reporting establishes, or less, is material. Each role's set reads in one sitting.

- [ ] **Step 2: Write the test that reads the sets from disk**

In `doctrine.rs` tests, `every_founding_skill_opens_with_a_title_and_a_description`: walks `gazette/skills/<role>/<name>/SKILL.md` for the six role directories named above, asserts each role has a `shift`, each file's first line starts with `# ` and `skill_description` of its text is nonblank and is not the title.

- [ ] **Step 3: Run it**

Run: `cargo test -p gazette doctrine`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add gazette/skills crates/gazette/src/doctrine.rs
git commit -m "Give each role the skills of its job"
```

---

### Task 3: The collector and the capture

**Files:**
- Modify: `crates/gazette/src/config.rs` (`site_url`, `trial`), `config/gazette.example.toml`
- Modify: `crates/gazette/src/observe/mod.rs` (tags), `crates/gazette/src/observe/compare.rs` (new tags)
- Create: `crates/gazette/src/collect.rs` (statistics, site, changes, capture export and import)
- Modify: `crates/gazette/src/ids.rs` (`EditionDate`), `crates/gazette/src/cli.rs` (`gazette capture`), `crates/gazette/src/lib.rs`
- Modify: `crates/gazette-fakes/src/seed.rs` (tags), Create: `crates/gazette-fakes/src/site.rs`, Modify: `crates/gazette-fakes/src/lib.rs`, `crates/gazette/tests/support/mod.rs`
- Test: `crates/gazette/tests/configuration.rs`, `crates/gazette/tests/observation.rs`, Create: `crates/gazette/tests/capture.rs`

**Interfaces:**
- Produces: `Config { seed_url, node_id, site_url: String, rad_home, public_key, alias, newsroom, public_base_url, ssh_destination, trial: bool }`; `[seed] site_url` is an HTTP or HTTPS URL without trailing slash; `[publication] trial` defaults to `false`.
- `ids::EditionDate(time::Date)`: serde and `Display` as `YYYY-MM-DD`, `FromStr` refusing anything else, `date() -> Date`, `Ord`, `Clone`, `Copy`.
- `observe::Retrieval.tags: BTreeMap<String, String>` (`#[serde(default)]`, from `git for-each-ref refs/tags`); `compare::RepositoryChange.new_tags: Vec<String>` (`#[serde(default)]`).
- `collect::Statistics { generated_at: String, identities: u64, repositories: u64, issues: u64, commits: u64, patches: u64, releases: u64 }`; `collect::Statistics::parse(bytes: &[u8]) -> Result<Self, String>` (the site's `{"version":1,"generatedAt":...,"stats":{...}}`); `collect::SERIES: &str = "statistics.jsonl"`; `collect::append_statistics(store: &Store, date: &EditionDate, statistics: &Statistics) -> Result<()>` (a line `{"date","generated_at","identities",...}`; a line for `date` already present is kept); `collect::previous_statistics(store: &Store, date: &EditionDate) -> Result<Option<(EditionDate, Statistics)>>` (the latest line dated before `date`).
- `collect::SiteCapture { base_url: String, captured_at: OffsetDateTime (rfc3339), statistics: Option<Statistics>, pages: Vec<SitePage { url: String, status: u16, file: Ref }>, problems: Vec<String> }`; `collect::capture_site(client, site_url: &str, store, day_dir: &Ref) -> Result<Ref>` writes `<day_dir>/site/site.json`, `<day_dir>/site/stats.json` when fetched, `<day_dir>/site/pages/<path>` for `/` (as `index.html`) and each same-origin `href` found on `/` (at most 50; `/x/` as `x/index.html`, `/x.html` as `x.html`); an unreachable site is a problem in `problems`, never an error.
- `collect::Changes { comparison: observe::compare::Comparison, commits: BTreeMap<String, BTreeMap<String, Vec<Commit { sha: String, subject: String, authored_at: String }>>>, statistics: Option<StatisticsChange { previous: Option<(EditionDate, Statistics)>, current: Statistics }> }`; `collect::changes(store, baseline: &Ref, statistics: Option<&Statistics>, date: &EditionDate) -> Result<Changes>` (commits from `git log --format=%H%x00%s%x00%aI <previous>..<current>` in the mirror for a changed head, at most 200; `-n 50` for a newly or initially observed head).
- `collect::export(store: &Store, baseline: &Ref, site: Option<&Ref>, output: &Path) -> Result<()>`: writes `<output>/baseline.json` (the `Baseline`), `<output>/evidence/<sha256>` for every response, `<output>/sources/<rid>/` (a copy of each mirror, refusing symlinks), and `<output>/site/` (the site capture's files, with `site.json`'s `file` values relative to `site/`) when given.
- `collect::import(dir: &Path, store: &Store, day_dir: &Ref) -> Result<Imported { baseline: Ref, site: Option<Ref> }>`: validates `baseline.json` (`read_baseline`'s checks against the directory's evidence), writes `baselines/<id>.json` and each `evidence/<sha256>` with `write_once`, replaces `sources/<rid>` with the directory's copies, copies `site/` to `<day_dir>/site/`.
- `gazette capture --seed-url U --node-id N --site-url S --output DIR` (captures into a temporary store, then exports) and `gazette capture --newsroom P --baseline <id> --output DIR` (exports from any store laid out like a newsroom; no marker check); `cli::Command::Capture { seed_url: Option<String>, node_id: Option<String>, site_url: Option<String>, newsroom: Option<PathBuf>, baseline: Option<String>, output: PathBuf }`, refusing a mix of the two modes.
- Fakes: `gazette_fakes::seed::Seed::tag(&self, rid: &str, name: &str)` (creates the tag in the bare repository and refreshes server info); `gazette_fakes::site::Site::start() -> Site`, `Site::url()`, `Site::set_statistics(&self, value: serde_json::Value)`, `Site::set_page(&self, path: &str, html: &str)` (serves `/stats.json`, `/` and set pages over plain HTTP); `World.site: Site`, `config_text()` gains `site_url` and `trial = false`; `World::write_config_with(&self, trial: bool)`.

- [ ] **Step 1: Write the failing tests**

`tests/configuration.rs`: `the_site_url_and_trial_flag_are_read` (parses `site_url = "https://weforge.example.invalid/"` to `https://weforge.example.invalid`; `trial` absent is false; `trial = true` parses; `site_url` missing is refused naming `site_url`).

`tests/observation.rs`: extend `a_usable_baseline_mirrors_each_repository_and_dates_its_heads` to tag the fixture `v1` and assert `retrieval.tags["refs/tags/v1"]` is the head; add `a_comparison_lists_tags_new_since_the_earlier_baseline`.

`tests/capture.rs`:

```rust
#[test]
fn the_collector_keeps_statistics_pages_and_changes_for_the_day() {
    // World with one published repository; site stats {identities:3,repositories:3,issues:25,commits:2764,patches:54,releases:0}, generatedAt "2026-10-14T23:56:54Z"; index.html linking /about/
    // capture_site → site.json lists "/" and "/about/" with status 200, statistics parsed; stats.json bytes equal the served bytes
    // append_statistics for 2026-10-15 then again with other numbers keeps the first line; previous_statistics for 2026-10-16 returns the 2026-10-15 line
    // changes(): commits for the moved head list the fixture's second commit subject "Continue the fixture"; statistics.previous is None on the first day
}

#[test]
fn a_capture_exports_from_a_newsroom_and_imports_into_another() {
    // observe::capture into store A, export to DIR, import into store B: baselines/<id>.json identical bytes, every evidence file present, sources/<rid> is a bare repository whose HEAD matches, read_baseline(B) succeeds; importing again is a no-op (write_once); a DIR whose baseline.json cites evidence with changed bytes is refused naming the evidence
}

#[test]
fn gazette_capture_writes_a_capture_directory_from_a_seed_or_a_newsroom() {
    // world.gazette(["capture","--seed-url",seed,"--node-id",NODE_ID,"--site-url",site,"--output",dir]) succeeds; dir/baseline.json, dir/site/stats.json, dir/sources/<RID> exist
    // after founding a newsroom with one observation, ["capture","--newsroom",newsroom,"--baseline",id,"--output",dir2] succeeds and dir2/baseline.json equals the newsroom's baselines/<id>.json; mixing --seed-url with --newsroom exits 2
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test capture --test configuration --test observation`
Expected: FAIL (no `site_url`, no `collect` module, no `capture` command).

- [ ] **Step 3: Implement**

`config.rs`: `site_url` parsed like `seed_url`; `trial: Option<bool>` in `RawPublication`. `observe::retrieve` lists tags beside heads. `collect.rs` as the interfaces state; `capture_site` uses `http::get` and extracts `href="..."` values with a plain scan (no HTML parser). Fakes `site.rs` reuses `http::Server`.

- [ ] **Step 4: Run the tests**

Run: `cargo test`
Expected: PASS (the old day still runs; it reads none of the new fields).

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src config crates/gazette-fakes/src crates/gazette/tests
git commit -m "Collect the seed, the statistics and the site, and keep a capture that a day can start from"
```

---

### Task 4: The three shapes and the day's names

**Files:**
- Create: `gazette/handover/makeup.md`, `gazette/handover/returns.md`, `gazette/handover/article.md`
- Move: `gazette/handover/interview.md` to `gazette/interview.md` (the other notes stay until Task 6)
- Modify: `crates/gazette/src/handover.rs` (add `Makeup`, `Returns`, `Return`, `Shift`), `crates/gazette/src/ids.rs` (`Slug`, `StoryId::of`), `crates/gazette/src/doctrine.rs` (`Shape`, `shape()`, `INTERVIEW_BRIEF` path)
- Test: unit tests in `handover.rs` and `ids.rs`

**Interfaces:**
- `ids::Slug(String)`: `Slug::new(value: &str) -> Result<Slug, String>` accepts `^[a-z0-9][a-z0-9-]{0,63}$` and refuses `briefs` (reserved); serde `try_from`/`into` String; `Display`, `Ord`, `Clone`. `StoryId::of(date: &EditionDate, slug: &Slug) -> StoryId` (`<date>-<slug>`).
- `handover::Makeup { lead: Slug, talker: Option<Slug>, stories: Vec<Slug>, briefs: Vec<Slug>, held: Vec<Slug> }` (`deny_unknown_fields`); `Makeup::parse(bytes, stories: &[Slug], briefs: &[Slug]) -> Result<Makeup, String>`: every slug in `stories` appears exactly once among `lead`, `talker`, `stories`, `held`; every slug in `briefs` appears exactly once among `briefs`, `held`; nothing else appears; errors name the slug and the fault (`makeup.json places "x" twice`, `makeup.json leaves "x" unplaced`, `makeup.json names "x", which is not a story of the day`).
- `handover::Shift` enum `Report | Write` (`rename_all = "lowercase"`); `handover::Return { shift: Shift, story: String }` (`story` is a `Slug` or the word `briefs`); `handover::Returns { returns: Vec<Return> }`; `Returns::parse(bytes, assignments: &[Slug], stories: &[Slug], briefs_exist: bool) -> Result<Returns, String>`: nonempty; a `report` return names a slug in `assignments`; a `write` return names a slug in `stories`, or `briefs` when `briefs_exist`; no duplicate `(shift, story)`. (New assignments and budget stories the finish adds are appended to those slices by the caller before parsing.)
- `doctrine::Shape { Makeup, Returns, Article }`, `doctrine::shape(Shape) -> &'static str`; `doctrine::INTERVIEW_BRIEF` from `gazette/interview.md`.
- The shape texts: `makeup.md` shows `{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[]}`, the placement rule above in prose, and that the snapshot and corrections take their standing places; `returns.md` shows `{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"briefs"}]}`, says a `report` return names an assignment (one the conference made or a new `assignments/<slug>.md` beside the file), a `write` return names a story, a new `budget-stories/<slug>.md`, or `briefs`, that the file goes only in the first finish and that `finish.md` carries the sharper question; `article.md` carries the four-field example and element rules now in `writer.md`, the citation and figure rules, and the render command sentence.

- [ ] **Step 1: Write the failing unit tests**

`handover.rs`: `a_makeup_places_every_story_and_brief_once` (the example parses; refusals for a story placed twice, a written story left unplaced, a lead that is not a story, a brief under `stories`, an unknown field, a `lead` of `briefs`); `returns_name_assignments_stories_or_the_briefs` (the example parses with `client-arrives` an assignment and briefs existing; refusals: empty, a `report` on a budget story, a `write` on an unknown slug, `briefs` when none exist, a duplicate, `"shift":"check"`). `ids.rs`: `slugs_are_lowercase_words_and_briefs_is_reserved`; `a_story_id_is_the_date_and_the_slug`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --lib handover ids`
Expected: FAIL.

- [ ] **Step 3: Implement and write the three shape notes**

- [ ] **Step 4: Run the tests**

Run: `cargo test`
Expected: PASS (the doctrine test now also compares `shape(…)` with the three files and `INTERVIEW_BRIEF` with `gazette/interview.md`).

- [ ] **Step 5: Commit**

```bash
git add gazette/handover gazette/interview.md crates/gazette/src/handover.rs crates/gazette/src/ids.rs crates/gazette/src/doctrine.rs
git commit -m "Parse the makeup, the returns and the article"
```

---

### Task 5: The edition candidate, its pages and its release

**Files:**
- Modify: `crates/gazette/src/publish/candidate.rs` (add `Edition` beside `Candidate`), `crates/gazette/src/publish/release.rs` (`build_edition`; `Manifest.edition`; feed additions), `crates/gazette/src/publish/mod.rs` (`Public.edition_url`, `record_edition_coverage`), `gazette/site.css`
- Create: `crates/gazette/src/render/edition.rs` (move `render.rs` to `render/mod.rs`)
- Test: `crates/gazette/src/render/edition.rs` (unit), `crates/gazette/tests/delivery_lib.rs` (additions; the article-candidate cases stay until Task 6 removes them)

**Interfaces:**
- `candidate::Placed { slug: Slug, story: StoryId, article: Ref, article_sha256: String, sources: Vec<Ref> }`; `candidate::Corrected { notice_id: String, story: StoryId, article: Ref, article_sha256: String, sources: Vec<Ref>, notice: String }`; `candidate::Snapshot { line: String, current: collect::Statistics, previous: Option<(EditionDate, collect::Statistics)> }`; `candidate::Edition { date: EditionDate, lead: Placed, talker: Option<Placed>, stories: Vec<Placed>, briefs: Vec<Placed>, snapshot: Option<Snapshot>, corrections: Vec<Corrected> }` (all `deny_unknown_fields`).
- `candidate::record_edition(store, edition: &Edition, articles: &BTreeMap<Slug, Vec<u8>>, corrected: &BTreeMap<String, Vec<u8>>) -> Result<Ref>`: writes `publications/candidates/edition-<date>/articles/<slug>.json`, `.../corrections/<notice>.json` (canonical JSON of the parsed article, `write_once`) and `.../edition.json`, returning the latter; the `Placed`/`Corrected` refs and hashes are those files'. `candidate::load_edition(store, selection) -> Result<(Edition, String)>` checks every article's sha256 and every source's presence; `candidate::sealed_edition(store, selection) -> Result<Sealed>`; `candidate::verify_edition(store, &Sealed) -> Result<Edition>`.
- `render::edition::render_edition(store, edition: &Edition, articles: &BTreeMap<Slug, Article>, corrected: &BTreeMap<String, Article>, base_url: &str, earlier_editions: &[EditionDate]) -> Result<Rendered, String>` where `Rendered.files` holds: `index.html` and `editions/<date>/index.html` (identical bytes: the front page), `editions/index.html` (dates newest first, each linking `/editions/<date>/`), `stories/<story>/index.html` and `stories/<story>/sources/index.html` for the lead, talker, stories and every corrected story (the corrected page with its `aside.correction`), figures, the stylesheet. The front page: `header` with "Gazette" and the long date; `article.lead` (h1 linking `/stories/<story>/`, standfirst, byline with date, body in full, disclosure); `article.talker` likewise with h2; `section.stories` (h2 "Also today": each h3 link + standfirst); `section.briefs` (h2 "In brief": each h3 headline, body paragraphs, one `p.disclosure` per brief); `section.snapshot` (h2 "WeForge by the numbers", a table with rows identities, repositories, issues, patches, commits, releases and columns Today / Change since <previous date> (signed, or "—" without a previous), the observer's line as a paragraph, `p.source-line` "Source: WeForge's published statistics, <generated_at>") only when `edition.snapshot` is `Some`; `section.corrections` (h2 "Corrections": each notice text with a link to its story) only when nonempty; `footer` "Published by Gazette." Briefs get no story page. Every text escapes by construction.
- `release::Manifest.edition: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`); for an edition release `Manifest.article` is the lead's page path. `release::FeedEntry` gains `edition: Option<String>` and `place: Option<String>` (`lead`, `talker`, `story`), both serde default; `release::Feed` gains `editions: Vec<FeedEdition { date: String, url: String }>` (serde default, newest first). `release::EditionBuild { store, edition: &Edition, selection_sha256, previous: Option<&Release>, base_url }` and `release::build_edition(&EditionBuild) -> Result<Release>`: carries every previous file forward except `index.html`, `feed.json`, `release.json`, `editions/index.html`; a story page may replace a carried page only for a corrected story, else the existing refusal; `published` for a story entry is `edition.date`; a corrected story keeps its first `published`; `earlier_editions` come from the previous feed's `editions`.
- `readback` is unchanged: it compares source links on the page derived from `manifest.article`, which is the lead's.
- `publish::Public.edition_url: Option<String>` (`<base>/editions/<date>/`, serde default); `publish::record_edition_coverage(store, selection, receipted)` records a `Version` for the lead, talker, each story (kind `Article`) and each correction (kind `Correction`), each with its `article` ref and `sources`, all under the one receipt.
- `site.css`: rules for `article.lead h1`, `article.talker`, `section.briefs h3`, `.snapshot table`, `section.corrections`.

- [ ] **Step 1: Write the failing tests**

Unit, `render/edition.rs`:

```rust
#[test]
fn the_front_page_carries_lead_talker_briefs_and_snapshot_in_order() {
    // store with two held sources and a pixel; edition 2026-10-15 with lead "client-arrives", talker "registration-delay", one brief "cache-rules", snapshot current/previous numbers and line "Three repositories, no releases yet."
    // files keys (sorted) == ["editions/2026-10-15/index.html","editions/index.html","evidence/assets/pixel.png", stylesheet, "index.html", "stories/2026-10-15-client-arrives/index.html", "stories/2026-10-15-client-arrives/sources/index.html", "stories/2026-10-15-registration-delay/index.html", "stories/2026-10-15-registration-delay/sources/index.html"]
    // files["index.html"] == files["editions/2026-10-15/index.html"]
    // order of "<article class=\"lead\">", "<article class=\"talker\">", "In brief", "WeForge by the numbers", "Published by Gazette." in the page
    // the snapshot row for commits reads 2764 and +12 given previous 2752; the source line names the generated_at
    // the brief's headline appears and no stories/2026-10-15-cache-rules page exists
}

#[test]
fn an_edition_without_statistics_or_corrections_omits_those_places() { /* no "WeForge by the numbers", no "Corrections" */ }

#[test]
fn a_corrected_story_page_carries_its_notice_and_the_front_page_links_it() { /* aside.correction on stories/<old>/index.html; section.corrections links /stories/<old>/ */ }
```

`tests/delivery_lib.rs` additions (a helper `edition_for(store, date, lead, talker, briefs)` seals an edition from fixture articles): `an_edition_release_is_deterministic`, `a_later_edition_carries_earlier_pages_and_lists_editions_newest_first` (previous story pages byte-identical; `feed.stories` entries carry `edition` and `place`; `feed.editions[0].date` is the later date), `a_correction_in_an_edition_keeps_the_first_date_and_replaces_only_its_page`, `a_new_story_page_that_would_overwrite_a_carried_page_is_refused`, `an_edition_delivery_reaches_an_empty_target_and_is_read_back` (receipt carries `edition_url`), `edition_coverage_records_every_story_under_one_receipt`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --lib edition` and `cargo test -p gazette --test delivery_lib`
Expected: FAIL.

- [ ] **Step 3: Implement**

`render/mod.rs` keeps `render` for one story page (signature unchanged) and gains `pub mod edition`. `publish::deliver`'s `prepare` chooses `build_edition` when the selection parses as an `Edition` (`edition.json` file name) and `build` otherwise, until Task 6 removes the article candidate.

- [ ] **Step 4: Run the tests**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/publish crates/gazette/src/render crates/gazette/src/render.rs gazette/site.css crates/gazette/tests/delivery_lib.rs
git commit -m "Seal, render and release a dated edition with a lead, a talker, briefs and a snapshot"
```

---

### Task 6: Six roles, the clock and the day's shifts

This task replaces the old day in one commit: the roles, the craft repository, the prompt, the record, the clock, every shift, the press and the memo. It is one unit because the old processors, the rule engine and the old tests share the types it removes.

**Files:**
- Modify: `crates/gazette/src/roles.rs` (six roles; `TaskKind` removed; `Round` kept), `gazette/agents.toml`, `crates/gazette/src/bindings.rs`, `crates/gazette/src/craft.rs`, `crates/gazette/src/tasks.rs`, `crates/gazette/src/doctrine.rs` (`SKILLS` by role; `craft()`, `handover()`, `REPAIR` removed), `crates/gazette/src/interview.rs`, `crates/gazette/src/exercise.rs` (compiles; rewritten in Task 9)
- Modify: `crates/gazette/src/record.rs`, `crates/gazette/src/newsroom.rs` (`FORMAT = "gazette-newsroom/2"`, `LAYOUT`), `crates/gazette/src/cli.rs` (`day`, `abandon`, `inspect`; `decide` and `cycle` removed), `crates/gazette/src/corrections.rs` (`PendingCorrection.date`), `crates/gazette/src/publish/{candidate.rs,release.rs,mod.rs}` (the article candidate and `build` removed; `deliver` over editions only)
- Rewrite: `crates/gazette/src/day/mod.rs`, `crates/gazette/src/day/work.rs`, `crates/gazette/src/day/abandon.rs`, `crates/gazette/src/day/observing.rs`, `crates/gazette/src/day/reporting.rs`, `crates/gazette/src/day/writing.rs`, `crates/gazette/src/day/standards.rs`, `crates/gazette/src/day/finishing.rs`, `crates/gazette/src/day/corrections.rs`
- Create: `crates/gazette/src/day/clock.rs`, `crates/gazette/src/day/collecting.rs`, `crates/gazette/src/day/conference.rs`, `crates/gazette/src/day/press.rs`, `crates/gazette/src/day/memo.rs`
- Delete: `crates/gazette/src/day/{rules.rs,facts.rs,decide.rs,delivering.rs,meeting.rs,pitching.rs,review.rs}`, `crates/gazette/rules/day.grl`, `gazette/craft/`, `gazette/skills/interview/`, `gazette/handover/{editor-correction,editor-finish,editor-meeting,readers-editor,repair,reporter-pitch,reporter-report,standards,writer}.md`; `rust-rule-engine` from both `Cargo.toml`s
- Modify: `crates/gazette-fakes/src/harness.rs`, `crates/gazette/tests/support/mod.rs` (`day(date)`, `spawn_day(date)`, `result(date)`, `correction_prompt()` by the `correction-` prefix)
- Delete tests: `controller.rs`, `decide.rs`, `decisions.rs`, `facts.rs`, `outcomes.rs`; Rewrite: `day.rs`, `handovers.rs`, `runner.rs`, `render.rs` (story ids), `interview.rs` (the two prompt-input assertions), `newsroom.rs`, `newsroom_lib.rs`, `delivery.rs`, `delivery_lib.rs` (article-candidate cases removed), `reconciliation.rs`, `world.rs`; the unit tests of `craft.rs`, `bindings.rs`, `roles.rs` and `clock.rs`
- Recovery, abandonment, learning and correction tests are Tasks 7 and 8; delete `recovery.rs`, `abandon.rs`, `learning.rs` and `corrections.rs` here and restore them there.

**Interfaces:**
- `roles::Role { Observer, Desk, Reporter, Writer, Standards, ReadersEditor }`, `Role::ALL`, `Role::name()` (`observer`, `desk`, `reporter`, `writer`, `standards`, `readers-editor`), `Role::parse(name) -> Option<Role>`, serde kebab-case; `roles::Round { First, Second }` unchanged.
- `gazette/agents.toml`: `[observer]` codex `gpt-6-astra` high; `[desk]` codex `gpt-6-astra` high; `[reporter]` codex `gpt-6-astra` high; `[writer]` codex `gpt-6-astra` high; `[standards]` claude `claude-opus-5-5` high; `[readers-editor]` claude `claude-opus-5-5` high (the desk's and the reader's editor's families differ: the product decision the spec names); `[interview]` codex `gpt-6-astra` high. `Bindings::for_role(Role)` covers six roles.
- `doctrine::SKILLS: &[(Role, &str, &str)]` as `(role, name, text)`, each role's `shift` first; the doctrine test compares every entry with its file.
- `craft::seed(craft: &Path)`: founding commit of `reader.md` (= `doctrine::READER`) and `skills/<role>/<name>/SKILL.md` for every `doctrine::SKILLS` entry, message `Founding craft`; `craft::reader(root) -> Result<String>` (`HEAD:reader.md`); `craft::Skill { name: String, description: String, path: PathBuf, text: String }`; `craft::skills(root, role: Role) -> Result<Vec<Skill>>` (at `HEAD`, `shift` first, then by name); `craft::memo_before(root, date: &EditionDate) -> Result<Option<String>>` (the latest `memos/<date>.md` at `HEAD` dated before `date`); `craft::Proposals { memo: Option<(EditionDate, PathBuf)>, reader: Option<PathBuf>, skills: BTreeMap<(Role, String), PathBuf> }`; `craft::apply(root, &Proposals) -> Result<bool>` (one commit; message: memo alone `File the memo for <date>`; one skill `Revise the <role>'s <name> skill` or `Add the <role>'s <name> skill`; reader alone `Revise the reader page`; otherwise `Revise newsroom craft`; the private-index, expected-parent ref update and rematerialize behaviour stays).
- `tasks::Filing { write: &'static str, shapes: &'static [doctrine::Shape] }`; `tasks::prompt(charter: &str, reader: &str, skills: &[craft::Skill], memo: Option<&str>, inputs: &Inputs, output: &Path, filing: &Filing, repair: Option<&str>) -> String` producing exactly:

```
# Charter

<charter>

# The reader

<reader>

# Skills

<skill text in full>

<skill text in full>

# Yesterday's memo

<memo | None.>

# Concrete paths

- <label>: <value>
- output directory: <path>

Write in the output directory: <filing.write>

<shape text>

<REPAIR>

Problem: <problem>
```
with the last two blocks only on a repair. `tasks::REPAIR: &str` = "Recreate the complete hand-over in the newly listed output directory, fixing this problem. Your previous attempt's files are not copied there. This is the one repair; keep the choices allowed for the same shift and keep every write inside the new output directory."
- `tasks::run_task<T>(day: &mut Day, role: Role, task: &str, inputs: &Inputs, filing: &Filing, accept: impl Fn(&Path) -> Result<T, String>) -> Result<Handed<T>>`; launch facts carry `role`, `task`, `harness`, `model`, `effort`; `launch_attempt` reads `craft::reader`, `craft::skills(root, role)` and `craft::memo_before(root, &day.date)`; the repair-attempt rewrite of `render command` paths stays.
- `record::Record { day: Option<ActiveDay>, publication: Option<Delivery>, last_receipt: Option<Ref> }`; `record::ActiveDay { date: EditionDate, capture: Option<PathBuf>, invocation: Option<Invocation>, tasks: BTreeMap<String, TaskResult>, done: BTreeMap<String, Done> }`; `ActiveDay::new(date, capture)`.
- `record::Done` (`tag = "work"`): `Correct { article: Ref, sources: Vec<Ref>, notice: String }`; `Collect { baseline: Ref, changes: Ref, site: Option<Ref>, statistics: Option<collect::Statistics> }`; `Observe { output: Ref, sources: Vec<Ref> }`; `Conference { output: Ref, assignments: Vec<Slug>, budget_stories: Vec<Slug>, briefs: Vec<Slug> }`; `Report { reporting: Ref, sources: Vec<Ref> }`; `Write { article: Ref, page: Ref }`; `WriteBriefs { articles: BTreeMap<Slug, Ref> }`; `Check { findings: Ref }`; `Finish { note: Ref, decision: FinishOutcome }`; `Press { receipt: Ref }`.
- `record::FinishOutcome` (`tag = "decision"`): `Makeup { makeup: Ref, candidate: Sealed, held: Vec<Slug> }`; `Returns { returns: Vec<handover::Return>, assignments: Vec<Slug>, budget_stories: Vec<Slug> }` (the new files the finish added).
- `ActiveDay` accessors: `corrected(notice) -> Option<&Done>`; `collected() -> Option<Collected { baseline, changes, site, statistics }>`; `observed() -> Option<Observed { output, sources }>`; `conference() -> Option<Conference { output, assignments, budget_stories, briefs }>`; `stories() -> Vec<Slug>` (conference assignments, then budget stories, then the first finish's additions); `assignments() -> Vec<Slug>` (likewise); `briefs() -> Vec<Slug>`; `reporting(slug, round) -> Option<Reporting>`; `latest_reporting(slug)`; `written(slug, round) -> Option<Written { article, page }>`; `latest_written(slug)`; `briefs_written(round) -> Option<&BTreeMap<Slug, Ref>>`; `latest_briefs()`; `findings(round) -> Option<&Ref>`; `finish(round) -> Option<(&Ref, &FinishOutcome)>`; `returned() -> Option<&[handover::Return]>`; `edition() -> Option<&Sealed>`; `pressed() -> Option<&Ref>`; `failure() -> Option<&str>` (a failed task other than `readers-editor`).
- `record::Outcome { Published, Failed, Abandoned }`; `record::DayResult { date: EditionDate, outcome: Outcome, baseline: Option<Ref>, receipt: Option<Ref>, memo: bool, failure: Option<String>, memo_failure: Option<String>, reason: Option<String> }` at `days/<date>/result.json`.
- `newsroom::FORMAT = "gazette-newsroom/2"`; `LAYOUT = ["baselines", "sources", "evidence", "publications", "corrections", "days"]`; `notebook.md` and `statistics.jsonl` appear when first written; a `record.json` holding `cycle` is refused naming the version. The task tree is `days/<date>/tasks/<task>/attempt-<n>/{prompt.txt,launch.json,output/}`; the day folder is never removed.
- `corrections::PendingCorrection { story_id, notice, date: EditionDate, queued_at, position }`; `corrections::queue(store, date, story, notice, queued_at, position)`.
- `work::Work { Correct(String), Collect, Observe, Conference, Report { story: Slug, round: Round }, Write { story: Slug, round: Round }, WriteBriefs(Round), Check(Round), Finish(Round), Press, Memo }`; names `correct-<id>`, `collect`, `observe`, `conference`, `report-<slug>-<n>`, `write-<slug>-<n>`, `write-briefs-<n>`, `check-<n>`, `finish-<n>`, `press`, `memo`; `Work::name()`, `Work::parse(name)`, `Display`.
- `clock::next(day: &ActiveDay, pending: &[String]) -> Option<Work>`: in order, the first not yet in `done`: `Collect`; `Correct` for each pending notice (oldest first); `Observe`; `Conference`; `Report{slug,1}` per conference assignment in order; `Write{slug,1}` per conference story in order; `WriteBriefs(1)` when briefs exist; `Check(1)`; `Finish(1)`; then, when the first finish returned work: `Report{slug,2}` per `report` return in order (including new assignments), `Write{slug,2}` per returned story (each `report` return's story and each `write` return's story, in return order, `briefs` as `WriteBriefs(2)`), `Check(2)`, `Finish(2)`; then `Press` when an edition is sealed and not pressed; then `Memo`; `None` when `memo` is done. A failed day (`failure()` is `Some`) yields `None`.
- `day::run_day(config, date, capture: Option<PathBuf>) -> Result<u8>` (the `gazette day` command): refuses `capture` unless `config.trial`, with `a day from a capture publishes only to a trial site; set publication.trial = true`; claims the day (a different active date, or the same date with a different `capture`, is refused); loops `next`/`dispatch` with the `changed` guard; closes `Published` after `memo`, `Failed` when `failure()` is set (no memo runs), exits 1 while the press waits.
- `day::close(newsroom, result)` writes `days/<date>/result.json` and clears `record.day`; `settle_completed` reads it. `day::render_command(day, story, output)` as now; `day::render_base_command(day) -> String` (`<gazette> render --newsroom <root> --base-url <url>`); `day::interview_command` as now.
- Shift processors (each `pub fn run(day: &mut Day, …) -> Result<Step>`), their task names, inputs (label: value) in prompt order, filings and acceptance:
  - `corrections::run(day, notice)` — task `correction-<notice>`, role Desk; inputs `correction notice`, `published article`, `held source descriptors`, (`earlier uncertainty`), `render command` (story = the published story id); writes `article.json`, `notice.md`; shapes `[Article]`; accept parses and renders, as now; `Done::Correct { article (the output's article.json), sources (its citations), notice }`.
  - `collecting::run(day)` — no role: live `observe::capture` + `collect::capture_site`, or `collect::import(day.capture)`; `collect::changes` to `days/<date>/changes.json`; `append_statistics`; checkpointed in `days/<date>/collect.json` so a restart reuses an unclaimed baseline as the old observation did; `Done::Collect`.
  - `observing::run(day)` — task `observer-1`, role Observer; inputs `capture` (baseline path), `changes`, `site` (the site directory, when captured), `statistics series` (when present), `notebook` (when present), `last edition` (the last receipt's release `editions/<date>/index.html`, when any), `held stories` (`days/<previous>/held/`, when present), `interview command`; writes `budget.md`, `snapshot.md`, `notebook.md`, `sources/`; accept: three prose files, sources as `reporting::accept_sources`; effects: retain sources (as reporting does), replace `notebook.md`; `Done::Observe`.
  - `conference::run(day)` — task `desk-conference-1`, role Desk; inputs `budget`, `snapshot`, `changes`, `last edition`, `held stories`, `delivered coverage`; writes `front-page.md`, `assignments/<slug>.md`, `budget-stories/<slug>.md`, `briefs/<slug>.md`; `pub fn accept(output) -> Result<Slugs { assignments: Vec<Slug>, budget_stories: Vec<Slug>, briefs: Vec<Slug> }, String>`: `front-page.md` prose; every `.md` under the three directories prose with a valid `Slug` as its stem; no slug in two places; at least one assignment or budget story (`the edition needs a story to lead`); `Done::Conference` (slugs sorted).
  - `reporting::run(day, slug, round)` — task `reporter-<slug>-<n>`, role Reporter; inputs `assignment`, `front page`, `budget`, `notebook` (when present), `capture`, `changes`, `held evidence`, `interview command`, round 2 `desk's note` (the first `finish.md`) and `first reporting`; writes `reporting.md`, `sources/`; `pub fn accept_sources(output) -> Result<Vec<(SourceDescriptor, Vec<u8>)>, String>` is the existing source acceptance without `beat.md`; `Done::Report`.
  - `writing::run(day, slug, round)` — task `writer-<slug>-<n>`, role Writer; inputs `front page`, `assignment` or `budget story`, `reporting` (when reported) else `budget` and `notebook`, `held source descriptors` (the reporting's, else the observer's), `render command` (full form, story `<date>-<slug>`), round 2 `desk's note`, `current article`, `current page`; writes `article.json`; shapes `[Article]`; `Done::Write`.
  - `writing::run_briefs(day, round)` — task `writer-briefs-<n>`, role Writer; inputs `front page`, `briefs` (the conference's `briefs/` directory), `budget`, `held source descriptors` (the observer's), round 2 `desk's note`, `current briefs`; writes `briefs/<slug>/article.json` for every brief slug; accept parses each and renders it in memory through `render::render` to check citations and figures; `Done::WriteBriefs`.
  - `standards::run(day, round)` — task `standards-<n>`, role Standards; the runtime writes `days/<date>/tasks/standards-<n>/edition.json`: `{ "date", "stories": { slug: { "top": <top.md path>, "article", "page", "reporting": path|null, "assignment": path|null, "budget_story": path|null, "sources": [descriptor paths] } }, "briefs": { slug: { "article", "brief", "sources" } }, "snapshot": path, "statistics": path|null, "corrections": { notice: { "article", "notice", "published" } }, "changed": [slugs and "briefs" written this round] }` and a `top.md` per story (`Article::top`); inputs `edition` (that file), `first findings` (round 2), `held evidence`; writes `findings.md`; `Done::Check`.
  - `finishing::run(day, round)` — task `desk-finish-<n>`, role Desk; inputs `front page`, `edition` (the same index), `standards findings`, `budget`, `snapshot`, `render command` (base form; the shape text says to add `--article articles/<slug>/article.json --story <date>-<slug> --output articles/<slug>/preview`), round 2 `first finishing note`; writes `finish.md`, `articles/<slug>/article.json` for any story or brief it changes, and exactly one of `makeup.json` (shapes `[Article, Makeup]`) or, in round 1 only, `returns.json` (shapes `[Article, Makeup, Returns]`) with any new `assignments/<slug>.md` or `budget-stories/<slug>.md`; accept: each `articles/<slug>/article.json` names a known story or brief, parses and renders (stories to `articles/<slug>/preview`, briefs in memory); `Makeup::parse` with the day's stories and briefs; `Returns::parse` with assignments plus new assignment files and stories plus new budget-story files; a second-round `returns.json` is refused (`the second finish makes up the edition`); on makeup: build the `Edition` (final article = the finish's when present, else the writer's latest; lead, talker, stories and briefs from the makeup; snapshot from `snapshot.md`'s first nonblank line and `Done::Collect.statistics` with `previous_statistics`; corrections from every `Done::Correct`), `candidate::record_edition`, copy each held story's assignment or budget-story file, latest reporting and latest article into `days/<date>/held/<slug>/`; `Done::Finish`.
  - `press::run(day)` — no role: `candidate::verify_edition`, `publish::deliver(…, edition.date)`; on `Delivered`: `record_edition_coverage`, `corrections::resolve` per corrected notice, `Done::Press`; otherwise `Step::Waiting`.
  - `memo::run(day)` — task `readers-editor`, role ReadersEditor; writes `days/<date>/memo-outcome.json` (`{date, started_at}`) before the launch so a restart queues the same notices; inputs `edition` (`<base>/editions/<date>/`), `edition page` (the release's local `editions/<date>/index.html`), `day folder` (`days/<date>`), `budget`, `front page`, `makeup`, `capture`, `changes`, `craft repository`, `delivered coverage`; writes `memo.md`, optional `reader.md`, `skills/<role>/<name>/SKILL.md`, `corrections/<story-id>.md`; accept: memo prose; each skill file under a directory named for a `Role` with a valid skill name (`^[a-z][a-z0-9-]*$`), prose with a description line; `reader.md` prose; each correction a prose file whose stem is a `StoryId` in coverage; effects: `craft::apply` with the memo, `corrections::queue` per notice; a failed hand-over writes `days/<date>/memo-failure.txt` and the result's `memo_failure`; closes the day `Published`.
- Fakes (`harness.rs`): families matched longest-prefix first: `interview`, `correction`, `observer`, `desk-conference`, `desk-finish`, `reporter`, `writer-briefs`, `writer`, `standards`, `readers-editor`. Default outputs: observer writes `budget.md` (entries `client-arrives` and `registration-delay`), `snapshot.md` (`"Three repositories, no releases yet.\n"`), `notebook.md`, `sources/source.json` + `source.txt` (`SOURCE_BYTES`, `SOURCE_URL`); desk-conference writes `front-page.md` opening `## Front page`, `assignments/client-arrives.md`, `budget-stories/registration-delay.md`, `briefs/cache-rules.md`; modes `no-stories`, `bad-slug` (`assignments/Bad Slug.md`), `only-budget`, `two-assignments` (adds `assignments/registration-delay.md` instead of the budget story); reporter writes `reporting.md` and the source as now; writer writes `article.json` citing the first held descriptor (`TITLE` for `client-arrives`, "Registration waits three days" for others), modes `revise` and the corrupt modes; writer-briefs writes `briefs/<slug>/article.json` per `briefs` entry; standards writes `findings.md`; desk-finish writes `finish.md` and `makeup.json` placing the first story as lead, the second as talker, the rest under `stories`, every brief, nothing held; modes `return-reporter`, `return-writer`, `return-briefs`, `return-new-assignment` (adds `assignments/late-release.md`), `return-new-budget-story` (adds `budget-stories/quiet-note.md`), `hold-second`, `revise-lead` (an `articles/<lead>/article.json` with standfirst "The desk sharpened the standfirst."), `no-lead`, `twice-placed`, `unplaced`, `returns-again` (a `returns.json` on `desk-finish-2`); readers-editor writes `memo.md` (`MEMO: &str`); modes `revise-skill` (`skills/observer/walk-the-beat/SKILL.md` = `LEARNED_SKILL`), `add-skill` (`skills/desk/newsrack/SKILL.md`), `revise-reader`, `bad-role-dir` (`skills/boss/x/SKILL.md`), `bad-skill-name`, `empty-skill`, `correct` (`corrections/<first delivered story_id>.md` = `CORRECTION_NOTICE`), `unknown-story-correction`, `missing-memo`; correction as now.

- [ ] **Step 1: Write the clock's unit tests**

In `day/clock.rs`:

```rust
#[test]
fn the_day_runs_in_order_and_returns_run_before_the_second_finish() {
    // an ActiveDay built up by inserting Done values: next() yields, in sequence,
    // Collect, Observe, Conference, Report{client-arrives,1}, Write{client-arrives,1}, Write{registration-delay,1}, WriteBriefs(1), Check(1), Finish(1),
    // then after Finish(1) = Returns[report client-arrives, write briefs]: Report{client-arrives,2}, Write{client-arrives,2}, WriteBriefs(2), Check(2), Finish(2), Press, Memo, None
}
#[test] fn pending_notices_are_corrected_after_collection_oldest_first() {}
#[test] fn a_failed_shift_ends_the_day_without_a_memo() {}
#[test] fn every_work_is_named_and_read_back_by_that_name() {}
```

Unit tests in `craft.rs`: `founding_commits_the_reader_page_and_every_roles_skills_with_the_shift_first` (count equals `doctrine::SKILLS.len()`; `skills(root, Role::Observer)[0].name == "shift"`; `reader(root)` equals `doctrine::READER`); `yesterdays_memo_is_the_latest_dated_before_today`; `a_memo_a_reader_page_and_a_skill_make_one_commit_with_a_plain_message` (the four message rules). `bindings.rs`: the fixture gains six roles; `the_desk_and_the_readers_editor_run_on_different_families` on the compiled bindings.

- [ ] **Step 2: Write the failing integration tests**

`tests/day.rs` (dates `2026-10-15`, `2026-10-16`):

```rust
#[test]
fn a_day_collects_observes_confers_reports_writes_checks_finishes_presses_and_reviews() {
    // tasks() == ["observer-1","desk-conference-1","reporter-client-arrives-1","writer-client-arrives-1","writer-registration-delay-1","writer-briefs-1","standards-1","desk-finish-1","readers-editor"]
    // result(DATE)["outcome"] == "published", ["memo"] == true
    // public("index.html") == public("editions/2026-10-15/index.html"), contains TITLE, "In brief" and "WeForge by the numbers"
    // public("stories/2026-10-15-client-arrives/index.html") status 200; feed.json stories[0].edition == DATE, place == "lead"; feed.editions[0].date == DATE
    // record()["day"] is null; days/2026-10-15/result.json and days/2026-10-15/tasks exist; notebook.md exists; statistics.jsonl has one line
}
#[test] fn a_return_to_the_reporter_reruns_reporting_writing_and_standards_before_a_second_finish() { /* plan desk-finish ["return-reporter","default"]; tasks()[8..] == ["reporter-client-arrives-2","writer-client-arrives-2","standards-2","desk-finish-2","readers-editor"]; value(prompt("reporter-client-arrives-2"),"desk's note") ends with "tasks/desk-finish-1/attempt-1/output/finish.md"; standards-2's edition.json "changed" == ["client-arrives"] */ }
#[test] fn a_return_to_the_writer_and_the_briefs_skips_reporting() { /* ["return-writer","default"] and ["return-briefs","default"] */ }
#[test] fn a_new_assignment_from_the_budget_is_reported_and_written_in_the_second_round() { /* "return-new-assignment": tasks include "reporter-late-release-2","writer-late-release-2"; the edition lists stories/2026-10-15-late-release */ }
#[test] fn a_held_story_returns_to_tomorrows_observer() { /* "hold-second": no stories/…-registration-delay page; days/2026-10-15/held/registration-delay/ holds the budget-story file and article.json; the next day's observer prompt has "held stories" ending with days/2026-10-15/held */ }
#[test] fn the_desks_revised_article_is_the_one_published() { /* "revise-lead": the lead page contains "The desk sharpened the standfirst." */ }
#[test] fn a_second_day_carries_yesterdays_memo_and_the_last_edition() { /* second day: every role prompt contains "# Yesterday's memo\n\n" + MEMO; observer prompt has "last edition" ending with editions/2026-10-15/index.html; feed.editions has two entries newest first; day-one story pages byte-identical */ }
#[test] fn a_corrected_story_publishes_with_the_edition_and_its_notice_runs_on_the_front_page() { /* readers-editor ["correct","default"]; day two tasks()[0] starts with "correction-", tasks()[1] == "observer-1"; the corrected page has aside.correction; editions/2026-10-16/index.html has "Corrections" linking /stories/2026-10-15-client-arrives/; corrections/resolved has one file; coverage versions for that story == 2 */ }
#[test] fn a_completed_day_is_reported_complete_without_running_again() {}
#[test] fn another_day_waits_for_an_unfinished_one() {}
#[test] fn a_conference_without_a_story_or_with_a_bad_slug_is_repaired() { /* "no-stories": prompts("desk-conference-1")[1] contains "Problem: the edition needs a story to lead"; "bad-slug": "Problem:" names the file */ }
#[test] fn a_makeup_that_misplaces_a_story_is_repaired_and_a_second_round_may_not_return() { /* "no-lead", "twice-placed", "unplaced" each produce a repair prompt naming makeup.json; ["return-reporter","returns-again","default"] → prompts("desk-finish-2")[1] contains "the second finish makes up the edition" */ }
```

`tests/handovers.rs`: `a_prompt_carries_charter_reader_skills_memo_and_paths_in_order` (parts in order: `# Charter`, `doctrine::CHARTER.trim()`, `# The reader`, `doctrine::READER.trim()`, `# Skills`, the observer's shift skill text, `# Yesterday's memo`, `None.`, `# Concrete paths`, `- capture: `, `- output directory: `, `Write in the output directory: `; no `# Hand-over`, no `# Current`); `the_finish_receives_the_makeup_and_returns_shapes_and_the_writer_the_article_shape`; `standards_receives_the_edition_index_and_each_storys_top`; `a_repair_carries_its_problem`; `a_second_unusable_return_fails_the_day` (result outcome `failed`, `failure` names the file, no `readers-editor` launch, no activation); `each_malformed_article_receives_its_repair`; `the_render_command_quotes_a_newsroom_path_with_spaces`; `a_repaired_render_command_names_the_current_output`; `a_source_beneath_an_interview_directory_receives_a_repair`.

`tests/runner.rs`: the same cases with `Role::Observer`/`"observer-1"` and `Role::Standards`/`"standards-1"`, inputs `capture`.

`tests/newsroom.rs`: `the_first_day_founds_a_marked_newsroom_atomically` (format `gazette-newsroom/2`, `craft/reader.md`), `inspect_prints_the_record_and_a_finished_result` (`--date`), `an_active_cycle_saved_by_another_version_is_refused_by_name` (a record with `cycle`). `tests/newsroom_lib.rs`: founding shows `craft/reader.md` and `craft/skills/observer/shift/SKILL.md` in one commit.

`tests/delivery.rs` and `tests/reconciliation.rs`: the same guarantees over the edition (`stories/2026-10-15-client-arrives/index.html`, `editions/2026-10-15/index.html`), with `candidate(world)` reading `record()["day"]["done"]["finish-1"]["decision"]["candidate"]["ref"]`.

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p gazette`
Expected: FAIL to compile (no `day` command, no six roles).

- [ ] **Step 4: Implement the roles, the craft repository and the prompt**

`roles.rs`, `gazette/agents.toml`, `bindings.rs`, `doctrine.rs`, `craft.rs`, `tasks.rs`; `interview.rs` and `exercise.rs` only as far as they compile (`exercise.rs` may launch the old meeting with the new prompt until Task 9).

- [ ] **Step 5: Implement the record, the work, the clock and the run loop**

`record.rs`, `work.rs`, `clock.rs`, `day/mod.rs`, `cli.rs` (`Day { config, date: EditionDate, capture: Option<PathBuf> }`, `Abandon { config, date, reason }`, `Inspect { config, date: Option<EditionDate> }`), `newsroom.rs`, `corrections.rs`, `publish/*` (article candidate removed).

- [ ] **Step 6: Implement the shift processors, the press and the memo**

One file each as the interfaces state. `finishing::run` builds the `Edition` through a private `fn edition(day, &Makeup, articles) -> Result<Edition>`.

- [ ] **Step 7: Rewrite the fake harness and the test world**

- [ ] **Step 8: Run the whole suite**

Run: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add Cargo.toml Cargo.lock crates gazette
git commit -m "Run the newspaper day on a clock from collection to the memo"
```

---

### Task 7: Recovery, abandonment and the press after a crash

**Files:**
- Create: `crates/gazette/tests/recovery.rs`, `crates/gazette/tests/abandon.rs`
- Modify as the tests require: `crates/gazette/src/day/abandon.rs`, `crates/gazette/src/day/press.rs`, `crates/gazette/src/day/collecting.rs`

**Interfaces:**
- `day::abandon(config, date, reason) -> Result<u8>`: refused when a role is live, when `press` is recorded or a delivery is unresolved, when the sealed edition is the recorded delivery's selection, or when `readers-editor` has started (`memo-outcome.json` in the day folder, a settled `readers-editor` task or its invocation); otherwise writes the `Abandoned` result and clears the day.
- `press::run` records nothing beyond what `publish::deliver` records; a rerun after a lost activation reply reaches `reconcile` as now.

- [ ] **Step 1: Write the failing tests**

`tests/recovery.rs`: `sigterm_to_the_coordinator_terminates_the_agents_group` (`observer-1` in `wait` mode); `after_sigkill_a_live_agent_refuses_a_duplicate_launch`; `after_sigkill_a_dead_agent_is_rerun_from_the_same_inputs_without_its_repair`; `an_interruption_keeps_the_repair`; `an_accepted_return_is_accepted_once`; `a_collection_interrupted_after_its_baseline_reuses_it` (kill during `observer-1`'s wait, rewrite `collect.json` back to its baseline phase, rerun: one baseline file, one `changes.json`, one `statistics.jsonl` line); `a_day_stopped_after_the_edition_is_activated_records_it_without_a_second_activation` (`lose_activation_reply` fault: the first run exits 1 with "pending"; the rerun succeeds; `activations() == 1`; `done.press` present; `readers-editor` launched once); `a_memo_revision_commits_once_across_a_restart`; `a_day_stopped_after_its_notices_are_queued_closes_without_another_role`; `a_failed_memo_stopped_before_the_close_is_carried_into_the_result`; `repeated_days_launch_nothing_while_a_role_is_live`.

`tests/abandon.rs`: `an_abandoned_day_records_its_reason_and_clears_the_newsroom` (the day folder stays; `result.json` outcome `abandoned`); `only_an_active_day_is_abandoned_and_only_for_a_reason`; `a_live_role_prevents_abandonment`; `a_blocked_delivery_prevents_abandonment_and_new_days`; `abandonment_is_refused_once_the_readers_editor_has_started`; `a_sealed_edition_waiting_for_its_receipt_cannot_be_abandoned`; `a_day_whose_capture_can_no_longer_be_read_can_still_be_abandoned`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test recovery --test abandon`
Expected: FAIL where the processors do not yet meet the guarantee.

- [ ] **Step 3: Implement what fails**

- [ ] **Step 4: Run the suite**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day crates/gazette/tests/recovery.rs crates/gazette/tests/abandon.rs
git commit -m "Resume any shift after a failure and record a published edition exactly once"
```

---

### Task 8: The reader's editor's learning and corrections

**Files:**
- Create: `crates/gazette/tests/learning.rs`, `crates/gazette/tests/corrections.rs`
- Modify as the tests require: `crates/gazette/src/day/memo.rs`, `crates/gazette/src/craft.rs`, `crates/gazette/src/day/corrections.rs`

**Interfaces:**
- Consumes Task 6's `craft::apply` and `memo::run`.

- [ ] **Step 1: Write the failing tests**

`tests/learning.rs`:

```rust
#[test]
fn the_memo_is_committed_and_read_by_every_role_the_next_day() {
    // craft_log() == ["File the memo for 2026-10-15", "Founding craft"]; craft/memos/2026-10-15.md exists
    // day two: prompt("observer-1") and prompt("desk-finish-1") contain "# Yesterday's memo\n\n" + MEMO
}
#[test] fn a_skill_revision_is_committed_and_in_the_next_days_prompt() { /* "revise-skill": log[0] == "Revise the observer's walk-the-beat skill"; day two's observer prompt contains LEARNED_SKILL; the desk's does not */ }
#[test] fn a_new_skill_is_added_after_the_shift() { /* "add-skill": "Add the desk's newsrack skill"; day two's desk prompt lists the shift text before the newsrack text */ }
#[test] fn the_reader_page_is_revised_in_one_commit_with_the_memo() { /* "revise-reader": "Revise newsroom craft" (memo and reader page together); day two's prompts carry the new page under "# The reader" */ }
#[test] fn a_skill_outside_the_roles_or_without_a_description_is_repaired_before_anything_is_committed() { /* "bad-role-dir", "bad-skill-name", "empty-skill": prompts("readers-editor")[1] contains "Problem:"; after the accepted repair craft_log() == ["File the memo for 2026-10-15","Founding craft"] */ }
#[test] fn a_missing_memo_fails_the_review_and_the_edition_stands() { /* ["missing-memo","missing-memo"]: result outcome published, memo false, memo_failure names memo.md; days/<date>/memo-failure.txt exists; the public page still there */ }
#[test] fn a_correction_notice_is_queued_for_the_next_day() { /* "correct": corrections/<id>.json pending with story_id 2026-10-15-client-arrives */ }
#[test] fn a_correction_for_an_undelivered_story_is_repaired() { /* "unknown-story-correction": the repair prompt contains "has not been delivered" */ }
```

`tests/corrections.rs`: `a_pending_correction_is_handed_to_the_desk_after_collection_and_published_with_the_edition` (day two `tasks()[0]` is `correction-<id>`, `tasks()[1]` is `observer-1`; the prompt names `correction notice`, `published article`, `held source descriptors`; the corrected page carries `PUBLIC_NOTICE`; the new edition's `Corrections` section links it; one resolved file); `a_correction_to_an_earlier_five_field_story_receives_its_uncertainty_text` (kept, with `retain_article_with_uncertainty`); `an_unresolved_correction_fails_the_day_before_the_observer` (a correction whose repair fails: result `failed`, no `observer-1` launch, the notice still pending); `a_corrected_article_with_uncertainty_receives_a_repair`; `a_correction_repeated_by_a_restart_writes_the_same_notice_once`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test learning --test corrections`
Expected: FAIL where the memo processor does not yet meet the guarantee.

- [ ] **Step 3: Implement what fails**

- [ ] **Step 4: Run the suite**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src crates/gazette/tests/learning.rs crates/gazette/tests/corrections.rs
git commit -m "Let the reader's editor's memo, revisions and corrections reach the next day"
```

---

### Task 9: The desk exercise on a prepared budget

**Files:**
- Rewrite: `crates/gazette/src/exercise.rs`, `crates/gazette/tests/exercise.rs`
- Rewrite: `gazette/exercises/desk/README.md`; Create: `gazette/exercises/desk/budget.md`, `gazette/exercises/desk/snapshot.md`; Delete: `gazette/exercises/desk/pitches/`, `gazette/exercises/desk/recommendation.md`

**Interfaces:**
- `gazette exercise --exercise DIR --output DIR`: `DIR/budget.md` and `DIR/snapshot.md` required; runs the desk's conference with the compiled desk skills and reader page, no memo; inputs `budget`, `snapshot`, `changes` (a `Changes` the command writes under the output as `changes.json` with an initial-survey comparison, no commits and no statistics), `delivered coverage` (`{"stories":[]}` under the output); accepts with `conference::accept`; copies `front-page.md` and the three directories into the output.
- `exercise::run(exercise: &Path, output: &Path, bindings: &Bindings, gazette: &Path) -> Result<u8>` (signature unchanged).

- [ ] **Step 1: Write the budget**

`budget.md` is the Vellumquay budget: the same three hypothetical stories as entries in the budget's form (one line a stranger would understand, a paragraph on what happened and why it matters, where it stands, what is known): the 4.2 release with its shared cache, the builds that went missing from the free tier while the service reported faster builds, and the maintainers handing decisions to contributors; and a fourth quiet entry (a documentation page rewritten). `snapshot.md` is one line. `README.md` says what the exercise is for, how to run it and what to read in `front-page.md`: which entry leads, which is the talker, and whether the lead's headline announces what happened.

- [ ] **Step 2: Write the failing tests**

`tests/exercise.rs`: `the_desk_exercise_runs_the_conference_on_the_prepared_budget` (succeeds; `front-page.md` in the output opens with `## Front page`; `assignments/` has at least one file; the launch's task is `desk-conference-exercise`; the prompt contains `# The reader`, the desk's shift text and `None.` under the memo heading); `the_desk_exercise_refuses_a_failed_or_invalid_handover` (`crash`, `missing`, `no-stories`, `bad-slug`).

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p gazette --test exercise`
Expected: FAIL.

- [ ] **Step 4: Implement**

- [ ] **Step 5: Run the tests and commit**

Run: `cargo test -p gazette --test exercise`
Expected: PASS.

```bash
git add crates/gazette/src/exercise.rs crates/gazette/tests/exercise.rs gazette/exercises/desk
git commit -m "Run the news conference alone on a prepared budget"
```

---

### Task 10: Days from a capture, and two prepared days

**Files:**
- Modify: `crates/gazette-fakes/src/main.rs`, `crates/gazette-fakes/src/seed.rs` (`SeedState` serde), Create: `crates/gazette-fakes/src/serve.rs`
- Create: `gazette/exercises/days/README.md`, `gazette/exercises/days/incident/{prepare.sh,seed.json,site/stats.json,site/index.html,repositories/<rid>/…}`, `gazette/exercises/days/quiet/{…}`
- Test: `crates/gazette/tests/capture.rs` (additions)

**Interfaces:**
- `gazette-fakes serve --root DIR` (when the binary is run under its own name): serves a seed on one port from `DIR/seed.json` (a `SeedState` without `failing`/`endless_listing`) and `DIR/<rid>.git` bare repositories, and a site on another from `DIR/site/`; prints `seed=<url>` and `site=<url>` lines, then runs until SIGTERM.
- `prepare.sh <output>`: creates the bare repositories from `repositories/<rid>/` with `git` (commits dated in the script, one tag in the incident day), starts `gazette-fakes serve`, runs `gazette capture --seed-url … --node-id … --site-url … --output <output>`, stops the server. The incident day: a routine release of a hypothetical library beside an incident recorded in its issues (a data loss with a cost). The quiet day: one repository with a documentation commit and unchanged statistics. `README.md` says what the two days are for and how to run one.
- `gazette day --capture DIR` is exercised end to end in `tests/capture.rs`: `a_day_from_a_capture_runs_on_a_trial_site_and_is_refused_elsewhere` (export the world's capture; a config with `trial = true` runs the day from it with no seed request after founding and publishes to the world's target; the same command with `trial = false` exits 2 naming `publication.trial` and writes nothing under `days/`); `a_day_from_a_capture_is_resumed_with_the_same_capture` (a rerun with a different `--capture` path is refused naming the recorded one).

- [ ] **Step 1: Write the failing tests and the fixtures**

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test capture`
Expected: FAIL.

- [ ] **Step 3: Implement**

- [ ] **Step 4: Run the tests and prepare both captures once**

Run: `cargo test -p gazette --test capture`, then `gazette/exercises/days/incident/prepare.sh /tmp/incident-capture` and `gazette/exercises/days/quiet/prepare.sh /tmp/quiet-capture` with the built binaries on `PATH`.
Expected: PASS; both directories hold `baseline.json`, `site/stats.json` and `sources/`.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette-fakes gazette/exercises/days crates/gazette/tests/capture.rs
git commit -m "Start a trial day from a retained or prepared capture"
```

---

### Task 11: Documents

**Files:**
- Rewrite: `README.md`, `docs/gazette-design.md`, `docs/gazette-newsroom-design.md`, `docs/operations.md`; Modify: `docs/roadmap.md`; Delete: `docs/gazette-controller.md`

- [ ] **Step 1: Write the documents as current facts**

`README.md`: the edition and its places; the six roles and that each works from its skills; the prompt's five sections; the three shapes with their files; `gazette day`, `gazette capture`, `gazette exercise`, `gazette interview`, `gazette render`; the development section. `docs/gazette-design.md`: the newspaper (editions, archive, feed fields, permanent story pages, corrections), the reader page, sources. `docs/gazette-newsroom-design.md`: the six roles and their founding skill sets, the day's ten steps with their files, the returns, the craft repository (reader page, skills, memos), learning judged by a later edition, what the code does (collector, clock, mailroom, press, record), judging the journalism (the decisive proof, the two prepared days, the continuing newsroom, the desk exercise). `docs/operations.md`: configuration (`site_url`, `trial`), `gazette day --date`, `--capture` and trial sites, the newsroom layout (format 2, `days/`, `notebook.md`, `statistics.jsonl`), corrections with the edition, recovery, abandonment, retention, upgrades (a format-1 newsroom is refused; configure a new path), delivery invariants (edition releases, feed additions). `docs/roadmap.md`: remove daily scheduling and dated editions from the extensions; keep the rest.

- [ ] **Step 2: Verify every claim against the code**

Run: `grep -rn "cycle\|decide\|day.grl\|pitch\|meeting\|TaskKind" README.md docs/*.md` and confirm no stale term remains; `cargo test` once more.

- [ ] **Step 3: Commit**

```bash
git add README.md docs
git commit -m "Describe the edition, the six roles, the day and the runtime"
```

---

### Task 12: Judging the result

**Files:**
- Read: the spec's "Judging the result"; `/var/lib/orca/.local/state/gazette-trials/20261014-3/newsroom` (the retained capture of the seed as it stood when the client arrived: baseline `82cb9bd0…`, its evidence and three mirrors)

- [ ] **Step 1: The decisive proof from the retained capture**

Run `gazette capture --newsroom /var/lib/orca/.local/state/gazette-trials/20261014-3/newsroom --baseline 82cb9bd020efaf051406b256b164fd7333afd94cd263398a6145719bc80ee8c3 --output <scratch>/client-capture` (no site in that capture; the day's snapshot is omitted and the observer reads the repositories and activity). Found a fresh newsroom under `/var/lib/orca/.local/state/gazette-trials/<new>/`, configure the trial site (`publication.trial = true`, the trial target emptied), run `gazette day --config … --date <today> --capture <scratch>/client-capture` with the real harnesses. Read `index.html` as a stranger: does the reader learn what appeared, what it enables and why it matters? Does the registration delay get the treatment its size deserves, in the body or as a brief? Record the lead's headline and first sentence, the talker and the briefs in the patch description, and the memo's first paragraph.

- [ ] **Step 2: The two prepared days**

Run the same procedure from `/tmp/incident-capture` and `/tmp/quiet-capture` on the same fresh newsroom in turn (so the second day carries the first's memo). Expected: the incident leads over the routine release and the release runs as talker or brief; the quiet day produces a short paper whose lead is the best true news it has. Record both front pages.

- [ ] **Step 3: The continuing newsroom**

Run two live days on the production configuration (the seed and site named in `gazette.toml`, `trial = false`, a reset site). Expected: a dated edition each day; the second day's memo heading in every prompt carries the first day's memo; the first day's story pages byte-identical in the second release. Record what the first memo asked for and whether the second edition answers it.

- [ ] **Step 4: The desk exercise**

Run `gazette exercise --exercise gazette/exercises/desk --output <scratch>` with the real desk binding. Expected: `front-page.md` opens `## Front page`; the lead is the data loss or the transfer of control; the release is talker or brief. Record the headline.

- [ ] **Step 5: Open the patch**

Then `superpowers:finishing-a-development-branch`, with the recorded front pages and memos in the patch description.
