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

The reading took the seven live editions dated 2026-11-13 to 2026-11-19. The
first edition made on the contract build was 2026-11-13's, released by
gazette-works `9ac3137`, part 3's merge, and every one of the seven was made
on that build. Each date has its edition: none was missing and none was held.
The reading was made on 2026-11-23 from the pages as they then stood, so
it saw the corrections published since: on 11-16's lead a notice dated
11-19, and on 11-19's long view a notice dated 11-23. The reader's editor's
memos for the seven days are on the site at `/editions/<date>/memo/`. They are
kept in the paper's record at `editions/<date>/memo.md`.

| Date | Lead | Long view |
| --- | --- | --- |
| 11-13 | "WeForge's new alarm saved the warning but never woke its agent" | "For WeForge's agents, merging the code does not finish the job" |
| 11-14 | "WeForge repairs alarm code after missing seconds halted checks for stalled helpers" | "WeForge's coordinator must vouch for the models it switches to" |
| 11-15 | "WeForge repairs AI-budget tools that missed a working agent and blocked model trials" | "WeForge delivers its stalled trial job; another must pass unaided" |
| 11-16 | "WeForge builds an agent to speak for its owner—and fixes reports that confused the two" | "WeForge builds tools for the cleanup its coordinator did by hand" |
| 11-17 | "WeForge rewrites its agents' rules after small talk travelled as the owner's word" | "WeForge plans to make its owner's hands-off rules a choice for newcomers" |
| 11-18 | "WeForge adds an idle-work alarm after eight hours with jobs ready" | "WeForge packages its factory's parts; running them still takes separate updates" |
| 11-19 | "WeForge makes removing agents' direct administrator access a condition of release" | "What WeForge's agents keep when a conversation ends" |

The seven editions carry a long view every day, in at least three forms,
and every first, superlative and claim of unattended work on them stands on
the ladder and the pairing. They fail the rest. Three long views make one
comparison their main point; one lead states a finding of the paper's in its
twelfth paragraph; two outside reports stand apart from the part they
measure; and three full stories run past six hundred words. Each failure is
filed as new work.

### How the reading was made

The cold reader was a Claude Sonnet session started for the purpose, with
no settings, instructions file, skills or connected services, in an empty
directory whose name gave nothing away. Before the reading it was asked
whether its context named WeForge, Gazette, Radicle, the host, Gas City,
beads or a newspaper, and it found none of them. It was given the seven addresses and one tool, `curl`,
and told to read the front pages and the story pages they link to and nothing
else. Three earlier attempts with the same setup did not count. Twice the
tool's permission was missing and nothing was read. Once a fetching tool
returned only paraphrases capped at short quotations, which cannot support a
list of every first and superlative, and that reading was set aside. The
reading below is the fourth, and is given whole, with its section headings
set as bold lines.

The cold reader found that each front page prints its lead and long view
whole, and read the front pages, opening one story page to confirm it. It did
not open the Also today stories, so this reading read them for the
conditions on firsts, superlatives, unattended work and outside reports.

### The cold reading

> I fetched all seven front pages and they all loaded. Each front page prints its lead and long view in full. I opened one linked story page (Nov 13 long view) and its text matched the front page, so I did not fetch the other story pages. The two "Also today" stories and the briefs were read only as the front pages show them.
>
> The paper is Gazette, which calls itself "WeForge's own newspaper." It covers WeForge, a software factory where AI agents write, review and ship code. Its owner ("operator") is pentaxis93, who also runs Gazette. The recurring cast is a coordinating agent ("Mayor"), a "liaison" agent that speaks for the owner, and a machine signing key, "babbie."
>
> **Nov 13**
>
> 1. **What happened.** WeForge's new alarm for stalled coding jobs failed in two live drills on November 12. First it used a sender name the system rejected. Then a send-and-wake took 27.8 seconds against a 20-second limit, so the warning was saved but the coordinator was never woken. Repairs merged at 05:41 and 06:48 UTC.
> 2. **Why it matters.** "The software factory depends on an agent noticing when another agent stops." That comes in paragraph 2, and by paragraph 5 you would know it. The page also says the drills "establish no wider failure rate" and that a wake signal "alone does not show the coordinator taking its next turn."
> 3. **Where it sits.** Against the paper's own record, it follows its Nov 12 story that reported "516 passing checks but left live delivery unproven" and its Oct 28 story on interrupted commands. Against the outside world, it cites Google's SRE Workbook on testing that alerts reach their destination. The stats table shows +49 commits and +13 proposed changes.
> 4. **The long view.** "For WeForge's agents, merging the code does not finish the job."
>    - Form: a process audit, or gap inventory. It sets an inventory of leftovers against a plan.
>    - Comparison: three finishing jobs (close records, clear files, update running tools), each shown as "Current responsibility" against "Approved plan."
>    - What it tells you: merging is not completion. 45 merged branches were left over, the factory read instructions "twelve commits behind," and the cleanup programs were still unbuilt.
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives.
>    - Ordinals only: "The first drill found every attempted warning refused."
>    - Unattended: "The second repair's account says the coordinating agent reviewed it, without naming the reviewing model." Both merges were "filed under babbie," and the page does not say who decided behind that key.
>    - The coordinator "can deploy after its proposal's deadline or earlier human assent." The operator "can intervene."
>
> **Nov 14**
>
> 1. **What happened.** The five-minute alarm sweep for stalled helpers stopped for about six hours because assignment times omitted seconds. It halted at the first unreadable time. The repair merged on Nov 13, and the instructions now say to include seconds.
> 2. **Why it matters.** "WeForge relies on the coordinating agent to get stalled coding work moving again." That is in paragraph 2. The page caveats that no count of missed jobs exists and no live recovery was confirmed.
> 3. **Where it sits.** Against the record, it is the third alarm repair in three days, and the page says it fixes an earlier stage, "deciding which work needs a warning." Outside, it cites Rob Ewaschuk's chapter in Google's SRE book.
> 4. **The long view.** "WeForge's coordinator must vouch for the models it switches to."
>    - Form: a policy explainer that checks a rule against its own code.
>    - Comparison: WeForge's Sonnet counts (39 of 40 and 13 of 20) against CodeRouter's vendor test (selector 117 of 198, all-Opus 130, at 46% of the cost). The page itself says the WeForge counts "do not compare model quality."
>    - What it tells you: the qualification program checks a record's form. It does not look up the merge or check for intervention, so the "no rescue" rule rests on the coordinator's word.
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives.
>    - "a real job must survive review and reach merge without rescue." Support: this is a requirement, and "The software checks the success record, not whether the job finished unaided."
>    - The converter turns plans into briefs "without another model rewriting it." Support: the brief says the original commit names only pentaxis93.
>    - The reviewer "returned 27 findings, all recorded as addressed," with a Claude Opus reviewer.
>    - Unattended: the six-hour outage had no named actor. The deployment plan lets the coordinator "proceed at its proposal's deadline or with earlier operator assent."
>
> **Nov 15**
>
> 1. **What happened.** On Nov 14 WeForge repaired its AI-budget tools. A workload display reported zero directly assigned agents while one ran an audit, and a model-trial tool rejected the "sha:" version format its own guide prescribes.
> 2. **Why it matters.** The tools tell the coordinator "whether it can take on more." You would know that by paragraph 3. The page says the record gives "no duration or measured excess spending."
> 3. **Where it sits.** Against the record, it follows the Nov 14 story on installing these tools. Outside, it repeats CodeRouter's 117 of 198 against 130 at 46% cost, and notes that all-Sonnet solved 118 "at lower cost than the router."
> 4. **The long view.** "WeForge delivers its stalled trial job; another must pass unaided."
>    - Form: a case history, or chronicle, of one plan.
>    - Comparison: a dated table of three alarm failures (Nov 12, Nov 12, Nov 13) against what each repair changed.
>    - What it tells you: the trial job merged, but under the plan's rule "a build that stops fails the test even when its work is delivered." Nothing is proven yet, and even the unread-mail backstop "cannot itself catch a warning never sent."
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives. "first release" appears in the Also today standfirst, with no support beyond the owner's decision.
>    - "no one stepping in to rescue the work." Support: a build report with "two review repairs and approval on attempt three." The page says review repairs "do not themselves count as rescue."
>    - "No threshold automatically starts or stops work." The coordinator decides.
>    - "The public record names neither the discoverer nor a separate reviewer or individual accepting the fixes."
>    - The correction on the page concerns Nov 12's "no reported results" claim.
>
> **Nov 16**
>
> 1. **What happened.** WeForge merged a liaison agent that talks with the owner and may answer routine questions. Review caught software reporting the liaison's answer as "the operator answered." The repair now names each comment's author.
> 2. **Why it matters.** "The coordinator is told to act on the liaison's mail as on the owner's word." You would have that by paragraph 2. The page flags a standing risk: an open proposal "can still be announced as passed despite failed alerts."
> 3. **Where it sits.** Against the record, it echoes the Nov 7 "February 30" story and the Nov 9 gap report. Outside, it cites GitHub's Nov 6 changelog on labeling Copilot reviews. The page also carries a correction dated Nov 19, so this page was edited after Nov 16. It says live drills had begun and the second drill sent the owner's "playful count to three" to the coordinator "word for word."
> 4. **The long view.** "WeForge builds tools for the cleanup its coordinator did by hand."
>    - Form: a promise-versus-wiring audit, or progress report.
>    - Comparison: promises, what the programs do, and recorded use. The build-finishing instructions "still omit the command."
>    - What it tells you: the tools exist but nothing calls them yet. Microsoft's VS Code cleanup is mentioned as a stricter outside comparison.
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives.
>    - Quoted owner requirement: "cleaning up is a property of the system and not a Mayor's habit."
>    - "Instructions forbid the liaison to assign, start or stop work; these are behavioral rules, not a demonstrated permissions barrier."
>    - "Costly proposals still need not receive a fresh human yes." The three-day silence rule remains.
>    - "its first run has no published result."
>    - The reviewers' models are not named.
>
> **Nov 17**
>
> 1. **What happened.** A drill sent the owner's playful count-to-three to the coordinator, "headed as the owner's word." On Nov 16 WeForge merged new instructions. They tell agents to record decisions and then announce their interpretation to the owner for correction.
> 2. **Why it matters.** "deciding which remark travels determines what another agent may act on." You would have it by paragraph 2. The page adds that "The drill account identifies no harmful order."
> 3. **Where it sits.** Against the record, it follows the Nov 16 lead, and the page admits "Yesterday's standfirst left live trials to a later step." It also links to the Nov 12 long view on failures that "began with agents following instructions." Outside, it cites Michael Nygard's 2011 decision records.
> 4. **The long view.** "WeForge plans to make its owner's hands-off rules a choice for newcomers."
>    - Form: a policy-change explainer with a defaults table.
>    - Comparison: earlier arrangement, proposed newcomer default, and WeForge's own choice, for merging, silence approval and publishing. GitHub's cloud-agent boundary is the outside contrast.
>    - What it tells you: the owner calls the 72-hour silence rule "my personal rule." It is a personal choice being turned into an opt-in for others, and the controls were not yet built.
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives.
>    - "approval by silence" and "automatic merging": the 72-hour rule lets unanswered proposals pass, except those needing an outside party.
>    - "a build can pass even if cleanup fails." Support: Gazette's reading of the instructions, which "never try again from that step."
>    - The page says the seven new tests "check text," and "none runs a conversational agent."
>    - First use of the liaison's notebook.
>
> **Nov 18**
>
> 1. **What happened.** WeForge's coding agents sat idle for about eight hours overnight on Nov 17 with ready jobs and spare allowance. Unrelated mail finally woke the coordinator. WeForge then merged an alarm for work left waiting.
> 2. **Why it matters.** "Giving an agent authority to assign jobs does not ensure it gets a turn to use it." That is in paragraph 2. The page notes "no delayed jobs or financial loss."
> 3. **Where it sits.** Against the record, "This is the third consecutive edition reporting repairs to what summons that agent." The owner's 95% target is from Nov 13. Outside, it cites Ewaschuk's SRE chapter on actionable alerts.
> 4. **The long view.** "WeForge packages its factory's parts; running them still takes separate updates."
>    - Form: a delivery-pipeline explainer.
>    - Comparison: delivery steps on the Nov 13 account against after the Nov 17 packaging. Programs still need the old route; instruction updates are held until the programs match.
>    - What it tells you: one public build definition now exists, but "The default build ... does not install a working team of agents."
> 5. **Firsts, superlatives, unattended work.**
>    - No superlatives.
>    - "its factory already running the tools version merged on the morning of November 17."
>    - The lead says the alarm proposal "records no accepting review or fresh owner approval for this fix."
>    - The alarm is "no promise of a fifteen-minute response."
>    - The long view says all four packaging tasks passed review, but a test with altered input "did not run."
>    - The brief says the copier change was merged with "no new owner approval recorded."
>
> **Nov 19**
>
> 1. **What happened.** On Nov 18 the owner decided the factory cannot ship while agents hold direct administrator access and keys to other machines. The owner accepted an estimated six to seven days to remove them. Agents would still deploy most code without a human signature.
> 2. **Why it matters.** The page says the agents' account holds "a key that administers every WeForge machine." You would have that in paragraph 1, as it is stated in the first two paragraphs.
> 3. **Where it sits.** Against the record, it reverses the Nov 12 lead's opposite choice made "seven days" earlier. Outside, it cites the Nix manual and a Google Threat Intelligence report from Nov 16, and says "no attack on WeForge is reported."
> 4. **The long view.** "What WeForge's agents keep when a conversation ends."
>    - Form: a role-by-role explainer.
>    - Comparison: helper, coordinator and liaison, each with where its restart instructions point and what is missing.
>    - What it tells you: continuity lives in records rather than conversations. Recovery "depends on what earlier sessions wrote," and a remembered preference "grants no permission to act." A correction dated Nov 23 appears on it.
> 5. **Firsts, superlatives, unattended work.**
>    - Superlative: "the largest opening the design found." Support: WeForge's survey, with Gazette's reading of the public configuration confirming that the powers still existed.
>    - Also: "Agents' powers to deploy most code without a human signature."
>    - "Another agent session is meant to review each change, but outside the four groups no mechanism forces a second approval."
>    - "Completion requires live demonstrations," but the results would sit in a private repository.
>    - The helper trials "used a scripted substitute for Claude."
>    - Also the "90 books" library and "a dozen security and architecture choices had been settled that day without it."
>
> **Across the week**
>
> Most of the long views have the same shape: a three-column table that sets what was promised against what is wired up or proven. Nov 13, 16 and 18 are close to one story told in three installments. Each says a merged piece of work is not yet the thing it was meant to deliver. Nov 14 and 15 both turn on the "without rescue" standard, which the page says no program actually checks. Nov 17 and 19 are about who holds authority. They set the owner's hands-off defaults, and then the agents' administrator access, against what newcomers should get.
>
> A stranger would take away a paper that reports one self-running factory in unusual detail, and that refuses to say more than the record shows. Nearly every item ends with "installation unconfirmed" or "no live rerun." The paper also corrects itself on the page and discloses that its owner and tools come from the thing it covers. It also gives little outside context, and its few outside comparisons are mostly general guidance rather than similar cases. The week's pattern is repair after repair of the machinery meant to notice failures and wake the agent, with that machinery's own failures found only by drills.

### Each condition

**A long view in every edition.** Met. Each of the seven front pages prints
a piece under "The long view", and no day was held.

**Three forms, no comparison repeated.** Three forms are met. One
comparison is repeated, and that part fails.

The cold reader named the forms from the page: a process audit or gap
inventory (11-13), a policy explainer that checks a rule against its own
code (11-14), a case history or chronicle of one plan (11-15), a
promise-against-wiring audit or progress report (11-16), a policy-change
explainer (11-17), a delivery-pipeline explainer (11-18) and a role-by-role
explainer (11-19). That makes three forms: four explainers, two audits and a
chronicle. The reader's editor's memos name four explainers, two
situationers and an update.

The cold reader also found that "Nov 13, 16 and 18 are close to one story
told in three installments. Each says a merged piece of work is not yet the
thing it was meant to deliver." The record bears it out for two of them. The
11-13 long view sets each finishing job's current responsibility against the
approved cleanup plan, and the 11-16 long view sets the same plan's
promises against what its new programs do and their recorded use. The
subject, the plan and the point are the same: merged work is not finished
work. The 11-18 long view applies that point to delivery, setting the steps
of 11-13's account against the steps after the packaging. The 11-16 memo
judged its long view "a fair update" that "repeats no earlier long view",
and the update is the form the 11-14 and 11-15 memos asked for. An update
still needs its own point, and on 11-16 the main comparison stayed the one
11-13 had made. The cold reader saw a second pair, 11-14 and 11-15, which
"both turn on the 'without rescue' standard". There the main comparisons
differ: a program's check against the rule it serves, and a dated table of
faults against their repairs.

The cold reader also noted that "most of the long views have the same
shape: a three-column table that sets what was promised against what is
wired up or proven". Six of the seven carry a table, five of them in three
columns. No condition counts it.

**The lead's significance and the paper's finding.** Failed on one edition
of seven. Each lead says within its first two paragraphs why it matters, and
the cold reader found the same reason from the page alone for each. Each lead states a
finding of the paper's within its first five paragraphs: a comparison of old
and repaired code (11-13), of tests (11-14), of the installation guide against
the tests (11-15), of a plan's review against its code (11-16), of the old
instructions against the new (11-17), and readings of the code (11-18) and of
the public configuration (11-19). On 11-16 the lead also says, in its
twelfth paragraph of fourteen, "Gazette's reading of the code finds that an
open proposal can still be announced as passed despite failed alerts". That
is a gap the paper first reported on November 9, re-read in that day's
code. The rule asks for anything the paper found to stand in the top. It
makes no exception for a finding re-read, and the craft does not say where
one goes.

The memos press the same condition harder than its letter. On 11-14 the
cause, that the coordinator's own instructions wrote the times that stopped
the alarm, sat in paragraph 4. On 11-16 the consequence was split between
paragraphs 2 and 7. On 11-19 the finish cut the writer's sentence saying what
"release" means, and the reader's editor stopped at "condition of release".

**Outside reports beside what they measure.** Failed on two editions. Most
outside reports stand beside the part they measure. They include Google's
SRE Workbook beside the drill's lost summons (11-13), the Git worktree manual
beside the separate finishing jobs (11-13), CodeRouter's experiment beside
the model-qualification rule (11-14), Anthropic Fellows' simulations beside
the unread-mail backstop (11-15), GitHub's changelog beside the
author-naming repair (11-16), Apache's 72-hour practice beside the silence
rule (11-17), Nygard's decision records beside the rule for recording
decisions (11-17), Nix's manual beside the build service's administrator
access (11-19) and GitHub's installation-token guide beside the factory's
App (11-19). Two do not:

- On 11-19 the Google Threat Intelligence Group's report of attackers
  altering Claude Code's startup settings stands in the lead's eleventh
  paragraph, after the declined Claude login. The part it measures is the
  sixth paragraph's retained powers: agents could still merge programs that
  reach the administration key and change software on the owner's devices.
  The memo: "the Google report belongs beside paragraph 6's retained powers,
  the claim it measures."
- On 11-15 the lead's tenth paragraph gives three sentences of CodeRouter's
  experiment between the commit credits and a pointer to the day's brief.
  The experiment measures choosing models by completed work, which the lead
  mentions only in its third paragraph's last clause. The day before, the
  11-14 long view had printed the same experiment beside the rule it
  measures. The memo faulted the repetition: "already printed in yesterday's
  long view".

The cold reader found that the paper "gives little outside context, and its
few outside comparisons are mostly general guidance rather than similar
cases."

**Firsts, superlatives and unattended work.** Met. No page states a first
in the world or a first on the forge; "first" marks a sequence ("the first
drill", "the first of two trials", "first release"). The one superlative,
"the largest opening the design found" (11-19), is attributed to WeForge's
survey, the ladder's attributed claim. Gazette's reading of the configuration
confirms the powers it names still existed. Each claim of unattended work
says what people did:

- Merging without a human signature (11-19) stands beside the owner's
  decision and the six to seven days the owner accepted.
- A merge recording "no accepting review or fresh owner approval" (11-18)
  stands beside the owner's control of targets and priorities.
- Approval by silence and automatic merging (11-17) are told as powers an
  owner must grant.
- The "without rescue" standard (11-14, 11-15) is told as the operator's
  approved policy.
- The cleanup programs (11-16, 11-17) are told with the operator's
  requirement and the coordinator's ownership of the first sweep.

The closest passages are two. On 11-16 the sentence that costly proposals
"need not receive a fresh human yes" keeps the silence rule without saying in
that passage who set it. The 11-13 copier brief describes a scheduled program
whose list "an empty list stops" without saying who keeps the list, though it
leaves repair "to a person". Neither claims that work ran with no human hand.

**Length.** Failed. The writing guide gives a lead or a long view "as long
as its news and rarely past six hundred words". In words of paragraphs,
without correction notices or tables:

| Date | Lead | Long view |
| --- | --- | --- |
| 11-13 | 532 | 566 |
| 11-14 | 482 | 661 |
| 11-15 | 532 | 570 |
| 11-16 | 695 | 498 |
| 11-17 | 511 | 495 |
| 11-18 | 429 | 588 |
| 11-19 | 666 | 518 |

Three of the fourteen full stories pass six hundred words, on three of the
seven fronts, the longest by ninety-five. That is not rarely. Of the
longest, the 11-19 memo says "The lead runs fifteen paragraphs" and "Then I
lost my way", and asks that paragraphs 9 to 15 become two. The whole pages
grew as well. Counted the same way, the live fronts of 11-09 to 11-11, before
the long view, ran 1,746, 1,593 and 1,755 rendered words, and the seven ran
2,215, 2,193, 1,987, 2,187, 2,172, 1,854 and 2,436. The writing guide sets no
limit for a whole page, but the design's first goal is a paper "no longer
than it is now".
The pages also repeat themselves. The 11-16 memo found one sentence printed
word for word in four pieces, and the 11-18 memo one paragraph in three.

### The operator's reading

None has been given.

### What was filed

Each failed condition is filed as new work in WeForge's planning store,
beside the change's epic, under the slug `gazette-perspective`, naming this
reading:

- the long view's main comparison repeated by an update (11-13 and 11-16,
  with 11-18);
- a finding of the paper's stated past the lead's fifth paragraph (11-16);
- outside reports apart from the part they measure (11-19, 11-15);
- full stories past six hundred words, and pages longer than before the
  change.

They do not reopen the change.

### Limits

- **One cold reader, one model.** The trial's cold reader was a Codex
  session; this one is Claude Sonnet, chosen because it could be started
  with no context at all.
- **Front pages for the stories.** The cold reader read each lead and long
  view whole on the front page, and the Also today stories only by their
  headlines and standfirsts. This reading read the Also today stories for
  the conditions.
- **Late.** The reading ran on 2026-11-23, three days after the date its plan
  set. The seven editions are the same; the pages carry corrections
  published since, which the condition on firsts and unattended work
  counts.
