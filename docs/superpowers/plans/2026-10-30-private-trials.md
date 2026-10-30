# Private Trials Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A trial's memo shift makes every craft commit and merge a live day makes, in the trial's checkout, and writes nothing to the network.

**Architecture:** `craft::reconcile_and_push` splits into `craft::reconcile`, which heals, fetches and merges in the checkout and returns where `main` stands, and `craft::publish`, which pushes and announces. The memo shift always reconciles and publishes only outside a trial; a trial records the new outcome `kept`. The split follows Percival and Gregory's separation of the part that decides from the steps that apply its outputs (*Architecture Patterns with Python*, 978-1-492-05220-3, `architecturepatternswithpython.epub` sha256 `619a2f68`, `OEBPS/ch03.html#idm45846313647096`), as the spec records.

**Tech Stack:** Rust (crate `gazette`), Git and the fake `rad`/node from `gazette-fakes`.

**Spec:** `docs/superpowers/specs/2026-10-30-private-trials-design.md`

## Global Constraints

- Live days behave exactly as they do now, outcome for outcome; every existing test in `crates/gazette/tests/craft_checkout.rs` passes unchanged.
- The day start is unchanged in a trial.
- Nothing changes in the configuration, and no configuration key is added. The trial flag is `day.config.trial` (`publication.trial`).
- `CraftPush` gains `Kept`; records written before still parse; a live day never records it. Its JSON: `{"kept": {"revision": "<commit>"}}`, with `"branch": "unmerged/<date>"` only when a conflict kept one.
- `memo-outcome.json` keeps its field names (`pushing`, `pushed`) so a day in flight on the guest resumes across the upgrade.
- Everything in the repository is public copy: comments and docs describe what the code does now, with no history.
- Cargo runs with a private target: `export CARGO_TARGET_DIR=/var/mnt/bulk/work/private-trials-target` (cargo under `/var/mnt/scratch` fails).
- Before each commit: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` from the repository root.

## Review Focus

1. A trial day whose developers did not move: `kept` at the revision, the node untouched, no announce.
2. A trial day whose developers diverged among themselves: `kept` with no `branch` and no mention of divergence (the spec's call).
3. A trial memo shift whose fetch fails: `kept` at Gazette's head, and `craft_note` names the failure without calling it a push.
4. A trial on a checkout whose node already holds an `unmerged/<date>` branch of the same name: the trial deletes the checkout's branch and leaves the node's copy.
5. A trial whose developer head Git cannot merge: `kept` at Gazette's head, no `unmerged/` branch, `craft_note` names the failure.

Each is pinned by a test in Task 2.

---

### Task 1: Split reconciling from publishing

A pure refactor: no behaviour changes, and the existing checkout tests are its proof.

**Files:**
- Modify: `crates/gazette/src/craft.rs:455-676` (`CraftPush` through `drop_unmerged`)
- Modify: `crates/gazette/src/day/memo.rs:291-339` (`push`)

**Interfaces:**
- Produces, in `crate::craft`:
  - ```rust
    /// Where the memo shift's reconciliation left Gazette's `main`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Reconciled {
        /// main at this commit, holding every developer head it could take.
        Main { revision: String },
        /// A conflict's merge the developers' side won; Gazette's head from
        /// before it kept at `branch`.
        Unmerged { branch: String, revision: String },
        /// The developers' heads descend from none of each other; main on
        /// Gazette's line.
        Diverged { revision: String },
    }
    ```
  - `pub fn reconcile(craft: &Craft, paper: &Paper, config: &Config, date: &EditionDate, revision: &str, problems: &mut Vec<String>) -> Result<Reconciled>`
  - `pub fn publish(craft: &Craft, paper: &Paper, config: &Config, reconciled: Reconciled, problems: &mut Vec<String>) -> CraftPush`
  - `pub fn drop_unmerged(craft: &Craft, branch: &str) -> Result<()>` — the checkout's branch only (signature changes: `paper` goes).
- `reconcile_and_push` is removed.

- [ ] **Step 1: Confirm the baseline passes**

Run: `cargo test -p gazette --test craft_checkout`
Expected: PASS, every test.

- [ ] **Step 2: Implement `reconcile` and `publish` in `crates/gazette/src/craft.rs`**

`reconcile` is today's body up to the first push: the healing reset, the descends check (same error), the fetch, the developers' tip, `take`, and the fallback to `gazette` on a failed fetch or merge, each problem worded as now. It returns `Diverged { revision: gazette }` where today's code pushes and returns early (no branch check there, as now); otherwise `Unmerged { branch, revision: merged }` when `branch_exists(path, &branch)?`, else `Main { revision: merged }`. Move the doc comment's reconciling half onto it.

`publish` does the network half exactly as today, then `announce`:
- `Main` → push `main`; `Pushed` or `Refused { revision, reason }`.
- `Diverged` → push `main`; `Diverged` or `Refused`.
- `Unmerged` → push the branch (problem `pushing {branch} failed: {reason}` on refusal), push `main` (problem `pushing main at {revision} failed: {reason}` on refusal), outcome `Unmerged` either way.

It cannot fail: push errors go through `refused`, and nothing else in it touches Git.

- [ ] **Step 3: Narrow `drop_unmerged` to the checkout**

`drop_unmerged(craft, branch)` deletes the checkout's branch when it exists. The node's deletion moves to the memo shift's call site (Step 4), still before the checkout's, so a deletion the node refused is tried again after the next shift.

- [ ] **Step 4: Call both from the memo shift in `crates/gazette/src/day/memo.rs`**

In `push`, replace `craft::drop_unmerged(craft, paper, branch)` with `paper.delete(branch).and_then(|()| craft::drop_unmerged(craft, branch))`, and `craft::reconcile_and_push(...)` with `craft::reconcile(...)` followed, on `Ok`, by `craft::publish(craft, paper, &day.config, reconciled, &mut problems)`. The `Err` arm, the note and its wording are unchanged.

- [ ] **Step 5: Run the checks**

Run: `cargo test -p gazette --test craft_checkout && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS with no test edited.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/src/craft.rs crates/gazette/src/day/memo.rs
git commit -m "Reconcile the craft checkout apart from publishing it"
```

---

### Task 2: Keep a trial's craft in its checkout

**Files:**
- Modify: `crates/gazette/src/craft.rs` (`CraftPush`, `Reconciled`)
- Modify: `crates/gazette/src/day/memo.rs` (`push`, `MemoOutcome` doc comments)
- Modify: `crates/gazette/tests/support/craft.rs` (add `node_refs`)
- Modify: `crates/gazette/tests/craft_checkout.rs` (new tests and two helpers)
- Modify: `docs/operations.md:202-215` and the `craft` outcome table at `:443-449`

**Interfaces:**
- Consumes: `Reconciled`, `reconcile`, `publish`, `drop_unmerged(craft, branch)` from Task 1.
- Produces:
  - `CraftPush::Kept { revision: String, branch: Option<String> }`, `branch` with `#[serde(default, skip_serializing_if = "Option::is_none")]`; doc: a trial's `main` at this commit, left in its checkout; `branch` keeps Gazette's head from before a conflict's merge.
  - `impl Reconciled { pub fn kept(self) -> CraftPush }`: `Main`/`Diverged` → `Kept { revision, branch: None }`; `Unmerged` → `Kept { revision, branch: Some(branch) }`.
  - Test support: `FixtureCraft::node_refs(&self) -> String`, the output of `git for-each-ref` in Gazette's namespace on the node.

- [ ] **Step 1: Add the test helpers**

In `crates/gazette/tests/support/craft.rs`, `node_refs` beside `node_head`, doc: "Every ref in Gazette's namespace on the node, one per line, so a test can tell the node was never written."

In `crates/gazette/tests/craft_checkout.rs`, beside `rad_calls`:

```rust
/// Runs `world`'s days as a trial on `checkout`.
fn trial_on(world: &World, checkout: &FixtureCraft) {
    world.write_config_with(true);
    world.with_craft(checkout);
}

/// Asserts that nothing reached the network: the node holds the refs it held
/// `before`, and no `rad sync --announce` ran.
fn wrote_nothing(world: &World, checkout: &FixtureCraft, before: &str) {
    assert_eq!(checkout.node_refs(), before);
    let calls = rad_calls(world);
    assert!(
        !calls.iter().any(|words| words.iter().any(|word| word == "--announce")),
        "{calls:?}"
    );
}
```

(`write_config_with` rewrites the whole file, so it comes before `with_craft`.)

- [ ] **Step 2: Write the failing trial tests**

Each starts `let world = World::new(); let checkout = FixtureCraft::new(world.root(), &[...]); trial_on(&world, &checkout); let before = checkout.node_refs();` and ends with `wrote_nothing(&world, &checkout, &before);`. Shared setup otherwise mirrors the named live test.

`a_trial_keeps_its_revision_in_the_checkout_and_writes_nothing_to_the_network` (Review Focus 1; setup as `a_skill_revision_on_a_checkout_is_signed_pushed_and_announced`):
```rust
let head = checkout.head();
assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
assert!(world.verify_commit_in(&checkout.path, &head));
assert_eq!(world.result(DATE)["craft"], json!({"kept": {"revision": head}}));
assert!(world.result(DATE).get("craft_note").is_none());
```

`a_trial_merges_the_developers_craft_in_its_checkout_and_writes_nothing_to_the_network` (spec test 1; setup as `a_developer_merge_during_the_day_is_merged_into_gazettes_main_before_the_push`): `log()[0] == "Merge the developers' craft"`, first parent's subject `NOTICE_REVISION`, second parent's `"Revise the charter"`, `verify_commit_in` for the head, `file("charter.md") == charter`, `craft == json!({"kept": {"revision": head}})`.

`a_trial_conflict_keeps_gazettes_head_on_a_branch_in_the_checkout_alone` (spec test 2 and Review Focus 4; setup as `a_revision_that_conflicts_with_the_developers_waits_on_a_branch_for_the_next_memo_shift`):
```rust
let branch = format!("unmerged/{DATE}");
let kept = checkout.git(&["rev-parse", &format!("refs/heads/{branch}")]).trim().to_string();
let head = checkout.head();
assert_eq!(world.result(DATE)["craft"], json!({"kept": {"branch": branch, "revision": head}}));
assert_eq!(checkout.parents(&head)[0], kept);
assert!(checkout.node_log(&branch).is_empty());
wrote_nothing(&world, &checkout, &before);
// The node holds a copy under the same name, so a deletion on the network would show.
checkout.git(&["push", "--quiet", "rad", &format!("refs/heads/{branch}")]);
let before = checkout.node_refs();
world.plan(json!({}));
succeeded(&world.day("2026-10-16"));
let diff = world.newsroom.join("days/2026-10-16/unmerged-revision.diff");
assert!(world.prompt("readers-editor").contains(&format!("- unmerged revision: {}\n", diff.display())));
assert!(checkout.git(&["for-each-ref", "refs/heads/unmerged/"]).is_empty());
assert_eq!(checkout.node_log(&branch), [NOTICE_REVISION, "Founding craft"]);
assert_eq!(world.result("2026-10-16")["craft"], json!({"kept": {"revision": head}}));
wrote_nothing(&world, &checkout, &before);
```

`developers_who_diverged_in_a_trial_leave_main_kept_on_gazettes_line` (Review Focus 2; setup as `developers_who_diverged_among_themselves_leave_the_push_on_gazettes_line`): `log() == [NOTICE_REVISION, "Founding craft"]`, `craft == json!({"kept": {"revision": head}})`.

`a_trial_memo_shift_whose_fetch_fails_keeps_gazettes_main_and_says_so` (Review Focus 3; setup as `a_memo_shift_whose_fetch_fails_pushes_gazettes_main_and_leaves_the_merge_to_the_next`): `craft == json!({"kept": {"revision": head}})`, and
```rust
assert!(note.starts_with(
    "the memo shift's reconciliation of the craft checkout: fetching failed, so the developers' craft is merged at a later memo shift: fetching the delegates failed"
), "{note}");
assert!(!note.contains("push"), "{note}");
```

`a_trial_developer_head_git_cannot_merge_keeps_main_on_gazettes_line` (Review Focus 5; setup as `a_developer_head_git_cannot_merge_leaves_main_on_gazettes_line_and_pushes_it`): `log() == [NOTICE_REVISION, "Founding craft"]`, no `refs/heads/unmerged/`, `craft == json!({"kept": {"revision": head}})`, note contains `"merging the developers' craft at"` and `"refusing to merge unrelated histories"`.

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p gazette --test craft_checkout trial`
Expected: FAIL — `craft` is `pushed`/`unmerged`/`diverged`, the node's refs changed, and an announce ran.

- [ ] **Step 4: Add `CraftPush::Kept` and `Reconciled::kept` in `crates/gazette/src/craft.rs`**

Update `CraftPush`'s doc to "Where the memo shift left Gazette's `main`, and what of it reached the network."

- [ ] **Step 5: Gate publishing on the trial in `crates/gazette/src/day/memo.rs`**

Rename `push` to `settle`, doc: "Deletes the unmerged revision the shift received, reconciles the checkout's main, from `revision`, with the developers', and outside a trial publishes it. A trial writes nothing to the network. Nothing here fails the day: the outcome or the day's craft note says what could not be done." With `let trial = day.config.trial;`:
- the node's deletion runs only outside a trial (`if trial { Ok(()) } else { paper.delete(branch) }`, then `drop_unmerged`); comment: a trial's branch never left its checkout;
- on `Ok(reconciled)`: `reconciled.kept()` in a trial, `craft::publish(...)` otherwise;
- the `Err` arm's text in a trial is `the revision waits on main for the next memo shift: {error}`;
- the note's prefix in a trial is `the memo shift's reconciliation of the craft checkout`; live keeps `the memo shift's push of the craft checkout`.

Reword the doc comments on `MemoOutcome::pushing` and `pushed` so they cover a trial (pushed: "What the push of the craft checkout did, or, in a trial, where `main` was kept"); the field names stay.

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p gazette --test craft_checkout`
Expected: PASS, the six new tests and every existing one unchanged.

- [ ] **Step 7: Rewrite the trial's craft in `docs/operations.md`**

Replace the two paragraphs at 202-215 ("Each new trial day fetches…" and "A trial signature does not prevent…") with one:

> Each trial day fetches the craft checkout with `rad sync --fetch` and `git fetch --all --prune`, as a live day does. Its memo shift commits the reader's editor's revisions and merges the developers' heads in the trial's checkout, signed with the trial identity's key, as [The reader's editor's revision](#the-readers-editors-revision) describes, and stops there: it pushes nothing, deletes no branch on the node and announces nothing. A conflict's `unmerged/<date>` branch lives in the checkout alone; the next trial day's memo shift receives it and deletes it there. The trial's craft stays as private as its record.

Add to the `craft` table, after `refused`:

> | `{"kept": {"revision": "<commit>"}}` | A trial's `main` at that commit, in the trial's checkout alone; nothing reached the network. `"branch": "unmerged/<date>"` is added when a conflict kept Gazette's head from before the merge. |

Check the anchor resolves against the heading `### The reader's editor's revision`.

- [ ] **Step 8: Run every check**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add crates/gazette/src/craft.rs crates/gazette/src/day/memo.rs crates/gazette/tests/support/craft.rs crates/gazette/tests/craft_checkout.rs docs/operations.md
git commit -m "Keep a trial's craft in its checkout"
```
