# Measure the news against the reader

## Intent

The newsroom decides what is new by what its reader already knows, and it
decides what matters by what its reader follows. For every candidate story
the observer answers three questions apart: what changed in the world; what
Gazette has already told its readers about it, so the story is an
introduction, a follow-up or a development that overturns an earlier account;
and what makes the event significant to a reader who follows the agentic
internet, what it enables, demonstrates, complicates or calls into question.
The observer reads the week's wider news before filing, so the third answer
has something to stand on. The desk tests those answers and writes the
headline from them. The writer tells an introduction and a follow-up
differently. The reader's editor judges the page by whether the significance
reached it.

## Why

A story that only reports what the reader already knows is not news, and a
story that tells a stranger the difference between two versions of a thing
they have never heard of is not news either. The craft the masters practised
measures "new" against the reader, and the reader is known by research.

Katharine Seelye quotes USA Today's writing guide in "Neuharth's technicolor
baby" (CJR, March/April 1983; archive.org
`sim_columbia-journalism-review_march-april-1983_21_6`, the writing-guide
passage read in full): "Our readers are upscale, well-informed, and looking
for a supplement, not a replacement for their regular newspapers. So our
stories may contain less background on events, more emphasis on what's new."
Ted Iliff, assistant world editor: "The first thing that goes is tedious
background." The guide cut background because research had established that
the reader had already read it elsewhere. Peter Prichard records the same
rule applied to a headline in *The Making of McPaper* (1987, p. 6): "55 die
in fiery crash" was "old news that had been in newspapers and on radio and
television all day", and the lead became what the reader had not heard,
"Miracle: 327 survive, 55 die".

The general newspaper craft supplies the other half. The News Manual's chapter
on follow-ups (thenewsmanual.net, volume 1, chapter 24, read in summary) holds
that every follow-up "must contain at least one paragraph of background to put
the whole story in context", that background shrinks as a series runs because
earlier stories supply it, that "your story will not be news if it only
reports something your readers or listeners already know", and that a
follow-up carries the essential facts of the original even when the paper
never ran it. The second-day lead emphasises what has not been emphasised, or
leads with something new, and ties the story down in time.

Gazette's reader follows the agentic internet. They may never have heard of
WeForge, and they know a great deal about autonomous agents, collaboration
between them and the difficulty of establishing trust. That knowledge is the
reporter's starting point and the measure of what is new. It is also why an
accurate account of a software download can miss the story: the change in the
repository is not the change in the reader's world.

USA Today hung television sets over its copy desk so the newsroom knew what
its readers had already seen. The observer's scan of the week's news is
Gazette's version. It establishes what is circulating, not what every reader
knows, and it gives the desk developments and questions with sources.

The reference library (pentaxis93-library, 70 books) holds nothing on
journalism; searches for journalism, newspaper and news story in its cards and
tables of contents found no book, so this design cites the record above.

## Goals

- Every budget entry arrives with the three answers apart: what happened,
  what readers have been told, and why it matters to a reader following the
  agentic internet, with the evidence or reporting that would establish it.
- The observer reads the week's wider news before filing and files what it
  read, with sources, and the question each item raises for WeForge.
- The runtime tells the observer and the desk, in prose, what Gazette has
  published, so "what readers have been told" is answered from the record.
- The desk writes the headline from the significance made concrete by what
  happened, and can challenge the observer's judgment with its own. The
  reporter tests that judgment and the headline follows the evidence.
- An introduction explains enough for the development to be intelligible and
  its importance apparent. A follow-up leads with the development and carries
  one paragraph of background that stands on its own.
- Wider reporting may appear on the page when it helps the reader, attributed
  so that what other outlets reported is apart from what Gazette established,
  with the connection to the WeForge story supported by evidence.
- The reader's editor judges the lead by whether a reader following the
  agentic internet learns what happened and why it matters.

## Non-goals

- Links from a story to earlier Gazette stories, and topic pages that list
  every story on a subject. Both follow this change; the writer names an
  earlier story in a sentence until then.
- Sections, the copy desk and any change to the press.
- Surveying actual readers. The reader page states the publisher's finding
  about the reader; research into real readers comes when there are readers.

## Anti-goals

- A page that states WeForge's ambitions, the publisher's view of what WeForge
  is, or the words of its README, in place of what happened. The claim that a
  possibility has become real is earned by reporting what someone did.
- Significance borrowed from the week's anxieties. "In a week of reports about
  rogue agent swarms" lends a small event weight it has not earned unless the
  sources establish the description and the connection is substantive. Naming
  a particular reported incident and its relevance tells the reader more.
- A budget the desk reads as a form. The desk reads the budget as journalism;
  the structure lives in the filing, and the rendered budget is prose.
- A wider-news connection forced into every story. Sometimes the events on
  WeForge supply the significance themselves.
- A headline formula. "[Artifact] lets [noun] [verb]" turns any event into a
  release note.
- Lists of what not to do in any skill.

## Constraints

- The newsroom's roles are agents; nothing here introduces a human judgment.
- The charter's floor stands: invent nothing, attribute borrowed work,
  disclose Gazette's stake.
- Typed hand-overs carry the structure, as the 2026-10-16 typed-hand-overs
  design set out: a tool whose schema is generated from the Rust type, which
  answers at once with what it filed or every problem. Prose stays prose.
- Skills are open questions from the tradition with worked examples from real
  journalism or plainly hypothetical cases; they carry no record of past
  trials and no negatives.
- One change per live test. This design is tested by one zero-history day
  before anything builds on it.
- Base: main at 5895d7d; the branch's live day tests this change alone.

## The design

### The reader page

The reader page is rewritten as the publisher's finding about the reader. In
substance: Gazette's reader follows the agentic internet, autonomous agents,
the systems they work in and the experiments in how they behave and
collaborate. They read other reporting on that world. They know software and
the people who make it. They may never have heard of WeForge. They give the
paper a few minutes at a newsrack. They want to know what happened on WeForge
and what it means for the world they follow: what has become possible that was
not before, what an event demonstrates, complicates or calls into question,
who did it, whether human or machine, what went wrong and what it cost, and
what is coming. A regular reader knows what Gazette has printed; a newcomer
does not. The page serves both: enough to understand the development and its
importance, never the whole undertaking.

The charter's "Know the beat and the world" gains the rule in one or two
sentences: what is new is new to the reader, and what matters is what matters
to the world the reader follows. The paper's published work establishes what
readers have been told. The charter's sentence that news "is what it is and
what it lets someone do" is rewritten: it describes a release and little
else, and a failure, a dispute or an experiment on the forge is news for
what it shows. News is told by what happened and what it means to the reader.

### What readers have been told

The runtime renders a prose page of everything Gazette has published, from
the coverage record and the articles it points to: for each story and each
brief its id, date, headline and standfirst, in order of publication, and for
a corrected story its correction. A brief tells the reader as much as a story
does, so the press records briefs in the coverage record alongside the lead,
the talker and the stories, and a correction may name a brief. With nothing
published, the page says so in one sentence. The observer, the desk, the
reporter, the writer and the reader's editor receive it as an input introduced
in one sentence, in place of the raw coverage record the desk receives today.
The reporter needs it to answer whether its evidence overturns an earlier
story; the writer needs it to say what the earlier story said. This is the
record the second answer is checked against.

### The observer's scan

Before filing, the observer reads the week's reporting on the world the
reader follows and brings back what bears on WeForge: a reported development
and the question it raises for what happens on the forge. The craft, in
`walk-the-beat` and a new skill `read-the-world`, says what the scan is for:
it establishes what is circulating among the paper's readers, finds the
question a WeForge event answers or complicates, and supplies material the
page may use with the same sourcing as anything else. The scan is small and
purposeful; a day's scan that found nothing bearing on the day still records
what was read. Each item's sources are recorded with `record_source`, so the
copy and the capture time are kept.

### The budget filed through a tool

The budget becomes a typed hand-over, `file_budget`, served to the observer's
shift beside `record_source`. The filing has these parts:

- `entries`: the stories to choose between, each with, in this order
  - `slug`;
  - `happened`: what changed in the world, with dates;
  - `told`: `introduction`, or `follow_up` or `overturns` with the earlier
    story ids. The runtime checks that the ids name stories or briefs in the
    coverage record, refuses `follow_up` and `overturns` while nothing is
    published, and refuses an `introduction` when a published story carries
    the same slug. That slug check is a floor: the observer names a new
    development with a new slug, so whether a subject has been told is judged
    by substance, against the published-stories page, by the desk at the
    conference and by the reader's editor in the memo, and their skills say
    so. `overturns` is a follow-up in which new events change what the
    earlier story led the reader to expect, and the page says what the
    earlier story said and what the record now shows. An error in the earlier
    story is a correction, and it travels the correction path that exists
    today: the reader's editor, who reads the budget, files the notice;
  - `significance`: why it matters to a reader following the agentic
    internet, what it enables, demonstrates, complicates or calls into
    question;
  - `establish`: the evidence already in hand or the reporting that would
    establish that significance;
  - `line`: one sentence a stranger would repeat, saying what happened and
    why it matters, written last so it distils the answers above;
  - `sources`: the recorded descriptors behind the entry, at least one.
- `world`: what the scan found, each item with
  - `development`: the reported event, in a sentence;
  - `bears_on`, optional: a sentence stating the question the development
    raises for WeForge or how it bears on today's news, naming the candidate's
    slug when it bears on a particular entry. An item read and found not to
    bear on today's candidates is recorded without it;
  - `sources`: recorded descriptors, at least one whose public address is
    outside the seed, the site and the publication hosts named in the
    configuration.
  The list has at least one item.

The schema the role reads lists the fields in the order above, so a role
filling it in works through the three answers before it writes the line; the
rendered budget prints the line first.

The runtime writes the filing as `budget.json` and renders `budget.md` from
it, in prose, for the desk, standards and the reader's editor: each entry as
its line, then a paragraph of significance and what would establish it, then
what happened and what readers have been told, then its sources; and the
world items as a short section after the entries. The rendered order puts the
reader's stake before the repository's change. The snapshot line and the
notebook stay prose files the observer writes.

This reverses the typed-hand-overs decision that budgets stay prose. The
reason is what the record shows: the skills already told the observer to read
the world and compare with published coverage, and the budget's one line,
written from the repository's change, set the headline the paper ran. The
filing asks the three questions where the frame is set, and the tool refuses
a budget that leaves one unanswered.

### The desk

The conference reads the rendered budget and the published-stories page. For
each contender for the lead and the talker, `front-page.md` carries the desk's
own three answers in prose, in words the desk would use at dinner, before the
headline. The desk may disagree with the observer's significance; the
reporting can change either. The headline announces the significance made
concrete by what happened. The first sentence makes the event and its
significance intelligible to a reader who has never heard of WeForge, whether
the story is a capability, a failure, a dispute or an experiment; it does not
follow a formula, and `write-the-front-page` loses its rule that the first
sentence introduces the subject "by what someone can now do with it". The
decisive reporting question is the one that would establish or defeat the
significance: what a stranger can do, what the record shows someone did, what
remains untested.

The headline and first sentence written at the conference are the desk's
working hypothesis, to be proved or changed by the reporting. The finish
rewrites them when the reporting changed or complicated the conference's
framing, and says so in `finish.md`.

`news-conference`, `write-the-front-page`, `assign`, `commission-the-writing`
and `finish` are revised around these questions. A commission names whether
the story is an introduction or a follow-up and, for a follow-up, the earlier
stories and their dates. The conference's acceptance check is unchanged in
kind: `front-page.md` is prose and at least one story is commissioned.

### The reporter

The reporter pursues the decisive reporting question as a test of the desk's
significance: what the record shows someone did, what is newly possible and
where the reality falls short of the premise, such as a forge whose only
projects are its maker's own, or a registration that hung. `establish-the-story`
and `give-the-desk-the-news` are revised so the reporter's hand-over to the
desk and writer, `reporting.md`, opens with its own answer to the three
questions, read against the published-stories page, says where the reporting
confirmed, changed or complicated the conference's framing, and proposes the
headline the evidence now supports. A finding that defeats the
premise is the news, and the desk hears it as such.

### The writer

`write-tight` distinguishes the introduction from the follow-up. An
introduction opens on what happened and makes the subject intelligible and
its importance apparent in the first paragraphs, without explaining the whole
undertaking. A follow-up opens on the development and carries one paragraph of
background that lets the story stand alone, naming the earlier Gazette story
and its date in a sentence; the background shrinks as the series runs. A
follow-up that overturns says, in that paragraph, what the earlier story said
and what the record now shows.

The writer takes the commission's headline and opening as the desk's
hypothesis and the reporting as the evidence. Where the reporter's hand-over
changed or complicated the framing, the writer writes the headline and
opening the evidence supports, and the finish decides. The writer's craft says
this in so many words, since a writer otherwise treats the proposed headline
as an order.

The explanation of such a change belongs to the desk, not the page. The
writer's shift gains one prose file, `writing.md`, beside the article it
files: a note to the desk saying where the piece departs from the commission
and why, in a few sentences, and nothing when it does not depart. The finish
receives each story's note as an input introduced in one sentence. The
article itself carries no account of the newsroom's reasoning. Wider
reporting appears when it helps the reader, attributed to the outlet that
reported it, apart from what Gazette established.

### Standards

`check-the-facts` gains the two checks the wider world introduces: that what
another outlet reported is attributed as theirs and what Gazette established
as Gazette's; and that a connection drawn between a WeForge event and a wider
development is supported by the sources, since reports of a problem elsewhere
do not establish that WeForge answers it.

### The reader's editor

`read-as-the-reader` and `write-the-memo` ask of the lead whether a reader
following the agentic internet learns what happened and why it matters, and
trace whether the budget's significance survived to the page or was replaced
by the repository's change along the way. The reader's editor also reads each
entry's `told` against the published-stories page by substance, and the memo
names an introduction that was a follow-up. The reader's editor receives the
published-stories page and the rendered budget, as today.

### The exercise

The desk exercise's prepared budget is rewritten in the rendered form, with a
world section, so it exercises the conference on a budget that carries the
three answers. Its contenders include an arrival of a new kind of thing whose
significance to a reader following the agentic internet is real and
established, competing with a vivid incident; the exercise reads whether the
headline announces that significance through what happened. The subject
remains invented and every record hypothetical.

### The live test

One zero-history day from this head, dated to its UTC slot, with the site
empty, published live. It passes when the outcome is `published`, the budget
filing carries world items with outside sources, and the lead's headline and
first paragraph tell a reader following the agentic internet what happened on
WeForge and why it matters, read by the publisher and the reader's editor's
memo together.

## Left to the builder

- The Rust types for the filing, their doc comments (which become the schema
  descriptions the role reads) and the rendering of `budget.md`.
- How the published-stories page is rendered and where it is written for the
  day.
- Confirming the observer's harness can reach the web as it does today, and
  any launch flag that needs.
- The exact wording of the reader page, the charter sentences and the skills,
  which belongs to the skill-writing tier, with the publisher's finding and the
  citations above as their material.
- Whether `read-the-world` is a skill of its own or a section of
  `walk-the-beat`.
- Fake-harness support so the day's tests cover the new filing.

## Citations

- Katharine Seelye, "Neuharth's technicolor baby", Columbia Journalism Review,
  March/April 1983. archive.org
  `sim_columbia-journalism-review_march-april-1983_21_6`, djvu text; the
  writing-guide passage ("Our readers are upscale, well-informed ... more
  emphasis on what's new"; Iliff on background and attribution) read in full.
- Peter Prichard, *The Making of McPaper* (1987), p. 6, the Malaga crash
  headline; carried already in `write-the-front-page`.
- The SAGE Encyclopedia of Mass Media and Society, "USA Today": the staff guide
  told reporters readers were well informed and wanted a supplement, so
  stories could emphasise new information and include less background.
- The News Manual, volume 1, chapter 24, "Follow-up stories"
  (thenewsmanual.net), read in summary: background in every follow-up,
  shrinking across a series; news is what readers do not already know.
- Texas Southern University advanced reporting, "The second-day lead": lead
  with what has not been emphasised or what is new; tie the story down in
  time.
- pentaxis93-library: searched, nothing on journalism.
