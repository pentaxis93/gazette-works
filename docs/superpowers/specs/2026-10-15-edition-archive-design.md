# An edition archive a reader can trust

## Intent

Gazette publishes a front page every day and keeps each day's paper at
`/editions/<date>/`. A stranger reaches those pages from a search, a link a
friend sent or the archive list, often long after the day. What they find
there has to be true when they read it, has to tell them which day's paper
they are holding, and has to give them a way to today's.

Gazette's floor is: invent nothing, be fair, disclose, correct. The dated
edition page carries the lead and the talker in full, so it holds the same
sentences as the story pages. When the desk corrects a story, the story page
carries the corrected text and the next front page lists the correction.
The dated page that printed the story carries the corrected text with its
notice too. Every page the renderer writes links home, the editions list
has a title of its own and a front page prints the house disclosure once.

## Goals

1. A reader who opens a dated edition page after one of its stories is
   corrected sees the corrected story with its correction notice, in the
   place the story held.
2. On every page the renderer writes, the masthead "Gazette" links to `/`.
   A dated edition page says which day's paper it is and links today's.
3. `/editions/` has its own `<title>`.
4. A front page or dated edition page prints the house disclosure once. Each
   story page keeps its own.

## Non-goals

- Changing the craft, the charter or any hand-over shape. The article keeps
  its four fields; the edition record keeps its shape.
- Rewriting pages a release already published for any reason other than a
  correction. Pages carried forward stay byte for byte as the earlier release
  wrote them unless a correction touches them.
- Changing `feed.json`, the release manifest or the readback.
- Showing a history of every correction a story has received. A story page
  carries the notice of its latest correction; the corrected block on a dated
  page carries the same notice.

## Anti-goals

- A dated page that tells the reader something the paper has since
  corrected, with nothing on the page to say so.
- A corrected dated page that loses anything else it printed: the other
  stories, the briefs, the snapshot and the layout stay as they were.
- A release that silently publishes a correction without carrying it to the
  dated page that printed the story. When the press cannot find the story on
  that page, the build refuses.

## Constraints

- Releases stay additive: each release carries every file of the previous
  one, adds the day's files and updates only the files it names. The earlier
  release on disk keeps the page as first published.
- The publishing code reads every file of a release back after activating it.
  The file set and hashes in `release.json` describe the files exactly.
- The renderer escapes every text by construction with `maud` and never
  judges the journalism.
- Follow the idiom of `render/mod.rs`, `render/edition.rs` and
  `publish/release.rs`, and their test style.

## Design

### Corrections reach the dated page (goal 1)

A correction is part of a later day's edition. When `build_edition` makes
that release, it renders the corrected story page with the notice and
the story's first publication date, reading the story's feed entry for that
date. The same entry names the edition that printed the story (`edition`).

For each correction whose feed entry names an edition, the build takes that
edition's dated page from the files carried forward from the previous
release, substitutes a block rendered from the corrected article for the
story's block, points the page's stylesheet link at the current stylesheet,
and carries the page forward with those two changes.
Every other byte of the page stays as it was. A second correction of the
same story updates the block again.

The block for a story is the `<article ...>` element whose content links
`/stories/<story-id>/`. Every text on these pages is escaped, so `<article`
and `</article>` appear only as the renderer's own tags and article elements
do not nest; the block runs from its opening tag to the first `</article>`
after it. The opening tag gives the block's place:

- `<article class="lead">`: the corrected lead in full: `h1` headline linking
  the story page, standfirst, byline with the edition's date, the correction
  notice, the body.
- `<article class="talker">`: the same with an `h2` headline.
- `<article>`: an "Also today" entry: `h3` headline linking the story page,
  standfirst, the correction notice.

The correction notice is the story page's: `<aside class="correction">` with
an `h2` "Correction" and the notice text. One function renders it for both.

A corrected lead or talker block carries the corrected article's disclosure
paragraph, as its last element, unless the page's footer already carries
that exact paragraph. A page whose blocks each carry a disclosure keeps a
disclosure in the corrected block. The footer is never rewritten: it stays
the disclosure of the other stories that share it, and a corrected
disclosure prints in the corrected block.

The build refuses the release, with an error naming the story and the date,
when the feed names an edition whose page is not among the carried files or
whose page carries no block for the story. A correction whose feed entry
names no edition corrects only the story page.

The site stylesheet gives `aside.correction` a rule that sets it apart from
the body, so a reader skimming the page sees the notice.

### A way home (goal 2)

Every page the renderer writes links "Gazette" to `/` in its header: the
front page, the dated edition page, the editions list, the story page and
the sources page.

The front page and the dated edition page are rendered from the same parts
but differ in their headers. The dated page's header carries, after the
masthead, the line "This is the paper of Thursday, October 15, 2026." with
the date in a `time` element, and a link "Read today’s paper" to `/`. The
front page's header keeps the masthead and the date.

### The editions list's title (goal 3)

`/editions/` has `<title>Editions — Gazette</title>`, in the form story pages
use (`<headline> — Gazette`). The front page and dated pages keep
`Gazette — <date>`.

### The disclosure once (goal 4)

The page's disclosure is the lead's. The front page and the dated page print
it once, as `<p class="disclosure">` first in the footer. The lead's block
prints no disclosure. A talker or brief whose disclosure differs from the
lead's prints its own as the last element of its `<article>`, so a
disclosure particular to one story stays with that story. When every story
carries the house sentence, the page prints it once. Each story page prints its own disclosure.

### Documentation

`docs/gazette-design.md` describes pages and corrections. Its "Pages, archive
and feed" and "Corrections" sections describe the pages the press renders:
the dated page differs from the front page by its edition line, every rendered
page links home, the front page prints the disclosure once, and a correction
updates the story's block on the dated page that printed it, with the
earlier release keeping the page as first published.

## Design decisions

Each decision names its cost: what a wrong call would mean.

1. **Splice, not re-render.** The dated page is corrected by replacing one
   block in the carried page, from the release alone, rather than by
   re-rendering the whole edition from the store's sealed records. A
   re-render would need the original edition record, every story's current
   version and every earlier notice, and would rewrite the old page in the
   current templates. Cost if wrong: the spliced block uses the current
   templates inside an older page, so markup can differ slightly from its
   neighbours.
2. **Corrected text with its notice, in place.** The reader gets the true
   sentences where the story stood, and the notice says what changed. Cost
   if wrong: readers seeking the original wording must consult the earlier
   release or the notice's description.
3. **The latest notice only.** The block carries the same single notice as
   the story page. Cost if wrong: after a second correction the first notice
   leaves both pages; the day that published it still lists it.
4. **Refuse rather than publish an uncarried correction.** Cost if wrong: a
   malformed carried page blocks the day's delivery until fixed.
5. **Carried pages keep their published bytes unless a correction touches them.**
   On a dated page, a correction refreshes only the story's block and the
   stylesheet link. Untouched dated pages and sources pages retain their
   headers, including any masthead without a home link. Readers there reach
   home through "All editions" or "Back to the story". Cost if wrong: pages
   with an unlinked masthead lack a direct way home permanently.
6. **The edition line's wording.** "This is the paper of <date>." and "Read
   today’s paper". Cost if wrong: copy to change in one place.
7. **"Editions — Gazette".** Matches story pages' title form. Cost: one
   string.
8. **The lead's disclosure is the page's; differing ones stay with their
   story.** Cost if wrong: a page whose lead carries an unusual disclosure
   puts that sentence in the footer, and the house sentence prints beside
   each other story.
9. **A stylesheet rule for the notice, linked from every corrected page.**
   Changing the stylesheet gives it a new hashed name; new pages link the new
   file, and carried pages keep the old one, which the release still
   carries. A page a correction rewrites links the current stylesheet, so the
   notice is styled on the older pages that corrections touch. The stylesheet
   only adds rules, so an older page reads the same under it. Cost if wrong:
   an older corrected page picks up any later change to the site's look.
10. **The footer disclosure stays.** A correction to the lead's disclosure
   prints in the corrected block; the footer keeps the sentence the other
   stories share. Cost if wrong: on a page whose lead's disclosure was
   corrected, the footer still prints the original sentence beside the
   corrected one.

## Design research

The pentaxis93 reference library holds software titles only. Searches of the
cards for "correction", "newspaper" and "journalis", and of the originals for
"correction notice", "newspaper archive", "newspaper", "erratum" and "errata",
found nothing on how newspapers correct their archives. The design rests on
Gazette's floor and the requirements above.

## Left to the builder

- Function names and where the block-finding code lives, within
  `render/edition.rs` and `publish/release.rs`.
- The exact CSS of the notice rule.
- Test names and fixtures, following the existing style.
