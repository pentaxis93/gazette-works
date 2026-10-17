# Tell It in the Reader's Words Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every page is written in the words of a reader who follows the agentic internet and has never heard the forge's names for its parts, with every fact, figure, person and limit kept; the press prints Gazette's disclosure once on every page, and an article adds a sentence only for a particular stake.

**Architecture:** The press owns the standing disclosure as fixed text and prints it in every page's footer; the article's `disclosure` becomes an optional particular stake printed with its story. The reader page, one charter clause, a new writer skill `say-what-it-is` and revisions to eight skills carry the craft, written last by the most capable tier from the finished runtime. The desk exercise is unchanged.

**Tech Stack:** Rust 2024 (rust-version 1.98), serde, serde_json, schemars 1, maud, the existing `gazette`, `gazette-fakes` and `agent-launch` crates.

**Spec:** `docs/superpowers/specs/2026-10-17-readers-words-design.md`

**Design research:** The reference library (pentaxis93-library, 70 books) was searched for journalism, newspaper, plain language, readability, jargon, lay reader and technical writing in cards and tables of contents and holds nothing on the question; the spec's citations (Seelye's CJR 1983 passage on USA Today's writing guide, Orwell's "Politics and the English Language", Markoff's 1988 worm story as reproduced in RISKS 7.70, Romano's "We Are Pragmatic") are the craft's material.

## Global Constraints

- Everything in the repository is public copy. Doc comments become the tool's and each field's description and are the role's only description of the article; they, the skills, the reader page, the charter clause, the docs and every commit message follow the publisher's prose rules: describe the thing from the thing, no sentence true of every case, state positively, no rhetorical questions, examples from real journalism or plainly hypothetical, never name another site or product in WeForge documentation.
- Skills carry no field names, file formats or tool argument names: a skill names the tool that files a hand-over and says what the hand-over is for. The prompt test `no_prompt_describes_a_field` in `crates/gazette/tests/handovers.rs` enforces the list it holds and gains `"\"disclosure\""` in Task 2.
- Skills are open questions from the tradition with worked examples from real journalism or plainly hypothetical cases; they carry no record of past trials, no reference to any edition, trial or page, and no lists of what not to do.
- The branch `readability` starts from `reader-knowledge` at `4acc3ab`, whose suite passes (467 tests); the two changes ship to `main` together or in that order.
- Build and test with a private target directory: `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target`. Run one cargo process at a time. `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass at every commit.
- The standing disclosure is the fixed text `Gazette is WeForge’s own newspaper and a project on the forge it covers.` (typographic apostrophe), the constant `DISCLOSURE` in `crates/gazette/src/render/mod.rs`.
- The craft tasks (2 and 3) are written by the most capable tier, `claude-opus-5-5`; route their implementers accordingly. Task 1 goes to the standard tier.
- Commit messages describe the current work for a reader who knows nothing of its history.
- One change per live test: the live day in Task 5 tests this change alone.

## Review Focus

- An article filed with a blank particular stake (`"disclosure": "  "`): refused with "the article's disclosure is blank", as a blank title is (Task 1 tests it).
- A retained article from before this change, whose `disclosure` is a string: parses, and the string prints as its stake, so an older story re-rendered by a correction keeps its own sentence (Task 1 tests it through `Article::parse`).
- A corrected block spliced into a dated page whose footer carries no standing disclosure: the footer gains the sentence as its first paragraph and the block prints only a particular stake (Task 1 tests it).
- A story with a particular stake on the front page and on its own page: the stake prints once with the story, the standing sentence once in the footer, and the talker without a stake prints the footer's sentence only (Task 1's day test).
- A skill that names the article's field in quotes: the prompt test refuses it (Task 2).

---

### Task 1: The standing disclosure in the press and the article's particular stake

**Files:**
- Modify: `crates/gazette/src/article.rs` (the `Article` struct's `standfirst` and `disclosure` doc comments and type, `problems`, `parse_retained`)
- Modify: `crates/gazette/src/render/mod.rs` (the `DISCLOSURE` constant, the story page's body and footer, the sources page's footer, its tests)
- Modify: `crates/gazette/src/render/edition.rs` (`render_edition`'s footer and archive, `full_story`, `brief`, `correct_edition_page`, its tests)
- Modify: `crates/gazette/src/tools/articles.rs`, `crates/gazette/src/tools/mod.rs`, `crates/gazette/src/published.rs` (test fixtures only)
- Modify: `crates/gazette-fakes/src/harness.rs` (`base_article`, the briefs' article, a `stake` writer mode)
- Modify: `crates/gazette/tests/render.rs`, `crates/gazette/tests/delivery_lib.rs` (fixtures), `crates/gazette/tests/day.rs` (new test)
- Modify: `docs/gazette-design.md` ("Pages, archive and feed", the paragraph on the disclosure)

**Interfaces:**
- Produces: `pub const DISCLOSURE: &str` in `render/mod.rs`; `Article.disclosure: Option<String>` with `#[serde(default, skip_serializing_if = "Option::is_none")]`; `full_story(store, story, article, date, lead, notice)` and `brief(store, story, article, notice)` in `edition.rs` lose their `disclosure: bool` parameter and print `article.disclosure` when present as `p class="disclosure"` after the body.

- [ ] **Step 1: Write the failing unit tests.** In `article.rs`'s tests: `a_blank_stake_is_refused_and_an_absent_one_is_not` (an article JSON with `"disclosure": "  "` yields the problem `the article's disclosure is blank`; the same JSON without the key parses with `disclosure == None`; with `"disclosure": "Gazette's runtime is this story's subject."` it parses to `Some`). In `render/mod.rs`'s tests, extend the story-page test at the `assert!(html.contains(r#"<footer><p class="disclosure">D</p>…"#))` line: the footer is `<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href="/stories/story-1/sources/">Sources</a></p><p>Published by Gazette.</p></footer>` and the body ends `…<p class="disclosure">D</p></article>`; the sources page's footer carries the same first paragraph. In `edition.rs`'s tests: the front page footer and the dated page footer begin `<footer><p class="disclosure">Gazette is WeForge’s…</p>`, the archive's footer is `<footer><p class="disclosure">Gazette is WeForge’s…</p><p>Published by Gazette.</p></footer>`, the lead with `disclosure: Some("Disclosed <fully>.")` prints `<p class="disclosure">Disclosed &lt;fully&gt;.</p>` once inside its block, and a talker with `None` prints no `class="disclosure"` in its block. Rewrite `a_page_with_a_disclosure_in_every_block_keeps_one_in_the_corrected_block` as `a_corrected_block_on_a_page_without_the_standing_disclosure_adds_it_to_the_footer`: the same old-shape page corrected with an article whose `disclosure` is `None` yields a lead block with no `class="disclosure"` and a footer beginning `<footer><p class="disclosure">Gazette is WeForge’s…</p><p><a href="/editions/">`.

- [ ] **Step 2: Run them to verify failure.** `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test -p gazette --lib article:: render::`; expected: compile errors on `Option` and failed assertions.

- [ ] **Step 3: Implement.** In `article.rs`: `disclosure: Option<String>` with the doc comment "Gazette's particular stake in this story's subject, beyond being WeForge's own newspaper, when it has one: a story about Gazette's own repository, runtime or publication says so here, in one sentence. The press prints the standing disclosure on every page." and `standfirst`'s doc comment "The sentence under the headline that tells a stranger what happened and what it means, read once."; `problems` checks `disclosure` for blankness only when present. In `render/mod.rs`: `pub const DISCLOSURE`, the story page's footer printing it first and the body printing `article.disclosure` when present after the blocks, the sources page's footer gaining it. In `edition.rs`: the footer prints `DISCLOSURE`; `full_story` and `brief` print the article's own when present; the archive footer gains it; `correct_edition_page` splices the block as now and, when the page's `<footer>` lacks `<p class="disclosure">DISCLOSURE</p>`, inserts it immediately after `<footer>`. Fix the fixtures in `tools/articles.rs`, `tools/mod.rs`, `published.rs`, `tests/render.rs` and `tests/delivery_lib.rs` so they compile (`Some(...)` where a struct literal sets it; JSON strings parse unchanged).

- [ ] **Step 4: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test -p gazette --lib`; expected pass.

- [ ] **Step 5: Write the failing day test** in `crates/gazette/tests/day.rs`:

```rust
#[test]
fn every_page_discloses_once_and_a_particular_stake_prints_with_its_story() {
    let world = World::new();
    world.plan(json!({"writer": ["stake", "default", "default"]}));
    succeeded(&world.day(DATE));
    let standing = "Gazette is WeForge’s own newspaper and a project on the forge it covers.";
    let stake = "Gazette’s own runtime is this story’s subject.";
    let front = text(&world, "index.html");
    assert_eq!(front.matches(standing).count(), 1, "{front}");
    assert_eq!(front.matches(stake).count(), 1, "{front}");
    for page in ["editions/index.html", &format!("editions/{DATE}/index.html")] {
        assert_eq!(text(&world, page).matches(standing).count(), 1, "{page}");
    }
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(lead.matches(standing).count(), 1, "{lead}");
    assert_eq!(lead.matches(stake).count(), 1, "{lead}");
    let talker = text(&world, &format!("stories/{DATE}-registration-delay/index.html"));
    assert_eq!(talker.matches(standing).count(), 1, "{talker}");
    assert_eq!(talker.matches(r#"class="disclosure""#).count(), 1, "{talker}");
}
```

The plan's list is consumed per writer invocation, as `a_missing_hand_over_names_its_tool` in `tests/handovers.rs` shows; the first invocation is the lead's writer.

- [ ] **Step 6: Run it to verify failure**, then implement in `harness.rs`: `base_article` and the briefs' default article carry no `disclosure`; the writer's `"stake"` mode sets `article["disclosure"] = json!("Gazette’s own runtime is this story’s subject.")` before filing through the tool.

- [ ] **Step 7: Run** the whole suite with the private target; expected pass. Then `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`.

- [ ] **Step 8: Document.** In `docs/gazette-design.md`, the paragraph beginning "Each story page carries a Gazette byline" says: every page prints Gazette's standing disclosure once in its footer; an article carries a sentence of its own only for a particular stake, printed once with the story; the article's fields are `title`, `standfirst`, `body` and the optional `disclosure`.

- [ ] **Step 9: Commit**

```bash
git add crates docs/gazette-design.md
git commit -m "Print Gazette’s disclosure once on every page and let a story add its particular stake"
```

---

### Task 2: The reader page, the charter's clause and the writer's craft (most capable tier)

**Files:**
- Modify: `gazette/reader.md`, `gazette/charter.md` (the sentence beginning "In the telling, prefer events over abstractions")
- Create: `gazette/skills/writer/say-what-it-is/SKILL.md`
- Modify: `gazette/skills/writer/shift/SKILL.md`, `write-tight/SKILL.md`, `write-a-brief/SKILL.md`, `use-the-page/SKILL.md`
- Modify: `crates/gazette/src/doctrine.rs` (`SKILLS` gains `(Role::Writer, "say-what-it-is", include_str!(…))` between the writer's `shift` and `use-the-page`)
- Modify: `docs/gazette-newsroom-design.md` (the roles table's writer row), `docs/gazette-design.md` ("The reader")
- Test: `crates/gazette/tests/handovers.rs` (`no_prompt_describes_a_field`), `crates/gazette/tests/budget.rs`

Material: the spec's sections "Why", "The reader page", "The charter" and "The writer", with its citations. The reader page gains, in the publisher's voice and as the standing finding, what the reader knows (Git, a pull request, a code review, a release, a key that signs a commit, what an agent working on a language model can do) and what they have never met (WeForge's and Radicle's names for the parts of the forge: a seed, a node, a delegate, a registry, a signing identity, a patch as the forge means it), each reaching them by what it does, and that they read each sentence once; the rest of the page stands. The charter's clause: "and the reader's words over the project's names for its parts." `say-what-it-is` opens with a title and a one-line description, puts Orwell's question to each sentence, teaches the move (name the thing by what it is or does for the reader; the person, the model or the project that acted as the sentence's subject; one idea to a sentence; the number beside the thing it measures; the project's term printed once beside the plain description where the reader will meet it again, as Markoff's "the computer's master software, or operating system"), carries Markoff's worm story and Neuharth's "We're Living Longer" as worked examples with their citations as the spec gives them, carries the invented scheduling tool's "steward" case as its hypothetical, and closes on the read-aloud test addressed to the reader on the reader page. `write-tight` gains one paragraph: one idea to a sentence, the qualifications a claim needs each in a sentence of their own beside the claim. `write-a-brief` says the paragraph is told in the same words. `use-the-page` says a table's labels are the reader's words for the things compared. The writer's shift names the new skill among its techniques. Quotations are verbatim from the spec's citations.

- [ ] **Step 1: Write the failing tests.** Add `"\"disclosure\""` to the word list in `no_prompt_describes_a_field`. Add to `tests/budget.rs`:

```rust
#[test]
fn the_writers_skills_say_what_it_is() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let writer = world.prompt("writer-client-arrives-1");
    assert!(skills(&writer).contains("# Say what it is"), "the writer's skills lack the new technique");
    let standards = world.prompt("standards-1");
    assert!(!skills(&standards).contains("# Say what it is"));
}
```

- [ ] **Step 2: Run to verify failure**: `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test -p gazette --test budget the_writers_skills_say_what_it_is`.

- [ ] **Step 3: Write** the reader page, the charter's clause, the new skill, the revised writer skills, the `SKILLS` entry and the docs, reading each file whole first and regenerating a paragraph rather than patching a clause where its direction changes. Read the reader page and `say-what-it-is` aloud once.

- [ ] **Step 4: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test -p gazette --test handovers --test budget doctrine::`; expected pass.

- [ ] **Step 5: Commit**

```bash
git add gazette/reader.md gazette/charter.md gazette/skills/writer crates/gazette/src/doctrine.rs crates/gazette/tests docs
git commit -m "Say what each thing is in the reader’s words"
```

---

### Task 3: The desk's, the reporter's, standards' and the reader's editor's craft (most capable tier)

**Files:**
- Modify: `gazette/skills/desk/write-the-front-page/SKILL.md`, `commission-the-writing/SKILL.md`, `finish/SKILL.md`
- Modify: `gazette/skills/reporter/give-the-desk-the-news/SKILL.md`, `establish-the-story/SKILL.md`
- Modify: `gazette/skills/standards/check-the-facts/SKILL.md`
- Modify: `gazette/skills/readers-editor/read-as-the-reader/SKILL.md`, `write-the-memo/SKILL.md`

Material: the spec's sections "The desk", "The reporter", "Standards" and "The reader's editor". In substance: `write-the-front-page` adds the test a headline meets before it runs, that a stranger could repeat it in their own words, and says the standfirst tells what happened and what it means in one sentence read once; `commission-the-writing` names the subject by what it is to the reader and, where the record's own term must reach the page, says so and gives the plain description to print beside it; `finish` gains the reader's read of the words after the page's news is settled, rewriting each sentence the reader on the reader page would stop at (the term without its description, the sentence carrying three ideas, the mechanism standing where the record names who acted, the figure apart from the thing it measures) while keeping every fact, figure, person and limit, cutting a particular stake that restates the standing disclosure, and stays the last hand on the words; `give-the-desk-the-news` names each thing the story turns on by what it does, the first time, beside the record's term; `establish-the-story` gains the authorship finding (who did the work as the record names them, models, tools and people, with what a signature cannot prove stated once beside the attributed account) as a paragraph or as its hypothetical case, with no dated Gazette example; `check-the-facts` reads a plain description for whether it means what the record means, with the hypothetical pair (the server that keeps a copy of each project registered with it, and the server that runs the forge) and a repair that is a plainer exact description; `read-as-the-reader` records in the first impression the words and sentences where the reader stopped and what they took them to mean, then traces each to where it entered the page; `write-the-memo` names those words to the role that introduced them and carries forward a description that worked. Each skill keeps at most three worked examples and its role's set stays readable in one sitting.

- [ ] **Step 1: Write** the revised skills, reading each whole first and regenerating a paragraph rather than patching a clause where the direction changes. Read `finish` and `check-the-facts` aloud once.

- [ ] **Step 2: Run** `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test -p gazette --test handovers --test budget --test learning doctrine::`; expected pass (the prompt tests read the skills).

- [ ] **Step 3: Commit**

```bash
git add gazette/skills
git commit -m "Finish each page in the reader’s words and check a plain description by its meaning"
```

---

### Task 4: Final verification

**Files:** none new.

- [ ] **Step 1:** `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo test` → all pass; `cargo clippy --all-targets -- -D warnings` → clean; `cargo fmt --check` → clean.

- [ ] **Step 2: Read the craft once as a role would.** Read every changed skill, the reader page and the charter in sequence for a writer, then for the desk; confirm no skill names a field, no skill refers to an edition or trial, and each worked example is real journalism cited as the spec cites it or plainly hypothetical.

- [ ] **Step 3: Rewrite one page by hand as the test of the craft.** Take a retained story page from an earlier day's newsroom under `/var/lib/orca/.local/state/gazette-trials/` and, following `say-what-it-is` and `finish`, rewrite its first five paragraphs in the reader's words with every fact kept; record the before and after in the final report as the evidence that the craft can be followed. The rewrite stays out of the repository.

---

### Task 5: The live test

**Files:** none in the repository.

The spec's acceptance: one zero-history day from this head, dated to its UTC slot, with the site empty, published live; it passes when the outcome is `published`, every page prints Gazette's disclosure once in its footer, and the lead, read by the reader's editor in its memo and by the publisher, reads through once without a word the reader on the reader page would stop at, with every fact, figure, person and limit the reporting established still on the page.

- [ ] **Step 1: Build the binary from the branch head**: `CARGO_TARGET_DIR=/var/mnt/bulk/work/readability-target cargo build --release -p gazette`; copy `release/gazette` to a new trial directory `/var/lib/orca/.local/state/gazette-trials/<YYYYMMDD>-1/bin/`, with `gazette.toml` and `run-day.sh` copied from `gazette-trials/20261016-3` and their paths changed to the new directory, and `source-commit` holding the head's hash.

- [ ] **Step 2: Reset to zero history.** On the weforge host (`ssh weforge`): as the `gazette` user remove `current` and `releases` under `/var/www/gazette`, keeping `.ssh`. Archive the 20261016-3 newsroom as `newsroom-retained.tar.gz` beside it and delete the directory.

- [ ] **Step 3: Run the day** for today's UTC date: `run-day.sh <date>`; the exit file reads `exit 0`.

- [ ] **Step 4: Read the result.** `gazette inspect --config <trial>/gazette.toml --date <date>` reports `published`. Fetch `https://gazette.weforge.build/`, the lead's story page, the dated edition and the archive, and count the standing disclosure on each: one. Read the lead's page as the reader on the reader page and list every word that reader would stop at. Read `craft/memos/<date>.md`. Keep the newsroom.

- [ ] **Step 5: Report** the outcome, the lead's headline, standfirst and first paragraphs, the words the reader would stop at, the facts the reporting established and whether each reached the page, and the memo's judgment, to the publisher. The reading decides whether the patch ships.
