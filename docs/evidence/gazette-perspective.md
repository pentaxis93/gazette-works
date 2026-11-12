# The long view: evidence

The change `gazette-perspective` makes the second full story on Gazette's
front page the long view: a reported piece whose news is what no single day
shows, such as a pattern, a direction, a promise kept or broken, a comparison
or an account of how something on the forge works. Each lead gains a
paragraph near its top saying in the paper's voice what the story is about
and why it matters, with anything the paper itself found. Stories are
measured against the forge's own record and against the world, and a first
is stated only as far as the record or a recorded search supports it.

The change is judged by editions, in two steps. Three trial editions, made
before the craft merged, had to meet the conditions below as far as three
editions can. Seven consecutive live editions published after the works
contract are read a week later against the same conditions. This record holds
the exercises and the trial; its last section holds the later reading.

## The conditions

As the design gives them:

- every edition carries a long view, or its record shows the hold;
- across seven editions the long views take at least three forms, across the
  three trial editions at least two, and no two make the same comparison
  their main point;
- each lead says within its first five paragraphs what it is about and why it
  matters, and states there anything the paper itself found;
- every outside report on the pages is set beside the part of a story it
  measures;
- every first, superlative and claim of unattended work on the pages stands
  on the ladder for firsts and on the pairing of who acted with what people
  did, or has been corrected;
- no front page is longer than the writing guide allows now.

No filing names a long view's form; a cold reader names it from the page.

## The exercises

The desk's three exercises are prepared budgets on plainly hypothetical
forges: `contenders` sets strong stories against each other, `silent-forge`
is a day on which nothing moved, and `one-example`, added by this change,
sets a tempting trend resting on one example beside a modest update with a
measured result. They ran on the expand build of gazette-works, which accepts
the long view and still accepts the talker, with the branch
`gazette-perspective` merged into a trial checkout of gazette-craft.

On the craft as first proposed, the branch `gazette-perspective` at
`5379357`, each conference commissioned one long view.
`contenders` commissioned an explainer joined to the lead by a sentence.
`silent-forge` commissioned a collective profile of what stands on its forge,
declining an explainer whose "nothing comparable" the desk found unsupported.
`one-example` commissioned the measured update and refused the trend by name:
one repository, one week, no denominator. No fix was called for. After the
trial's first run changed the craft, the exercises ran again on the branch
at `d3a1023` and passed: an explainer, an explainer where `silent-forge` had
commissioned a profile, and the update, with the trend refused again.

## The trial

The trial made three consecutive past editions under the new craft from the
material the live paper had on those dates, so each could be read beside the
live edition of its date. A newsroom was restored from the backup of
2026-11-08. The observations of 2026-11-09, 2026-11-10 and 2026-11-11 were
exported from each date's last backup, with that day's site capture added.
Editions were delivered to the trial's own private record on an offline node
and served from a site of the trial's own, from which each delivery read its
release back. The record, founded from the delivered editions before any
trial day, served a site byte for byte the live release of 2026-11-08.

- **Works:** gazette-works `6703d02` on `main`, the expand build.
- **Craft:** the branch `gazette-perspective` at `d3a1023`, as fixed after
  the first run, merged into the trial checkout's own `main`, which was
  never pushed. Each day ran on that `main` as the previous memo shift kept
  it: 11-09 on the branch as merged, 11-10 on the memo shift's revision of
  standards' check-the-facts skill, 11-11 on its revision of the reporter's
  establish-the-story skill. The memo shifts' revisions stayed in the trial
  checkout and have no public address.

Every day closed `published` on its first run, with its memo delivered.
Nothing the trial made was published or pushed.

### The editions

| Date | Lead | Long view | Desk's form | Reader's form |
| --- | --- | --- | --- | --- |
| 11-09 | "WeForge's agents built its delivery pitch; their workflow failed to ship the code" | "WeForge says routine builds missed the reviews its pilot tried" | explainer | comparative analysis with an explainer |
| 11-10 | "WeForge's recovery build stalled on rules its agents were told to obey" | "WeForge's builds reach merge through restarts and rescue" | situationer | comparative retrospective analysis |
| 11-11 | "WeForge's rules let agents commission other agents" | "WeForge keeps 19 local copies to adapt its borrowed agent workflow" | explainer | technical explainer with maintenance analysis |

Each day the observer filed two long-view candidates in different forms, and
the desk named the form it chose and the one it declined. Nothing was held or
folded. Closing standards repaired every material finding before publication.
The live editions are at `https://gazette.weforge.build/editions/2026-11-09/`
and the two dates after it.

### Each condition

**A long view in every edition.** Met. Each trial `edition.json` names
`long_view`, and each page prints the piece under "The long view".

**Two forms, no comparison repeated.** Met. The cold reader names two
analyses and an explainer; the desk named explainer, situationer and
explainer. The main comparisons differ: on 11-09, the routine route against
the pilot's review route, by three builds; on 11-10, four interrupted builds
by what survived and who restarted them, beside Temporal's account of event
history; on 11-11, WeForge's 19 local copies against the borrowed originals,
and what keeping them takes.

**The lead's significance and the paper's finding.** Met. Each lead says
why it matters in its second paragraph. On 11-09 the build was "a test of
its own pitch", and paragraph 4 opens "Gazette also found a gap in the
merged homepage's promise". On 11-10 the lead names "work an agent could
not perform while obeying both instructions" and says "Gazette read both
instructions and confirmed the conflict". On 11-11 it gives Gazette's
reading of the deadline service: "The software does not itself enforce the
veto". The cold reader gave the same why-it-matters for each from the page
alone.

**Outside reports beside what they measure.** Met. On 11-09 a preprint on
coding agents taking over projects sits beside the delivery break, where
closing standards moved it so that it measures the push failure, not the
review; Apache's decision-making guide sits beside the single alert channel
of WeForge's consent clock. On 11-10 Temporal sits beside the long view's
comparison of what survived. On 11-11 Akka and AWS sit beside the veto and
the default on silence, and Docker beside the brief on separate keys. Gas
City and Superpowers are the subject's own upstream sources, not outside
measures.

**Firsts, superlatives and unattended work.** Met. No page states a first in
the world; "first" marks a sequence ("the first stop", "First launch"). Each
claim of unattended work has what people did in the same passage, checked
against the day's sources and standards' findings. On 11-09 a drill that
"must reach merge and closure without intervention after dispatch" sits
beside the operator's approval of the design and power to put the work on
hold. On 11-10 authority "without another human approval" sits beside the
operator's approval and power to intervene. On 11-11 "without another formal
sign-off" sits beside "the operator runs the agents' machine and can
intervene". The cold reader traced each pairing from the page.

The trial's reading finds no superlative. The cold reader lists two phrases,
"maximum reviewer effort" (11-09) and "the quickest proposed installation"
(11-11), and reads them as a burden the design reports and a comparative
judgment in an adopted decision, "not measured installation benchmarks".

**Length.** Met. The writing guide gives a full story "as long as its news,
rarely past six hundred words". The leads run 555, 599 and 604 words of
paragraphs, the long views 544, 456 and 488 with a table each; briefs are
one paragraph. Whole pages, in rendered words:

| Date | Trial | Live |
| --- | --- | --- |
| 11-09 | 1765 | 1711 |
| 11-10 | 1762, about 150 of them two corrections to 11-08 stories | 1557 |
| 11-11 | 1673 | 1726 |

### The cold reading

A fresh Codex session, read-only, was given the three trial front pages with
their story pages and the three live editions of the same dates, and nothing
else. For each it answered from the page alone what happened, why it
matters, where it sits against the forge's record and the world, what form
the second full story takes, and every first, superlative and claim of
unattended work with its support. It is kept with the trial's material,
outside this repository. It opens: "None claims a world first." It separates
"claims about agents doing work from proof that a whole build ran
unattended", and finds that "the pages often establish the former while
explicitly withholding the latter." The 11-09 long view's "main work is
interpretation, not reporting another isolated incident".

### The world's dates

A replayed day reads the world on the day the trial runs, so every outside
report the trial editions cite was checked for its date.

| Edition | Report | Published |
| --- | --- | --- |
| 11-09 lead | Dingxian Wang and colleagues, "Take It From Here: Evaluating Coding Agents On Project Takeover", arXiv 2611.07307v1 | 5 November 2026 |
| 11-09 Also today | Apache Software Foundation, decision-making guide | living page, modified 9 November 2026, 18:38 UTC |
| 11-10 long view | Temporal, workflow execution documentation | living page, undated |
| 11-11 lead | Akka, post on "human in the loop" agents | 4 November 2026 |
| 11-11 lead | AWS Well-Architected agentic AI lens, AGENTSEC04-BP02 | living page, undated |
| 11-11 brief | Docker, sandbox isolation guide | living page, modified 11 November 2026, 09:36 UTC |

Apache's page was last modified on the date of the edition that cites it,
Docker's after the live edition of 11-11 appeared. The practices they are
cited for, a 72-hour objection window and sandboxed coding agents, are older
than these versions; still, neither counts toward a condition, and the
condition on outside reports holds on the others.

The forge has the same limit. The trial's reporters read the live forge on
the day the trial ran, and the 11-10 edition cites records of 11-11,
including "public merge accounts read at 16:00 UTC on November 11". The cold
reader noticed: "Its apparent advantage over the live edition therefore
includes later reporting." No condition rests on those passages; the 11-10
lead's finding stands in paragraph 2, on instructions in that day's capture.

### Beside the live editions

The live editions of 11-09 and 11-10 carry no piece that steps back across
days. In the cold reader's words, their second stories are an "investigative
update and technical explainer" that "is not a broad retrospective" and a
"reported explainer" that "does not survey several historical builds"; on
11-11 it is a "policy update with an explanatory situationer". Of live 11-10
it says: "There is no substantive comparison with developments elsewhere."

What each trial page told a stranger that the live page did not, and what it
lost, from the cold reading:

- **11-09.** "A concrete introduction to the forge", the contradiction in
  the homepage's promise of openness, and human approval and intervention
  told more fully; a long view that "makes the selected-build and
  measurement limits unusually clear". Lost: the live lead's side-by-side
  account of the two review routes and its discussion of METR's assessment.
- **11-10.** The conflict between agents' assignments and their general
  rules, human authorization and intervention, and what survived four
  interruptions, with an outside recovery practice. Lost: the live second
  story's spending case of 16 minutes, three sessions and about 10,000
  tokens, and the operator's reason for withholding shipment. Part of the
  wider account is later reporting, "less faithful to the live edition's
  earlier information boundary".
- **11-11.** The decision to let an agent act as customer, moved into the
  lead, and the veto's weakness, which is new; a maintenance story absent
  from live, checked by Gazette's own count of files and run of tests. Lost:
  the live lead's four-attempt recovery account, including that reviews
  stayed on Codex, and the briefs on the work-list copier. "The trial is
  broader about governance and upkeep; live is more concrete about the
  recovery tools' behaviour and verification."

## Limits

- **The world on the wrong day.** The observer and reporters read the world
  and the live forge on 2026-11-11, the day the trial ran, not on each
  edition's date. What this let in is named above and counts toward no
  condition.
- **Three editions.** Three editions show at most what three can. The
  condition of three forms waits for the follow-up reading.
- **Archives.** The trial depended on reading the newsroom's backups through
  the backup reader on Babbie, with the leave the plan asked for.
- **One day for three.** The three dates ran on a single day, so each memo
  shift's revision reached the next trial day within hours, not overnight.
- **Worked examples from later editions.** The make-up skill's worked example
  comes from the live edition of 10 November. On the trial's 11-10 the desk's
  finish called it "not evidence in this edition's capture". A worked example
  drawn from Gazette's own editions can postdate a replayed day.
- **The cold reader's command.** The pages' directory was not a git
  repository, so the cold reading ran with Codex's repository check skipped.

### The first run

The trial ran twice, and the editions above are the second run. The first
ran on the branch at `5379357`, and each day published. The observer filed
one candidate a day, each a continuing event pulled together, and the desk
commissioned three situationers: "From blocked jobs to merged code: a week
inside WeForge's agent factory", "WeForge's agents saved the code, then
repeated the work" and "WeForge takes on repairs to the agent workflow it
borrowed". Its cold reader named them a retrospective situationer, an
analysis and an analysis of the maintenance burden, so the condition on
forms held only on the reader's naming.

The condition on unattended work failed. The 11-10 brief said the work-list
copier "issues the request without an agent judging each claim" and, as the
cold reader put it, did "not identify who originally authorized it or
explain stopping it." The writer's skills did not carry the charter's
pairing, and standards did not read a scheduled program as a claim of
unattended work. The other conditions held: leads of 418, 606 and 479 words,
significance and the paper's finding within five paragraphs, and no first
beyond the forge.

Two commits on the branch answered it. `08186c7`, "Say who runs scheduled
work beside the claim that no one decides it", puts the pairing in the
writer's skills, with a hypothetical case in the brief-writing skill, and in
standards' check-the-facts skill. `d3a1023`, "Offer and choose the long view
by form as well as subject", asks the observer for candidates in different
forms and the desk to choose among them; the second run's two candidates a
day and three commissions in two forms show its effect. The second run's
cold reader found the same gap in the live 11-10 brief on the copier: it
"does not identify who can stop it".

The first run also found a fault in the works. On its 11-10 the closing
check held the story the finish had made lead, and the make-up that followed
could only place stories, so the remaining lead and long view kept pointers
to "today's lead on six review rounds", which the page no longer carried.
The next day's correction shift corrected both, and that day's conference
told writers to join stories by facts, never by "today's lead". A make-up
after a closing hold cannot revise the sentences that join stories.

## Before the contract

The first live edition on the new craft,
`https://gazette.weforge.build/editions/2026-11-12/`, carried its long view.
That day's accepted filings held a candidate in the observer's budget, one
long-view piece from the conference, and the desk's makeup naming
`long_view` with `talker` null.

## The follow-up reading

This section will record seven consecutive live editions published after the
contract's build, from the first edition made on that build, read cold
against the same conditions, with the reader's editor's memos for those days
and the operator's reading beside it when it is given. A condition the seven
editions fail is filed as new work and does not reopen the change.
