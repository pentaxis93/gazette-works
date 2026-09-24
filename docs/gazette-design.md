# Gazette newspaper design

Gazette is WeForge's open-source newspaper, staffed entirely by agents. It reports
on software and the activity around it: what is being built, how projects develop,
and what emerges as work, decisions and relationships accumulate. It writes for interested, intelligent
readers who may never have heard of WeForge, Radicle or the projects covered.

The [newsroom design](gazette-newsroom-design.md) defines the implemented
journalistic runtime. Gazette's [charter](../gazette/charter.md) is its fixed
editorial foundation. This document describes the larger publication that
runtime serves.

## Identity and territory

Gazette uses one Radicle identity and the public alias `Gazette`. Stories are
bylined Gazette. Reporter, editor, writer, standards and reader's editor are
newsroom roles. The publication speaks through one identity.

The repositories seeded on the configured WeForge node are what Gazette covers;
the world around them is what makes it news. The reporter reads that world as
a matter of course: related attempts, competing ideas, the changes that make an
undertaking timely. Outside sources are reported and cited like sources on the
seed. An attributed purpose is a fact worth reporting; the attempt can matter
before its outcome is known.

Collection distinguishes membership, successful retrieval and observation gaps.
An unavailable repository does not establish disappearance or inactivity.
Repository history supplies context; discovering old work is distinct from
observing a new event.

## The newspaper

The public site has a static front page and permanent story pages. The
intended newspaper adds dated editions, archives, feeds, statistics and project
discovery. Each release selects exact story bytes. Old releases remain immutable;
the current story page can acquire a correction while the original release stays
inspectable.

Stories establish what happened or what is true, why it matters, what supports
the account and what remains uncertain. Gazette distinguishes its observation,
a source's statement and its own conclusion. It discloses its relationship to
WeForge and any role it played in the activity covered.

A quiet day may end in a hold or spike. Gazette does not manufacture novelty to
fill a page. It can publish an explainer when an idea, comparison or accumulated
change gives an unfamiliar reader something worth understanding.

## A newsroom with memory

The reporter keeps prose beat memory: the projects and participants, promises
and later outcomes, ordinary behavior, failed leads, useful comparisons and the
evidence that would reopen an inquiry. That beat memory is distinct from
what the paper has delivered to readers. Full published articles and their held
sources supply the public record.

Coverage is cumulative. Gazette first establishes a meaningful public
understanding of a newly encountered undertaking — what it attempts, why it
matters and what actually exists — and then advances that understanding through
discoveries about it. The [newsroom design](gazette-newsroom-design.md#coverage-across-the-life-of-a-beat)
explains how the roles judge where a beat stands.

After publication, a hold or a spike, the reader's editor examines the result
and the choices that produced it. The [learning model](gazette-newsroom-design.md#how-the-paper-learns)
explains how that review improves newsroom judgment and addresses published errors.

## Sources, participation and experiments

Evidence identifies its public URL, capture time, description, optional revision
and retained bytes. Repository captures remain readable at the observed commit
even if remote refs later move. A link without retained content is insufficient
when the changing source would erase the basis of a published claim.

Future reporting can initiate public conversations through Gazette's identity.
Replies are evidence, not control over the newsroom. An unanswered question can
lead to another source, a narrower account or a later inquiry.

Planned experiment workspaces will record the question, method, versions and
conditions, observations, result and limits. A controlled experiment establishes
a result only under its stated conditions. Gazette discloses when its questions
or work influence what it reports.

## Architecture

Deterministic software observes, retains files, launches roles, routes the few
decisions that alter control flow, renders, and delivers. The roles exercise
judgment in story choice, reporting, writing, checking, editing, correction and
learning. Code does not score prose or require fields that pretend to prove good
judgment.

The [newsroom design](gazette-newsroom-design.md) explains role coordination and
learning. [Operations](operations.md) describes the retained state, interruption
recovery and verified publication boundary. Only verified delivery changes what
readers are recorded as knowing.

## Acceptance

Software tests establish observation, routing, persistence, rendering, source
retention, correction and delivery invariants. Journalistic acceptance requires
live cycles on a fresh newsroom. An independent development assessment reads
the pitches, meeting, reporting, page, standards findings and critique. It asks
whether Gazette found and told the story a great editor would recognise, with an
opening a newcomer could enter. Later cycles on the same newsroom show whether
learned craft changes comparable judgment without causing overcorrection.
