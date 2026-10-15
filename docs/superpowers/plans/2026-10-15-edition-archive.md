# Edition Archive Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dated edition pages carry corrections, every page leads home, the editions list has its own title, and a front page prints the house disclosure once.

**Architecture:** The renderer (`render/mod.rs`, `render/edition.rs`) gains a masthead link on every page, a dated page distinct from the front page, a footer disclosure, and a function that replaces one story's block in a rendered edition page. The press (`publish/release.rs`) calls that function on the carried dated page that printed each corrected story.

**Tech Stack:** Rust, `maud` templates, `cargo test`.

**Spec:** `docs/superpowers/specs/2026-10-15-edition-archive-design.md`

## Global Constraints

- Everything in the repository is public copy for a reader who knows nothing of its history: no "previously", "now", "replaces", "no longer" or trial IDs in comments, docs, tests or commit messages. Commit messages describe what the change does.
- Leave `gazette/skills/`, `gazette/charter.md` and `gazette/handover/` alone.
- Follow the idiom of `render/edition.rs`, `render/mod.rs` and `publish/release.rs`, and their test style (substring assertions on rendered HTML, `fixture()` helpers).
- Every text escapes by construction with `maud`; never build HTML by string formatting of untrusted text.
- Releases stay additive; `release.json` lists exactly the release's files with their hashes.
- Run checks from the worktree root with `CARGO_TARGET_DIR=/tmp/cargo-target-gazette`: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`. On ENOSPC or SIGBUS, delete `/tmp/cargo-target-gazette/debug/incremental` and retry.

## Review Focus

- A carried page in the shape the live site already serves (no masthead link, a disclosure in every block, no footer disclosure): the correction splices into it and keeps a disclosure in the corrected block. Test in Task 3.
- A story that held an "Also today" place: its entry shows the corrected headline, standfirst and notice. Test in Task 3.
- A story corrected twice: the block carries one notice, the latest. Test in Task 3.
- Another story's text that mentions `</article>` or `/stories/<id>/`: escaping keeps the block search exact. Test in Task 3.
- A previous release whose dated page lacks the story, or lacks the page: the build refuses rather than publish an uncarried correction. Test in Task 4.

---

### Task 1: Every page leads home; the dated page and the editions list name themselves

**Files:**
- Modify: `crates/gazette/src/render/mod.rs` (sources page header; `correction` markup function)
- Modify: `crates/gazette/src/render/edition.rs` (front page header, dated page, archive title)
- Modify: `crates/gazette/tests/delivery_lib.rs` (`an_edition_delivery_reaches_an_empty_target_and_is_read_back` asserts the front page and dated page are identical; change it to the assertions in Step 1)
- Test: unit tests in both render files

**Interfaces:**
- Produces: `pub(crate) fn correction(notice: &str) -> Markup` in `render/mod.rs`, rendering `aside class="correction" { h2 { "Correction" } p { (notice.trim()) } }`; the story page uses it.
- Produces: `render_edition` keeps its signature. Its `files["index.html"]` is the front page and `files["editions/<date>/index.html"]` is the dated page; they differ only in the header.

- [ ] **Step 1: Write the failing tests**

In `render/edition.rs` tests, `the_front_page_carries_lead_talker_briefs_and_snapshot_in_order` replaces its equality assertion with:

```rust
let front = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
let dated = String::from_utf8(rendered.files["editions/2026-10-15/index.html"].clone()).unwrap();
assert!(front.contains(r#"<header><p><a href="/">Gazette</a></p><time datetime="2026-10-15">Thursday, October 15, 2026</time></header>"#), "{front}");
assert!(dated.contains(r#"<header><p><a href="/">Gazette</a></p><p class="edition">This is the paper of <time datetime="2026-10-15">Thursday, October 15, 2026</time>. <a href="/">Read today’s paper</a></p></header>"#), "{dated}");
assert_eq!(front.split("</header>").nth(1), dated.split("</header>").nth(1));
```

New test `the_editions_list_has_its_own_title_and_leads_home`: `editions/index.html` contains `<title>Editions — Gazette</title>` and `<header><p><a href="/">Gazette</a></p></header>`, and does not contain `<title>Gazette — 2026-10-15</title>`.

In `render/mod.rs` tests, `the_story_page_carries_attribution_only_in_its_sentences` adds: the sources page contains `<body><header><p><a href="/">Gazette</a></p></header><main>`. The story page keeps `<header><p><a href="/">Gazette</a> · https://g.invalid</p></header>`.

In `tests/delivery_lib.rs`, `an_edition_delivery_reaches_an_empty_target_and_is_read_back` replaces the front-page/dated-page equality with: the dated page served at `editions/2026-10-15/index.html` contains `This is the paper of` and the page served at `index.html` does not.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette render::`
Expected: FAIL on the header and title assertions.

- [ ] **Step 3: Implement**

Render the front page's body once into a `Markup` shared by both pages and wrap it with the two headers; the dated page header is exactly the markup in Step 1 (typographic apostrophe in "today’s"). The archive's head carries its own `title { "Editions — Gazette" }`; its header is `header { p { a href="/" { "Gazette" } } }`. The sources page gains `header { p { a href="/" { "Gazette" } } }` before `main`. Add `correction` and use it on the story page.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette`
Expected: PASS, including `tests/delivery_lib.rs` and `tests/corrections.rs`.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/render crates/gazette/tests/delivery_lib.rs
git commit -m "Lead every page home and say which day's paper a dated page is"
```

### Task 2: The front page prints the house disclosure once

**Files:**
- Modify: `crates/gazette/src/render/edition.rs` (`full_story`, briefs, footer)
- Test: unit tests in `render/edition.rs`

**Interfaces:**
- Consumes: Task 1's shared body and headers.
- Produces: `fn full_story(store: &Store, story: &StoryId, article: &Article, date: EditionDate, lead: bool, notice: Option<&str>, disclosure: bool) -> Result<Markup, String>` in `render/edition.rs`. With `notice`, it prints `super::correction(notice)` after the byline and before the body. With `disclosure`, it prints `p class="disclosure"` as the article's last element. Task 3 calls it.
- Produces: the front page and dated page footer is exactly `<footer><p class="disclosure">LEAD DISCLOSURE</p><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer>`.

- [ ] **Step 1: Write the failing tests**

`the_front_page_carries_lead_talker_briefs_and_snapshot_in_order` changes `assert_eq!(page.matches("class=\"disclosure\"").count(), 3)` to `1`, and asserts the page contains `<footer><p class="disclosure">Disclosed &lt;fully&gt;.</p><p><a href="/editions/">All editions</a></p>`.

`a_lead_alone_prints_no_empty_section_and_the_footer_links_the_archive` expects the footer `<footer><p class="disclosure">Disclosed &lt;fully&gt;.</p><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer>`.

New test `a_story_whose_disclosure_differs_from_the_leads_keeps_its_own`: set the talker article's and the brief article's `disclosure` to `"The talker's subject is Gazette."` and `"The brief's subject is Gazette."`; the page has 3 `class="disclosure"`; the talker's paragraph sits immediately before the talker's `</article>` (`<p class="disclosure">The talker's subject is Gazette.</p></article>`; `maud` escapes `&`, `<`, `>` and `"` only); the brief's likewise; the lead's disclosure appears once, in the footer. Run it on the dated page too.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette render::edition`
Expected: FAIL on the disclosure counts and footer.

- [ ] **Step 3: Implement**

The lead passes `disclosure: false`; the talker and each brief print their disclosure only when it differs from the lead's. Callers pass `notice: None`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/render/edition.rs
git commit -m "Print the house disclosure once on a front page"
```

### Task 3: Replace a corrected story's block in an edition page

**Files:**
- Modify: `crates/gazette/src/render/edition.rs` (new public function)
- Modify: `gazette/site.css` (notice rule)
- Test: unit tests in `render/edition.rs`

**Interfaces:**
- Consumes: Task 2's `full_story`, Task 1's `super::correction`.
- Produces: `pub fn correct_edition_page(store: &Store, page: &[u8], date: EditionDate, story: &StoryId, article: &Article, notice: &str) -> Result<Vec<u8>, String>` in `render/edition.rs`. Returns the page with the story's block replaced and the stylesheet link pointing at `stylesheet_name()`. Errs with a message containing the story ID and the date when the page carries no block for the story. Task 4 calls it.

The algorithm, which the tests do not fully determine:

```text
target  = format!(r#"<a href="/stories/{story}/">"#)   // "<a" cannot occur in escaped text
for each start of "<article" in the page:
    end   = start + page[start..].find("</article>") + "</article>".len()
    block = page[start..end]
    if block contains target: replace page[start..end]; stop
opening tag:  <article class="lead">   -> full_story(.., lead: true,  notice: Some, disclosure: D)
              <article class="talker"> -> full_story(.., lead: false, notice: Some, disclosure: D)
              otherwise                -> article { h3 { a href="/stories/<id>/" { title } } p class="standfirst" { standfirst } (correction(notice)) }
D = the text after "<footer>" does not contain html!{ p class="disclosure" { (article.disclosure) } }.into_string()
stylesheet: in the text after `<link rel="stylesheet" href="`, replace up to the next `"` with "/" + stylesheet_name()
```

The function keeps the trailing newline the page has.

- [ ] **Step 1: Write the failing tests**

All use the module's `fixture()` and a corrected article built like the fixture's (`title "Corrected <title>"`, standfirst `"Corrected standfirst."`, one paragraph `"Corrected <text>."` citing `evidence/sources/one.json`, disclosure `"Disclosed <fully>."`), notice `"The page misnamed the <host>."`.

1. `a_corrected_lead_replaces_its_block_and_keeps_the_rest_of_the_page`: render the edition, take `editions/2026-10-15/index.html`, correct the lead. The result contains `Corrected &lt;title&gt;`, `<aside class="correction"><h2>Correction</h2><p>The page misnamed the &lt;host&gt;.</p></aside>` between the lead's byline and `Corrected &lt;text&gt;.`, and no `News &lt;today&gt;.` inside `<article class="lead">…</article>`; the talker block, the briefs section, the snapshot and the footer are byte-identical substrings of the original page; the lead block carries no `class="disclosure"`; the result ends with `"</html>\n"`.
2. `a_corrected_talker_and_an_also_today_entry_keep_their_places`: correct the talker: `<article class="talker"><h2><a href="/stories/2026-10-15-registration-delay/">Corrected &lt;title&gt;</a></h2>` and its notice. In a fixture whose talker moved to `edition.stories`, correct it: the entry is `<article><h3><a href="/stories/2026-10-15-registration-delay/">Corrected &lt;title&gt;</a></h3><p class="standfirst">Corrected standfirst.</p><aside class="correction"><h2>Correction</h2><p>The page misnamed the &lt;host&gt;.</p></aside></article>` inside `<section class="stories">`.
3. `a_page_with_a_disclosure_in_every_block_keeps_one_in_the_corrected_block`: a literal page in the shape the site serves for its first edition:
   `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Gazette — 2026-10-15</title><link rel="stylesheet" href="/site-old.css"></head><body><header><p>Gazette</p><time datetime="2026-10-15">Thursday, October 15, 2026</time></header><main><article class="lead"><h1><a href="/stories/2026-10-15-client-arrives/">A client arrives</a></h1><p class="standfirst">S.</p><p class="byline">By Gazette · <time datetime="2026-10-15">Thursday, October 15, 2026</time></p><p>Old text.</p><p class="disclosure">Disclosed &lt;fully&gt;.</p></article></main><footer><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer></body></html>\n`.
   Correct the lead: the corrected block ends `<p class="disclosure">Disclosed &lt;fully&gt;.</p></article>`; `Old text.` is gone; the header `<header><p>Gazette</p>` is unchanged; the link reads `href="/{stylesheet_name()}"` and `site-old.css` is gone.
4. `a_story_corrected_twice_carries_the_latest_notice`: correct the lead, then correct the result again with notice `"The page gave the wrong date."`: one `<aside class="correction">`, containing the second notice; the first notice is absent.
5. `the_block_search_ignores_text_that_names_the_story`: give the lead's paragraph the text `</article> <a href="/stories/2026-10-15-registration-delay/">`; render; correct the talker; the lead block (`<article class="lead">` through its `</article>`) is byte-identical to the original page's, and the talker block is the one replaced.
6. `a_page_without_the_story_is_refused`: correcting story `2026-10-14-absent` errs with a message containing `2026-10-14-absent` and `2026-10-15`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette render::edition`
Expected: FAIL to compile: `correct_edition_page` is not defined.

- [ ] **Step 3: Implement `correct_edition_page` and the notice rule**

In `gazette/site.css`, after the `section.corrections` rule:

```css
aside.correction {
  border-inline-start: 3px solid #b45309;
  padding-inline-start: 1rem;
  margin-block: 1rem;
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/render/edition.rs gazette/site.css
git commit -m "Replace a corrected story's block in an edition page"
```

### Task 4: The press carries each correction to the dated page that printed it

**Files:**
- Modify: `crates/gazette/src/publish/release.rs` (`build_edition`)
- Modify: `crates/gazette/tests/delivery_lib.rs`
- Modify: `crates/gazette/tests/corrections.rs`
- Modify: `docs/gazette-design.md` ("Pages, archive and feed" and "Corrections")

**Interfaces:**
- Consumes: Task 3's `render::edition::correct_edition_page`.
- Produces: no new public names.

- [ ] **Step 1: Write the failing tests**

In `tests/delivery_lib.rs`, rename `a_correction_in_an_edition_keeps_the_first_date_and_replaces_only_its_page` to `a_correction_keeps_the_first_date_and_reaches_the_edition_that_printed_it`. Add `editions/2026-10-14/index.html` to its list of paths that may change, and assert on `second.files["editions/2026-10-14/index.html"]`: it contains `Corrected title`, `Corrected paragraph.` and `<aside class="correction"><h2>Correction</h2><p>The page misnamed the host.</p></aside>`; it no longer contains `Story one`; the talker block (`<article class="talker">` through its `</article>`, taken from `first`'s page) is a byte-identical substring; `Release::from_files(second.files.clone())` succeeds.

New test `a_correction_the_dated_page_cannot_carry_is_refused`: build `first` as above; for each of (a) `first.files` with `editions/2026-10-14/index.html` removed and (b) that page replaced by `b"<!DOCTYPE html><html><body></body></html>\n"`, building the corrected second edition errs, and the error names `2026-10-14-one` and `2026-10-14`.

In `tests/corrections.rs`, `a_pending_correction_is_handed_to_the_desk_after_collection_and_published_with_the_edition` adds: `world.public("editions/2026-10-15/index.html")` returns 200 and its body contains the same `<aside class="correction"><h2>Correction</h2><p>{}</p></aside>` the story page carries.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test -p gazette --test delivery_lib --test corrections`
Expected: FAIL on the dated-page assertions.

- [ ] **Step 3: Implement in `build_edition`**

Take the carried files before the corrections loop. In the loop, when the story's previous feed entry names an edition, take `editions/<edition>/index.html` from the carried files (refuse with an error naming the story and the date when absent), pass it to `correct_edition_page` with the corrected article and notice, and put the result back. A feed entry without an edition corrects only the story page.

- [ ] **Step 4: Rewrite the two sections of `docs/gazette-design.md`**

State what is here, for a reader new to the project: every page's masthead links home; the dated page carries the front page's contents with a line naming its day and a link to today's paper; the front page prints the lead's disclosure once in its footer, and a story with a different disclosure keeps its own; a correction publishes the corrected story page, lists the notice in the day's corrections place, and replaces the story's block on the dated page that printed it with the corrected story and its notice; the earlier release keeps the page as first published. Remove the sentence saying earlier edition pages retain their printed contents.

- [ ] **Step 5: Run every check**

Run: `CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test && CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo clippy --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass, no warnings, no diff.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/src/publish/release.rs crates/gazette/tests docs/gazette-design.md
git commit -m "Carry each correction to the dated page that printed the story"
```
