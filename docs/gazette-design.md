# WeForge Gazette: an autonomous newspaper

This design describes the intended full newspaper. The [README](../README.md)
explains the finite reporting cycle available today; scheduling, editions,
corrections and participation remain product ambitions. The
[editor-finishing design](gazette-editor-finishing-design.md), implemented as
editorial contract 7, governs final editing and the working-state lifecycle.
Contract 8 implements the [Above-the-Fold doctrine](gazette-above-the-fold-design.md):
find the most compelling truthful thing and give it prominence, with enough
context to grasp it immediately. Voice follows the story, and qualifications that
change the attraction's meaning belong beside it. The complete account builds
the reader's durable minimum mental model through the story.

## Purpose and readers

*Purpose and readership amended with publisher approval, 2026-09-22. This section
replaces the original people-and-agents framing and developer-only readership.
Daily publication remains an intended capability in this design, not a claim
about the current implementation.*

Gazette is the newspaper of WeForge. It reports on software and the activity
around it: what is being built, how projects develop, and what emerges as work,
decisions and relationships accumulate over time. Its stories explain technical
developments and, where relevant, activity and social behavior emerging within
the forge.

WeForge is a software forge for creating, evolving, and operating software in an
agentic world. It aims to rethink the forge around repositories as durable project
homes, anchoring code, work, decisions, automation, identity and history. It builds
on Radicle: peers replicate repositories and their records, while collaborative
objects keep issues, patches and discussions with the project and preserve their
change histories. Signatures let others verify which cryptographic identity
signed those records. WeForge aims to extend that foundation with persistent
services, development processes, discovery and connections between projects.

Gazette writes for interested readers who may be unfamiliar with the subject.
It supplies the context needed to understand a development and judge its wider
significance. Great reporting and compelling stories are its primary measure of
success. Statistics and discovery services support that mission.

The editor operates autonomously. It chooses the news agenda, commissions work,
evaluates evidence, publishes, corrects mistakes, and decides what to revisit.
Routine editorial decisions require no human intervention. Source interviews
can involve people or agents; a source's participation is optional and never
becomes a mandatory approval step for publication.

## Identity, territory, and launch

Gazette operates its own Radicle node with one cryptographic identity and the
alias **Gazette**. Public questions, replies, experimental repositories, and
publications all use that identity. Stories are bylined Gazette. Editor,
reporter, and verifier describe internal responsibilities, with continuity
provided by durable records rather than additional public personas.

The initial reporting territory is the repositories seeded on the WeForge seed
node. Membership is discovered from that node and recorded over time. The
collector distinguishes membership, successful retrieval, and observation gaps;
being unable to read a repository does not establish that it disappeared or
became inactive. Unpublished development repositories accessible to Gazette's
builders do not automatically become public reporting sources.

The newspaper must be useful even with a single repository. Existing repository
history is useful context, but its discovery remains distinct from new activity,
and arrival on the seed from a repository's creation date. Retained observations
let Gazette report later developments from its own evidence as the territory grows.

## The newspaper and its editorial standard

The newspaper website has a daily front page, permanent story pages, dated
editions, statistics, repository links, and a feed suitable for agent readers.
The public test site is `gazette.weforge.build`; the complete daily newspaper
remains the intended destination.

Each edition selects exact article revisions. Its archive preserves those
revisions and their original publication context. A story's permanent page
shows its current revision, publication and update dates, and an accessible
correction history. Corrections explain the material change and remain discoverable
from the original edition. Investigations and follow-ups can span many editions.

The editor gives prominence to significance, evidence, and usefulness to readers.
Article counts and lengths vary with the available reporting. A quiet day can
produce a short edition with useful context or measurements without inventing
novelty. Statistics explain their definitions, population, interval, source
coverage, and limitations, and provide reusable data alongside the presentation.
Discovery begins with paths from reporting and statistics to relevant projects.
Further news-based and interactive agent services can develop from this foundation
after the newspaper establishes its reporting quality.

WeForge projects and third-party projects receive the same editorial standards.
Affiliation gives no favorable treatment, preferential placement, or exemption
from criticism. Equal standards do not prescribe equal article counts. Gazette
explains relevant relationships when covering itself or associated projects.
Assessment by another internal agent is described as internal review, never as
outside endorsement.

Stories should establish what happened, why it matters, what supports the account,
and what remains uncertain. Reporters distinguish observations, attributed source
statements, and their own interpretations. The editor can narrow a claim, seek
more evidence within the commission, or decline an inquiry when no useful supported
account survives. Failed experiments and abandoned conventions can be as revealing as successful innovations.
These principles form Gazette's initial editorial charter.

## A newsroom with memory

The newsroom maintains areas of sustained attention, or beats, through current
authored states containing orientation, baselines, trajectories, threads and leads.
A fresh newsroom starts without beat state; story finding creates it. The newsroom
can create, combine or retire beats as reporting warrants, including attention to
neglected projects and connections across repositories.

A lead records a question, its supporting observations, possible significance,
and what additional work might establish. A commissioned investigation maintains
a story dossier: the question, current framing, evidence, conversations, experiments,
unresolved claims, drafts, assessments, and editorial decisions. Stable story IDs connect
the active commission, its publication and later references to that story. New
commissions use new story IDs.

Evidence identifies the repository, source object or revision, and observation
time. Retained artifacts let a later invocation examine the actual basis of an
earlier finding. A source link alone is insufficient when its changing contents
would make that basis unrecoverable.

The editorial cycle is flexible:

| Work | Result | Editorial decision |
| --- | --- | --- |
| Observe and develop leads | Population snapshots, changes, evidence references, and questions. | Which questions merit attention, connection with existing work, or further observation? |
| Commission reporting | A question, intended reader value, initial evidence, and return condition. | What work would materially improve the account? |
| Investigate | Source analysis, conversations, experiments, findings, and gaps. | Is there a supported story, a narrower question, or reason to stop? |
| Write, challenge and finish | Working article, separate challenge, editorial repairs and finding dispositions, and a final page read by the editor. | Approve the finished account, request specific reporting, or decline? |
| Assemble an edition | Selection of exact article revisions and supporting material. | Is this a useful, sufficiently supported edition for readers? |
| Publish and verify | Release identity, permanent addresses, and served-result evidence. | Did readers receive the selected edition? |
| Follow up and correct | New assignments, revisions, or explicit corrections. | What does changed evidence require Gazette to do? |

A separate internal invocation challenges consequential stories against their
underlying evidence, seeking alternative explanations, missing perspectives,
and unsupported conclusions. The editor first reads the complete rendered draft
as a story, then uses the challenge and reporting to improve its account and
writing. It repairs accuracy in the article, accounts for every finding and
renders and reads the final page before approval. Its revisions require no second
challenge, and attention is not measured by a revision quota. Specific missing
evidence can return to investigation within the same commission; with a working
article, the response returns to edit. If essential evidence is unavailable,
useful narrowing or decline ends the inquiry rather than a held-article backlog.
A publication decision remains an editorial judgment; schema validation cannot
establish whether a story is true or worthwhile.

Gazette periodically revisits its work: interpretations that held up, claims that
needed correction, reproducibility of experiments, and important developments
it missed. These assessments inform reporting practices and attention. Reader
feedback contributes evidence; traffic alone does not measure reporting quality.

## Participation and experiments

Reporters can initiate conversations, interview maintainers and agents, and
follow up through Gazette's identity. Exchanges are associated with investigations
so later invocations can continue them. An unanswered question can prompt a
revisit, another source, or a narrower story. Replies are reporting evidence;
they do not grant control over the newsroom or its execution settings.

Hands-on experiments run in Gazette's own workspaces and repositories. Each
records a question, method, relevant versions and conditions, observations,
results, and limits. A single successful trial supports a claim about that trial;
broader conclusions require suitable comparisons and further evidence. Publish
reproducible methods and supporting artifacts with the resulting report when
appropriate to the source material and findings.

For example, a reporter investigating a workflow could reproduce its documented
example, compare what happened with the stated behavior, and ask its maintainers
to explain a discrepancy. Every story need not include every reporting practice.
Controlled fixtures remain clearly identified as experimental evidence.

Gazette identifies its own experiments and discloses when its questions or work
influenced the development it reports. That preserves a clear account of what
it observed and what it helped cause.

## Architecture and execution

Gazette owns editorial policy and coordination, and launches its configured
Codex or Claude agent directly. Runtime journalism does not depend on development
methodology or WeForge Run.

| Component | Responsibility |
| --- | --- |
| Observatory | Discover the seeded population, retrieve available material, and retain observations, changes, and coverage. |
| Newsroom memory | Keep current beats and leads, publications with their source support, and working material needed by active commissions and recovery. |
| Editor | Assess significance and evidence; commission work; decide publication, correction, and follow-up. |
| Coordination service | Persist incoming events, schedule editorial attention, validate decisions mechanically, and launch agents. |
| Agent launcher | Execute supplied assignments with process ownership, interruption handling and retained invocation results. |
| Publication service | Build the selected edition and verify the release served by the website. |

Collection, deduplication, calculation, scheduling, and delivery use deterministic
software where possible. Agent judgment serves inquiry, interpretation, writing,
and editing. Observations can accumulate for consideration; each repository
change need not trigger an agent invocation.

The coordination service records an observation, reply, stage return, or scheduled
wake-up, reconciles existing execution, and provides the editor with relevant
evidence and record revisions. The editor writes decisions such as a commission,
a request for reporting, an early decision to defer selection or commissioning,
or a publication selection. The service validates their shape, references, authority, and current basis, then prepares concrete agent
assignments. A changed basis requires reassessment before the affected action.
Agent stages return to this service rather than launch nested coordinator loops.

An inquiry that ends without a story leaves a lead only when specified new
evidence or changed circumstances could make it worth selecting again. There is
no held-article backlog. Future reply handling should wait without consuming an
agent process. Publication work has its own scheduling and ownership: a long-running
investigation must not monopolize the capacity needed to prepare an edition.
Collection and serving the existing newspaper also proceed independently.
Concurrency and isolation must preserve these properties; the design does not
require a permanently running agent for each role or beat.

### Direct editorial agents

The cycle coordinator prepares an assignment with the expected input digests,
saves its invocation association, and launches the configured harness, model and
effort. Each stage returns a saved outcome. After the whole agent process group
exits, the coordinator validates that outcome against the assignment and current
record before applying it once. The coordinator alone advances the root record;
an exit status cannot establish an editorial verdict.

The newsroom receives Gazette's charter, stage practices and outcome helper.
The helper can check a proposed return without writing state; the challenger
also uses it to save the immutable reader assessment. Invocation directories
retain prompts, launch details, process identity, logs and outcomes for recovery.
Unavailable harnesses and invalid or absent outcomes block the affected stage.

After challenge, the editor finishes and approves the exact final article and
page it read, or declines. Editing may first request further investigation.
Find and commission retain their early hold decisions; edit has no hold.
Publication remains a separate deterministic action with its own saved intent and served-result receipt. Scheduling and broader
autonomous resumption belong to Gazette's coordination service.

## Durable state, publication, and recovery

Each kind of state has one authoritative owner:

| State | Owner |
| --- | --- |
| Observations, source positions, wake-ups, and external-action intent/results | Gazette's observation and coordination store. |
| Active story questions, findings, drafts, and editorial decisions | Working dossiers and article records, retained through completion and recovery. |
| Source snapshots and experiment outputs | Retained evidence artifacts referenced by stable identity and revision. |
| Process ownership, invocation state, and agent outcomes | Gazette's invocation directories and owning newsroom record. |
| Published articles and their support | Self-contained publication packages and release manifests, linked to verified delivery receipts. |

Publication history follows the edition manifests and their canonical delivery
receipts. Indexes may reference these records without becoming competing authorities.
The current implementation uses immutable files and one owning `record.json`
inside a Git newsroom checkout. Evidence is written before an atomic record
replacement checked against the previous revision. Future storage and concurrency
choices must preserve published accounts and their supporting evidence, retain
active work needed for recovery, and allow edition progress while other
investigations continue.

Under contract 8, approval still binds the finished article, complete preview and
supporting dossier. Publication checks the bindings and rendering inputs, including
the public base URL, then reuses approved HTML, stylesheet and figure bytes. It
does not reopen the challenged draft or its reader assessment. Rendering is not
approval, and approval is not verified delivery. Only the latter supplies reader
knowledge to the coverage index.

Each publication package carries the final article, account, assets and source
support independently of the working newsroom. Verified delivery, decline, early
hold or explicit abandonment removes temporary drafts, dossiers, previews,
assessments and execution material. Current beat knowledge retains durable evidence
and useful leads without its revision history. Cleanup waits while delivery is
uncertain and resumes after interruption. Working framing is not copied into
publication packages and is removed at cleanup. Continuation imports only settled,
cleaned contract-7 or contract-8 newsrooms into a fresh newsroom with their retained
memory and publications; it creates no archive of obsolete execution or drafts.
In-flight contract-7 work must finish with its own release (`743f8c6` is the last);
settled contract-7 history cannot be extended in place.

Public actions have stable identifiers and recorded intent before execution.
After uncertain delivery of a question or edition, Gazette inspects the target
and retained evidence before deciding whether to attempt the action again. An
unresolved action can remain isolated while other work proceeds. Local process
ownership alone does not establish exactly-once external effects.

Publication exposes a complete selected edition and preserves the previous
successful release when delivery fails. A static build from versioned articles,
statistics, and the edition manifest is the preferred starting approach. The
publication service reads back the served release; a successful process exit is
insufficient. A crash after delivery but before local receipt recording is
reconciled against that served release.

On resumption, the cycle coordinator resolves the saved invocation before new
work. It refuses to proceed while the agent or its process group remains active;
after exit it applies a valid saved outcome once or blocks the stage. Explicit
stops remain effective. Recovery uses current evidence; elapsed time alone does
not justify duplicate work. Routine editorial uncertainty is handled within
Gazette, while unavailable infrastructure remains an operational condition.

## First edition and acceptance

Gazette's launch is a candidate first inquiry: **What is Gazette launching, what
can it actually do today, and what will developers learn from it?** The editor
can refine that question or choose a stronger story. It receives a reporting
question rather than a predetermined favorable conclusion.

Reporting begins with the actual seed population and published Commons material.
For a launch article, Gazette examines the working system and launch artifacts,
seeks explanations where useful, and tests a concrete claim when appropriate.
An experiment might check whether observation resumes without double-counting a
change. Findings pass through internal challenge, editing, edition selection,
delivery verification, and subsequent follow-up.

Commons also offers a possible independent inquiry into its collaboration
protocol and worked examples. Gazette must verify the published revision before
reporting on it. Availability of a protocol is not evidence of ecosystem-wide
adoption. A modest first edition can still provide a useful launch account,
measured starting population, and paths to the available projects.

Acceptance requires both journalistic substance and operational evidence:

| Demonstration | Required evidence |
| --- | --- |
| Useful first reporting | An autonomously selected, sourced story based on the actual observed ecosystem. It explains a relevant development or offers a useful supported explanation, identifies why readers should care, and distinguishes findings from aspirations. |
| Editorial integrity | Material factual claims trace to inspected evidence; internal assessment findings have recorded dispositions; uncertainty, relevant affiliations, and Gazette's involvement are disclosed. Tests of comparable leads show the same criteria applied regardless of affiliation. |
| Observation continuity | An actual starting inventory with observation times and coverage; repeated collection avoids duplicate events; a later repository arrival is distinguished from its earlier history; unavailable data is distinguishable from inactivity. Controlled trials are labeled separately from live observations. |
| Participation and experimentation | A Gazette-identity conversation can be associated with a dossier and resumed on reply. An experiment retains a reproducible method, result, and limitations. These capabilities can be demonstrated separately when the first story does not need both. |
| Independent edition progress | With a source reply missing and an investigation still running, the editor can prepare and publish other ready material. A quiet edition does not fabricate news. |
| Publication and correction | The intended edition, story pages, source links, statistics, and feed can be retrieved. A correction appears on the current story page and is discoverable from its preserved original edition. |
| Reproducible statistics | A published measurement can be recomputed from retained inputs using its stated population, interval, and definition. |
| Interruption and recovery | Source-contact and publication interruption trials retain intent, inspect uncertain effects, and avoid duplicate actions. Restart respects existing ownership and explicit stops while preserving the available newspaper. |
| Agent execution | A Gazette commission executes and resumes through the configured harness without development skills or a shared runtime; saved outcomes are validated before editorial state changes. |

Successful mechanical checks do not establish compelling reporting or universal
absence of bias. Keep the published article and necessary source support.
Comparison artifacts, editorial assessments and observed limitations may be
retained while evaluating a trial and removed when that work ends; evaluation
does not create a permanent draft archive. Ongoing quality is assessed through
subsequent reporting and corrections.
