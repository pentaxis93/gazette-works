# Gazette work record

This is the authoritative record for Gazette's development objective, selected
implementation units, decisions, and progress. Supporting plans and evidence
remain subordinate. Gazette owns the outcomes recorded here, including any
consumer-driven changes required in another repository.

## Objective and current checkpoint

Build the autonomous newspaper described in the
[accepted design](superpowers/specs/2026-09-19-gazette-design.md). The publisher's
2026-09-19 review accepted the design at `c3c745e` and emphasized producing actual
journalism through small implementation slices. The design body remains unchanged
by this selection.

**Current stage:** **GAZ-1 planning complete; ready for implementation.** The
[implementation plan](superpowers/plans/2026-09-19-GAZ-1-first-story.md) preserves
the selected outcome and has independent approach assessment. No Gazette
implementation, identity provisioning, integration or publication is established.
This was standalone planning; no managed objective Run was started.

**Next action:** `$orchestrate GAZ-1` in Codex or `/orchestrate GAZ-1` in Claude,
starting with the explicit Gazette configuration and retained source baseline.
Host/DNS changes and public delivery remain later authorized work, after the
concrete implementation and operations contribution are reviewable.

| Unit | Useful completed outcome | Dependencies | Status |
| --- | --- | --- | --- |
| GAZ-1 | A reader can read one sourced story that Gazette autonomously selected, investigated, challenged, and published from the observed Commons material. | Seed/Commons access verified; exact delivered Run pin selected; dedicated Gazette profile and Caddy destination setup planned. | Plan ready; implementation incomplete. |

## GAZ-1: the first autonomous story

**Consumer.** A human or agent developer interested in what Commons or Gazette's
launch can teach them. The publisher can assess actual journalism produced by
the system, alongside the evidence and editorial decisions behind it.

**Useful demonstration.** An operator supplies the source/profile and publication
configuration and starts one finite reporting cycle. Gazette observes the available
Commons material, preserves its evidence, selects a question, investigates,
obtains a separate internal challenge, and makes its own publication decision.
An accepted story appears as a readable static web page bylined Gazette. The
operator supplies no headline, thesis, draft, or intermediate editorial decisions.

A supported decision to hold or decline is valid behavior. It does not satisfy
the first-publication demonstration, and must not be replaced with fabricated
significance merely to make that demonstration pass. Gazette's own launch remains
a candidate subject when the available evidence supports reporting on it.

### Requirements

- Verify the actual seeded source and Commons revision used. Preserve a timestamped
  baseline, source references, observation gaps, and sufficient evidence to recover
  the basis of material claims. Historical content is not labeled new activity.
- Use one saved coverage brief and one story dossier. Carry the editorial question,
  why it matters, sources, findings, assessment, decisions, and any reason to
  revisit it. Successive assignments read these records rather than reconstruct
  the investigation from conversation history.
- Implement the smallest complete path: observation, editorial selection,
  reporting, internal challenge, editorial disposition, and static publication.
  A reporter may use a small direct experiment when the question warrants it,
  retaining its method and results; no experiment platform is required.
- Use shared Run execution through the smallest suitable interface. Include only
  Method changes actually required for this reporting path, preserving existing
  supported behavior. Do not build a separate Gazette launcher or general-purpose
  workflow framework as a shortcut around the accepted boundary.
- Apply the accepted editorial charter: evidence-backed claims, explicit uncertainty,
  equal treatment regardless of affiliation, disclosure of Gazette's involvement,
  and internal review described honestly. All public activity uses Gazette's one
  configured identity; configuring it must not grow into identity management.
- Publish only the editor's selected revision. Retain the article, its supporting
  evidence, the editorial decision, publication intent, and target readback. Use
  those records to inspect an uncertain delivery before repeating it.

### Acceptance evidence

1. One actual story produced from verified Commons material by the autonomous
   cycle, with a clear question, supported finding or useful explanation, and
   relevance to the intended reader. A generated activity summary alone is
   insufficient evidence of the selected reporting outcome.
2. The retained baseline, brief, dossier, material source references, reporter
   findings, challenger findings, and editor dispositions agree with the article.
   A focused adverse case demonstrates that a material unsupported claim is
   repaired, narrowed, or held rather than passed directly to publication.
3. A reader can retrieve the intended static article and follow its source links.
   The result is recorded against the exact delivered revision. A local preview
   can support implementation review but does not establish public publication.
4. Reinspection or rerun preserves the earlier evidence and recognizes a completed
   publication. An uncertain effect is inspected before another attempt. Reuse
   existing Run lifecycle coverage for unchanged machinery; add only checks needed
   for changed behavior and the concrete reporting/publication risks.

Journalistic assessment and mechanical checks remain distinct. A successful
pipeline exit does not establish an interesting story, and one article does not
qualify the full daily newspaper.

### Dependencies settled in planning

**Source and identity.** The live seed at `https://seed.weforge.build` returned
Commons alone at `724e54d569ec4452744fd942247cbeae4b08a067`; inventory, allow
policy, the explicit `show=all` listing, metadata and HTTPS Git advertisement
agree. Bare `/repos` lists pinned repositories and is empty; it is not the seed
inventory. Preserve this [planning evidence](superpowers/evidence/GAZ-1-planning-source.json)
and capture a fresh product baseline at reporting time. Historical content is
not new activity, and local unpublished repositories remain outside the sources.
The publisher explicitly selected a **new dedicated Gazette profile/node** during
planning; provisioning and its concrete public key remain implementation work.
The local `babbie` profile is not Gazette's identity.

**Run.** Use the versioned delivered Method distribution
`4b71b59730ef5451b621a25569d9f4ba2e90c749`, whose generic entry and record-digest
contract support a Gazette-owned JSON record and return helper without a Method
refactor. Planning observed Method main advance from `c55c84f` to `ed7cc0c`,
integrating WM-16 instructions that couple the adapters to Superpowers. Select
GAZ-1's absolute pinned executable, not the mutable ambient command. A later
upgrade must demonstrate domain separation and coordinate any necessary Method
contribution with its owner. No Method source or occupied worktree was changed.

**Publication.** Select `https://gazette.weforge.build` on the existing WeForge
public-service VPS, using Caddy and immutable releases under `/var/www/gazette`.
The inspected installed configuration has only the seed site, and the Gazette
name did not resolve. The plan includes a small locked, conditional publication
operation and an owner-correct Caddy/account setup contribution in WeForge Ops,
initially inspected at `7205bda`. GAZ-1 owns this coupled outcome; no independent
operations initiative is selected. Finish the concrete changes and review before
requesting any missing delivery authority. No hosting, DNS or publication change
was performed or authorized by this planning-only request.

### Planning checkpoint — 2026-09-19

The [plan](superpowers/plans/2026-09-19-GAZ-1-first-story.md) defines four tasks:
source capture, a finite editorial commission through Run, exact-revision static
publication with uncertainty reconciliation, and target preparation/live acceptance.
Four editorial invocations form the normal path; supported early hold/decline and
reporting without a draft have explicit terminal paths. A hold remains insufficient
for the first-publication demonstration.

Independent assessment required one stable newsroom Run record to protect shared
state, serialized remote activation with predecessor comparison, and explicit
no-draft/terminal transitions. Their corrections and independent verification,
route provenance, source comparisons, tests and limits are retained in
[planning evidence](superpowers/evidence/GAZ-1-planning.md). Files, the delivered
Run interface and existing Caddy suffice; no SQLite, scheduler, deployment platform
or shared runtime refactor is selected. The accepted design and GAZ-1 boundary
remain unchanged.

Existing dependency checks passed: 79 adapter, 23 supplied-stage and 35
method-boundary tests; Method package/skill checks; 6 Ops topology and 25 installer
tests. These validate inspected dependencies, not an unimplemented Gazette.
Planning also checked installed pin bytes/modes, retained response hashes,
Markdown links, accepted-design preservation and whitespace. No product test,
reporting invocation or publication was performed. Return condition: the saved,
assessed plan and implementation handoff; implementation remains incomplete.

## Deferred work and launch boundary

GAZ-1 excludes the daily scheduler, full edition/archive/feed system, generalized
statistics infrastructure, a beat-management service, automatic source outreach
and reply handling, an experiment framework, and production-wide concurrency and
recovery qualification. Basic article sources and retained evidence remain in
scope. Future units should be selected after examining the first reporting result,
with further decomposition where each outcome is independently useful.

The accepted full-newspaper specification remains intact. In particular, continuous
observation must be operating before the publisher resumes the held repository
introductions. GAZ-1's single captured baseline and static story do not establish
that readiness. Daily publication, continuing memory, conversations, experiments,
corrections, statistics, feeds, and full shared-runtime qualification retain their
place in the launch objective, even when demonstrated in later units.

## Decisions carried from review

- **Design accepted, 2026-09-19.** Proceed to selection rather than another
  architectural revision. The accepted source is the consolidated specification
  at `c3c745e`; its updated status links back to this record.
- **Actual journalism first.** Keep changes needed for the first complete story
  together. Resolve routine mechanisms in its plan; avoid infrastructure units
  whose result is unused groundwork. If a dependency becomes disproportionate,
  apply plan-work's scope-feedback rule and preserve this consumer outcome.
- **Attention persists.** Treat the coverage brief as a home for questions Gazette
  continues caring about: why each matters, the evidence so far, and what would
  prompt reconsideration. These are revisable questions and hypotheses, not
  prescribed conclusions. One brief suffices; no new architectural subsystem
  is selected for an editorial worldview.
- **One public institution.** Internal role separation does not create reporter
  identities, external endorsements, or separate public personas.

## Scope evidence and limits

The starting checkout was clean at `c3c745e` on `gazette-dev`, with the design as
its only tracked project document. No authoritative work record or project
instructions existed. No Run registry or managed invocation was present. This
selection establishes the work record and its discovery from both harnesses.

Review reconciled the requested small slice with the full design's acceptance
criteria and preserved the distinction between an early story and full launch.
Validation passed for Markdown links, formatting and table structure, matching
Codex/Claude discovery guidance, and byte equality of the accepted design body.
`git diff --check` passed. No product tests, reporting run, seed observation,
identity provisioning, or publication was performed.
