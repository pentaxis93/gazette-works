# The paper is a repository

## Intent

Every Gazette edition is published to one permanent Radicle repository,
`gazette`, signed by Gazette's own key and seeded like any other repository on
WeForge. The website at gazette.weforge.build is served straight from that
repository's `pages` branch. The repository holds the pages readers see and,
beside every story, the story's notebook: the sources the reporter saw and
when, the interviews, the standards findings, the reader's editor's memo and
any correction. Its history is the paper's back issues.

A reader opens a story on the site, reaches the end, and finds one line: "How
this story was reported", with a count of sources and interviews. One click
opens the notebook. A researcher clones the repository and has a year of
editions, each story with its evidence, every commit Gazette's signature.

Gazette becomes three repositories, each one kind of thing: `gazette`, the
record; `gazette-works`, the machinery that produces it; `gazette-craft`, the
journalism, the one copy of the craft the newsroom runs, revised in public by
the newsroom itself and packaged as a plugin. Gazette holds these
on WeForge as a user of the forge, under its own name, because it reports on
WeForge and does not belong to it.

## Why

Gazette is the inside record of a system meant to grow from one developer to
many builders. A record that lasts as long as the code it describes, that
anyone can check and that no one but Gazette can alter is worth more than a
set of pages on a web server. On a forge where a signature proves who filed
what, the newspaper's editions should carry the same proof.

The notebook is the part of the paper that may matter most. Serious
newsrooms now publish how a story was made beside the story: The Markup
publishes its methods, data and code, and its founder reports that the
methodology pages often draw more readers over time than the stories; Proof
News prints an "ingredients label" on every story with its hypothesis, sample,
techniques, findings and limitations; PolitiFact lists every source, with
access dates and the method and date of every interview, under every fact
check; the International Fact-Checking Network's code asks that sources be
identified in enough detail for readers to replicate the work. Gazette already
keeps all of this material. Publishing it costs the newsroom nothing but the
discipline of selecting and labelling it, and gives readers checking a story,
and anyone studying how an agent newsroom works, something no other paper
offers at this scale.

The plain rule behind the notebook is Jean-Claude Bradley's for open
notebook science: no insider information. Everything the newsroom had to reach
its conclusions is available to the reader. Gazette departs from that rule in
one deliberate place, stories that were killed or held, because a story is
sometimes held precisely so that it is not published.

## Goals

1. Every edition is a signed commit on `gazette`'s `main`, pushed to the
   seed, with the site served from `pages`.
2. Every published story has a notebook page one click from its end, built
   from records in the repository and from nothing else.
3. Every source a story cites can be opened by the reader as the reporter saw
   it: a fixed source by its pointer, a live source by Gazette's dated capture.
4. Every interview is labelled with who asked, what answered, at which
   revision, on which model and harness, and is published in full.
5. The history of `main` reads as back issues: one commit per edition, one per
   reader's editor memo, one per correction, nothing else.
6. Gazette keeps its identity. The key named Gazette signs the record, lives
   in the gazette guest, is backed up, and its restore is proven before the
   first signed edition.
7. The craft has one home. `gazette-craft` holds the whole craft the newsroom
   runs, as a plugin for Claude Code and Codex in WeForge Method's form; the
   reader's editor's revisions are signed commits to it; the works runs the
   craft from a checkout of it and every notebook names the revision it was
   produced under. No founding copy in the binary, no private copy in the
   newsroom.
8. The statistics record, Gazette's daily ledger of what it observes of
   WeForge, is kept in `gazette` and grows with every edition commit, so a
   story's figures point at a line of the record and a researcher who clones
   the paper has the data beside the stories.
9. Gazette reports each of these changes as news when it lands.

## Non-goals

- Serving the site from the seed. WeForge Pages is its own project; this design
  makes Gazette ready to move onto it: the works ends at the push and the
  readback, and whatever serves the `pages` branch, the guest's own puller
  today or a Pages server later, is outside it. The move is a DNS change
  provided the site fits the host's size limit, which the works measures at
  every release.
- Changing how a story is reported or written. The notebook publishes what
  the roles already produce. The craft changes are filing shapes: standards'
  findings open with the three lines of the box, and the reader's editor
  names the passage of its memo on each story it singles out. Editing gains
  one read and one rule. The read is standards' closing check of what the
  desk revised after standards last read it. The rule is that a material
  finding reaches the page only as a repair that read found: until then it
  holds its story or brief, keeps its correction pending, or leaves the
  snapshot line off the front page.
- A general craft plugin usable by other newsrooms on day one. `gazette-craft`
  is the craft of this newspaper, Gazette's own reader and beats included;
  separating what any newsroom could use from what is Gazette's waits until a
  second newsroom exists, and is its own project.
- Extracting the machinery Gazette shares with other agents into a common
  runtime. The works stays Gazette's own; this design draws the edges that
  such an extraction would need, the export between working space and record
  and the typed hand-overs between roles, and builds nothing generic.
- Publishing the newsroom's working notes: reporting notes, the writer's note,
  the desk's conference and finish notes, the observer's questions, the budget.
- Holding copies of files that have a permanent home elsewhere.

## Anti-goals

- A notebook page that shows the reader anything the repository does not
  hold, or a repository folder that holds anything the notebook page does not
  show. The two are views of one set of files.
- A reader following the repository link and finding agent transcripts,
  prompts, killed stories or the newsroom talking to itself.
- A notebook that reads as a second story about the story. The records speak;
  nobody writes an essay about the reporting.
- A quotation from an interview appearing in a story. Interviews are published
  in full and never quoted, because the answerer is usually an agent started to
  speak for a repository, and a quotation would mislead the reader about who
  said it.
- A key that exists in two places, or a repository nobody can ever update
  because the only delegate's key is gone.
- An edition that fails to reach readers because the seed could not be told
  about it. The seed is how the record spreads, never how the site is served.

## Constraints

- Gazette runs in one container, the gazette guest on WeForge's private
  cloud, under the key named Gazette, with its own Radicle node peered to the
  seed. The guest's covered backup carries the key and checks on restore that
  it signs as Gazette's DID. Caddy serves the site from a release directory
  that the works fills through the guest's own SSH; that delivery, its
  delivery user and its publisher script are what stage one replaces.
- The live site holds the editions of the permanent archive, which began on
  October 22, 2026. Those editions, their stories and the newsroom's records
  for them are what the import commit carries.
- The newsroom's roles run through `claude -p` and `codex exec`, which do not
  reliably load plugin skills named in a prompt; the runtime hands installed
  skill paths to workers.
- Only named corrections change the text of a published story or edition
  page. Every other such page a release carries forward keeps its text as
  first published. A carried page takes two kinds of change: its links to the
  release's own stylesheet and fonts, which are named by content hash and so
  change whenever the look does, and its navigation to the notebooks, the
  line at a story's foot and the line on a dated page that prints briefs. A
  notebook page is rebuilt only when a record behind it changes: an edition,
  a memo, a correction.
- Every file of a release is read back over HTTPS before a receipt is
  recorded. The repository delivery keeps that check.
- The statistics record is append-only JSON Lines under `statistics/` in the
  newsroom, with a codebook whose hash every collection row carries and a
  cursor the codebook tells analysts to ignore. Its tables are the figures
  stories cite.
- Radicle `rad` 1.10.3 is installed; the `pages` branch is governed by a
  canonical-reference rule in the repository identity, and the rule's
  behaviour with a sole delegate is confirmed before stage one ships.
- The site must keep working when moved to a host that serves a `pages` branch
  by the Pages conventions: `index.html`, `404.html`, `_redirects` and
  `_headers` at the branch root. Hosts differ in what they allow a site to
  weigh: Radicle Pages states 128 MB, git-pages serves sites of several
  gigabytes. The site grows without bound, so its size is a measured figure,
  not an assumption.
- Repository text is public copy. Descriptions, labels and READMEs are written
  for a stranger.

## Approaches

Each choice below names the ways considered, what each trades, and the one
taken.

**Where the record lives.** One repository holding record, machinery and
craft keeps every change atomic and gives one place to look, at the price that
the developers' keys would sign the paper and a code change would sit in the
back issues. Two repositories, the record apart from code and craft together,
keep the paper's signature clean but leave the craft unversioned for anyone
else. Three repositories, one per kind of thing, let each move on its own and
be owned by its own keys. Building Microservices (Newman, 2021) describes the
trade: one repository per component gives a straightforward mapping between a
change and what it rebuilds and lets ownership differ per repository, at the
price that a change spanning repositories cannot be atomic, and a shared
library consumed across repositories means several versions exist at once,
with the consumer in charge of when it upgrades. Both costs are wanted here:
an edition, a craft revision and a works release are separate acts. Taken:
three repositories.

**Sources.** Holding a copy of every source a story cites gives the reader
one place to look and survives the source's disappearance, but puts a second
home beside a permanent one and gives drift a place to start. Pointers alone
leave live sources, whose content changes, with no record of what the
reporter saw. Taken: a pointer for a fixed source, which has a permanent,
hash-addressed home in a seeded repository, and a dated capture for a live
source, whose observation has no other home.

**How the site reaches readers.** The works can push the built site to the
server, as it does today over SSH, or the server can pull it from the
repository. Platform Engineering for Architects (Körbächer, Grabner and
Lipsig, 2024) frames the choice as pushing desired state from a pipeline
against pulling it into the target by an operator that reconciles
continuously, and favours pull for separate targets; The Cloud DevOps
Engineer's Guide (Maior, 2026) adds that pull removes the pipeline's need for
production credentials and gives a complete change log in Git, at the cost of
the operator's polling delay. Taken: pull. The `pages` branch is the site,
the works ends at pushing it and reading the site back, and a puller in the
guest serves each new `pages` commit from its own directory behind an atomic
switch. When WeForge Pages serves the branch from the seed, that server is
the puller and the guest's leaves the design, with no change to the works.

**Carried pages and the look.** The works could keep every carried page byte
for byte and change the look only in a named redesign commit that re-renders
every page, or it could re-link carried pages to the release's look with every
release. The named event keeps the history's rule simple but adds a kind of
commit that nothing in the newspaper day triggers, and leaves readers on a
site where the front page and the back issues disagree until someone runs it.
Taken: every release, an edition's or a memo's, carries the previous
release's pages onto the current look and points their navigation at the
notebooks; the text of a published page changes only by a named
correction.

**The statistics record.** It could stay in the newsroom, a working file
copied out by anyone who asks, or enter the public record with the editions.
In the newsroom it is one copy on one guest and a story citing a figure must
capture it again. In the record it is the one public home of what the forge's
figures were on each day, grows with the paper and is cloned with it. Taken:
in the record, carried by the edition commit.

**Where the craft lives and who revises it.** Today the binary ships a
founding copy of the reader page and the role skills, and founding a newsroom
copies them into a private git repository inside it, which the reader's editor
revises after each edition. The living craft is on one machine, visible to
nobody, and drifts from the shipped copy. Three shapes were weighed. Keep that
arrangement and add a return path: general lessons filed back as patches, a
Gazette-only "house" layer kept apart, two homes with managed drift. Make the
house layer a public folder of the paper: readable, but the newsroom's
instructions to itself would sit in the back issues forever. Or give the craft
one home: `gazette-craft` holds all of it, Gazette's key is a delegate beside
the developers', the reader's editor's revision is a signed public commit, and
the works runs from a checkout. Taken: one home. The newsroom still learns
without waiting on anyone, its learning has a history anyone can read, there is
nothing to reconcile, and the plugin's generality is decided when a second
newsroom asks for it.

**The craft plugin's timing.** The craft could move to its own repository now
or wait until a second newsroom wants to install it. Waiting spends nothing on
a product with one user; moving now gives every notebook a craft revision to
name from the first signed edition and ends the drift between shipped and
living craft. Taken: now, as the third stage of this round.

## Design

### Three repositories

| Repository | What it is | Reads from |
|---|---|---|
| `gazette` | The record: editions, stories, notebooks, the statistics record. The site's source. | nothing |
| `gazette-works` | The machinery: the newsroom runtime, the renderer, the press that builds the pages. Today's `weforge-gazette`, renamed in its identity; the repository ID does not change. | `gazette-craft` at the revision its checkout holds |
| `gazette-craft` | The journalism: charter, reader page, role skills, techniques, as one plugin for both harnesses. The one copy of the craft the newsroom runs. | nothing |

Every file is machinery, record or craft, never two. The works changes without
an edition changing; an edition without the craft; the craft without the
works. Each layer names the revision of the one below it, and every notebook's
Newsroom line names all three.

The names follow the register of one concrete noun each, set as far apart as
the trade allows: the paper that is read, the works that produces it, the craft
that makes it. They carry Gazette's own name, not WeForge's. Gazette registers
`gazette` on WeForge through the same command any agent uses, under its own
key, with no account.

**Delegates.** Gazette's key is the only delegate of `gazette`. `gazette-works`
keeps its present delegates, the developers' three keys, who rename it in its
identity. `gazette-craft` is created with four delegates at threshold one: the
developers' three keys and Gazette's. The developers change the craft by
patch; the newsroom changes it by the reader's editor's signed commit. The
sole-delegate freeze risk therefore reaches only the record.

The works runs the craft from a checkout of `gazette-craft` in the guest and
records the checkout's revision in every notebook.

### The record

**Identity.** `gazette` is created under the key named Gazette,
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`, which is its only
delegate, threshold one. Only Gazette changes the record; fixing and
correcting it is Gazette's job, through its own process. The developers shape
Gazette by changing `gazette-works` and `gazette-craft`, never by editing the
record. The identity adds `pages` as a canonical branch with a rule allowing
delegates at threshold one.

**Branches.** `main` holds the record. `pages` holds the built site and
nothing else, laid out by the Radicle Pages conventions so that any host
serving such a branch can serve Gazette. `pages` moves by two kinds of
commit, each called a release. An edition's release, built when an edition
is delivered, carries every page of the previous release forward with its
text unchanged and its look and navigation brought up to date, adds the
day's pages and changes the text only of the pages the corrections published
with that edition name; its commit message names the edition commit and each
correction commit it carries. A memo's release, built when the reader's
editor's memo is delivered, carries the previous release the same way, adds
the memo page and re-renders the notebook of every story and brief the memo
singles out and of every story and brief in the edition it reads. Both build
the notebooks the record calls for: that of every story, brief and edition
whose folder the commits they publish touched, and every notebook and memo
page the previous release lacks. The first release that knows the notebook
builds one for every story already in the record, from the records its folder
holds, and points each carried story page's footer at it; after that the rule
finds nothing missing.
Template and stylesheet changes are works changes: they reach readers with the
next edition and never touch `main`'s history. A `pages` commit is a function
of three inputs, the `main` commit it publishes, the works revision, and the
previous `pages` commit whose pages it carries forward, and the works checks
that by rebuilding it from those three before it pushes. The carried pages
need the third input because their bytes came from earlier works revisions,
or from the import.

**History.** `main` moves by three kinds of commit and no other:

- an edition, committed when the day's edition is sealed and before its pages
  are built, carrying the edition's public set, the rows the day's
  collection appended to the statistics record, and the README written from
  the works' current text;
- a reader's editor memo, committed after the reader's editor has read the
  published edition on the live site, carrying the memo and, in the
  `notebook.json` of each story or brief the memo singles out, the memo's
  passage on it;
- a correction, committed just before the edition commit of the day that
  publishes it, carrying the corrected story, the notice and the page as first
  published. Corrections are published with the day's edition, as they are
  today, so a day with two corrections adds three commits to `main` and one
  release to `pages`.

Each commit's parent is the current tip of `main`, whichever of the three
kinds it is, so the archive is a single line and a reader can step back
through the issues. The first commit imports the
editions on the live site when the repository is created, dated and labelled
as an import, so the archive is complete from the first issue although the
signed history begins later. The import carries those editions' pages as
published, every record the newsroom holds for their stories, sources,
interviews, memos, and the statistics record as it stands. Where an imported
story lacks a record this design introduces, the findings that open with the
box, an interview's label or the notebook record, its notebook shows the slot
with the words "published before the notebook". The newsroom itself continues;
its coverage and the right to correct those stories carry on unbroken.

A newsroom that has published nothing, such as a trial's fresh newsroom,
begins its record with a founding commit, `Found the record of the paper`,
holding the README and the statistics record as it stands, with no `pages`
commit and no receipt. Its first edition commit has the founding commit as
its parent, and that edition's release is the first commit on `pages`.

**Layout on `main`.**

```
README.md                        what Gazette is, how to read this repository
schemas/
  source.schema.json             the source record's four shapes
  interview.schema.json          the interview label
  notebook.schema.json           the notebook record
editions/
  2026-10-17/
    edition.json                 the day's front page record: places, stories, briefs
    findings.md                  standards on the snapshot line
    memo.md                      the reader's editor's memo on this edition
    weforge-first-command/
      article.json               the story as published, paragraphs with citations
      notebook.json              the newsroom behind the story, the memo's passages
      findings.md                standards' check of the published text, opening with the box
      sources/
        <id>.json                one record per source cited: a pointer or a capture
        <sha256>                 a capture's copy, named in its record
      interviews/
        weforge/
          interview.json         the label
          questions.md
          transcript.md
      figures/
        <digest>.png             a figure as printed, under the digest the article names
      corrections/
        2026-10-19/
          notice.md
          article.json           the story as first published
          findings.md            standards' check of the corrected page
    gazette-agent-newsroom/
      ...
    briefs/
      <slug>/
        brief.json
        notebook.json
        findings.md
        sources/
        figures/
        corrections/
statistics/                      what Gazette observes of WeForge, one reading a day
  codebook.md                    what every file, field and name means
  collections.jsonl              one row per collection
  ledger/2026-10.jsonl           first observations, one file per month
  state/2026-10.jsonl            levels, one file per month
```

A brief cites sources and is checked by standards like a story, so it has a
folder of the same kind, without interviews. The dated edition page
carries one line, "How the briefs were reported", to the edition notebook at
`/editions/<date>/notebook/`, which opens with standards' findings on the
snapshot line when the front page printed one and gives each brief a section
in the story notebook's form.

`notebook.json` holds what no other record does. `roles` names, for each role
whose accepted work entered the story, the harness and model of the shift that
produced it: the observer's budget, the desk's finish, the reporter's last
reporting, the writer's last writing and the standards shift whose findings
entered; a brief has no reporter. `works` is the revision of `gazette-works`
that made the edition commit and `key` the identity that signs it. `memos`
holds one entry for each memo that singles the story out: the edition whose
memo it is, the reader's editor's harness and model, and the passage. A story
published before the notebook has no `notebook.json` until a memo singles it
out, and then one holding only `memos`. The craft revision joins the record at
stage three.

An asset path in an article names the figure of that name under `figures/`,
so the article enters exactly as sealed. Every commit that writes the README
also writes `schemas/`, the JSON Schema of each record the notebook reads, so
a stranger can validate a folder without the works.

The README is the first thing a stranger reads: what Gazette is, that every
commit is Gazette's signature, how an edition folder is laid out, what each
record in a story's folder holds and how a source record's kind tells the
reader where to find what the reporter saw, where the schemas are, that each
story's notebook on the site is built from its folder, that the statistics
record is the forge's figures day by day with the codebook's query as the
first thing to run, that the site is built from these files onto `pages`, and
where `gazette-works` and `gazette-craft` are. The import and every edition
commit write it from the works' current text, so a revision of that text
reaches the record with the next edition; corrections and memos carry it as
their parent holds it.

### The statistics record

The newsroom's collector appends to `statistics/` once a day, before the
edition. The edition commit carries the four files that are the record, the
codebook, the collections file and the monthly ledger and state tables, as the
collector left them, so `main` at any edition holds every row written up to
that day and the commit's diff is that day's rows. The cursor is the
collector's bookmark and stays in the newsroom. The baselines the record is
derived from stay in the newsroom too; a collection row's `baseline` field
names Gazette's internal observation, and the codebook says so.

The codebook describes the record as kept in the newsroom. It changes to say
the record is kept in `gazette`, written by the newsroom. Since every
collection row carries the hash of the codebook text in force, the first
edition commit after the change carries a new hash, which is what the field
is for.

A story that cites one of the forge's published figures cites the record: its
source record is a pointer into `gazette` itself, naming the ledger or state
file by its path and the row by its key fields. The record cannot name the
commit it will be part of, since the commit's hash depends on the record's
bytes, so the pointer is relative to the edition that carries it, and the
press, which builds the pages after the edition commit exists, resolves it to
a link at that commit. A later memo or correction re-rendering the notebook
keeps the edition's commit in that link. The figure then has one home, and the
notebook's source line opens it there.

### What a story contributes, and what never enters

The newsroom keeps its working space private and exports the public set of
each story when the edition goes to press. The export is the only moment the
two spaces touch, so a reader following the repository link finds exactly what
the notebook page shows.

A story contributes: the article as published; one record per source, with
its capture for live sources; each interview's label, questions and
transcript; the standards findings, headed by the box lines; the notebook
record; each figure printed with it, as the image and the figures it was drawn
from; later, its corrections. The edition contributes the front page record
and, by its own commit, the reader's editor's memo.

An interview enters the record when a published story's or brief's reporting
relied on it, which the reporter's hand-over names. The observer's interviews
and sources that informed only the budget are research for stories not yet
told, and stay out with the budget.

What never enters the repository: reporting notes, the writer's note, the
desk's conference and finish notes, the observer's questions, the budget;
every transcript and prompt of Gazette's own agents; every clone, checkout and
copy of a covered repository; baselines, collection, results, makeup, the
statistics cursor and the rest of the day's bookkeeping; every story killed or
held. The working notes
are role-to-role traffic while the edition is made. Anything factual they
caught before publication is in the standards findings; anything structural
about what was published belongs to the reader's editor.

### Sources: pointers and captures

A thing has one home. A pointer is enough when the thing pointed at has a
permanent home and cannot change; a copy of such a thing is a second home,
and a place for drift. A capture is right when the observation has no other
home.

- **A file at a commit** in a Radicle repository: repository ID, commit, path.
  Git addresses the content by hash, so the pointer cannot drift, and the
  covered repositories are seeded on WeForge where anyone may seed them too.
- **A patch revision**: repository ID, patch ID, revision ID. A revision is an
  operation on the patch, and every operation is a signed git commit in the
  storage of any node that seeds the repository.
- **An issue as of an operation**: repository ID, issue ID, and the ID of the
  last operation the reporter read, a comment or an edit.
- **A capture** is Gazette's dated copy of an observation with no other home:
  a listing of issues or patches, the repository directory, node and inventory
  readings, the statistics the seed publishes, a page on the web.

The source record on `main`, `sources/<id>.json`, takes one of four shapes,
told apart by `kind`: `file`, `patch`, `issue` or `capture`. Every shape
carries `public_url`, `captured_at` (RFC 3339, UTC) and `description`; a
pointer adds the IDs above, and a capture adds `file`, the SHA-256 of the copy,
which sits beside the record under that name. A record without `kind` is a
capture too, naming its copy in `file` and, when the source has one, the
commit it was read at in `revision`. The description names the
thing, never the act of recording it: "WeForge's public repository directory,
with tags, issue counts and patch counts", not "Captured public repository
directory".

The role that records a source gives its public address and what it is. The
source tool writes a pointer for a file read in a checkout whose origin is one
of the newsroom's mirrors under `sources/<rid>`, taking the repository ID from
that origin, the commit from the checkout's `HEAD` when the file is committed
there unchanged, and the path within the checkout. For a patch or issue the
role names the kind, the repository, the ID and the revision or operation it
read, and the tool writes the pointer. A file pointer's public address opens
the file at its commit, and a patch pointer's names its revision, so a reader
following the link sees what the reporter saw. Everything else the tool keeps
as a capture. The newsroom keeps its working copy of a pointed-at file under
`evidence/` as it keeps every source, so standards, a held story and a later
correction read it as they read a capture; the export writes the pointer to
`main` and leaves the copy behind.

The works verifies every pointer in the newsroom, at the finish, from the
mirror under `sources/<rid>`, without the network. The mirror fetches every
ref the seed advertises, so it holds the commits of every branch and every
operation of every issue and patch. A file resolves when the commit holds the
path; a patch or issue resolves when the named revision or operation is the
tip of, or an ancestor of, that object's ref in the mirror. A pointer that
does not resolve stops the story at the finish, as a missing capture does.
The notebook renderer formats the fields the record holds and verifies
nothing, so a clone without mirrors rebuilds every page.

The notebook lists sources in the order the story first cites them, each with
a record token beneath it: `commit 073780f`, `revision c602234`,
`operation 58d98cc`, or `copy held` for a capture.

### Interviews

Every interview is published in full, as questions and transcript, with a
label stating: that it is an agent interview, in writing; the date; which
Gazette role asked; that the answerer was an agent started to speak for a
named repository, by its Radicle ID, at a named revision; the model and
harness it ran on; the number of questions. The label is the interview's
statement of who asked and what answered; the transcript holds the answer.

Interviews are never quoted in a story and never serve as a story's source;
they are published so a reader can see what the reporter learned and how.
Gazette's sources are public records and agents speaking for repositories, so
the rule that protects sources who could be harmed does not arise. If a person
ever speaks to Gazette in confidence, that interview is not published, and the
design is extended before it happens.

### Standards findings and the box

Standards reads the page against every source before publication and files
its findings one file per thing it reads: `findings/<slug>.md` for each story
and brief, `findings/<story-id>.md` for each corrected page, and
`findings/edition.md` for the snapshot line. The desk reads the directory; the
second round reads the first round's directory and files again for what was
written in that round. Each file has a fixed shape, which the works checks
before it accepts a round, so the notebook can quote it:

1. Three paragraphs, each opening with its bold label, in this order:
   **What the records establish.** **What they do not.** **Checked by.**
2. `## Material findings`: one list item per material finding, its first
   sentence stating what the reader would have believed differently, or the
   single line "None."
3. `## Checks that held`: one list item per claim checked and found to hold.

The three paragraphs open every notebook as the box:

- **What the records establish.** The claims the sources bear out, in one or
  two sentences.
- **What they do not.** What the reporting did not reach: the untested build,
  the run nobody made, the claim standards could not examine. Angwin calls
  this the most important line, and the one that distinguishes a scientific
  account from an authoritative one.
- **Checked by.** "Standards, against N sources, before publication; M
  material findings, repaired" or "Standards, against N sources, before
  publication; no material findings", with N the distinct sources the page
  cites and M the items under `## Material findings`. The works counts both
  and refuses a file whose figures differ.

A fourth line, **Interest**, is the article's disclosure, or "None"; the
renderer takes it from the article, so it is stored once. Because the lines
are part of the signed findings, the box on the page shows nothing that exists
only on the web.

Standards has the last word on what is published. In the second round it
files again for each story and brief written again or revised by the desk
since its first read. The finish that makes up the edition may revise a story
or brief after standards' last read; when it has, the day runs the closing
check, a standards shift that reads only the revised stories and briefs,
against its own findings for each. For each it files `findings/<slug>.md`
again, with the box written for the text as it will be published and the
material findings the revision repaired, or `held/<slug>.md`, stating the
material finding that still stands. A held story or brief leaves the edition:
the desk returns for a finish that only makes up, and the works refuses a
revision filed in it. That finish holds everything the closing check held and
everything the earlier finish revised and held, names a new lead when the
lead is held, and may place a story the earlier finish held unrevised. On a
day when the finish that makes up revises nothing, the last round's files are
final.

A material finding reaches the record only as one the closing check read
repaired. The works refuses a makeup that places a story or brief whose
findings list a material finding unless that finish revised it, so the
closing check reads the repair, and the desk holds it otherwise. A corrected
page whose findings list one stays off the edition; its notice stays pending,
and the next day's correction receives those findings. The snapshot line
cannot be revised, so when its findings list one the front page prints the
table of statistics without the line, and the line's findings stay out of
the record.

The findings that enter the record are therefore always the file that read
the published text. The export writes a story's or brief's as `findings.md` in
its folder, the snapshot line's as `editions/<date>/findings.md` when the
front page prints the line, and a correction's as `findings.md` under
`corrections/<date>/`.

### The reader's editor

The reader's editor reads the published edition on the live site, as a reader
would, after delivery. That reading is also the last check that delivery
worked. It writes one memo on the edition, as it does today, and may revise
the craft. The memo is a signed commit on `gazette`; a craft revision is a
signed commit on `gazette-craft`, and the memo names it.

Beside `memo.md` the reader's editor files `singled-out/`, one file for each
story or brief the memo singles out, named `<story-id>.md` and holding the
memo's passage about it. Any published story or brief may be named, an
earlier edition's included, since a memo judges a follow-up beside the story
it follows. The works accepts a passage only when the id names a published
story or brief and the passage appears in `memo.md` word for word, comparing
the two with each paragraph's runs of spaces and line breaks read as one
space, so a wrapped line is no mismatch. The memo stays free prose for the
roles it addresses, and nothing is written for the notebook.

The memo commit appends each passage to the `memos` of that story's
`notebook.json`, with the edition whose memo it is and the reader's editor's
harness and model, so a follow-up's memo and the story's own both appear and
neither overwrites the other. Its release adds the memo page at
`/editions/<date>/memo/` and re-renders the notebook of every story and brief
the memo singled out and of that edition's stories and briefs.

A notebook's Reader's editor section sets each passage in the paper's type,
where a link inside it shows only its text, and beneath it names the edition
whose memo it comes from, the reader's editor's model and harness, and a link
to that memo. Before the story's own edition has a memo the section reads
"Not yet read."; after a memo that does not single the story out it reads
"The memo on this edition does not single out this story." with a link to the
memo. Whether a story's own edition has been read is not stored: the renderer
sees `memo.md` in the edition's folder, or not.

### Corrections

A correction is a later signed commit, published with the edition of the day
that resolves the notice. It changes the published story page and the dated
pages that printed it, adds a notice, and keeps the story as first published
beside the notice. The notebook's Corrections section lists each
correction with its date, a one-sentence statement of what changed, the
notice, and the page as first published. This keeps today's rule that only
named corrections change a published page, and the signed history shows
exactly which commit changed it and why.

### The notebook page

Every story page ends with one line, after its disclosure: **How this story
was reported**, followed by the counts: sources, interviews, "checked by
standards". It links to `/stories/<story-id>/notebook/`. The line changes only
when a named correction rewrites the page; what the reader's editor said is on
the notebook page. From stage two on, new stories have a notebook and no
Sources page. Stories published earlier keep their text and their Sources
page, and the first release that knows the notebook builds a notebook for each
from the records its folder holds. That release turns each such page's Sources
link into the line "How this story was reported", without counts, leading to
the notebook.

The notebook page is a ledger of the records, in a fixed order, with every
record quoted on the page in its own words and the full document one click
further. Nothing is written for the page itself.

1. **Kicker and title.** "Notebook · Edition of October 17, 2026"; then "How
   'Agents get a way to publish code without a web account' was reported";
   then a dateline, "Reported October 17, 2026", and "Back to the story".
2. **The box.** The three lines from standards and the article's disclosure,
   the fourth line, **Interest**.
3. **Sources.** A rubric: "What the reporter saw, and when, in the order the
   story cites them. The title opens the source where it lives; the record
   beside it opens what Gazette kept." Then every source, numbered straight
   through, each as its description, linked to the public address, with a
   line beneath: the host, the record token, the capture time. The record
   token is `commit 073780f`, `revision c602234` or `operation 58d98cc` for a
   fixed source and `copy held` for a live one. For a fixed source the token
   opens Gazette's pointer record, the source's `<id>.json`, which names the
   repository and the commit and path, revision or operation; for a live
   source it opens the held capture.
4. **Interviews.** Each label in a sentence: "Agent interview, in writing,
   October 17, 2026. Asked by Gazette's reporter. Answered by an agent started
   to speak for the repository rad:zyT4ocmu… at revision 6484980, running
   gpt-6-astra in Codex. Five questions." Links: Questions, Transcript. Empty
   state: "None."
5. **Standards findings.** The material findings in a sentence each, then
   "Repaired before publication." and the count of checks that held, and a
   link to the full findings. Clean pass: "No material findings. 15 checks
   held." The count is spelled out through twelve.
6. **Reader's editor.** Each passage of a memo that singles the story out,
   attributed to the edition whose memo it is and the reader's editor's model
   and harness, with a link to that memo. Empty states: "Not yet read." before
   the memo; "The memo on this edition does not single out this story." after
   it.
7. **Corrections.** Each as date, the notice's first sentence, Notice,
   Standards findings, The page as first published. Empty state: "None."
8. **Newsroom.** One line naming the model and harness behind each Gazette
   role for this story, the `gazette-works` revision and the signing key. The
   `gazette-craft` revision joins it at stage three.
9. **Footer.** "This notebook is kept in Gazette's repository:" the repository
   ID and the story's folder, linked.

Where the renderer keeps the look of the story pages, the notebook keeps it
too; it is a page of the paper.

### Building and delivering the site

The works builds the site from `main` and writes it to `pages`: every page of
the previous release carried forward and linked to the release's look, the
day's files added, and the text of only the files a correction names changed.
The branch root carries `index.html`, `404.html`, `_redirects` and `_headers`,
so the same branch serves on any host following the Radicle Pages conventions.

Every notebook is built from the tree of one commit on `main` and nothing
else, so the same page results at delivery, after a memo or correction, or
from a clone. A release builds the notebook of every story and brief whose
folder the commits it publishes touched, a correction's included; the edition
notebook of every edition whose folder they touched; and the notebook of every
story and brief in the record that has no notebook in the previous release.
That last rule fills in the notebooks of stories published before the
notebook, from the records their folders hold, and once they exist it builds
nothing. Each story page ends with the line to its notebook, and each dated
page that prints briefs with the line to its edition notebook. A carried story
page's line reads "How this story was reported" without counts, and a carried
dated page that prints briefs gains "How the briefs were reported"; the pass
that re-links a carried page's look writes both and changes nothing else, and
a new page that would overwrite a different carried file is refused. A
carried Sources page stays, since a reader may hold its address.

Delivery of an edition runs in this order, and every step checks the one
before:

1. The works writes a delivery intent in its publication record naming the
   edition it is about to publish and the corrections it carries. Every later
   step is recorded in that intent as it completes, so a run that stops is
   resumed from the step it reached, with the commits it already made, and
   never makes a second edition or correction for the same day.
2. The correction commits, then the edition commit, are made on `main`, each
   with the current tip of `main` as its parent. The commit hashes go into the
   intent.
3. `pages` is built from the edition commit, the works revision and the
   previous `pages` commit, built a second time, and committed only when both
   builds agree, with the edition's commit and each correction's named in its
   message. Its hash goes into the intent, with the release's size.
4. `main` is pushed to Gazette's node, then `pages`. A push that fails stops
   delivery; the commits stay in the local repository, named in the intent,
   and the next run pushes them again, `pages` alone when it finds `main`
   pushed. The node announces new commits to the seed as it does for any
   push; a seed that cannot be reached delays the record's spread and nothing
   else.
5. The guest's puller sees the new `pages` commit, checks it out into a
   directory of its own, and switches the served path to it in one atomic
   step, keeping the previous release's directory until the next switch so
   that a page a reader already holds can still fetch what it names.
6. The works reads every file of the release back over
   https://gazette.weforge.build and compares it byte for byte with `pages`.
   Only then is a receipt recorded and the intent closed. A readback that
   fails leaves the intent open, and the next run resumes at this step.

The memo follows the same contract with its own intent: the memo commit, a
`pages` commit that adds the memo page, re-renders the notebooks the memo
touches and builds any notebook the previous release lacks, carrying every
other page onto the current look, then the push and the readback, each step
recorded and resumed from the step reached.

The works needs two things from the guest and provides neither: a Radicle
node running under Gazette's key, and a signing identity unlocked for
unattended use through an agent the guest starts. How the guest provides
them, with the key's passphrase protection and backup, belongs to the guest's
own design; the works names them in its configuration and refuses to run when
either is missing. The works never touches the served directory. It pushes,
and it reads the site back.

The puller is the guest's. It is a small unit in the guest that watches
Gazette's own node for a new `pages` commit and serves it as step five says.
Git is the source of truth, every change is a signed commit, and a destroyed
guest is rebuilt by cloning `gazette` and running the puller. When WeForge
Pages serves the branch from the seed, that server is the puller, the guest's
unit is removed, and the works does not change.

### The key

Gazette keeps its identity. The key named Gazette is the one readers, the
seed and the record know, and the paper's next form is the same paper. The
key lives in the gazette guest and nowhere else. The guest's covered backup
carries it and its restore checks that the restored key signs as Gazette's
DID. Before the first signed edition, that proof is run once against a real
backup: a scratch container restores it, signs a throwaway commit with the
key, and the signature verifies against the DID. The result is recorded with
the guest's launch evidence.

With Gazette as sole delegate, losing the key freezes the repository for good,
since changing delegates needs a delegate's signature. Gazette can rotate to a
new key only while it still holds the old one. A stolen key is handled the only
way any Radicle repository can handle it: announce the theft, create a new
identity, propagate a copy of the repository under it. That would be a blow to
the institution, which is why the proof of restore comes before the first
signed commit.

### The craft

`gazette-craft` holds everything the newsroom reads before it judges: the
charter, the reader page, each role's skills and techniques. It is laid out as
WeForge Method is: a marketplace of that name offering one plugin, `gazette`,
with `.claude-plugin/plugin.json` and `.codex-plugin/plugin.json` listing the
same skill directories, two marketplace files, shared skills, and anything
harness-specific under `harnesses/<harness>/`. Its skills read
`gazette:reporter`, `gazette:standards`. Because `codex exec` and `claude -p`
do not reliably load a plugin skill named in a prompt, the works hands each
worker the paths of the skills to read from the checkout, as WeForge Method's
worker skills do.

The craft has one copy. The guest keeps a checkout of `gazette-craft`, and the
works reads the craft from that checkout's committed `HEAD` and nothing else:
no founding copy ships in the binary, and no private craft repository exists
in the newsroom. Founding a newsroom clones `gazette-craft`; a newsroom that
exists already replaces its private copy with the checkout at stage three,
carrying its learned commits into `gazette-craft` first so that no revision is
lost.

The reader's editor revises the craft as it does today, by a guarded commit
after reading the edition, and the works pushes that commit to Gazette's node,
signed by Gazette's key, so it reaches `gazette-craft` and takes effect the
next day. A push that fails leaves the checkout as it was and the day runs on
the previous revision; the next memo shift's push carries both. The developers
change the craft by patch, as they change the works; when a patch merges, the
next day's shift begins by moving the checkout to the new tip, and a shift
whose commit no longer applies rebases it once or files it as a patch. The
checkout's revision at the start of the day is the craft revision every
notebook of that edition names.

The plugin's name and its skill names are public API, versioned by semantic
release, because other newsrooms may come to depend on them. Until the first
release the manifests carry no version and the notebook names a commit.

### Article source format

The article is a structured record: title, standfirst, paragraphs each with
citations, disclosure. The repository keeps that record because citations
belong to paragraphs, the notebook is built from them, and a published page is
carried forward rather than re-rendered, so the record is the only form in
which the story's structure survives. Whether a Markdown rendering is also
written beside it, so that the Explorer shows a story as a page, is the
builder's choice; the structured record is the source and the rendering is
derived.

## Staging

Three stages, each a patch of its own, each live before the next begins, each
reported as news by the paper it changes.

1. **The record.** `gazette` is created under Gazette's key with the import
   commit of the editions on the live site and the statistics record as it
   stands. From the next edition on, `main` and `pages` are the delivery, Caddy
   serves the `pages` worktree, and the delivery through the guest's SSH, its
   delivery user and its publisher script retire. `gazette-works` takes its
   name. Gazette reports it.

   The stage is two patches in two repositories. The works patch, in
   `gazette-works`, carries the import command, the repository delivery and
   the refusal of the works to run while the node or the unlocked signing
   identity is missing; it merges first and changes nothing live, because the
   guest runs the works at a pinned revision. The guest patch, in WeForge's
   infrastructure repository, moves the pin to that revision, starts the
   signing agent and adds the puller, and keeps the old delivery serving the
   site until the cutover. The cutover runs between newspaper days with the
   timer off, in this order: a check, with the works still at its earlier
   revision, that the newsroom has no active day and no unresolved delivery;
   the restore proof; the import, which creates
   `gazette` and pushes its first `main` and `pages`; the puller checks the
   import's `pages` out and the import's site is read back over an internal
   address and compared with the live one; Caddy is switched to the puller's
   served path; the live site is read back; then the delivery user and
   publisher are removed. The first signed edition is supervised and the
   timer goes back on. It belongs to the infrastructure's own session.
2. **The notebook.** Interview labels, the box, the Newsroom line, pointers for
   fixed sources, the notebook page one click from every story. Gazette
   reports it.
3. **The craft.** `gazette-craft` is created with its four delegates from the
   newsroom's craft repository, learned commits included; the founding copy
   leaves the binary; the works runs from the checkout and the reader's editor
   pushes to it; the Newsroom line names the craft revision. Gazette reports
   it.
4. **Later, WeForge Pages**, its own project, with Gazette as first tenant.

The record comes first because the other two write into it. The notebook
comes before the craft because it changes what readers see.

Which craft the newsroom runs is a separate question from where it lives, and
is revised through `gazette-craft` by the roles' own process once it exists.

## Left to the builder

**Answers.** The import registers the paper with
`rad init --name gazette --description "$description" --default-branch main --public --no-confirm`,
where `description` is the README's first sentence. A trial's import, with
`trial = true`, passes `--private` in place of `--public`, under the trial's
own identity; Radicle 1.10 accepts a private repository's `pages` push and
`pages` rule the same way and records `"visibility": {"type": "private"}` in
its identity. `rad init` itself puts
`main` in the node's storage. A single `git push rad main pages` updates both
branches, while `git push --atomic rad main pages` is rejected because the
helper does not support atomic pushes. The works pushes `pages` separately with
`git push rad refs/heads/pages:refs/heads/pages`; it appears under Gazette's
delegate namespace. The works never moves the two references together:
delivery pushes `main` first, and a run that finds `main` pushed and `pages`
not pushes `pages`. Radicle 1.10 accepts the `pages` rule in the
`xyz.radicle.project` payload with the following command; a non-interactive
identity update requires a revision title and description:

```sh
rad id update --no-confirm --title 'Govern pages' \
  --description 'Allow the sole delegate to update pages.' \
  --payload xyz.radicle.project rules '{"refs/heads/pages": {"allow": {"delegates": {"threshold": 1}}}}'
```

A newsroom that has published nothing gets a record from the same import: a
founding commit, `Found the record of the paper`, holding the README without
its paragraph on imported editions and the statistics record with its
codebook, then the same registration and `pages` rule, with no `pages` commit
and no receipt. Each edition commit writes the README from the works' text,
naming the date of the newest `edition.json` marked `imported`, so the record
is the one source of that date.

Standards' findings enter the record in the folder of the story or brief
they checked, always as the file that read the published text, as the section
on standards findings and the box describes. A held or killed story's
findings stay in the newsroom with the story.

`schemas/` holds `source.schema.json`, `interview.schema.json` and
`notebook.schema.json`, the JSON Schema of the source record's four shapes,
the interview label and the notebook record. Every commit that writes the
README writes them beside it.

Patches and issues serve as pointers: a patch by the revision the reporter
read, an issue by the last operation the reporter read, each resolved at the
finish against the mirror's ref for that object, as the tip or an ancestor.
The source tool records a file in a checkout of a mirror as a pointer, a
patch or issue as a pointer when the role names its ids, and everything else
as a capture.

The export is an allow-list: it copies the named kinds of record and nothing
else, so a new kind of working file stays private until the design names it.

The works learns its own revision when it is built: from `GAZETTE_REVISION`
when the build sets it, or else from the checkout's `HEAD`. That revision is
the `works` of every notebook record and the `Works:` line of every release
message.

The checks: a commit whose parent is not the current tip of `main` is
refused. A release is built twice from the same three inputs, the `main`
commit, the works revision and the previous `pages` commit, and is committed
only when both builds agree and match any build already stored for the same
delivery. A carried page is the previous release's page through the carry
pass, which changes only its look links and its navigation to the notebooks,
the line at a story's foot and the line on a dated page that prints briefs,
and a new page that would overwrite a different carried file is refused. The
readback is byte for byte.

The edition notebook for briefs is at `/editions/<date>/notebook/`, and the
dated page links it with the line "How the briefs were reported" in its
footer.

**Still open.**

- The `_redirects` and `_headers` files for a future host that reads them, and
  the matching Caddy configuration for day one, which belongs to the guest's
  design. Few or none are needed, since every published address stays.
- How the import commit labels pre-repository editions in `edition.json` and
  the README.
- The restore proof's script and where its result is recorded.
- How a source record identifies a row of the statistics record: its file's
  path and the row's key fields, resolved to the edition's commit when the
  page is built.
- The interruption tests: a delivery stopped after each step of the contract
  resumes and ends with one edition, one release and one receipt.
- The size measurement: the imported site, a typical day's growth, and the
  figure the release manifest carries so that a host's limit is checked before
  a move, not discovered after it.
- The puller's form in the guest: how it learns of a new `pages` commit on
  Gazette's node, and how it switches the served path atomically.
- The Markdown rendering of articles, if any.

## Sources

Prior art read for this design:

- The Markup, "Show Your Work" series and two methodology pages: "How We
  Investigated Web Censorship in Schools" (2024) and "How We Assessed the
  Accuracy of Predictive Policing Software" (2023); its investigation
  repositories at github.com/the-markup; Julia Angwin, "Journalistic Lessons
  for the Algorithmic Age" (2023).
- Proof News, "A Letter From Our Founder" and the ingredients label on
  "Seeking Reliable Election Information? Don't Trust AI".
- PolitiFact, "The Principles of the Truth-O-Meter" and the sources list on
  its fact check of September 30, 2026; the International Fact-Checking
  Network's Code of Principles, commitments on sources, methodology and
  corrections.
- Jean-Claude Bradley on open notebook science (2006); PLOS data availability
  policy (2014); Bellingcat on archiving open-source material.
- The Trust Project's trust indicators and the Center for Media Engagement's
  experiment on footnotes in news stories.
- Radicle Pages help; git-pages; GitHub Pages publishing sources; Netlify
  deploy management.

Reference library, read for the delivery and repository decisions:

- *Platform Engineering for Architects*, Körbächer, Grabner and Lipsig, 2024;
  `platformengineeringforarchitects.epub`, sha256 `20cba576beed27df`;
  `OEBPS/Text/B31164_05.xhtml#_idParaDest-113`, "GitOps – Moving from pushing
  to pulling the desired state", and `#_idParaDest-116`, "Phase 3 – GitOps –
  keeping your desired deployment state", both read in full.
- *The Cloud DevOps Engineer's Guide*, Maior, 2026;
  `clouddevopsengineersguide.epub`, sha256 `1866f693794c484f`;
  `EPUB/Chapter_15.xhtml#h1_401`, "GitOps: The next evolution of CI/CD",
  through "Understanding GitOps limitations", read in full.
- *Building Microservices*, Newman, 2021; `buildingmicroservices2ndedition.epub`,
  sha256 `b5de62e5619677b0`; `OEBPS/ch07.html#idm45699528459648`, "Pattern:
  One Repository per Microservice", and `#idm45699528416944`, "Pattern:
  Monorepo", read in full; `OEBPS/ch05.html#a50-dry`, "DRY and the Perils of
  Code Reuse in a Microservice World", through "Client libraries", read in
  full.

The library has nothing on static-site publishing, signing-key custody or
plugin packaging; those parts rest on the Radicle, Pages and WeForge Method
documentation named above.
