# Craft significance Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Carry a story's significance (what its subject is, what it makes possible and how big it is) from the budget to the page. State limits as facts about the subject. Let the desk fold a companion into the story whose question it answers.

**Architecture:** The change is mostly craft text: the charter, the desk's conference, front-page, assign, finish and make-up skills, a new desk skill `commission-the-writing`, and the writer and standards skills. One piece of structure, an optional `folded` list in `makeup.json`, lets the finish fold an article without holding it.

**Tech Stack:** Rust (crate `gazette`), Markdown craft compiled into the binary with `include_str!`.

**Spec:** `docs/superpowers/specs/2026-10-15-craft-significance-design.md`. Read it whole before any task: its "Why" section is the evidence each passage answers.

## Global Constraints

- Everything in the repository is public copy for a reader who knows nothing of its history: no "previously", "now", "replaces", trial IDs or dates of this work in any authored text or commit message. Rewrite a changed section whole.
- Craft is the tradition's open questions and worked examples, never a checklist. "Would a stranger stop?" fits a headline or a page; "what would a stranger tell someone at dinner?" fits a story, a detail or a pitch; "read it aloud" fits a sentence. Invent no parallel tests, and do not repeat one question verbatim at every checkpoint.
- Worked examples follow `docs/superpowers/specs/2026-10-15-worked-examples-design.md`: real journalism or plainly hypothetical, credited in the sentence, quotations exact, at most three per skill, each skill readable in one sitting. No craft example names a Gazette edition, WeForge's planner, or any real Gazette story.
- Prose rules: describe the thing from the thing; no sentence true of every story; state things positively, with no lists of negatives; no rhetorical questions; read it aloud. Name no other sites or products in the craft beyond the outlets credited in existing examples.
- Quality judgment belongs to Gazette's roles (reporter, editor, writer, standards, reader's editor), never to a person.
- Leave `crates/gazette/src/render/` and `crates/gazette/src/publish/` alone.
- Each skill opens with `# Title`, a blank line, and a one-line description (the test `every_founding_skill_opens_with_a_title_and_a_description`).
- Checks, from the worktree root: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test`, `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. If a build fails with ENOSPC or SIGBUS, delete `/tmp/cargo-target-gazette/debug/incremental` and retry.
- Commit messages: a plain sentence saying what the change does, in the style of `git log` (for example "Give the Hurd story the licence its page states").

## Review Focus

- A makeup written before this change, with no `folded` key, must still parse. Pinned in Task 1 (`a_makeup_without_folded_still_parses`).
- A slug both folded and placed elsewhere, or folded twice, must be refused as placed twice. Pinned in Task 1.
- Folding the lead must be impossible: `lead` is required and every slug has one place. This is covered by the placed-once test in Task 1.
- Craft text that repeats the same test sentence in several skills. Every craft task's review reads the other skills changed so far.
- Craft text that tells a proposal as a release, the overclaiming anti-goal. Every craft task's review reads for it.

---

### Task 1: The fold in the makeup

**Tier:** standard (code).

**Files:**
- Modify: `crates/gazette/src/handover.rs` (struct `Makeup`, `Makeup::parse`, tests module)
- Modify: any `Makeup { .. }` struct literal the compiler flags (for example in `crates/gazette/src/day/clock.rs` or tests)
- Modify: `gazette/handover/makeup.md`
- Modify: `README.md` (the handover table row for Makeup)
- Modify: `docs/gazette-newsroom-design.md` (the paragraph beginning "The [article, makeup and returns shapes]")

**Interfaces:**
- Produces: `Makeup { lead: Slug, talker: Option<Slug>, stories: Vec<Slug>, briefs: Vec<Slug>, held: Vec<Slug>, folded: Vec<Slug> }`, where `folded` has `#[serde(default)]`. Later craft tasks refer to the JSON key `folded`.

- [ ] **Step 1: Write the failing tests** in `handover.rs`'s tests module:
  - `a_makeup_folds_a_brief_into_another_story`: with articles `["client-arrives","registration-delay"]`, `{"lead":"client-arrives","talker":null,"stories":[],"briefs":[],"held":[],"folded":["registration-delay"]}` parses, and `makeup.folded == [registration-delay]`.
  - `a_makeup_without_folded_still_parses`: `{"lead":"client-arrives","talker":null,"stories":[],"briefs":["registration-delay"],"held":[]}` parses with `folded` empty.
  - `a_folded_article_has_no_other_place`: the same articles, with `"briefs":["registration-delay"],"folded":["registration-delay"]`, gives `Err` containing `places "registration-delay" twice`. Also extend the existing unplaced test, or add a case, so that leaving `registration-delay` out of every list, `folded` included, still errors with `leaves "registration-delay" unplaced`.
- [ ] **Step 2:** Run `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette handover` and see the new tests fail. They fail to compile on the unknown field, or `deny_unknown_fields` rejects `folded`.
- [ ] **Step 3:** Add the field, chain `&makeup.folded` into the `everywhere` iterator in `Makeup::parse`, and extend its doc comment: a folded article's news runs inside another story, so it is neither published nor held. Add `folded: vec![]` (or `Vec::new()`) to struct literals the compiler flags. `finishing.rs` needs no logic change, because `finals`, `edition` and `hold` read only placed and held slugs. Confirm that by reading them, and leave them alone.
- [ ] **Step 4:** Rewrite `gazette/handover/makeup.md` whole. Keep its hypothetical edition and add `"folded":[]` to the JSON example. In the rules, say every story and brief written today is placed exactly once among `lead`, `talker`, `stories`, `briefs`, `held` and `folded`. Add one sentence: an article whose news now runs inside another story of the edition goes in `folded`; it is not published and does not return to the budget, and `finish.md` says where its news went. Keep the existing sentences on briefs in story places, `null` talker, snapshot and corrections. Update the README table row to "`lead`, `talker`, `stories`, `briefs`, `held` and `folded`; each commissioned item has one place." Rewrite the newsroom-design makeup paragraph to name `folded` with the same meaning.
- [ ] **Step 5:** Run all three checks (Global Constraints). Expected: all pass, including `the_binary_carries_the_doctrine_unchanged`.
- [ ] **Step 6: Commit** with message `Let the makeup fold a story into the one whose news it carries`.

### Task 2: The charter

**Tier:** most capable (charter text).

**Files:**
- Modify: `gazette/charter.md` (the section "Put the story above the fold": the paragraphs beginning "Choose the news first", "A newspaper is an act of selection" and "A story is written to"; and, if needed, the floor's sentence beginning "State limits briefly")

**Interfaces:**
- Produces: the charter's terms that later craft tasks echo without repeating: news of a new thing is what it is and what it lets someone do, at its true size; work under way is told at the size of what it already does; a limit is a fact about the subject, stated once.

- [ ] **Step 1:** Rewrite the paragraph "Choose the news first …" whole, as the spec's "Charter" section describes. Keep the list of what news is ("a thing that now exists, a decision taken, a discovery made, a failure with a cost, a consequence felt") and that a new thing is news for being there. Say that its news is what it is and what it lets someone do, told at its true size, and that work still under way is told at the size of what it already does. Keep that what it will lead to is a question for the reporting and for later editions, and that the ambition behind it is its context.
- [ ] **Step 2:** In "A newspaper is an act of selection …", make the limit a fact about the subject, stated beside the claim it limits, once, when it changes the meaning. In "A story is written to …", "Every page tells a stranger what its subject is" becomes "… what its subject is and why it matters". If the floor's limits sentence now repeats Step 2's word for word, trim it to what the floor alone adds. Otherwise leave it.
- [ ] **Step 3:** Read the whole charter aloud for repetition and for any sentence that licenses overclaiming. Run `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette doctrine`. Expected: PASS.
- [ ] **Step 4: Commit** with message `Make the news of a new thing what it is and what it makes possible`.

### Task 3: The conference, the front page and the writing commission

**Tier:** most capable (skill text; the doctrine entry is one array element).

**Files:**
- Create: `gazette/skills/desk/commission-the-writing/SKILL.md`
- Modify: `crates/gazette/src/doctrine.rs` (`SKILLS`: insert `(Role::Desk, "commission-the-writing", include_str!("../../../gazette/skills/desk/commission-the-writing/SKILL.md"))` between `assign` and `finish`)
- Modify: `gazette/skills/desk/news-conference/SKILL.md`
- Modify: `gazette/skills/desk/write-the-front-page/SKILL.md`
- Modify: `gazette/skills/desk/assign/SKILL.md` (opening clause only)
- Modify: `gazette/skills/desk/shift/SKILL.md` (one clause where it names `budget-stories/<slug>.md` and `briefs/<slug>.md`)
- Modify: `docs/gazette-newsroom-design.md` (the desk row of the roles table lists `commission-the-writing`)

**Interfaces:**
- Consumes: the charter's terms from Task 2. The JSON key `folded` from Task 1 is not needed here; the conference folds by commissioning one story.

- [ ] **Step 1: Write `commission-the-writing`** as the spec's "Desk: commission the writing" section describes. Title "Commission the writing". The one-line description says what the skill achieves, for example that the writer receives the story at the size the reporting found. It covers `budget-stories/<slug>.md`, `briefs/<slug>.md` and the commissions the first finish files. The commission opens with the story as the desk would tell it to someone (the dinner test belongs here): what the subject is, what it makes possible and how big it is, at the size the budget entry or reporting found. Then come the detail that shows it, the facts that answer the reader's first doubts (a folded companion's facts included), the limits that are facts about the subject, and the retained sources. It says what to put in. What the newsroom did or did not check stays with the desk. At most two worked examples, plainly hypothetical. Their subject is not a planner, task tracker or peer-to-peer plan sync.
- [ ] **Step 2: news-conference.** Rewrite the talker paragraph and the comparison paragraph whole, as the spec's "Desk: news conference" section says. The talker carries what its subject is and what it makes possible, and the curious detail is how a stranger meets it. Add the fold: an entry that answers the first question a reader would ask of another belongs inside that story, and the conference commissions one story. The lead gives its news a size (how many, whose, how far it reaches). Keep the three real cases. The Firefox case may be pointed at for the size; add no new case.
- [ ] **Step 3: write-the-front-page.** Replace the storage-library hypothetical's closing clause ("the page claims no more than the tests show"): the tests are the evidence the page shows for the capability, and any limit is a fact about the library. Make the "introduces the undertaking" sentence say that the introduction carries what the thing is and what it makes possible. The three real cases stay unchanged.
- [ ] **Step 4: assign and shift.** In `assign`, the opening clause "Begin with the discovery the reader should understand at the end" gains the subject and its size. Leave the rest of the skill as it is. In `desk/shift`, name `commission-the-writing` in one clause where it gives stories to `budget-stories/` and briefs to `briefs/`. Add the skill to the desk row in `docs/gazette-newsroom-design.md`, in the compiled order.
- [ ] **Step 5:** Run all three checks. Expected: PASS, including `every_role_has_its_founding_skills_in_order_with_the_shift_first` and the craft count test.
- [ ] **Step 6: Commit** with message `Hand the writer the story at the size the reporting found`.

### Task 4: The finish and the make-up

**Tier:** most capable (skill text).

**Files:**
- Modify: `gazette/skills/desk/finish/SKILL.md`
- Modify: `gazette/skills/desk/make-up/SKILL.md`

**Interfaces:**
- Consumes: the `folded` key (Task 1); the commission's opening (Task 3), which the finish's own new commissions follow.

- [ ] **Step 1: finish.** Rewrite it whole, keeping its Slate case and the existing mechanics: returns, one round, filing paths, held stories. Add the spec's "Desk: finish" content:
  - Read each page beside the budget entry or reporting it was written from, and restore the subject's size where the page tells it smaller.
  - Read each limit as a fact about the subject. Standards' list of what it could not examine, and the newsroom's procedure, are the desk's reasons. Where the reporting holds a fact that answers the doubt, the page prints that fact.
  - The lead gives its news a size.
  - The fold: return the receiving story with `finish.md` naming the companion's facts and their source descriptors, or revise the receiving article; then the makeup places the companion in `folded`.
  - `finish.md` is the second-round writer's note, so instructions for the page stay apart from the desk's reasons.
  At most one new plainly hypothetical case. It must keep the skill readable in one sitting.
- [ ] **Step 2: make-up.** Add one sentence: a story or brief whose news now runs inside another is placed in `folded`, and `finish.md` says where it went. Keep the hypothetical storage-service case.
- [ ] **Step 3:** Run `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette doctrine`. Expected: PASS.
- [ ] **Step 4: Commit** with message `Finish each page at the size of its reporting and fold its companion in`.

### Task 5: The writer

**Tier:** most capable (skill text).

**Files:**
- Modify: `gazette/skills/writer/shift/SKILL.md`
- Modify: `gazette/skills/writer/write-tight/SKILL.md` (rewrite whole)

- [ ] **Step 1: writer/shift**, per the spec's "Writer: shift and write-tight":
  - The news of a new capability includes what the thing is and what it makes possible, and it goes in the first paragraph.
  - The observer's entry and the reporting set the story's size. Where the commission tells the subject smaller, the writer writes at the size they support within the commission's shape.
  - In the desk's note, the writer carries out the instructions for the page, and the newsroom's account of its checking stays off the page.
  Keep the mapping-council hypothetical.
- [ ] **Step 2: write-tight.** Rewrite it whole and keep its three cases: the USA Today writing guide (Love Canal and Schlafly), the Ritchie obituary, and Wine. Say plainly that what a new thing is and does is the news, while familiar history is what the Love Canal edit cuts. Add a paragraph on limits: a limit is a fact about the subject, stated once beside the claim; where the reporting holds a fact that answers the doubt, print that fact in place of the doubt. Let the Wine commentary carry the demonstration with its exact quotation ("more work is expected before the final release is made") and the fact that some had used Wine for years to run games and office software. Keep the existing quotations exactly as they stand in the file. Keep or tighten the sync-engine hypothetical.
- [ ] **Step 3:** Run `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette doctrine`. Expected: PASS.
- [ ] **Step 4: Commit** with message `Put what a thing is and does at the top and state each limit once, about the subject`.

### Task 6: Standards

**Tier:** most capable (skill text).

**Files:**
- Modify: `gazette/skills/standards/check-the-facts/SKILL.md`
- Modify: `gazette/skills/standards/shift/SKILL.md` (at most a clause)

- [ ] **Step 1: check-the-facts**, per the spec's "Standards" section:
  - A page that tells a capability smaller than the record shows, or leaves out what its subject is, announces less, with the same weight as an overclaim, and its repair names what the record establishes.
  - Each limit on the page is read as a claim about the subject. A sentence about what the newsroom did or did not check gives the reader no fact about the software, and its repair is the subject fact or a cut.
  - Claims standards could not examine are named for the desk as facts about the record.
  Keep the Edison, xz, build-service and token cases, and add no new case. Rewrite each changed paragraph whole.
- [ ] **Step 2: standards/shift.** At most one clause: a page's force includes what its subject is and its size.
- [ ] **Step 3:** Run all three checks. Expected: PASS.
- [ ] **Step 4: Commit** with message `Read a page that shrinks its subject as announcing less`.

### Task 7: Desk exercise and report (controller)

Not a subagent task. After the final review, build `cargo build -p gazette`, run `/tmp/cargo-target-gazette/debug/gazette exercise --exercise gazette/exercises/desk --output /var/mnt/scratch/work/craft-significance/exercise-after`, and read `front-page.md` and the commissions beside `/var/mnt/scratch/work/craft-significance/exercise-baseline`. Write `/var/mnt/scratch/work/craft-significance/REPORT.md`.
