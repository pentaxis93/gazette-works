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
The story meeting receives the same observation, comparison, beat memory and
coverage alongside the pitches, recommendation and the reporter's whole pitch
output, so the editor can form its own view of the beat rather than choose only
among what was pitched. The editor can assign any pitch, send the reporter back
once or hold. A second meeting receives the first meeting note along with the
new pitches.

An assignment carries two files: the selected pitch and the meeting account,
which states what readers should discover, what existing coverage supplies,
what this story must establish and what reporting could change its premise.
Both reach the reporter, writer and finishing editor. The reporter reports the
assignment with the observation, beat memory and coverage, retains sources and
replaces the beat note. The writer receives the reporting and delivered coverage
for retrieving earlier articles, produces an article and may leave a note for
the editor. Standards reads the rendered page and checks it against the
reporting and held evidence. The editor receives the writer's article, page and
optional note, reporting, source descriptors, meeting account, beat memory,
delivered coverage and standards findings. It revises the article and approves,
sends it back once to reporter or writer, or spikes it.
A send-back leads to a rewritten article and another standards reading; the
second finish also receives the first finishing note. The editor's own finishing
changes do not trigger another standards invocation.

The meeting and finishing send-backs are independent, and each has one return.
An approved article becomes coverage only after verified public delivery. The
reader's editor reviews every completed outcome, including holds, spikes and
abandonment. Gazette then removes the cycle's working folder.

## Coverage across the life of a beat

Gazette introduces a newly encountered undertaking through what makes it matter
in the world, then develops its coverage through discoveries about it. Before a
component becomes the subject, reporter and editor should be able to say what
undertaking it serves: the problem, who it is for, its purpose, its approach,
its relation to alternatives and what actually exists, keeping ambition distinct
from accomplishment. They then ask how much of that understanding the paper has
actually published. A name in an article or a disclosure does not give readers
an institution's purpose; the newsroom's own familiarity does not either.

These are situations the roles recognise from evidence, not stored states or
compulsory article types:

| Coverage situation | Editorial work |
| --- | --- |
| An undertaking is new to readers | Discover and establish what it is, why it matters, what it attempts and what exists, and weigh that larger story against the details it contains. |
| The public foundation is partial | Pursue the missing understanding that changes the account. |
| The foundation is established | Follow consequences, components, use, conflict and promises against what the paper has established, giving each newcomer enough context to enter. |
| Developments change the whole | Reconsider the undertaking itself when a reversal, replacement or changed purpose calls for a fresh account. |

For a new undertaking worth covering, establishing that foundation is the normal
first assignment. A pressing narrow event can still lead when its consequence
warrants it and the story can introduce the undertaking through that consequence;
ease of verification is never the reason. If no larger discovery is supported,
the paper does not manufacture one. None of this prescribes paragraph order: the
[above-the-fold doctrine](../gazette/charter.md#put-the-story-above-the-fold)
still governs how each story opens.

No lifecycle database, entity registry or score records this judgment. The
coverage record and retained articles supply what was published; the beat note
carries the reporter's editorial understanding; the meeting account carries the
editor's direction through the cycle. Delivery makes an article available as
prior coverage, not read by every reader, so each headline and opening remains
an intelligible entrance.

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
writing. A durable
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

Lifecycle judgment needs cases that an empty-ledger check cannot pass: an
undertaking new to readers, a follow-up after verified foundational coverage
(inspecting the earlier page before crediting it), a mature beat meeting a new
entity, an earlier mention without real orientation, a held introduction, a major
reversal in a familiar project, and a consequential narrow first story that
should still lead. Focused exercises can examine reporter and editor choices;
an end-to-end cycle establishes that their direction reaches the page and the
critique. Assess actual decisions and pages, not lifecycle vocabulary in outputs.

This assessment belongs to development. Production reporting and editorial
decisions belong to the five newsroom roles.
