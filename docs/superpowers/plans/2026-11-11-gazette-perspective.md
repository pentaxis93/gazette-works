# The long view: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking. Each task below is a whole brief: a hand that reads only its task, the spec and the files it names can do it.

**Date:** 2026-11-11.
**Status:** planned by the Mayor's session on 2026-11-11, awaiting the Mayor's approval.
**Slug:** `gazette-perspective`.
**Home:** gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), with the journalism in gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`).
**Spec:** `docs/superpowers/specs/2026-11-11-gazette-perspective-design.md`, approved by the operator on 2026-11-11. Every task reads it with this plan.

**Goal:** Gazette's front page carries a lead and a long view every day, the lead says near its top what it is about and why it matters, and every story can be measured against the forge's own record and against the world, with a first stated only as far as the record or the search supports it.

**Architecture:** Three parts in order. The works first learns the long view and requires nothing, so the craft that runs today keeps working on its build. The craft then changes the charter, the skills and the exercises, proved on that build by three desk exercises and three trial days. The works then expects the long view on new days and drops the talker from the makeup the desk files. Earlier editions, makeups and records keep loading as they were made.

**Tech Stack:** Rust 2024 workspace (`crates/gazette`, `crates/gazette-fakes`), as weforge-commons ADR 0014 (`rad:z4AwmzGV2fgzyck7sCvy8cwNqeJpY`, `docs/adr/0014-weforge-writes-its-programs-in-rust.md`) decides; the `World` integration harness with the fakes standing in for `claude`, `codex` and `rad`; Markdown skills in gazette-craft.

## What the plan settles first

### The trial's days

The trial runs on three past dates. The newsroom keeps what a replay needs, and its backups keep each day's state long enough:

- Every live day keeps its collection in the newsroom: `days/<date>/collect.json` names the day's baseline, `baselines/<id>.json` holds the seed observation with each head's commit, and `days/<date>/site/` holds the site capture, `site.json` and its pages. Completed day folders stay, and no cleanup removes captures (`docs/operations.md`, Newsroom layout and Retention; weforge-infra `docs/operations.md`, Gazette's day).
- The retained mirrors under `sources/` move forward every day, so a capture exported from today's newsroom for an earlier date would carry later commits. Each trial date therefore takes its material from a backup of that date.
- The Gazette guest backs up `/var/lib/gazette`, which holds the newsroom, nightly at 02:00 UTC and after each published day. Editions publish at about 00:50 UTC, so the last archive of a UTC date holds that date's day closed, with no day active. The custodian prunes to seven daily, four weekly and six monthly archives, and `custodian-coverage` checks that seven daily archives exist (weforge-infra `machines.toml` `[tenants.gazette]`, `os/guest/gazette/default.nix` `weforge.backup`, `docs/operations.md` Backups and the custodian's day).
- `gazette capture --newsroom <newsroom> --baseline <id>` exports a stored observation without its site capture. The works' import reads a capture's `site/site.json` with page files named relative to `site/` (`crates/gazette/src/collect.rs`, `export` and `import`), so the trial adds the day's site capture to the exported directory by hand, as Task 2.9 says. A restored newsroom also keeps the live import's intent, which names the live clone's path, and `gazette import` refuses another clone while that intent is there (`crates/gazette/src/paper/import.rs`); the trial moves it aside so the import founds a record of the trial's own, and smoke-tests that before any trial day (Tasks 2.9 and 2.10). No works change is planned; if the smoke test refuses, the Mayor decides between a works change and the fallback.

The spec's part 2 asks for past dates wherever the newsroom can be restored and the days' observations exported, and for the plan to confirm both exist; its list of calls made in the writing names live captures beside the live paper, which is the fallback here. Both exist, so the trial runs on past dates.

Three trial dates D, D+1 and D+2 need four consecutive daily archives: the last archive of D−1, from which the trial newsroom is restored, and the last archives of D, D+1 and D+2, from which each date's capture is exported. Seven daily archives allow it at any time. The trial takes the newest such dates when it starts. Two limits follow and the trial's record states them: the observer reads the world on the day the trial runs, not on the edition's date, so a replayed edition can cite reporting published after its date, which Task 2.12 checks report by report and does not count toward a condition; and a trial run against archives depends on the backup reader on Babbie, which is the Mayor's to confirm (Left to the Mayor). If the archives cannot be read, the trial captures the live seed on three successive days and runs beside the live paper, as the spec's fallback says; Task 2.9 gives both paths.

A trial delivers each edition and reads it back over HTTPS from its own site, and a delivery left pending blocks the next date and refuses abandonment (`docs/operations.md`, Delivery invariants and Abandonment). Three consecutive trial days therefore need a served trial site. Task 2.10 serves it on Babbie's loopback interface with a certificate authority of the trial's own, which the works trusts through `SSL_CERT_FILE` (`crates/gazette/src/http.rs`). Nothing reaches the network: the trial's record is private on an offline node of its own, and its memo shift keeps the craft in its checkout.

No acceptance in the works compares a source's capture time with the edition's date, so a past-dated day runs; the date check a reporter met in the trial of 2026-10-27 (weforge-infra `docs/evidence/2026-10-following-main.md`) is the craft's.

### The two books

The operator has neither Prichard's *The Making of McPaper* (1987) nor Blundell's *The Art and Craft of Feature Writing* (1988) in print, so this change quotes neither. No task waits on them: every task that would lean on them is written to its other sources, and a quotation can land later as a revision of its own, or not at all.

The research behind the spec read neither book: Prichard's scan is lending-only and outside archive.org's full-text index, and Blundell's copy is lending-restricted, so every Blundell passage in the notes is second-hand (`/var/mnt/scratch/gazette-perspective/research_notes/Compelling news story craft/neuharth_usa_today_story_craft.md`, line 8; `taught_canon_story_forms.md`, lines 6 and 195).

| Book | What it would supply | Where the craft would use it | What stands in, read in full |
| --- | --- | --- | --- |
| Prichard, *The Making of McPaper* | His account of the cover story: who invented it, Ron Martin's and Richard Curtis's parts, its sidebar and box conventions, and the editors' own words on finding the bigger story behind an event, which no other source holds; the internal training document on readers who want a supplement to their newspaper. | `desk-choose-the-long-view`, on what USA Today's cover story was for and how it was chosen; `desk-news-conference`, on the standing meeting. | *Editor & Publisher*, 15 October 1983, John Consoli reporting Nancy Woodhull on how the cover stories were chosen; Rachel Smolkin's profile of the paper (*American Journalism Review*, April/May 2004), which also carries the reporters' account of forced trends; James McCartney's account of the paper, and Llewellyn King's column of 25 April 2013 as a secondary summary. Katharine Seelye's "Neuharth's technicolor baby" (*Columbia Journalism Review*, March/April 1983) reached the research only as search snippets, so new craft does not quote it, though the spec's Sources list gives it unmarked; the charter's existing quotation of it is outside the changed passages. |
| Blundell, *The Art and Craft of Feature Writing* | The six-part guide in his own words (chapter 4, "Planning & Execution"); the dimensions of scope; extrapolation and synthesis, the tests for moving from one event to a development; his cautions against over-reach; the main theme statement; the general and the microcosm profile. | `desk-assign` and `reporter-take-the-measure` (the six questions), `desk-choose-the-long-view` (the tests against a forced piece), `writer-write-the-long-view` (the statement of what the piece shows), the profile in the forms. | Chip Scanlan, "Covering the Bases: Bill Blundell's Story Blocks" (Poynter, 13 March 2003), the only carrier of the six questions read in full: history, scope and reasons in Scanlan's own words, impacts, countermoves and futures in Blundell's spoken words from *Best Newspaper Writing 1982* as Scanlan quotes them; and Scanlan on the nut graf (Poynter, 19 May 2003), which quotes Blundell on the main theme statement. |

The rules that follow:

- The six questions are stated in each skill's own words and credited to Blundell through Scanlan's account. Scanlan's own sentences may be quoted as his.
- What the notes carry only from a course handout, Kindle highlights or a reader's notes of Blundell's book (extrapolation and synthesis, the cause-and-effect map, the scope measures, the two kinds of profile) does not enter the craft as Blundell's until the book is read in print. The tests against a forced piece rest on sources read in full: Smolkin on forced trends, Reuters on "first, largest, biggest", Kapoor and Narayanan's pitfalls.
- The charter's existing Neuharth quotation from Prichard, and its citation of Romano drawing on Prichard, are outside the five changed passages and stay as they are.
- A later revision may quote either book once it has been read in print; it is a change of its own and waits on nothing here.

### What each merge deploys

A merge to gazette-works `main` is a deploy. The guest builds each new head of `main` within minutes and adopts it only between days, at the next 00:00 UTC start; an active day keeps the build that claimed it, and the works refuses to resume a day under another revision (weforge-infra `docs/operations.md`, The works' builds). A craft change merged onto Gazette's `main` of gazette-craft reaches the newsroom when the next day's start fast-forwards the checkout; an active day keeps the craft revision it recorded (`docs/operations.md`, The start of a day). No part changes the configuration, so no deploy of the guest is needed.

| Merge | What changes in the running paper | When | Why every edition keeps publishing |
| --- | --- | --- | --- |
| Part 1, works expand | Nothing a reader sees. The craft still files a talker. The roles receive new inputs: the page of what Gazette has published names each story's place, standards receives it, and the pages of what Gazette has read of the world and of counts, with the statistics record, reach the roles the spec names. The budget, the conference and the makeup accept the long view's fields without asking for them. | The first day that starts after the build lands. | The works requires nothing new. Every filing today's craft makes is accepted as before, and every earlier record parses: each new field is optional with a default, and `talker` keeps its place in every type that reads it. |
| Part 2, craft | The front page's second full story is the long view, under its label; the lead carries its paragraph of significance; the budget offers candidates; the roles measure and test firsts as the new skills say. | The day after the merge, at its 00:00 UTC start. | The craft runs on the expand build, which already accepts every filing it makes. A day on which the desk still files a talker is accepted too. The merge waits until the expand build has run a live day (Task 1.9). |
| Part 3, works contract | Nothing a reader sees when the craft complies. A budget with no candidate, a conference with no long view commissioned and an empty place without a hold get one repair that restates the rule; the talker can no longer be filed. | The first day that starts after the build lands. | It merges only after a live edition has carried a long view and that day's accepted budget, conference and makeup, or the trial days' where the guest cannot be read, show the craft filing what the contract requires (Task 2.14). A makeup the craft files with `talker` null is still accepted. Earlier editions and corrections are read as they were made. A refusal the desk cannot repair fails the day, as every filing rule does; that is the risk the order is there to retire. |

## Global Constraints

- The charter's five passages are the spec's text word for word ("The charter's text"). They take the charter's own typography: curly apostrophes and quotation marks, as the rest of `charter.md` has them. No other charter text changes.
- The skills state judgment and technique, never the form of a filing; a filing's form is stated in the prompt's `# Filing` section from the definition the works parses with. The reader's editor's acceptance keeps refusing a skill that states a label the works checks.
- No skill, charter passage or input to any role says what WeForge is, how advanced it is or what era it belongs to; the newsroom gets instruments and no conclusion (spec, Anti-goals and Independence).
- The form of a long view is carried nowhere as data: no filing, record or feed entry names it.
- A report from outside the forge runs only inside a forge story, as now.
- Each new field the works reads is optional with a default wherever earlier records are read: the budget, the conference's record, the makeup, the sealed edition, the record's `edition.json`, the feed. Past editions keep `talker` and load. The feed adds the value `long-view` and renames nothing. `newsroom.json` stays `gazette-newsroom/2`. No configuration key is added or removed.
- No new statistics are collected; the page of counts reads what the statistics record holds. The record's export is unchanged: neither the budget nor the page of what Gazette has read of the world is published.
- The writing guide's length holds for the lead and the long view: as long as the news, rarely past six hundred words. No word limit enters the works.
- Everything in both repositories is public copy. Examples come from real journalism read in full, from Gazette's own editions, or are plainly hypothetical. Test fixtures are plainly hypothetical. No em-dashes. The dated specs and plans under `docs/superpowers/` are not edited, except this plan's own beads and review sections.
- No new quotation from Prichard's *The Making of McPaper* or Blundell's *The Art and Craft of Feature Writing*; the six questions are stated in the skills' own words and credited to Blundell through Chip Scanlan's account (Poynter, 13 March 2003).
- gazette-works checks after every task: `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` from the repository root, with a private `CARGO_TARGET_DIR` outside the checkout. Before each works patch merges: `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`.
- Tests follow the repository's style: unit tests beside the code, integration tests through `crates/gazette/tests/support::World` and the fakes; test names are sentences in snake case.
- Production reporting runs without development tools. Nothing here adds a person to the daily path.
- Commits are small, their subjects in the repository's form (an imperative sentence about the work, such as `Give the budget its long-view candidates`), ending with the attribution lines the session's instructions give. Patches are opened and merged by the Mayor.
- Public text names the change by its slug. Store IDs appear only in this plan's Beads section.

## Review Focus

1. A newsroom whose past days were made with a talker, before any long-view field existed, runs its next day on the expand build: every earlier makeup, sealed edition, conference record, budget and `edition.json` parses, and the earlier pages are carried forward unchanged. A day in flight at the merge keeps the build that claimed it, as the guest and the works already enforce. Pinned by Task 1.8's `a_newsroom_written_with_a_talker_runs_its_next_day_on_this_build` and by the parsing tests of Tasks 1.1 to 1.3.
2. A desk that names both a talker and a long view in one makeup: refused with a problem saying they are one place on the page, through the tool and through the acceptance. Pinned in Task 1.3.
3. The page of what Gazette has read of the world on a newsroom whose earlier days include a failed day, an abandoned day, a day whose observer filed twice and a day with no budget: one budget for each date that filed one, the accepted one, and a report read on three of those dates listed once with its three dates. Pinned in Task 1.6.
4. A corrected long view on a later day: reprinted in its own block on the dated page with its notice, and a corrected talker of an earlier edition reprinted as the talker it was, on both the expand and the contract builds. Pinned in Tasks 1.4 and 3.2.
5. The closing check holds the piece in the long view's place: the make-up after it may leave the place empty only when that piece is now held or leads, and a make-up that leaves it empty and places the piece among the briefs is refused. Pinned in Task 3.2.

---

## Part 1: gazette-works, expand

Repository gazette-works, `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`, default branch `main`. Every task of this part goes on the branch `gazette-perspective-expand`, cut from `main` when the part starts. The part ends when its patch has merged and a live day has run on its build.

**Requirements.**

- R1.1 The budget accepts a list of long-view candidates beside its entries and its world, checks each candidate and renders the list in `budget.md`. A budget without the list is accepted, and an earlier `budget.json` without it parses.
- R1.2 The conference accepts at most one long-view commission, in a place of its own beside the assignments, the budget stories and the briefs. The commission gets a reporter's shift and then a writer's, can be returned like an assignment and can be held like any story. A conference with none is accepted, and an earlier conference record without the field parses.
- R1.3 The makeup accepts the long view's place. A makeup names a talker or a long view, never both. The desk may place any of the day's full stories there.
- R1.4 The sealed edition, the record's `edition.json`, the renderer, the corrections path and the feed accept the place. The long view renders as a full story under the label "The long view", in the place the talker has now; placed as the lead it renders as a lead, without the label. A corrected long view is reprinted in its own block on its dated page. Its feed entry's `place` is `long-view`. Every earlier edition, with or without a talker, loads and renders as it did.
- R1.5 The page of what Gazette has published says where each story ran, and standards receives it.
- R1.6 The works compiles, at collection, the page of what Gazette has read of the world, from the world items of earlier days' filed budgets, and hands it to the observer, the desk at the conference, the reporters, the writers, standards and the reader's editor.
- R1.7 The works hands the statistics record to the observer, the reporters and standards, with a page of counts compiled from it at collection.
- R1.8 Each new input is introduced in a sentence beneath its path, and each new field is documented in the schema the `# Filing` section renders.
- R1.9 The craft that runs today runs unchanged on this build, and a newsroom written by the earlier build runs its next day on it.
- R1.10 The documents describe what this part adds; the page's description as it finally stands waits for part 3.

#### Task 1.1: The budget's long-view candidates

Covers R1.1, R1.8.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette/src/budget.rs` (the `Budget` type, its `check` and `render`, and their tests), `crates/gazette/src/tools/budget.rs` (tests), `crates/gazette/src/tools/args.rs` (the schema test that lists the budget among documented argument types, if it needs the new types), `crates/gazette-fakes/src/harness.rs` (the observer's filing, only so that a fake can file a candidate when asked).

**Interface.** `Budget` gains `long_view`, a list of candidates, after `entries` and before `world`, defaulting to empty when absent. Every type refuses unknown fields, as the budget's types do. A candidate has these fields, each documented in the schema in the observer's terms, since the documentation is what the observer reads in `# Filing`:

| Field | Holds | Checked |
| --- | --- | --- |
| `slug` | The piece's name on the day. | A slug, used once across the budget's entries and candidates. |
| `shows` | What the piece would show, in a sentence. | Nonblank. |
| `span` | The span of record it rests on: `from` and `to`, dates as `YYYY-MM-DD`, and `earlier`, the earlier Gazette stories or briefs it follows, by story id, possibly none. | Both dates valid, `from` not after `to`, `to` not after the edition's date; each id in `earlier` one Gazette has published. |
| `measure` | `forge`, its measure against the forge's own record; and `world`, either `rests_on` with the descriptors of the world items it rests on, or `none_found` with what was searched and when. `world` is tagged by `kind`, as `told` is. | `forge` nonblank. Each `rests_on` descriptor is among the sources of this budget's world items, and the list is not empty; `searched` is nonblank. |
| `establish` | What would establish it. | Nonblank. |
| `defeat` | What would defeat it. | Nonblank. |
| `line` | One line a stranger would repeat, written last. | Nonblank. |
| `sources` | The descriptors `record_source` answered with. | At least one, each recorded; on a live day at least one on the forge, as for an entry. |

`render` prints the candidates after the entries and before the world, each with its line first, then what it shows, the span with its earlier stories, the measure, what would establish and what would defeat it, and its sources. A budget with no candidates renders as today. The problems read as the budget's do, prefixed `long-view candidate "<slug>"`.

- [ ] **Step 1: Write the failing tests** in `budget.rs`: `a_budget_without_candidates_parses_and_renders_as_before` (today's `sound_budget` JSON without `long_view` parses, checks clean and renders byte for byte as before); `a_sound_candidate_is_checked_and_rendered_between_the_entries_and_the_world` (one candidate following one published story id, resting on one world item's descriptor: no problems, and `budget.md` holds its line after the last entry and before `## The world`); `every_candidate_problem_is_named` (a candidate reusing an entry's slug, with `from` after `to`, `to` after the edition's date, an unpublished id in `earlier`, a blank `defeat`, a `rests_on` descriptor no world item cites, and no source on the forge on a live day: one problem each, in filing order); `a_candidate_found_no_world_measure_names_the_search` (`none_found` with blank `searched` is refused; with text it is accepted). In `tools/budget.rs`: `a_filing_with_a_candidate_writes_both_files`.
- [ ] **Step 2: Run them** with `cargo test -p gazette budget` and see each fail on the missing field.
- [ ] **Step 3: Add the candidate types, checks and rendering** in `budget.rs`. `check` takes the edition's date beside what it takes now; `file_budget` passes the shift's date from its context. The `none_found` search is text the observer writes; the works does not parse its date.
- [ ] **Step 4: Run** `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; all pass, and the observer's `# Filing` in a prompt test shows the candidate's fields with their descriptions.
- [ ] **Step 5: Commit** `Give the budget its long-view candidates`.

#### Task 1.2: The conference's long-view commission

Covers R1.2, R1.8. Consumes Task 1.1 only through the budget the desk reads.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette/src/day/conference.rs` (the filing and `accept`), `crates/gazette/src/record.rs` (`Done::Conference`, `Conference`, `ActiveDay`'s accessors), `crates/gazette/src/day/clock.rs` (the first round), `crates/gazette/src/day/reporting.rs` and `crates/gazette/src/day/writing.rs` (the commission's label), `crates/gazette/src/day/mod.rs` (`commission`, which finds a story's commission by its kind, and the held work it feeds), `crates/gazette/src/day/finishing.rs` (what the first finish may return, and `hold`, which keeps a held story's commission), `crates/gazette/src/exercise.rs` (only if the exercise copies the commissions by directory), `crates/gazette/src/filing.rs` (any new rule's statement), `crates/gazette-fakes/src/harness.rs`, `crates/gazette/tests/{day,exercise,handovers}.rs`.

**Interface.** The conference files a long view's commission at `long-view/<slug>.md`, prose, under the same rules as the other commissions: a slug, commissioned once across `assignments/`, `budget-stories/`, `briefs/` and `long-view/`. At most one is accepted; two are refused with a problem saying the edition has one long view. None is accepted. A long-view commission does not satisfy the rule that the edition needs a story to lead. `Done::Conference` gains `long_view`, an optional slug, absent from the JSON when there is none and read as none when absent. `Conference` carries it. The clock gives the long view a reporter's shift after every assignment's in the first round, and a writer's shift after every assigned story's, before the budget stories'; its tasks are named as an assignment's are, `report-<slug>-<n>` and `write-<slug>-<n>`. The reporter receives the commission under the label `long view commission` where an assignment's arrives as `assignment`, and the writer likewise, so each shift knows which piece it has. The first finish may return the long view to reporting or to writing as it returns an assignment; the finish files no new long-view commission. The long view's story is one of the day's stories everywhere the day lists them: standards' index, the finishes, the makeup's articles, held work. `commission` finds a long view's commission as a kind of its own, in `long-view/`; a held long view keeps it in its held folder beside its reporting, under a name of its own, so the next day's observer and desk can tell it is a held long view.

- [ ] **Step 1: Write the failing tests**: in `conference.rs`, `a_long_view_commission_is_accepted_beside_the_others`, `a_second_long_view_commission_is_refused`, `a_slug_commissioned_as_a_long_view_and_an_assignment_is_refused`, and `a_long_view_alone_does_not_lead_the_edition` (a conference with only a long view is refused with "the edition needs a story to lead"); in `record.rs`, `a_conference_recorded_without_a_long_view_parses`; in `tests/day.rs`, `a_commissioned_long_view_is_reported_and_written_and_reaches_the_finish` (the fake desk commissions `long-view/<slug>.md`; the day runs `report-<slug>-1` after the assignments' reporting and `write-<slug>-1`, the reporter's prompt carries `long view commission`, and the finish's inputs carry the long view's writer's note); `the_first_finish_can_return_the_long_view_to_reporting`; `a_held_long_view_keeps_its_commission_and_reporting_for_the_next_day` (the fake desk holds it; `days/<date>/held/<slug>/` holds the commission and the reporting, and the next day's observer receives them).
- [ ] **Step 2: Run them** with `cargo test -p gazette long_view` and see each fail.
- [ ] **Step 3: Implement** the directory, the record field, the clock's order, the labels and the returns as the interface says. Add a fake mode in which the desk commissions a long view, so later tasks' tests can use it.
- [ ] **Step 4: Run** the three checks; all pass, and every existing test passes unchanged, which is the proof that today's craft runs on this build.
- [ ] **Step 5: Commit** `Commission the long view at the news conference`.

#### Task 1.3: The long view's place in the makeup and the sealed edition

Covers R1.3, and R1.4 for the sealed edition and the record. Consumes Task 1.2's `long_view` on the conference only through the fakes.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette/src/handover.rs` (`Makeup`), `crates/gazette/src/tools/finish.rs`, `crates/gazette/src/tools/args.rs` (the property-name test), `crates/gazette/src/day/finishing.rs` (`on_the_page`, `seal`, `edition`, the make-up's acceptance), `crates/gazette/src/publish/candidate.rs` (`Edition`), `crates/gazette/src/day/press.rs`, `crates/gazette/src/publish/mod.rs` (the edition's stories), `crates/gazette/src/paper/{export,import}.rs` (`PublicEdition`), `crates/gazette-fakes/src/harness.rs`, `crates/gazette/tests/{export,day}.rs`.

**Interface.**

- `Makeup` gains `long_view`, an optional slug after `talker`, defaulting to none, documented as the piece that steps back from the day, printed under the label "The long view". `check` adds one problem when both `talker` and `long_view` are set: `makeup.json places "<a>" as the talker and "<b>" as the long view; they are one place on the page`. The long view counts as placed and as on the page everywhere the lead and the talker do, including the closing check's and the make-up's rules. The works checks nothing else about the place in this part.
- `Edition` (the sealed candidate) gains `long_view`, an optional placed story defaulting to none, so earlier candidates parse; `validate` names it `long_view`. `PublicEdition` gains `long_view`, optional and left out of the JSON when none, so earlier `edition.json` files parse and new ones without a long view are byte for byte as before. The press, the import and the release's list of the edition's stories take the long view wherever they take the talker; until Task 1.4, the renderer may print it in the talker's place without its label.

- [ ] **Step 1: Write the failing tests**: in `handover.rs`, `a_makeup_with_a_long_view_places_it_once` and `a_makeup_with_a_talker_and_a_long_view_is_refused`; in `tools/finish.rs`, `make_up_refuses_a_talker_beside_a_long_view`; in `args.rs`, the property list gains `long_view`; in `candidate.rs`, `an_edition_sealed_without_a_long_view_parses`; in `tests/export.rs`, `an_edition_json_without_a_long_view_is_unchanged` and `an_edition_json_with_a_long_view_names_it`; in `tests/day.rs`, `a_long_view_placed_by_the_desk_is_sealed_and_recorded` (the fake desk makes up with `long_view`; the sealed edition and the record's `edition.json` name it, and its story has a permanent page).
- [ ] **Step 2: Run them** with `cargo test -p gazette long_view` and see each fail.
- [ ] **Step 3: Implement** the field through the makeup, the tool, the seal, the edition, the press, the export and the import.
- [ ] **Step 4: Run** the three checks; all pass, and every existing talker test passes unchanged.
- [ ] **Step 5: Commit** `Make up and seal the long view's place`.

#### Task 1.4: The long view printed under its label, corrected and in the feed

Covers R1.4 for the page, the corrections path and the feed, and Review Focus 4 on this build. Consumes Task 1.3's `long_view` on the sealed edition.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette/src/render/edition.rs` (the place, the label, `correct_edition_page`), `crates/gazette/src/publish/release.rs` (the feed's places), `gazette/site.css`, `crates/gazette/tests/{delivery_lib,delivery,corrections}.rs` and `tests/support/edition.rs`.

**Interface.**

- The renderer prints the long view in the talker's place, after the lead and before "Also today", as `<article class="long-view">` with the label "The long view" printed above its headline as the first element of the block. An edition has a talker or a long view in that place, never both. A long view placed as the lead is the lead and prints no label. Its story page and sources page are a full story's. Its feed entry's `place` is `long-view`.
- `correct_edition_page` finds and replaces a long view's block on its dated page as it does a talker's, keeping the label.
- `site.css` styles the label with the palette's existing tokens; the palette test passes against the live explorer. The label's markup and style are the builder's within the palette.

- [ ] **Step 1: Write the failing tests**: in `render/edition.rs`, `the_front_page_carries_lead_long_view_briefs_and_snapshot_in_order` (the label precedes the long view's headline), `a_long_view_placed_as_the_lead_prints_no_label`, `a_corrected_long_view_replaces_its_block_and_keeps_its_label`, and the existing talker tests unchanged; in `tests/delivery_lib.rs`, `the_feed_gives_a_long_view_the_place_long_view` and `an_earlier_edition_with_a_talker_is_carried_forward_unchanged`; in `tests/corrections.rs`, `a_long_view_corrected_on_a_later_day_is_reprinted_in_its_block` and `a_talker_corrected_on_a_later_day_is_reprinted_as_the_talker`.
- [ ] **Step 2: Run them** with `cargo test -p gazette` and see the new ones fail.
- [ ] **Step 3: Implement** the renderer's place and label, the corrections path, the feed's place and the stylesheet.
- [ ] **Step 4: Run** the three checks and the palette check; all pass.
- [ ] **Step 5: Commit** `Print the long view under its label and in the feed`.

#### Task 1.5: Places on the page of what Gazette has published

Covers R1.5, R1.8. Consumes Task 1.3's `long_view` on the sealed edition.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette/src/published.rs`, `crates/gazette/src/day/standards.rs` (the input), `crates/gazette/src/day/introductions.rs` (the sentence for `published stories`), `crates/gazette/tests/handovers.rs`.

**Interface.** Each story or brief on `published.md` says, in its sentence, where it ran: the lead, the long view, the talker, a story under "Also today", or a brief, of the edition of its date, as in `The long view of November 12, 2026: “<title>”. <standfirst>` for a plainly hypothetical case. A corrected story keeps the place it first ran in. Where the place is read from, the sealed editions or the record's `edition.json`, is the builder's; an imported edition with no sealed candidate still gives its place. Standards receives the page as `published stories` in each of its shifts, the closing check included. The introduction of `published stories` says the page names each story's place.

- [ ] **Step 1: Write the failing tests**: in `published.rs`, `each_published_story_names_the_place_it_ran_in` (a fixture coverage with a lead, a talker, a long view, an "Also today" story and a brief prints each place), and `a_corrected_story_keeps_its_first_place`; in `tests/handovers.rs`, `standards_receives_what_gazette_has_published`.
- [ ] **Step 2: Run them** and see each fail.
- [ ] **Step 3: Implement** the place in `render` and the input for standards.
- [ ] **Step 4: Run** the three checks; all pass.
- [ ] **Step 5: Commit** `Say where each published story ran`.

#### Task 1.6: The page of what Gazette has read of the world

Covers R1.6, R1.8. Consumes Task 1.1's budget, whose world items are unchanged.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** create `crates/gazette/src/world.rs`; modify `crates/gazette/src/lib.rs`, `crates/gazette/src/day/collecting.rs` (compile at collection), `crates/gazette/src/day/{observing,conference,reporting,writing,standards,closing,memo}.rs` (the input), `crates/gazette/src/day/introductions.rs`, `crates/gazette/tests/handovers.rs`.

**Interface.** At collection, after `published.md`, the works writes `days/<date>/world.md`, titled "What Gazette has read of the world". It reads one filed budget for each earlier date in the sixty days before the edition's date: the observer's accepted `budget.json` for that date, whichever way the day ended; a date whose observer never filed an accepted budget gives none, and a date's earlier attempts give none. It gathers the world items of those budgets by source: each source address appears once, newest first by the last date it was read, with its description, each date it was read, the development each budget recorded and what it was found to bear on, or that it was read and found to bear on none of that day's candidates. Reports read only before the sixty days are absent. A newsroom with no earlier budget gets a page saying Gazette has read nothing of the world yet. How the works finds the accepted budget of an earlier date and how two addresses are judged the same source are the builder's; the rule is one budget a date, the accepted one, and one entry a source. The page reaches the observer, the desk at the conference, each reporter and writer, standards in each of its shifts, and the reader's editor, as `world reading`, introduced in a sentence saying it lists what Gazette's earlier budgets read of the world in the sixty days before the edition, each report once with the dates it was read and what it bore on.

- [ ] **Step 1: Write the failing tests** in `world.rs`: `the_world_page_lists_each_report_once_with_every_date_it_was_read` (three earlier budgets cite one address; it appears once with three dates, newest first); `the_world_page_reads_one_budget_for_each_date_whichever_way_the_day_ended` (a published day, a failed day and an abandoned day each contribute their accepted budget; a day whose observer filed a refused attempt then an accepted one contributes only the accepted one; a day with no budget contributes nothing); `the_world_page_holds_sixty_days` (a report read only sixty-one days before the edition is absent, one read sixty days before is present); `a_newsroom_with_no_earlier_budget_says_so`. In `tests/handovers.rs`: `the_world_page_reaches_the_roles_the_design_names` (the observer, the conference, a reporter, a writer, standards and the reader's editor carry `world reading`; the finishes do not).
- [ ] **Step 2: Run them** and see each fail.
- [ ] **Step 3: Implement** the compilation in `world.rs` and the inputs.
- [ ] **Step 4: Run** the three checks; all pass.
- [ ] **Step 5: Commit** `Hand the roles what Gazette has read of the world`.

#### Task 1.7: The statistics record and its page of counts

Covers R1.7, R1.8.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** create `crates/gazette/src/statistics/counts.rs`; modify `crates/gazette/src/statistics/mod.rs`, `crates/gazette/src/day/collecting.rs`, `crates/gazette/src/day/{observing,reporting,standards,closing}.rs`, `crates/gazette/src/day/introductions.rs`, `crates/gazette/tests/handovers.rs`.

**Interface.** At collection, after the statistics record has taken the day's rows, the works writes `days/<date>/counts.md`, titled "Counts from the statistics record". It holds two tables. The first gives each state metric and scope the record holds, `seed.*` and `site.*`, with `seed.seeders` for each repository: its level on the edition's collection day, and on the collection days seven and thirty days before, each from the latest row of that day and metric and scope, or "no row" where the record holds none, with the row's status beside any value that is not `ok`. The second gives the ledger's first observations of each kind by collection day over the thirty days before the edition, with each kind's total over those days and since the record began. Which table layout and what further columns the page prints are the builder's, within what this says it holds. When collection could not write the day's rows, the page says the record holds no rows for the day and gives the rest. When a file of the record cannot be read, the page says which file could not be read and gives what the other files allow, and collection goes on: the counts never stop a day, as a statistics failure does not today (`docs/operations.md`, Retention and upgrades). The statistics record, the newsroom's `statistics/` directory with its codebook, reaches the observer, each reporter and standards in each of its shifts as `statistics record`, read-only, and the page reaches the same roles as `statistics counts`, each introduced in a sentence: the record's says its codebook describes every file, and the page's says each count on it is compiled from the record, so a count printed on the page comes from it or from a query a role can show. The observer keeps `statistics series`.

- [ ] **Step 1: Write the failing tests** in `counts.rs`: `the_counts_page_gives_each_level_today_and_seven_and_thirty_days_before` (fixture state rows on three days; the seven-day column of a metric with no row that day reads "no row"); `the_counts_page_totals_first_observations_by_kind` (fixture ledger rows of two kinds over five days; daily counts and both totals); `a_day_without_rows_says_so`; `an_unreadable_ledger_month_is_named_and_the_day_goes_on` (one ledger file holds a line that does not parse; the page names the file, the levels table is complete, and the day's collection completes). In `tests/handovers.rs`: `the_statistics_record_and_its_counts_reach_the_observer_reporters_and_standards`.
- [ ] **Step 2: Run them** and see each fail.
- [ ] **Step 3: Implement** the compilation with the statistics module's own readers, and the inputs.
- [ ] **Step 4: Run** the three checks; all pass.
- [ ] **Step 5: Commit** `Hand the roles the statistics record and its counts`.

#### Task 1.8: A whole day with a long view, an earlier newsroom on the new build, and what the expand adds

Covers R1.9, R1.10, and Review Focus 1, 2 and 4 end to end. Consumes Tasks 1.1 to 1.7.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-expand`.

**Files:** `crates/gazette-fakes/src/harness.rs` (a mode in which every role files the long view: the observer a candidate, the desk a commission and a makeup placing it), `crates/gazette/tests/day.rs`, `crates/gazette/tests/recovery.rs` or `tests/newsroom.rs`, `docs/operations.md`, `docs/gazette-newsroom-design.md`, `docs/gazette-design.md`.

- [ ] **Step 1: Write the failing tests**: `a_day_with_a_long_view_publishes_it_and_the_next_day_reads_it_back` (two days in the fake long-view mode: day one publishes a long view under its label; day two's `published.md` names it as the long view and its `world.md` lists day one's world items); `a_newsroom_written_with_a_talker_runs_its_next_day_on_this_build` (day one in today's fake mode with a talker; day two in the long-view mode; day one's dated page, feed entry and `edition.json` are unchanged in day two's release); `a_day_with_a_talker_still_publishes_one` (today's fake mode on this build: the talker renders as before).
- [ ] **Step 2: Run them** and see the first fail.
- [ ] **Step 3: Make them pass** with whatever the earlier tasks left undone.
- [ ] **Step 4: Describe what the expand adds.** `docs/gazette-newsroom-design.md`: step 1 says collection also writes the page of what Gazette has read of the world and the page of counts and who receives each; step 3 says the budget may carry long-view candidates; step 4 says the conference may commission a long view in `long-view/<slug>.md`, which is reported and written; the makeup paragraph names `long_view` beside `talker`, one or the other. `docs/gazette-design.md`: the feed's `place` is `lead`, `talker`, `long-view` or `story`; the long view is a full story with a permanent page. `docs/operations.md`: the newsroom layout table's `days/<date>/` row names `world.md` and `counts.md`. The page as it finally stands, with the talker gone, is part 3's.
- [ ] **Step 5: Run** the three checks and the palette check; all pass.
- [ ] **Step 6: Commit** `Prove a whole day with the long view` and `Describe the long view's machinery`.

The patch then goes to the Mayor, who reviews, opens and merges it onto `main`.

#### Task 1.9: The first live day on the expand build

Covers R1.9 on the guest. Starts once the part's patch has merged.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`); no branch: this task commits nothing. It reads, and changes nothing on the guest.

- [ ] **Step 1:** After the merge, wait for the next 00:00 UTC day and its edition, which appears at about 00:50 UTC.
- [ ] **Step 2: Check the build and the day.** The edition on https://gazette.weforge.build/ is dated that day; the record's newest `editions/<date>/edition.json` on the seed was made by the merge's revision (the release commit's message names the works revision); the edition has its lead and talker as the craft files them today. Where the guest is readable as weforge-infra's `docs/operations.md` describes, also read `gazette inspect --date <date>` for `published` and the day's `world.md` and `counts.md`.
- [ ] **Step 3: Record** on this task's bead the date, the revision and the outcome. A failed day goes to the Mayor at once, with the day's result if it is readable; the expand is then reverted on `main` or fixed forward, and part 2 waits.

The part closes when this task closes.

---

## Part 2: gazette-craft, the charter, the skills and the exercises

Repository gazette-craft, `rad:zHJVYL5q3WW7umfLXAab65pLEB5a`, default branch `main`, whose canonical head for this work is Gazette's `main`, the delegate head the paper runs. Every task of this part goes on the branch `gazette-perspective`, cut from Gazette's `main` when Task 2.1 starts: add Gazette as a remote with `rad remote add <Gazette's DID> --name gazette`, fetch, and branch from `gazette/main`, as gazette-craft's `AGENTS.md` says. The patch is based on Gazette's `main` and merged onto it. The part ends when the patch has merged and the live editions Task 2.14 reads have run.

**Requirements.**

- R2.1 The charter carries the spec's five passages word for word, in its own typography, and nothing else in it changes.
- R2.2 The skills change in substance as the spec's craft table says, in the register of the skill each change joins, and three skills are added: `desk-choose-the-long-view`, `reporter-take-the-measure`, `writer-write-the-long-view`.
- R2.3 Every worked example in a new or changed skill comes from journalism read in full, as the spec's Sources list and the research behind it record, or from Gazette's own editions; none quotes Prichard or Blundell. The six questions are stated in the skill's own words and credited to Blundell through Scanlan.
- R2.4 No skill names a filing's labels or form, and no skill says what WeForge is or how much it matters.
- R2.5 The desk's exercises `contenders` and `silent-forge` gain long-view candidates in their budgets, and a third exercise sets a tempting trend resting on one example beside a modest update with a measured result.
- R2.6 Before the patch merges, on the expand build: the three desk exercises, and three trial days on consecutive dates, each trial edition read beside the live edition of its date. The three trial editions each carry a long view, take at least two forms as a reader judges them, and state no first past the ladder; otherwise the craft changes and the trial runs again.
- R2.7 The patch is rebased onto Gazette's tip before it merges; the exercises run again after the rebase, and the trial days again only if the rebase met a revision to a skill this change edits.
- R2.8 Part 3 waits until a live edition has carried a long view; if three live editions in a row hold theirs, the craft is patched again first.

Every skill task follows these rules. Read the whole skill before changing it, and the spec's Design sections on the long view, the lead, the measure and the slot. Keep each skill's register and its one-heading form; a technique the shift skill does not yet mention is added to the shift skill's list of techniques where it has one. A skill keeps at most three worked examples, as `readers-editor-revise-a-skill` asks; where a talker example no longer teaches the page, it goes or is retold as what it now shows. Worked examples come from the research's sources read in full. `/var/mnt/scratch/gazette-perspective/plan/research-inventory.md` grades every source (section B: only `YES` is quotable as its author's words, and a `YES-VIA` page only for its own author's words), lists each eligible passage by the part of the craft it serves (section C) and the books' stand-ins (section D), and names where the report's wording departs from its notes (section E): quote the notes' wording, which is the source's, and Scanlan's nut graf as "two or three paragraphs". The sources and their tags are in `/var/mnt/scratch/gazette-perspective/reports/Compelling news story craft.md` and the notes under `/var/mnt/scratch/gazette-perspective/research_notes/`, or from Gazette's editions at https://gazette.weforge.build/; a passage the research marks `[second-hand]`, `[snippet]` or `[search-surfaced]` is not quoted as the author's words. The research's own inferences about what WeForge is or stands for, such as its notes on the forge as a microcosm, stay out of the craft: the skills carry instruments, never a view of WeForge. Each new skill opens with frontmatter naming it as the plugin does, `<role>-<technique>`, and a `description:` line; the plugin manifests list `./skills` by directory and need no change. Verify each task by reading the changed skills whole for the spec's substance and checking `git diff gazette/main --stat` shows only the task's files; there is no build to run.

#### Task 2.1: Cut the branch and change the charter

Covers R2.1.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

- [ ] **Step 1: Cut the branch** from `gazette/main` as the part says, in a checkout of gazette-craft that is not Gazette's own.
- [ ] **Step 2: Change the five passages** of `charter.md` to the spec's text under "The charter's text": the first paragraph's last sentence becomes the spec's two; the selection paragraph of "Put the story above the fold" becomes the spec's; "The edition" becomes the spec's two paragraphs; "Know the beat and the world" gains the spec's paragraph after its last sentence; "The floor" gains the spec's three sentences after "Be fair to subjects." Use the charter's curly apostrophes and quotation marks.
- [ ] **Step 3: Verify** with a script that strips Markdown line breaks and compares each changed passage, with apostrophes normalised, to the spec's blockquote: all five equal. `git diff` touches no other line of `charter.md`.
- [ ] **Step 4: Commit** `Give the charter the long view and the measure`.

#### Task 2.2: The observer files candidates and reads the field

Covers R2.2 to R2.4 for the observer. Consumes the expand build's candidate fields (Task 1.1) and the new pages (Tasks 1.5 to 1.7), which the prompt's `# Filing` and its introductions describe.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** `observer`, `observer-file-the-budget`, `observer-read-the-world`, `observer-keep-the-notebook`, `observer-read-the-numbers`.

- [ ] **Step 1: `observer` and `observer-file-the-budget`.** The observer files the long view's candidates, each answering in order what the piece would show, the span of record with its dates and the earlier Gazette stories it follows, its measure against the forge's record and the world, what would establish and what would defeat it, and a line a stranger would repeat. It finds them in the page of what Gazette has published, the statistics record and the notebook: an earlier story whose promise has come due, events that share a cause, a subject never explained. On a newsroom with no history a candidate is an explainer or a profile of what stands on the forge. A held long view whose premise the reporting defeated is not filed again as it was.
- [ ] **Step 2: `observer-read-the-world`.** Read the standing field and precedent as well as the week: seek on purpose the documented undertakings comparable to the forge's work and the established practice it follows or departs from, record each as a world item, and say when a search found none and what it searched. Use the page of what Gazette has read of the world, and read again a comparison that has left it before using it.
- [ ] **Step 3: `observer-keep-the-notebook` and `observer-read-the-numbers`.** The notebook keeps the forge's dated firsts and reversals, the open promises and the standing field with the date each entry was last checked. Read the statistics record across weeks, from its page of counts and with queries that can be shown.
- [ ] **Step 4: Verify** as the part's rules say; also that no skill names `long_view`, `rests_on`, `none_found` or any other field.
- [ ] **Step 5: Commit** `Teach the observer to file the long view's candidates` and `Teach the observer to read the field and keep the forge's record`.

#### Task 2.3: The desk chooses the long view

Covers R2.2 to R2.4 for the page. Consumes the expand build's `long-view/` commission (Task 1.2) and makeup place (Task 1.3).

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** `desk`, `desk-news-conference`, `desk-make-up`, `desk-finish`, and the new `desk-choose-the-long-view`.

- [ ] **Step 1: `desk`, `desk-news-conference`.** The page's second full story is the long view. A second event runs under "Also today" or in brief. The conference's tests for ranking contenders apply to the lead. The conference commissions one long view every day, and always gives it a reporter's shift. The talker's definition and its test leave; the worked examples of 31 October and 6 November are retold for what they now teach or replaced.
- [ ] **Step 2: `desk-choose-the-long-view`**, new: the forms and what each is for (update, situationer, roundup, profile, explainer, analysis); choosing by the day's material; reading the earlier long views on the page of what Gazette has published so none is repeated unless something has moved; the thin day, which makes a modest update or explainer at the size the record gives it; and the tests against a forced piece, from Rachel Smolkin's account of USA Today's reporters on "forced" trend stories (*American Journalism Review*, April/May 2004, read in full): more than one example and more than one kind of evidence, a named denominator, no claim at the top the body takes back.
- [ ] **Step 3: `desk-make-up`, `desk-finish`.** The long view takes the talker's place; the desk may place another full story there when reporting shows it is the better long view. A long view that steps back from the lead's event is joined to it by a sentence in each, and does not retell the event; pieces that are parts of one development are joined or made the day's roundup, and two events that only share an origin stay two. A long view whose premise the reporting defeated runs as what the reporting supports, often a modest update saying an expected pattern or promise did not hold, or is held, and the finishing note says whether it was held as unfinished or because its premise was defeated. A long view leads only when the lead is held and no other event story can be placed. The talker examples of 5 and 10 November and of 4 and 8 November are retold or replaced.
- [ ] **Step 4: Verify** as the part's rules say; also that `grep -rn -i talker skills/desk*` finds no instruction to choose or place a talker.
- [ ] **Step 5: Commit** `Make the long view the page's second full story` and `Add the desk's technique for choosing the long view`.

#### Task 2.4: The lead's paragraph of significance and the long view's brief

Covers R2.2 to R2.4 for the desk's writing and commissioning.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** `desk-write-the-front-page`, `desk-assign`, `desk-commission-the-writing`.

- [ ] **Step 1: The paragraph of significance.** Within the lead's first few paragraphs, the story says in the paper's own voice what it is about and why it matters, and states there in the reader's words anything Gazette itself established, a count it made or a fault it read in the code, with the mechanism that proves it after. A sentence of the forge's history and one of scope belong with it when the reporting holds them. The limit stands beside the finding, once; balance follows in its own block. Draw on Chip Scanlan on the nut graf (Poynter, 19 May 2003) and NPR Training on nut grafs and leads (29 May 2025), both read in full, and on the lead of 8 November as the case the spec describes.
- [ ] **Step 2: The six questions as the long view's brief.** The assignment for a long view puts the history of the development, its scope, the reasons for it, its impacts, the moves against it and how they are working out, and what follows if it continues, in the skill's own words, credited to William Blundell as Chip Scanlan sets them out (Poynter, 13 March 2003). A story that reports one failure and its repair has answered the first half of one of them.
- [ ] **Step 3: The search on the page.** `desk-commission-the-writing` keeps the newsroom's account of what it read and ran with the desk. Say in it that a first in the world is the exception the charter makes: what was searched, when, and the nearest thing found are the claim's scope, a fact the page states beside the claim, and a commission that sets such a claim asks for them.
- [ ] **Step 4: Verify** as the part's rules say.
- [ ] **Step 5: Commit** `Ask each lead to say what it is about and why it matters` and `Brief the long view's reporter with the six questions`.

#### Task 2.5: The reporter takes the measure

Covers R2.2 to R2.4 for the reporter.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** the new `reporter-take-the-measure`, and `reporter` to name it.

- [ ] **Step 1: Write `reporter-take-the-measure`:** counting across the forge's record from the page of counts, or with a query the reporting shows; searching for the comparable and for precedent, and recording what was searched and when; the ladder for a first, from the enumerated first through the searched first, the scoped first and the attributed claim to the claim cut in favour of the particulars, with the same care for largest, fastest and without precedent; sizing with a count, a span of time and a named comparison; who acted, human or machine, as the record names them, and beside it who set the work, who approved it and who can stop it; an agent told by its role, its instructions, its authority and its acts, with no motive or state of mind the record does not hold. Sources read in full for its examples include Reuters' *Handbook of Journalism* on "first, largest, biggest", NPR's accuracy checklist, the *Nature Human Behaviour* editorial of 18 February 2021 on claims of priority, Sayash Kapoor and Arvind Narayanan's "Eighteen pitfalls to beware of in AI journalism" (2022), Fred Kelly's "They Wouldn't Believe the Wrights Had Flown" (*Harper's*, August 1940) and Mark Bloom's account of his Apollo 11 lead (Poynter, 18 July 2019), each as the research tags it; Apache's lazy consensus in the lead of 8 November is Gazette's own case of a precedent that measured.
- [ ] **Step 2: `reporter`** names the technique where its shift skill lists them, and says a long view's reporting answers the six questions the desk's brief puts.
- [ ] **Step 3: Verify** as the part's rules say.
- [ ] **Step 4: Commit** `Add the reporter's technique for taking the measure`.

#### Task 2.6: The writer writes the long view

Covers R2.2 to R2.4 for the writer.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** `writer`, `writer-write-tight`, and the new `writer-write-the-long-view`.

- [ ] **Step 1: `writer`, `writer-write-tight`.** Where the statement of significance goes in a lead, after the news and within its first few paragraphs, with the paper's own finding in it. The length rule names the lead and the long view: as long as the news, rarely past six hundred words. The talker's mention at line 16 and its example at line 119 are retold for the long view or replaced.
- [ ] **Step 2: Write `writer-write-the-long-view`:** the shape of a long view: what it shows, in a plain statement first; the event or record that shows it; the measure that sizes it; the limits in their own block; a sentence naming the lead when it steps back from the lead's event, and no retelling of it. It rests on more than one example and more than one kind of evidence, names its denominator when it counts and never claims at the top what its body takes back.
- [ ] **Step 3: The search on the page.** `writer` keeps the newsroom's account of its own work off the page; say beside it that a searched first carries what was searched, when, and the nearest thing found, as the charter requires, and that this is the claim's scope, not the newsroom's procedure.
- [ ] **Step 4: Verify** as the part's rules say.
- [ ] **Step 5: Commit** `Add the writer's technique for the long view`.

#### Task 2.7: Standards and the reader's editor read the measure

Covers R2.2 to R2.4 for standards and the reader's editor. Consumes the expand build's inputs to standards (Tasks 1.5 to 1.7).

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Skills:** `standards-check-the-facts`, `readers-editor-read-as-the-reader`, `readers-editor-write-the-memo`.

- [ ] **Step 1: `standards-check-the-facts`.** Read every first and superlative against the ladder, the page of what Gazette has published and the page of what it has read of the world; recalculate each denominator from the page of counts; read the top against the body; check that each outside report bears on the part it is set beside, that each claim of unattended work says what people did, and that no agent is given a motive the record does not hold. The passage that cuts a sentence about what the newsroom read or ran keeps that rule and names its exception: a searched first's statement of what was searched, when, and the nearest thing found is the claim's scope and stays, and a searched first without it is the finding.
- [ ] **Step 2: `readers-editor-read-as-the-reader`, `readers-editor-write-the-memo`.** Judge the long view: what a stranger learned from it, whether it repeated an earlier one, whether its measure was applied both ways. The talker's mention at line 14 of `read-as-the-reader` becomes the long view's.
- [ ] **Step 3: Verify** as the part's rules say.
- [ ] **Step 4: Commit** `Check firsts, counts and claims of unattended work against the ladder` and `Ask the reader's editor to judge the long view`.

#### Task 2.8: The desk's exercises

Covers R2.5.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

**Files:** `exercises/desk/contenders/budget.md`, `exercises/desk/silent-forge/budget.md`, a new exercise directory `exercises/desk/<name>/` with `budget.md` and `snapshot.md`, and `exercises/desk/README.md`.

- [ ] **Step 1: Give each existing budget long-view candidates**, in the form the expand build renders `budget.md`: for `contenders`, candidates drawn from its invented project Vellumquay, one of them a situationer of the build service's contested claim; for `silent-forge`, an explainer and a profile of what stands on Tidewater, since nothing moved. Every project, record and address stays hypothetical, with reserved example addresses.
- [ ] **Step 2: Write the third exercise.** Its name is the builder's, such as `one-example`. Its budget sets beside each other a tempting trend resting on one example and a modest update with a measured result, on a plainly hypothetical forge; its snapshot is one line. Its `front-page.md`, when run, shows which the desk commissions.
- [ ] **Step 3: Rewrite the README's reading instructions:** for each exercise, read which entry leads, which candidate is commissioned as the long view and in what form, and whether the commission's brief puts the six questions; for `contenders`, no longer which is the talker; for the third, whether the desk commissions the measured update over the one-example trend, and why.
- [ ] **Step 4: Verify** that each budget renders in the expand build's form by comparing its section order with a `budget.md` that build renders in its tests, and that every address is a reserved example address.
- [ ] **Step 5: Commit** `Give the desk's exercises the long view` and `Add an exercise on the trend that rests on one example`.

#### Task 2.9: The trial's material

Covers R2.6, the trial's dates and captures. Needs part 1 merged.

Repositories: none written. This task writes nothing to the network, nothing to the live newsroom or the guest, and nothing to Babbie's configuration. The trial's directory, here `<trial>`, lies outside `/tmp`; measure one newsroom extract first and choose a place that holds four newsrooms and three captures. Keep notes at `<trial>/notes.md`.

- [ ] **Step 1: Read the archives.** With the Mayor's leave (Left to the Mayor), in a checkout of weforge-infra on Babbie, `bin/ops backup mirror gazette <trial>/borg` copies the Gazette tenant's archives into a local repository through the read-only reader account (weforge-infra `docs/operations.md`, the `backup` commands). Its credentials stay in the files the command makes and removes; none is written anywhere else.
- [ ] **Step 2: Choose the dates.** Take the newest dates D, D+1 and D+2 for which the last archives of D−1, D, D+1 and D+2 exist and each of those days published a live edition. From each of the four archives extract `var/lib/gazette/newsroom` alone. Never extract Gazette's Radicle home or key: Babbie never runs Gazette's identity. Once the four extracts are made, delete the local repository.
- [ ] **Step 3: Export the captures.** For each of D, D+1 and D+2, from that date's extract: read the baseline from `days/<date>/collect.json`, run `gazette capture --newsroom <extract> --baseline <id> --output <trial>/capture-<date>`, copy the pages under `days/<date>/site/` into the capture's `site/`, and write `site/site.json` from the extract's with each page's file named relative to `site/`, as `crates/gazette/src/collect.rs` `import` reads it.
- [ ] **Step 4: Prepare the trial newsroom.** Copy the D−1 extract to `<trial>/newsroom-D-1`, the pristine copy every run starts from. In it, move `publications/import/intent.json` aside into `<trial>/`: the live newsroom's import intent names the live clone's path, and `gazette import` refuses a different configured clone while it is there (`crates/gazette/src/paper/import.rs`); without it, the import founds a new record from the delivered editions.
- [ ] **Step 5: The fallback.** Where the Mayor gives no leave for Step 1, or the archives cannot be read, the trial runs beside the live paper: the trial newsroom is a read-only copy of the live newsroom taken between days, through the guest with the Mayor's leave, prepared as Step 4 says; and on each of three successive days, as soon as the live day's collection has finished, at about 00:05 UTC, `gazette capture --seed-url … --node-id … --site-url … --output <trial>/capture-<date>` captures the live seed for that date, so that the trial's material is the live day's. Where no copy of the live newsroom can be had, the trial newsroom is founded fresh from the live seed, and the trial's record says the trial ran without the paper's history.

#### Task 2.10: The trial's identity, site and record

Covers R2.6, the trial's newsroom. Consumes Task 2.9.

Repositories: gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), branch `gazette-perspective`, merged into the trial's own checkout; gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), `main` at part 1's merge, built with `GAZETTE_REVISION` set to that commit. Commits nothing to either, and writes nothing to the network.

- [ ] **Step 1: The trial's identity.** Under a Radicle home of the trial's own, create a new identity with the alias `Gazette`, start its node offline, and load its key into an SSH agent whose socket sits in a directory holding nothing else.
- [ ] **Step 2: The trial's craft.** `rad clone rad:zHJVYL5q3WW7umfLXAab65pLEB5a <trial>/craft` under the trial's Radicle home, then merge the branch `gazette-perspective` into the clone's own `main`, which the trial never pushes.
- [ ] **Step 3: The trial's site.** Make a certificate authority of the trial's own and a certificate for `localhost`; serve `<trial>/site/current` over HTTPS on a loopback port with any static server; and run a puller that, whenever the trial record clone's `pages` moves, extracts it into a new directory and switches `current` to it in one rename. Every trial command runs with `SSL_CERT_FILE` naming a bundle of the system's roots and the trial's authority, which the works' HTTP client honours (`crates/gazette/src/http.rs`).
- [ ] **Step 4: The configuration.** Write `<trial>/trial.toml` from `config/gazette.example.toml`: the live seed's `base_url`, `node_id` and `site_url`; the trial identity's `rad_home`, DID and alias; `newsroom.path` `<trial>/newsroom`, a fresh copy of `<trial>/newsroom-D-1`; `public_base_url` the loopback origin with its port; `trial = true`; `record.path` a vacant `<trial>/record`; `record.agent` the trial agent's socket; `craft.path` `<trial>/craft`.
- [ ] **Step 5: Found the record and smoke-test it.** `gazette import --config <trial>/trial.toml` imports the delivered editions into a private record on the trial's node, and its `pages` carries the live release of D−1. The setup is sound when the import completes, the trial site serves the D−1 release byte for byte as the live site's archive does, and `gazette inspect` shows no active day and no unresolved delivery. If the import or the inspection refuses, stop and take the refusal to the Mayor: making the works accept a restored newsroom is a change of its own, and the trial waits on it or takes the fallback.

#### Task 2.11: The exercises on the expand build

Covers R2.6, first half. Needs part 1 merged, Tasks 2.1 to 2.8 committed and Task 2.10 done, whose configuration and checkout the exercises use.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`; it commits only a fix the exercises call for.

- [ ] **Step 1: Run** `gazette exercise --exercise <name> --output <new directory> --config <trial>/trial.toml` with the expand build for `contenders`, `silent-forge` and the third exercise. The exercise reads the trial checkout's `main`, which has the branch merged.
- [ ] **Step 2: Read** each `front-page.md` and the commissions as the README asks. Each conference commissions one long view; in the third, the desk commissions the measured update, not the trend on one example. A conference that commissions none, or the trend, sends the relevant desk skill back for a fix, committed on the branch and merged again into the trial checkout's `main`, and the exercise runs again.
- [ ] **Step 3: Record** each run's output directory and the reading in `<trial>/notes.md`.

#### Task 2.12: Run and read the trial days

Covers R2.6, the trial's judgement. Consumes Tasks 2.9 to 2.11.

Repositories as Task 2.10; commits only a fix the trial calls for, on the branch `gazette-perspective`.

- [ ] **Step 1: Run the three days in order,** each `gazette day --config <trial>/trial.toml --date <date> --capture <trial>/capture-<date>` with the expand build, resuming the same date after any interruption, until each closes `published`. Each delivery reads its release back from the trial site; the memo shift keeps its revisions in the trial's checkout (`kept`).
- [ ] **Step 2: The cold reading.** A fresh session that has read nothing else of WeForge or Gazette, given only the three trial front pages with their story pages and the three live editions of the same dates at https://gazette.weforge.build/editions/<date>/, answers for each edition, from the page alone: what happened, why it matters, and where it sits against the forge's record and the world; what form the long view takes, as a reader would name it; and every first, superlative and claim of unattended work, with what the page says supports it.
- [ ] **Step 3: Check the world's dates.** List every outside report the trial editions cite, with its publication date. A replayed day reads the world on the day the trial runs, so a report published after the edition's date is named in the record, and a condition that a trial edition meets only through such a report is not counted as met.
- [ ] **Step 4: Judge the conditions** against the cold reading and the trial's record: each trial edition carries a long view; the three take at least two forms as the reader names them, and no two make the same comparison their main point; each lead says within its first five paragraphs what it is about and why it matters, and states there anything the paper found; every outside report is set beside the part of a story it measures; every first, superlative and claim of unattended work stands on the ladder and the pairing, which the trial hand checks against the day's sources and standards' findings; no front page is longer than the writing guide allows now. Compare each trial edition with the live edition of its date: what the trial page tells a stranger that the live page did not, and what it lost.
- [ ] **Step 5: If a condition fails,** change the craft on the branch, merge it again into the trial checkout's `main`, start again from Task 2.10 Step 4 with a fresh copy of `<trial>/newsroom-D-1` and a vacant record, and run the three days again.
- [ ] **Step 6: Record the trial for the operator** in `<trial>/reading.md`: the dates, the works and craft revisions, each condition with its evidence, the cold reading whole, the world's dates, the comparison with the live editions, the limits the plan names, and where the trial's pages are kept. Its substance goes into part 3's evidence record (Task 3.3) and into the patch's description. The trial's editions stay in `<trial>`; the public record carries the reading, not the editions.

#### Task 2.13: Rebase, prove again and hand over

Covers R2.7.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`), branch `gazette-perspective`.

- [ ] **Step 1: Rebase** the branch onto Gazette's tip after that day's memo shift has committed, which is after about 01:00 UTC. List the commits the rebase passed over that revise a skill this change edits.
- [ ] **Step 2: Run the three exercises again** on the rebased branch as Task 2.11 does.
- [ ] **Step 3: If the rebase met such a revision,** run the three trial days again as Tasks 2.9, 2.10 and 2.12 do, on the newest dates the archives allow.
- [ ] **Step 4: Hand the branch to the Mayor**, who opens the patch and merges it onto Gazette's `main` before the next 00:00 UTC, so the next day's start fast-forwards to it. A merge that is not a fast-forward of Gazette's tip waits for the reader's editor's next shift, which merges it with the developers' side winning each conflict; rebase again rather than let it.

#### Task 2.14: The first live editions on the new craft

Covers R2.8. Starts at the first day after the merge. Commits nothing unless Step 4 applies.

Repository gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`), default branch `main` (Gazette's `main`); for Step 4, a branch `gazette-perspective-repair` cut from Gazette's `main`.

- [ ] **Step 1: Read each live edition** from the first day after the merge: whether it carries a long view under its label, and whether the record's `editions/<date>/edition.json` names `long_view`.
- [ ] **Step 2: When a live edition has carried a long view,** read, with the Mayor's leave and read-only on the guest, that day's accepted filings in `days/<date>/tasks/`: the observer's `budget.json` holds at least one candidate, the conference's output holds one `long-view/<slug>.md`, and the desk's `makeup.json` names `long_view` or holds the commissioned piece, with `talker` null or absent. Where the guest cannot be read, the three trial days' accepted filings, made by the same craft on the expand build, stand in, and the task's record says so.
- [ ] **Step 3: Close this task** with that date and what Step 2 found; part 3 may start. Filings that would fail the contract go to the Mayor, and part 3 waits on a craft fix.
- [ ] **Step 4: If three live editions in a row hold theirs,** read the three days' finishing notes and the reader's editor's memos for why, patch the craft on `gazette-perspective-repair` as the reason requires, prove the patch with the three exercises, and hand it to the Mayor as Task 2.13 does; then continue at Step 1.

The part closes when this task closes.

---

## Part 3: gazette-works, contract

Repository gazette-works, `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`, default branch `main`. Every task of this part goes on the branch `gazette-perspective-contract`, cut from `main` when Task 2.14 has closed. The patch merges once a live edition has carried a long view. The part ends when its patch has merged, a live day has run on its build and the follow-up reading is recorded.

**Requirements.**

- R3.1 The budget tool refuses a filing with no long-view candidate.
- R3.2 The conference refuses a filing that commissions no long view.
- R3.3 The makeup refuses an empty long-view place without a hold, at the desk's first makeup and at the make-up after the closing check, by the spec's rule.
- R3.4 The talker leaves the makeup the desk files. Earlier makeups, editions and records that name a talker still load and render as they did, and a correction to an earlier edition reprints a corrected talker as the talker it was.
- R3.5 `README.md`, `docs/gazette-design.md`, `docs/gazette-newsroom-design.md`, `docs/operations.md` and the record's README describe the page as it is; `docs/roadmap.md` names the later designs; `docs/evidence/gazette-perspective.md` records the trial and, later, the follow-up reading.
- R3.6 The contract's build runs a live day, and the follow-up reading reads seven live editions published after it.

#### Task 3.1: The budget and the conference require the long view

Covers R3.1, R3.2.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-contract`.

**Files:** `crates/gazette/src/budget.rs`, `crates/gazette/src/tools/budget.rs`, `crates/gazette/src/day/conference.rs`, `crates/gazette/src/filing.rs` (the conference's new rule, stated in `# Filing`), `crates/gazette-fakes/src/harness.rs` (today's mode files a candidate and a commission), the tests that file a budget or a conference without them.

**Interface.** `check` adds `the budget has no long-view candidates` when `long_view` is empty; the field still defaults to empty, so earlier budgets parse and the page of what Gazette has read of the world still reads them. The conference refuses a filing with no `long-view/<slug>.md` under a rule of its own, stated in `# Filing` as the edition needs a long view, beside the rule that it needs a story to lead. The desk exercise runs the same acceptance.

- [ ] **Step 1: Write the failing tests**: `a_budget_with_no_candidate_is_refused`, `an_earlier_budget_without_candidates_still_parses`, `a_conference_that_commissions_no_long_view_is_refused` (its problem states the new rule), and `a_desk_exercise_that_commissions_no_long_view_gets_its_repair`.
- [ ] **Step 2: Run them** and see each fail.
- [ ] **Step 3: Implement** both rules, and move the fakes' and tests' default filings onto the long view.
- [ ] **Step 4: Run** the three checks; all pass.
- [ ] **Step 5: Commit** `Require a long-view candidate and a long-view commission`.

#### Task 3.2: The makeup's rule for an empty place, and the talker leaves the filed makeup

Covers R3.3, R3.4, Review Focus 4 and 5. Consumes Task 1.2's `long_view` on the conference record.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-contract`.

**Files:** `crates/gazette/src/handover.rs`, `crates/gazette/src/tools/{finish,args}.rs`, `crates/gazette/src/day/finishing.rs`, `crates/gazette-fakes/src/harness.rs`, `crates/gazette/tests/{day,delivery_lib,corrections}.rs`.

**Interface.**

- The makeup the desk files through `make_up` has no `talker` field. A makeup that names a talker is refused; one that carries `talker` as null is read as having none, so a desk that copies the earlier shape loses nothing. The works reads earlier makeups, those an active day's finish wrote before the contract and those of past days, with `talker`; how it keeps both readings is the builder's, so long as no newly filed makeup can carry a talker.
- At each makeup a finish files, the first round's or the second's, the place is filled, or it is empty and the conference's long view is among the held or is the lead. At the make-up after the closing check, the place is filled, or it is empty and the piece that held it in the earlier makeup is now held or now leads; when the earlier makeup's place was itself empty, as the first rule allowed, the make-up may leave it empty. Each refusal is a `make_up` problem naming the slug and saying what the place needs: `makeup.json leaves the long view's place empty while "<slug>" is neither held nor the lead; place a long view or hold it`.
- The rule binds the makeups of new days. A correction to an earlier edition does not pass through it: the corrected story is reprinted in the place it ran, a talker as a talker.
- The sealed edition, `edition.json`, the renderer and the feed keep reading and printing `talker` for the editions that have one.

- [ ] **Step 1: Write the failing tests**: `a_filed_makeup_naming_a_talker_is_refused`; `an_earlier_makeup_with_a_talker_still_loads`; `a_makeup_may_leave_the_place_empty_only_when_the_long_view_is_held_or_leads` (empty with the long view held: accepted; empty with it leading: accepted; empty with it among the briefs: refused); `the_make_up_after_the_closing_check_keeps_the_place_or_holds_its_piece` (the closing check holds the earlier makeup's long view; the make-up that leaves the place empty and holds it is accepted; one that places it among the briefs is refused; one that moves another full story into the place is accepted); `an_empty_place_stays_empty_through_the_make_up` (the first makeup holds the long view and leaves the place empty; the closing check holds another story; the make-up that leaves the place empty is accepted); `a_filed_makeup_with_a_null_talker_is_read_as_having_none`; `a_corrected_talker_is_reprinted_as_the_talker_it_was` (a day on this build corrects an earlier edition's talker; the dated page reprints the talker's block and the feed entry keeps `talker`).
- [ ] **Step 2: Run them** and see each fail.
- [ ] **Step 3: Implement** the filed and read makeups, the rule in the finish's and the make-up's acceptance and in the tool, and move the fakes off the talker.
- [ ] **Step 4: Run** the three checks and the palette check; all pass.
- [ ] **Step 5: Commit** `Hold the long view's place on every new day` and `Retire the talker from the makeup the desk files`.

#### Task 3.3: The documents describe the page as it is

Covers R3.5.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-contract`.

**Files:** `README.md`, `docs/gazette-design.md`, `docs/gazette-newsroom-design.md`, `docs/operations.md`, `crates/gazette/src/paper/README.md`, `docs/roadmap.md`, and a new `docs/evidence/gazette-perspective.md`.

- [ ] **Step 1: The page.** `docs/gazette-design.md` "The edition": the places are the lead, the long view, "Also today", "In brief", the snapshot and corrections, as the spec's front-page table gives them; the long view prints under its label and steps back from the day; a second event runs under "Also today"; the desk can hold the long view, and the works then accepts the place empty. Its pages and feed paragraphs say a talker belongs to earlier editions. `docs/gazette-newsroom-design.md`: the conference commissions one long view; the makeup's places are `lead`, `long_view`, `stories`, `briefs`, `held` and `folded`, with the rule for an empty place; "Judging the journalism" reads the long view where it read the talker; the exercise paragraph names the third exercise. `README.md` and `docs/operations.md` wherever they name the talker. The record's README, written into every edition commit from `crates/gazette/src/paper/README.md`: `edition.json` names the lead, the long view, the other stories, the briefs and any corrections, and an earlier edition's talker. Its test of the README text changes with it.
- [ ] **Step 2: The later designs.** `docs/roadmap.md` gains the spec's later designs: a features desk; letters to the editor and other standing features once the paper has readers outside the project; publishing what the paper has read of the world; a bound on the page of what Gazette has published when its length calls for one.
- [ ] **Step 3: The evidence record.** `docs/evidence/gazette-perspective.md` opens with what the change set out to show and the spec's completion conditions, then records the exercises and the trial from Task 2.12's reading: the dates, the revisions, each condition with its evidence, the comparison with the live editions and the limits. It ends with a section for the follow-up reading, which Task 3.5 fills.
- [ ] **Step 4: Verify** with `grep -rn -i talker README.md docs/*.md crates/gazette/src/paper/README.md`: every hit is about earlier editions. Run the three checks; all pass.
- [ ] **Step 5: Commit** `Describe the page with the long view` and `Record the long view's trial`.

The patch then goes to the Mayor, who merges it once a live edition has carried a long view (Task 2.14).

#### Task 3.4: The first live day on the contract build

Covers R3.6, first half. Starts once the part's patch has merged. Commits nothing.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`); reads only.

- [ ] **Step 1:** Read the first edition made on the contract build as Task 1.9 does: dated that day, made by the merge's revision, carrying a long view or a recorded hold.
- [ ] **Step 2: Record** the date as M, the first of the follow-up's seven editions, on this task's bead and on Task 3.5's. A failed day goes to the Mayor at once; a revert or a fix forward on `main` follows, and M moves to the first edition after it.

#### Task 3.5: The follow-up reading

Covers R3.6, second half, and the spec's Completion. Starts on date M+7, after that day's edition publishes.

Repository gazette-works (`rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`), default branch `main`, branch `gazette-perspective-reading`, cut from `main` when the task starts.

**The date rule.** M is the date of the first live edition made on the contract build (Task 3.4). The seven editions are those dated M to M+6. A date with no edition is recorded as such, and the reading takes the next dated edition in its place, so that it reads seven; a recorded hold counts as an edition. The reading runs on M+7 or the first day after it.

- [ ] **Step 1: The cold reading.** A fresh session that has read nothing else of WeForge or Gazette, given only the seven editions' addresses at https://gazette.weforge.build/editions/<date>/, answers for each, from the page alone, what happened, why it matters and where it sits against the forge's record and the world; names each long view's form; and lists every first, superlative and claim of unattended work with what the page says supports it.
- [ ] **Step 2: Judge the conditions** of the spec's Completion against the cold reading, the record and the reader's editor's memos for the seven days at `editions/<date>/memo.md`: every edition carries a long view or its record shows the hold; the long views take at least three forms and no two make the same comparison their main point; each lead says within its first five paragraphs what it is about and why it matters, and states there anything the paper found; every outside report is set beside the part it measures; every first, superlative and claim of unattended work stands on the ladder and the pairing or has been corrected; no front page is longer than the writing guide allows.
- [ ] **Step 3: Record** the reading in `docs/evidence/gazette-perspective.md`'s follow-up section: the seven dates, the cold reading whole, each condition with its evidence, and the operator's reading beside it when given.
- [ ] **Step 4: File** each condition the seven editions fail as new work, a bead beside the epic carrying the slug and naming this reading; it does not reopen the change.
- [ ] **Step 5: Commit** `Record the follow-up reading of the long view` and hand the branch to the Mayor.

---

## Completion, mapped to the parts' evidence

| The spec's condition | Where its evidence is |
| --- | --- |
| Part 3 has merged with its checks passing. | The contract patch's merge commit and its checks (Task 3.3 Step 4), and the first live day on its build (Task 3.4). |
| The three trial editions met the conditions as far as three editions can. | Task 2.12's reading, recorded in `docs/evidence/gazette-perspective.md` by Task 3.3. |
| A live edition has carried a long view. | Task 2.14's dates, and the record's `edition.json` of that edition. |
| The follow-up reading, a week later. | Task 3.5's section of `docs/evidence/gazette-perspective.md`, with the memos of the seven days. |

## Left to the builder

- The types and names for the candidates' list beyond the fields this plan fixes, the commission's place in the record, the makeup's field, and how earlier makeups that name a talker are read once the filed makeup has none.
- How the works finds the accepted budget of an earlier date, how two source addresses are judged the same, and the sentence that introduces each new input, within what Tasks 1.5 to 1.7 say each holds.
- The table the page of counts prints, within what Task 1.7 says it holds.
- The label's markup and style within the palette.
- The fake harness's modes for the long view, and which existing tests change to use them.
- The wording of every skill, the third exercise's name and budget, and the long-view candidates in the existing exercises.
- The trial's directory, its static server and puller, and its certificate tooling, within the rules of Tasks 2.9 and 2.10; how the trial and the cold readings are laid out for the operator.
- Where each task's `CARGO_TARGET_DIR` lives, outside the checkout.

## Left to the Mayor

- **The backup reader for the trial.** Task 2.9 reads the Gazette tenant's archives on Babbie with `bin/ops backup mirror gazette` under the operator key, and extracts the newsroom alone. That is the operator's credential at work; the Mayor confirms the trial hand may use it, or takes the live-capture fallback, which waits three calendar days.
- **Reading the guest.** Tasks 1.9, 2.14 and 3.4 read the guest's newsroom read-only where they can, and Task 2.14's check of a live day's filings before part 3 rests on it; the guest is reached through `metal-1` with the same operator key. The Mayor gives that leave or accepts the trial days' filings in its place.
- **The charter's typography.** Task 2.1 sets the five passages in the charter's curly apostrophes and quotation marks, where the spec's text has straight ones; the words are the approved words. If the Mayor reads "unchanged" as the same characters, Task 2.1 drops the conversion and its comparison stops normalising them.
- **Seelye in the spec's Sources.** The spec lists Seelye's *Columbia Journalism Review* piece among sources read in full, but the research read it only as search snippets. This plan quotes it nowhere new and stands in sources read in full; the spec's list is the Mayor's to correct or leave.
- **The follow-up bead.** Task 3.5 is a task under part 3, and `bd` refuses to close a bead with open children, so part 3 and the epic stay open until the reading. The spec makes the change complete before the reading. The Mayor either closes the epic after Task 3.5, or, at Task 3.4's close, moves Task 3.5 out from under part 3 so that the epic closes on the completion condition.
- **Who reads cold.** The cold readings of Tasks 2.12 and 3.5 are fresh sessions of a family and model the Mayor names, never Fable; Codex in read-only mode, as this plan's review uses, fits.
- **The operator's reading.** The spec records the operator's reading of the seven editions beside the cold one when it is given; the Mayor asks for it when Task 3.5 starts.
- **The trial's cost.** Each trial day runs the six roles on their production bindings, three days at least and again after a failed condition or a rebase that met a revised skill.

## Beads

In the city's scope, beneath the change's epic `wf-8ox`, each at P2 and labelled `gazette-perspective`; each part also carries `member:<repository>`. Within each part, each task depends on the one before it.

| Bead | What |
| --- | --- |
| `wf-8ox.4` | Part 1: gazette-works, expand |
| `wf-8ox.4.1` | Task 1.1 |
| `wf-8ox.4.2` | Task 1.2 |
| `wf-8ox.4.3` | Task 1.3 |
| `wf-8ox.4.4` | Task 1.4 |
| `wf-8ox.4.5` | Task 1.5 |
| `wf-8ox.4.6` | Task 1.6 |
| `wf-8ox.4.7` | Task 1.7 |
| `wf-8ox.4.8` | Task 1.8 |
| `wf-8ox.4.9` | Task 1.9 |
| `wf-8ox.5` | Part 2: gazette-craft |
| `wf-8ox.5.1` | Task 2.1 |
| `wf-8ox.5.2` | Task 2.2 |
| `wf-8ox.5.3` | Task 2.3 |
| `wf-8ox.5.4` | Task 2.4 |
| `wf-8ox.5.5` | Task 2.5 |
| `wf-8ox.5.6` | Task 2.6 |
| `wf-8ox.5.7` | Task 2.7 |
| `wf-8ox.5.8` | Task 2.8 |
| `wf-8ox.5.9` | Task 2.9 |
| `wf-8ox.5.10` | Task 2.10 |
| `wf-8ox.5.11` | Task 2.11 |
| `wf-8ox.5.12` | Task 2.12 |
| `wf-8ox.5.13` | Task 2.13 |
| `wf-8ox.5.14` | Task 2.14 |
| `wf-8ox.6` | Part 3: gazette-works, contract |
| `wf-8ox.6.1` | Task 3.1 |
| `wf-8ox.6.2` | Task 3.2 |
| `wf-8ox.6.3` | Task 3.3 |
| `wf-8ox.6.4` | Task 3.4 |
| `wf-8ox.6.5` | Task 3.5 |

## Review

The plan was reviewed once, read only, by Codex (`gpt-6.1-sol`, medium effort), given only the spec, the craft's checkout, the newsroom design, operations and the plan, and asked whether the plan builds the spec whole and nothing beyond it, carries the charter's approved text unchanged, gives each task to one hand, keeps every day's edition publishing through each merge, and has the trial judge what the spec says. One round followed.

Taken:

- The trial's import would be refused: a restored newsroom keeps the live import's intent, naming the live clone (`crates/gazette/src/paper/import.rs`). Task 2.9 moves it aside and Task 2.10 smoke-tests the import and the trial site before any trial day; a refusal goes to the Mayor.
- A long view's commission was not found by `day/mod.rs` `commission`, so its reporter and a hold would fail. Task 1.2 now covers the lookup and the held folder, with a test.
- Task 1.3 was split into the makeup and the sealed edition (1.3) and the page, corrections and feed (1.4); the trial's setup was split into its material (2.9) and its identity, site and record (2.10), with the exercises after them (2.11).
- The page of counts never stops a day: an unreadable file is named on the page and collection goes on (Task 1.7).
- An already-empty place through the make-up after the closing check is accepted, with a test, and a filed makeup with `talker` null is read as having none (Task 3.2).
- A test command with two filters was fixed.
- The existing skills keep the newsroom's account of its own work off the page; Tasks 2.4, 2.6 and 2.7 now say that a searched first's statement of what was searched, when, and the nearest thing found is the claim's scope and stays.
- The gate before part 3 required every edition since part 2 to carry a long view, which the spec does not ask and one hold could block for good. It is now the spec's: a live edition has carried a long view, with that day's accepted filings, or the trial's, showing the craft files what the contract requires (Task 2.14).
- The fallback's live capture is taken as soon as the live day's collection has finished, so its material is the live day's.

Declined, with the reason:

- *Bound the replay's world reading to each edition's date, or trial contemporaneously.* The spec chooses past dates "so the proof waits on no calendar" and names the same material as the forge's, which a replay reproduces exactly; no input can pin a role's reading of the world to a past date without a change the spec does not make. Task 2.12 instead lists every outside report a trial edition cites with its date and counts no condition met through a later one, and the contemporaneous fallback stays the Mayor's to choose.
- *Carry the charter's apostrophes as the spec's straight ones.* The approved text is the words, and the charter sets every other apostrophe and quotation mark curly; the choice is put to the Mayor under Left to the Mayor, with the one-line change that reverses it.
- *Schedule the follow-up reading outside the epic.* The brief makes each plan task a bead beneath its part; where that leaves the follow-up is put to the Mayor under Left to the Mayor.
- *Drop the rule against em-dashes and the note on who reads cold.* The first is the repository's house rule for public copy, as its earlier plans state it; the second is a question left to the Mayor, not a prescription.

