# Worked Examples Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Write one or two real cases of great journalism, most of them modest software news, into ten of Gazette's skills as paragraphs of judgment, then judge the result by rerunning the client-arrival day.

**Architecture:** The change is prose in files that already exist: `gazette/skills/<role>/<name>/SKILL.md`. No code, no new files, no reference tree. Each example is a paragraph in the skill's own register, credited in the sentence, quoting a story only where the page's licence allows and the sentences teach. The binary compiles the skills as it does now; `cargo test` already checks that each skill opens with a title and a one-line description and that the compiled doctrine matches the files.

**Tech Stack:** Markdown skill files; `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; the `gazette` binary's `exercise` and `day` commands for the checks that read the result.

**Spec:** `docs/superpowers/specs/2026-10-15-worked-examples-design.md`

## Global Constraints

- Everything in the repository is public copy. A free story (a United States work published in 1930 or earlier, or a Wikinews story under the licence its page states, with attribution) may be quoted at the length its lesson needs. Any other story is described, with its headline and at most a sentence or two quoted.
- The credit in the skill names the outlet, the date, the author where the page names one, and the headline, as the skills already credit Prichard and Slate. No URL goes into a skill; the addresses live in the spec's references.
- Invent nothing. A quotation is copied from the page. A journalist's reason appears only where a source records it; otherwise the example says what is on the page and what it gave the reader.
- The move onto Gazette's beat is a plainly hypothetical case in the skills' own style ("Suppose, hypothetically, …"). No founding example names a Gazette edition.
- An example shows the move done well. It may judge a real page that buried its news; it never shows an invented poor version of Gazette copy beside a better one.
- A skill carries at most three worked examples, real cases included, and stays readable in one sitting. An example that does the job of a skill's hypothetical case replaces it.
- Each example reads as one paragraph of judgment in the skill's voice: what the paper had, what it put where, what a stranger got, the move on the beat. Length and order follow the story.
- The real cases the skills already carry stay, except the `news-conference` sentence about a hotel bar (Task 1).

Saved copies of every page named below, fetched 2026-10-15, are at `/var/lib/orca/.local/state/gazette-research/2026-10-15-worked-examples/sources/`; the live addresses are in the spec's references. Read the live page where it is reachable, and check every quoted string against the saved copy with `grep -F`.

## Review Focus

1. A quoted string that differs from the page by a character: a straightened quotation mark, a dropped "itself", a changed numeral. Each task's check step greps the exact string in the saved copy.
2. An example that gives a journalist a reason the page does not state ("the desk judged", "the editor chose to lead with"). The reviewer reads each example for verbs of intention and sends back any that the source does not support. Task 8's read covers all ten.
3. A credit with the wrong date or author. The Ritchie obituary is dated 13 October 2011 online and 14 October in print; the Firefox cover is posted 9 November 2004; the Wikinews pages carry their own dates. Each task's check step names the date the skill must carry.
4. A licence stated from policy rather than from the page. The git page says CC BY 2.5 though Wikinews' policy would make an April 2005 story public domain; the Firefox-downloads page says public domain. The skill credits what its page says (Task 5).
5. A role's skill set grown past one sitting. Task 8 counts words per role before and after and reads each set aloud.

---

### Task 1: The desk's news conference and front page

**Files:**
- Modify: `gazette/skills/desk/news-conference/SKILL.md`
- Modify: `gazette/skills/desk/write-the-front-page/SKILL.md`

**Interfaces:**
- Consumes: the spec's table rows for `desk/news-conference` and `desk/write-the-front-page`; the sketch under "A worked example".
- Produces: nothing other tasks use.

`news-conference` already carries Woodhull (p. 6) and Ron Martin (p. 177), so one example fits: USA Today on Firefox 1.0. The transistor sketch goes to `write-the-front-page`, whose lesson it is (the knowable consequence belongs first), as its third case beside Malaga and left-pad.

- [ ] **Step 1: Read the pages**

`usat-firefox-2004.txt`, `encyclopedia-usa-today.txt`, `nyt-1948-transistor.txt`, `register-leftpad.txt`, and the live pages where reachable.

- [ ] **Step 2: Replace the hotel-bar sentence in `news-conference`**

The sentence "Neuharth tested interest outside the newsroom by polling people in a hotel bar" becomes a credited account from Andrew Milner's "USA Today" entry in the *St. James Encyclopedia of Popular Culture*: the editors spent much of 14 September 1982 on the streets and in offices in suburban Washington, determining what the public was most interested in. The next sentence ("Both brought the decision back to the people who would meet the page") stays true of the replacement.

- [ ] **Step 3: Write the Firefox example into `news-conference`**

One paragraph after the Prichard material, before the `front-page.md` instruction. Credit: USA Today, 9 November 2004, Byron Acohido, "Firefox ignites demand for alternative browser". What is on the page: the Money cover on the day a free browser reached 1.0 opened on a 19-year-old Stanford sophomore who helped write it, up until 5 a.m. watching a surge in download requests, and sized the contest with Explorer's 95% share since 1999. The move: a release led the section because the desk found in it the person and the number that make a stranger stop. A hypothetical transfer on Gazette's beat, two sentences.

- [ ] **Step 4: Write the transistor and left-pad examples into `write-the-front-page`**

After the Malaga paragraph. The transistor paragraph is the spec's sketch, in the skill's voice; it quotes the two lines the spec quotes. The left-pad paragraph: The Register, 23 March 2016, Chris Williams, "How one developer just broke Node, Babel and thousands of projects in 11 lines of JavaScript"; the headline put the disproportion in numbers a stranger feels and the first sentence opened on what programmers saw ("broken builds and failed installations") before naming the registry. One hypothetical transfer serves both.

- [ ] **Step 5: Check the quotations and the cap**

Run, from the sources directory:
`grep -F 'was demonstrated for the first time yesterday at Bell Telephone Laboratories' nyt-1948-transistor.txt && grep -F 'which contained none of the conventional tubes' nyt-1948-transistor.txt && grep -F 'broken builds and failed installations' register-leftpad.txt && grep -F 'up until 5 a.m. Tuesday watching a surge in download requests' usat-firefox-2004.txt && grep -F 'on the streets and in offices in suburban Washington' encyclopedia-usa-today.txt`
Expected: five matching lines. Count the real cases in each skill: `news-conference` three (Woodhull, Martin, Firefox), `write-the-front-page` three (Malaga, transistor, left-pad). Confirm no `http` in either file: `grep -c http gazette/skills/desk/*/SKILL.md` prints 0 for each.

- [ ] **Step 6: Run the doctrine tests**

Run: `cargo test -p gazette doctrine`
Expected: all pass (title and description present; compiled doctrine matches the files).

- [ ] **Step 7: Commit**

```bash
git add gazette/skills/desk/news-conference/SKILL.md gazette/skills/desk/write-the-front-page/SKILL.md
git commit -m "Show the desk a release that led its section and a consequence that belonged first"
```

### Task 2: The desk's assignment

**Files:**
- Modify: `gazette/skills/desk/assign/SKILL.md`

**Interfaces:**
- Consumes: the spec's `desk/assign` row.
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the pages**

`wikinews-firefox-50m.txt` (public domain, 1 May 2005) and `wikinews-wikipedia-outage.txt` (CC BY 2.5, 13 February 2006).

- [ ] **Step 2: Write one paragraph showing two shapes an assignment can name**

After the library hypothetical. The download story is told through a public counter, to the minute, quoting "The fifty millionth download itself came at 8:58am PST on April 29. The number excludes upgrades." The outage is told by the clock, from the failed server at about 10:00 UTC, through editing shut off for two hours and 47 minutes, to near-normal from 21:45, ending on what was still unknown at 22:00. The paragraph ends on what the desk does with this: an assignment can say "tell it through the counter and what the counter misses" or "tell it by the clock" in a sentence of plain prose. Credit both as Wikinews with their dates and headlines and the licence each page states.

- [ ] **Step 3: Check the quotations**

Run: `grep -F 'came at 8:58am PST on April 29. The number excludes upgrades' wikinews-firefox-50m.txt && grep -F 'two hours and 47 minutes' wikinews-wikipedia-outage.txt && grep -F 'from about 21:45 UTC' wikinews-wikipedia-outage.txt`
Expected: three matching lines.

- [ ] **Step 4: Run the doctrine tests and commit**

Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/desk/assign/SKILL.md
git commit -m "Show the desk two shapes an assignment can name in a sentence"
```

### Task 3: The observer on the beat

**Files:**
- Modify: `gazette/skills/observer/walk-the-beat/SKILL.md`

**Interfaces:**
- Consumes: the spec's `observer/walk-the-beat` row.
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the page**

`register-meltdown.txt`; The Register, 2 January 2018, Chris Williams, "Kernel-memory-leaking Intel processor design flaw forces Linux, Windows redesign".

- [ ] **Step 2: Write the example**

One paragraph after the mapping-project hypothetical, which stays. What is on the page: a story under embargo found in records anyone could read, kernel patches "available for all to see but comments in the source code have been redacted", and AMD's message to the kernel mailing list over Christmas saying it was not affected. The move: the records the observer reads every day carried the story before anyone announced it. Transfer: suppose, hypothetically, a patch series whose commit messages say less than its diff.

- [ ] **Step 3: Check the quotation and the credit**

Run: `grep -F 'available for all to see but comments in the source code have been redacted' register-meltdown.txt`
Expected: one matching line. The skill names The Register, the date and Chris Williams.

- [ ] **Step 4: Run the doctrine tests and commit**

Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/observer/walk-the-beat/SKILL.md
git commit -m "Show the observer a story found in public patches before its embargo lifted"
```

### Task 4: The reporter establishing a story

**Files:**
- Modify: `gazette/skills/reporter/establish-the-story/SKILL.md`

**Interfaces:**
- Consumes: the spec's `reporter/establish-the-story` row.
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the pages**

`lwn-who-wrote-2620.txt` (LWN.net, 21 February 2007, Jonathan Corbet, "Who wrote 2.6.20?"; the page's byline is "corbet") and `wikinews-hurd-l4.txt` (public domain, 5 February 2005).

- [ ] **Step 2: Write the two examples**

The hospital-migration hypothetical stays. LWN: a magazine called Linux "volunteer-created"; the editor counted the 4,983 non-merge changesets of one release by author and employer and found "at least 65% of the code" came from people working for companies. The move: a claim tested against the repository itself. Hurd: the story reported the first program running on the new kernel, quoted "The dinner is prepared!", then quoted the developer's later post that most applications "won't run because they need a filesystem or other gimmicks"; the finding was the size the record supported. One hypothetical transfer.

- [ ] **Step 3: Check the quotations**

Run: `grep -F 'at least 65% of the code' lwn-who-wrote-2620.txt && grep -F '4983' lwn-who-wrote-2620.txt && grep -F 'The dinner is prepared!' wikinews-hurd-l4.txt && grep -F "won't run because they need a filesystem or other gimmicks" wikinews-hurd-l4.txt`
Expected: four matching lines.

- [ ] **Step 4: Run the doctrine tests and commit**

Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/reporter/establish-the-story/SKILL.md
git commit -m "Show the reporter a claim counted against the repository and a first run sized by its record"
```

### Task 5: The writer's three skills

**Files:**
- Modify: `gazette/skills/writer/write-tight/SKILL.md`
- Modify: `gazette/skills/writer/write-a-brief/SKILL.md`
- Modify: `gazette/skills/writer/use-the-page/SKILL.md`

**Interfaces:**
- Consumes: the spec's three writer rows.
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the pages**

`nyt-ritchie.txt`, `wikinews-wine.txt`, `wikinews-git.txt`, `nyt-1901-dawson-wikisource.txt`, `wikinews-eol.txt`, `lwn-who-wrote-2620.txt`.

- [ ] **Step 2: `write-tight`: Ritchie and Wine**

After the CJR paragraph. Ritchie: The New York Times, 14 October 2011, Steve Lohr, "Dennis Ritchie, Trailblazer in Digital Era, Dies at 70"; the first sentence named "search engines like Google and smartphones" before C or Unix, for a man most readers had never heard of. Wine: Wikinews, 27 October 2005, "First beta of Windows API 'Wine' released", CC BY 2.5; quote its first sentence whole, say that the second paragraph tells a user what the software lets them do, and that the fourth states plainly that more work is expected while some have used it for years. One transfer.

- [ ] **Step 3: `write-a-brief`: git and Dawson**

The translation-tool hypothetical is replaced by the two real briefs. git: Wikinews, 13 April 2005, "Torvalds codes temporary replacement for Bitkeeper", credited under the licence the page states (CC BY 2.5), first paragraph quoted whole; the dispute in the opening clause, the program in the main one, named by version and by its author's own description. Dawson: The New York Times, 1 August 1901, "Telegraph Line to Dawson", public domain, quoted whole: one sentence of news, then the sections and their miles, 1,754 in all. The paragraph after the quotations says what each gave a stranger.

- [ ] **Step 4: `use-the-page`: the Encyclopedia of Life and LWN's tables**

The mapping-council hypothetical stays. Encyclopedia of Life: Wikinews, 27 February 2008, CC BY 2.5; "During five-and-a-half hours, the site logged 11.5 million hits", then 25 full profiles against a goal of 1.8 million species. LWN's tables of changesets by developer and by employer let a reader hold the whole count at once while the prose says what it means; describe, quote nothing beyond a figure.

- [ ] **Step 5: Check the quotations, licences and caps**

Run: `grep -F 'search engines like Google and smartphones' nyt-ritchie.txt && grep -F 'After 12 years of work, the first beta version of Wine' wikinews-wine.txt && grep -F 'a stupid (but extremely fast) directory content manager' wikinews-git.txt && grep -F 'Creative Commons Attribution 2.5' wikinews-git.txt && grep -F 'making in all 1,754 miles of line' nyt-1901-dawson-wikisource.txt && grep -F 'During five-and-a-half hours, the site logged 11.5 million hits' wikinews-eol.txt`
Expected: six matching lines. Each writer skill carries at most three worked examples; `grep -c http gazette/skills/writer/*/SKILL.md` prints 0 for each.

- [ ] **Step 6: Run the doctrine tests and commit**

Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/writer/write-tight/SKILL.md gazette/skills/writer/write-a-brief/SKILL.md gazette/skills/writer/use-the-page/SKILL.md
git commit -m "Show the writer openings that name the reader's stake, two whole briefs and figures that size a story"
```

### Task 6: Standards checking the facts

**Files:**
- Modify: `gazette/skills/standards/check-the-facts/SKILL.md`

**Interfaces:**
- Consumes: the spec's `standards/check-the-facts` row.
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the pages**

`nyt-1880-edison-workshop.txt` (public domain), `ars-xz-first.txt` and `ars-xz-live.txt` (Ars Technica, 29 March 2024, Dan Goodin).

- [ ] **Step 2: Write the two examples**

The build-service hypothetical stays. Edison: The New York Times, 16 January 1880, "Thomas A. Edison's Workshop"; against glowing published accounts, the paper printed what a visitor found, a half-dozen small buildings, one assistant testing telephones, and the answer to "How many lights have you in operation?": "Somewhere about 70 or 80". The move: the claim checked against the thing. xz: the headline said the backdoor "breaks" encrypted SSH connections in its first hour and "targets" them once researchers had read the code; the verb corrected to what the evidence established. One transfer.

- [ ] **Step 3: Check the quotations**

Run: `grep -F 'Somewhere about 70 or 80' nyt-1880-edison-workshop.txt && grep -F 'breaks encrypted SSH connections' ars-xz-first.txt && grep -F 'targets encrypted SSH connections' ars-xz-live.txt`
Expected: three matching lines.

- [ ] **Step 4: Run the doctrine tests and commit**

Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/standards/check-the-facts/SKILL.md
git commit -m "Show standards a claim checked at the workshop and a headline verb corrected to the evidence"
```

### Task 7: The reader's editor

**Files:**
- Modify: `gazette/skills/readers-editor/write-the-memo/SKILL.md`
- Modify: `gazette/skills/readers-editor/revise-a-skill/SKILL.md`

**Interfaces:**
- Consumes: the spec's `readers-editor/write-the-memo` row and "What the reader's editor adds".
- Produces: nothing other tasks use.

- [ ] **Step 1: Read the page**

`guardian-whatsapp.txt`; The Guardian, 28 June 2017, Paul Chadwick, "Flawed reporting about WhatsApp".

- [ ] **Step 2: Write the Chadwick example into `write-the-memo`**

After the Neuharth memo paragraph. The readers' editor opened with the verdict against his own paper's story, separated what it got right from what it got wrong, and named the exact failure: "having dialled back the cause for alarm, the Guardian failed to dial back expressions of alarm". A memo that points at a passage and the choice that produced it. One transfer.

- [ ] **Step 3: Add one sentence to `revise-a-skill`**

Beside "with the reason beside the technique and a worked example that carries it": an example the reader's editor adds comes from a Gazette edition it names, and a skill carries at most three.

- [ ] **Step 4: Check the quotation and the tests, then commit**

Run: `grep -F 'having dialled back the cause for alarm, the Guardian failed to dial back expressions of alarm' guardian-whatsapp.txt` — expected: one line. Run: `cargo test -p gazette doctrine` — expected: pass.

```bash
git add gazette/skills/readers-editor/write-the-memo/SKILL.md gazette/skills/readers-editor/revise-a-skill/SKILL.md
git commit -m "Show the reader's editor a verdict that names the exact failure, and where its own examples come from"
```

### Task 8: Read the whole set

**Files:**
- Modify: any of the ten skills, as the read requires.

**Interfaces:**
- Consumes: Tasks 1–7.
- Produces: the founding set as the judging day will compile it.

- [ ] **Step 1: Count and read**

Run: `for r in desk observer reporter writer standards readers-editor; do echo $r $(cat gazette/skills/$r/*/SKILL.md | wc -w); done` and compare with the same command on `main`. Read each role's set in one sitting, aloud. For every example, check: the credit is in the sentence; no verb attributes a reason the page does not state; the transfer is marked hypothetical; the paragraph reads in the skill's voice, not a form; nothing shows an invented poor draft.

- [ ] **Step 2: Run the desk exercise**

Run: `cargo build --release -p gazette && target/release/gazette exercise --exercise gazette/exercises/desk --output <scratch>/desk-exercise` (the bound harness must be installed; use `CARGO_TARGET_DIR` under `/tmp` if the worktree disk refuses). Read `front-page.md` as a stranger: which entry leads, whether the headline announces what happened, and whether any sentence borrows a tic from the examples. Fix the skill, not the page.

- [ ] **Step 3: Run the full checks**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass.

- [ ] **Step 4: Commit any fixes**

```bash
git add gazette/skills
git commit -m "Read the founding set in one sitting and tighten what the read found"
```

### Task 9: The judging day

**Files:**
- Create (outside the repository): `/var/lib/orca/.local/state/gazette-trials/20261015-2/`

**Interfaces:**
- Consumes: the branch after Task 8; the client capture at `/var/lib/orca/.local/state/gazette-trials/20261015-1/client-capture`; the earlier edition in `/var/lib/orca/.local/state/gazette-trials/20261015-1/newsroom`.
- Produces: the published page, the reader's editor's memo and a comparison note, in the trial directory.

- [ ] **Step 1: Prepare the trial directory**

Build the binary from the branch head into `20261015-2/bin/gazette` and record the commit in `20261015-2/source-commit`. Copy `20261015-1/gazette.toml` with `[newsroom] path` pointing at `20261015-2/newsroom`. Copy `20261015-1/run-day.sh` with `T` pointing at `20261015-2`. Leave `20261015-1` untouched.

- [ ] **Step 2: Ask the publisher for the go-ahead to reset the site**

The reset clears the published site (`ssh weforge`, as the gazette user remove `current` and `releases` under `/var/www/gazette`, keeping `.ssh`). Wait for the go-ahead; do not reset without it.

- [ ] **Step 3: Run the day**

Run: `20261015-2/run-day.sh <today> ../20261015-1/client-capture` (the capture argument as `run-day.sh` expects it, so the day replays the client capture under today's date).
Expected: `day-<today>.exit` reads `exit 0` and the edition is live at gazette.weforge.build.

- [ ] **Step 4: Read the page beside the earlier edition**

Open the new front page and the edition of 2026-10-12 from `20261015-1/newsroom`. Answer the spec's four questions for each. Read the reader's editor's memo from the new newsroom. Write the comparison, with both pages' headlines and first sentences and the memo's verdict, to `20261015-2/comparison.md`.

- [ ] **Step 5: Decide**

The page improved or held: proceed to finishing the branch. The page got worse: name the example the memo or the read points at, return to the task that wrote it, and run the day again on a fresh newsroom after a reset with the publisher's go-ahead.

### Task 10: Finish the branch

- [ ] **Step 1: Use superpowers:finishing-a-development-branch**

The patch stacks on the newspaper-day patch (`55bb6f0`, head `c92d013`). Reshape before review; the working spec and plan are read as part of the patch.
