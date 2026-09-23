# Finding the story before commissioning it

Gazette's selection stage reads an observation and returns a commission. In the
Zero History trial (`20260922-3`) it read a fresh survey of two repositories it
had never reported on and commissioned a question about what the WeForge Commons
collaboration protocol lets participants decide after exchanging signed records.
The same return described the intended reader as someone who had never heard of
WeForge, Radicle or Commons. The story assumed everything the reader lacked, and
a larger story sat unexamined in the same observations: a project is trying to
rebuild the software forge around Radicle, and so far it consists of a shared
rulebook and a newspaper.

This document records the design that replaces that stage with two: story finding,
which answers *what is the story*, and commissioning, which answers *what must a
reporter establish to tell it rigorously*. It also replaces the coverage brief with
beat state that stays compact over years of publishing, and a derived index of what
readers have already been told. The design was implemented as editorial contract 6.
Editorial contract 7 retains that selection model and supersedes its permanent
working-history and legacy-continuation assumptions, as described below and in
the [editor-finishing design](gazette-editor-finishing-design.md).
Contract 8 adds the [Above-the-Fold doctrine](gazette-above-the-fold-design.md)
within those stages: compare candidates' truthful attractions and carry the
selected opening in `story.framing`. The dossier stores it as current top-level
`framing`, separate from `story.proposition` and `commission.reader_value`.
Commission turns its uncertainties into reporting questions; investigation tests
it through findings and limits, with both stages carrying framing unchanged.
Writing returns current framing with every article, and editing may replace it
with an article-bearing approval or investigation request. It is working material,
not a publication field or permanent packet archive.
The [runtime documentation](../README.md) remains the guide to the current cycle.

## The evidence for it

The trial's saved selection shows three things the return contract could not see.

The selector recognised the gap and absorbed it. Its own missing-context assessment
states that readers had not been introduced to what WeForge aims to provide, what
Radicle supplies, or why Commons is a separate repository. It then chose the
protocol question and asked the commission to give the reader a durable
understanding of WeForge, Radicle and Commons *before* explaining the mechanism.
Orientation became a preamble to a detail rather than the story.

The containing story was never a candidate. The brief returned three leads: the
protocol question, an open Gazette patch and a Commons issue. Nothing in the return
states what the two repositories together are. The practice asks the agent to
consider "the plausible questions the observed material can help answer", and a
question is what it produced. The commission's `question`, `why_now` and
`why_this_scope` fields let a reporting question stand in for a story.

Beat memory grows as a blob. The brief is a list of questions plus a coverage
assessment, and that assessment is copied verbatim into both the brief and the
commission. The selection context lists every delivered article for the selector
to read. After one story the brief is twelve kilobytes; the design assumes it will
be read whole at the start of every cycle for years.

## Stages and the boundary

The cycle becomes observe, find, commission, investigate, write, challenge, edit
and publish. Configuration names six stage types under `[agents.stages]`: `find`,
`commission`, `investigate`, `write`, `challenge` and `edit`. The example assigns
the `advanced` type to find and write and `general` to the others. That is
configuration; the design does not fix a tier per stage.

Observation stays deterministic and answers what exists and what changed. The
coordinator captures the baseline and computes the per-cycle change context as
today. The context no longer lists delivered articles or names the brief; both are
replaced by the memory described below. It remains bounded because it describes
one cycle's differences.

Find reads the change context, the baseline, the current beat state and the
coverage index. It returns an assessment of what is new, a set of candidate story
propositions, one chosen story or a reasoned hold or decline, the disposition of
every other candidate, and a revised beat state. The coordinator saves the
assessment and candidates as an immutable selection record for the cycle, creates
the story dossier at revision one carrying the story proposition and the selection
reference, and saves the beat revision. A hold or decline settles the cycle and
still saves the beat revision, so what was seen and deferred is retained.

Commission receives the story dossier, the beat state, the coverage index, the
change context and the sources the finder retained. Its starting point is a story,
not the repositories, and it cannot change the proposition. It writes the question,
reader value, return condition, source boundary, initial evidence, constraints,
kind and intended reader, as the commission does today, without a selection
rationale or coverage context. Those belong to the selection record. It may narrow
the story's scope within the proposition with a recorded reason. It may hold when
the story cannot be commissioned from available material; a hold ends editorial
attention, so it carries its own beat revision. There is no return path to find.
The result is dossier revision two, and investigation starts from it.

In contract 6, investigation and writing kept their contracts. The writer added
one field to the article: `establishes`, a list of plain-language propositions the story makes
available to later coverage. Challenge checks those propositions against the
rendered page, since they are claims about the article. Edit returns a beat
revision on approval or decline instead of a brief, and judges the article against
the story proposition and selection record. Under contract 7, an edit investigation
request leaves beats unchanged and returns `beats: {}`.

## Editorial memory

Two stores have different owners. Authored beat state holds current editorial
understanding and is revised by judgment. A derived coverage index holds what
readers have been told and is built mechanically from delivery receipts. The
durable record under contract 7 is the publications and their supporting material,
plus current observation and beat memory. Drafts, dossiers, selection records and
older beat revisions are working material removed when a commission ends. This
replaces the original design's assumption of a permanent archive behind beat state.

### Beat state

Beat state is one JSON document per beat, replaced whole at each revision.
Revisions are immutable under `beats/<beat>/revisions/<n>.json`. The record names
each beat's current revision. Gazette starts without beat state. The
finder may create a beat or retire one in its return. It reads every beat's scope
line and the full state only of beats its changes touch.

The document has five sections. Each is a list of short entries with an id, a
statement and references to durable evidence or known story identities:

- **Orientation**: what the beat covers, how the domain currently works, the actors
  and institutions and their relationships. An entry may name the delivered stories
  that established it for readers.
- **Baselines**: what normal looks like, with an as-of date, so deviation is
  visible.
- **Trajectories**: direction of travel across several stories, with those stories
  as evidence.
- **Threads**: developments, open questions, and claims or promises Gazette is
  following, each with why it matters and the condition that would make it a story
  or close it.
- **Leads**: candidate stories not yet told, each with its plain proposition, the
  larger story that contains it, what it assumes readers know, and why not now.

Each revision carries a revision note stating what changed, what was removed and
why. The note belongs to that revision and never accumulates.

Beat references must outlive the commission: source descriptors and captured bytes,
baselines, contexts or publication files. A story identity comes from the active
story, saved cycle entries or delivered coverage; it needs no surviving dossier.
Old beat revisions and their predecessor files need not remain. The governing rule
is that an entry stays only while it helps Gazette recognise, evaluate or pursue a
future story. Resolved threads, told leads, obsolete baselines and orientation that
a delivered story now carries all leave the state. The coordinator validates shape,
identifiers and references, and enforces one generous size ceiling as a backstop
against a state that has stopped being a beat sheet. The practice sets the actual
target: something an editor rereads at the start of every cycle.

### Coverage index

The coordinator rebuilds a content-addressed `coverage/<sha256>.json` from verified
delivery receipts, one entry per delivered article: story and cycle IDs, verification
time, title, standfirst, kind, beat, public path, `article`, `publication` and
`receipt` descriptors, and the article's `establishes` list. The record's
`coverage_index_ref` selects it. Only delivered articles count as reader knowledge.
Deferred and declined stories remain only as useful beat knowledge and leads,
without retaining their dossiers. At
thousands of stories the index is a few hundred kilobytes; the practices tell
agents to grep it, not read it.

### Retrieving history

Find and commission run in the newsroom with a shell. The practices say when to
look back: a candidate touching a subject with prior coverage means grep the index,
read what those stories established and what they expected, and inspect source
support in their publication packages when judging whether something reversed.
There is no search service or embedding store. The coordinator checks the delivery
receipt chain and package digests; it does not establish the truth of the article
or preserve every earlier editorial artifact.

Contract 8 continues settled, cleaned contract-7 or contract-8 newsrooms into a
fresh newsroom, carrying retained publications, observation and current beat
memory. It creates no draft or execution archive and provides no migration of
legacy briefs. In-flight earlier-contract work requires its own release; the last
contract-7 release is `743f8c6`, and the last contract-6 release is `84ec22f`.
Contract-7 history cannot be extended in place.

## Finding the story

The finder establishes what is new against three baselines. New to the world means
changed since the previous observation. New to Gazette means never observed. New to
readers means never published. Today's practice has footing for the first two only.

Candidates are story propositions, not questions. Each carries a proposition of one
or two sentences an unfamiliar reader could understand, its kind, its evidence, the
larger candidate that contains it or none, what it assumes readers already know
with the delivered story that established each assumption or null, why now, and
what follows if it is true. The practice describes the shapes a strong story
takes and requires the finder to climb the containing-story ladder for every
candidate. The plain proposition is itself the "can it be said simply" test. An
assumption list that is entirely null is itself the prerequisites test. Neither
forces a choice.

The decision names the chosen candidate and explains the choice against the
others. Every other candidate is folded into the chosen story, retained as a lead
with why not now, or dropped with a reason. No candidate count, scoring formula or
required order determines the choice. The difference between a new and a mature
beat needs no rule: on a new beat every candidate's assumptions are null and
orientation has value; on a mature beat the same orientation already sits in the
index and has none.

### Zero History under this design

The finder sees no beat state, an initial survey of two repositories and an empty
index. Its candidates include the protocol mechanism, the open writer patch, the
process-records issue, Gazette's own launch, and the containing story: a project is
trying to rebuild the software forge around Radicle for an agentic world, and so
far it consists of a shared rulebook and a newspaper that reports on it. Every
candidate's assumptions are null, and the four narrower candidates name the
containing story as what contains them.

The finder chooses the containing story, folds Gazette's launch into it as subject
and disclosure, retains the protocol explanation as a lead marked ready once
WeForge is introduced, and files the patch and the issue as threads with
conditions. The first beat revision records the two repositories as orientation,
the initial survey as a baseline, and those threads and leads. The commissioner
then commissions what WeForge claims to be, what actually exists at the observed
revisions, whose work it is, what is proposed versus built, and how it relates to
Radicle and to forges readers already know, for a reader who has never heard of
any of it.

The second cycle finds a beat with one delivered story. The protocol lead's
assumptions are now established, and the ladder above it is short.

## Verification and delivery boundary

Fixture tests cover the boundaries: find cannot return commission fields;
commission cannot alter the proposition; a hold at commission needs a beat
revision; edit approval and decline must return a beat revision while a request
returns an empty map; the index derives only from verified receipts; the ceiling
and durable-reference checks refuse a malformed state; continuation carries current
memory and publications only from settled contracts 7 and 8; and in-flight legacy
work is refused for new launches. They establish mechanics, not editorial judgment.

The acceptance trial is a rerun of Zero History from a fresh newsroom, followed by
a second cycle on the same newsroom. Whether the stories chosen are the ones a
strong editor would choose remains the publisher's judgment. This design does not
itself authorize deployment or a live trial.
