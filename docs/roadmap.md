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

**Current stage:** GAZ-2 complete. The single continued trial autonomously selected,
reported, challenged, approved and delivered a complete explainer. Independent
reviews accept the implementation and post-trial repairs; all 110 tests pass.
GAZ-1's acceptance, original newsroom and public article remain intact.

**Completed assignment:** Fresh selection, complete-story reporting and challenge,
safe continuation, readable preserved publication, one live cycle, exact delivery
verification, and reader-first/process feedback are recorded in the
[GAZ-2 trial record](superpowers/evidence/GAZ-2-public-trial.md).

**Completed follow-up:** incorporated the publisher's Story #2 feedback through a
bounded README and editorial-practice correction. Independent review accepted the
changes and 64 focused tests passed. GAZ-2's completed trial and historical
acceptance are preserved. The publisher has now authorized the next reporting
cycle, followed by another review, in a fresh assistant context. Read-only status:
`python3 -m gazette inspect --config /var/lib/orca/.local/state/gazette-trials/20260920-2/gazette.toml --cycle 20260920-2`.

**Publisher feedback received:** Story #2 is a complete article and a major
improvement; its next weakness is narrative hierarchy. Retain the evidence and
material limits while selecting the detail readers need in the main story.
The [publisher feedback record](superpowers/evidence/GAZ-2-publisher-feedback.md)
also records the README's mistaken Gazette “operator” role. The updated
[recovery checkpoint](superpowers/evidence/GAZ-2-implementation-checkpoint.md)
retains the exact stopping point, local commits, evidence and qualification limits.

**Next action:** the fresh context should run one autonomous reporting cycle using
the reviewed hierarchy practices, continuing the settled `20260920-2` newsroom
into a fresh destination, then record another reader-first and evidence/process
review. The publisher explicitly requested this handoff after accepting the
corrections and authorizing their commit. The handoff is saved at
`/tmp/gazette-next-cycle-handoff.md`. Publish only an approved exact revision;
a supported hold/decline ends the cycle without retries. Source-code publication
and rewriting earlier published articles are not part of this assignment.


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
| GAZ-2 | Fresh territory assessment, complete article, safe continuation and readable preserved publication. | Accepted GAZ-1 and its settled newsroom; existing Run and publication target. | Complete: independent implementation/repair acceptance, 110 passing tests, one approved and verified public story, reader feedback recorded. |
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

## GAZ-2: fresh editorial selection and a complete next story

**Consumer and demonstration.** Developers unfamiliar with the covered projects
receive a worthwhile complete story selected afresh from what happened, what it
means and what readers need to understand. Uncovered foundational context matters
alongside significant developments and saved leads. Gazette chooses its subject,
headline, framing and verdict without an assigned replacement for Story #1.

**Requirements and acceptance.**

- Supply current and preceding usable same-source observations with exact refs
  and digests, membership/repository/public-activity differences and explicit
  gaps. No comparable history means an initial survey, not an invented empty
  territory. Distinguish recent events, newly observed material and unexplained
  subjects; unchanged Git heads do not establish inactivity.
- Assess published coverage separately. Save sourced coverage context and the
  rationale for attention now and level of detail in the existing brief/dossier.
  Preserve leads as memory, not a predetermined commission. A narrow mechanism
  needs a concrete reason when consequential broader context remains uncovered.
  Permit labeled explainers justified by reader value, without a novelty fiction,
  prescribed candidate count, scoring formula or affiliation preference.
- Retain eight-question reading notes for A Betrayal, Fight the Ship and The
  Secret IRS Files; translate their architecture into runtime editorial practice.
  Complete reporting supplies an accessible entry, significance, essential
  background, evidence, explanation, implications and open questions in flexible
  order. No word-count gate. Introduce terms when they become useful.
- Extend existing contracts with news/explainer metadata, sourced coverage context
  and an immutable article-bound reader assessment. Challenger reads the exact
  article and intended reader first, then dossier and sources, challenging choice,
  emphasis and completeness as well as accuracy. Editor can hold accurate but
  incomplete or poorly selected work. Keep four stages and exact challenged
  revision; substantive repair requires a later explicit cycle. Read legacy
  records without rewriting them.
- Keep cycle/inspect; add optional cycle --continue-from ABSOLUTE_NEWSROOM.
  Check source settlement, stops, ownership and unresolved effects, including
  approved-but-undelivered work, before import. Independently copy and verify
  evidence, source objects and editorial history; archive prior runtime/Run as
  inert evidence and start fresh execution without inherited approval authority.
  Atomic repeatable import retains revisions, cycle associations, coverage memory
  and latest verified delivery. Historical IDs remain inspectable and cannot be
  recommissioned. One guarded new-cycle transition serves both execution paths;
  holds preserve the latest delivered publication.
- Mark home excerpts as summaries with explicit Read full story links and test
  publication designation. Use numbered citations, backlinks, expandable
  provenance, exact-descriptor deduplication, mobile wrapping and keyboard access.
  Preserve prior public pages/assets byte-for-byte in later releases, version new
  assets, reject collisions and bind activation to verified previous delivery.
  Refuse unexpected remote state.

**Implementation plan.** Extend the existing file-backed contracts and practices;
no activity index, beat service or second execution framework is needed. Implement
observation/coverage inputs and complete-story contracts; add continuation and a
shared guarded cycle transition; improve rendering and release carry-forward.
Use focused failure tests where state/authority crosses boundaries, existing
suite for regressions, and desktop/mobile checks. Controller implements the
editorial and continuation path; a bounded routed worker may implement rendering
and release preservation independently. Commission a separate whole-result
assessment before any live editorial trial (including simplicity and interacting
state/authority risks). Record substantive changes and findings here.

**Verification and trial.** Exercise editorial reasoning separately from delivery:
new territory with unexplained foundations; a significant event competing with a
narrow saved lead; quiet territory warranting an explainer; incomplete observation;
accurate incomplete prose, unexplained detail and unsupported freshness. Expect
reasoned judgments, not a fixed headline. Test continuation isolation, historical
inspection, approval replay, holds/uncertain delivery, legacy records, citations,
page preservation and rendering. Then continue the settled GAZ-1 newsroom, save
actual baseline/differences, run select/report/challenge/edit once, and verify any
approved delivery, earlier pages/source links and repeat recognition. Preserve
code, practices and full trial evidence outside Git history. Record reader-first
feedback on choice, timing, big picture and earned detail, then process evidence.

**Exclusions.** Edition composition, scheduling, broader product design and a
separate publication repository remain deferred. Runtime reporting does not
inherit this repository's development methodology.

**Execution checkpoint.** Clean starting tree on existing isolated `gazette-dev`
worktree; implementation baseline and verification results will be recorded here.

**Publisher feedback incorporated, 2026-09-20.** The full editorial brief identifies
Story #1's central failure as treating an opening/summary as a complete story.
Every story is potentially the start of a continuing beat unless there is a
strong reason otherwise: assume the reader has never heard of the subject and
this will not be the last coverage. Establish a durable minimum mental model,
without exhaustive documentation, padding or a word-count gate. The suggested
700–1,200 words describes a possible natural scale, not acceptance criteria.
The eight exact reading questions and architectural observations are retained in
[reading notes](superpowers/evidence/GAZ-2-reading-notes.md). This feedback selects
GAZ-2 without altering GAZ-1's historical acceptance or evidence.


**Preparation evidence recovered.** The previous planning session's independent
assessments are retained at `/tmp/gazette-editorial-plan-resolution-eb48e90d15/`
and `/tmp/gazette-selection-plan-review-8de1f8e086/`; both accepted the plan's
approach with implementation and journalism still unverified. Their resolved
continuation detail calls for a complete inert source snapshot (including Run
journal), independent active source copies, source-lock/discovery checks, verified
receipt association, and completed-import recognition without the old source.
The first-reading ordering applies to the stage entry as well as its practice.
These clarify existing requirements, rather than adding a new selected unit.

**Verification checkpoint.** Starting baseline: `7552b01`, 73 tests passed.
Five focused editorial/context tests pass, including legacy compatibility,
article-bound immutable reader notes and separate HTML/article-record digests in
published coverage. A failing digest-domain regression was reproduced and fixed.
The live seed issues/patches APIs are reachable; this read-only preflight is not
the trial observation. Implementation review and the live cycle remain pending.

**Early independent assessment.** The configured `open`/`high` scenario mission
retained six executed editorial judgments and 30 contract checks in
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-scenarios-evidence/REPORT.md`.
It found the approach sufficient without added services or length gates. It also
found a malformed reader assessment could omit its four reading fields; a focused
regression reproduced this, and the consumer now validates their presence and
nonempty text. Its earlier coverage-digest finding was independently rechecked as
repaired. These synthetic exercises used one assessor, not separate live actors or
blinded human readers; they do not establish live story quality.

**Presentation checks.** A local preview using the retained first article passes
Chromium checks at 1280, 390 and 320 pixels with provenance closed/open, plus
keyboard disclosure, citation/backlink and full-story navigation. The initial
320-pixel overflow was traced to a long revision identifier in body prose and
fixed through wrapping. Evidence: `/var/lib/orca/.local/state/gazette-trials/gaz2-checks/`.
Earlier public pages will retain their original bytes and stylesheet; this preview
tests the new renderer without rewriting Story #1.

**Context recovery checkpoint — 2026-09-20.** The publisher warned of imminent
context compaction; work remains active. Resume from the detailed
[implementation checkpoint](superpowers/evidence/GAZ-2-implementation-checkpoint.md).
One continuation worker is still active; do not duplicate it or edit its files
until it settles. Publication's 22 focused tests and browser checks pass; the
whole suite still has continuation safety failures. Final independent review and
the single live GAZ-2 trial have **not started**. The checkpoint retains active
worker identity, concrete failures, evidence paths, authorization and exact next
steps so compaction does not cause repeated implementation or a duplicate trial.

**Pre-trial verification update.** The continuation worker settled. Four additional
regressions exposed missing archive verification on repeat, weak delivery verification
after a hold, and approval/delivery mismatch; these are repaired. All 106 tests pass
in both coordinator and independent reviewer runs. Source preflight confirms the
actual prior newsroom is settled and its retained release verifies. The final
review has reproduced one further blocker: requesting the source active cycle ID
can bypass the fresh-authority reset. Repair and covering assessment precede the
trial. The fresh trial configuration is prepared at
`/var/lib/orca/.local/state/gazette-trials/20260920-2/gazette.toml`; no newsroom has
yet been imported and no editorial stage or publication has run.

**Implementation accepted for trial.** The independent whole-result review found
one blocker (B1: source active-cycle reuse retaining authority), judged the approach
sufficient and proportionate, and independently passed 106 tests. The localized
guard rejects active and historical source IDs before copying while preserving
completed destination repeats. A separate covering assessment accepted the repair
and passed 40 targeted tests; the coordinator's final full suite passes **107 tests**.
The combined reports and source manifests are retained at
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-final-review-evidence/` and
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-repair-review-evidence/` and copied
into the second trial's evidence root. `git diff --check` passes. This accepts the
implementation for the one trial, not the resulting journalism in advance.

**Single trial in progress.** At 2026-09-20 17:59 UTC the coordinator launched
cycle `20260920-2` once, continuing the settled GAZ-1 newsroom. Source is pinned
at `07e9f1045136d55048d0e8771cccfdf49973da74`; its bundle, tar and per-file hashes,
practices, reviews and tests are independently retained in the trial root.
Coordinator process session 95540 owns the execution; do not launch another cycle.
The fresh observation is `baselines/cd5b437d5f0ae4318a89eb83bb6e3a6f95ddf06cd4efbf87d90f44cf78b271ff.json`;
full comparison is independently saved as `source-baseline-differences.json`.
Membership is unchanged, Gazette's public head changed from bfa9a36 to 7552b01,
and Commons remains at 724e54d. The earlier observation lacks issue/patch captures,
so current public activity cannot establish interval change or inactivity.

The trial exposed two retrieval defects, retained as honest baseline gaps rather
than silently repaired inputs. Continuation's file-only copy omits empty directories
required to recognize packed bare Git repositories (Commons loses `refs/`). The
preexisting named-remote fetch combines pruning a tracking ref with updating it;
a second fetch reproduces the conflict, while fetching the explicit URL succeeds.
Read-only real-source diagnosis and isolated reproduction are saved as
`source-retrieval-diagnostic.json` and `fetch-refspec-reproduction.json` in the trial
root. Let the one editorial cycle decide against its evidence. First record the
reader review and process feedback; then repair these concrete implementation
failures with independent assessment and focused verification, without another
live reporting round or rewriting the pinned trial evidence.

**Trial delivered and reviewed.** The [full GAZ-2 trial record](superpowers/evidence/GAZ-2-public-trial.md)
links the public explainer and reader/process review. Four editorial invocations
ran once and approved article `eb3cc4de` unchanged. Release `release-4db8c4c5ef90a56f3b157731f5be9d5bc5cb3bf5b96d6acad1c995299ddf28d7`
is delivered. Independent HTTPS readback matches all six release files; all 21
source links resolve with a browser request identity; 1280/390/320-pixel rendering,
expanded provenance and keyboard navigation pass. A completed-cycle repeat retains
the identical record and four invocations. The earlier page/assets and all 228
original newsroom files are unchanged. Full newsroom tar, file manifest, source
bundle/tar, practices, Run/editorial records and delivery evidence are retained
outside Git in the second trial root.

**Feedback before repairs.** The story is a defensible foundational explainer
that gives unfamiliar developers a useful distinction among claim support,
exact-version scrutiny and delivery evidence. It supplies a complete account and
earns its technical detail, though the headline and voice remain audit-like and
the timing/reader-stakes case could be sharper. Selection weighed actual changed
materials and uncovered context against other leads; challenge and editing
sustained both facts and choice. The review is not a blinded comprehension study
or evidence of routine news judgment across a larger territory.

The trial's empty-directory copy and fetch-refmap failures, plus an activity-count
contradiction noticed by selection, were reproduced locally. Repairs preserve and
verify empty archive directories, fetch the configured URL without the conflicting
remote refmap, and mark count mismatches as explicit gaps. All **110 tests pass**;
47 focused checks pass. Covering independent review is pending. These repairs do
not rewrite the pinned trial baseline/runtime or establish a second live trial.

**Final acceptance checkpoint.** The covering post-trial assessment at
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-post-trial-review-evidence/REPORT.md`
accepts all three localized collection repairs with no blockers and independently
passes 47 fixture checks. Combined with the earlier whole-result/B1 reviews, it
covers the final implementation. The coordinator's final suite passes 110 tests.
Representative source links also render their pinned README/protocol content in
Chromium, beyond the 21-link HTTP check. Trial inputs and article bytes remain
unchanged; the repaired collector is verified through fixtures, not a second live
cycle. Code/practices, full newsroom, source objects, four-stage editorial history,
reviews, delivery and reader feedback remain independently recoverable outside Git.
No further reporting or deferred product work was selected.

## GAZ-2 publisher-review follow-up: editorial hierarchy

**Scope and supplied design, 2026-09-20.** The publisher's detailed feedback
supplies the editorial rules for this bounded correction: preserve complete
stories and precise distinctions, organize around a central finding, subordinate
mechanism and proof to reader understanding, keep material limitations prominent,
and perform reader/evidence passes. Remove the README's mistaken “operator” role
and its live-charter counterpart. This follows GAZ-2's reader review; it does not
reopen the historical trial or select a successor reporting round.

**Plan.** Correct the README directly and retain the publisher's assessment
separately from the assistant's earlier verdict. Read the five supplied exemplars
and retain concise architectural notes. Amend the existing charter and report,
challenge and edit practices; reporting saves its hierarchy/placement judgments
in existing finding support/limits text, and challenge uses the existing immutable
reader assessment. Verify links, copied practices and editorial/publication
contracts with focused existing checks. Commission one bounded independent
assessment, combining approach and result review for this small supplied change.

**Simplicity and boundary.** The existing article, findings and reader-assessment
contracts can carry the requested judgments. No schema, service, extra stage,
mandatory companion article, scoring formula or length gate is needed. The public
renderer exposes citations/provenance, uncertainty and disclosure, not the entire
dossier; do not mistake an internal evidence path for accessible public proof.
The supplied feedback settles the approach, so no renewed design approval is
needed. Runtime editorial practice remains separate from development methodology.

**Acceptance.** The README no longer defines or mentions a Gazette operator.
Practices ask for a central finding, essential support, consequential limits and
appropriate detail placement; plain-language questions precede necessary machinery.
Reader and evidence passes protect both narrative progress and claim support.
Challenge checks that relocation neither hides a material limitation nor demands
every verification mechanic in the body. Editing distinguishes a material
hierarchy failure from a compression preference. Complete-story duties,
autonomous selection, article-first reading and exact challenged-revision rules
remain intact. Existing legacy records and public pages are unchanged. Offline
review must distinguish an accurate audit-like draft, a selective supported story,
and an attractive draft that hides a material limit; no required headline or
word count supplies the verdict.

**Evidence and current state.** Local changes are prepared in README and four
runtime practices. [Publisher feedback](superpowers/evidence/GAZ-2-publisher-feedback.md)
and [reading notes](superpowers/evidence/GAZ-2-hierarchy-reading-notes.md) preserve
the rationale. Verification and independent assessment are complete: 64 existing
editorial-context, cycle, Run-boundary and publication tests pass; 33 relative
document links resolve; README has no operator reference; fresh practice copying,
same-source repeat and refusal to overwrite a different retained practice pass.
`git diff --check` passes. No executable code or record schema changed.

The configured `specified`/`medium` assessment accepted the whole correction with
no blockers and distinguished the three offline examples. Supplied rules and the
practice-only approach fixed its latitude; medium depth supported one bounded
consistency comparison across prose and existing contracts. Its report, route,
source snapshots and final test log are retained at
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-hierarchy-review-evidence/` and
the sibling `gaz2-hierarchy-review/`. The report's test count of 58 is incorrect;
the complete coordinator log records **64 tests, OK**, and is retained unchanged
alongside the review. The reviewer did not independently execute those tests.
Its nonblocking cautions concern the judgment required in a future article and
the existing internal-looking provenance path; neither selects a new feature.

The publisher accepted the corrections and requested their commit together with
the earlier compaction handoff documentation. These checks establish practice
coherence, not the journalistic success of an unwritten next article. No new
cycle or publication has run during this correction or handoff preparation.

## Next reporting trial: demonstrate hierarchy, then review

**Authorization, 2026-09-20.** The publisher requested: “commit; then produce a
handoff for a virgin context window, instructing it to run the next reporting
cycle, to be followed by another review. Save handoff to /tmp”. This selects one
new autonomous cycle and subsequent review; the current session prepares the
commit and handoff rather than launching it.

**Demonstration.** An unfamiliar reader receives a complete, well-chosen story
whose central finding, essential support and material limits are intelligible,
with explanatory detail subordinate to their importance and rigorous inspectable
evidence. Gazette chooses the subject afresh from actual observations and coverage
memory. No assigned subject, correction story, headline, outcome or length quota.

**Execution and acceptance.** Reuse reviewed implementation and settled prior
evidence. Verify source settlement and delivery, create a fresh continued newsroom,
capture the actual current baseline and comparison, and run the normal four-stage
cycle once. Retain a supported hold/decline; reconcile uncertain delivery without
creating a replacement commission. Preserve source/runtime/practices and all
trial artifacts independently of Git. Verify any approved public release, earlier
pages/assets, source links and completed-cycle recognition. Record a reader-first
review before examining the new dossier/challenge/decision, then assess the evidence
and process. Address story choice, why now, big picture, completeness, hierarchy,
concrete explanation and consequential limits. Report the result for publisher
review before any further reporting round. Deferred product work stays deferred.
