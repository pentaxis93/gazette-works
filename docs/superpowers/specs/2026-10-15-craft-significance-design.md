# What the subject is and why it matters

## Intent

A Gazette story about a new capability has to tell a stranger what the thing
is, what it makes possible and how big it is. When the newsroom finds a
significant capability, that significance has to reach the page at its true
size. A limit on the page is a fact about the subject, stated once. A budget
entry that answers another story's first question goes inside that story, and
the lead gives its news a size.

This change puts those three things in the craft. It changes the text at the
points where the newsroom's own output shows them being lost, and it adds the
one piece of structure the desk needs to fold one story into another at the
finish.

## Why

A day's edition, produced from a retained capture of WeForge's seed, shows the
three faults. Each one can be traced through the shift prompts and filings that
made it.

**Significance lost between the budget and the page.** The observer's budget
offered an open WeForge patch that adds native project planning to Radicle
issues. Its line read "An open WeForge patch lets project plans travel with
the issues—even when peers work apart". Its paragraph said the library
attaches dependencies, due dates, deferrals and priorities to ordinary issues,
that its records replicate with the repository, and that it offers "a concrete
glimpse of what WeForge is building beyond code hosting: project coordination
that can survive a disconnected contributor". The news conference replaced
that line with one property of the patch's two-node test: "WeForge's
unfinished planner keeps both sides of a disagreement". Its
commission told the writer that "the reader's discovery is that sharing a
plan can preserve a disagreement", to "use only the features needed to
explain the example", and to avoid "a claim about every disconnected team".
The writer followed the commission closely. Standards found that the
headline said what the records showed "with no more and no less force".
The first finish called the result "a concrete and distinctive result". The
page never said what the planner is or what it makes possible.

The craft gave the conference its reasons. The charter says that something
new "is news for being there; what it will lead to is a question for the
reporting and for later editions. The ambition behind it is its context."
Read against an unmerged patch, that sentence turns the capability into
ambition, and the one thing that "exists", a passing test, becomes the
news. The conference skill asks for the talker as "a discovery people will
talk about, something fun or interesting", which invites a curious angle in
place of the thing. The front-page skill already holds a hypothetical close
to this patch (two laptops reconcile offline edits with no server), but it
ends "the page claims no more than the tests show", which reads as a licence
to tell the story at the size of the test. No craft covers the writing
commission at all: `assign` teaches the reporting assignment, and the desk
writes `budget-stories/<slug>.md` and `briefs/<slug>.md` in a form of its own
making. On this day that form was a list of guards against overclaiming. A
commission works as the writer's prompt. Its instructions, context and
quality criteria steer what comes back (Shahani, §2.6.1). A commission whose
criteria all guard against saying too much gets a story that says too
little.

Standards and the finish judged the page against the commission. Standards'
craft says a headline that "announces less" is material. Its examples,
though, are all about overclaiming, and it read claim by claim. The finish
had the budget among its inputs and did not set the page beside the
budget's line.

**Limits about the newsroom.** The page said "Gazette read its source but did
not run it; the passing result is babbie's report" and "Gazette did not test
a complete installation". The first came from the commission ("the observer
read its source but did not run it"), which carried a notebook remark into
the writer's instructions. The second came from the first finish: standards
had listed "No installation or `weforge init` run was performed" among
claims it could not examine, and the finish told the writer to "say plainly
that Gazette did not test a complete installation". The reporting held the
facts that answer the reader's doubt. The host carries three projects, all
WeForge's own. The first recorded live run of the setup command reported
registration incomplete after the code had arrived in four seconds, and a
repair was deployed the next day. The reader page already keeps "the paper's
doubts about itself" in the newsroom. No skill says what to do with the
newsroom's own list of what it did not check, so the list reached the page.
The reader's editor taught `write-tight` this lesson in the trial newsroom's
own craft. A fresh newsroom starts from the repository, and in the
repository the lesson belongs as much to the desk and standards as to the
writer.

**One story told as two.** The budget offered the registration repair as "a
short companion" to the release. The conference ran it as a brief, which
answered the lead's first question, whether the tool works. Nothing in the
conference craft says to fold a companion into the story whose question it
answers. The finish cannot fold one at all: `makeup.json` must place every
article written that day as lead, talker, story, brief or held, and held
work goes back to tomorrow's budget as unfinished. The lead also never gave
the launch its scale, which the reporting's table of three projects held.

## Goals

- The conference and the front-page skill treat what a new thing is and what
  it makes possible as the news. Work still under way is told at the size of
  what it already does. A test or a figure shows the capability; it does
  not replace it.
- A writing commission opens with the story as the desk would tell it, at
  the size the budget or reporting found. It hands the writer what the
  subject is, what it makes possible, the detail that shows it, the facts
  that answer the reader's first doubts and the limits that are facts about
  the subject.
- The writer puts what the subject is and what it makes possible at the top,
  as part of the news. Each limit is stated once, as a fact about the
  subject. Where the reporting holds a fact that answers a doubt, the writer
  prints that fact.
- Standards treats a page that tells a capability smaller than the record
  shows as announcing less, a material finding. It reads each limit as a
  claim about the subject. Its notes on what it could not examine go to the
  desk as a basis for decisions, not as text for the page.
- The finish sets the page beside the budget entry or reporting it came from
  and restores the size. It keeps the newsroom's procedure in `finish.md`,
  gives the lead its scale and can fold a story or brief into the story
  whose question it answers.
- The makeup can record a fold, so the desk can fold at the finish.

## Non-goals

- Story selection. The conference chose rightly on this day, and no change
  here reranks stories.
- The observer's and the reporter's craft. The budget carried the
  significance, and the reporting carried the count and the live run. The
  loss happened downstream of both.
- Rendering and publishing. `crates/gazette/src/render/` and
  `crates/gazette/src/publish/` are untouched, including where the
  disclosure prints.
- A shape or field for the commission, and any check that reads its text.

## Anti-goals

- A checklist. Each skill keeps its voice and gives its role a decision to
  make. No skill gains a list of required elements, and no question is
  repeated word for word at every checkpoint.
- Overclaiming. Telling a capability at its true size means telling what
  the work already does. It does not mean promising what it may become, or
  treating a proposal as a release. Invent nothing.
- A negative list. The craft says what goes in, positively.
- Code that judges journalism. The fold is a placement the desk chooses;
  the runtime checks only that every article has exactly one place.

## Constraints

- Everything in the repository is public copy, written for a reader who knows
  nothing of its history. Nothing in the craft carries witness marks, and no
  craft example names a Gazette edition.
- Worked examples follow
  [the worked-examples design](2026-10-15-worked-examples-design.md): real
  journalism or plainly hypothetical, credited in the sentence, quotations
  exact, at most three per skill, and each skill readable in one sitting.
- The tradition's tests stay where they fit. "Would a stranger stop?" fits a
  headline or a page; "What would a stranger tell someone at dinner?" fits a
  story, a detail or a pitch; "read it aloud" fits a sentence. No new
  parallel test is invented.
- The prose rules hold: describe the thing from the thing, with no sentence
  true of every story, no lists of negatives, no rhetorical questions, and
  no other sites or products named in the craft.
- Quality judgment belongs to the roles.

## The design

### Charter

Rewrite the paragraph that begins "Choose the news first" as a whole. Keep
its list of what news is and its point that a new thing is news for being
there. Add that the news of a new thing is what it is and what it lets
someone do, told at its true size, and that work still under way is told at
the size of what it already does. What it will lead to stays a question for
the reporting and for later editions, and the ambition behind it stays
context. In the next paragraph, the limit becomes a fact about the
subject, stated beside the claim it limits, once, when it changes the
meaning. "Every page tells a stranger what its subject is" gains "and why it
matters". The floor's sentence on limits stays as it is unless the new
wording above makes it a repetition, in which case the builder trims one of
the two.

### Desk: news conference

The talker paragraph keeps its range (a discovery people will talk about, or
the strongest competitor for the lead). It adds that the talker, like the
lead, carries what its subject is and what it makes possible; the curious
detail is how a stranger meets it. The paragraph on comparing contenders
gains the fold: when one entry answers the first question a reader would ask
of another (whether it works, who has it, what happened when someone tried
it), it belongs inside that story, and the conference commissions one story.
The lead gives its news a size: how many, whose, how far it reaches. The
skill keeps its three real cases (Woodhull, Ron Martin, Firefox). The
Firefox case already shows a release sized by one figure, and the builder
can point at it rather than add a case.

### Desk: write the front page

The storage-library hypothetical keeps its move: the headline and first
sentence say what a team can now do without a server. Its last clause,
"the page claims no more than the tests show", becomes a statement that the
tests are the evidence the page shows for that capability, with any limit
given as a fact about the library (for example, that it is a preview or
unmerged). The paragraph that asks for a first sentence that "introduces
the undertaking" says what that introduction carries: what the thing is and
what it makes possible.

### Desk: commission the writing (new skill)

A new desk skill, `commission-the-writing`, covers the commissions in
`budget-stories/<slug>.md` and `briefs/<slug>.md`, and new commissions the
first finish files. The commission opens with the story as the desk would tell
it to someone: what the subject is, what it makes possible and how big it is,
at the size the budget entry or reporting found. This is where the dinner
test fits, since a commission is a pitch to the writer. After that come the
detail that shows the capability (the test, the figure, the person), the
facts from the reporting that answer the reader's first doubts (including a
folded companion's facts), the limits that are facts about the subject, and
the retained sources. The commission says what to put in. What the newsroom
did or did not check stays with the desk. The skill carries at most two
worked examples, plainly hypothetical, showing a commission that hands the
writer a capability at its size. `desk/shift` names the skill where it
mentions those commission files, in one clause. `docs/gazette-newsroom-design.md`
lists it among the desk's skills.

A reported story's writer works from the reporting assignment and the
reporting. `assign` keeps its subject, the reporting question. Its opening
clause, "Begin with the discovery the reader should understand at the end",
gains the subject and its size: what the thing is and what it makes possible.
That way the assignment the writer later reads also starts from the story at
its size. The reporting's own opening paragraph, which the reporter's craft
already asks for, carries the rest.

### Desk: finish

The finish reads each page beside the budget entry or reporting it was
written from. Where the page tells its subject smaller than that record,
the finish restores what the thing is and what it makes possible. It reads
each limit as a fact about the subject. Standards' notes on what it could
not examine, and the newsroom's own procedure, stay in `finish.md`; where the
reporting holds a fact that answers the doubt, that fact goes on the page.
It checks that the lead gives its news a size. When a brief or story
answers another story's first question, the desk can fold it in two ways.
The first finish can return the receiving story for writing, with
`finish.md` naming the companion's facts and the source descriptors behind
them so the writer can cite them. Or either finish can revise the receiving
article itself. Either way, the makeup folds the companion.

`finish.md` is also the second-round writer's "desk's note". The finish
writes its instructions to the writer as what goes on the page. Standards'
notes on what it could not examine, and the newsroom's procedure, appear
there as the desk's reasons, apart from those instructions. The finish skill
keeps its Slate example and may gain one plainly hypothetical case.

### Desk: make up

One sentence: a story or brief whose news now runs inside another is placed
in `folded`.

### Writer: shift and write-tight

`writer/shift`: the news of a new capability includes what the thing is and
what it makes possible, and it goes in the first paragraph, as news and not
as background. The observer's entry and the reporting set the story's size.
Where the commission tells the subject smaller than they do, the writer
writes at the size they support and keeps the commission's shape. In the
desk's note, the writer carries out the instructions for the page; the
newsroom's account of what it checked stays off the page.

`writer/write-tight` is rewritten whole and keeps its three cases: the
USA Today writing guide, Ritchie and Wine. The Love Canal edit still cuts
familiar history, and the skill says plainly that what a new thing is and
does is the news, not familiar history. The Ritchie obituary already shows
a stranger meeting a subject through what it makes possible. A paragraph on
limits teaches that a limit is a fact about the subject, stated once,
beside the claim, and that where the reporting holds a fact that answers
the doubt, the page prints that fact in place of the doubt. The Wine
commentary carries the demonstration: the story stated what remained
("more work is expected before the final release is made") and answered
the reader's doubt with a fact about the software (some had used Wine for
years to run games and office software). The sync-engine hypothetical stays
or is tightened.

### Standards: check the facts and shift

`check-the-facts`: a page that tells a capability smaller than the record
shows, or leaves out what its subject is, announces less, and the finding
carries the same weight as an overclaim. Its repair names what the record
establishes. Each limit on the page is read as a claim about the subject. A
sentence about what the newsroom did or did not check gives the reader no
fact about the software, and the repair is the fact about the subject or a
cut. Material claims standards could not examine are named for the desk as
facts about the record. No new worked example: the shift skill's "Build
service closes to free users" already shows a headline that announces
less.

`standards/shift` gains, at most, a clause saying that a page's force
includes what its subject is and its size.

### Structure: the fold

`makeup.json` gains `folded`, a list of slugs. Every story and brief written
that day is placed exactly once among `lead`, `talker`, `stories`, `briefs`,
`held` and `folded`. A folded article is not published and is not held: its
news runs inside another story of the edition. The field defaults to empty,
so a makeup without it still parses. The runtime does not ask where the news
went. `finish.md` records that, as it records every move.

Code:

- `crates/gazette/src/handover.rs`: `Makeup` gains
  `#[serde(default)] pub folded: Vec<Slug>`, included in the placed-once
  check, with tests for a fold that parses and a slug both folded and placed.
- `crates/gazette/src/day/finishing.rs`: needs no logic change, since only
  placed and held articles are read. The builder confirms that and adds a
  test where the existing test support allows one.
- Struct literals of `Makeup` elsewhere (tests, `clock.rs`) gain the field
  if the compiler asks.
- `gazette/handover/makeup.md`: the shape's text and its hypothetical example
  include `folded`.
- `README.md`'s handover table and `docs/gazette-newsroom-design.md`'s makeup
  paragraph name `folded`.

## Judging the result

The caller's live test judges the change by the journalism. Run on the same
capture, the questions are:

- Does the talker say what the planner is and what it makes possible: plans
  that belong to the project and travel with it, which two offline
  contributors can sync into the same plan?
- Is each limit on the page a fact about the subject, stated once? Does the
  page print the facts that answer the doubt, such as the first live run,
  its repair and the three projects?
- Does the lead give the launch its size, and does it carry the answer to
  whether the tool works?

The desk exercise (`gazette exercise --exercise gazette/exercises/desk`) runs
the conference alone on the hypothetical Vellumquay budget. Its
`shared-downloads` entry is a capability, and `cache-guide` is a companion
that answers how a team tries it. The exercise can show whether the
commissions open with the capability at its size, whether limits appear as
facts about the subject, and whether the conference folds the guide into
the release. It cannot show the writer, standards or the finish.

## Design decisions

These calls were made without a partner to ask. Each says what it costs if
it is wrong.

1. **The charter changes.** The charter's sentence on ambition is the deepest
   reason the conference treated the planner as context. Changing the skills
   while the charter still says otherwise leaves every role reading two
   instructions that conflict. If wrong, the wording leans the desk toward
   unfinished work. The guard is that work under way is told at the size of
   what it already does.
2. **A new desk skill for the writing commission, not a section of
   `assign`.** `assign` already carries three examples and teaches a
   different decision, the reporting question. The commission is the point
   where the significance was lost, and a skill of its own gives it weight.
   Cost: one more skill in the desk's prompt and one entry in
   `doctrine::SKILLS`.
3. **The fold is a makeup field.** Without it the finish cannot fold a brief,
   because holding sends the brief back to tomorrow's budget as unfinished.
   A list is the least structure that lets the desk do it. Cost: a field
   the desk might misuse to drop a story. `finish.md` records the reason,
   and the reader's editor reads the page.
4. **The observer and reporter craft stay as they are.** Their output
   carried the significance, the count and the live run. Cost if wrong:
   later trials may show the loss starting earlier.
5. **No new real-journalism examples.** The existing cases (Ritchie, Wine,
   Hurd, Firefox, the build-service hypothetical) already demonstrate the
   moves, and pointing their commentary at the lesson keeps every skill
   within three examples. Cost: the limit lesson rests on commentary added
   to a case that was chosen for a different lesson.
6. **No commission shape and no code reading text.** Enforcing a commission
   section in code would mean code judging journalism. The structure lives
   in the skill as an opening paragraph, the same way `reporting.md` opens
   with the news. Cost: the desk can still ignore it, and the live test
   will show whether it does.

7. **A reported story's size comes from the reporting and a one-clause
   change to `assign`, not from the new skill.** The reporting assignment
   asks a question, and it should stay one. The reporting it produces opens
   with the news, and the writer reads that. Cost if wrong: the lead's
   writer gets no commission at the story's size, and the live test will
   show whether the reporting's opening is enough.
8. **A fold's facts travel in `finish.md`, not through new runtime inputs.**
   A returned writer gets no budget and no companion commission. The finish
   names the facts and their descriptors, and render accepts any retained
   descriptor. Cost: the writer depends on the finish to name the paths;
   when it does not, the desk can revise the article itself.
9. **The desk's reasons and its instructions to the writer share
   `finish.md`.** Giving the desk's procedure its own file would change the
   filing list and the writer's inputs. The craft separates the two instead.
   Cost if wrong: procedure keeps leaking to the page through the desk's
   note. The live test reads for exactly this, and a separate file is the
   next step if it does.

## Left to the builder

- The wording of every passage, within the constraints above.
- The hypothetical cases in `commission-the-writing` and `finish`.
- Whether the charter's floor sentence on limits is trimmed.

## References

- Shahani, *Building Reliable AI Systems* (Manning, 2026),
  `urn:isbn:9781633436732`, `Building_Reliable_AI_Systems.epub` (sha256
  `f7a4a2e0dadbfe6d`): `OEBPS/Text/chapter-2.html#p135`, §2.6.1 "Designing
  components of a prompt for reliability", read in full. It lists the
  prompt's instructions, context, focused input and explicit quality
  criteria as what steers the output. The inference that a commission made
  only of guards yields an underclaimed story belongs to this design.
- The reference library holds no journalism craft books. Searches of the
  cards for "journalis", "newspaper", "nut graf" and "news writing" found
  nothing. The journalism in this design rests on the cases the skills
  already cite.
