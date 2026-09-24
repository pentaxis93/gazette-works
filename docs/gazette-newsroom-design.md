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
| Reporter | Finds the story nobody can ignore. Reads the world around the seed, pitches the biggest true discovery, reports it and remembers the beat. |
| Editor | Makes a front page that seizes the reader. Commissions the big story, gives the meeting a direction and finishes the page for force. Decides whether it runs. |
| Writer | Makes a stranger stop and keep reading. Gives the discovery a headline, shape, voice and telling details that fulfil its promise. |
| Standards | Helps the strongest true story stand. Reads the page cold, checks its meaning against the evidence and repairs material defects while preserving its boldness. |
| Reader's editor | Judges whether the paper is worth reading after publication, a hold or a spike. Pursues missed big stories as hard as errors, revises craft and requests public corrections. |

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
reader's editor reviews published outcomes, holds and spikes. Gazette then
removes the cycle's working folder. Abandonment records the outcome and removes
the working folder without launching a role.

## Coverage across the life of a beat

Start with the biggest true story a stranger would want to read. When an
undertaking is new to readers, commission what makes it worth encountering:
what it attempts, why now, who wants it and what exists. The reporter reads the
world around the seed to discover that significance. An attributed ambition
belongs in the story of an attempt; reporting need not settle its eventual fate.
The telling detail gives that story life.

Published articles establish what the audience has been given. Read them: a
name or an affiliation disclosure can leave the whole undertaking undiscovered.
Internal familiarity supplies no public foundation. On a familiar beat, pursue
the discovery that changes the account; when the undertaking itself changes,
give the whole another look.

| Coverage situation | Editorial opportunity |
| --- | --- |
| An undertaking is new to readers | Put its most compelling true story on the page; make the attempt and its stakes visible. |
| The public foundation is partial | Find the untold discovery that makes the undertaking worth understanding. |
| The foundation is established | Follow consequences, use, conflict, ingenious solutions and promises coming due. |
| Developments change the whole | Tell the reversal or new ambition at its full scale. |

Suppose, hypothetically, a forge for independently working agents has produced a
collaboration rulebook and a newspaper staffed by agents. A permission test also
finds a defect. For readers who have never encountered the undertaking, the
editor commissions its story. The defect can illuminate that attempt or become
a follow-up. Choose the story, then give its strongest part the prominence the
[charter](../gazette/charter.md#put-the-story-above-the-fold) demands.

These are editorial judgments. The coverage record and retained articles supply
what was published; the beat note carries the reporter’s understanding; the
meeting account carries the editor’s direction. No lifecycle database, entity
registry or score decides which story comes next. Every headline and opening
must earn the attention of someone arriving for the first time.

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

Would a stranger stop and read it? Begin the development assessment with the
headline and finished page. What discovery earns attention, and does the paper
give it full force? Bring Neuharth’s impatience with a buried attraction to the
judgment. A careful account that leaves the best story untold has missed its job.

Use live cycles on a fresh newsroom to see what the roles discover without
internal familiarity. Preserve a temporary copy of working material before
cleanup. An independent development assessment follows the page back through
pitches, alternatives, meeting, reporting, standards findings and the reader’s
editor’s critique. Locate the choice that found the story or lost it. For a
hold or spike, ask what worthwhile story was available to readers and why it
did not reach them.

Run later cycles on the same newsroom to see whether memory and revised craft
make the paper more worth reading. Read the actual earlier articles before
crediting them with introducing a subject. Choose focused exercises where a
judgment needs examination: the undertaking nobody has met, the missed larger
story, the follow-up that changes a familiar account. Judge the roles’ choices
and the resulting pages by the discovery they give a stranger.

Software tests establish routing, persistence, rendering and delivery. They
support confidence that the newsroom’s decisions reach readers; journalism
earns those readers. Development assessment stays outside production reporting,
where editorial judgment belongs to the five agent roles and no human reviews
or approves their decisions.
