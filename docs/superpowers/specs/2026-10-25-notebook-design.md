# The notebook

Stage two of [The paper is a repository](2026-10-18-edition-repository-design.md).
That design says what the notebook is and what it shows; this one says how the
works and the craft produce it. Where the two differ, this one is current, and
the parent's text is revised to match in the same patch.

## Intent

Every story Gazette publishes ends with one line, "How this story was
reported", and one click opens the notebook: the sources as the reporter saw
them, each interview in full under a label that says who asked and what
answered, the standards box, the reader's editor's verdict and any correction.
Every line of that page is quoted from a file in the story's folder on
`gazette`'s `main`, so a reader who follows the repository link finds exactly
what the page showed, and a researcher who clones the paper can rebuild every
notebook from the records alone.

## Why

The record is the source of truth and the page is a view of it. Khononov's
account of event sourcing states the rule this design follows: the appended
records are the system's only strongly consistent store, every representation
is a projection derived from them, and a second copy of state kept beside the
records is where inconsistency begins. A notebook that quotes the findings file
cannot disagree with the findings file. A notebook assembled from a summary
written at press time can.

The same rule settles sources. A file at a commit in a Radicle repository has a
permanent home that anyone may seed, so Gazette points at it and keeps no copy.
An issue or a patch is a chain of operations, each a signed git commit in the
node's storage, so a specific operation can be pointed at too. A listing, a
directory, a page on the web, a figure the seed publishes: these are
observations at a minute with no home of their own, and Gazette's dated capture
is the record.

## Goals

1. Every story and brief published from this stage on has a notebook page
   built from the record on `main` at one commit, its own folder and its
   edition's, and from nothing else, and the same page results whether it is
   built at delivery, after a memo or correction, or from a clone.
2. Every source cited is a pointer when the thing has a permanent home and a
   capture when it does not, and the notebook shows which.
3. Every interview enters the record under a label naming the date, the asking
   role, the repository and revision answered for, the model, the harness and
   the number of questions.
4. Standards' findings enter the record one file per story and brief, opening
   with the box.
5. The reader's editor's memo commit writes each singled-out story's passage
   into its notebook record, whichever edition it belongs to, and re-renders
   the notebooks of those stories and of the edition the memo reads.
6. Every story already in the record gets a notebook beside it, built from the
   records it has, with each slot the records cannot fill reading "published
   before the notebook", and its page's footer leads there.
7. Gazette reports the notebook as news when it lands.

## Non-goals

- Changing how a story is reported or written. The craft changes are filing
  shapes, where standards puts its findings and how the reader's editor names
  the stories the memo singles out. Editing gains one read, the closing check,
  which reads only what the desk changed after the last check, and one rule:
  a material finding reaches the page only as a repair that read found.
- Rewriting any record already on `main`. Sources already held as copies stay
  copies; their notebooks say "copy held".
- The craft revision in the Newsroom line. The craft has no public home until
  stage three; until then the line names the works revision, the models, the
  harnesses and the signing key.
- Serving the site from anywhere but the `pages` branch, or changing how a
  release is delivered.

## Anti-goals

- A notebook page that shows anything the record does not hold, or a folder
  that holds a record neither the story page nor the notebook shows or links.
- A box line, a label or a pull quote stored in two files.
- A quotation from an interview in a story.
- A notebook that reads as prose about the reporting. Records are quoted;
  nothing is written for the page.
- A reader following a pointer and finding a different file than the reporter
  saw.

## Constraints

- `main` moves by three kinds of commit and no other: an edition, a reader's
  editor memo, a correction. The notebook adds no fourth kind. The backfill of
  pre-notebook stories is a `pages` change, derived from records already on
  `main`.
- A carried page keeps its text as first published. Its look links and its
  navigation to the paper's own pages may change with a release; its text
  changes only by a named correction. The footer line that leads from a story
  to its notebook is navigation.
- A `pages` commit is a function of the `main` commit it publishes, the works
  revision and the previous `pages` commit, and the works rebuilds it from
  those three before it pushes.
- The export is an allow-list. A new kind of working file stays private until
  this design names it.
- Repository text is public copy, written for a stranger.
- The roles run through `claude -p` and `codex exec`; the works hands them
  skill paths and tool servers, and reads what they file.

## Approaches

Three ways to build the stage were weighed.

**Records in the folder, page as projection.** Every section of the notebook
quotes a file in the story's folder on `main`. Standards files one findings
file per story and brief, opening with the box. The reader's editor's
hand-over names the stories the memo singles out, with the passage. The
source tool derives repository, commit and path when it records a file, and
records an issue or patch by its ids. The one new record, `notebook.json`,
holds what has no other home: the model and harness behind each role, the
works revision, the signing key, and the memo's passage once the memo lands.
The renderer reads the folder at the record commit and nothing from the
newsroom, so the memo's re-render, the backfill and a fresh clone produce the
same page. Its cost is a craft change in two shifts and a renderer that reads
a commit's tree rather than the newsroom's store. **Taken.**

**One assembled notebook record.** The export writes a complete
`notebook.json` at press time: box lines copied from the findings, interview
labels, counts, manifest. The renderer reads only that file. Simpler renderer,
but the box then lives in two files, the page can disagree with the findings,
and folder and page stop being two views of one set of files. Not taken.

**Render from the working space**, as the story page is rendered from the
newsroom's store. Cheapest to write. The memo's re-render and the backfill
have no working space to read, and the page would show what the repository
need not hold. Not taken.

## Design

### Pointers and captures

A source record is one of two kinds, and the record says which.

**A pointer** names a thing with a permanent, content-addressed home. Gazette
keeps no copy of it.

- *A file at a commit*: repository ID, commit, path. The public address is the
  explorer's page for that file at that commit, and the seed's API serves the
  same bytes by commit and path.
- *A patch revision*: repository ID, patch ID, revision ID. A revision is an
  operation on the patch, and every operation is a signed git commit in the
  storage of any node that seeds the repository; `rad cob log` lists the
  operations up to a named one. The public address is the explorer's page for
  that revision of the patch.
- *An issue as of an operation*: repository ID, issue ID, and the ID of the
  last operation the reporter saw, a comment or an edit. The public address is
  the explorer's page for the issue.

**A capture** is Gazette's copy of an observation that has no other home: a
listing of issues or patches, the repository directory, node and inventory
readings, the statistics the seed publishes, a page on the web. The record
carries the copy's hash and the copy sits beside it.

The source record on `main`, `sources/<id>.json`, is one of four shapes, told
apart by `kind`. Every shape carries `public_url`, `captured_at` (RFC 3339,
UTC) and `description`; the rest is the pointer or the copy's name:

```json
{"kind": "file", "public_url": "…", "captured_at": "…", "description": "…",
 "repository": "rad:z4De6Hp2tRvKbzFq85uyybQucNnii",
 "commit": "073780f66789a044eb4235bcf7af883eb87e7c69",
 "path": "config/docket.example.toml"}

{"kind": "patch", "public_url": "…", "captured_at": "…", "description": "…",
 "repository": "rad:zyT4ocmuv2yx1aT2B9CQVwtVoFzr",
 "patch": "cd9107bfe535bfb958676896439a7fb4d5f05f5f",
 "revision": "c602234d1dd7513c4b74e31050805f455c7166c1"}

{"kind": "issue", "public_url": "…", "captured_at": "…", "description": "…",
 "repository": "rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW",
 "issue": "58d98cc04f57b498877b3067f2298db0b2ae6771",
 "operation": "58d98cc04f57b498877b3067f2298db0b2ae6771"}

{"kind": "capture", "public_url": "…", "captured_at": "…", "description": "…",
 "file": "<sha256 of the copy, which sits beside this record under the same name>"}
```

The record token the notebook prints beneath each source is `commit 073780f`,
`revision c602234`, `operation 58d98cc` or `copy held`. A source record
already on `main` without `kind` is a capture with a `revision` field, and
the notebook prints `copy held` and the revision for it.

The role that records a source names its public address and what it is, as
it does now. For a file in a checkout whose origin is one of the newsroom's
mirrors under `sources/<rid>`, the tool derives the repository ID from that
origin, the commit from the checkout's `HEAD` when the file is committed there
unchanged, and the path within the checkout, and writes a pointer. For a patch
or issue the role gives the tool the kind and the ids it read from the record;
the tool writes the pointer. Everything else the tool keeps as a capture, as
it does now.

The newsroom keeps its working copy of a pointed-at file under `evidence/`
beside the pointer, as it keeps every source, so standards, the renderer, a
held story carried to the next day and a later correction read it as they do
now; the export writes the pointer to `main` and leaves the copy behind. The
record holds no copy; the newsroom's is working material.

Pointers are verified in the newsroom, before export, and never by the
renderer: the notebook renderer formats the fields the record holds, so a
clone without mirrors rebuilds every page. The works verifies every pointer at
the finish from the newsroom's mirror under `sources/<rid>`, without the
network. The mirror fetches every ref the seed advertises, so it holds the
commits of every branch and, under `refs/namespaces/<node>/refs/cobs/<type>/<id>`,
every operation of every issue and patch as a git commit. A file resolves
when the commit holds the path; a patch or issue resolves when the named
revision or operation is the tip of, or an ancestor of, that object's ref in
the mirror. A pointer that does not resolve stops the story at the finish, as
a missing capture does. A day run from captured material and a trial verify
pointers the same way, since the mirror is part of what a day holds.

### Interviews

An interview enters the record under `interviews/<name>/` with three files:
`interview.json`, the label; `questions.md`, as the reporter wrote it;
`transcript.md`, the answer in full. The notebook links both. The label:

```json
{"kind": "agent interview, in writing",
 "date": "2026-10-25",
 "asked_by": "reporter",
 "repository": "rad:z4De6Hp2tRvKbzFq85uyybQucNnii",
 "revision": "073780f66789a044eb4235bcf7af883eb87e7c69",
 "harness": "codex",
 "model": "gpt-6-astra",
 "questions": 5}
```

The works writes the label when the interview runs against a repository at a
revision: the repository from the mirror the subject was cloned from, the
revision from the checkout, the model and harness from the interview's
binding, the role from the shift that started it. `questions` counts the
lines of `questions.md` that begin at the margin with a number and a full
stop; the interview command refuses a questions file with none, and the
interview skill says to number the questions. The transcript loses its header
naming a local path; the label carries what the header said and more.

An interview enters the record when the reporter's hand-over names it among
the interviews the story relied on, as now, and only when it has a label: an
interview of a directory that is not a repository at a revision is research,
and the hand-over cannot name it as relied on. The observer's interviews
inform the budget and stay out.

### Standards: one findings file per story, opening with the box

Standards files `findings/<slug>.md` for each story and each brief it read in
the round, `findings/<story-id>.md` for each corrected page, and
`findings/edition.md` for the snapshot line. The desk reads the directory;
the second round reads the first round's directory and files its own for each
story and brief written again or revised by the desk since the first read.

Each story's file has a fixed shape, so the notebook can quote it:

1. Three paragraphs, each opening with its bold label, in this order:
   **What the records establish.** **What they do not.** **Checked by.**
2. `## Material findings`: one list item per material finding, its first
   sentence stating what the reader would have believed differently, or the
   single line "None."
3. `## Checks that held`: one list item per claim checked and found to hold.

The works accepts the round only when every file has this shape.

**The closing check.** Standards has the last word on what is published. The
finish that makes up the edition may still revise a story or brief after
standards' last read. When it has, the day runs one more standards shift, the
closing check, which reads only the stories and briefs revised in that finish,
against its own findings for them, and files their findings again with the box
written for the text as it will be published. A story or brief whose material
finding still stands after the desk's repair is held. The day then returns to
the desk for a finish that may only make up: it places and holds, and the
works refuses a revision filed in it, so no text reaches the page unread.
Holding a brief removes it from the dated page as holding a story removes its
page; neither touches another story's text. On a day when the finish that
makes up revised nothing, the last round's files are final and no closing
check runs.

A material finding reaches the record only as one the closing check read
repaired. The works refuses a makeup that places a story or brief whose
findings list a material finding unless that finish revised it, so the
closing check reads the repair; the desk holds it otherwise, and a make-up
after a hold may return an earlier-held story only when its findings list
none. A corrected page whose findings list one stays off the edition; its
notice stays pending, and the next day's correction receives those findings
as `earlier findings`. Nobody revises the snapshot line, so when its findings
list one the front page prints the table of statistics without the line.
The works also checks that **Checked by** states as many material findings as
the list holds.

The findings that enter the record for a published story or brief are
therefore always the file that read the published text. The export writes it
to the folder as `findings.md`. The snapshot line's file enters as
`editions/<date>/findings.md` when the front page prints the line, and is
shown on the edition notebook. The fourth box line, **Interest**, is the
article's disclosure or "None"; the renderer takes it from the article, so it
is stored once.

Standards' skills say how the three lines are written. **What the records
establish** gives the claims the sources bear out, in one or two sentences.
**What they do not** gives what the reporting did not reach: the untested
build, the run nobody made. **Checked by** reads "Standards, against N
sources, before publication; M material findings, repaired" or "Standards,
against N sources, before publication; no material findings", with N the
sources the story cites.

### The reader's editor's hand-over

The reader's editor files, beside `memo.md`, a directory `singled-out/` with
one file per story or brief the memo singles out, named by its id, holding
the passage of the memo that concerns it. Any published story or brief may be
named, an earlier edition's included, since a memo names a follow-up with the
story it follows. The works accepts a passage only when it appears in
`memo.md` word for word and the id names a published story or brief. The
comparison is of the raw Markdown with each run of spaces and line breaks
inside a paragraph read as one space, so a wrapped line is no mismatch. A
memo that singles out no story files an empty directory or none.

On the notebook page the passage is set as the paper's type; a link inside it
shows its text and is not a link, since the whole memo is linked beneath.

### The notebook record

`notebook.json` in each story's and brief's folder holds what no other record
does:

```json
{
  "roles": {
    "observer":  {"harness": "codex",  "model": "gpt-6-astra"},
    "desk":      {"harness": "codex",  "model": "gpt-6-astra"},
    "reporter":  {"harness": "codex",  "model": "gpt-6-astra"},
    "writer":    {"harness": "codex",  "model": "gpt-6-astra"},
    "standards": {"harness": "claude", "model": "claude-opus-5-5"}
  },
  "works": "071312b1bf40da3b2cc0db2d6a6eacc9e4ee6ace",
  "key": "did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9",
  "memos": [
    {"edition": "2026-10-25",
     "harness": "claude", "model": "claude-opus-5-5",
     "passage": "The lead told the reader what happened in its first sentence …"}
  ]
}
```

`roles` names, for each role whose accepted work entered the story's record,
the harness and model of the shift that produced it: the observer's budget,
the desk's finish, the reporter's last reporting, the writer's last writing
and the standards file that enters, each from the facts the works records
when it launches a shift. A story reported one day and finished the next
names the shift that did each. The edition commit writes `roles`, `works`,
the works' own revision, and `key`, the configured identity. A brief's record
has no `reporter`.

`memos` begins empty. Each memo commit that singles the story out appends one
entry: the edition whose memo it is, the reader's editor's harness and model
for that shift, and the passage. The notebook shows each entry with a link to
that edition's memo, so a follow-up's memo and the story's own both appear
and neither overwrites the other. The craft revision joins the record at
stage three.

Whether a story's own edition has been read is not stored: the renderer sees
`memo.md` in the edition's folder, or not, and the edition's folder is within
what the renderer reads.

### Figures

A figure printed with a story enters the folder as `figures/<digest>.png`,
under the digest that already names it in the article's asset path, with the
sources it cites among the story's sources as now. The article record enters
exactly as sealed; the README says that an asset path in an article names the
file of that digest under `figures/`. The story page shows the figure; the
notebook shows the sources it cites.

### Corrections

A correction commit carries, as the parent design lays out, the corrected
article in place of the published one, the sources it cites, and under
`corrections/<date>/` the notice and the article as first published. It also
carries there `findings.md`, standards' check of the corrected page from the
round that read it. The release that publishes the correction re-renders the
story page with the notice and the notebook, since the folder changed; the
story page's footer line is rewritten from the corrected folder's counts, as
the page itself is rewritten by the named correction. The notebook's
Corrections section quotes each `corrections/<date>/` in turn: the date, the
notice's first sentence, and links to the notice, the findings and the page as
first published.

### The folders

```
editions/<date>/
  edition.json
  memo.md                         after the reader's editor has read the edition
  findings.md                     standards on the snapshot line
  <slug>/                         a story
    article.json
    notebook.json
    findings.md
    sources/<id>.json             a record per source; a capture's copy beside it
    interviews/<name>/            interview.json, questions.md, transcript.md
    figures/<digest>.png
    corrections/<date>/           notice.md, article.json, findings.md
  briefs/<slug>/                  a brief
    brief.json
    notebook.json
    findings.md
    sources/
    corrections/<date>/           notice.md, brief.json, findings.md
```

A brief's folder is rendered on the edition notebook at
`/editions/<date>/notebook/`, one section per brief in the story notebook's
form without interviews, headed by the edition's own findings on the snapshot
line.

### The notebook page

The story page ends, after its disclosure, with one line in the footer in
place of the Sources link: **How this story was reported** · N sources ·
M interviews · checked by standards, linking `/stories/<story-id>/notebook/`.
The counts are the folder's. The line changes only when a named correction
rewrites the page.

The notebook page is the ledger the parent design lays out, in that order:
kicker and title; the box; sources; interviews; standards findings; reader's
editor; corrections; newsroom; footer. Each section quotes its record and
links the full file in the repository at the commit the page was built from.
The parent design gives each section's wording and empty states. Two states
are added here:

- "Published before the notebook", shown in the box, the interview label, the
  reader's editor and newsroom sections of a story whose folder has no
  findings, no label, no notebook record, with the links to whatever the
  folder does hold: the sources with "copy held", the questions and transcript
  of each interview, the memo.
- A source's record token names its kind: `commit`, `revision`, `operation`
  or `copy held`.

A brief has no page of its own, so the dated edition page carries one line,
"How the briefs were reported", to `/editions/<date>/notebook/`, the edition
notebook described under The folders.

### Building the pages

The renderer for notebooks reads a commit on `main` and nothing else: the
works already reads a commit's files for the rebuild check, and the notebook
renderer takes that tree. A release builds the notebook of every story and
brief whose folder the commits it publishes touched, a correction's included,
the edition notebook of every edition whose folder they touched, and the
notebook of every story and brief in the record that has no notebook in the
previous release. The third rule is the backfill, and it is complete after
the first release built by a works that knows the notebook; after that it
builds nothing. Carried story pages have their footer link re-pointed from the
Sources page to the notebook, reading "How this story was reported" without
counts, and carried dated pages that print briefs gain the line to the edition
notebook, by the same pass that re-links their look, which changes nothing
else on the page. Their Sources pages are carried unchanged, since a reader
may hold the address.

The memo's delivery gains the steps an edition's has: after the memo commit, a
`pages` commit that adds the memo page and re-renders the notebook of every
story and brief the memo singled out and of that edition's stories and briefs,
by the same rules and carry pass as an edition's release, then the push and
the readback, all recorded in the memo's intent and resumed from the step
reached.

### The craft and the news

Standards' shift and its check of the facts say where and in what shape
findings are filed, and what the closing check reads. The desk's shift, finish
and make-up say what a material finding keeps from the page and how the
make-up-only finish follows a hold; its correction skill reads the findings a
held correction carries to the next day. The reader's editor's shift and memo
skill say how the singled-out passages are filed and where they appear. The
reporter's and the observer's shifts say how the source tool records a
pointer, and both interview skills say to number the questions. The
reporter's loses its line about the transcript header and says which
interviews can enter the record; the observer's says its interviews stay in
the newsroom. The works is on
Gazette's beat; the observer finds the change where it finds every change to
the forge, and the first notebooks on the live site are the news.

## Left to the builder

- The tool's arguments for a patch or issue pointer, and the JSON Schema
  files that state the records above for the codebook and the README.
- How the tool matches a checkout's origin to a mirror under `sources/<rid>`,
  and what it does with a file in a checkout of anything else: a capture, as
  now.
- The closing check's place in the day's record and its resume state, and the
  make-up-only finish that follows a hold.
- How the standards tool server, if one is used, accepts the directory of
  findings, and the acceptance messages when a file lacks the shape.
- The Markdown rendering of the box and findings on the page: the records are
  Markdown; the page shows them as the paper's own type.
- The order of operations in the backfill release so that the previous
  release's files are read once.
- The interruption tests for the memo's delivery: stopped after each step, it
  resumes and ends with one memo commit, one `pages` commit and one receipt.
- The README's paragraphs on the new files, written for a stranger.

## Sources

Reference library, read for the decision between the three approaches:

- *Learning Domain-Driven Design*, Khononov, 2021;
  `learningdomain-drivendesign.epub`, sha256 `acad9f410b2be6917d`;
  `OEBPS/ch07.html#event_sourcing`, "Event Sourcing", through
  `#event_store`, "Event Store", `#advantages`, `#disadvantages`,
  `#deleting_data` and `#why_canapostrophet_i_just_mark`, "Why Can't I
  Just…?", all read in full. Applied: the records are the source of truth,
  every page is a projection, and a state kept beside the records drifts.
- *Semantic Software Design*, Hewitt, 2019; `semanticsoftwaredesign.epub`,
  sha256 `205eef2656d7c848d1`; `OEBPS/ch07.html#idm45593312985560`, "Radical
  Immutability", read in full. Hewitt writes of deployment artifacts, and his
  figure of software as "a schedule of references to external references"
  is read here as support for pointers over copies, by analogy and not as his
  advice on records.
- *Building Event-Driven Microservices*, Bellemare, 2025;
  `buildingevent-drivenmicroservices2ndedition.epub`, sha256
  `278be29e3e234a853545`; `OEBPS/ch10.html#id167`, "Event Sourcing via the
  Durable Append-Only Log", and `#id168`, read in full. It concerns workflow
  engines and adds nothing to this design beyond what the parent design's
  delivery contract already applies.

Nothing in the library covers published source records, the labelling of
interviews or the form of a notebook page; those parts rest on the prior art
the parent design names and on the probes of Radicle 1.10 and the seed's API
recorded above.
