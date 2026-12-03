# The Statistics Record Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The newspaper day's collection step writes a dated, append-only, machine-readable record of what Gazette observes of WeForge into `statistics/` in the newsroom, with a codebook beside it, and the front page, the day's changes, the observer and standards read WeForge's published figures from that record.

**Architecture:** A new `statistics` module in the `gazette` crate holds the row types and the JSON Lines files (`rows.rs`), the readers of the seed's evidence and the mirrors (`reading.rs`), the planning of one baseline's rows against the collector's cursor (`planning.rs`), the run that covers every uncovered usable baseline in order (`mod.rs`), and the one function the four readers of the published figures use (`series.rs`). A collection is planned in memory, staged in `cursor.json` as a pending plan, then applied with tail-idempotent appends, so a rerun after an interruption writes each line once. The codebook is embedded text written to the record whenever it differs. The collect step runs the statistics step after the site capture and before `changes.json`, and the old `statistics.jsonl` series is imported into the record and retired.

**Tech Stack:** Rust 2024 (rust-version 1.98), serde, serde_json (`preserve_order`), `time` 0.3, sha2, the existing `observe`, `store`, `git` and `collect` modules, the `gazette-fakes` seed and site for tests. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-10-21-statistics-record-design.md`. The spec's library reading (on append-only event stores and the evolution problem, and on levels versus deltas and event time versus ingestion time) is the design research for this plan; the ledger's `occurred`/`observed` pair, the state table's levels and the immutable names follow it (library record, 1 and 2). What the plan cited is kept privately in `pentaxis93-library: citations/gazette-works/2026-10-21-statistics-record.md`.

## Global Constraints

- Everything in the repository is public copy. Doc comments, the codebook, docs and commit messages describe the thing from the thing, state positively, use no rhetorical questions, and never name another site or product in WeForge documentation. Commit messages describe the current work for a reader who knows nothing of its history.
- The record is `statistics/` in the newsroom: `codebook.md`, `collections.jsonl`, `ledger/YYYY-MM.jsonl` (month of `observed`), `state/YYYY-MM.jsonl` (month of `day`), `cursor.json`. JSON Lines, UTF-8, one compact object per line, keys in the fixed order the row types declare.
- Append only: no line in `collections.jsonl`, `ledger/` or `state/` is ever changed. `cursor.json` is the one file the collector rewrites; `codebook.md` is replaced only when the embedded text differs.
- One collection per baseline. A baseline named in `collections.jsonl` is never covered again.
- Metric names and ledger kinds are permanent. The initial names are exactly: kinds `repository.observed`, `repository.withdrawn`, `repository.returned`, `commit.observed`, `patch.observed`, `patch.changed`, `issue.observed`, `issue.changed`, `tag.observed`, `identity.observed`; metrics `seed.repositories`, `seed.identities`, `seed.issues`, `seed.patches`, `seed.seeders`, `site.identities`, `site.repositories`, `site.issues`, `site.commits`, `site.patches`, `site.releases`.
- `status` is `ok`, `incomplete` or `failed`. `failed` carries `"value": null` and a reason in the collection row's `detail`.
- The statistics step never fails the day. An error or a failed source is one line on standard error, prefixed `gazette: statistics: `.
- No derived store on disk. The only derived file is the day's input `days/<date>/statistics.jsonl`, rebuilt each collection from the state table in the shape the series had (see Task 7).
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass at every commit.

## Decisions the spec leaves to the builder

- **Crash safety.** A plan is staged in `cursor.json` under `pending` before anything is appended, and appends are tail-idempotent (a block already at the end of a file is not appended again). A rerun applies the staged plan and writes nothing twice. (Task 1)
- **`day` of a baseline.** The edition date for the day's own baseline; the UTC date of the baseline's `ended_at` for any other baseline (a replay or a catch-up). The spec's `captured_at` is the manifest's `ended_at`. (Task 6)
- **Site rows.** Only the day's own collection writes `site.*` rows, from the day's site capture; a replayed or caught-up baseline has no site capture and its collection row's `sources` carries no `site` key. Earlier days' figures come from the imported series. (Task 6)
- **Replayed commits.** The commits of a replayed baseline are listed from the heads its manifest recorded under `retrieval.heads`, not from the live mirror, whose refs have moved on. (Task 5)
- **The retired series.** `statistics.jsonl` is imported once, as `site.*` rows under its own dates with the attribute `imported_from`, and then removed, so there is one home for the figures. (Task 6)
- **The observer's input.** Shift inputs are paths, so the collect step writes `days/<date>/statistics.jsonl` in the series' line shape from the state table, and the observer and standards read that file. (Task 7)

## Review Focus

- A listing entry without a `seeding` field (the prepared exercise days have none): `seed.seeders` for that repository is a `failed` row with `null`, the collection row's `detail` names it, and the day goes on. Test in Task 5.
- A cursor head the mirror no longer holds after a force-push: the exclusion drops it, the new head's commits are written once, and the collector does not fail. Test in Task 4.
- A patch or issue entry without an `id` or `state.status`: the entry is skipped, the collection row's `detail` counts it, the seed source is `incomplete`, and no malformed line is written. Test in Task 3.
- A run interrupted between staging and applying a plan: the rerun applies the staged plan and the files hold each line once. Test in Task 1.
- Two usable baselines on one UTC day: each gets its own collection row, the state table has two rows for that day's metrics, and the ledger adds only what the second showed that the first did not. Test in Task 6.

---

### Task 1: Rows, files and the cursor

**Files:**
- Create: `crates/gazette/src/statistics/mod.rs` (declares `pub mod rows;` and the constants; the rest is filled by later tasks)
- Create: `crates/gazette/src/statistics/rows.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod statistics;`)
- Modify: `crates/gazette/src/ids.rs` (add `impl From<time::Date> for EditionDate`)
- Test: unit tests in `crates/gazette/src/statistics/rows.rs`

**Interfaces:**
- Consumes: `crate::store::{Ref, Store}` (`read_if_present`, `replace`, `list`, `exists`), `crate::ids::EditionDate`, `crate::json::sha256_hex`.
- Produces, in `statistics/mod.rs`:
  - `pub const DIR: &str = "statistics";`
  - `pub const COLLECTIONS: &str = "statistics/collections.jsonl";`
  - `pub const CURSOR: &str = "statistics/cursor.json";`
  - `pub const CODEBOOK_FILE: &str = "statistics/codebook.md";`
- Produces, in `statistics/rows.rs`:
  - `pub enum Status { Ok, Incomplete, Failed }` serialized `"ok"`, `"incomplete"`, `"failed"`; `Clone, Copy, PartialEq, Eq, PartialOrd, Ord` so `Status::Ok < Incomplete < Failed` and a source's status is the maximum over its parts.
  - `pub enum Kind` with the ten variants `RepositoryObserved … IdentityObserved`, each `#[serde(rename = "…")]` to its dotted name; `pub fn Kind::name(self) -> &'static str`; `pub const KINDS: [Kind; 10]`.
  - `pub const METRICS: [&str; 11]` in the order the Global Constraints list them.
  - `pub struct CollectionRow { pub day: EditionDate, pub collected_at: String, pub node: String, pub collector: String, pub codebook: String, pub baseline: Ref, pub previous: Option<Ref>, pub sources: BTreeMap<String, Status>, pub detail: Vec<String> }`
  - `pub struct LedgerRow { pub observed: EditionDate, pub kind: Kind, pub subject: String, pub id: String, pub occurred: Option<String>, pub attributes: BTreeMap<String, serde_json::Value> }`
  - `pub struct StateRow { pub day: EditionDate, pub collected_at: String, pub metric: String, pub scope: String, pub value: Option<u64>, pub status: Status, pub source: String, pub attributes: BTreeMap<String, serde_json::Value> }`
  - `pub struct RepositoryCursor { pub listed: bool, pub heads: BTreeMap<String, String>, pub activity: BTreeMap<String, Ref>, pub tags: BTreeSet<String> }` (`Default`)
  - `pub struct Bookmarks { pub repositories: BTreeMap<String, RepositoryCursor>, pub identities: BTreeSet<String> }` (`Default`)
  - `pub struct Plan { pub collection: Option<CollectionRow>, pub ledger: Vec<LedgerRow>, pub state: Vec<StateRow>, pub after: Bookmarks, pub retire: Option<Ref> }`
  - `pub struct Cursor { pub bookmarks: Bookmarks, pub pending: Option<Plan> }` (`Default`; a plain field, since serde refuses `flatten` beside `deny_unknown_fields`)
  - All row and cursor types derive `Clone, Debug, PartialEq, Serialize, Deserialize` with `#[serde(deny_unknown_fields)]`.
  - `pub fn month_file(table: &str, date: &EditionDate) -> Result<Ref>` → `statistics/<table>/YYYY-MM.jsonl`.
  - `pub fn lines<T: Serialize>(rows: &[T]) -> Vec<u8>`: each row as compact `serde_json::to_vec` followed by `\n`.
  - `pub fn append_once(store: &Store, file: &Ref, block: &[u8]) -> Result<()>`: reads the file (absent is empty); returns without writing when the bytes already end with `block`; otherwise writes existing bytes plus `block` with `store.replace`.
  - `pub fn read_rows<T: DeserializeOwned>(store: &Store, file: &Ref) -> Result<Vec<T>>`: absent file is empty; each non-empty line parsed, an error names the file.
  - `pub fn read_table<T: DeserializeOwned>(store: &Store, table: &str) -> Result<Vec<T>>`: every `.jsonl` under `statistics/<table>/` in name order, concatenated.
  - `pub fn load_cursor(store: &Store) -> Result<Cursor>` (absent is `Cursor::default()`), `pub fn save_cursor(store: &Store, cursor: &Cursor) -> Result<()>` (pretty JSON through `store.replace_json`).
  - `pub fn stage(store: &Store, cursor: &mut Cursor, plan: Plan) -> Result<()>`: sets `pending`, saves.
  - `pub fn apply(store: &Store, cursor: &mut Cursor) -> Result<()>`: with no `pending` returns; otherwise appends the ledger rows grouped by `month_file("ledger", observed)`, the state rows grouped by `month_file("state", day)`, the collection row to `COLLECTIONS`, each through `append_once`; then sets `bookmarks = after`, `pending = None`, saves; then removes the `retire` file when it exists (`fs::remove_file` on `store.path`, `NotFound` ignored).
- `EditionDate: From<time::Date>` so a UTC date becomes an edition date.

- [ ] **Step 1: Write the failing tests** in `rows.rs` under `#[cfg(test)]`, with a `tempfile::tempdir()` store:

```rust
#[test]
fn rows_serialize_with_their_keys_in_order() {
    let row = LedgerRow { observed: "2026-10-22".parse().unwrap(), kind: Kind::CommitObserved,
        subject: "rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW".into(), id: "b160ed9".into(),
        occurred: Some("2026-10-21T18:02:40+00:00".into()),
        attributes: BTreeMap::from([("head".to_string(), json!("refs/heads/main"))]) };
    assert_eq!(String::from_utf8(lines(&[row])).unwrap(),
        "{\"observed\":\"2026-10-22\",\"kind\":\"commit.observed\",\"subject\":\"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW\",\"id\":\"b160ed9\",\"occurred\":\"2026-10-21T18:02:40+00:00\",\"attributes\":{\"head\":\"refs/heads/main\"}}\n");
    assert_eq!(serde_json::to_string(&Status::Incomplete).unwrap(), "\"incomplete\"");
    assert!(Status::Ok < Status::Incomplete && Status::Incomplete < Status::Failed);
    assert_eq!(KINDS.iter().map(|kind| kind.name()).collect::<Vec<_>>()[0], "repository.observed");
    assert_eq!(METRICS.len(), 11);
    assert_eq!(month_file("ledger", &"2026-10-22".parse().unwrap()).unwrap().as_str(), "statistics/ledger/2026-10.jsonl");
}

#[test]
fn a_block_is_appended_once() {
    // append "a\n" twice, then "b\n": file is "a\nb\n"; read_rows of Value gives two rows
}

#[test]
fn a_staged_plan_applies_once_and_moves_the_bookmarks() {
    // stage a Plan with one collection row, one ledger row, one state row and `after` holding one repository;
    // apply twice; assert COLLECTIONS, statistics/ledger/2026-10.jsonl and statistics/state/2026-10.jsonl each hold one line,
    // load_cursor(store).pending is None and bookmarks == after; a Plan with retire naming an existing file removes it.
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette statistics::rows`
Expected: compile error, `statistics` module not found.

- [ ] **Step 3: Implement `rows.rs`, the constants in `mod.rs`, `pub mod statistics;` and `From<time::Date> for EditionDate`**

`month_file` formats `{:04}-{:02}` from `date.date().year()` and `u8::from(month())`. `apply` groups with a `BTreeMap<Ref, Vec<u8>>` so one file receives one block per plan.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette statistics::rows`
Expected: 3 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics crates/gazette/src/lib.rs crates/gazette/src/ids.rs
git commit -m "Keep the statistics record's rows, files and cursor"
```

---

### Task 2: The codebook

**Files:**
- Create: `crates/gazette/src/statistics/codebook.md`
- Modify: `crates/gazette/src/statistics/mod.rs`
- Test: unit tests in `crates/gazette/src/statistics/mod.rs`

Use the `weforge:documentation` skill for the codebook text. The codebook is read by a language model with a shell, months or years from now, who has never seen Gazette.

**Interfaces:**
- Produces: `pub const CODEBOOK: &str = include_str!("codebook.md");`, `pub fn codebook_hash() -> String` → `"sha256:" + sha256_hex(CODEBOOK.as_bytes())`, `pub fn write_codebook(store: &Store) -> Result<()>` replacing `CODEBOOK_FILE` when its bytes differ from `CODEBOOK` (absent counts as different).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_codebook_defines_every_name_and_is_written_when_its_text_differs() {
    for kind in rows::KINDS { assert!(CODEBOOK.contains(kind.name()), "{}", kind.name()); }
    for metric in rows::METRICS { assert!(CODEBOOK.contains(metric), "{metric}"); }
    for word in ["DuckDB", "cursor.json", "collections.jsonl", "observed", "occurred", "collected_at",
                 "imported_from", "2026-10-21", "ok", "incomplete", "failed"] {
        assert!(CODEBOOK.contains(word), "{word}");
    }
    assert!(codebook_hash().starts_with("sha256:") && codebook_hash().len() == 71);
    // in a temp store: write_codebook; file == CODEBOOK; overwrite the file with "stale"; write_codebook; file == CODEBOOK again
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p gazette statistics::tests::the_codebook`
Expected: FAIL, `CODEBOOK` not found.

- [ ] **Step 3: Write `codebook.md`**

In this order, as the spec requires:

1. What the record is: Gazette's daily observation of the WeForge seed and site, in the newsroom's `statistics/` directory; copy the directory and it is still the record; one DuckDB example, the spec's query over `ledger/*.jsonl`.
2. The files: `collections.jsonl`, `ledger/YYYY-MM.jsonl` by month of `observed`, `state/YYYY-MM.jsonl` by month of `day`, `codebook.md`, and `cursor.json`, which is the collector's bookmark and which an analyst ignores.
3. Each table's fields in order with types: the collection row (`day`, `collected_at`, `node`, `collector`, `codebook`, `baseline`, `previous`, `sources`, `detail`), the ledger row (`observed`, `kind`, `subject`, `id`, `occurred`, `attributes`), the state row (`day`, `collected_at`, `metric`, `scope`, `value`, `status`, `source`, `attributes`). Say that `subject` is the repository ID for repository, commit, patch, issue and tag rows and the seed's node ID for identity rows; that `id` is the commit SHA, patch or issue ID, tag name, repository ID or DID; that `observed` and `day` are collection days and `occurred` is the item's own time; that `collected_at` is when the rows were written; that a day with two collections has two state rows per metric and the later `collected_at` is the later observation.
4. Each ledger kind: definition, what `occurred` holds, the attributes, source, introduced 2026-10-21. The attributes are: `repository.observed` `name`, `default_branch`, `visibility`, `delegates` (a list of DIDs); `commit.observed` `author_name`, `author_email`, `head`; `patch.observed` and `issue.observed` `state`; `patch.changed` and `issue.changed` `from`, `to`; `tag.observed` `target`; `identity.observed` `alias`, `repository`.
5. Each state metric: definition, unit, scope (the seed's node ID, a repository ID, or the configured site URL), source, introduced 2026-10-21. `site.*` rows carry `generated_at` from the site's `stats.json`; rows imported from the earlier series carry `imported_from`.
6. `status`: `ok` has a value; `incomplete` has a value with a known gap behind it, named in the collection row's `detail`; `failed` has `null`. Every metric gets a row in every collection that reads its source; an absent row means no collection ran.
7. The rules: a name is never redefined, a changed definition is a new name and the old is retired here with a pointer; the arrival-day rule (an item counts on the day Gazette first saw it, so what was already on the seed when the record began falls on the record's first day); the fork rule (a commit in two repositories has two rows); the limitations in the spec's "Limitations stated up front", including author name and email as git holds them.

Follow the publisher's writing rules: describe the thing from the thing, no category-true sentences, no negative lists, no rhetorical questions.

- [ ] **Step 4: Implement `codebook_hash` and `write_codebook`; run the test**

Run: `cargo test -p gazette statistics::tests::the_codebook`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics
git commit -m "Write the statistics codebook into the record"
```

---

### Task 3: Reading the seed's listing and activity pages

**Files:**
- Create: `crates/gazette/src/statistics/reading.rs` (declare `pub(crate) mod reading;` in `mod.rs`)
- Modify: `crates/gazette/src/observe/mod.rs` (make `listed_counts` `pub(crate)`)
- Modify: `crates/gazette-fakes/src/seed.rs`
- Test: `crates/gazette/tests/statistics.rs` (new; `mod support;` like the other suites)

**Interfaces:**
- Consumes: `observe::{Baseline, Activity, valid_rid, listed_counts}`, `Store`.
- Produces, in `reading.rs`:
  - `pub struct Delegate { pub id: String, pub alias: Option<String> }`
  - `pub struct Listed { pub rid: String, pub name: Option<String>, pub default_branch: Option<String>, pub visibility: Option<String>, pub delegates: Vec<Delegate>, pub seeding: Option<u64>, pub issues: Option<u64>, pub patches: Option<u64> }`
  - `pub fn listing(store: &Store, baseline: &Baseline) -> Result<BTreeMap<String, Listed>>`: reads every response whose `url` starts with `{seed.base_url}/api/v1/repos?` and whose `status` is 200, parses the array, keeps each object whose `rid` passes `valid_rid`, first entry per rid. `name` is `payloads/xyz.radicle.project/data/name` or the top-level `name`; `default_branch` is `payloads/xyz.radicle.project/data/defaultBranch` as `refs/heads/<name>`; `visibility` is `visibility/type`; `delegates` are the `delegates` array's objects (`id`, `alias`) or strings (a bare DID); `seeding` is `seeding` as u64; `issues` and `patches` are the first value of `listed_counts(item, kind)`.
  - `pub struct Item { pub id: String, pub state: String, pub occurred: Option<String> }`
  - `pub struct Items { pub items: Vec<Item>, pub skipped: usize }`
  - `pub fn activity_items(store: &Store, kind: &str, activity: &Activity) -> Result<Items>`: for each SHA in `activity.responses` reads `evidence/<sha>` as a JSON array; `id` is the entry's `id` string, `state` its `state/status` string; `occurred` is the least `timestamp` (seconds) among `discussion[*]` for `issues` and `revisions[*]` for `patches`, as RFC 3339 UTC with whole seconds, `None` when there is none; an entry without `id` or `state/status` adds one to `skipped`.
- Fake seed (`gazette-fakes/src/seed.rs`): `pub const DELEGATE: &str = "did:key:z6MkFixtureDelegateIdentity";` `listing(rid, head)` returns `{"rid", "seeding": 3, "visibility": {"type": "public"}, "delegates": [{"id": DELEGATE, "alias": "fixture"}], "payloads": {"xyz.radicle.project": {"data": {"name": "fixture", "defaultBranch": "main"}}}, "refs": {"refs": {"refs/heads/main": head}}}`. In `answer`, the `/api/v1/repos` page is served with `payloads/xyz.radicle.project/meta/<kind>` set to `{"open": n}` for each entry that reports no `<kind>` count in either place, where `n` is the number of items across `state.activity["<rid>/<kind>"]` pages (0 when absent), so the listed counts agree with the pages.

- [ ] **Step 1: Write the failing tests** in `tests/statistics.rs`:

```rust
#[test]
fn the_listing_and_activity_pages_are_read_from_the_baselines_evidence() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.activity.insert(format!("{RID}/issues"), vec![json!([
            {"id": "11".repeat(20), "state": {"status": "open"}, "discussion": [{"timestamp": 1792074359}, {"timestamp": 1792074000}]},
            {"title": "no id"}
        ])]);
        state.activity.insert(format!("{RID}/patches"), vec![json!([
            {"id": "22".repeat(20), "state": {"status": "merged"}, "revisions": [{"timestamp": 1792140921}]}
        ])]);
    });
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let reference = observe::capture(&config, store, &client()).unwrap();
    let baseline = observe::read_baseline(store, &reference).unwrap();
    let listed = reading::listing(store, &baseline).unwrap();
    let repo = &listed[RID];
    assert_eq!(repo.name.as_deref(), Some("fixture"));
    assert_eq!(repo.default_branch.as_deref(), Some("refs/heads/main"));
    assert_eq!(repo.visibility.as_deref(), Some("public"));
    assert_eq!(repo.delegates[0].id, DELEGATE);
    assert_eq!((repo.seeding, repo.issues, repo.patches), (Some(3), Some(2), Some(1)));
    let issues = reading::activity_items(store, "issues", &baseline.manifest.repositories[RID].activity["issues"]).unwrap();
    assert_eq!(issues.skipped, 1);
    assert_eq!(issues.items[0].occurred.as_deref(), Some("2026-10-15T14:20:00Z"));  // the least timestamp, 1792074000
    assert_eq!(issues.items[0].state, "open");
    let patches = reading::activity_items(store, "patches", &baseline.manifest.repositories[RID].activity["patches"]).unwrap();
    assert_eq!(patches.items[0].state, "merged");
}
```

`tests/statistics.rs` defines its own helpers, as `tests/observation.rs` does: `fn open(world: &World) -> (Config, Newsroom)` (`world.config()` and `Newsroom::open_or_found`) and `fn client() -> reqwest::blocking::Client` (`gazette::http::client().unwrap()`). The guarantee suite is an external crate, so declare `pub mod reading;` and `pub mod planning;` under `gazette::statistics`.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p gazette --test statistics`
Expected: compile error, `reading` not found.

- [ ] **Step 3: Implement `reading.rs` (listing and activity items), `pub(crate) fn listed_counts`, and the fake seed's listing and meta counts**

- [ ] **Step 4: Run the test and the observation suite**

Run: `cargo test -p gazette --test statistics --test observation --test capture`
Expected: all pass. The meta counts the fake injects agree with its pages, so `disagreements_and_missing_activity_are_recorded_as_gaps` still finds its `listed: 2, returned: 0` mismatch from the top-level count that test sets.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics crates/gazette/src/observe/mod.rs crates/gazette-fakes/src/seed.rs crates/gazette/tests/statistics.rs
git commit -m "Read repository attributes, patches and issues from the baseline's evidence"
```

---

### Task 4: New commits from a mirror

**Files:**
- Modify: `crates/gazette/src/statistics/reading.rs`
- Test: `crates/gazette/tests/statistics.rs`

**Interfaces:**
- Consumes: `crate::git::git`.
- Produces:
  - `pub struct NewCommit { pub sha: String, pub author_name: String, pub author_email: String, pub authored_at: String, pub head: String }`
  - `pub fn new_commits(mirror: &Path, heads: &[(String, String)], exclude: &[String]) -> Result<Vec<NewCommit>>`: `heads` are `(ref name, commit)` in the order to attribute from; `exclude` are commits already written. Drops from `exclude` every commit `git rev-parse --verify --quiet --end-of-options <sha>^{commit}` rejects. Fails with an error naming the head when a head's commit is missing from the mirror. For each head in order runs `git log --format=%H%x00%an%x00%ae%x00%aI --end-of-options <commit> ^<excluded…> --`, adds its commits with `head` set to the ref name, then adds that head's commit to the exclusions for the following heads. Author fields are `%an` and `%ae`, as git holds them.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn new_commits_are_listed_from_the_heads_once_and_a_vanished_exclusion_is_dropped() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let second = world.seed.commit(RID);
    let (config, newsroom) = open(&world);
    observe::capture(&config, newsroom.store(), &client()).unwrap();
    let mirror = world.newsroom.join("sources").join(RID);
    let main = ("refs/heads/main".to_string(), second.clone());
    let all = reading::new_commits(&mirror, &[main.clone()], &[]).unwrap();
    assert_eq!(all.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(), [second.as_str(), first.as_str()]);
    assert_eq!((all[0].author_name.as_str(), all[0].author_email.as_str(), all[0].head.as_str()), ("Fixture", "fixture@example.invalid", "refs/heads/main"));
    assert!(all[0].authored_at.starts_with("20"));
    let since = reading::new_commits(&mirror, &[main.clone()], &[first.clone()]).unwrap();
    assert_eq!(since.len(), 1);
    let gone = reading::new_commits(&mirror, &[main.clone()], &["0".repeat(40)]).unwrap();
    assert_eq!(gone.len(), 2);
    let twice = reading::new_commits(&mirror, &[main.clone(), ("refs/heads/other".into(), second.clone())], &[]).unwrap();
    assert_eq!(twice.len(), 2, "a commit reachable from two heads is listed under the first");
    assert!(reading::new_commits(&mirror, &[("refs/heads/x".into(), "1".repeat(40))], &[]).is_err());
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p gazette --test statistics new_commits`
Expected: compile error, `new_commits` not found.

- [ ] **Step 3: Implement `new_commits`**

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p gazette --test statistics new_commits`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics/reading.rs crates/gazette/tests/statistics.rs
git commit -m "List a mirror's commits since the heads the record covers"
```

---

### Task 5: Planning one baseline's rows

**Files:**
- Create: `crates/gazette/src/statistics/planning.rs` (declare `pub mod planning;` in `mod.rs`)
- Test: `crates/gazette/tests/statistics.rs`

**Interfaces:**
- Consumes: Tasks 1 to 4; `observe::{Baseline, RetrievalOutcome}`; `collect::Statistics`.
- Produces:
  - `pub struct SiteFigures { pub statistics: Option<Statistics>, pub problem: Option<String> }` with `pub fn of(site: Option<&SiteCapture>) -> Self`: what the day's site capture gave, `problem` being the first `SiteCapture.problems` line that mentions `stats.json`, or `"stats.json unavailable"` when the capture is absent.
  - `pub struct Context<'a> { pub day: EditionDate, pub collected_at: String, pub site_url: &'a str, pub previous: Option<Ref>, pub site: Option<SiteFigures>, pub replayed: bool }`
  - `pub fn plan(store: &Store, context: &Context<'_>, reference: &Ref, baseline: &Baseline, before: &Bookmarks) -> Result<Plan>`

The plan's content:

- **Listed repositories** are those in `baseline.manifest.repositories` whose `membership.listing` is true. `listing(store, baseline)` gives their attributes. Ledger rows are emitted per listed repository in rid order, each repository's in this order: its repository row, its identities, its tags, its commits, its issues, its patches; the withdrawn rows come last.
- **Repository rows.** A listed rid without a bookmark: `repository.observed` with attributes `name`, `default_branch`, `visibility`, `delegates` (the DIDs as a JSON array). A listed rid whose bookmark has `listed: false`: `repository.returned`. A bookmarked rid with `listed: true` that is not listed now: `repository.withdrawn`. `subject` and `id` are the rid; `occurred` null.
- **Identities.** For each delegate DID of a listed repository, in rid order then delegate order, not in `before.identities`: `identity.observed` with `subject` the node ID, `id` the DID, attributes `alias` (null when none) and `repository`.
- **Tags.** For each listed repository with a fetched mirror, each name in `retrieval.tags` not in the bookmark's `tags`: `tag.observed`, `id` the tag name, attribute `target` the object.
- **Commits.** For each listed repository whose `retrieval.outcome` is not `Failed`: heads are `retrieval.heads` ordered with the listing's `default_branch` first, then by name; exclusions are the bookmark's `heads` values; `new_commits` gives the rows: `commit.observed`, `id` the SHA, `occurred` the author date, attributes `author_name`, `author_email`, `head`. The bookmark's `heads` become `retrieval.heads`. A repository whose retrieval failed, or whose `new_commits` fails, writes no commit rows, keeps its bookmark heads, and adds the detail `mirrors <rid>: <error or retrieval error>`.
- **Patches and issues.** For each listed repository and each kind in `["issues", "patches"]` whose `activity.complete` is true: current items from `activity_items`; previous items from the bookmark's `activity[kind]` baseline (read with `observe::read_baseline`, then `activity_items` over its `activity[kind]`), empty when there is none. An id not in previous: `<kind>.observed` (singular: `issue.observed`, `patch.observed`) with attribute `state` and `occurred` the item's time. An id in both with a different state: `<kind>.changed` with attributes `from`, `to`. The bookmark's `activity[kind]` becomes this baseline's reference. Skipped entries add the detail `seed <rid> <kind>: <n> entries without an id or state were skipped`. A kind whose `activity.complete` is false writes nothing for it, keeps the bookmark, and adds the detail `seed <rid> <kind>: listing incomplete`.
- **Bookmarks after:** every listed rid has `listed: true`; a withdrawn rid keeps its entry with `listed: false`; identities and tags grow.
- **State rows** (all with `collected_at` and `day` from the context, `source` `"seed listing"`, scope the node ID unless said):
  - `seed.repositories`: the count of listed rids, `ok`.
  - `seed.identities`: distinct delegate DIDs across listed rids, `ok`.
  - `seed.issues` and `seed.patches`: the sum of the listing's counts; `ok` when every listed repository reports one, else `incomplete` with the partial sum and the detail `seed <rid>: no <kind> count listed`.
  - `seed.seeders`, scope the rid, one row per listed rid: `ok` with `seeding`, or `failed` with null and the detail `seed <rid>: no seeding count listed`.
  - With `context.site` present: the six `site.*` rows with scope `context.site_url`, `source` `"site capture"`, attributes `{"generated_at": …}` and `ok` when `statistics` is present; otherwise all six `failed` with null and one detail `site: <problem>`.
- **Sources:** `seed` is the maximum of `Ok` and `Incomplete` for any skipped entry or incomplete kind; `mirrors` is `Ok` when every listed repository's commits were written, `Failed` when there were listed repositories and none were, else `Incomplete`; `site` only when `context.site` is present: `Ok` or `Failed`.
- **The collection row:** `day`, `collected_at`, `node` from `manifest.seed.node_id`, `collector` `format!("gazette {}", env!("CARGO_PKG_VERSION"))`, `codebook` from `codebook_hash()`, `baseline` the reference, `previous` from the context, `sources`, `detail` with `"replayed"` first when `context.replayed`.
- `retire` is `None`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_first_plan_observes_everything_the_seed_lists_and_a_second_adds_only_what_is_new() {
    // publish RID with one issue (open) and one patch (open); tag it "v1"; capture; plan with Bookmarks::default() and a site
    //   with statistics present → ledger kinds, in order: repository.observed, identity.observed, tag.observed, commit.observed,
    //   issue.observed, patch.observed; state has 4 seed rows + 1 seed.seeders (value 3) + 6 site.* ok rows;
    //   sources == {seed: ok, mirrors: ok, site: ok}; collection.collector starts with "gazette ".
    // apply the bookmarks (plan.after); commit once; change the issue's state to closed; capture again; plan again →
    //   ledger is exactly one commit.observed (the new SHA) and one issue.changed {from: open, to: closed}.
}

#[test]
fn a_withdrawn_repository_is_recorded_and_returns() {
    // after a first plan, empty state.listing[0] (keep inventory and policies); capture; plan → ledger has repository.withdrawn,
    //   seed.repositories value 0; restore the listing; capture; plan → repository.returned and no commit rows.
}

#[test]
fn a_failed_mirror_keeps_its_heads_and_the_next_plan_writes_the_commits_once() {
    // first plan applied; commit twice; state.failing.push(format!("/{RID}.git/info/refs")); capture; plan →
    //   no commit rows, sources.mirrors == failed, detail names RID, after.repositories[RID].heads unchanged;
    //   clear failing; capture; plan with those bookmarks → exactly the two new SHAs.
}

#[test]
fn missing_counts_and_statistics_are_failed_rows_with_a_reason() {
    // remove "seeding" from the fake listing entry via state.listing[0][0].as_object_mut().remove("seeding"); give RID an
    //   issues page holding one entry without an id; capture;
    //   plan with site: Some(SiteFigures { statistics: None, problem: Some("stats.json returned HTTP 503".into()) }) →
    //   the seed.seeders row has value None and status Failed; six site.* rows have value None and status Failed;
    //   detail contains "seed <RID>: no seeding count listed", "seed <RID> issues: 1 entries without an id or state were skipped"
    //   and "site: stats.json returned HTTP 503"; sources == {seed: incomplete, mirrors: ok, site: failed}.
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test statistics plan`
Expected: compile error, `planning` not found.

- [ ] **Step 3: Implement `planning.rs`**

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette --test statistics`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics crates/gazette/tests/statistics.rs
git commit -m "Plan a baseline's first observations and levels against the cursor"
```

---

### Task 6: The run: codebook, pending plans, the import and every uncovered baseline

**Files:**
- Modify: `crates/gazette/src/statistics/mod.rs`
- Test: `crates/gazette/tests/statistics.rs`

**Interfaces:**
- Consumes: Tasks 1 to 5; `observe::{baselines, read_baseline}`; `collect::{SiteCapture, Statistics}`.
- Produces: `pub fn run(store: &Store, site_url: &str, date: &EditionDate, own: &Ref, site: Option<&SiteCapture>) -> Result<Vec<String>>`, returning the lines to print on standard error, one per `failed` source of each collection made (`"<source>: <detail>"`, the detail being the matching line of the collection row).

The run, in order:

1. `write_codebook(store)`.
2. `load_cursor`, then `apply` any pending plan.
3. If `statistics.jsonl` exists at the newsroom root: read its lines (`{"date", "generated_at", "identities", …}`, the shape `collect::Statistics` flattened beside `date`), build six `site.*` state rows per line with `day` the line's date, `collected_at` now, scope `site_url`, `source` `"site capture"`, `ok`, attributes `{"generated_at": …, "imported_from": "statistics.jsonl"}`; stage a `Plan { collection: None, ledger: [], state, after: bookmarks.clone(), retire: Some(Ref::new("statistics.jsonl")) }` and apply it.
4. Covered baselines: the `baseline` of every row in `COLLECTIONS`. Candidates: every `observe::baselines(store)` reference not covered whose `read_baseline` manifest is `usable`, sorted by `(manifest.ended_at, reference)`.
5. For each candidate: `previous` is the `baseline` of the last row in `COLLECTIONS` (the one just applied for the next); `replayed` is `reference != own`; `day` is `*date` when `reference == own`, else `EditionDate::from(ended_at.to_offset(UtcOffset::UTC).date())`; `site` is `Some(SiteFigures::from(site))` only when `reference == own`; `collected_at` is now, RFC 3339 UTC with whole seconds. `plan`, `stage`, `apply`.
6. Collect the failure lines and return them.

`collected_at` formatting: `OffsetDateTime::now_utc().replace_nanosecond(0).format(&Rfc3339)`; put it in `pub(crate) fn now() -> String` in `mod.rs`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_first_run_replays_every_usable_baseline_in_order_and_imports_the_series() {
    // publish RID; capture A; commit; capture B; write newsroom/statistics.jsonl with two lines dated 2026-10-18 and 2026-10-19
    //   (the shape {"date":"2026-10-18","generated_at":"2026-10-18T00:00:00Z","identities":1,"repositories":1,"issues":0,"commits":5,"patches":0,"releases":0});
    //   capture_site into days/2026-10-20; run(store, site_url, 2026-10-20, &B, Some(&site)).
    // assert: statistics/codebook.md == CODEBOOK; collections.jsonl has 2 rows, [A, B] in order, A.detail starts with "replayed",
    //   A.day is today's UTC date, B.day == 2026-10-20, B.previous == Some(A), A.sources has no "site" key, B.sources["site"] == ok;
    //   state rows for 2026-10-18 and 2026-10-19 carry imported_from and status ok; statistics.jsonl is gone;
    //   ledger has exactly 2 commit.observed rows across both collections; cursor.json pending is null.
}

#[test]
fn a_second_run_appends_and_changes_no_earlier_line() {
    // after a run, snapshot the bytes of every file under statistics/ except cursor.json; commit; capture C; run again;
    //   each earlier file's bytes are a prefix of its new bytes; collections.jsonl has one more row; running a third time with no
    //   new baseline changes no file but cursor.json's bytes stay equal too.
}

#[test]
fn an_uncovered_baseline_from_an_unfinished_day_is_caught_up_by_the_next_run() {
    // capture A; run for day 1 with A; capture B (no run; a day that was abandoned); commit; capture C; run for day 2 with C →
    //   collections are [A, B, C]; B.detail starts with "replayed"; the commit appears once in the ledger.
}

#[test]
fn two_usable_baselines_on_one_day_each_get_a_collection_and_the_ledger_grows_once() {
    // capture A and B back to back with no change between; run for today's UTC date with B → two collection rows, A replayed
    //   and B the day's own, both with today's day; state has two seed.repositories rows for that day;
    //   ledger has one repository.observed and one commit.observed in total.
}

#[test]
fn an_interrupted_apply_finishes_on_the_next_run_without_duplicates() {
    // capture A; build the cursor by hand: load_cursor, stage a plan (from planning::plan for A) without applying; run →
    //   collections.jsonl has A once, ledger rows once, pending is null.
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test statistics run`
Expected: compile error, `run` not found.

- [ ] **Step 3: Implement `run` and `now`**

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p gazette --test statistics`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/statistics crates/gazette/tests/statistics.rs
git commit -m "Cover every usable baseline once, in order, and import the earlier figures"
```

---

### Task 7: The published figures read from the record, and the collect step wired

**Files:**
- Create: `crates/gazette/src/statistics/series.rs` (declare `pub mod series;` and re-export in `mod.rs`: `pub use series::{DAY_SERIES, previous_statistics, site_series, write_day_series};`)
- Modify: `crates/gazette/src/collect.rs` (remove `SERIES`, `StatisticsLine`, `statistics_lines`, `append_statistics`, `previous_statistics`; `changes` calls `crate::statistics::previous_statistics`; module doc says the collect module keeps the day's statistics, pages, commit changes and portable captures)
- Modify: `crates/gazette/src/day/collecting.rs`
- Modify: `crates/gazette/src/day/finishing.rs:540` (`collect::previous_statistics` → `statistics::previous_statistics`)
- Modify: `crates/gazette/src/day/observing.rs:43-46`, `crates/gazette/src/day/standards.rs:149-151`
- Modify: `crates/gazette/tests/support/mod.rs:330-341` (`statistics_dates`)
- Modify: `crates/gazette/tests/capture.rs` (the two tests that call `append_statistics`/`previous_statistics`/`SERIES`), `crates/gazette/tests/day.rs:114`
- Test: `crates/gazette/tests/statistics.rs`, the existing suites

**Interfaces:**
- Produces, in `series.rs`:
  - `pub const DAY_SERIES: &str = "statistics.jsonl";` (the file name inside `days/<date>/`)
  - `pub fn site_series(store: &Store) -> Result<Vec<(EditionDate, Statistics)>>`: reads `read_table::<StateRow>(store, "state")`, keeps rows whose `metric` starts with `site.` and whose `status` is `Ok`, groups by `day`, keeps for each metric the row with the greatest `collected_at`, and returns the days that have all six, ascending, each as a `Statistics` whose `generated_at` is the `site.identities` row's attribute.
  - `pub fn previous_statistics(store: &Store, date: &EditionDate) -> Result<Option<(EditionDate, Statistics)>>`: the last of `site_series` with `day < *date`.
  - `pub fn write_day_series(store: &Store, date: &EditionDate) -> Result<Option<Ref>>`: writes `days/<date>/statistics.jsonl` with one line per `site_series` entry in the shape `{"date": …, "generated_at": …, "identities": …, "repositories": …, "issues": …, "commits": …, "patches": …, "releases": …}` through `store.replace`, returning the reference; returns `None` and writes nothing when the series is empty.
- `collecting.rs`, after `Checkpoint::Captured` and before `collect::changes`:

```rust
let capture = site.as_ref().map(|site| store.read_json::<SiteCapture>(site)).transpose()?;
let statistics = capture.as_ref().and_then(|site| site.statistics.clone());
match statistics::run(&store, &day.config.site_url, &date, &baseline, capture.as_ref()) {
    Ok(lines) => for line in lines { eprintln!("gazette: statistics: {line}"); },
    Err(error) => eprintln!("gazette: statistics: {error}"),
}
statistics::write_day_series(&store, &date)?;
let changes = collect::changes(&store, &baseline, statistics.as_ref(), &date)?;
```

  and the `append_statistics` call is removed. `Done::Collect.statistics` keeps the day's `Statistics`.
- `observing.rs`: the input `statistics series` is `day.at(&day_dir(&day.date)?.join(DAY_SERIES)?)` when that file exists. `standards.rs`: `"statistics"` is that path or `Value::Null` on the same condition.
- `World::statistics_dates()` returns the distinct `day` values, in file order, of rows in `statistics/state/*.jsonl` whose `metric` is `site.identities` and whose `status` is `ok`.

- [ ] **Step 1: Write the failing tests** in `tests/statistics.rs`:

```rust
#[test]
fn the_published_figures_are_read_from_the_state_table_by_the_latest_earlier_day() {
    // write statistics/state/2026-10.jsonl by hand with six ok site.* rows for 2026-10-14, 2026-10-12 and 2026-10-16, two
    //   collections on 2026-10-14 (the later collected_at has commits 9000), and a 2026-10-13 day missing site.releases;
    // site_series gives days [12, 14, 16] with 14's commits == 9000; previous_statistics(2026-10-15) is 2026-10-14;
    //   previous_statistics(2026-10-12) is None; write_day_series(2026-10-15) writes three lines whose first is
    //   {"date":"2026-10-12",...} with the key order date, generated_at, identities, repositories, issues, commits, patches, releases.
}
```

Update `tests/capture.rs`: in `the_collector_keeps_statistics_pages_and_changes_for_the_day`, drop the `append_statistics`, `SERIES` line and `previous_statistics` assertions (the `changes.statistics.unwrap().previous.is_none()` assertion stays); rename `initial_heads_have_commits_and_the_series_uses_the_latest_earlier_date` to `initial_heads_have_commits` and drop its series half. In `tests/day.rs:114`, replace the `statistics.jsonl` line count with: `statistics/collections.jsonl` has one line, `statistics/codebook.md` exists, and `world.statistics_dates() == [DATE]`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test statistics figures`
Expected: compile error, `series` not found.

- [ ] **Step 3: Implement `series.rs`, wire `collecting.rs`, `finishing.rs`, `observing.rs`, `standards.rs`, remove the old series from `collect.rs`, update `World::statistics_dates`**

- [ ] **Step 4: Run the whole suite**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass; `tests/handovers.rs:309` still sees a path ending in `statistics.jsonl`; `tests/corrections.rs:42` and `tests/recovery.rs:183` pass with the new `statistics_dates`.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src crates/gazette/tests
git commit -m "Read WeForge's published figures from the statistics record"
```

---

### Task 8: The day end to end, and the documentation

**Files:**
- Test: `crates/gazette/tests/day.rs`
- Modify: `docs/operations.md` (the newsroom layout table), `docs/gazette-newsroom-design.md:56`, `crates/gazette/src/newsroom.rs:16-18` (the `LAYOUT` comment)

Use the `weforge:documentation` skill for the docs.

- [ ] **Step 1: Write the failing day tests**

```rust
#[test]
fn a_day_without_published_statistics_publishes_and_records_six_failed_rows() {
    let world = World::new();
    world.site.set_statistics(json!({"invalid": true}));
    let output = world.day(DATE);
    succeeded(&output);
    assert!(stderr(&output).contains("gazette: statistics: site: "), "{}", stderr(&output));
    assert!(!text(&world, "index.html").contains("WeForge by the numbers"));
    let state = fs::read_to_string(world.newsroom.join("statistics/state/2026-10.jsonl")).unwrap();
    let failed: Vec<Value> = state.lines().map(|l| serde_json::from_str(l).unwrap())
        .filter(|row| row["status"] == "failed").collect();
    assert_eq!(failed.len(), 6);
    assert!(failed.iter().all(|row| row["value"].is_null() && row["metric"].as_str().unwrap().starts_with("site.")));
    let collection: Value = serde_json::from_str(fs::read_to_string(world.newsroom.join("statistics/collections.jsonl")).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(collection["sources"]["site"], "failed");
    assert!(collection["detail"].as_array().unwrap().iter().any(|d| d.as_str().unwrap().starts_with("site: ")));
}

#[test]
fn a_second_day_appends_to_the_record_and_changes_no_earlier_line() {
    // succeeded(day DATE); read every file under statistics/ except cursor.json into a map; succeeded(day NEXT);
    //   every earlier file's bytes are a prefix of the new bytes; collections.jsonl has 2 lines; the dated page of NEXT holds
    //   "Change since" and "October 15, 2026" in its snapshot table (the previous day comes from the record).
}
```

Also extend `a_day_collects_observes_confers_reports_writes_checks_finishes_presses_and_reviews` with: the ledger holds a `repository.observed` row for every repository the fake seed lists (`RID`-shaped ids; count equals the baseline's listed repositories), and a state row exists for every name in `gazette::statistics::rows::METRICS`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p gazette --test day statistics`
Expected: the new tests fail only if Task 7 left a gap; otherwise they pass, which confirms the wiring. Either way continue.

- [ ] **Step 3: Update the documentation**

- `docs/operations.md`: replace the `statistics.jsonl` row of the layout table with `statistics/` — "The statistics record: `codebook.md`, `collections.jsonl`, monthly `ledger/` and `state/` tables, and the collector's `cursor.json`. Append-only; copy the directory to analyse it." Add one paragraph under Retention: the record is part of the newsroom the backup carries, the codebook inside it says how to read it, and a `gazette: statistics:` line on standard error names a source the collection could not read while the day went on.
- `docs/gazette-newsroom-design.md:56`: "The statistics record under `statistics/` gains a collection for the baseline: first observations in the ledger, levels in the state table, and the day's published counts beside them."
- `crates/gazette/src/newsroom.rs:16-18`: the comment names `notebook.md` and `statistics/` as appearing when first written.
- Check `README.md:72` and `docs/gazette-design.md:70` still read true (they name "statistics" and "the statistics series" generically; leave them unless a sentence now misleads).

- [ ] **Step 4: Run everything**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass.

- [ ] **Step 5: Check the record's shape as an analyst would**

Run, against a newsroom a test left behind or one made with `World` in a scratch test: `python3 -I -c 'import json,sys,glob; [json.loads(l) for f in glob.glob(sys.argv[1]+"/statistics/**/*.jsonl", recursive=True) for l in open(f) if l.strip()]; print("ok")' <newsroom>`
Expected: `ok`. DuckDB is not installed on this machine; the spec's DuckDB query is verified by hand on a machine that has it, after the patch lands, and that step is noted in the ship report.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/tests/day.rs docs/operations.md docs/gazette-newsroom-design.md crates/gazette/src/newsroom.rs
git commit -m "Describe the statistics record in the newsroom layout"
```
