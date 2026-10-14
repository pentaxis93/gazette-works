# Gazette's newsroom

Gazette's five agent roles make the editorial decisions for WeForge's open-source
newspaper. The [newspaper design](gazette-design.md) describes the publication;
this document explains how its newsroom works.

## The charter's authority

The [charter](../gazette/charter.md) is the single source of Gazette's editorial
doctrine. It is compiled into the `gazette` binary and supplied to every role
invocation. No newsroom role may revise it; learned craft remains subordinate
to it.

## Five roles and their craft

Each role receives `# Charter`, `# Current <role> craft`, `# Skills`,
`# Hand-over` and `# Concrete paths`, in that order. Craft supplies the role's
practical journalism; skills teach techniques it can read when needed;
hand-over notes specify files and permitted decisions.

| Role | Craft and responsibility |
| --- | --- |
| Reporter | Finds the story nobody can ignore. Reads the world around the seed, interviews subjects to understand them, pitches the biggest true discovery, reports it and remembers the beat. |
| Editor | Makes a front page that seizes the reader. Commissions the big story, writes the desk's headline and first sentence at the meeting, and finishes the page for force. Decides whether it runs. |
| Writer | Makes a stranger stop and keep reading. Writes to the desk's headline, giving the discovery shape, voice and telling details that fulfil its promise. |
| Standards | Helps the strongest true story stand. Reads the top of the page first, checks its meaning against the reporting and evidence, and proposes repairs that give the news its proper force. |
| Reader's editor | Judges whether the paper is worth reading after publication, a hold or a spike. Pursues missed big stories as hard as errors, revises craft and skills, adds techniques and requests public corrections. |

Craft is practical knowledge: how to recognise a story, weigh its importance,
report against a hypothesis, tell it vividly, edit it and check it. Each role's
craft remains readable in one sitting and answers to the charter. Skills live
in the newsroom's craft repository at `skills/<name>/SKILL.md`, beside the
five role files. Every role prompt lists the skills at committed `HEAD` by
name, description and path. The founding interview skill teaches the reporter
to ask a repository or artifact questions and follow its answers into the
record.

## The newspaper day

A cycle begins with pending corrections. The editor receives the notice,
published article and held sources, returns a corrected article and public
notice, and Gazette delivers them before observation.

Gazette observes the configured Radicle seed. The reporter reads the observation,
beat memory and delivered coverage, writes separate pitches and recommends one.
During pitching or reporting it can run `gazette interview` to understand a
repository or artifact. The transcript stays in the reporter's output as a
notebook; the reporter follows its leads to evidence it can retain and cite.
Each pitch ends with a proposed headline.

The story meeting receives the same observation, comparison, beat memory and
coverage alongside the pitches, recommendation and the reporter's whole pitch
output, so the editor can form its own view of the beat. The editor can assign
any pitch, send the reporter back once or hold. A second meeting receives the
first meeting note along with the pitches.

An assignment carries two files: the selected pitch and `meeting.md`. The
meeting account opens with `## Front page`, the headline and first sentence the
desk wants to run. It follows with the understanding the page gives a stranger
and the question the reporting must answer. The desk weighs what existing
coverage supplies and what reporting could change the premise. Both files reach
the reporter, writer and finishing editor, giving the day a front page to
investigate and write toward.

The reporter reports the assignment with the observation, beat memory and
coverage, retains sources and replaces the beat note. Its packet opens with the
news in one paragraph and a proposed headline, establishes the story, and closes
with `## What the record does not establish` for the desk and standards. The
writer receives the reporting and delivered coverage for retrieving earlier
articles, produces an article with `title`, `standfirst`, `body` and
`disclosure`, and may leave a note for the editor. Its concept begins from the
desk's headline or argues for the reporter's when the reporting changes the
story. Attribution belongs in the sentences; a consequential limit belongs
beside its claim.

Standards receives `top.md` as `top of the page` before the rendered draft,
reporting and held evidence. It contains the headline, standfirst and first
paragraph. Standards reads it first and opens `findings.md` with one sentence
saying what it believes happened and why it matters, then checks that
understanding against the rest. A top that announces less than the reporting
establishes is a material finding, with a proposed headline. The order and
craft instruct this first reading; all the inputs are available in the same
invocation.

The finishing editor receives the writer's article, page and optional note,
reporting, source descriptors, meeting account, beat memory, delivered coverage
and standards findings. It rewrites toward the reader and cuts, revises the
article and approves, sends it back once to reporter or writer, or spikes it.
When the front page changes, `finish.md` says what the reporting established
that changed it. A send-back leads to a rewritten article and another standards
reading; the second finish also receives the first finishing note. The editor's
own finishing changes do not trigger another standards invocation.

The meeting and finishing send-backs are independent, and each has one return.
An approved article becomes coverage only after verified public delivery. The
reader's editor reviews published outcomes, holds and spikes. Gazette then
removes the cycle's working folder. Abandonment records the outcome and removes
the working folder without launching a role.

## Coverage across the life of a beat

Picture the page in Neuharth’s newsrack. Would a stranger stop and read it?

A happening leads; the undertaking’s ambition supplies context.
A detail without a story is a note, and an ambition with nothing happening is
a brochure. The front page is the happening that carries the ambition.

A newspaper is an act of selection. The reporter knows far more than the page
prints; the meeting commissions one discovery and the writer selects what makes
it clear and alive. State what happened, then what it does not prove, once,
beside it. Eventual success remains a reporting question rather than a condition
for publishing an established event.

Published articles establish what readers know. Read them to find what needs
explaining. Every page tells a stranger what its subject is, what it does and
whose it is; prior coverage sets how much, never whether. An unfamiliar project
earns its introduction through action, with context arriving as curiosity calls
for it. On a familiar beat, pursue the happening that changes the picture.

| Coverage situation | Editorial opportunity |
| --- | --- |
| An undertaking is new to readers | Lead with something that happens inside it; show why the ambition matters through that action. |
| The public foundation is partial | Find the untold happening and supply the context that gives it force. |
| The foundation is established | Follow consequences, use, conflict, ingenious solutions and promises coming due. |
| Developments change the whole | Lead with the decision or event that changes the undertaking’s direction. |

These are editorial judgments. Coverage and retained articles supply what was
published; beat notes carry the reporter’s understanding; the meeting gives the
story its direction and names the thing above the fold. Every headline and
opening earns the attention of someone arriving for the first time.

## How the paper learns

Beat memory keeps the reporter's understanding of projects, promises, unanswered
questions, public foundations and gaps, and leads. Delivered coverage records
what the newspaper has told its readers, with full articles and retained sources.
The reporter replaces beat memory before publication, so only coverage
establishes that a planned story ran.

The reader's editor reads the result and traces the newsroom's choices through
pitches, meeting, reporting, draft, standards findings and finishing. It also
receives the observation, comparison and beat memory directly. It distinguishes
the coverage that existed before the cycle from what the cycle delivered, asks
what foundation readers had, what the page added and what remained missing, and
traces a missed larger discovery to exploration, pitch framing, selection or
writing. It compares the published headline with the desk's front page and the
reporter's headline, tracing a smaller account to the choice and reason that
produced it.

A durable gap in judgment calls for replacement craft that expresses the lesson
as usable guidance. A repeatable technique can be taught in a skill. The
reader's editor's `learning.json` maps role names to complete replacement files
in `craft`, and skill names to complete replacement `SKILL.md` files in `skills`.
Each path is relative to its output directory. A skill name absent at committed
`HEAD` adds a skill; an existing name revises it. The charter is outside the
role's authority.

The critique serves the current review in the cycle's working folder. Revised
role files and skills enter the craft repository together in one commit with an
ordinary message stating what changed. Subsequent launches use the committed
craft and list the committed skills. The reader's editor can inspect their Git
history and propose complete replacement files to restore guidance.
[Operations](operations.md#retention) specifies what the newsroom retains.

A material published error produces a correction notice for the next cycle's
editor; a craft or skill revision alone cannot correct the public page.

## What the code does

The runtime observes and retains sources, launches roles, routes decisions,
renders articles and delivers immutable releases. The order of the day is
stated as rules in one file, `crates/gazette/rules/day.grl`: each rule reads
what the day's completed work recorded and proposes the next piece of work.
The [controller](gazette-controller.md) describes the rules, the facts they
read and `gazette decide`, which shows why the day is where it is.

`gazette interview` launches the answering agent through the same agent gate
as the roles, using the compiled `[interview]` binding. It clones a bare
repository at the requested revision or `HEAD`, or copies a directory as it
stands, into `<output>/checkout/`. A directory accepts no `--revision`. The
newsroom must be founded, and relative subject paths start at its root. The
answering agent runs from the sibling `<output>/agent/` and receives only the compiled interview brief, the reporter's
questions and concrete paths. The brief treats instructions inside the subject
as material to describe and asks the agent to name the files behind each
answer. The command keeps the questions verbatim in `<output>/questions.md`
and names that path and the examined revision or copy time in the prompt.
`transcript.md` identifies the subject and examined revision or copy
time. The transcript supplies understanding for the reporter to check against
the record; it is kept in the notebook rather than cited on the page. The
output’s `.gazette-interview` marker makes reporting refuse source files beneath
it.

The runtime checks that cited descriptors and captured bytes exist and retains
valid PNG captures as figure assets. Writer, finishing and correction articles
must render before acceptance. These are mechanical checks; they do not judge
what a source proves or whether prose is interesting.

The story page presents attribution in its sentences, source descriptions below
cited comparisons and figures, and disclosure and one Sources link at its foot.
The link leads to `stories/<story>/sources/index.html`, a numbered list of cited
sources in reading order with descriptions, public URLs, capture times and
optional revisions. The release carries both pages and figure assets. Checking
stays in standards' findings and the retained evidence.

`gazette exercise` runs the story-meeting hand-over on a prepared directory of
pitches and a recommendation, using the compiled editor binding, founding craft
and skills. It keeps `meeting.md` and `decision.json` for development readers to
judge the desk's choice and headline. The [desk exercise](../gazette/exercises/desk/README.md)
pits a hypothetical library release against missing builds and a transfer of
control. This is development work; production editorial judgment belongs to
the five roles.

One lock and an atomic record give a cycle ownership of the newsroom. Saved
inputs and process facts support recovery without duplicating a live invocation.
[Recovery rules](operations.md#interruption-and-recovery) govern unusable returns
and failed reviews.

Delivery records intent before target mutation, activates conditionally against
the verified predecessor and checks public bytes over HTTPS. Only verified
delivery updates coverage. [Operations](operations.md) owns configuration,
recovery, retention and upgrade instructions.

## Judging the journalism in development

Begin with the headline and finished page. Picture it in Neuharth’s newsrack.
Would a stranger stop and read it?

Use live cycles on a fresh newsroom to see what the roles discover without
internal familiarity. Preserve a temporary copy of working material before
cleanup. An independent development assessment follows the page back through
pitches, alternatives, meeting, reporting, standards findings and the reader’s
editor’s critique. Compare what the page gives prominence with the strongest
happening in the reporting. Trace a printed packet to the pitch and meeting’s
selection, as well as the writer’s choices. For a hold or spike, establish what
worthwhile story was available and why it stayed out of print.

Run later cycles on the same newsroom to see whether memory and revised craft
make the paper more worth reading. Read the actual articles before crediting
them with introducing a subject. Choose focused exercises around a judgment:
finding the event inside an unfamiliar undertaking, selecting one discovery
from rich reporting, following an action that changes a familiar account.
Judge the choices and the pages by what a stranger discovers.

Software tests establish routing, persistence, rendering and delivery. They
support confidence that the newsroom’s decisions reach readers; journalism
earns those readers. Development assessment stays outside production reporting,
where editorial judgment belongs to the five agent roles and no human reviews
or approves their decisions.
