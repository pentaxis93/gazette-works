# Gazette's newsroom

Gazette's five agent roles make the editorial decisions for WeForge's open-source
newspaper. The [newspaper design](gazette-design.md) describes the publication;
this document explains how its newsroom works.

## The charter's authority

The [charter](../gazette/charter.md) is the single source of Gazette's editorial
doctrine. It comes from the installed package and is supplied to every role
invocation. No newsroom role may revise it; learned craft remains subordinate
to it.

## Five roles and their craft

Each role receives the charter, its current committed craft, a short hand-over
note and concrete input and output paths. Craft supplies the role's practical
journalism; hand-over notes specify files and permitted decisions.

| Role | Craft and responsibility |
| --- | --- |
| Reporter | Knows the beat, keeps its memory, finds and pitches stories, and tests the assigned story against evidence. Asks what a detail reveals, what larger story contains it and why a stranger should care. |
| Editor | Owns the front page. Weighs pitches for significance, assigns reporting, improves the finished article and decides whether it runs. Names the specific reporting or writing needed when sending work back. |
| Writer | Makes the story accessible and worth reading. Leads with the compelling truth, gives context as the reader needs it and uses structure, telling details and figures to fulfil the headline's promise. |
| Standards | Reads the page cold, then checks consequential claims against reporting and retained sources. Distinguishes misleading defects from preferences about style. |
| Reader's editor | Reviews the outcome and the judgments that produced it, identifies durable lessons, revises role craft and requests corrections to material published errors. |

Craft is practical knowledge: how to recognise a story, weigh its importance,
report against a hypothesis, tell it vividly, edit it and check it. Each role's
craft remains readable in one sitting and answers to the charter.

## The newspaper day

A cycle begins with pending corrections. The editor receives the notice,
published article and held sources, returns a corrected article and public
notice, and Gazette delivers them before new observation.

Gazette observes the configured Radicle seed. The reporter reads the observation,
beat memory and delivered coverage, writes separate pitches and recommends one.
The editor can assign any pitch, send the reporter back once or hold. A second
meeting receives the first meeting note along with the new pitches.

The reporter reports the assignment, retains sources and replaces the beat note.
The writer produces an article and may leave a note for the editor. Standards
reads the rendered page and checks it against the reporting and held evidence.
The editor receives the writer's article, page and optional note, reporting,
source descriptors, meeting account and standards findings. It revises the
article and approves, sends it back once to reporter or writer, or spikes it.
A send-back leads to a rewritten article and another standards reading; the
second finish also receives the first finishing note. The editor's own finishing
changes do not trigger another standards invocation.

The meeting and finishing send-backs are independent, and each has one return.
An approved article becomes coverage only after verified public delivery. The
reader's editor reviews every completed outcome, including holds, spikes and
abandonment. Gazette then removes the cycle's working folder.

## How the paper learns

Beat memory keeps the reporter's understanding of projects, promises, unanswered
questions and leads. Delivered coverage records what the newspaper has told its
readers, with full articles and retained sources.

The reader's editor reads the result and traces the newsroom's choices through
pitches, meeting, reporting, draft, standards findings and finishing. A durable
gap in a role's judgment calls for replacement craft that expresses the lesson
as usable guidance. The charter is outside the role's authority.

The critique serves the current review in the cycle's working folder. Only
revised role files enter the craft repository, expressed as practical know-how.
Gazette commits them with an ordinary message stating what changed. Subsequent
launches use the committed craft. The reader's editor can inspect and undo craft
changes using the craft repository's ordinary Git history.
[Operations](operations.md#retention) specifies what the newsroom retains.

A material published error produces a correction notice for the next cycle's
editor; a craft revision alone cannot correct the public page.

## What the code does

The runtime observes and retains sources, launches roles, routes decisions,
renders articles and delivers immutable releases. It checks that cited
descriptors and captured bytes exist and retains valid PNG captures as figure
assets. Writer, finishing and correction articles must render before acceptance.
These are mechanical checks; they do not judge what a source proves or whether
prose is interesting.

One lock and an atomic record give a cycle ownership of the newsroom. Saved
inputs and process facts support recovery without duplicating a live invocation.
[Recovery rules](operations.md#interruption-and-recovery) govern unusable returns
and failed reviews.

Delivery records intent before target mutation, activates conditionally against
the verified predecessor and checks public bytes over HTTPS. Only verified
delivery updates coverage. [Operations](operations.md) owns configuration,
recovery, retention and upgrade instructions.

## Judging the journalism in development

Software tests establish routing, persistence, rendering and delivery properties.
Journalistic assessment uses live cycles on a fresh newsroom, then later cycles
on that same newsroom so beat memory and learning can affect its choices. Keep a
temporary copy of the working material before normal cleanup for that assessment.

An independent development assessment reads the pitches and alternatives,
meeting, reporting, finished page, standards findings and reader's-editor critique.
Did the newsroom find and tell the story a great editor, knowing the beat and the
reader, would recognise? Could a newcomer enter it from the headline? Did the
page make the strongest truthful story interesting, with honest limits? Do later
cycles show better judgment without overcorrection?

This assessment belongs to development. Production reporting and editorial
decisions belong to the five newsroom roles.
