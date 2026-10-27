# The Craft's Home, Expand Step: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The works states every filing shape it parses in each shift's prompt from the definitions its parsers use, and runs from a configured checkout of `gazette-craft` when one is named, behaving as today when none is.

**Architecture:** A new `filing` module holds one definition per parsed file, a `Shape` of `Rule`s, from which both the acceptance's problems and the prompt's `# Filing` section come; every shift's acceptance returns typed `Problem`s and its `Filing` names its shapes. A `craft::Craft` handle abstracts where the craft is read from: the newsroom's private `craft/` repository in its nested layout, or a checkout of `gazette-craft` in the plugin layout, with the day's revision recorded at day start, and the memo shift's commit signed under Gazette's key, merged with the developers' heads in a signed merge and pushed, so Gazette's `main` only ever moves forward. Memos are read from the record clone when the checkout is in use.

**Tech Stack:** Rust 2024 workspace (`crates/gazette`, `crates/gazette-fakes`), git plumbing through `crate::git`, Radicle through `rad` on PATH, serde and schemars for records, maud for rendering, the `World` integration harness with the fakes binary standing in for `claude`, `codex` and `rad`.

**Spec:** `docs/superpowers/specs/2026-10-27-gazette-craft-design.md`. This plan covers the spec's **Expand** state only. The **Switch** is the infrastructure's (a request issue, Task 12). The **Contract** state is planned after the guest runs from the checkout; its contents are listed at the end.

## Global Constraints

- Every merged state of the works runs a day on the guest as the guest is. The `craft` configuration key is optional; absent, every behaviour is today's.
- Configuration parsing keeps `deny_unknown_fields`; no key is removed in this plan.
- Where the works reads a thing a role filed, the works states its shape in the prompt. No skill in `gazette/skills` states a parser label (`**What the records establish.**`, `**What they do not.**`, `**Checked by.**`), a section title the parser requires, a paragraph order or a count rule.
- Every acceptance problem is one of: a `Rule` the shift's `Filing` states, a tool's reply, or an I/O or configuration failure. The acceptance runs no check on a written file that no `Rule` states.
- The prompt carries skill text inline, with any frontmatter stripped.
- Craft commits in a checkout are signed through Gazette's agent, as the record's are. Private-craft commits stay as they are.
- Public copy: every file, test name, message and commit describes the current work for a reader who knows nothing of its history. No em-dashes.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass after every task. Use a private `CARGO_TARGET_DIR` under `/var/mnt/bulk/work`.
- Tests follow the repository's style: integration tests through `tests/support::World` and the fakes; unit tests beside the code. Test names are sentences in snake case.

## Review Focus

1. The node is down or `rad sync` times out at day start: the day runs on the checkout's current `main` and the result says the fetch failed, instead of the day failing. Test in Task 10.
2. A crashed memo shift left the checkout mid-merge or detached at 00:00, or a person left it mid-rebase: day start heals it and the day runs. Test in Task 10.
3. The `craft` key is set while the newsroom still holds a private `craft/`: the checkout wins, the private repository is left untouched, and nothing is written to it. Test in Task 8.
4. The record clone holds no memo for the previous edition (first day on the checkout, or a day whose memo failed): every prompt's memo section reads `None.`. Test in Task 9.
5. A checkout skill whose frontmatter lacks `description`: the shift fails with a message naming the file, not a prompt with a blank description. Test in Task 8.

---

### Task 1: The filing module and the `# Filing` section

**Files:**
- Create: `crates/gazette/src/filing.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod filing;`)
- Modify: `crates/gazette/src/tasks.rs:123-126` (`Filing`), `:146-215` (`prompt`), `:400-470` (`conclude`, `judge`: problems become `Vec<Problem>`)
- Modify: `README.md` and `docs/gazette-newsroom-design.md` (the prompt's sections gain `# Filing`)
- Test: `crates/gazette/src/filing.rs` (unit), `crates/gazette/tests/handovers.rs:40`

**Interfaces:**
- Produces, in `crate::filing`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Prose,
    OpensWith { ordinal: &'static str, label: &'static str },
    ThreeParagraphBox,
    SectionAfter { title: &'static str, after: &'static str },
    ListItemsOnly { title: &'static str },
    ItemsOrNone { title: &'static str },
    AtLeastOneItem { title: &'static str },
    EndsWith { title: &'static str },
    SourcesCounted,
    MaterialCounted,
    NamesOneOf { what: &'static str },
    FindingsOrHeld,
    Slug,
    StoryId,
    CommissionedOnce,
    LeadsTheEdition,
    CorrectsDelivered,
    SinglesOutPublished,
    QuotedFromMemo,
    RoleDirectory,
    SkillName,
    SkillDescription,
    SkillFrontmatter,
    PluginName,
    NoFilingForm,
    ToolFiled { tool: &'static str, file: &'static str },
}
impl Rule { pub fn statement(&self) -> String; }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    Rule { rule: Rule, text: String },
    Tool { tool: &'static str, text: String },
    Other(String),
}
impl Problem {
    pub fn text(&self) -> &str;
    /// The text, then for a rule problem a second line "Rule: {statement}" and for a tool problem "Filed through the {tool} tool."
    pub fn restated(&self) -> String;
    pub fn other(text: impl Into<String>) -> Problem;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skeleton { Prose, Findings, Skill, NestedSkill, Passage, Notice }

pub struct Shape {
    pub file: &'static str,
    pub holds: &'static str,
    pub skeleton: Skeleton,
    pub rules: &'static [Rule],
}

pub struct Filing {
    pub write: &'static str,
    pub tools: &'static [&'static str],
    pub shapes: &'static [Shape],
}
impl Filing {
    pub fn states(&self, rule: Rule) -> bool;
    /// `Problem::Rule`; `debug_assert!(self.states(rule))`.
    pub fn broke(&self, rule: Rule, text: impl Into<String>) -> Problem;
    pub fn section(&self) -> String;
}
pub fn skeleton(kind: Skeleton) -> &'static str;
```

- `Filing::section` renders:

```
# Filing

Write in the output directory: {write}. File through the tools: {tools}.

## {file}

{holds}

```
{skeleton text}
```

Rules:
- {rule.statement()}
- ...
```

  One `##` block per shape; each half of the leading line appears only when non-empty, as today's `filing_line` does. `Skeleton::Prose` renders no fenced block.

- `tasks::Filing` becomes a re-export of `filing::Filing` (`pub use crate::filing::Filing;`), and `prompt`'s `filing_line` section is replaced by `filing.section()`. The repair section lists `problem.restated()` per problem, each continuation line indented under its list item.
- `run_task_prepared`'s `accept` closure type becomes `impl Fn(&Path) -> Result<T, Vec<Problem>>`; `conclude` stores `problems.iter().map(Problem::restated)` for the repair and joins `Problem::text` with `"\n"` for the failure record. `first_problem` adapts `Result<T, Problem>`.

- [ ] **Step 1: Write the failing unit tests in `filing.rs`**

```rust
#[test]
fn every_rule_has_a_statement_that_names_what_it_checks() {
    // one assertion per variant; e.g.
    assert_eq!(Rule::OpensWith { ordinal: "first", label: "**What the records establish.**" }.statement(),
        "The first paragraph opens with **What the records establish.**");
    assert_eq!(Rule::SourcesCounted.statement(),
        "**Checked by.** says against N sources, where N is the number of distinct sources the page cites.");
    assert_eq!(Rule::QuotedFromMemo.statement(),
        "The passage appears in memo.md word for word; only its line wrapping may differ.");
    assert_eq!(Rule::ToolFiled { tool: "file_budget", file: "budget.json" }.statement(),
        "budget.json is filed with the file_budget tool.");
    assert_eq!(Rule::Prose.statement(), "The file is nonblank prose.");
    assert_eq!(Rule::NoFilingForm.statement(),
        "A skill states no label or section title the works checks; the works states the form of a filing, a skill states the judgment.");
    assert_eq!(Rule::SkillFrontmatter.statement(),
        "The skill opens with frontmatter giving its name and a one-sentence description.");
}

#[test]
fn a_filing_section_lists_each_shape_with_its_skeleton_and_rules() {
    const SHAPES: &[Shape] = &[Shape { file: "memo.md", holds: "the reader's editor's judgment of the edition", skeleton: Skeleton::Prose, rules: &[Rule::Prose] }];
    let filing = Filing { write: "memo.md", tools: &[], shapes: SHAPES };
    let section = filing.section();
    assert!(section.starts_with("# Filing\n\nWrite in the output directory: memo.md.\n\n## memo.md\n\nthe reader's editor's judgment of the edition\n\nRules:\n- The file is nonblank prose.\n"));
    assert!(!section.contains("```"));
}

#[test]
fn a_rule_problem_restates_its_rule_and_a_tool_problem_names_its_tool() {
    let filing = Filing { write: "memo.md", tools: &[], shapes: &[Shape { file: "memo.md", holds: "", skeleton: Skeleton::Prose, rules: &[Rule::Prose] }] };
    let problem = filing.broke(Rule::Prose, "memo.md is empty");
    assert_eq!(problem.restated(), "memo.md is empty\nRule: The file is nonblank prose.");
    assert_eq!(Problem::Tool { tool: "file_budget", text: "budget.json is missing".into() }.restated(),
        "budget.json is missing\nFiled through the file_budget tool.");
    assert_eq!(Problem::other("cannot read findings/: denied").restated(), "cannot read findings/: denied");
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --lib filing`
Expected: FAIL, module not found.

- [ ] **Step 3: Implement `filing.rs` as the Interfaces block gives it**

Statements are plain sentences; each names the label, title or tool the rule carries. `skeleton(Skeleton::Findings)` is defined in Task 2 and returns a placeholder here (`""`) so the module compiles; Task 2 fills it.

- [ ] **Step 4: Switch `tasks.rs` to the new types**

Change `Filing`, `prompt`, `run_task_prepared`, `judge`, `conclude` and `first_problem` as the Interfaces block says. Every `const ...: Filing` in `day/*.rs` gains `shapes: &[]` for now so the crate compiles; later tasks fill them. Every acceptance closure wraps its strings in `Problem::other` for now.

- [ ] **Step 5: Update the prompt-order test**

In `tests/handovers.rs:40` the section after `# Concrete paths` is now `# Filing`; assert the observer prompt contains `"\n# Filing\n\nWrite in the output directory: snapshot.md, notebook.md. File through the tools: record_source, file_budget.\n"` after the paths.

- [ ] **Step 6: Run the suite**

Run: `cargo test -p gazette` and `cargo clippy --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette/src/filing.rs crates/gazette/src/lib.rs crates/gazette/src/tasks.rs crates/gazette/src/day crates/gazette/tests/handovers.rs README.md docs/gazette-newsroom-design.md
git commit -m "State each shift's filing in its prompt from one definition"
```

---

### Task 2: The findings grammar as rules, with a skeleton

**Files:**
- Modify: `crates/gazette/src/findings.rs` (`parse` at `:12`, labels at `:26-28`, helpers `:107-179`)
- Modify: `crates/gazette/src/filing.rs` (`skeleton(Skeleton::Findings)`)
- Test: `crates/gazette/src/findings.rs` unit tests

**Interfaces:**
- Consumes `filing::{Rule, Problem}`.
- Produces:

```rust
pub const BOX: [(&str, &str); 3] = [("first", "**What the records establish.**"), ("second", "**What they do not.**"), ("third", "**Checked by.**")];
pub const MATERIAL: &str = "## Material findings";
pub const CHECKS: &str = "## Checks that held";
/// The rules of one findings file, in reading order; every shape of a findings file names this slice.
pub const RULES: &[Rule];
pub fn parse(text: &str) -> Result<Findings, Vec<Problem>>;
/// The reserved labels and titles no skill may state: the three box labels and the two section titles.
pub fn reserved() -> impl Iterator<Item = &'static str>;
```

- `RULES` is: `OpensWith` for each of `BOX`, `ThreeParagraphBox`, `SectionAfter { title: MATERIAL, after: "the box" }`, `SectionAfter { title: CHECKS, after: MATERIAL }`, `ItemsOrNone { title: MATERIAL }`, `ListItemsOnly { title: MATERIAL }`, `ListItemsOnly { title: CHECKS }`, `AtLeastOneItem { title: CHECKS }`, `EndsWith { title: CHECKS }`.
- `skeleton(Skeleton::Findings)` returns:

```
**What the records establish.** The claims the sources bear out, in one or two sentences a stranger can carry away.

**What they do not.** Where the record stops: the build nobody ran, the count nobody took, the claim you could not examine, each as a fact about the subject and its evidence.

**Checked by.** Standards, against N sources, before publication; M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.

## Material findings

- One sentence saying what the reader would have believed differently, then the passage, its evidence and the smallest repair the evidence supports.

Or, with no material findings, this section is one unbulleted line:

None.

## Checks that held

- One claim you checked and found standing.
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn each_problem_the_parser_reports_is_one_of_its_rules() {
    let bad = ["Unshaped.\n", "**What the records establish.** a\n\n**What they do not.** b\n\n**Checked by.** c\n\nfourth\n\n## Material findings\n\nNone.\n\n## Checks that held\n\n- x\n", /* one text per rule in RULES */];
    for text in bad {
        for problem in parse(text).unwrap_err() {
            match problem { Problem::Rule { rule, .. } => assert!(RULES.contains(&rule), "{rule:?}"), other => panic!("{other:?}") }
        }
    }
}

#[test]
fn the_skeleton_filled_in_parses_as_findings() {
    let filled = crate::filing::skeleton(crate::filing::Skeleton::Findings)
        .replace("N sources", "2 sources").replace("M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.", "1 material finding, repaired.")
        .replace("\n\nOr, with no material findings, this section is one unbulleted line:\n\nNone.", "");
    let findings = parse(&filled).unwrap();
    assert_eq!(findings.material.len(), 1);
    assert_eq!(findings.checks.len(), 1);
}

#[test]
fn reserved_labels_are_the_box_and_the_two_titles() {
    assert_eq!(reserved().collect::<Vec<_>>(), ["**What the records establish.**", "**What they do not.**", "**Checked by.**", "## Material findings", "## Checks that held"]);
}
```

Add `the_skeleton_shows_no_material_findings_as_one_unbulleted_line`: the skeleton's material findings section ends in the line `None.` on its own, and the skeleton with that line alone in the section parses with no material findings. Keep the existing `a_shaped_file_parses_into_its_box_and_lists` and the message assertions at `:246`, reading `problem.text()`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --lib findings`
Expected: FAIL (types).

- [ ] **Step 3: Implement**

`parse` builds every problem as `Problem::Rule { rule, text }` with today's texts (`findings.rs:37,42,56,63,81,89,94,157,171`), each mapped to its rule: `:37` → `OpensWith`; `:42` → `ThreeParagraphBox`; `:56` → `SectionAfter(MATERIAL)`; `:63` → `SectionAfter(CHECKS)`; `:81` → `ItemsOrNone`; `:89` → `EndsWith`; `:94` → `AtLeastOneItem`; `:157`, `:171` → `ListItemsOnly` with the section's title. Define `skeleton(Skeleton::Findings)` with the text above.

- [ ] **Step 4: Run, then commit**

Run: `cargo test -p gazette --lib findings`
Expected: PASS.

```bash
git add crates/gazette/src/findings.rs crates/gazette/src/filing.rs
git commit -m "Parse findings by the rules the prompt states"
```

---

### Task 3: Standards and the closing check state their shapes

**Files:**
- Modify: `crates/gazette/src/day/standards.rs:62-65` (FILING), `:98-190` (`accept_findings`, `material_count_problem`)
- Modify: `crates/gazette/src/day/closing.rs:30-33` (FILING), `:127-180` (`accept`)
- Test: unit tests in both files (`standards.rs:500-560` exist)

**Interfaces:**
- Consumes `findings::RULES`, `filing::*`.
- Produces `standards::FILING.shapes`:
  - `Shape { file: "findings/<slug>.md", holds: "standards' findings on one story or brief of the day, read as the text stands", skeleton: Skeleton::Findings, rules: FINDINGS_RULES }` where `FINDINGS_RULES` is `findings::RULES` followed by `SourcesCounted`, `MaterialCounted`, `NamesOneOf { what: "a story, a brief, a corrected page or the edition" }`.
  - The same for `findings/<story-id>.md` ("the findings on a corrected page") and `findings/edition.md` ("the findings on the snapshot line").
- `closing::FILING.shapes`: `findings/<slug>.md` (rules as above with `NamesOneOf { what: "a story or brief the closing check reads" }` and `FindingsOrHeld`), `held/<slug>.md` (`Skeleton::Prose`, rules `[Prose, NamesOneOf {..}, FindingsOrHeld]`, holds "what the reader would still be told wrongly and the evidence that shows it").
- `accept_findings(output: &Path, expected: &Expected, filing: &Filing) -> Result<BTreeMap<String, Findings>, Vec<Problem>>` (signature gains `filing`).

- [ ] **Step 1: Write the failing tests**

In `standards.rs` tests, beside the existing `:539-559` cases: assert the problems are `Problem::Rule` whose rules the FILING states.

```rust
#[test]
fn every_standards_problem_is_a_rule_the_filing_states() {
    // reuse the fixtures at :505-560; for each problem:
    // assert!(matches!(p, Problem::Rule { rule, .. } if FILING.states(*rule)))
}
```

In `closing.rs`: the same over the three closing problems (`:160-175`): `FindingsOrHeld` for "has both" and "is missing; file the findings, or hold", `NamesOneOf` for "names no story or brief the closing check reads".

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p gazette --lib day::standards day::closing`

- [ ] **Step 3: Implement**

Route `:145-146` (`Checked by says against ...`) through `filing.broke(Rule::SourcesCounted, ..)`, `material_count_problem` through `Rule::MaterialCounted`, the "names neither" problem through `NamesOneOf`, parse problems pass through, missing required files through `Rule::Prose` with today's text, and `"findings cannot be read"` as `Problem::other`.

- [ ] **Step 4: Run, then commit**

```bash
git add crates/gazette/src/day/standards.rs crates/gazette/src/day/closing.rs
git commit -m "State the findings shapes standards and the closing check accept"
```

---

### Task 4: The desk's shifts state their shapes

**Files:**
- Modify: `crates/gazette/src/day/conference.rs:16-19`, `:79-140`
- Modify: `crates/gazette/src/day/finishing.rs:30-38`, `:336-339`, `:463-560`, `:561-860`
- Modify: `crates/gazette/src/day/corrections.rs:19-22`, `:71-123`
- Modify: `crates/gazette/src/handover.rs` (`Makeup::check`, `Returns::check`, `check_return` return `Vec<Problem>` as `Problem::Tool`)
- Test: unit tests in each file

**Interfaces:**
- `conference::FILING.shapes`: `front-page.md` (Prose; holds "the desk's answers for each contender and the page it proposes"), `assignments/<slug>.md`, `budget-stories/<slug>.md`, `briefs/<slug>.md` (Prose each; rules `[Prose, Slug, CommissionedOnce, LeadsTheEdition]`; holds "a commission: what the story is, what it rests on and what the role must establish").
- `conference::commissions(output, directory, filing: &Filing) -> Result<Vec<String>, Vec<Problem>>`: slug errors → `Rule::Slug`; "commissioned in both" → `CommissionedOnce`; "the edition needs a story to lead" → `LeadsTheEdition`; read errors → `Problem::other`.
- `finishing::FIRST`, `SECOND`, `MAKE_UP` shapes: `finish.md` (Prose; holds "the desk's account of what the reporting changed and why the page stands as it does") plus the commission shapes for FIRST, and `ToolFiled` rules for `makeup.json` (`make_up`), `returns.json` (`return_work`), `articles/<slug>/article.json` (`revise_article`). Every problem about a tool-filed JSON (`decision`, `Makeup::check`, `Returns::check`, `check_revision`, `pointer_problems`, `unrepaired_problems`, `commissions_beside_makeup`, `NO_REVISION`) becomes `Problem::Tool { tool, text }` with the tool that files it.
- `corrections::FILING.shapes`: `notice.md` (`Skeleton::Notice`; holds "what the story said, what is right and that Gazette has corrected it, in plain sentences readers will read under the headline"; rules `[Prose]`), `ToolFiled { tool: "file_article", file: "article.json" }`. `skeleton(Skeleton::Notice)` returns `"A Gazette story on <date> said <what it said>. <What is right>. Gazette has corrected the story."`.

- [ ] **Step 1: Write the failing tests**

One test per file, in the pattern of Task 3: feed each problem branch a fixture and assert the problem's kind (`Rule` stated by the filing, or `Tool` naming `make_up`/`return_work`/`revise_article`/`file_article`). `finishing.rs` has fixtures from `:860` on; extend them.

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement** as the Interfaces block says, **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS, including `tests/day.rs`, `tests/corrections.rs` and `tests/handovers.rs`, which read failure texts (`Problem::text` keeps today's wording).

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day/conference.rs crates/gazette/src/day/finishing.rs crates/gazette/src/day/corrections.rs crates/gazette/src/handover.rs
git commit -m "State the shapes the desk's shifts accept"
```

---

### Task 5: The observer, reporter and writer state their shapes

**Files:**
- Modify: `crates/gazette/src/day/observing.rs:22-25`, `:76-127`
- Modify: `crates/gazette/src/day/reporting.rs:23-26`, `:88-104`, `:154-400` (`accept_sources`, `accept_interviews`)
- Modify: `crates/gazette/src/day/writing.rs:22-30`, `:89-104`, `:150-170`, `:227-248`
- Modify: `crates/gazette/src/budget.rs:144` (`Budget::check` returns `Vec<Problem>` as `Problem::Tool { tool: "file_budget", .. }`)
- Test: unit tests in each file

**Interfaces:**
- `observing::FILING.shapes`: `snapshot.md` (Prose; holds "one line saying what moved on the forge, then the day's reading"), `notebook.md` (Prose; holds "the observer's memory: the recorded sources under each budget entry"), `ToolFiled` for `budget.json` (`file_budget`) and `sources/<name>.json` (`record_source`). `Budget::check` and `accept_sources` problems are `Problem::Tool`.
- `reporting::FILING.shapes`: `reporting.md` (Prose; holds "the reporter's hand-over to the desk: what the story is, what the record establishes and what it does not"), `ToolFiled { record_source, "sources/<name>.json" }`. `accept_interviews` problems are `Problem::Other` (they concern the interview command's own files) except `questions says {}; questions.md numbers {counted}` which is `Problem::Other` too; the interview command is not a filing of this shift.
- `writing::STORY.shapes`: `writing.md` (Prose; holds "the writer's note to the desk: where the piece departs from its commission and why"; rule `[Prose]`, and the acceptance moves from `note` to `prose`, so a blank note is a problem), `ToolFiled { file_article, "article.json" }`. `writing::BRIEFS.shapes`: `ToolFiled { file_brief, "briefs/<slug>/article.json" }` only.

- [ ] **Step 1: Write the failing tests** (pattern of Task 3; include `writing.md` blank → `Rule::Prose`)
- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement**, **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS; `tests/budget.rs` failure texts unchanged.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day/observing.rs crates/gazette/src/day/reporting.rs crates/gazette/src/day/writing.rs crates/gazette/src/budget.rs
git commit -m "State the shapes the observer, reporter and writer file"
```

---

### Task 6: The memo shift states its shapes and refuses form in a skill

**Files:**
- Modify: `crates/gazette/src/day/memo.rs:25-28`, `:219-440` (`accept`, `accept_skills`, `accept_correction`, `accept_passage`, `entries`)
- Modify: `crates/gazette/src/doctrine.rs:187` (`skill_description` stays; add `skill_frontmatter`)
- Modify: `crates/gazette/src/filing.rs` (`skeleton(Skeleton::Skill)`, `skeleton(Skeleton::NestedSkill)`, `skeleton(Skeleton::Passage)`, `form_stated`)
- Modify: `crates/gazette/src/craft.rs` (`Layout`, `plugin_name`)
- Test: `crates/gazette/src/day/memo.rs` unit tests; `crates/gazette/tests/learning.rs`

**Interfaces:**
- Produces `craft::Layout { Nested, Plugin }`, with the doc comments Task 8's interface gives it, and two static filings chosen by it through `memo::filing(layout)`; until Task 8 gives the shift a craft to ask, the memo shift uses `Layout::Nested`:
  - Common: `memo.md` (Prose; holds "the reader's editor's judgment of the edition, one page, addressed to the role whose choice made the difference"), `reader.md` (Prose; holds "the standing finding about the reader, filed only when evidence supports a change"), `corrections/<story-id>.md` (`Skeleton::Notice`; rules `[Prose, StoryId, CorrectsDelivered]`; holds "a correction notice: the story, the mistaken claim, the right account and its evidence by descriptor path or public address"), `singled-out/<story-id>.md` (`Skeleton::Passage`; rules `[Prose, StoryId, SinglesOutPublished, QuotedFromMemo]`; holds "the memo's passage about that story").
  - `NESTED` adds `skills/<role>/<name>/SKILL.md` (`Skeleton::NestedSkill`; rules `[Prose, RoleDirectory, SkillName, SkillDescription, NoFilingForm]`; holds "a complete replacement of one skill: judgment and technique, never the form of a filing").
  - `PLUGIN` adds the same file with `Skeleton::Skill` and the rules `[Prose, RoleDirectory, SkillName, SkillFrontmatter, PluginName, NoFilingForm]`.
- Each layout's skeleton shows the opening its parser reads. `skeleton(Skeleton::Skill)` returns:

```
---
name: <role>-<name>, or <role> for the shift skill
description: <one sentence saying when the role reaches for this skill>
---

# <Title>

<The judgment and the technique, with an example from real journalism or plainly hypothetical.>
```

  `skeleton(Skeleton::NestedSkill)` returns:

```
# <Title>

<One sentence saying when the role reaches for this skill.>

<The judgment and the technique, with an example from real journalism or plainly hypothetical.>
```

  and `skeleton(Skeleton::Passage)` returns `"<The memo's sentences about this story, word for word.>"`.
- `craft::plugin_name(role, name) -> String`: the role's name for its shift skill, `<role>-<name>` for a technique; the plugin's name for the skill and its directory under `skills/`.
- `filing::form_stated(text) -> Option<&'static str>`: the first of `findings::reserved()` or `# Filing` that a line of `text` contains anywhere; the doctrine test and the memo acceptance share it.
- `doctrine::skill_frontmatter(text: &str) -> Option<(String, String, &str)>`: `(name, description, body)` when the text opens with a `---` block holding `name:` and `description:`; `None` otherwise.
- `memo::accept_skills(output, role_name, filing: &Filing, layout: Layout) -> Result<..., Vec<Problem>>`: `Role::parse` failure → `RoleDirectory`; name check → `SkillName`; empty prose → `Prose`; in `Nested`, empty `skill_description` → `SkillDescription`; in `Plugin`, missing or incomplete frontmatter → `SkillFrontmatter` with text `"{label} needs frontmatter with name and description"`, no text after it → `Prose`, and a frontmatter name other than `plugin_name(role, name)` → `PluginName` with text `"{label} is named {named}; the plugin names it {expected}"`; `form_stated(body)` → `NoFilingForm` with text `"{label} states {found:?}; the works states the form of a filing, a skill states the judgment"`.
- `accept_correction`: `.md` suffix and `StoryId` errors → `StoryId`; undelivered → `CorrectsDelivered`. `accept_passage`: bad id → `SinglesOutPublished`; not in memo → `QuotedFromMemo`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_filed_skill_that_states_a_findings_label_is_refused_as_form() {
    // output dir with skills/standards/check-the-facts/SKILL.md containing "**Checked by.** reads ..."
    // expect exactly one Problem::Rule { rule: Rule::NoFilingForm, text } with text ending "a skill states the judgment"
}
#[test]
fn a_plugin_layout_skill_needs_frontmatter_and_a_nested_one_a_description_line() { .. }
#[test]
fn a_plugin_skill_carries_the_name_the_plugin_gives_it() { .. } // shift and technique, each misnamed then named
#[test]
fn a_plugin_skill_with_an_empty_body_is_refused_as_prose() { .. }
#[test]
fn every_memo_problem_is_a_rule_the_filing_states() { .. } // fixtures for each branch, a label in mid-sentence among them
```

Add to `tests/learning.rs` an integration test `a_skill_revision_that_states_a_filing_label_is_repaired_before_anything_is_committed`, using a new fakes memo mode `form-in-skill` (add to `crates/gazette-fakes/src/harness.rs` `memo`, writing `skills/standards/check-the-facts/SKILL.md` with a `**Checked by.**` line); assert the repair prompt (`world.prompts("readers-editor")[1]`) contains `"Rule: A skill states no label or section title the works checks"` and `craft_log()` is `["File the memo for ...", "Founding craft"]`.

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement**, **Step 4: Run the suite**

Run: `cargo test -p gazette --test learning` and `cargo test -p gazette`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/day/memo.rs crates/gazette/src/doctrine.rs crates/gazette/src/filing.rs crates/gazette/src/craft.rs crates/gazette-fakes/src/harness.rs crates/gazette/tests/learning.rs
git commit -m "Hold the reader's editor's revisions to judgment"
```

---

### Task 7: The founding skills lose their form

**Files:**
- Modify: `gazette/skills/standards/shift/SKILL.md`, `gazette/skills/standards/check-the-facts/SKILL.md`, `gazette/skills/desk/finish/SKILL.md:102-104`, `gazette/skills/readers-editor/shift/SKILL.md:12-18`, `gazette/skills/readers-editor/write-the-memo/SKILL.md`
- Modify: `crates/gazette/src/doctrine.rs` tests (add one), `crates/gazette/tests/handovers.rs:637`
- Modify: `docs/gazette-newsroom-design.md` (the shape of a filing is the works' to state)
- Test: `doctrine.rs`, `tests/handovers.rs`

**Interfaces:** none new.

- [ ] **Step 1: Write the failing test in `doctrine.rs`**

```rust
#[test]
fn no_founding_skill_states_a_filing_label_or_heading() {
    for (role, name, text) in SKILLS {
        assert_eq!(crate::filing::form_stated(text), None, "{}/{name} states the form of a filing", role.name());
    }
}
```

- [ ] **Step 2: Run to verify it fails** (standards' shift, check-the-facts and desk's finish fail)

- [ ] **Step 3: Rewrite the skills**

Remove from `standards/shift` the fenced template and the paragraphs that explain each label and the counts (the block from "Every file takes the same shape" through "Under `## Checks that held`, give one list item for each claim you checked and found standing."), keeping the judgment: read the three paragraphs aloud as the reader meets them; open each material finding with what the reader would have believed differently, since the notebook quotes that sentence; a check that held is one claim examined and found standing. Refer to the parts as "the box", "the material findings", "the checks that held". In `check-the-facts`, the sentence "Name each material claim you could not examine in **What they do not.**" becomes "Name each material claim you could not examine where the box says what the records do not establish". In `desk/finish:102-104`, "which each findings file gives under **What they do not.**" becomes "which each findings file gives where it says what the records do not establish". In `readers-editor/shift:12-18`, the file-naming sentences stay (file names are not form the memo shift's parser checks beyond the rules its filing states) but "Each file holds the memo's passage about that story word for word; only its line wrapping may differ" leaves, since the filing section states it. In `write-the-memo`, remove any sentence stating where a paragraph goes. Read each edited skill aloud once; every remaining sentence is judgment or technique.

- [ ] **Step 4: Replace the test at `tests/handovers.rs:637`**

Rename to `the_filing_section_tells_each_role_the_shape_the_works_checks` and assert: the standards prompt contains `"## findings/<slug>.md"` and `"**Checked by.** Standards, against N sources"` inside `# Filing`, and not inside `# Skills`; the readers-editor prompt's `# Filing` contains `"The passage appears in memo.md word for word"`; the reporter's skills still contain `Number each question at the margin`.

- [ ] **Step 5: Run the suite, then commit**

```bash
git add gazette/skills crates/gazette/src/doctrine.rs crates/gazette/tests/handovers.rs docs/gazette-newsroom-design.md
git commit -m "Keep the founding skills to judgment and technique"
```

---

### Task 8: A craft handle over two layouts, and the `craft` configuration key

**Files:**
- Modify: `crates/gazette/src/config.rs:9-22` (`Config.craft: Option<PathBuf>`), `:24-32` (`Raw.craft: Option<RawCraft>`), new `struct RawCraft { path: PathBuf }`, `parse` validates `absolute`
- Modify: `config/gazette.example.toml` (add a commented `[craft]` table: `# path = "/srv/gazette/craft"`)
- Modify: `crates/gazette/src/craft.rs` (introduce `Layout`, `Craft`; `reader`, `skills`, `memo_before`, `head`, `restore`, `require_clean`, `apply` take `&Craft` instead of `root`)
- Modify: `crates/gazette/src/tasks.rs:605-611`, `crates/gazette/src/exercise.rs:71-98`, `crates/gazette/src/interview.rs:134-141`, `crates/gazette/src/day/memo.rs` (callers)
- Modify: `crates/gazette/src/newsroom.rs:222-230` (`build` seeds only when the config names no checkout)
- Create: `crates/gazette/tests/support/craft.rs` (fixture checkout builder), re-exported from `support/mod.rs`
- Modify: `docs/operations.md:62-74` (key table), `:215-217`
- Test: `crates/gazette/tests/craft_checkout.rs` (new), `crates/gazette/src/config.rs` tests

**Interfaces:**

```rust
// craft.rs; Layout comes from Task 6
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The newsroom's private repository: skills/<role>/<name>/SKILL.md, a description line under the title.
    Nested,
    /// A checkout of gazette-craft: skills/<role>/SKILL.md is the shift and skills/<role>-<technique>/SKILL.md a technique, each opening with frontmatter.
    Plugin,
}
pub struct Craft { path: PathBuf, layout: Layout }
impl Craft {
    /// The checkout the configuration names, else the newsroom's craft/. A named checkout that is not a Git repository with a `main` branch, whose `.git` is not a directory inside it, or that has no `rad` remote is an error naming the path: the roles' confinement keeps only the checkout's own tree read-only, and the works reaches the network through `rad`.
    pub fn open(config: &Config, newsroom_root: &Path) -> Result<Craft>;
    pub fn path(&self) -> &Path;
    pub fn layout(&self) -> Layout;
    pub fn is_checkout(&self) -> bool;
    /// The commit every read of this day uses: the recorded revision when the day has one, else refs/heads/main.
    pub fn at(&self, revision: Option<&str>) -> CraftAt<'_>;
}
pub struct CraftAt<'a> { craft: &'a Craft, commit: String }
impl CraftAt<'_> {
    pub fn charter(&self) -> Result<String>;          // Plugin: charter.md at commit; Nested: doctrine::CHARTER
    pub fn reader(&self) -> Result<String>;
    pub fn interview_brief(&self) -> Result<String>;  // Plugin: interview.md; Nested: doctrine::INTERVIEW_BRIEF
    pub fn skills(&self, role: Role) -> Result<Vec<Skill>>;   // Plugin: strip frontmatter, description from it; error "{file} has no description in its frontmatter" when absent
    pub fn exercise(&self, name: &str, into: &Path) -> Result<Option<PathBuf>>; // Plugin: exercises/desk/<name> written into `into`; Nested: None
}
pub fn head(craft: &Craft) -> Result<String>;
pub(crate) fn restore(craft: &Craft, base: &str) -> Result<bool>;
```

- `Skill.path` in `Plugin` is `skills/<role>/SKILL.md` or `skills/<role>-<technique>/SKILL.md`; `Skill.name` is `shift` for the former and the technique for the latter, so `memo::accept_skills` and `craft::apply` keep filing `skills/<role>/<name>/SKILL.md` in the output and `apply` maps it to the layout's path through `plugin_name`.
- The roles' confinement mounts a configured checkout read-only. A shift's interview receives the checkout's interview brief, which the works writes to the day folder and the interview command names with `--brief`.
- `tests/support/craft.rs`:

```rust
pub struct FixtureCraft { pub path: PathBuf }
impl FixtureCraft {
    /// A plugin-layout checkout under `dir` with charter.md, reader.md, interview.md, the marketplace and plugin manifests, one shift skill per role and one technique each, each with frontmatter, committed on main as "Founding craft" with a `rad` remote pointing at a bare repository beside it, and `developer` remotes as given.
    pub fn new(dir: &Path, developers: &[&str]) -> FixtureCraft;
    pub fn log(&self) -> Vec<String>;
    pub fn file(&self, path: &str) -> String;
    pub fn developer_commit(&self, remote: &str, file: &str, text: &str, message: &str); // commits on that developer's bare repo main
}
```

  `World` gains `with_craft(&FixtureCraft)` that rewrites gazette.toml with `[craft] path = ...`.

- [ ] **Step 1: Write the failing tests**

`config.rs`: `the_craft_table_is_optional_and_its_path_absolute` (parse the example; parse with `[craft]\npath = "relative"` → error naming `craft.path`).

`craft.rs`: a checkout that is no repository with `main`, one whose Git metadata lies outside it, and one without a `rad` remote are each refused by their path.

`tests/craft_checkout.rs`:

```rust
#[test]
fn a_configured_checkout_supplies_charter_reader_and_skills_in_the_plugin_layout() {
    // World::new(); FixtureCraft::new(..); world.with_craft(&craft); plan a full day
    // prompt("observer-1") starts with "# Charter\n\n" + craft.file("charter.md").trim()
    // # Skills has the shift's body without "---" and the technique after it
    // no craft/ is created under the newsroom
}
#[test]
fn a_checkout_skill_without_a_description_fails_the_shift_naming_the_file() { .. } // Review Focus 5
#[test]
fn a_newsroom_with_a_private_craft_leaves_it_untouched_once_a_checkout_is_configured() { .. } // Review Focus 3: found first without, then set, run a day, private craft log unchanged
```

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement** (`Craft::open` picks `Plugin` when `config.craft` is set; `newsroom::build` takes `seed: bool`; `exercise::run` and `interview` use `Craft::open(config, ..)` when a config is given), **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS; private-craft tests unchanged.

- [ ] **Step 5: Update `docs/operations.md`** key table: `[craft] path`, optional, "a checkout of gazette-craft under Gazette's identity; when set, the works reads the craft from it and the newsroom holds no craft/ of its own".

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/src/config.rs config/gazette.example.toml crates/gazette/src/craft.rs crates/gazette/src/tasks.rs crates/gazette/src/exercise.rs crates/gazette/src/interview.rs crates/gazette/src/day/memo.rs crates/gazette/src/newsroom.rs crates/gazette/tests/support crates/gazette/tests/craft_checkout.rs docs/operations.md
git commit -m "Read the craft from a configured checkout of gazette-craft"
```

---

### Task 9: Memos come from the record when the checkout is in use

**Files:**
- Modify: `crates/gazette/src/craft.rs` (`memo_before`), `crates/gazette/src/day/memo.rs:153-158` (`Proposals.memo` is `None` for a checkout), `crates/gazette/src/paper/mod.rs` (add `pub fn file_at(&self, branch: &str, path: &str) -> Result<Option<Vec<u8>>>`), `crates/gazette/src/paper/import.rs` (with a checkout configured, the import reads each delivered memo from its retained selection)
- Test: `crates/gazette/tests/craft_checkout.rs`

**Interfaces:**
- `CraftAt::memo_before(&self, paper: &Paper, date: &EditionDate) -> Result<Option<String>>`: `Nested` reads `memos/` as today; `Plugin` lists `editions/*/memo.md` on the record's `main` through `paper.file_at`, takes the latest date before `date`.
- `gazette import` with a checkout configured takes each edition's memo from the newsroom's delivered memo publications: the bytes the delivery's intent selected, checked against the intent's hash, refused when they no longer match.
- `Paper::file_at(branch, path)`: `git show refs/heads/{branch}:{path}`, `None` when absent.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn with_a_checkout_the_memo_is_published_to_the_record_and_never_committed_to_the_craft() {
    // two days; after day one: craft.log() has no "File the memo" commit; record_file("editions/<d1>/memo.md") exists
    // day two's observer prompt has "# Yesterday's memo\n\n" + that memo
}
#[test]
fn a_record_without_a_previous_memo_gives_every_prompt_none() { .. } // Review Focus 4
#[test]
fn a_checkout_import_uses_retained_memos_when_the_prior_remote_is_unavailable() { .. }
#[test]
fn a_checkout_import_refuses_a_delivered_memo_whose_retained_bytes_changed() { .. }
```

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement**, **Step 4: Run, then commit**

```bash
git add crates/gazette/src/craft.rs crates/gazette/src/day/memo.rs crates/gazette/src/paper/mod.rs crates/gazette/src/paper/import.rs crates/gazette/tests/craft_checkout.rs
git commit -m "Read yesterday's memo from the record"
```

---

### Task 10: Day start heals the checkout, fetches the delegates and records the craft revision

**Files:**
- Modify: `crates/gazette/src/craft.rs` (add `prepare_day`)
- Modify: `crates/gazette/src/record.rs:49-75` (`ActiveDay.craft: Option<String>`, `ActiveDay::new(date, capture, craft)`), `crates/gazette/src/day/mod.rs:54-103`, `:193-240` (`claim` takes `craft: Option<String>`), `crates/gazette/src/day/press.rs:49-56` (`NotebookRecord.craft`)
- Modify: `crates/gazette/src/paper/records.rs:225-243` (`craft: Option<String>`, `skip_serializing_if`), `crates/gazette/src/render/notebook.rs:19-50` (`Links::commit`, `RecordAt.craft: Option<&'a Links>`), `:424-450` (Newsroom line)
- Modify: `crates/gazette/src/publish/mod.rs` and `paper/import.rs` where `RecordAt` is built (pass `Some(&craft_links)` when the config names a checkout, where `craft_links = Links::new(site_url, seed_url, &rid)` and `rid` comes from `Craft::rid(&self, config) -> Result<String>`, which runs `crate::git::rad()` `inspect --rid` in the checkout with `RAD_HOME`; `None` otherwise)
- Modify: `crates/gazette/src/paper/records.rs:246` (`schema_files` regenerates `notebook.schema.json`; the committed schema in the record gains the optional field at the next edition)
- Test: `crates/gazette/tests/craft_checkout.rs`, `crates/gazette/src/render/notebook.rs` unit test

**Interfaces:**

```rust
// craft.rs
pub struct DayStart { pub revision: String, pub fetched: bool, pub note: Option<String> }
/// Heals the checkout, fetches every remote, fast-forwards main to the newest developer head that descends from it, and returns the commit the day runs on. A fetch that fails leaves main as it is and says so in `note`. A head that does not descend from main waits for the memo shift.
pub fn prepare_day(craft: &Craft, config: &Config) -> Result<DayStart>;
```

  Healing: `git rebase --abort` if `.git/rebase-merge` or `.git/rebase-apply` exists (`git rebase --quit` when that fails), `git checkout --quiet --force -B main refs/heads/main`, which also ends a merge left in progress, and `git clean -d -f -f -x`. Fetch: `rad sync --fetch --timeout 60` through `crate::git::rad()` with `RAD_HOME` and `SSH_AUTH_SOCK` (its failure is the `note`), then `git fetch --all --prune --quiet` (its failure is the `note`). Developer heads: `refs/remotes/<remote>/main` for every remote but `rad`. Fast-forward, only when both fetches succeeded, since a partial fetch may hold stale heads: among heads that are descendants of `main` (`git merge-base --is-ancestor main <head>`), the one that is a descendant of all the others; `git update-ref refs/heads/main <head> <old>` then `git reset --hard --quiet main`. For `Nested` the function returns `head` with `fetched: false` and does nothing else.
- `run_day` calls `prepare_day` after `preflight::check` and before `claim`, passing `Some(start.revision)` for a checkout, `None` for a private craft, and writes `start.note` into the day's `result.json` as `craft_note` when present (add `DayResult.craft_note: Option<String>`, `skip_serializing_if`). `claim` stores it in `ActiveDay::new`. Every `Craft::at(active.craft.as_deref())` read in the day uses that commit.
- `press.rs` sets `NotebookRecord.craft = active.craft.clone()`.
- Newsroom line: after `gazette-works <works>` print `" · gazette-craft " a href=(craft.commit(sha)) { (short(sha, 7)) }` when both `notebook.craft` and `self.at.craft` are present; `Links::commit(&self, sha: &str) -> String` is `format!("{}/commits/{sha}", self.explorer)`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_day_on_a_checkout_records_the_craft_revision_and_the_notebook_names_it() {
    // record().day.craft == Some(craft head); after press, the story's notebook.json has "craft": that sha
    // the rendered notebook page contains "gazette-craft " and a link ending "/commits/<sha>"
}
#[test]
fn a_developer_merge_based_on_gazettes_main_is_adopted_at_day_start() {
    // craft.developer_commit("babbie", "skills/desk/SKILL.md", .., "Revise the desk's shift skill"); run a day; craft.log()[0] is that message; the desk prompt carries the new text
}
#[test]
fn of_two_developer_heads_on_one_line_the_day_start_adopts_the_newer() { .. }
#[test]
fn developer_heads_that_diverged_from_each_other_leave_main_where_it_is_at_day_start() { .. }
#[test]
fn a_developer_head_that_diverges_from_gazettes_main_waits_for_the_memo_shift() {
    // Gazette commits locally (simulate a failed push: commit on main without pushing), developer commits on an older base; day start leaves main; record().day.craft is Gazette's tip
}
#[test]
fn a_checkout_left_mid_merge_is_healed_at_day_start() { .. } // Review Focus 2: a merge stopped on a conflict and a stray file; run a day, it succeeds on main
#[test]
fn a_checkout_left_mid_rebase_is_healed_at_day_start() { .. } // Review Focus 2: create .git/rebase-merge/ and a detached HEAD, run a day, it succeeds
#[test]
fn a_fetch_that_fails_runs_the_day_on_the_current_main_and_says_so() { .. } // Review Focus 1: remote URL pointing nowhere; result(date).craft_note contains "fetch"; a developer head fetched before the day is not adopted
#[test]
fn a_sync_that_fails_runs_the_day_on_the_current_main_and_says_so() { .. } // Review Focus 1: rad sync --fetch fails
```

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement**, **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS; `tests/recovery.rs:27-80` still pass (`works` unchanged).

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/craft.rs crates/gazette/src/record.rs crates/gazette/src/day/mod.rs crates/gazette/src/day/press.rs crates/gazette/src/paper/records.rs crates/gazette/src/render/notebook.rs crates/gazette/src/publish/mod.rs crates/gazette/src/paper/import.rs crates/gazette/tests/craft_checkout.rs
git commit -m "Run each day on a recorded craft revision and name it in the notebook"
```

---

### Task 11: The memo shift signs, merges and pushes its revision

**Files:**
- Modify: `crates/gazette/src/craft.rs` (`apply` for `Plugin`, signed through `Paper`; add `CraftPush`, `reconcile_and_push`, `unmerged_revision`, `drop_unmerged`)
- Modify: `crates/gazette/src/paper/mod.rs` (`Paper::open_at(path: &Path, config: &Config) -> Result<Paper>`, generalising `identity` so `path` is a parameter, while `open` keeps using `config.record`; `commit_tree`, `git_signed`, `delete`)
- Modify: `crates/gazette/src/day/memo.rs:60-200` (`MemoOutcome` gains `unmerged`, `pushing` and `pushed`; inputs gain `unmerged revision` when present; after the memo's delivery, the push)
- Modify: `crates/gazette/src/day/introductions.rs` (`unmerged revision`)
- Modify: `crates/gazette/src/record.rs` (`Done::Memo { memo, craft: Option<CraftPush> }`, `DayResult.craft: Option<CraftPush>`)
- Modify: `crates/gazette-fakes/src/harness.rs` (memo modes `revise-plugin-skill` and `wait-<mode>`), `crates/gazette-fakes/src/rad.rs` (an announce a test can hold)
- Modify: `crates/gazette/tests/support/craft.rs` (the `rad` remote fetches a canonical bare repository and pushes to Gazette's namespace, another; `developer_merge`, `developer_remove`, `node_log`, `node_head`, `node_reaches`, `parents`, `refuse_push`)
- Test: `crates/gazette/tests/craft_checkout.rs`

**Interfaces:**

```rust
// craft.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum CraftPush {
    /// main pushed at this commit.
    Pushed { revision: String },
    /// Gazette's commits conflicted with the developers' tip: main pushed at `revision`, the merge the developers' side won, and Gazette's head from before it kept at `branch`.
    Unmerged { branch: String, revision: String },
    /// The developers' heads descend from none of each other; pushed on Gazette's line.
    Diverged { revision: String },
    /// The network refused the push; the commit stays on main.
    Refused { revision: String, reason: String },
}
/// Commits the proposals as one commit on main, signed through `paper` for a checkout, with no memo file.
pub fn apply(craft: &Craft, paper: Option<&Paper>, proposals: &Proposals) -> Result<bool>;
/// From `revision`, main as the memo shift left it: fetches, merges the developers' tip into main in a signed merge when they moved, pushes main with `Paper::push` and announces with `rad sync --announce --timeout 60`. What the push could not do is added to `problems`.
pub fn reconcile_and_push(craft: &Craft, paper: &Paper, config: &Config, date: &EditionDate, revision: &str, problems: &mut Vec<String>) -> Result<CraftPush>;
/// The newest refs/heads/unmerged/* branch and the diff from main to it, in the files Gazette's own commits on it changed.
pub fn unmerged_revision(craft: &Craft) -> Result<Option<(String, String)>>; // (branch, diff)
/// Deletes the branch on the node (`git push rad :refs/heads/<branch>`), then in the checkout.
pub fn drop_unmerged(craft: &Craft, paper: &Paper, branch: &str) -> Result<()>;
```

- Reconcile: reset the checkout to `main`, which ends a merge an interrupted push left in progress, and refuse a `main` that does not descend from `revision`. Fetch as Task 10 does. The developers' tip is chosen among the fetched heads `main` does not already hold (`git merge-base --is-ancestor <head> main` false), as the head that descends from every other; none left → push `main`; heads but no tip → push `main` and return `Diverged`. A tip that descends from `main` → `git merge --ff-only`. Otherwise a signed merge, `git merge --no-ff --no-edit --gpg-sign -m "Merge the developers' craft" <tip>` through `Paper::git_signed`. A merge that conflicts (`MERGE_HEAD` present) is aborted; `git branch --force unmerged/<date> <main>` keeps Gazette's head, and the merge runs again with `-X theirs`. A conflict `-X theirs` leaves, such as a file one side deleted, takes the tip's tree whole in a commit of both parents signed through `Paper::commit_tree`. A second merge that fails deletes the branch and returns the error, leaving `main` where it was. When the date's branch exists, push it before `main` and return `Unmerged`, its failed pushes added to `problems`. `Paper::push("main")` returning `Push::Rejected(reason)` or an error → `Refused`. A failed fetch adds the failure to `problems` and pushes `main` as it stands, so the merge waits for a later memo shift. `main` never moves except forward, so every push fast-forwards Gazette's namespace with a plain push.
- `memo.rs`: before launching, if `unmerged_revision` is `Some((branch, diff))`, write `diff` to `days/<date>/unmerged-revision.diff`, keep the branch in `MemoOutcome.unmerged` and add input `unmerged revision` (introduced in `day/introductions.rs`: "How the newsroom's own revision of the craft differs from the craft as it now stands, where the developers' changes won a conflict with it; fold what it learned into the skill as it now stands, or let it go."). After the hand-over is accepted, `apply` runs once, never after the push has started. After the memo's delivery, save `main`'s commit as `MemoOutcome.pushing` before the push starts, then `drop_unmerged` for the received branch and `reconcile_and_push` from that commit; store the `CraftPush` in `MemoOutcome.pushed`, `Done::Memo` and `DayResult`. Every problem and any error of the push join the day's `craft_note`; nothing in the push fails the day.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_skill_revision_on_a_checkout_is_signed_pushed_and_announced() {
    // plan memo "revise-plugin-skill"; after the day: Gazette's namespace's main log[0] == "Revise the observer's notice skill"; the craft's tip verifies against Gazette's key; rad journal has a "sync" with "--announce" after the memo shift's fetch; result(date).craft == Pushed
}
#[test]
fn a_developer_merge_during_the_day_is_merged_into_gazettes_main_before_the_push() {
    // craft.developer_commit(.., "charter.md", ..) while the reader's editor waits; main is a signed "Merge the developers' craft" of Gazette's revision and the developer's commit; result.craft == Pushed
}
#[test]
fn a_developer_merge_onto_gazettes_pushed_tip_and_a_revision_push_as_a_fast_forward() { .. }
#[test]
fn a_revision_that_conflicts_with_the_developers_waits_on_a_branch_for_the_next_memo_shift() {
    // developer edits the same skill the fake revises; result.craft == Unmerged { branch: "unmerged/<date>", revision: main }; main is the merge the developers' side won, its first parent the branch; the node has the branch
    // next day: readers-editor prompt has "- unmerged revision: " and the diff file holds Gazette's lines; after it files, the branch is gone locally and on the node
}
#[test]
fn a_skill_the_developers_removed_while_gazette_revised_it_takes_the_developers_tree() { .. }
#[test]
fn a_push_interrupted_after_its_merge_resumes_without_applying_the_revision_again() { .. } // hold the announce, kill the day, rerun it
#[test]
fn a_refused_push_keeps_the_commit_on_main_and_the_next_memo_push_carries_both() { .. } // a pre-receive hook on Gazette's namespace refuses; two days; result.craft == Refused then Pushed; both commits on the node
#[test]
fn developers_who_diverged_among_themselves_leave_the_push_on_gazettes_line() { .. }
#[test]
fn a_developer_on_a_commit_gazette_holds_leaves_another_developers_work_to_be_merged() { .. }
#[test]
fn a_memo_shift_whose_fetch_fails_pushes_gazettes_main_and_leaves_the_merge_to_the_next() { .. }
#[test]
fn a_day_without_a_checkout_records_no_craft_push() { .. }
```

Extend `a_developer_head_that_diverges_from_gazettes_main_waits_for_the_memo_shift` (Task 10): the memo shift merges the developer's head, so the commit the notebook names stays on `main`, on the node too.

- [ ] **Step 2: Run to verify they fail**, **Step 3: Implement**, **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS; `tests/learning.rs:353` (private craft, refused record push) unchanged.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/craft.rs crates/gazette/src/paper/mod.rs crates/gazette/src/day crates/gazette/src/record.rs crates/gazette-fakes crates/gazette/tests
git commit -m "Sign, merge and push the reader's editor's revision of the craft"
```

---

### Task 12: Operations describes the checkout and the switch, and the infrastructure is asked for it

**Files:**
- Modify: `docs/operations.md` (`## Configure and run` key table; `## Newsroom layout:230-237`; a new `## The craft` section; `## Retention and upgrades:532-534`)
- Create: `docs/craft-switch.md`
- Modify: `README.md` and `docs/gazette-newsroom-design.md` (a newsroom run from a checkout)
- Radicle: one request issue on `weforge-infra`, labelled `sub-issue`

**Interfaces:** none.

- [ ] **Step 1: Write `## The craft` in `docs/operations.md`**

State, for a reader who knows nothing of the history: the two places the craft can live and which the configuration selects; the plugin layout (manifests, `skills/<role>/SKILL.md`, `skills/<role>-<technique>/SKILL.md`, frontmatter, `charter.md`, `reader.md`, `interview.md`, `exercises/desk/<name>/`); what day start does (heal, fetch, fast-forward, record); what the memo shift does (signed commit, fetch, a signed merge of the developers' tip with their side winning each conflicting hunk, push, announce; the `unmerged/<date>` branch and the next shift's input); where each failure of the push is reported; the `CraftPush` kinds in `result.json`; that memos are read from the record; that the `# Filing` section is the works' and a skill states no form. Replace `:532-534` with: "A works adopted at the start of a day writes nothing to the craft; the shapes it checks travel in the binary."

- [ ] **Step 2: Write `docs/craft-switch.md`**

The recipe the infrastructure runs between days with the timer off, in order, each step a command or a check: (1) `gazette inspect` shows no active day and the guest's build accepts `[craft] path`; (2) clone the guest newsroom's `craft/` to a staging directory; (3) for each skill, bring it to the works' founding text merged three-way with the newsroom's learned edits: `git merge-file <learned> <base> <the works' gazette/skills version>`, where the base is the works' text the craft last took in: the skill at the newsroom's own "Founding craft" commit, or at the works revision named by the newest later commit that brought the founding skills up to a newer works, determined by a command and set explicitly; resolve conflicts in favour of the learned judgment with the form removed, and verify with the Task 7 rule that no skill states a reserved label anywhere in a line; (4) lay the tree out as the plugin (move `skills/<role>/shift/SKILL.md` to `skills/<role>/SKILL.md`, `skills/<role>/<t>/SKILL.md` to `skills/<role>-<t>/SKILL.md`, add frontmatter `name` and `description` from each title and description line, add `charter.md`, `interview.md`, `exercises/` from the works' `gazette/`, add `.claude-plugin/plugin.json`, `.codex-plugin/plugin.json`, `.claude-plugin/marketplace.json` naming plugin `gazette`, drop `memos/`), commit as "Lay the craft out as the gazette plugin"; (5) add `AGENTS.md` saying what the repository holds, with the contributor rule: "A patch is based on Gazette's `main`, the delegate head the paper runs, and merged onto it"; (6) `rad init --name gazette-craft --default-branch main --public` under Gazette's identity, `rad id update --delegate <babbie> --delegate <mani> --delegate <oreb> --threshold 1`, `rad sync --announce`, and the repository registered at the seed so the notebook's links resolve; (7) `rad clone` into `/var/lib/gazette/craft` under Gazette's identity; `rad remote add <nid> --name <alias>` for each developer; (8) set `[craft] path = "/var/lib/gazette/craft"` in the guest's `gazette.toml`; (9) a trial day on a copy of the newsroom and the checkout, under a trial identity whose node connects to nothing, from a capture, as far as the press; (10) timer on; the first live day, whose memo shift is the first signed merge and push through git-remote-rad, is watched by its journal, its result's `craft` and `craft_note`, and `rad sync status`.

- [ ] **Step 3: Open the request issue on `weforge-infra`**

Use the `weforge:radicle` skill. Title: "Switch the Gazette guest to a checkout of gazette-craft". Body: the local change in full (steps 6 to 10 of `docs/craft-switch.md`, the paths on the guest, the backup path they fall under, that it runs between days with the timer off after the Expand patch has been adopted by the guest), and a pointer to the home: gazette-works, the design document and this plan. Label `sub-issue`.

- [ ] **Step 4: Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`**

- [ ] **Step 5: Commit**

```bash
git add docs/operations.md docs/craft-switch.md README.md docs/gazette-newsroom-design.md
git commit -m "Describe the craft checkout and the switch to it"
```

---

## After the switch: the Contract plan

Written once the guest runs a day from the checkout. Its tasks: remove `doctrine::{READER, INTERVIEW_BRIEF, SKILLS}`, `craft::seed`, `Layout::Nested`, the `memos/` reading and writing and `gazette/skills`, `gazette/reader.md`, `gazette/interview.md`, `gazette/exercises/desk` from the works; make `[craft] path` required (the guest's configuration carries it by then); move the tests that still found a private craft onto `FixtureCraft`; keep `CHARTER` only if `gazette exercise` without a configuration still needs it, else remove it too; update `docs/operations.md`'s Install section (`:24-29`) so the binary carries no craft.
