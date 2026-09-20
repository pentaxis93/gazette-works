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

**Current stage:** **GAZ-1 accepted; first public story delivered and ready for reader review.** Source capture, editorial
coordination and static publication are implemented in the rebuilt MIT-licensed
public repository `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`, observed at `bfa9a36`.
Earlier assessments led to repairs; the historical checkpoint below retains their
provenance. Gazette’s dedicated identity/node and public HTTPS hosting are now live; the
first real editorial cycle approved and delivered [Why agreement can leave a
history unselected](https://gazette.weforge.build/stories/20260920-1-commons-selection/index.html).

**Current assignment — 2026-09-20:** The supplied public-test-newspaper plan
authorizes completing Gazette's own Babbie container/profile/node and the prepared
Ops hosting contribution, DNS/HTTPS and one autonomous public reporting trial.
Keep `cycle`/`inspect`; label rendered pages as a test publication. Preserve every
trial's baseline, software and practices, article, challenge, disposition and
release independently of rewritten history. Review the first result with the
publisher before selecting another development round; edition composition remains
a separate later unit. Existing MIT/history and identity decisions carry forward.

**Next action:** review [the first story](https://gazette.weforge.build/stories/20260920-1-commons-selection/index.html)
with the publisher, first as readers and then against its editorial evidence.
Do not choose another development/reporting round before that feedback. The
[final independent assessment](superpowers/evidence/GAZ-1-final-public-trial-review.md)
accepted candidate `fc7830b` and found GAZ-1 satisfied, with no blocking defect.
It records three nonblocking review topics: citation-heavy reading and mobile
overflow, unexplained terminology, and deeper reporting through actual evaluator
execution if that question is selected. **D-6 resolved:** consider a separate
public publication repository, with Gazette as sole delegate, **after the
first-story review**. Editions remain a later separately selected unit.

**Source integration.** Accepted runtime changes are folded into the rebuilt
six-commit MIT history, preserving the reviewed final tree and each intermediate
change’s meaning. The cited `bfa9a36` baseline remains publicly reachable through
`gazette-trial-20260920-1-source`. Exact old/new commit mapping, tree equivalence,
remote main/tag readbacks and post-publication source-link verification are retained
in the trial’s `history-equivalence.json` and final integration artifacts. The
legacy main checkout has unrelated uncommitted work and was left untouched.

**Trial preparation evidence.** [Full public trial record](superpowers/evidence/GAZ-1-public-trial.md). The corrected remote names the new public RID.
Rendering labels the home and article pages as a public test newspaper.
Runtime `b06b8bc` passes 73 tests; the independent final assessment also ran seven
focused checks successfully. The hosting assessment found and reviewed the
fixed-root SSH command and release-directory permission repairs; its remaining
SELinux key-label recommendation is implemented in Ops `1e6a525`, with 26 installer
tests passing. [Hosting assessment](superpowers/evidence/GAZ-1-hosting-public-trial-review.md).
The unsupported-claim exercise ran real challenge and editing against a synthetic
fixture in `/var/lib/orca/.local/state/gazette-trials/20260920-adverse`: four material
findings led to a retained hold, with publication disabled. This is adverse-case
evidence, not a public story. Full trial artifacts and Git bundles are retained
outside rewritten source history under `/var/lib/orca/.local/state/gazette-trials/`.

**Hosting checkpoint.** Ops `ea2060d` is installed as tooling version
`97281673a371a1713ecc`. Initial installation failed because sysusers scanned
unrelated FCOS declarations; compensation restored the prior tools/configuration.
The scoped declaration repair passed independent review and 26 installer tests.
A pre-existing `/boot` capacity health failure also prevented installation. The
publisher explicitly authorized removing the inactive `44.20260817.3.2` rollback
deployment; the running `44.20260829.3.1` remains unchanged, `/boot` fell from 92%
to 48%, and health passed without a reboot. The retry installed Gazette’s account,
Caddy site, confined operation and SELinux rules. Subscription bytes remained
unchanged. Account database comparisons with their pre-install backups show only
the intended Gazette additions, no unrelated changed or removed entries.

**Identity checkpoint.** Babbie Ops `d733d03697ea272105edd886e07791bf9d8042f1`
is integrated and published. Its assessed recipe created Gazette’s own key and
started `gazette-node.service`, using immutable image
`sha256:677eafcdffa53494564eea126f5e8c395be5df99336d36428ed647983e60e4c4`.
The node listens on port 8777 and has connected public peers. Its DID is
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`; its only mount is
its dedicated private profile. The operator projection contains exactly
`config.json` and `keys/radicle.pub`, and reports the same DID and Gazette alias.
Boot activation is configured; a reboot was not performed.
[Identity assessment](superpowers/evidence/GAZ-1-identity-public-trial-review.md).

### Previous completed advance
Invocation: wm5-20260920T114039Z-b7b9
Checkpoint: wm5-20260920T114039Z-b7b9-01
Predecessor: wm5-20260920T110748Z-8ca5-01
Phase: returned
Workspace/body: /var/home/core/src/.orca-worktrees/weforge-gazette/gazette2 / GAZ-1
Objective context: unchanged accepted design and GAZ-1 selection. The publisher
  additionally directed that the rebuilt implementation replace the superseded
  Gazette, that the Radicle configuration match the other public repositories,
  and that the contribution be reshaped before publication.
Assignment: publish the rebuilt implementation and reshape it; exclude the daily
  newspaper capabilities that remain deferred.
Observation: Gazette is published as a **new** Radicle repository,
  `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`, public, delegate babbie alone, threshold 1,
  default branch `main`. It is discoverable on the public network and is **not**
  yet carried by `seed.weforge.build`, which runs an explicit allow policy naming
  Commons alone. The superseded repository `rad:z4EJvKH61Wd77kD71fzmkM5SfM1x2` is
  abandoned; it was private and never seeded, so its identifier had no public
  value. Its 25 issues and 8 patches, all artifacts of the superseded
  implementation, were deleted before that repository was set aside; their titles
  are retained outside this repository with the dispatch evidence.
  A fresh repository was necessary rather than a replacement of the old one.
  Radicle refused to move the canonical branch onto the rebuilt history because
  the two share no ancestor, and refused to rescind the second delegate because a
  delegate removal needs quorum, which one of two delegates cannot supply. That
  second delegate is the publisher's own `mani` identity on a separate host this
  workspace cannot reach.
  The contribution was then reshaped. Reader-facing documentation lost internal
  planning vocabulary it did not define, and gained an explicit account of what
  the system has and has not done, so a reader arriving at a public repository is
  not left to infer that no newspaper has been published. An untracked residue
  file describing the abandoned repository's deleted issues was moved out of the
  tree. The history was reconstructed from a session log of implement-then-repair
  commits into commits that each explain one independently understandable change,
  preserving the reshaped tree exactly.
  The repository is now in its intended shape: MIT licensed, three delegates
  (babbie, mani and oreb) at threshold 1 matching the other public repositories,
  and carried by `seed.weforge.build`, whose allow policy was extended through the
  documented `apply-subscriptions` procedure after a read-only check confirmed the
  change added only this repository and left Commons untouched. The seed's own
  `.git` endpoint serves `main` at the licensed revision, so Gazette's collector
  can observe it exactly as it observes Commons.
  Branch `main` carries 72 passing tests. No live delivery has occurred, Gazette's
  identity is not provisioned, and GAZ-1 remains unaccepted.
Execution observations: the publication happened before the publisher's reshape
  instruction arrived, so the unreshaped history reached two public nodes. The
  publisher decided to leave the repository public and push the reshaped result,
  and separately authorized rewriting that published history. No conflicting
  coordinator handle is known.
Decisions: **D-3 resolved.** The launch became reportable by publishing the
  rebuilt implementation rather than by authorizing private material as evidence.
  **D-4 resolved, Radicle configuration.** `mani` and `oreb` are restored as
  delegates at threshold 1, matching Commons. No acceptance from either was
  required: with `babbie` the only delegate, one signature met the threshold. The
  earlier refusal was specific to *removing* a delegate, which needs quorum among
  the existing set.
  **D-5 resolved, licence.** MIT, folded into the first commit so every revision
  carries it, and declared in `pyproject.toml`. The copyright holder is recorded
  as WeForge; change it if a different entity should hold it.
Continuation: the repository is ready for a reporting run. Run a cycle against
  the two-repository territory to test whether the orientation duty actually
  changes the writing, then commission the plan's final assessment boundary on an
  actual article, its adverse case and a delivered readback. Gazette's own
  identity and the newspaper's public address remain unprovisioned and are
  prerequisites of a delivered story, not of a reporting run. Reason: the recorded
  endpoint is still reviewable implementation, and acceptance needs a published
  story. Evidence: this record, the reshaped history on `main`, and the dispatch
  artifacts under `/var/lib/orca/.local/state/gazette-dispatch/`.
Checkpoint complete: wm5-20260920T114039Z-b7b9-01

| Unit | Useful completed outcome | Dependencies | Status |
| --- | --- | --- | --- |
| GAZ-1 | A reader can read one sourced story Gazette autonomously selected, investigated, challenged and published. | Public Commons/Gazette seed; pinned Run; dedicated Babbie identity and prepared Ops hosting now authorized for completion. | Tasks 1–3 implemented; trial source `b06b8bc` passes 73 tests. Ops `ea2060d` deployed, integrated through `88893ca`; Babbie `d733d03` integrated and node active. Task 4 delivered one autonomous approved story. Exact release, 16 source links and repeat recognition verified. Final independent assessment accepts GAZ-1; reader review is next. |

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
