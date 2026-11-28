# The copy desk

Draft. Sections 1 and 2 of the design are agreed in the brainstorm; the
sections after them are written here before they are put to the envoy.

Gazette's stories name things a reader could go and see, and print no way to
get there. The edition of November 28, 2026 ran “Escape Wheel puts seven
watch faces on the web as running code” without the site's address; the
reader's editor's memo on that edition says the page never says where to see
the faces. This change adds a copy desk, a seventh role that works between the
finish and the press, and has the press print the links it makes. The change
is complete when a day's edition is published with the copy desk working and
its stories linked.

## Decisions this design rests on

The operator decided, on November 28, 2026:

- The copy desk is a cheap-tier shift between the finish and the press.
  Reason: form is cheap work, kept apart from the finish's judgment.
- It handles form alone: links, captions, figures, and consistent names and
  numbers as surface form (spelling, capitals, how a number is written). It
  never changes what a story says. A factual discrepancy, such as two stories
  giving different figures, is reported and never resolved.
- The press renders links.
- The finish keeps its reader-oriented read-through. Reason: a read-through
  is judgment, which a form-only, cheap-tier shift cannot hold.
- A link points only to a source the story's reporting retained, the sources
  its notebook prints, or to one of Gazette's own pages. A thing named
  without a retained source stays unlinked. Reason: the copy desk then links
  only what has passed Gazette's checks, so the chain to standards stays
  whole and a cheap tier can do the work honestly.
- The copy desk's report goes to the reader's editor with the published
  edition, after the press, and enters the paper's record. Reason: the
  reader's editor already owns both remedies, a correction and a revised
  skill upstream; a discrepancy standards and the finish both missed will be
  rare while a cheap tier's false alarms will not; and form never holds the
  paper back. The accepted cost is that a real discrepancy is published and
  corrected openly the next day.

The envoy, speaking for the operator, answered in the brainstorm:

- This change builds the shift and its first mark, the link. Captions,
  figures and consistent names and numbers are a following change, which this
  design names and does not open.
- The copy desk never stops the paper.
- The copy desk is a seventh role, `copy-desk`, with its own binding and its
  own skills.
- A link is held as a mark beside the sealed article, not inside it and not
  as markup in its text.

## The shift's place in the day

The copy desk is the day's last role before the press. The clock runs it once
the edition is sealed and nothing of standards or the desk remains: after the
finish that makes up, after the closing check where the finish revised, and
after the make-up that follows a hold. It works the edition the press will
print, and the press follows it. The day's ten steps become eleven.

One shift covers the whole edition. It reads every article the press prints
that day: the lead, the long view, the stories under “Also today”, the briefs,
and each corrected story or brief the edition republishes, since a corrected
page is that day's printing. For each article it receives the text and, with
it, the addresses it may link to: the sources the article cites, each with the
name its notebook prints, and Gazette's own pages. It files each article's
marks through one tool and writes one note in prose.

The filing is complete when every article has marks filed, an empty filing
meaning the copy desk read the article and linked nothing, and the note is
written. An incomplete filing gets the one repair every shift gets. Whatever
then stands is what the press uses. Each article's marks are checked when
they are filed, so marks filed before a failure are sound, and an article
with none prints as sealed. The day never fails or waits for the copy desk:
a filing still incomplete after the repair, a harness that fails twice and a
shift that ran without its tool server each leave the day running. The day's
result names what the copy desk did not do, `gazette day` prints a line for
it on standard error, and the day exits as a published day does.

The role's name is `copy-desk`. The works finds a role's techniques by the
prefix `skills/<role>-`, so a name beginning `desk-` would be read as one of
the desk's techniques. Its binding is a table of its own in
`gazette/agents.toml`: Claude Haiku 5.5 in Claude Code at medium effort, the
plan confirming the model name the installed harness takes. Like every role
it receives the charter, the reader page, its skills and yesterday's memo.

## The mark

A link mark is the words to link, exactly as they stand in the article; the
address; and, only when the words occur more than once, which occurrence. The
copy desk files an article's marks together, and a later filing for the same
article replaces the earlier one.

The works finds the words in the article's running text, in reading order:
paragraphs, list items, the cells of a table's rows and figure captions. The
headline, the standfirst, headings inside the body, a table's column headers
and the disclosure sentence take no link. Without an occurrence the mark
lands on the first place the words appear, which is the house rule: a thing
is linked where the reader first meets it.

The tool refuses, with one sentence for each problem:

- words that are not in the article, or that begin or end inside a word;
- two marks that overlap;
- an address used twice in one article;
- an address outside the allowed set.

The allowed set is exact. It is the public address of a source that article
cites, as its notebook prints it, or one of Gazette's own pages: the page of
any story Gazette has published or is publishing that day, a brief's place on
its dated page, or an edition's page. An article never links to its own page.
On success the tool answers with each link as a reader would name it: the
words, and the source's name or the story's headline.

Once the filing is accepted, the works asks each distinct outside address
once whether it opens. An address that answers that there is no such page
(404 or 410), or whose host cannot be found, loses its links, and the words
print as they were. Any other answer keeps the link. The works gives the
reader's editor both lists: the links dropped and the addresses the check
could not settle. Gazette's own pages need no request, since the works knows
what the release holds. A day run from a capture asks nothing, since its
sources are served locally. The check is new: the works has never opened the
address a reporter records, and the notebook prints it unchecked.

A link adds no words. A full story's six hundred words and the count of the
front page are measured as before.

On the Escape Wheel story of November 28, 2026 the design gives: Escape Wheel
linked to escapewheel.org, Cupel to its own page there, wff_web to Patrick
Auld's README at the revision the reporter read, and “today's lead” to the
lead's page. Pujie stays plain and is named in the note: the reporting
retained no source for it. Panthera stays plain too: the only source cited
for it is its manifest file, a record about the face and not its page.

## The press, the pages and the record

The marks are sealed in a file of their own under the edition's candidate,
with its hash, when the copy desk's work is recorded. The sealed articles are
not rewritten: their bytes and hashes are the ones standards read. The press
verifies the marks against their hash as it verifies the edition, and a
release built twice from the same edition and marks is identical.

The renderer lays each link over its words wherever the article's text is
printed: on the story's page, on the front page and the dated edition page,
where the lead and the long view run in full and the briefs are told whole,
and in the block of a corrected story or brief. An outside address is printed
as the source records it. One of Gazette's own pages is printed as a path on
the site, so a trial's pages lead to the trial's site. Links take the color
the stylesheet already gives a link.

The press makes two kinds of link without the copy desk, since each names its
target already:

- under a table or figure, each source the source line names is linked to
  that source's public address;
- under the snapshot, the source line links to the address the statistics
  were read from.

The snapshot's line of prose takes no link in this change: it is not an
article and cites no sources.

In the record, a story's or brief's folder gains `marks.json`, the marks
printed with the article, beside `article.json` or `brief.json`. A correction
keeps the marks first published beside the article first published, under
`corrections/<date>/`. `schemas/` gains a schema for the file, and the
record's README says what it holds. `notebook.json` names the copy desk's
harness and model among the roles, and the notebook page prints it on its
Newsroom line. The copy desk's note enters the record at
`editions/<date>/copy-desk.md` with the edition.

The reader's editor receives one page, `copy desk report`, which the works
compiles: the copy desk's note as written, the links printed for each
article, the links the opening check dropped, the addresses it could not
settle, and whatever the copy desk left undone.

Editions already published stay as published. Pages carried forward keep
their content. The feed is unchanged.

## The craft

gazette-craft gains the copy desk's skills and changes four sentences
upstream of it.

- `skills/copy-desk/SKILL.md`, the shift: read each article as its reader
  will, link what a reader would go to, file each article's marks, and write
  the note: each thing a story names that could not be linked because the
  story cites no source that is that thing's own page, and any factual
  discrepancy met while reading, stated and left alone.
- `skills/copy-desk-link/SKILL.md`, the technique: what earns a link, which
  source is a thing's own page and which is only a record that mentions it,
  the words a link stands on (the thing's name or a story's headline, never
  an address and never “here”), and how many links a page carries before
  they stop helping. Its examples come from real journalism and from
  Gazette's own editions, the Escape Wheel story among them.
- `desk-finish` stops telling the desk to give an address in plain words or
  leave it to the sources. It says the press prints text as written, so no
  markup goes in it, and that the copy desk links a name to the source the
  story cites for it.
- The writer's shift says: where a story introduces a thing a reader can go
  and see, cite the source that is that thing's own page in that passage.
- The reporter's and the observer's shifts say: record, as a source, the own
  page of each thing the story will name that a reader can go to. This is the
  upstream repair the operator's decision allows: the copy desk links only
  what the reporting retained, so the reporting retains what a reader would
  go to.
- The reader's editor's shift names the copy desk report among what it reads.

In the works, the documents that count the roles say seven: the README, the
newsroom design and the newspaper design, with the day's steps, the prompts,
the result and recovery described in operations. The charter does not count
the roles and is unchanged.

## Where the following change attaches

Captions, figures and consistent names and numbers are a following change,
which the operator opens. It attaches here without moving anything: further
kinds of mark in the same filing, each checked by the works as the link is,
and further lines in the same note. A mark that changes surface form would
need a check that the words say the same thing once case, spacing,
punctuation and the style of a number are set aside; that check is the
following change's to design.

## Proof

The mark's checks, the laying of links over text, the sealing, the record's
files and the clock's order are proved by tests that launch no confined
harness. The compute host that `cargo` runs on from Babbie has no `bwrap`, so
the tests that confine a harness cannot reach a result there; this change's
tests of the copy desk's rules are written to need no confinement, and the
rendering tests pass on that host. The shift's run through a harness, its
repair and its failure paths are proved by the tests that confine a harness,
on a host that has `bwrap`, and then by a trial day from a capture, whose
edition is read for its links.

The fixture edition that `write_a_preview` prints carries links, so a change
to their look can be seen in both color schemes and at phone width.

The decisive proof is the first live edition with the copy desk working, read
as a stranger would read it: whether each link leads where its words promise,
and whether the story's subject can be reached from its first mention.

## Delivery

Two parts, neither repository a rig, so both are worked in the city's scope.

1. gazette-craft: the copy desk's two skills and the changed sentences. It
   merges first. A works that has no copy-desk role reads none of the new
   skills.
2. gazette-works, the home: the role and its binding, the clock's step, the
   tool and its checks, the opening check, the sealing, the renderer, the
   record's files and schema, the notebook's Newsroom line, the reader's
   editor's report, the day's result, and the documents. A works that reaches
   the newsroom before the craft holds the copy desk's skills runs a copy
   desk that cannot start, which leaves the day running and the edition
   unlinked.

The configuration gains no key.

## Not in this change

The paper's editorial line and what it chooses to report; the finish's
read-through; the front page's “Continue reading” link; captions, figures and
consistent names and numbers; links in editions already published.

## Answered from silence

Answers the envoy gave that no decision, standing decision or principle of
the operator's covers:

- That captions, figures and consistent names and numbers are a separate,
  following change. The brief's wording that the rest follows later was the
  liaison's. Reason: the brief makes the linked edition the outcome, and the
  other three touch a story's text in a way links do not.
- That the snapshot's source line links to the address the statistics were
  read from. The operator's decision names a story's retained sources and
  Gazette's own pages, and this address is neither. Reason: the decision's
  reason is that a link points only to what has passed Gazette's own
  reading; the statistics' address is the source the works itself read for
  the snapshot, and the press makes the link with no judgment, so the reason
  holds.
