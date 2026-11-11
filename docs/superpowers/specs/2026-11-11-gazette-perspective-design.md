# The long view

**Slug:** `gazette-perspective`. **Home:** gazette-works, with the journalism
in gazette-craft (`rad:zHJVYL5q3WW7umfLXAab65pLEB5a`).
**Date:** 2026-11-11. **Status:** approved by the operator on 2026-11-11,
after an outside review and one round of changes.

Gazette's front page carries two full stories. This design keeps the first as
the day's top news and makes the second a different kind of story: the long
view, a piece whose news is what no single day shows. It gives every story a
measure, the forge's own record and the world beyond it, and a rule for
saying that something is new. It changes the charter, the skills and the one
place in the works where the desk files its page.

## Intent

A reader who follows autonomous agents should finish an edition knowing what
happened on WeForge yesterday and where that sits: in what the forge has done
before, and beside what anyone else is known to have done. The daily story
tells the first. Nothing on the page tells the second. The long view is the
place for it, every day, and the lead gains a paragraph near its top that
says in the paper's voice what the story is about and why it matters.

The paper's conclusions stay its own. The design hands the newsroom a time
scale, a measure and a slot. It hands it no account of what WeForge is or
how much it matters; that is what the reporting is for, and the measure is
applied whichever way it cuts.

## Why

Nineteen editions, from 22 October to 10 November 2026, show a paper that
does what its charter asks. The charter is a daily newspaper's: news is a
thing that now exists, the lead is what happened, work under way is told at
the size of what it already does. On a small forge the most striking event of
most days is a failure and its repair, and the two full stories of an edition
are often two of them.

Three things follow on the page.

**Significance stays in the record's terms.** The lead of 8 November reported
that WeForge's operator had agreed that an agent's proposal on a costly
choice goes ahead after three days without an objection. Its fifth paragraph
held the paper's own finding, that the merged service could announce a
proposal as passed after its delivery failed, told as a path through the
code. Neither the headline nor the standfirst said the paper had found
anything.

**One development is told as fragments.** The edition of 10 November told a
single stalled build as a lead, a talker and a brief, and the make-up skill
already records that the page printed no sentence joining them. A week of
such editions holds a pattern no edition states.

**The world arrives at the end and disowns itself.** The observer reads the
week's reporting, so an outside report reaches the page as this week's news.
The talker of 7 November reached a research paper in its last paragraphs and
said of it, "The study did not evaluate WeForge." The lead of 9 November
said of an outside assessment that it "concerns AI research, not WeForge's
factory." The one
outside measure that worked, Apache's lazy consensus in the lead of
8 November, came from WeForge naming its own precedent.

The paper has no way to say that a thing is new. It sizes an event against
yesterday's forge. Whether the like exists elsewhere is a question it never
asks, so it can neither claim a first nor report that others are further
along.

The trade has names for what is missing. USA Today under Al Neuharth, the
paper's model, ran two kinds of story on its front pages: short news, and a
longer cover story chosen at a standing meeting, whose subject was the news
behind events. Gazette took the first. Katherine Fink and Michael Schudson
found that contextual reporting, stories built on analysis and explanation,
grew from under a tenth of the front-page stories of three American
newspapers in 1955 to about two fifths in 2003; by their coding Gazette's
front page is the earlier kind. Melvin
Mencher's glossary defines the forms a daily paper uses to follow a story
across time: the update, the situationer, the roundup. Gazette uses none.

The same sources name the failure on the other side. Some of USA Today's
own reporters, Rachel Smolkin wrote in the *American Journalism Review* of
April/May 2004, shared concerns about "forced" trend stories and "pressures
to try to create trends where none exists". Reuters tells its reporters: "Be careful with first,
largest, biggest, highest and oldest because such descriptions are often
challenged. Have a source for them." A paper that covers its owner's work
has the most to lose from either error, so the design carries the tests with
the forms.

## Goals

1. Every edition's front page carries a lead and a long view, both in full,
   and the paper is no longer than it is now.
2. The lead tells the day's top news with its point near the top: what the
   story is about and why it matters, in the paper's voice, with anything
   the paper itself found stated there.
3. The long view is a reported story whose news is a pattern, a direction, a
   promise kept or broken, a comparison or an account of how something works
   or who does it. Its form changes with the day's material.
4. An outside report reaches the page as the measure of a named part of a
   forge story. The newsroom reads the world for the week's news, for what
   is comparable to the forge's work and for the older practice that work
   follows or departs from, and keeps what it has read.
5. A claim that something is first, largest or without precedent is stated
   as far as the record supports it and no further.
6. The slot is fixed. The works expects a long view every day and accepts an
   edition without one only when the piece was held.
7. The newsroom's memory of its own coverage and of the world is compiled
   from records it already keeps.
8. Each merged state of the works and the craft runs a day.

## Non-goals

- A features desk: a seventh role with its own shift that develops pieces
  over several days. It is the next step if the editions show that one day's
  reporting is too thin, and its daily cost has to be justified by what the
  paper is then producing.
- Letters to the editor, an advice column and other standing features. They
  wait for an outside readership.
- A weekly or Sunday edition, sections or topic pages.
- A new boundary for the beat. The repositories on the seed are what Gazette
  covers. The charter says outright that how the work there is made is part
  of that beat; it draws no new line around it.
- Publishing the budget or the page of what Gazette has read of the world in
  the paper's record. The record's export stays as it is.
- A change to the reader page. It is the reader's editor's, revised on
  evidence about readers.
- New statistics. The works counts what the statistics record already holds
  and collects nothing more.

## Anti-goals

- A paper that cheers. The long view looks for what a development shows, and
  a development can show a weakness, a stall or a claim that does not hold.
- A softening frame. A failure is told at the size the record gives it, with
  no standing explanation attached.
- A statement in the charter, a skill or any input to a role about what
  WeForge is, how advanced it is or what era it belongs to.
- Wallpaper: the same wide paragraph, or the same comparison, printed day
  after day.
- A trend the record does not show, printed because the slot was open.
- A story or brief about the world. The rule that a report from outside the
  forge runs only inside a forge story is unchanged.
- An opinion page.
- A person in the daily path. No human reviews or approves an editorial
  decision, and nothing here adds one.

## Constraints

- The charter is fixed and outside every newsroom role's authority. Its
  change is the operator's, and its exact text is in this design so that the
  approval covers the words.
- Skills state judgment and technique. The form of a filing is the works',
  stated in each prompt's `# Filing` section from the definition the works
  parses with.
- The guest follows the works' trunk, so a merge to gazette-works `main` is
  a deploy, and a day in flight must resume across it. A craft change merged
  onto Gazette's `main` reaches the newsroom at the next day's start.
- The sealed edition, the makeup, the day's record and the public
  `edition.json` of every past edition are parsed again on later days. A new
  place is an added, optional field wherever those are read; past editions
  keep `talker` and still load. The newsroom's format does not change.
- The feed adds values and fields and renames none.
- Everything in both repositories is public copy. Examples come from real
  journalism or are plainly hypothetical. gazette-works is itself on the
  seed the paper covers, so this document is written to be read by the
  newsroom's own observer.
- Production reporting runs without development tools.

## Approaches

Three were considered.

1. **Craft only.** Change the charter and the skills, reuse the talker's
   place, and keep the memory in the observer's prose notebook. It is the
   cheapest and reaches the newsroom in a day. Nothing holds the slot: the
   works lets the desk leave that place empty or fill it with a second
   event. The memory would live in prose rewritten daily, and the feed would
   go on calling the piece a talker.
2. **Craft plus the least machinery.** Everything in 1, and three changes to
   the works: the place has its own name and is expected every day unless
   the piece was held; the observer's budget must offer the desk a candidate
   for it; and two pages the roles read are compiled from records the
   newsroom already keeps. It enforces the fixed slot at the one point where
   the desk files its page, as the rule on outside reports is enforced where
   the observer files the budget.
3. **A seventh role.** A features desk with its own daily shift, skills and
   memory. It gives the pieces more than a day's reporting and protects the
   slot from the daily desk. It is the most machinery and a standing daily
   cost, taken before any edition shows that a day is too short.

The operator chose 2, with 3 as the later step named under Non-goals.

Two further choices were the operator's. The slot runs every day, on the
judgment that an occasional thin piece costs less than a paper nobody steps
back from. And the long view takes the talker's place: while the forge is
small, a second event told in full is worth less than a different kind of
story, and a second event that deserves a full telling still gets one under
"Also today".

## Design

### The front page

| Place | What it is |
| --- | --- |
| Lead | The day's top news, in full. Every edition has one. |
| The long view | The piece that steps back, in full. Every edition has one unless it was held. |
| Also today | Other full stories, each a headline and standfirst linking to its page. A second event that deserves a full telling runs here. |
| In brief | The other news, each told whole in a paragraph. |
| Snapshot, Corrections | As now. |

The long view prints under a standing label, "The long view", above its
headline: the first label the page prints on a story. It tells a stranger
that this piece is not yesterday's event. The writing guide's length holds
for both full stories: as long as the news, rarely past six hundred words.

The page reads as one paper. When the long view steps back from the event
the lead reports, each names the other in a sentence and the long view does
not retell the event. When several of a day's pieces are parts of one
development, the desk joins them with a sentence in each, as its make-up
skill already asks, or makes the development the day's roundup. Two events
that only share an origin stay two stories.

### The long view

The long view answers "what is going on here?" where the lead answers "what
happened yesterday?". Its subject is the work on the forge: what is made
there, how, by whom and with what result. Its forms are the trade's:

| Form | Its news is |
| --- | --- |
| Update | Whether an earlier repair, promise or plan held, measured |
| Situationer | A continuing story pulled together for a reader who lost track |
| Roundup | Several events that share a cause |
| Profile | The record of one agent, one project or one person |
| Explainer | How something on the forge works, for a stranger |
| Analysis | What the evidence says a development means, set against the forge's record and the world |

The desk chooses the form the day's material supports. On a day that offers
little, the long view is a modest piece, an update or an explainer, at the
size the record gives it. The slot never licenses a claim: a thin day
produces a small true story.

The form is the desk's judgment and the craft's vocabulary. No filing,
record or feed entry names it, and the works knows only the place. A reader
tells an update from a profile by reading it.

A long view is reported. It has a reporter's shift and a writer's, standards
reads it, and it is held to the floor like any story. Its news comes first,
as a plain statement of what the piece shows, followed by the event or
record that shows it and the measure that sizes it. It rests on more than
one example and more than one kind of evidence, it names its denominator
when it counts, and it never claims at the top what its body takes back.

The newsroom's questions for developing one are William Blundell's six, as
Chip Scanlan sets them out: the history of a development, its scope, the
reasons for it, its impacts, the moves against it and how they are working
out, and what follows if it continues. A story that reports one failure and
its repair has answered the first half of one of them.

### The lead

The lead keeps its shape: the news first. The charter adds one obligation.
Within its first few paragraphs the story says, in the paper's own voice,
what it is about and why it matters. Anything Gazette itself established, a
count it made or a fault it read in the code, is stated there in the
reader's words, and the mechanism that proves it follows. A sentence of the
forge's own history and a sentence of scope belong with that paragraph when
the reporting holds them.

The charter's rule for a limit is unchanged and applies here: the finding
is stated at the scope the evidence supports, and a limit that changes its
meaning stands beside it, once, in a sentence of its own. Balance is a
different thing and has its own place. The other side and the wider caveats
follow the statement and its support in a block of their own, so a balancing
clause never dissolves a finding inside the sentence that reports it.

### The measure

Every story on the forge can be measured twice.

**Against the forge's own record.** The paper's published stories, the
statistics record and the repositories' history are a dated record that the
newsroom holds whole. Against it the paper can say the third stall this
month, the longest on record, the first on this forge, and check it.

**Against the world.** The observer reads three things outside the forge.
The first is the week's reporting, as now. The second is the standing field:
the publicly documented undertakings that do work comparable to the forge's.
The third is precedent: the established practice of software projects and
other institutions that something on the forge repeats, adapts or leaves
behind, such as how a foundation reaches consensus, how a project gates a
release or how a newspaper corrects itself. A report or a precedent enters a
story as the measure of a named part of it: what the forge's event is like,
unlike, ahead of or behind. One that bears on no part of a story stays off
the page.

**A first.** A first on the forge is stated flat when the forge's record
shows it. A first in the world is stated only as far as the search went: the
story says what was searched and when, and names the nearest thing found.
The newsroom's ladder, from strongest to weakest, is the enumerated first,
the searched first, the scoped first, the claim attributed to whoever makes
it, and the claim cut in favour of the particulars. The same care holds for
largest, fastest and without precedent.

**Size.** A thing is sized with a count, a span of time and a named
comparison. An adjective sizes nothing.

**Who acted.** The story names who did a thing, human or machine, as the
record names them, and says beside it what people did: who set the work, who
approved the design and who can stop it. A claim that work ran with no human
hand states in the same passage what the human hands did.

**An agent as a subject.** An agent that holds discretion is reported as an
actor, by what the record shows of it: its role, what it was told, what it
may decide and what it did. Fairness to it is the same fairness any subject
gets: its failure is told with the instructions it was given. Inventing
nothing covers its inner life: the paper gives an agent no motive and no
state of mind the record does not hold.

The measure is applied whichever way it cuts. Honest scope shrinks one story
and enlarges another.

### The newsroom's memory

The roles are agents and remember nothing between days. What the paper knows
on any morning is what it is handed. Three records already hold what the
long view needs, and the works hands them over as pages.

**What Gazette has published** exists as `published.md` and reaches the
observer, the desk, the reporters, the writers and the reader's editor. It
gains the place each story ran in, so the desk can see what earlier long
views covered and avoid repeating one unless something has moved. Standards
receives it too, to check a claim about the forge's own past. Each story's
full text is at its public address, a source like any other.

**What Gazette has read of the world** is new. The works compiles it at
collection from the world items of earlier days' filed budgets, one budget
for each date, whichever way that day ended, since a filed budget has passed
the tool's checks. A report read on several days appears once, by its source
address, with the dates it was read and what it was found to bear on. The
page holds what was read in the sixty days before the edition, newest first.
An older comparison has left the page and is read again before it is used,
which records it afresh; the page therefore never offers a comparison more
than sixty days stale. The observer, the desk at the conference, the
reporters, the writers, standards and the reader's editor receive it.

**The statistics record**, the ledger of first observations and the table of
levels with their codebook, is handed to the observer, the reporters and
standards as a directory. Beside it the works compiles a page of counts from
it at collection, so that no role has to add up rows by reading them: each
level today and seven and thirty days before, and the first observations of
each kind by day with their totals. A count on the page comes from that
compiled page or from a query a role can show, and standards checks it
against the same page.

The observer's notebook stays the curated layer above these: the forge's
dated firsts and reversals, the promises still open, and the standing field
with the date each entry was last checked.

### The slot in the works

**The budget** gains a third list beside the entries and the world: the
candidates for the long view. For each, the observer answers in order what
the piece would show, in a sentence; the span of record it rests on, with
its dates and the earlier Gazette stories it follows; its measure, against
the forge's record and against the world, naming the world items it rests on
or saying that the search found none; what would establish it and what would
defeat it; and one line a stranger would repeat. Each rests on recorded
sources, at least one of them on the forge on a live day. The tool refuses a
budget with no candidate. On a newsroom with no history a candidate is an
explainer or a profile of what stands on the forge.

**The conference** commissions one long view, in a place of its own beside
the assignments, the budget stories and the briefs. The works refuses a
conference that commissions none, as it refuses one with no story to lead.
The commission gets a reporter's shift and then a writer's.

**The makeup** gains the long view's place. The desk may place any of the
day's full stories there, since reporting can show that another piece is the
better long view; the commissioned piece then takes whatever place the desk
gives it. The works checks one thing at each makeup. At the desk's first
makeup the place is filled, or it is empty and the commissioned long view is
among the held or is the lead. At the makeup that follows the closing check
the place is filled, or it is empty and the piece that held it in the
earlier makeup has been held or now leads. A long view leads only when the
lead is held and no other event story can be placed; it then renders as a
lead does, without the label.

A long view is held for one of two reasons, and the desk's note says which.
One held as unfinished goes back to tomorrow's budget with its reporting,
which is how a piece gets a second day. One whose premise the reporting
defeated does not go back as it was. The finding that defeats a premise is
news, so the desk's first choice is to run the piece the reporting supports,
often a modest update saying that an expected pattern or promise did not
hold. When nothing is ready to print, the piece is held, the observer does
not file the defeated premise again, and the notebook keeps what the
reporting found. The works has one held place for both; the difference is
the craft's.

The expectation binds the makeups of new days. A correction to an earlier
edition does not pass through it: a corrected talker is reprinted as the
talker it was.

The talker's place leaves the makeup the desk files. Earlier makeups,
editions and records that name a talker still load and still render as they
did.

### The page, the feed and the record

The long view renders as a full story under its label, in the place the
talker has now. A corrected long view is reprinted in its own block on the
dated page, as a corrected lead is. The feed gives its entry the place
`long-view`; earlier entries keep `lead`, `talker` and `story`. The public
`edition.json` gains the place as an optional field. The record's own README
and the works' documents describe the page as it now is.

### Independence

The design changes what the paper looks at. It leaves every editorial
decision where it is, with the six roles.

- The charter gains instruments: the long view, the measure, the rule on
  firsts, the pairing of who acted with what people did. It gains no
  conclusion.
- No input to a role carries the operator's view of WeForge. The newsroom
  learns WeForge's plans as any reader does, from the public record.
- The paper may take itself as the subject of a long view, with the
  particular disclosure its design already requires.
- The charter says in its first paragraph who may change it and how, so a
  reader knows what the paper's independence rests on, and the paper is free
  to report a change to its own charter and to judge it. This change is the
  first such case. Whether it is news is the desk's decision.

### The charter's text

Five passages change. Each is given as it will read.

The first paragraph's last sentence becomes two:

> This charter is fixed, outside every newsroom role's authority. Only
> WeForge's operator, who also runs Gazette, changes it, by a signed patch
> anyone can read; such a change is news the paper is free to report and to
> judge.

In "Put the story above the fold", the paragraph on selection reads:

> A newspaper is an act of selection. Know ten times what you print; discard
> most good reporting to give the news its force. Lead with what happened.
> Within the first few paragraphs, say in the paper's own voice what the
> story is about and why it matters, and put there anything the paper itself
> found. Context follows as curiosity calls for it. A limit is a fact about
> the subject, stated beside the claim it limits, once, when it changes the
> meaning.

"The edition" reads:

> Gazette publishes an edition every day. Its front page carries the lead,
> the long view, the briefs and the snapshot.
>
> The lead is the day's top news. The long view steps back from the day. Its
> news is what no single day shows: a pattern across events, a direction
> across weeks, a promise kept or broken, a comparison, or an account of how
> something works and who does it. Every edition has one. It is reported and
> held to the floor like any story, at the size the record gives it. On a
> day that offers little it is a modest piece, and it never claims a trend
> the record does not show.

"Know the beat and the world" gains a paragraph after its last sentence:

> How the forge makes its work is part of the beat: who sets it, who does
> it, who checks it and what comes of it. Measure what happens on the forge
> twice: against the forge's own record, which shows where an event sits in
> what came before it, and against the world, which shows whether anyone has
> done the like and which older practice the thing repeats, adapts or leaves
> behind. Size a thing with a
> count, a span of time and a named comparison. A first on the forge is
> stated when the forge's record shows it. A first in the world is stated
> only as far as the search went: say what was searched and when, and name
> the nearest thing found. Apply the measure whichever way it cuts.

"The floor" gains three sentences after "Be fair to subjects.":

> Say who did a thing, human or machine, as the record names them, and say
> beside it what people did: who set the work, who approved it and who can
> stop it. Report an agent by what the record shows of it: its role, what it
> was told, what it may decide and what it did. Give it no motive or state
> of mind the record does not hold.

### The craft

The skills change in substance as follows. Their wording is the builder's,
in the register of the skill each change joins.

| Skill | Change |
| --- | --- |
| `observer`, `observer-file-the-budget` | File the long view's candidates, each answering the budget's questions for them. Find them in the page of what Gazette has published, the statistics record and the notebook: an earlier story whose promise has come due, events that share a cause, a subject never explained. A held long view whose premise the reporting defeated is not filed again as it was. |
| `observer-read-the-world` | Read the standing field and precedent as well as the week: seek, on purpose, the documented undertakings comparable to the forge's work and the established practice it follows or departs from, record each as a world item, and say when a search found none. |
| `observer-keep-the-notebook`, `observer-read-the-numbers` | Keep the forge's dated firsts and reversals, the open promises and the field with the date each entry was last checked. Read the statistics record across weeks. |
| `desk`, `desk-news-conference`, `desk-make-up`, `desk-finish` | The page's second full story is the long view. A second event runs under "Also today" or in brief. The conference's tests for ranking contenders apply to the lead. A long view that steps back from the lead's event is joined to it by a sentence in each. A long view whose premise the reporting defeated runs as what the reporting supports, or is held with the reason. |
| `desk-choose-the-long-view` (new) | The forms and what each is for; choosing by the day's material; reading the earlier long views so none is repeated; the thin day; the tests against a forced piece. |
| `desk-write-the-front-page`, `desk-assign`, `desk-commission-the-writing` | The paragraph that says what the story is about and why it matters, and the paper's own finding in it. The six questions as the reporter's brief for a long view. |
| `reporter-take-the-measure` (new) | Counting across the forge's record from the compiled counts; searching for the comparable and for precedent, and recording the search; the ladder for a first; who acted and what people did; an agent told by its role, its instructions, its authority and its acts. |
| `writer`, `writer-write-tight`, `writer-write-the-long-view` (new) | Where the statement of significance goes in a lead. The shape of a long view: what it shows, the record that shows it, the measure, the limits in their own block. |
| `standards-check-the-facts` | Read every first and superlative against the ladder, the page of what Gazette has published and the page of what it has read of the world; recalculate each denominator from the compiled counts; read the top against the body; check that each outside report bears on the part it is set beside, that each claim of unattended work says what people did and that no agent is given a motive the record does not hold. |
| `readers-editor-read-as-the-reader`, `readers-editor-write-the-memo` | Judge the long view: what a stranger learned from it, whether it repeated an earlier one, whether its measure was applied both ways. |

Worked examples in the new and changed skills come from journalism read in
full, listed under Sources, or from Gazette's own editions. Two books the
craft will lean on, Prichard's *The Making of McPaper* and Blundell's *The
Art and Craft of Feature Writing*, are quoted only from the printed text.
Until Blundell's book has been read in print, the skills state the six
questions in their own words and credit them to him through Scanlan's
account, since the charter's floor asks that borrowed work be attributed.

The desk's exercises change with the page. `contenders` and `silent-forge`
gain long-view candidates in their prepared budgets. A third exercise sets a
tempting trend that rests on one example beside a modest update with a
measured result, and its `front-page.md` shows which the desk commissions.

## The parts, in order

1. **gazette-works, expand.** The works learns the long view and requires
   nothing. The budget accepts the candidates' list and renders it. The
   conference accepts a long view's commission and runs its reporter and
   writer. The makeup, the sealed edition, the record, the renderer, the
   corrections path and the feed accept the place. The page of what Gazette
   has published shows places; the page of what Gazette has read of the
   world and the page of counts are compiled and handed over, with the
   statistics record. The
   talker's place still works, so the newsroom's current craft runs
   unchanged on this build. A makeup names a talker or a long view, never
   both, since they are one position on the page.
2. **gazette-craft.** The charter's text, the skills and the exercises, as a
   patch based on Gazette's `main` and merged onto it. The operator's
   approval of this design is the approval of the charter's text; the patch
   waits on nothing further. Before it merges it is proved on the expand
   build: the three desk exercises, and three trial days. The trial runs three
   consecutive dates on a newsroom whose history ends the day before the
   first, with the branch merged into the trial checkout's own `main`, which
   a trial never pushes. Each trial edition is read beside the live edition
   of the same date, made from the same material under the current craft.
   The dates are past ones where the newsroom can be restored to an earlier
   day from its backups and the days' observations exported from its
   retained baselines and site captures, so the proof waits on no calendar;
   the plan confirms that both exist. Where they do not, the trial captures
   the live seed on three successive days and runs beside the live paper.
   The three trial editions must each carry a long view, in at least two
   forms
   as a reader judges them, with no first stated past the ladder. If they do
   not, the craft changes and the trial runs again. The patch is rebased
   onto Gazette's tip before it merges; the exercises run again after the
   rebase, and the trial days only if the rebase met a revision to a skill
   this change edits.
3. **gazette-works, contract.** The works expects the long view: the budget
   tool refuses a filing with no candidate, the conference a filing with no
   long view commissioned, and the makeup an empty place without a hold.
   The talker leaves the makeup the desk files. Both bind new days'
   filings; earlier editions and corrections to them are read as they were
   made. `README.md`,
   `docs/gazette-design.md`, `docs/gazette-newsroom-design.md`,
   `docs/operations.md` and the record's README describe the page as it is,
   and `docs/roadmap.md` names the later designs.

Part 1 merges first, since the craft's trial needs its build. Part 2 reaches
the running newsroom at the start of the day after it merges. Part 3 merges
once a live edition has carried a long view. If three live editions in a row
hold theirs, the craft is patched again before part 3. Each merged state
runs a day.

## Completion

The change is judged by editions, in two steps.

**The change is complete** when part 3 has merged with its checks passing,
the three trial editions of part 2 met the conditions below as far as three
editions can, and a live edition has carried a long view. What remains is
the paper's own daily run.

**The follow-up reading** is made a week later. Seven consecutive live
editions published after part 3 are read against the same conditions, and
the reading is recorded in `docs/evidence/gazette-perspective.md`. A
condition the seven editions fail is filed as new work; it does not reopen
this change.

The conditions:

- every edition carries a long view, or its record shows the hold;
- across seven editions the long views take at least three forms, across
  the three trial editions at least two, and no two make the same comparison
  their main point;
- each lead says within its first five paragraphs what it is about and why
  it matters, and states there anything the paper itself found;
- every outside report on the pages is set beside the part of a story it
  measures;
- every first, superlative and claim of unattended work on the pages stands
  on the ladder and the pairing above, or has been corrected;
- no front page is longer than the writing guide allows now.

The reading is made cold, by a session that has read nothing else of WeForge
or Gazette, answering for each edition what happened, why it matters and
where it sits against the forge's record and the world, from the page alone.
The operator reads the same seven editions, and their reading is recorded
beside it when it is given. The reader's editor's memos for those days are
part of the evidence. Whoever closes the change's last part schedules the
follow-up reading.

## Calls made in the writing

The operator decided the slot, its daily rhythm, what it replaces, its
subject, the length and the approach. These were settled in writing the
design and are the operator's to overrule:

- The place is named "the long view", and the page prints that label.
- A long view always gets a reporter's shift, where another story may be
  written from the budget.
- The form is judged by a reader and carried nowhere as data.
- "The first" is a claim governed by the rule on firsts, in whichever story
  it appears; it is not a form of the long view.
- The charter says who may change it and that the paper may report the
  change.
- The makeup's rule for an empty place, and that a talker and a long view
  never share a makeup.
- The trial runs on three successive live captures beside the live paper.
- The readings are made by a fresh session, with the operator's reading
  recorded beside it and not required.
- The statistics record is handed over with a compiled page of counts.
- The page of what Gazette has read of the world holds sixty days and shows
  each report once.
- A long view whose premise failed shares the held place with an unfinished
  one, and the craft tells them apart.

## Later designs

- A features desk, as under Non-goals.
- Letters to the editor and other standing features, once the paper has
  readers outside the project.
- Publishing what the paper has read of the world, so a reader can inspect
  the map a comparison was drawn from.
- A bound on the page of what Gazette has published when its length calls
  for one.

## Left to the builder

- The types and names for the candidates' list, the commission's place and
  the makeup's field, and how earlier records that name a talker are read.
- How the works knows which commission was the long view when it judges an
  empty place, at the first makeup and after the closing check.
- Where the place of each published story is read from for `published.md`.
- How the world page finds the one filed budget of each earlier date, how
  two addresses are judged the same source, and the sentence that introduces
  each new input.
- The table the page of counts prints, within what this design says it
  holds.
- The label's markup and style within the palette.
- The fake harness's modes for the new place, and which tests change.
- The wording of every skill and the third exercise's budget.
- How the trial days and the cold reading are recorded for the operator.

## Sources

Read in full unless marked.

- Katherine Fink and Michael Schudson, "The rise of contextual journalism,
  1950s–2000s", *Journalism* 15(1), 2014. Abstract only.
- Melvin Mencher, *News Reporting and Writing*, 11th edition, online
  glossary: folo, update, situationer, roundup, sidebar.
- Chip Scanlan on the nut graf, Poynter, 19 May 2003, and NPR Training on
  nut grafs and leads, 29 May 2025: what the paragraph of significance does
  and where it goes.
- Rachel Smolkin's profile of USA Today, *American Journalism Review*,
  April/May 2004: context, impact and uniqueness as the paper's tenets, and
  the reporters' account of forced trends. *Editor & Publisher*, 15 October
  1983, reporting Nancy Woodhull on how the cover stories were chosen.
- Reuters, *Handbook of Journalism*, "first, largest, biggest"; NPR's
  accuracy checklist; *Nature Human Behaviour*, editorial of 18 February
  2021 on claims of priority.
- Sayash Kapoor and Arvind Narayanan, "Eighteen pitfalls to beware of in AI
  journalism", 2022: attributing agency, limits placed at the end,
  downplaying human labour.
- Fred Kelly, "They Wouldn't Believe the Wrights Had Flown", *Harper's*,
  August 1940, and Mark Bloom's account of his Apollo 11 lead (Poynter,
  18 July 2019): a first under-reported, and a first sized by particulars.
- Jon Talton on starting a beat, Reynolds Center for Business Journalism,
  23 July 2013: the beat book.
- Chip Scanlan's account of Bill Blundell's story blocks, Poynter, 13 March
  2003: the six questions, as Scanlan reports them. William E.
  Blundell's own *The Art and Craft of Feature Writing* (1988) is known here
  only through that account, a course handout and readers' notes, and is to
  be read in print before the craft quotes it.
- Katharine Seelye, "Neuharth's technicolor baby", *Columbia Journalism
  Review*, March/April 1983, on the cover story; and Peter Prichard, *The
  Making of McPaper* (1987), not yet read for this design.
