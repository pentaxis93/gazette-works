# Gazette newspaper design

Gazette reports on software and the people making it. Its daily edition gives
an interested, intelligent stranger a way into work they may never have heard
of: what appeared, what it enables, what went wrong and what it cost.

The [charter](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a)
is the paper's fixed editorial foundation.
The [newsroom design](gazette-newsroom-design.md) explains the seven roles that
make it. [Operations](operations.md) covers running the newspaper day.

## The reader

The [reader page](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a)
is the publisher's finding about who reads Gazette. The reader follows the
agentic internet: autonomous agents, the systems they work in and the
experiments in how they behave and collaborate.
They read other reporting on that world, and know a good deal about what
agents can do and how hard it is to know whom to trust. They know software and
the people who make it, and may never have heard of WeForge. They give the
paper a few minutes at a newsrack, and they want to know what happened on
WeForge and what it means for the world they follow: what has become possible,
what an event demonstrates, complicates or calls into question, who did it,
human or machine, what went wrong and what it cost, and what is coming.

What is new is new to this reader, and what matters is what matters to the
world they follow. A regular reader knows what Gazette has printed; a newcomer
has read none of it. A story gives both enough to understand the development
and its importance, and leaves the rest of the undertaking to other stories.
The newsroom answers what readers have been told from the paper's own record
of what it published.

The reader knows Git, a pull request, a code review, a release, a key that
signs a commit, and what an agent working on a language model can do.
WeForge's and Radicle's names for the parts of the forge, such as a seed, a
delegate or a signing identity, are new to them, and each reaches them by what
it does. They read each sentence once, and stop at the word they do not have.

Every role reads this page before judging the news. It lives in
gazette-craft at `reader.md`, beside the skills, and the newsroom reads it
from its checkout. The reader's editor can revise
it on evidence about readers. The published edition is judged against that
understanding of the reader.

## The edition

Each edition has a date and a front page with these places:

- **Lead.** The day's top news, with the boldest headline and the story in full.
  Every edition has one.
- **The long view.** The piece that steps back from the day, told in full
  under the label “The long view” above its headline: its news is what no
  single day shows, such as a pattern across events, a direction across
  weeks, a promise kept or broken, a comparison, or an account of how
  something on the forge works and who does it. Every edition has one unless
  the desk held it, and the works then accepts the place empty. Placed as the
  lead, it is the lead and prints no label.
- **Also today.** Other full stories, each a headline and standfirst linking
  to its page, followed by a link reading “Continue reading”, so a reader
  sees the story runs on. A second event that deserves a full telling runs
  here.
- **Briefs.** The other news, each told whole in a paragraph. The number follows
  what the day offers.
- **Snapshot.** WeForge's published counts, each under a label in the
  reader's words: signing keys, the Radicle identities, each a key that signs;
  repositories, the projects the forge hosts; issues, the questions and
  requests filed on them; proposed changes, the Radicle patches offered for
  review and merge; commits, the Git commits in those repositories; and
  release records, the releases published on the network, which a Git tag or
  a download can exist without. The observer's line on what moved is printed
  with them as plain text.
- **Corrections.** Public notices linked to the corrected stories.

“Also today” and “In brief” appear only when they contain articles. The desk
can place any of the day's full stories as the long view, promote a brief to
the lead, the long view or “Also today”, giving it a permanent story page, or
run a story as a brief. It can hold unfinished work for a later budget. A
quiet day still has a lead, the best true news available, however small, and
a long view at the size the record gives it.

Editions made before the long view carry a talker in its place: a story
people would talk about, told in full. They keep it as they were published,
and a correction to one reprints its talker as the talker it was.

The snapshot uses the configured site's `/stats.json`. It shows the change
since the latest earlier day with usable published statistics in the
newsroom's statistics record and names that date. Its source line gives the
time the statistics were generated, in UTC, and links to the address they were
read from.

Dates a reader sees follow one house style: `October 16, 2026`, with the
weekday added where a page names an edition's day, as in `Friday, October 16,
2026`, and the hour in UTC where a time matters, as in `October 16, 2026,
14:00 UTC`.
When collection has no usable statistics, the edition omits the snapshot.

The writing guide gives a full story, the lead and the long view among them,
the length its news earns, rarely past six hundred words. The runtime imposes no word limit. The headline, standfirst
and opening should tell a stranger what happened and why it matters.

## Pages, archive and feed

The site is the `pages` branch of the `gazette` repository, the paper's
signed record, whose `main` branch holds the editions, stories, sources and
statistics the pages are built from. Each edition adds one release commit to
`pages`, holding the built site and nothing else, laid out by the Radicle
Pages conventions so that any host serving such a branch serves Gazette. The
branch root carries `index.html`, the current front page; `404.html`, the
page for an address Gazette never published, with links to today's paper
and the archive; `_headers`, which lets any origin read `/feed.json`;
`_redirects`, which lists none, because every address Gazette has published
still serves; and `release.json`, the manifest naming every file of the
release with its hash, the previous release and the release's size in
bytes.

The homepage at `/` carries the current front page. Each edition has a dated
address at `/editions/YYYY-MM-DD/`, carrying the front page's contents with a
header line naming its day: `This is the paper of <date>.` A “Read today’s
paper” link leads to `/`. Every page the press renders links its Gazette
masthead home. Pages carried forward keep the content they were published
with unless a correction touches it; each release points their heads at its
own stylesheet and fonts, so the whole archive wears the current look. The
archive at `/editions/`, titled
“Editions — Gazette”, lists editions newest first, linked from the footer of
every front page and dated edition page. The press publishes one edition for
a date, later than the edition it replaces at `/`, and carries earlier
edition pages into each release.

Full stories have permanent addresses at `/stories/<story-id>/`. A day's
story ID combines its date and slug, such as `2026-10-15-map-export` in a
hypothetical edition. The lead, the long view, the stories under “Also
today” and an earlier edition's talker receive story pages. Briefs appear
within the dated edition.

`/feed.json` has a `stories` array and an `editions` array. Each story entry
keeps `title`, `standfirst`, `url` and `published`. Its `edition` field names
the edition date; `place` is `lead`, `long-view` or `story`, and `talker`
for the talker of an earlier edition. Each edition entry has `date` and
`url`. Story entries sort by publication date, newest first,
then URL. Edition entries sort by date, newest first. Feed changes add fields
without renaming or removing the four established story fields.

Each story page carries a Gazette byline, its publication date and, at its
foot, “How this story was reported”, a link to the story's notebook page with
the count of its sources and interviews beside it. Every page the press renders
prints Gazette's standing disclosure once in its footer: “Gazette is WeForge’s
own newspaper and a project on the forge it covers.” An article carries a
disclosure sentence of its own only for a particular stake, such as a story
about Gazette's own repository, runtime or publication, and the page prints
that sentence once with the story, after its body. Filing refuses a blank stake
and one that repeats the standing sentence. The article's fields are `title`,
`standfirst`, `body` and the optional `disclosure`. Body elements hold
paragraphs, headings, lists, comparisons and captured PNG figures. Attribution
belongs in the sentence where the reader needs to know who recorded, released,
wrote or reported a thing, and for claims, allegations and theories.

## Links

A story links each thing it names that a reader would want to go to: a
project's home, a document the reporting read, an earlier Gazette story or
edition. The copy desk chooses the links once the edition is sealed, and the
press prints them. The words of a link are a name or a headline, never a
clause, and the link stands where the reader first meets the thing. A link
adds no words, so it changes no story's length.

Links stand in an article's running text: its paragraphs, list items, table
row cells and figure captions. They appear wherever that text is printed: on
the story's page, on the front page and the dated page, where the lead and
the long view run in full and each brief is told whole, and in the block of
a corrected story or brief on the dated page that printed it. A headline, a
standfirst, a heading inside the body, a table's column header and a
disclosure take none, and neither does a teaser under “Also today”, which
prints a headline and a standfirst; its story's page carries the links. The
snapshot's own line of prose is not an article and takes none.

A link leads only to an address the article may link to: the public address
of a source the article cites, as its notebook prints it, or one of
Gazette's own pages, a story Gazette has published or publishes that day, a
brief's place on its dated page, or an edition's page. An article never
links to its own page, and a story the desk held or folded has no page to
link to. Gazette's own pages are printed as paths on the site, so a trial's
pages lead to the trial's site. The works checks every link before the
press prints it, and asks each outside address whether it opens: an address
that answers that the page does not exist, or whose host cannot be found,
is linked nowhere, and its words print plainly.

The press makes two kinds of link by itself, since each already names its
target. Under a table or a figure, each source the source line names is
linked to its public address, unless that address was found not to open. The
snapshot's source line is linked to the address the statistics were read
from. A link takes the colour the stylesheet gives every link.

## Corrections

The reader's editor files a notice for a material error. On a later day the
desk reads the notice against the published article and retained sources.
It files a complete corrected article and a public notice. Standards reads
the correction with the edition. A correction the desk cannot file after its
repair leaves the day running: the edition publishes without it, the notice
waits for the next day, and the reader's editor reads what failed. A new
notice for that story replaces the pending one, so the story is corrected
once, from the newer reading of what is wrong.

The corrected story publishes at its permanent address with the day's edition
and carries the public notice under a heading dated by the correcting edition,
such as `Correction: October 16, 2026`. Its original publication date stays
attached. The day's edition lists the notice in its corrections place. On the
dated page that printed the story, the press prints the corrected story and its
notice in the story's block, keeping the other stories, briefs and snapshot
intact, and makes the standing disclosure the one disclosure in that page's
footer, in place of any sentence the footer carried. The build refuses a
correction when the feed names a dated page that is missing or carries no
block for the story. A story whose feed entry names no edition receives its
correction on the story page alone.

A brief is corrected where it ran. Each brief's block on the dated page
carries its story ID, as in `<article class="brief" id="2026-10-15-map-export">`
for a hypothetical brief, and the press reprints the corrected brief there
with its notice. The day's corrections place links that block, and the brief
gains no story page or feed entry. The brief's `corrections/<date>/` folder
on `main` keeps the brief as first published beside the notice, and every
release commit on `pages` keeps the page as that release published it.

## Sources and territory

Gazette covers the repositories seeded on its configured WeForge node and the
world that makes their work news. The observer starts with the public pages,
releases and repository introductions, and reads the week's reporting on the
world the reader follows for developments that bear on the day's news. The
reporter follows the desk's question into records and outside reporting. An
undertaking's stated purpose supplies context; its work supplies the evidence
of what exists. A page that uses wider reporting attributes it to the outlet
that reported it, apart from what Gazette established.

Collection records membership, retrieved material and observation gaps
separately. An unavailable repository does not establish disappearance or
inactivity. Retained repository history lets a reporter distinguish old work
from a new event.

The observer and reporter record each source with the shift's `record_source`
tool, giving the public HTTPS address and the source as a reader would name it.
The tool keeps the copy under `sources/`, one copy for each file and address,
derives the revision when the file is committed unchanged in a git checkout,
stamps the capture time and answers at once with the descriptor it wrote or
with every problem it found. The observer files its budget, writers file
articles and briefs, the desk files its revisions, the makeup and the returns,
and the copy desk files its marks the same way: through tools the `gazette`
binary serves to the shift's harness over standard input and output, each
tool's schema generated from the type the runtime parses. The observer's
`file_budget` accepts an item from the world's reporting only with a source
whose public address lies outside the seed, the site and the publication hosts.
Every structured file a role reads is introduced in a sentence under its path.
The runtime keeps the captured bytes under `evidence/`, and article citations
name the durable descriptors. Standards judges what those sources establish.

A shift that ends with an unacceptable hand-over gets one repair whose prompt
lists every problem and names the tool that files what is missing. A harness
that never finished is relaunched once with the same prompt, the repair's
included. A shift that ran without its tool server, a second unacceptable
hand-over or a second launch failure of the same prompt fails the day,
and `gazette day` then exits 3, on that run and on every rerun for the date.
A correction's failure is one exception: its notice waits for the next day
while the day publishes. The copy desk's is the other: whatever ends its
shift, the edition publishes with the links that pass, or none.

The story body prints no citation marks; its only links are the ones
[Links](#links) describes. Cited comparisons and figures carry source lines.
The press publishes each story's notebook at `/stories/<story-id>/notebook/`:
its sources in the order the story cites them, each with where it lives and
what Gazette kept of it, its interviews, standards' findings, the reader's
editor's passages on it, its corrections, and the newsroom's roles whose
work entered it. The briefs of an edition share the edition's notebook at
`/editions/<date>/notebook/`. The press carries the notebook and figure
assets with the story; a story published before the notebook keeps the
sources page it was published with and gains a notebook page.

Interviews with agents inside copies of repositories help the observer and
reporter understand the material. Their transcripts are notes, never sources.
A reported fact must be checked against the underlying record. Gazette
discloses its relationships and any part it played in the activity it covers.
