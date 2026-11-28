# The copy desk

**Slug:** `copy-desk`. **Home:** gazette-works, with the journalism in
gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`).
**Date:** 2026-11-28. **Status:** designed in an envoy brainstorm, the
liaison in the operator's chair. Approved by the liaison as envoy on
November 28, 2026, after its reviews, under the operator's standing decision
of November 27, 2026 on the approval of an envoy brainstorm's finished spec.

Gazette's stories name things a reader could go and see, and print no way to
get there. This design adds a copy desk, a seventh role that works between
the finish and the press, and has the press print the links it makes. The
copy desk files each link as a mark beside the article, the works checks
every mark, and the copy desk can change no word of any story.

## Intent

A reader who meets a project, a document or an earlier story in Gazette's
pages should be able to go to it from the words that name it. The copy desk
gives the paper that with links alone, under three rules. They are stated
here once, and the rest of the design says how each is held.

1. **No word of a story changes.** The copy desk files marks beside the
   sealed article and never the article. Its step rewrites no sealed file:
   the press prints from the edition the finish sealed, and each article the
   record keeps is the file the finish sealed, hash for hash. The record's
   own `edition.json` is the public form the press already writes from the
   sealed edition, and is unchanged by this design.
2. **A link leads only to a source its article cites or to one of Gazette's
   own pages.** The set is exact, the works holds it, and a plausible
   address outside it is refused. A thing the reporting retained no source
   for stays plain, and the copy desk says so.
3. **The copy desk never stops the press.** No failure of its step, and
   nothing it reports, delays an edition, fails a day or sends a story back.

## Why

The edition of November 28, 2026 ran “Escape Wheel puts seven watch faces on
the web as running code”. The story names Escape Wheel, Cupel, Panthera,
wff_web, Pujie and “today's lead”, and links none of them. Its notebook
lists twenty sources, each with its public address, the first of them
`https://escapewheel.org/`. The reader's editor's memo on that edition says
of the story: “The page never says where to see them.”

The page could not have said it well. The article's texts are plain, the
renderer escapes them, and the finish's skill tells the desk that “the press
prints text as it stands, brackets, asterisks and link markup included, so
give an address in plain words or leave it to the sources”.

The addresses are already in the record. A placed story's sources are the
descriptors its article cites; standards checks the page against them; the
notebook prints each with its address. What is missing is the last step from
the words on the page to an address the paper already holds.

## The operator's decisions

The operator decided these on November 28, 2026. The reasons are theirs.

- **The copy desk is a cheap-tier shift between the finish and the press.**
  Reason: form is cheap work, kept apart from the finish's judgment.
- **It handles form alone and never changes what a story says.** Form is
  links, captions, figures, and consistent names and numbers as surface form:
  spelling, capitals, how a number is written. A factual discrepancy, such as
  two stories giving different figures, is not form: the copy desk reports it
  and never resolves it.
- **The press renders links.**
- **The finish keeps its reader-oriented read-through.** Reason: a
  read-through is judgment, which a form-only, cheap-tier shift cannot hold.
- **A link points only to a source the story's reporting already retained,
  its notebook's sources, or to one of Gazette's own pages.** A thing named
  without a retained source stays unlinked. Reason: the copy desk then links
  only what has passed Gazette's checks, so the chain to standards stays
  whole and a cheap tier can do the work honestly. Where the gap is upstream,
  the design may have the reporting retain a source.
- **The copy desk's report goes to the reader's editor with the published
  edition, after the press, and enters the paper's record beside the
  edition.** Nothing the copy desk writes delays or changes the edition.
  Reason: the reader's editor already owns both remedies, a correction and a
  revised skill upstream; a discrepancy standards and the finish both missed
  will be rare, while a cheap tier's false alarms will not; and form never
  holds the paper back. The accepted cost: a real discrepancy is published
  and corrected openly the next day.
- **Which page a link's words name is the copy desk's judgment, under two
  guards.** The operator read the design's account of this, under [What the
  works holds, and what it leaves to
  judgment](#what-the-works-holds-and-what-it-leaves-to-judgment), and
  decided that it stands: a link's words are a name or a headline and never
  a clause, and a link to a source its own passage does not cite is marked
  in the report. Reason: the narrower rule, a link only to a source its own
  passage cites, loses the link where the reader first meets a thing and
  still does not prevent a wrong source within one passage, while the guards
  keep a link an assertion of identity and put the riskier links before the
  reader's editor at no cost to the reader.

The liaison, as the operator's envoy, answered these in the brainstorm from
the decisions above:

- **The copy desk never stops the paper.** A sealed edition has passed every
  judgment the paper makes, so form must not hold it back. This follows the
  paper's own rule for a failed correction.
- **The copy desk is a seventh role.** A role is the works' own means of
  keeping one kind of work apart: its model, its skills and its name.
- **A link is held as a mark beside the sealed article.** That the copy desk
  cannot change a word of a story is then true by the shape of its filing,
  and needs no comparison after the fact. What a link itself tells the
  reader is under [What the works holds, and what it leaves to
  judgment](#what-the-works-holds-and-what-it-leaves-to-judgment).

Two further answers of the envoy's rest on no decision of the operator's.
They are under [Answered from silence](#answered-from-silence).

## Goals

Within the three rules of the [Intent](#intent):

- Every article the press prints on a day, a corrected one included, can
  carry links in its running text.
- The copy desk runs on a cheap-tier model from skills of its own.
- The reader's editor learns, the same day, what the copy desk could not link
  and any clear contradiction it happened to see.
- The reporting retains, as a source, the page of each thing a story will
  name that a reader can go to, so the copy desk has it to link.

## Non-goals

- Captions, figures and consistent names and numbers. They are a following
  change, which the operator opens.
- Links in editions already published. A published edition changes only by
  correction.
- The paper's editorial line and what it chooses to report.
- The finish's read-through.
- The front page's “Continue reading” link.
- A link in a headline, a standfirst or the snapshot's line of prose.

## Anti-goals

Each rule of the Intent names what it refuses. Two shapes of the work are
refused besides:

- **A copy desk that rewrites the article.** A shift that files the article
  again, even to add three links, makes every sentence something a cheap
  model can change and the works must compare.
- **Markup in the text.** Brackets that print as written today would become
  syntax in every text of the paper, and a link written upstream would reach
  the page with nobody checking where it leads.

## Constraints

- The craft holds that the page prints only text standards has read, and the
  closing check reads every revision of the finish. The copy desk comes after
  both and leaves the text alone. The finish seals each article in the
  works' canonical form of the file standards read: the same texts, written
  out again. This design keeps what the finish sealed and claims nothing
  more about bytes than that.
- The works' rule that a day is finished by the works that claimed it holds:
  the copy desk's step reaches a newsroom between days.
- The form of a filing belongs to the works and its judgment to the craft.
  No skill states the shape of the copy desk's filing.
- A role's techniques are found by the prefix `skills/<role>-`. The role is
  named `copy-desk`; a name beginning `desk-` would be read as one of the
  desk's techniques.
- The configuration gains no key.
- Public text is in American English.

## Approaches

- **A. Marks beside the sealed article (chosen).** The copy desk files marks
  through a tool: the words to link and the address. The works checks each
  mark as it is filed and again when the step settles. The sealed article
  is never rewritten, the marks are sealed in a file of their own, and the
  press lays them over the text. The writers' and the desk's tools stay as
  they are, and later form work attaches as further kinds of mark. Its cost
  is one more small file for each story in the record and a renderer that
  lays marks over text.
- **B. Links inside the article.** The article's type gains a list of links
  on each text; the copy desk files each article again, whole, and the works
  compares every text with the sealed one. One file holds all the page
  prints, but a cheap model's slip in any sentence becomes a refusal and a
  repair, the article standards read and the article printed are different
  bytes, and every other shift's filing shows a field only the copy desk may
  fill.
- **C. Markup in the text.** Rejected for the reasons in the anti-goals.

## Design

### The shift's place in the day

The copy desk is the day's last role before the press. The clock runs it once
the edition is sealed and nothing of standards or the desk remains: after the
finish that makes up, after the closing check where that finish revised, and
after the make-up that follows a hold. It works the edition the press will
print, and the press follows it. The day's ten steps become eleven.

One shift covers the whole edition. It reads every article the press prints
that day: the lead, the long view, the stories under “Also today”, the
briefs, and each corrected story or brief the edition republishes, since a
corrected page is that day's printing.

Like every role, the copy desk receives the charter, the reader page, its
skills and yesterday's memo, so the reader's editor can speak to it. Its
concrete paths are two kinds of page, which the works compiles:

- for each article, a page headed by the article's key, holding the
  article's running text in reading order, character for character as the
  marks will be matched against it, and under it the addresses that article
  may link to among its sources: each source the article cites, by the name
  its notebook prints, with its public address;
- one page of Gazette's own pages: the stories and briefs of the day's
  edition in their places, then the stories, briefs and editions of a recent
  window of days, each with its headline, its date and its path on the site.

The page of Gazette's own pages lists a window and not everything Gazette
has published, since that list grows without end and the copy desk reads it
whole. The allowed set is not narrowed with it: an older page the copy desk
names by its path is accepted. The plan sets the window's length.

It files each article's marks through one tool and writes one note in prose.

The role's binding is a table of its own in `gazette/agents.toml`: Claude
Haiku 5.5 in Claude Code at medium effort. The plan confirms the model name
the installed harness takes. The role runs under the same confinement as
every other.

### The mark

A link mark is three things: the words to link, exactly as they stand in the
article; the address; and, only when the words occur more than once, which
occurrence. The copy desk files an article's marks together, naming the
article by its key. Every article has one key of one kind, a story, a brief
and a corrected page alike, and the article's compiled page prints it at its
head. A later filing for the same article replaces the earlier one. An empty
filing says the copy desk read the article and linked nothing.

The article's running text is its paragraphs, its list items, the cells of
its tables' rows and its figure captions, each a text of its own, taken in
reading order. The headline, the standfirst, headings inside the body, a
table's column headers and the disclosure sentence take no link. A mark's
words lie within one text: a link never runs from one paragraph, item, cell
or caption into the next. Matching is exact and case-sensitive, against the
characters the article holds and its compiled page prints, a curly
apostrophe included. A match is whole at both ends: it neither begins nor
ends inside a word, with a letter or a digit on the other side. Only whole
matches count as occurrences, and they are counted through the texts in
reading order. Without an occurrence the mark lands on the first place the
words appear, which is the house rule: a thing is linked where the reader
first meets it.

A link's words are a name or a headline, never a clause. The operator
decided this on November 28, 2026, as a guard on the copy desk's judgment:
the works refuses words that run across the end of a sentence. How the works
tells a sentence's end is the plan's, tested against the names and headlines
in Gazette's published editions so that it refuses none of them. A ceiling
on the number of words is added only if it survives the same test.

The tool answers at once. It refuses, with one sentence for each problem:

- words with no whole match in the article's running text;
- words that run across the end of a sentence;
- an occurrence the article does not have;
- two marks that overlap;
- an address that two marks of one article share;
- an address outside the allowed set.

The allowed set is exact:

- the public address of a source that article cites, as its notebook prints
  it;
- the page of a story Gazette has published, or publishes that day in a
  place that gives it a page;
- a brief's place on its dated page, for a brief Gazette has published or
  publishes that day;
- the page of an edition Gazette has published, or of the day's edition.

An address is matched exactly against the set, character for character. One
of Gazette's own pages is a path on the site in every place this design
names it: on the compiled page, in the allowed set, in the tool, in the
sealed marks and in the printed link.

An article never links to its own page. A story the day's makeup held or
folded has no page to link to.

On success the tool answers with each link as a reader would name it: the
words, and the source's name or the story's headline. It names the articles
that still have no filing.

A link adds no words. A full story's six hundred words and the count of the
front page are measured as before.

On the Escape Wheel story of November 28, 2026 the design gives: Escape Wheel
linked to `https://escapewheel.org/`, Cupel to its own page there, wff_web
to Patrick Auld's README at the revision the reporter read, and “today's
lead” to the lead's page. Pujie stays plain and is named in the note, since
the story cites no source for it. Panthera stays plain too: the only source
cited for it is its manifest file, a record about the face and not its page.

### When a filing is complete, and when it is not

The filing is complete when every article of the edition has marks filed and
the note is written; a copy desk with nothing to report writes an empty note.
An incomplete filing gets the one repair every shift gets, naming each
article with no filing. A harness that exits without finishing is relaunched
once with the same prompt, as for every shift.

Whatever stands after that is what the works settles the step with, and the
works trusts none of it unread. The tool runs inside the role's confinement
and its saved filings lie where the role can write, so the tool's answer is
the copy desk's guide and not the works' proof. When the step settles,
however it ended, the works itself, outside the confinement, reads each
article's filing and puts every mark through every check above again. A
mark that passes is printed. A mark that fails is dropped and named in the
report. An article with no filing prints as sealed. Marks filed before a
failure are therefore printed because the works checked them, and for no
other reason.

The filing that stands for an article is the latest one the works can read.
A filing that cannot be read counts as no filing, so a second attempt
stopped in the middle of writing never displaces a good filing of the
first: the works falls back to the latest readable filing from an earlier
attempt.

**The copy desk never stops the press.** This is one rule and not a list of
cases. Any error in the copy desk's step or in the opening check settles
the step with the marks that pass, down to none, records why in the day's
result and in the report, and leaves the press next. A missing skill, a bad
binding, a shift without its tool server, a filing still incomplete after
its repair, a second failure of the harness, a filing that cannot be read,
a failure of the opening check and anything nobody foresaw all end the same
way. The plan proves the rule at the step's boundary, where every error of
the step arrives, and not case by case.

Time is under the same rule. The step as a whole has a time limit of thirty
minutes, counted from its first launch and kept in the day's record, and
each attempt has a limit of its own inside it, short enough that a first
attempt that hangs is stopped with room left for its one relaunch. When
either runs out, the works stops the attempt, as it stops a harness on a
signal; when the step's runs out, it settles the step with what stands. A
rerun of the day that finds the step's limit passed does the same, so a
copy desk that hangs, or a process that outlives an interrupted run, cannot
hold the press. The plan sets the attempt's limit. No other shift has such
limits today.

The day's result gains a field that names what the copy desk's step and the
opening check did not do and why, absent when both ran whole. `gazette day`
prints one `gazette:` line for it on standard error, on the run that closed
the day and on every rerun for the date, and exits as a published day does,
with 0.

Within the limits, interruption and recovery follow the rules every shift
has: a live saved process prevents a second launch, a settled process with a
usable filing is accepted, and an attempt without exit facts runs again in a
fresh attempt directory.

### Whether an address opens

Once the copy desk's step is settled, and before its marks are sealed, the
works asks each distinct outside address the day's pages would link whether
it opens: the address of every mark that passed, and the address of every
source a source line names under a table or a figure. It asks each once,
following redirects, within a time limit for each address and a bound on
the whole run.

The works first sends the light request, HEAD, which asks for no page. An
address whose light request brings anything but a success is asked again
with an ordinary GET, of which the works reads the status and no more of
the body than that needs. Only the outcome of the ordinary request can cost
a link, so a server that refuses the light request never loses one for it.

- An address that answers that there is no such page, with status 404 or
  410, or whose host cannot be found, is linked nowhere on the day's pages:
  a mark on it is dropped and its words print as they were, and a source
  line names that source in plain text.
- Any other answer keeps the link: a success, a refusal to an automated
  client, a server's error or no answer in time. An address the check has
  not reached when the run's bound passes keeps its link too. The works
  lists each address it could not settle.

Gazette's own pages need no request: the works knows which stories, briefs
and editions the release holds. A day run from a capture asks nothing, since
its sources are served locally.

The check is made once for a day, whether or not the copy desk filed
anything, and a resumed day reads its saved result. A check that fails as a
whole drops nothing: every link is kept, and the day's result and the
report say the check did not run. The statistics' address is not asked: the
collector read it that day. The check is new work: the works has never
opened the address a reporter records, and the notebook prints that address
unchecked, as it will go on doing.

### Sealing and the press

The marks the press will print, with the addresses the opening check found
dead, are sealed in a file of their own beside the edition's candidate, with
its hash in the day's record, when the copy desk's step is recorded.

The press reads the marks through that hash. A mark that does not match the
sealed article it names is not printed, and the day's result says so. A
release built twice from the same edition and marks is identical, as delivery
requires.

### The pages

The renderer lays each link over its words wherever the article's running
text is printed:

- on the story's page;
- on the front page and the dated edition page, where the lead and the long
  view run in full and each brief is told whole;
- in the block of a corrected story or brief on the dated page that printed
  it.

A teaser carries no marks, on the front page under “Also today” or in a
corrected story's block on a dated page: it prints a headline and a
standfirst, which take no link, and its story's page carries the links.

An outside address is printed as the source records it. One of Gazette's own
pages is printed as a path on the site, so a trial's pages lead to the
trial's site. A link takes the color the stylesheet already gives a link,
and the look needs no change.

The press makes two kinds of link by itself, since each already names its
target and needs no judgment:

- under a table or a figure, each source the source line names is linked to
  that source's public address, unless the opening check found the address
  dead;
- under the snapshot, the source line is linked to the address the
  statistics were read from.

The snapshot's own line of prose takes no link: it is not an article and
cites no sources.

Pages carried forward keep the content they were published with. The feed is
unchanged.

### The record

A story's folder in the record gains `marks.json`, the marks printed with
the article, beside `article.json`; a brief's gains it beside `brief.json`.
The file is written when the copy desk filed for the article, an empty
filing included, and is absent for an article it left undone and for every
edition published before the copy desk. On a correction the marks first
published are kept beside the article first published, under
`corrections/<date>/`, and the marks filed for the corrected article become
the live ones beside it. `schemas/` gains a schema for the file, and the
record's README says what it holds, so a clone can rebuild a page as the
site shows it.

`notebook.json` names the copy desk's harness and model among the roles
whose work entered the story, and the notebook page prints the copy desk on
its Newsroom line with the other roles.

The copy desk's report enters the record with the edition, at
`editions/<date>/copy-desk.md`: the page the reader's editor receives, whole.

### The report

The works compiles one page, the copy desk report, from the copy desk's note
and its own saved results, so a rerun compiles the same page:

- the copy desk's note as written;
- the links printed in each article, each with its words and where it
  leads, and each marked cross-passage where it leads to a source that the
  passage holding its words does not cite;
- the marks the works dropped when it settled the step, each with the check
  it failed;
- the links the opening check dropped, and the addresses it could not
  settle;
- whatever the copy desk left undone, and why.

The reader's editor receives it as `copy desk report`, and the record holds
the same page, so what the paper's record says of the copy desk's day is
what the reader's editor read.

The reader's editor owns what follows: a correction notice where the report
shows a published error, a revised skill where a gap is upstream, and a word
in the memo to the copy desk itself. The reader's editor can revise the copy
desk's skills as it revises any role's.

### What the works holds, and what it leaves to judgment

The works holds the first two rules of the Intent, and that a link stands
only in running text. No filing can get past them. Every address in the
allowed set is a source standards checked that story against or a page
Gazette itself published.

Which of those addresses belongs to which words is the copy desk's judgment,
and a link says something: that these words name that page. A story that
cites two projects' pages could have one project's name linked to the
other's page, and every check would pass. The design does not pretend
otherwise. It bounds the harm, since the worst link still leads to a page
the story's own reporting retained or a page Gazette itself published, and
it puts every link before the reader's editor the same day, in the report,
each with its words and where it leads. A link that misleads is a published
error, and the reader's editor files a correction notice for it as for any
other; the corrected page is marked again by the copy desk of the day that
publishes it.

This is how the design reads the operator's principle that the copy desk
never changes what a story says. For the story's words the principle holds
without exception, by the shape of the filing. A link is the form work the
operator gave the copy desk to do, on the ground that links to retained
sources are work a cheap tier can do honestly. For the link the principle
is held by a rule as far as a rule reaches, the allowed set, and past that
by the copy desk's skill and the reader's editor's reading of every link.
The copy desk is answerable for one question of fact and no other: whether
the words it links name the page it links them to.

The operator read this on November 28, 2026 and decided that it stands,
with two guards. A link's words are a name or a headline and never a
clause, which the works holds by refusing words that run across a
sentence's end. And a link whose source the passage holding its words does
not cite is marked cross-passage in the report, so the reader's editor sees
at once which links standards did not read that passage against. Nothing is
blocked by the second guard.

### The craft

gazette-craft gains the copy desk's two skills and changes a few sentences
upstream of it.

- **`skills/copy-desk/SKILL.md`, the shift.** Read each article as its reader
  will. Link what a reader would go to. File each article's marks. Write the
  note: each thing a story names that could not be linked because the story
  cites no source that is that thing's own page, and any clear contradiction
  the copy desk happens to see while reading, stated and left alone. The
  copy desk does not audit facts or go looking for discrepancies; that is
  standards' work, done before it.
- **`skills/copy-desk-link/SKILL.md`, the technique.** What earns a link: a
  thing a reader can go and see, such as the subject's own site, a project,
  a document, a proposal, a release, an earlier Gazette story the text
  names, or the day's companion story. Which source is a thing's own page
  and which is only a record that mentions it, taught by pairs: wff_web's
  README, which is that project's own page, against Panthera's manifest
  file, which is a record about the face, and like pairs from other
  editions. The words a link stands on: the thing's name or a story's
  headline, never an address and never “here”, so a reader knows what to
  expect before following it. How many links a
  page carries before they stop helping. The skill gives the reason for
  each rule, from the two published guides under [Sources](#sources): a
  reader decides from a link's words whether to follow it, and a page with
  too many links hides the ones that help. Its examples come from real
  journalism and from Gazette's own editions, the Escape Wheel story among
  them, as the craft's rules require.
- **`desk-finish`** stops telling the desk to give an address in plain words
  or leave it to the sources. It says that the press prints text as written,
  so no markup goes in it, and that the copy desk links a name to the source
  the story cites for it.
- **The writer's shift** says: where a story introduces a thing a reader can
  go and see, cite the source that is that thing's own page, in that passage.
- **The reporter's and the observer's shifts** say: record, as a source, the
  own page of each thing the story will name that a reader can go to.
- **The reader's editor's shift** names the copy desk report among what it
  reads.

The reporter's, observer's and writer's sentences are the upstream repair the
operator's decision allows. The design takes it up now and does not leave it
to the reader's editor's memos, because the first linked editions would
otherwise link only what a reporter happened to retain, and Pujie in the
Escape Wheel story shows the gap is ordinary. Its cost is a few more sources
for the reporter to record and standards to see listed. Such a source is
evidence too: a thing's own page shows what the thing is, which the story
says when it introduces it.

### The works' documents

The documents that describe the paper say what is so after this change:

- `README.md`: seven roles; the copy desk's tool among the tools; that an
  article's running text can carry links.
- `docs/gazette-newsroom-design.md`: the copy desk in the table of roles;
  the day's eleven steps; what the code does for the copy desk's step.
- `docs/gazette-design.md`: links in the edition and on its pages; which
  addresses a link may have.
- `docs/operations.md`: the result's new field, the line on standard error,
  recovery, the record's new files, and the binding.
- The record's README, as above.

Two passages in those documents are stale today and are corrected in the
same rewriting, since the change rewrites the paragraphs around them:
`docs/gazette-design.md` describes a Sources link and a page at
`/stories/<story-id>/sources/`, where the press publishes each story's
notebook at `/stories/<story-id>/notebook/`; and
`docs/gazette-newsroom-design.md` says in one place that the mailroom
composes five prompt sections, where there are six.

The charter counts no roles and is unchanged.

### Where the following change attaches

Captions, figures and consistent names and numbers attach here without
moving anything: further kinds of mark in the same filing, each checked by
the works as the link is, and further lines in the same note. A mark that
changes surface form would need a check that the words say the same thing
once case, spacing, punctuation and the style of a number are set aside.
That check is the following change's to design.

## Proof

Three layers.

**The rules.** The mark's checks, the works' second reading of every filing
and its fall back to the latest readable one, the laying of links over
text, the opening check's rule, the sealing, the record's files and the
clock's order are proved by tests that launch no confined harness. So is
the rule that the copy desk never stops the press: an error of a kind no
case names, put in at the step's boundary, leaves the press next and its
reason in the day's result. `cargo` run from Babbie
lands on a compute host that has no `bwrap`, so the works' tests that confine
a harness cannot reach a result there, while the rendering tests pass. This
change's tests of the copy desk's rules and of the press are written to need
no confinement, so the press's change is proved on the host the city has.

**The shift.** The copy desk's run through a harness, its one repair, its
time limits and its ways of failing without stopping the day are proved by
tests that confine a harness, which need a host with `bwrap`. Until the
compute host has it, those tests run where `bwrap` is, and are not counted
as passed on the compute host.

**The journalism.** A trial day from a capture, run on a build of this
change's branch before the works part merges, since the Gazette guest adopts
`main` between days. Its edition is read for its links. Then the first live
edition with the copy desk working, read as under
[Completion](#completion). The fixture edition that `write_a_preview` prints
carries links, so their look can be seen in both color schemes and at phone
width.

## The parts, in order

Neither repository is a rig, so both parts are worked in the city's scope.

1. **gazette-craft.** The copy desk's two skills and the changed sentences,
   as a patch based on Gazette's `main` and merged onto it. It merges first
   and reaches the paper at the next day's start. A works with no
   `copy-desk` role passes over the new skills: it reads a role's skills by
   the role's name and skips every other directory. From that day the
   reporting retains the pages a reader would go to, before the copy desk
   exists to link them.
2. **gazette-works.** The role and its binding; the clock's step; the pages
   the works compiles for the shift; the tool and its checks; the opening
   check; the sealing; the renderer; the press's own two kinds of link; the
   record's files and schema; the notebook's Newsroom line; the reader's
   editor's report; the day's result; and the documents. It merges second,
   after its trial day, and the Gazette guest adopts it between days.

If the order slips and the works arrives first, the copy desk has no skill
to start from, the day runs on and the edition goes out unlinked.

Nothing here binds another WeForge repository, so no record in
weforge-commons is proposed.

## Completion

The change is complete when both parts have merged with their checks
passing, as far as [Proof](#proof) says each can be run, and a live edition
has been published with the copy desk's filing complete and its stories
linked.

That edition is read as a stranger reads it, and the reading is recorded in
`docs/evidence/copy-desk.md` with each link listed: the words, where it
leads and what the reader finds there. The conditions:

- every link opens, and leads to the thing its words name;
- each full story whose subject has a page of its own among the sources the
  story cites links that page where its running text first names the
  subject;
- each other Gazette story that an article's running text names, by its
  headline or as the day's lead or long view, is linked to that story where
  the running text first names it;
- every article in the record is the file the finish sealed, hash for hash;
- the copy desk report reached the reader's editor, and the same page is in
  the record beside the edition.

A condition the edition fails that the works could have held is repaired
before the change closes. One that is the copy desk's judgment goes to its
skills, by the reader's editor's memo or a patch to the craft, and does not
reopen the works.

## Answered from silence

Answers the envoy gave in the brainstorm that no decision, standing decision
or principle of the operator's covers. The operator read them on November
28, 2026 and approved both as written.

- **Captions, figures and consistent names and numbers are a separate,
  following change, which this design names and does not open.** No decision
  of the operator's says the other three kinds of form work are a separate
  change; the brief's words that the rest follows later were the liaison's.
  Reason: the brief makes the linked edition the outcome, and the other
  three touch a story's text in a way links do not, which raises the
  question of standards' last read that links avoid.
- **The snapshot's source line links to the address the statistics were read
  from.** The operator's decision names a story's retained sources and
  Gazette's own pages, and this address is neither. Reason: the decision's
  reason is that a link points only to what has passed Gazette's own
  reading; the statistics' address is the source the works itself read for
  the snapshot, and the press makes the link with no judgment, so the reason
  holds.

## Calls made in the writing

These were settled in writing the design and in applying its reviews, read
by the envoy, and are the operator's to overrule:

- On a failure the press prints the marks the works had already accepted,
  where the envoy's first answer had the edition print with none. Each
  accepted mark passed the same check either way.
- The copy desk is bound to Claude Haiku 5.5 at medium effort.
- A mark names words and an address, and lands on the first place the words
  appear unless it names an occurrence.
- An address is used once in an article, a link stands only in running
  text, and a link lies within one paragraph, item, cell or caption.
- A link may lead to any source its article cites, not only to those the
  passage holding the words cites. The narrower rule would tie each link to
  the sources standards read that passage against, and would leave a thing
  unlinked wherever its page is cited further down. The operator decided on
  November 28, 2026 that the wider rule stands, with such a link marked
  cross-passage in the report.
- The copy desk's step has a time limit of thirty minutes, with a limit for
  each attempt inside it, and the works checks every mark again itself when
  the step settles, reading the latest filing it can read.
- The copy desk's page of Gazette's own pages lists a recent window, while
  the allowed set holds every page Gazette has published.
- Every article has one key of one kind, printed on its compiled page.
- The opening check sends the light request first, and only the answer to
  an ordinary request can cost a link.
- The record holds the compiled report, the copy desk's note within it.
- The opening check drops a link only on 404, 410 or a host that cannot be
  found, keeps it on every other answer, and governs the press's own
  source-line links as it governs the copy desk's.
- The press links the source lines under tables and figures by itself.
- The copy desk works corrected pages with the rest of the edition.
- The reporter, the observer and the writer are told now to retain and cite
  a thing's own page.
- A trial day precedes the works part's merge.
- The two stale passages in the works' documents are corrected in this
  change.
- The names: the role `copy-desk`, the file `marks.json`, the report at
  `editions/<date>/copy-desk.md` and the reader's editor's
  `copy desk report`.

## Later designs

- Captions, figures and consistent names and numbers: the following change,
  the operator's to open. A week of linked editions and their memos will
  show which faults of form occur.
- A link in the snapshot's line of prose, should the observer's line come to
  name things a reader would go to.
- Checking, when a source is recorded, that its public address opens, so a
  mistyped address is caught by the reporter who typed it, and the notebook
  prints no address the works knows to be dead.
- A time limit for every shift. This design gives one to the copy desk
  alone.
- A lookup by which the copy desk finds a page of Gazette's older than the
  window its page lists.

## Left to the builder

- The tool's name, the types behind the mark and the sealed file, and the
  field the day's result gains.
- How the clock records the copy desk's step so that a failed copy desk
  still leaves the press next, and how a resumed day reads it.
- The layout of the pages compiled for the shift, within what this design
  says they hold, and the sentence that introduces each.
- The opening check's time limit for each address, the bound on its whole
  run and how many redirects it follows.
- The limit for each attempt inside the step's thirty minutes, how the
  works stops a copy desk at a limit, and how the limits are kept across an
  interrupted run.
- The length of the window of Gazette's own pages the copy desk is shown.
- How the works tells a sentence's end, and whether a ceiling on a link's
  words survives the test against Gazette's names and headlines.
- The form of an article's key.
- The markup of a link, and which preview command, if any, takes marks.
- The fake harness's modes for the copy desk, and which tests change.
- The wording of every skill and the examples in the linking technique.
- Where the trial day runs, and how its reading is recorded.

## Sources

Read in full unless marked.

- gazette-works: `README.md`, `docs/gazette-design.md`,
  `docs/gazette-newsroom-design.md`, `docs/operations.md`; the article type,
  the renderer, the day's clock, the press step, the sealing, the role
  bindings and the record's README, in the source.
- gazette-craft: the charter, the reader page and the skills of the desk,
  standards, the writer, the reporter, the observer and the reader's editor.
- The edition of November 28, 2026 as published: its front page, “Escape
  Wheel puts seven watch faces on the web as running code” and that story's
  notebook, with the reader's editor's passage on it.
- W3C, *Understanding Success Criterion 2.4.4: Link Purpose (In Context)*,
  WCAG 2.2: the criterion and its Intent, read through a fetched rendering.
  It supports the rule that a link stands on the thing's name.
- Wikipedia, *Manual of Style/Linking*: the passages on overlinking,
  repeated links and link clarity, read through a fetched rendering of the
  page's first 100,000 characters. It supports one link for an address, at
  the first mention.
- The pentaxis93 reference library (`rad:z3CKpnsm2h5Vp9QC15NMWMfdTUVTS`),
  searched and holding nothing on copy editing or linking.

The link skill carries the reasoning of the last two for the copy desk,
which is where a reader of it works.
