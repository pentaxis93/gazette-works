# The Craft's Home, Contract Step: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The works runs only from a configured checkout of `gazette-craft`: the founding copies of the craft leave the repository and the binary, the newsroom's private `craft/` and its `memos/` are neither seeded, read nor written, and `[craft] path` is required.

**Architecture:** `Craft` loses its `Layout`: it is always a checkout read in the plugin layout, opened from the configuration alone. Founding writes no craft; every day starts by preparing the checkout; the memo shift has one filing, the plugin skill's; the interview and the exercise read the craft from the checkout. Tests found every newsroom from `FixtureCraft`, which the test world now configures by default.

**Tech Stack:** Rust 2024 workspace (`crates/gazette`, `crates/gazette-fakes`), git plumbing through `crate::git`, the `World` integration harness with the fakes binary standing in for `claude`, `codex` and `rad`.

**Spec:** `docs/superpowers/specs/2026-10-27-gazette-craft-design.md`, the **Contract** state ("one works patch after the guest runs from the checkout"). Its design sources stand; the step follows the Expand/Contract and Parallel Change passage the library gave (library record, 1; kept privately in `pentaxis93-library: citations/gazette-works/2026-10-29-gazette-craft.md`): the old path goes once its consumers have moved.

**Slug:** `gazette-craft`

## Global Constraints

- Merge only after a live day on the guest has run from the checkout with `craft` = `pushed` and no `craft_note` in its result, and its notebook names the craft revision. Until then the branch may be built, reviewed and reshaped.
- `[craft] path` becomes required. The guest's configuration carries it; no configuration key is removed, and `deny_unknown_fields` stays.
- The record's optional `craft` fields (the active day's revision, the notebook's `craft`, the memo outcome's `craft`) stay optional, so records written before still parse. Every new day records a revision.
- After this patch the works repository holds no charter, reader page, interview brief, skill or desk exercise, and the binary carries none. `gazette/exercises/days`, `gazette/exercises/boundary`, `agents.toml`, `palette.toml`, `site.css` and the fonts stay.
- The memo shift's acceptance keeps refusing a skill revision that states a filing label or heading (`Rule::NoFilingForm`).
- Public copy: every file, test name, message and commit describes the current work for a reader who knows nothing of its history. No em-dashes. The plans and specs under `docs/superpowers/` are dated records and are not edited.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass after every task. Use a private `CARGO_TARGET_DIR` under `/var/mnt/bulk/work`.
- Tests follow the repository's style: integration tests through `tests/support::World` and the fakes; unit tests beside the code. Test names are sentences in snake case.

## Review Focus

1. The guest's newsroom still holds the private `craft/` it was founded with: a day runs from the checkout and never reads, writes or removes `craft/`. Test in Task 2.
2. A configuration without a `[craft]` table, such as a trial configuration written from an older example: every command that loads it is refused with a message naming `craft.path`, before a day is claimed or a newsroom founded. Test in Task 2.
3. `gazette interview` started by hand with neither `--config` nor `--brief`: refused before any clone or copy, naming both flags. Test in Task 2.
4. The reader's editor files a skill in the nested form, a description line under the title with no frontmatter: one repair that restates the frontmatter rule, and nothing committed. Test in Task 1.
5. An import of a newsroom whose memos exist only in its private `craft/memos/`, with no delivered memo receipt: the editions import without memos and the import succeeds. Test in Task 2.

---

### Task 1: Every test newsroom runs from a fixture checkout

Tests only. The works is unchanged, so every test that passes today passes after this task, now through the checkout path wherever the private craft was incidental.

**Files:**
- Modify: `crates/gazette/tests/support/mod.rs` (`World`, `config_text`, `with_craft`, `craft_log`; add `without_craft`)
- Modify: `crates/gazette/tests/support/craft.rs` (make `CHARTER`, `READER`, `INTERVIEW` public; add `shift_body`, `technique_body`)
- Modify: `crates/gazette/tests/{handovers,runner,exercise,learning,recovery,corrections,day,newsroom,import}.rs`

**Interfaces:**
- Produces, in `tests/support`:
  - `World.craft: FixtureCraft`, created by `World::new` with `FixtureCraft::new(&root.join("default-craft"), &[])`.
  - `World::config_text(&self) -> String` ends with `\n[craft]\npath = "<self.craft.path>"\n`.
  - `World::with_craft(&self, craft: &FixtureCraft)` rewrites the configuration so `[craft] path` names `craft` (replacing the table, never appending a second one).
  - `World::without_craft(&self)` rewrites the configuration with no `[craft]` table. Used only by the private-craft tests Task 2 deletes.
  - `World::craft_log(&self) -> Vec<String>`: the subjects on `refs/heads/main` of the checkout the configuration names, newest first; when the configuration names none, the newsroom's `craft/` log, as today.
  - `support::craft::{CHARTER, READER, INTERVIEW}: &str` (pub).
  - `support::craft::shift_body(role: Role) -> String` and `technique_body(role: Role) -> String`: the skill text after its frontmatter, as a prompt carries it.

- [ ] **Step 1: Default the world to the fixture checkout**

Add `craft` to `World`, write it into `config_text`, and change `with_craft`, `craft_log` and add `without_craft` as above. Run `cargo test -p gazette --tests` and list every failure; each is one of the cases below.

- [ ] **Step 2: Mark the private-craft tests**

These tests assert behaviour only the private craft has. Each calls `world.without_craft()` right after `World::new()` and is otherwise unchanged; Task 2 deletes them:

- `learning.rs::the_memo_is_committed_and_read_by_every_role_the_next_day`
- `newsroom_lib.rs::founding_builds_a_marked_newsroom_with_one_craft_commit`
- `newsroom_lib.rs::the_craft_repository_gives_each_role_its_skills_and_the_reader_page`
- `craft_checkout.rs::a_day_without_a_checkout_records_no_craft_push`
- `craft_checkout.rs::a_newsroom_with_a_private_craft_leaves_it_untouched_once_a_checkout_is_configured` (founds on the private craft first; Task 2 rewrites it)
- `exercise.rs::the_desk_exercise_requires_the_budget_and_snapshot_before_launching` and `exercise.rs::the_exercises_parent_directory_is_not_an_exercise` (a directory as the exercise is accepted only without a checkout; Task 2 replaces both)

- [ ] **Step 3: Move every other test onto the checkout**

The rule for each failing test: keep its name's claim and assert it on the checkout. Specifically:

- Prompts (`handovers.rs::a_prompt_carries_charter_reader_skills_memo_and_paths_in_order`, `runner.rs:138-139`, `exercise.rs:42-55`): the charter, reader and skills are the fixture's (`craft::CHARTER`, `craft::READER`, `shift_body(Role::Observer)` then `technique_body(Role::Observer)`). The `skill()` helper in `handovers.rs` goes.
- Paths under `newsroom/craft/`: read the checkout instead, `world.craft.file("skills/observer-notice/SKILL.md")` for a technique, `world.craft.file("reader.md")`. A skill the fake files as `skills/observer/walk-the-beat/SKILL.md` lands at `skills/observer-walk-the-beat/SKILL.md`.
- Memos read from `craft/memos/<date>.md` (`learning.rs:22,134`, `corrections.rs:384`): read the memo from the record, `editions/<date>/memo.md` on `main`, and assert the checkout holds no `memos/`.
- Commit subjects: a checkout commit for a revision has the same subject as before without the memo (`Revise the observer's walk-the-beat skill`); a memo alone commits nothing to the craft. `learning.rs::the_reader_page_is_revised_in_one_commit_with_the_memo` becomes `the_reader_page_revision_is_one_commit_and_the_memo_goes_to_the_record`.
- Every skill the fake files in these tests opens with frontmatter naming it by its plugin name, since the checkout's filing requires it.
- `learning.rs::a_skill_outside_the_roles_or_without_a_description_is_repaired_before_anything_is_committed` becomes `..._or_without_frontmatter_...`: one filed skill is in the nested form (a title and a description line, no frontmatter); the repair names `skills/<role>/<name>/SKILL.md needs frontmatter with name and description` and restates `Rule::SkillFrontmatter`; `world.craft_log()` is unchanged (Review Focus 4).
- `exercise.rs`: `the_desk_exercise_runs_the_conference_on_the_prepared_budget` and `the_desk_exercise_refuses_a_failed_or_invalid_handover` run on the fixture's one exercise by name, `--exercise contenders`; the first runs it once.
- `import.rs:548`: the memo for `NEXT` is made absent by removing its retained memo publication rather than `craft/memos/<NEXT>.md`.
- `newsroom.rs::the_first_day_founds_a_marked_newsroom_atomically`: asserts the newsroom holds no `craft/` and the day's prompt carries `craft::READER`.

- [ ] **Step 4: Run the suite**

Run: `cargo test -p gazette`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
Expected: all pass; `grep -rn "doctrine::\(SKILLS\|READER\|CHARTER\|INTERVIEW_BRIEF\)" crates/gazette/tests` lists only the tests marked in Step 2.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/tests
git commit -m "Run every test newsroom from a fixture checkout of the craft"
```

---

### Task 2: The works runs only from a checkout

**Files:**
- Modify: `crates/gazette/src/config.rs` (`craft: PathBuf`; tests), `config/gazette.example.toml` (add `[craft]`)
- Modify: `crates/gazette/src/craft.rs` (drop `Layout`, `seed`, `is_checkout`, `layout`, the nested branches, `nested_memo_before`, `Proposals.memo`; tests)
- Modify: `crates/gazette/src/newsroom.rs` (`open_or_found`, `found`, `build`)
- Modify: `crates/gazette/src/day/mod.rs:88-94` (claim), `:396-416` (`interview_command`)
- Modify: `crates/gazette/src/day/memo.rs` (one filing; `accept`, `accept_skills` without `layout`; `Proposals` without memo; tests)
- Modify: `crates/gazette/src/filing.rs` (drop `Rule::SkillDescription`, `Skeleton::NestedSkill`)
- Modify: `crates/gazette/src/doctrine.rs` (drop `skill_description` and its test)
- Modify: `crates/gazette/src/sandbox.rs` (`craft: PathBuf`)
- Modify: `crates/gazette/src/interview.rs:140-145`, `crates/gazette/src/exercise.rs`, `crates/gazette/src/cli.rs` (`Exercise`)
- Modify: `crates/gazette/src/paper/import.rs:366-370,562-565`
- Modify: `crates/gazette/tests/support/mod.rs` (drop `without_craft`; `craft_log` reads the checkout only), the tests marked in Task 1 Step 2, `tests/{exercise,interview,import,newsroom_lib,configuration,sandbox}.rs`
- Modify: `docs/operations.md`, `docs/gazette-newsroom-design.md`, `docs/gazette-design.md:38`
- Delete: `docs/craft-switch.md`

**Interfaces:**
- Consumes: Task 1's `World` default checkout.
- Produces:
  - `Config.craft: PathBuf`. A configuration without `[craft]` fails to parse with an error naming `craft.path`.
  - `Craft::open(config: &Config) -> Result<Craft>`: the checks it makes today on a configured checkout, with the same messages.
  - `CraftAt::exercise(&self, name: &str, into: &Path) -> Result<PathBuf>`.
  - `craft::apply(craft: &Craft, paper: &Paper, proposals: &Proposals) -> Result<bool>`.
  - `craft::Proposals { reader: Option<PathBuf>, skills: BTreeMap<(Role, String), PathBuf> }`.
  - `day::memo::FILING: Filing` (the plugin filing, renamed); `accept(store, output, filing)` and `accept_skills(output, role_name, filing)`.
  - `exercise::run(exercise: &str, output: &Path, bindings: &Bindings, gazette: &Path, config: &Config) -> Result<u8>`; the CLI's `--exercise` is a `String` and `--config` is required.
  - Removed: `craft::Layout`, `Craft::layout`, `Craft::is_checkout`, `craft::seed`, `doctrine::skill_description`, `Rule::SkillDescription`, `Skeleton::NestedSkill`, `day::memo::filing`.

- [ ] **Step 1: Write the failing tests**

- `config.rs`: `the_craft_table_is_required_and_its_path_absolute`: `parse(VALID)` with no `[craft]` is an error containing `craft.path`; the existing absolute-path and unknown-key assertions stay. `VALID` gains `[craft]\npath = "/srv/gazette/craft"`.
- `configuration.rs`: `a_configuration_without_the_craft_is_refused_before_a_day_is_claimed`: write `world.config_text()` with its `[craft]` table cut; `gazette day` fails, stderr names `craft.path`, and the newsroom path is still vacant (Review Focus 2).
- `craft_checkout.rs::a_newsroom_with_a_private_craft_leaves_it_untouched_once_a_checkout_is_configured` becomes `a_private_craft_left_in_the_newsroom_is_never_read_or_written`: before the first day, create `newsroom/craft` as a Git repository with one commit holding `reader.md` and `memos/2026-10-14.md`; run two days; its log, tree and worktree are unchanged and no prompt carries its reader page or memo (Review Focus 1).
- `interview.rs`: `an_interview_without_a_configuration_or_brief_is_refused_before_copying`: run `gazette interview` with neither flag; it fails with `the interview reads its brief from the craft; give --config or --brief`, and the output directory holds no `checkout/` (Review Focus 3).
- `import.rs`: `memos_kept_only_in_a_private_craft_are_not_imported`: a newsroom with delivered editions and `craft/memos/<date>.md` but no delivered memo receipt imports successfully and the record holds no `editions/<date>/memo.md` (Review Focus 5).
- `exercise.rs`: `the_desk_exercise_needs_a_configuration` replaces `outside_a_shift_the_exercise_needs_the_configuration_its_confinement_hides`: without `--config`, clap refuses and stderr names `--config`. `an_exercise_name_the_craft_does_not_hold_is_refused_by_its_directory` replaces the two directory tests: `--exercise absent` and `--exercise ../desk` fail with `the craft has no desk exercise <name>; name one of exercises/desk/ in <checkout>`, and `--exercise contenders` after a fixture commit removing `exercises/desk/contenders/snapshot.md` fails naming `snapshot.md` before any launch.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette the_craft_table_is_required a_configuration_without_the_craft a_private_craft_left an_interview_without_a_configuration memos_kept_only the_desk_exercise_needs an_exercise_name_the_craft`
Expected: each fails on today's behaviour (the table is optional, the interview uses the founding brief, the exercise accepts no `--config`, and so on).

- [ ] **Step 3: Make the checkout the only craft**

- `config.rs`: `RawConfig.craft: RawCraft` (required); `Config.craft: PathBuf`. The module doc and field doc say the newsroom reads its craft from this checkout.
- `craft.rs`: remove `Layout` and every match on it, keeping the plugin arm; `Craft { path }`; `Craft::open(config)`; `at(None)` reads `refs/heads/main`; `memo_before` reads the record only; `exercise` returns `PathBuf`; `unmerged_revision` loses its guard; `apply` takes `&Paper`; `commit_proposals` writes no memo and `message` drops the memo arms (`Revise the reader page`, `<Revise|Add> the <role>'s <name> skill`, `Revise newsroom craft`). Remove `seed` and the unit tests that use `newsroom()`/`nested()`; the checkout tests stay. The module doc describes a checkout of gazette-craft holding the charter, reader page, interview brief, skills and desk exercises, with memos in the record.
- `newsroom.rs`: `open_or_found` calls `Craft::open(config)?` before founding, and `found`/`build` take no `seed`; the doc says founding requires the checkout and writes no craft.
- `day/mod.rs`: claim always calls `prepare_day(&craft, &config).map(Some)`; `interview_command` always writes `interview-brief.md` and passes `--brief`.
- `day/memo.rs`: `NESTED` goes, `PLUGIN` becomes `FILING`; the `layout` parameters go; `Proposals` carries no memo; `Paper::open_at(craft.path(), &day.config)?` always. Tests that looped over both layouts keep the plugin case; tests that called `accept(.., filing(Layout::Nested), Layout::Nested)` call `accept(.., &FILING)` with skills filed in frontmatter form.
- `filing.rs`, `doctrine.rs`: remove `Rule::SkillDescription`, `Skeleton::NestedSkill` and `skill_description` with their statements, skeletons and tests.
- `sandbox.rs`: `craft: PathBuf`, always `--ro-bind-try`.
- `interview.rs`: `(None, None)` returns `Err(Error::new("the interview reads its brief from the craft; give --config or --brief"))`, checked before the output is marked or the subject cloned.
- `exercise.rs`, `cli.rs`: `--exercise <name>` of one of the craft's desk exercises, `--config` required; the module doc says the conference runs on the checkout's desk exercise with its desk skills. The `None` arm reading `doctrine` goes.
- `paper/import.rs`: `memos` is always `delivered_memos(store)?`; the `craft/memos` read goes.
- `tests/support/mod.rs`: remove `without_craft`; `craft_log` reads the configured checkout. Delete the tests marked in Task 1 Step 2 except those Step 1 rewrites or replaces, and `sandbox.rs`'s fake `craft/.git` setup where it only stood for the private craft.

- [ ] **Step 4: Describe one craft**

- `docs/operations.md`: the opening says the roles' craft lives in a checkout of gazette-craft; the configuration table's `craft` row says the key is required (an absolute path to a checkout of gazette-craft under Gazette's identity, which the works reads its craft from); the confinement paragraph says an interview's command hands in the checkout's brief; the newsroom layout table drops the three `craft/` rows; "The craft" section describes the checkout alone, keeping its day-start, memo-shift and reconciliation text and removing the paragraph on the private `craft/`; a paragraph says founding requires the checkout at a committed `main` with a `rad` remote and writes no craft, and how to make one: `rad clone rad:zHJVYL5q3WW7umfLXAab65pLEB5a <path>` under Gazette's identity. The exercise lines say `--exercise` names one of the checkout's desk exercises and `--config` is required.
- `docs/gazette-newsroom-design.md:13-15,37-39,144,199-202` and `docs/gazette-design.md:38`: skills live at `skills/<role>/SKILL.md` and `skills/<role>-<technique>/SKILL.md` in gazette-craft; the memo lives in the record; founding writes no craft.
- Delete `docs/craft-switch.md` and every link to it.

- [ ] **Step 5: Run the suite**

Run: `cargo test -p gazette`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
Expected: all pass; `grep -rn "Layout\|is_checkout\|craft::seed\|memos/\|skill_description" crates/gazette/src` prints nothing.

- [ ] **Step 6: Commit**

```bash
git add -A crates config docs/operations.md docs/gazette-newsroom-design.md docs/gazette-design.md docs/craft-switch.md
git commit -m "Run the newsroom only from a checkout of gazette-craft"
```

---

### Task 3: The founding copies leave the repository

**Files:**
- Delete: `gazette/charter.md`, `gazette/reader.md`, `gazette/interview.md`, `gazette/skills/`, `gazette/exercises/desk/`
- Modify: `crates/gazette/src/doctrine.rs` (drop `CHARTER`, `READER`, `INTERVIEW_BRIEF`, `SKILLS` and the tests that read them)
- Modify: `README.md:36-43,109-122`, `AGENTS.md:24-26`, `docs/operations.md` Install (`:24-29`), `docs/gazette-design.md:13`, `docs/gazette-newsroom-design.md:9`

**Interfaces:**
- Consumes: Task 2 leaves no user of the four constants outside `doctrine.rs` and the tests.
- Produces: `doctrine` holds `BINDINGS`, `STYLESHEET`, `PALETTE`, `FONTS`, `DISCLOSURE` and `skill_frontmatter`.

- [ ] **Step 1: Remove the constants and the files**

Delete the files and constants. Remove `the_binary_carries_the_doctrine_unchanged`'s assertions on the charter, reader and skills (keep its bindings, palette and stylesheet assertions under a name that says so, `the_binary_carries_the_bindings_palette_and_stylesheet_unchanged`), `every_role_has_its_founding_skills_in_order_with_the_shift_first`, `every_founding_skill_opens_with_a_title_and_a_description` and `no_founding_skill_states_a_filing_label_or_heading`.

- [ ] **Step 2: Verify nothing still reads them**

Run: `grep -rn "gazette/charter\|gazette/reader\|gazette/interview\|gazette/skills\|exercises/desk\|INTERVIEW_BRIEF\|doctrine::\(SKILLS\|READER\|CHARTER\)" --include=*.rs --include=*.md --include=*.toml --include=*.sh . | grep -v docs/superpowers`
Expected: only the lines Step 3 rewrites.

- [ ] **Step 3: Point the guides at gazette-craft**

- `AGENTS.md`: the charter and craft link to gazette-craft at `https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a`; the sentence's claim, that they are the product, stays.
- `README.md`: the charter, reader page and skills live in gazette-craft (same link), which the newsroom runs from a checkout of, and the reader's editor revises in signed commits; the exercise example becomes `gazette exercise --exercise contenders --output /tmp/gazette-desk-exercise --config /path/to/gazette.toml`, with `silent-forge` the second, described as gazette-craft's desk exercises.
- `docs/operations.md` Install: the binary carries the hand-over tools, harness bindings, stylesheet and fonts, and no craft.
- `docs/gazette-design.md:13`, `docs/gazette-newsroom-design.md:9`: link the reader page and the charter in gazette-craft.

- [ ] **Step 4: Run the suite and the palette check**

Run: `cargo test -p gazette`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add -A gazette crates/gazette/src/doctrine.rs README.md AGENTS.md docs/operations.md docs/gazette-design.md docs/gazette-newsroom-design.md
git commit -m "Keep the craft in gazette-craft alone"
```
