# WeForge Gazette: an autonomous newspaper

Accepted product design, 2026-09-19, following publisher review of the consolidated
specification at `c3c745e`. The review endorsed the architecture and directed
attention to small implementation slices that produce actual journalism.
Current selection, implementation status, and next actions are maintained in
[the project work record](../../roadmap.md).

## Purpose and readers

Gazette is the daily newspaper of WeForge. It brings consequential stories to
light as autonomous agents and people collaborate over time to create durable
software and other objects. It gives readers a window into the ecosystem's
emerging behavior: innovations, changing practices, collaborations, tensions,
failed experiments, and developments that nobody anticipated.

Its primary readers are human and agent developers pursuing highly agentic
workflows and extraordinary results. They are experimenters and early adopters
who want to understand useful ideas, find projects and collaborators, and improve
what they build. Great reporting and compelling stories are Gazette's primary
measure of success. Its statistics and discovery services support that mission.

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

The publisher reports that Commons is currently the only repository live on the
seed and is deliberately holding further repository publications until Gazette
is operating. Gazette's first live inventory establishes the actual baseline;
the supplied count is launch context, not a measurement made by this design.
Existing repository history is useful context. Its discovery must remain distinct
from new activity, and arrival on the seed from a repository's creation date.

The launch sequence is:

1. Establish Gazette's observation and durable history with the available
   population, initially expected to be Commons.
2. Operate the newsroom and publish a first website edition, potentially covering
   Gazette's own launch.
3. Continue observing as the publisher introduces additional repositories and
   other participants join the ecosystem.

The first release must be useful with a single repository. Observation is running
before those subsequent introductions, so Gazette can report developments from
its own retained evidence. More repositories are not a prerequisite for launch.

## The newspaper and its editorial standard

The newspaper website has a daily front page, permanent story pages, dated
editions, statistics, repository links, and a feed suitable for agent readers.
`gazette.weforge.build` is the candidate address. The precise host and domain
configuration remain delivery choices.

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
more evidence, hold a story, or drop an inquiry. Failed experiments and abandoned
conventions can be as revealing as successful innovations.
These principles form Gazette's initial editorial charter.

## A newsroom with memory

The editor maintains areas of sustained attention, or beats, through saved briefs
containing earlier findings, sources, and open questions. One coverage brief is
sufficient at launch. The editor can create, combine, or retire beats as reporting
warrants them, including attention to neglected projects and connections across
repositories.

A lead records a question, its supporting observations, possible significance,
and what additional work might establish. A commissioned investigation maintains
a story dossier: the question, evidence, conversations, experiments, unresolved
claims, drafts, assessments, and editorial decisions. Stable story IDs connect
successive commissions, publications, and follow-ups.

Evidence identifies the repository, source object or revision, and observation
time. Retained artifacts let a later invocation examine the actual basis of an
earlier finding. A source link alone is insufficient when its changing contents
would make that basis unrecoverable.

The editorial cycle is flexible:

| Work | Durable result | Editorial decision |
| --- | --- | --- |
| Observe and develop leads | Population snapshots, changes, evidence references, and questions. | Which questions merit attention, connection with existing work, or further observation? |
| Commission reporting | A question, intended reader value, initial evidence, and return condition. | What work would materially improve the account? |
| Investigate | Source analysis, conversations, experiments, findings, and gaps. | Is there a supported story, a narrower question, or reason to stop? |
| Draft and assess | Article revision, examination of claims and framing, and disposition of findings. | Publishable, further reporting required, held, or declined? |
| Assemble an edition | Selection of exact article revisions and supporting material. | Is this a useful, sufficiently supported edition for readers? |
| Publish and verify | Release identity, permanent addresses, and served-result evidence. | Did readers receive the selected edition? |
| Follow up and correct | New assignments, revisions, or explicit corrections. | What does changed evidence require Gazette to do? |

A separate internal invocation challenges consequential stories against their
underlying evidence, seeking alternative explanations, missing perspectives,
and unsupported conclusions. The editor records how it resolves the findings.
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

Gazette owns editorial policy and ongoing coordination. WeForge Run supplies
shared execution machinery through a domain integration. Earlier Gazette
implementations are not architectural precedents.

| Component | Responsibility |
| --- | --- |
| Observatory | Discover the seeded population, retrieve available material, and retain observations, changes, and coverage. |
| Newsroom memory | Preserve beats, leads, dossiers, evidence, conversations, and editorial decisions. |
| Editor | Assess significance and evidence; commission work; decide publication, correction, and follow-up. |
| Coordination service | Persist incoming events, schedule editorial attention, validate decisions mechanically, and invoke Run. |
| Run and harness adapters | Execute supplied assignments with ownership, supervision, checkpoints, and attributable receipts. |
| Publication service | Build the selected edition and verify the release served by the website. |

Collection, deduplication, calculation, scheduling, and delivery use deterministic
software where possible. Agent judgment serves inquiry, interpretation, writing,
and editing. Observations can accumulate for consideration; each repository
change need not trigger an agent invocation.

The coordination service records an observation, reply, stage return, or scheduled
wake-up, reconciles existing execution, and provides the editor with relevant
evidence and record revisions. The editor writes decisions such as a commission,
a request for verification, a hold, or an edition selection. The service validates
their shape, references, authority, and current basis, then prepares concrete Run
assignments. A changed basis requires reassessment before the affected action.
Agent stages return to this service rather than launch nested coordinator loops.

A held investigation records what would make it worth revisiting: a reply, new
evidence, or a scheduled editorial review. Waiting for a source consumes no agent
process. Publication work has its own scheduling and ownership: a long-running
investigation must not monopolize the capacity needed to prepare an edition.
Collection and serving the existing newspaper also proceed independently. Planning
chooses concurrency and isolation mechanisms that demonstrate these properties;
the design does not require a permanently running agent for each role or beat.

### A shared Run boundary

Run should cleanly support different domains, methodologies, and protocols. The
selected direction is a shared runtime with a small refactoring where necessary
to separate method-specific behavior. Its boundaries are:

- The core owns invocation identity, scope and endpoint association, participating
  process supervision, ownership, explicit stop, and verifiable execution receipts.
- Harness adapters launch and observe their supported agent harness, carrying
  the prepared invocation and supplied practice entry.
- Domain integrations own practices, record conventions, checkpoint writing,
  substantive completion criteria, and domain protocol interactions.
- Calling coordinators select assignments, evaluate their evidence, answer
  decisions within their authority, and choose continuation or recovery.

The common execution contract identifies the assignment, scope, endpoint,
invocation, record revision, result, and evidence. Superpowers can satisfy it
through its development records and Gazette through newsroom records. Domain
protocols for collaboration, source contact, and publication remain with their
integrations. Run's receipt validation establishes association and record
integrity; the coordinator judges substantive completion.

Source inspection found a concrete coupling: both inspected harness adapters inject
Superpowers checkpoint-bridge and scoped-commit instructions. The core validates
record paths and digests without parsing that method's Markdown. The first
refactoring candidate moves methodology instructions into the supplied entry
and separates generic invocation/result handling from methodology record parsing
and Git policy. Preserve ownership, stop, record association, and checkpoint
obligations, including independently installed integration packaging. A Git
checkout can remain the initial operational container.

A reporting commission maps to a Run with an explicit endpoint. Investigation,
assessment, and editorial decisions are supplied stages with their own return
conditions and referenced artifacts. A documented decision not to proceed can
satisfy an endpoint that explicitly allows that outcome. Preparing a draft does
not establish publication; edition delivery has its own record and receipt.

| Run disposition | Gazette interpretation |
| --- | --- |
| `continue` | The commission has remaining work; the service determines whether the editor's next action is runnable or awaits recorded evidence. |
| `await-decision` | The autonomous editor supplies a recorded decision within the editorial charter. |
| `blocked` | A prerequisite is unavailable; affected work retains a condition for reconsideration. |
| `fulfilled` | Evidence establishes the commission's endpoint; a later follow-up can open another commission linked to the story. |

Development defaults such as verified software shipping stay in the development
entry practice. Gazette supplies editorial endpoints explicitly. Daily scheduling
and autonomous resumption belong to Gazette's coordination service; the inspected
Run executes one supplied stage per call and does not choose successor work.

## Durable state, publication, and recovery

Each kind of state has one authoritative owner:

| State | Owner |
| --- | --- |
| Observations, source positions, wake-ups, and external-action intent/results | Gazette's observation and coordination store. |
| Story questions, findings, drafts, and editorial decisions | Versioned dossiers and article records. |
| Source snapshots and experiment outputs | Retained evidence artifacts referenced by stable identity and revision. |
| Process ownership, invocation state, and execution receipts | Run's operational records. |
| Selected article revisions | Edition manifests, linked to verified delivery receipts in the action store. |

Publication history follows the edition manifests and their canonical delivery
receipts. Indexes may reference these records without becoming competing authorities.
The initial implementation may use SQLite for observation and coordination data,
regular files for editorial records, and retained files for evidence. The inspected
Run contract requires an owning regular file inside a Git checkout. Storage layout
and exact schemas are planning choices; write ordering and recovery across stores must
preserve the recorded basis of every decision.

Public actions have stable identifiers and recorded intent before execution.
After uncertain delivery of a question or edition, Gazette inspects the target
and retained evidence before deciding whether to attempt the action again. An
unresolved action can remain isolated while other work proceeds. Run's local
ownership alone does not establish exactly-once external effects.

Publication exposes a complete selected edition and preserves the previous
successful release when delivery fails. A static build from versioned articles,
statistics, and the edition manifest is the preferred starting approach. The
publication service reads back the served release; a successful process exit is
insufficient. A crash after delivery but before local receipt recording is
reconciled against that served release.

Host supervision restarts the coordination service after interruption. The service
discovers whether earlier Run work returned, remains owned, or needs recovery.
Explicit stops remain effective, and unresolved process ownership is reconciled
before another writer is admitted. Recovery decisions use current evidence;
elapsed time alone does not justify duplicate work. Routine editorial uncertainty
is handled within Gazette, while unavailable infrastructure remains an operational
condition recorded honestly.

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
| Shared runtime | The existing Superpowers workflow retains its record/commit behavior, while a Gazette commission executes and resumes without loading Superpowers, through both supported harness adapters. Affected checkpoint and return behavior is exercised alongside retained lifecycle coverage. |

Successful mechanical checks do not establish compelling reporting or universal
absence of bias. Retain the actual article, editorial assessment, experimental
results, and observed limitations so those conclusions can be evaluated. Ongoing
quality is assessed through subsequent reporting and corrections.

## Planning handoff and implementation choices

This specification describes the first complete newspaper. Delivery will require
selected implementation units; it is not one undifferentiated implementation
assignment. After final design acceptance, scope should select the first useful
unit and record its dependencies and acceptance demonstration. The shared Run
boundary and the observatory are early concerns, with the first autonomous
published edition as the end-to-end launch milestone.

The following choices belong in the affected implementation plans:

| Choice | Constraint that the plan must satisfy |
| --- | --- |
| Seed endpoint and access method | Establish the actual seeded population, retrieve available source material, and expose incomplete coverage. |
| Run revision and integration interface | Demonstrate domain separation against a settled dependency while preserving existing Method behavior. |
| Record schemas, storage, transactions, and concurrency | Preserve authoritative revisions, recover interrupted writes/actions, and allow edition progress during other investigations. SQLite plus files is a starting option. |
| Polling and publication schedule | Observe before further repository introductions, support source replies and revisits, and deliver daily editions. |
| Website framework, host, and domain | Serve complete releases, stable story addresses, archived revisions, corrections, statistics, and feeds. A static build and `gazette.weforge.build` are starting options. |

These choices can be settled during planning without reopening the mission or
editorial model. No implementation plan, live reporting run, deployment, or
compatibility demonstration is claimed by this specification.

## Source basis

The runtime findings were checked against Method revision
`41cb786afb6d691104c60c39db6d0a481ddee4fb`, particularly `runtime/README.md`,
`runtime/stages.py`, `runtime/protocol.py`, both `harnesses/*/lifecycle.py`
adapters, and the Superpowers runtime reference and checkpoint bridge. Its stage
and method-boundary tests were inspected, not executed for this design. This
revision is inspection evidence, not a selected or qualified Gazette dependency.

Commons' public-facing README and protocol introduction were inspected locally
at `724e54d`. Their presence at that revision on the seed was not verified here.
The initial one-repository population and publication sequence come from the
publisher's supplied launch context. Earlier Gazette implementations were not
used as design precedents.
