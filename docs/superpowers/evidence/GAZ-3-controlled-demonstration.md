# GAZ-3 controlled newsroom demonstration

GAZ-3’s controlled demonstration is complete and independently assessed. It uses
three supplied local newsrooms to separate explanation, factual support and
release integrity. Its source, figure, article, preview,
editorial returns and independent assessments are retained outside Git at
`/var/lib/orca/.local/state/gazette-trials/GAZ-3-20260921/` (the evidence root).
The root's `README.md` maps the artifacts. This record is subordinate to
[`docs/roadmap.md`](../../roadmap.md).

## Implementation finding and repair

The previous reassessment reported that an approved dossier's challenge findings
could change before release. The current implementation already saves the dossier
digest in `_edit` and compares it with the current dossier digest during release.
New probes add, remove and mutate findings after approval; each is refused, while
restoring the approved bytes succeeds. The independently routed `specified/high`
assessment accepts this closure in `repair-assessment/result.json` and
`repair-assessment-notes/REPORT.md`. No additional approval machinery was needed.

The first controlled report exposed a separate ordering defect: findings could
not cite a source supplied by that same report because source retention happened
after finding validation. A regression reproduced the failure. Moving the existing
retention call before validation fixes the report without a new artifact type or
service. The original partial fixture remains in `setup-attempt-1/`, and
`report-source-red.log` records the failing test. The independent evidence/process
assessor accepts this repair. Its refusal probe
confirms that saved immutable source artifacts do not advance the authoritative
record, and an identical refused repeat adds nothing. No compensating state
machine or second evidence store was warranted.

The foreground suite passed 128 tests before the source-order repair and **129
tests in 95.558 seconds** afterward. Full output is retained in `full-suite.log`
and `full-suite-after-source-order.log`; neither run was left active on return.

## Inputs and editorial purpose

The main story, **What an exact review can tell a newspaper reader**, explains
why binding a review and release to the same article helps inspection while
leaving the quality of a conclusion open to scrutiny. It cites Gazette's public
README, editorial code and publication code at Git revision
`7552b01c954bc3855dbd6c49731688027c7759f4`.

The outside context is the actual [SLSA v1.2 provenance documentation](https://slsa.dev/spec/v1.2/provenance).
Its exact HTML, URL, response metadata, capture time and SHA-256 are retained in
`inputs/slsa.html` and `inputs/slsa-capture.json`, then retained again through the
newsroom's typed source contract. Its descriptor identifies a versioned document
and dated web capture, without inventing a Git revision. The story treats the
connection as an analogy and makes no claim of SLSA adoption or compliance.

`figure.html` and `figure.png` retain the original diagram construction and PNG.
The figure distinguishes editorial judgment between evidence and draft from
identity checks connecting selection and delivery. Its warning that unchanged
bytes can preserve a mistaken conclusion is also stated in the body, caption and
text alternative. The diagram is explicitly illustrative and reports no measured
reliability or error rates.

The other cases are an accurate account of repository files/functions and an
engaging draft that converts identity checks into unsupported claims of trustworthy
conclusions and superiority to human editing. They use the same renderer and
retained source set. The comparison concerns what each story teaches and earns,
not whether it contains a figure or uses a particular format.

Each baseline explicitly discloses supplied inputs and the unresolved GAZ-4
collector defects: missed nested activity totals and invalid inherited Git paths
resolving to a parent repository. `inputs/GAZ-4-carried-collection-defects.md`
preserves the historical defect record. No collection or collector repair occurs.
The prior public stories and accepted design body are unchanged.

## Assessment and release evidence

The independent reader mission is retained in `reader-request.json` and its route
and response in `reader-assessment/`. It encounters rendered previews before
dossiers/source evidence, inspects 1280-, 390- and 320-pixel layouts and the main
story without its image, and saves immutable preview-bound reader notes. Its
screenshots, observations and report are in `reader-notes/`. The `open/high`
reader accepts the main story as a bounded foundational explanation, conditional
on source verification. It finds the walkthrough useful for maintainers but
insufficiently oriented to unfamiliar readers, and the unsupported draft clear
but unable to warrant its trust claims. These are substantive distinctions, not
format preferences.

No horizontal overflow was observed in any case at any tested width. The reader
finds the main figure useful, with a qualified narrow-screen result: embedded
secondary labels are difficult at 320 pixels, while the surrounding prose, caption
and exact text alternative preserve the essential sequence and limitation. The
reader reports no blocking comprehension failure for the bounded lesson. This
qualification is retained rather than calling the figure uniformly legible.

The subsequent independent `open/high` evidence/process assessment accepts the
controlled demonstration and localized repair, with no remaining blocker in its
scope. `evidence-assessment/result.json` retains the route/response and
`evidence-notes/REPORT.md` gives its substantive source comparisons, judgments,
checks and limits. It independently passes 65 focused tests.

| Case | Recorded editorial outcome | Reason |
| --- | --- | --- |
| Supported contextual explanation | Approve | Pinned sources support the bounded account; the outside context and figure teach the identity-versus-judgment distinction without promising accuracy. |
| Accurate repository walkthrough | Hold | The implementation map is accurate, but does not orient its unfamiliar reader to the subject, problem and consequence. |
| Engaging significance claim | Decline | Neither retained code nor SLSA supports guaranteed correctness or superiority to a human desk. |

The evidence assessor applied the actual challenge and edit transitions using the
saved reader assessments and retained each returned JSON, dossier revision and
record snapshot. Both unapproved cases refuse publication preparation. The same
evidence assessor performed challenge and edit; those two roles were not separate
actors in this controlled exercise.

The approved article record is
`09ff41eb2cccf1c0aa3a5476bfbe77720e591d31eb93dd27415477b518953069`.
Its verified local release is
`release-39988d09ad4fe506f10e4b4cd94658eba049b3a1672f38a8300b9f5c180b1fa6`.
`evidence-notes/local-release-verification.json` retains full paths and hashes:
all five files, including release.json, matched loopback HTTP readback. The
assessed HTML, CSS and PNG are byte-identical in preview and release. All 23
rendered main-story citation markers reach the intended source and backlink;
the two comparison stories’ markers also pass. The homepage is separately
composed release content, not part of the assessed story preview.

`coordinator-readback.json` records an additional read of the actual release,
preview, article, reader-assessment and implementation bytes. The source/test
manifest still matches the tree that passed 129 tests. The local servers are
stopped; no delivery receipt or public publication was created.

The evidence root also retains `demonstrated-source.tar.gz` and its per-file
manifest, the final source Git bundle, worker logs and prepared invocation.
`evidence-manifest.json` and `retention.json` index and verify the complete sibling
archive `GAZ-3-20260921-retained.tar.gz`. Every indexed file is checked by reading
it back from that archive; the evidence remains recoverable outside Git history.

`source-link-checks.json` records successful browser rendering of all four cited
public targets, including expected content in the three pinned Git paths. The
full source readbacks remain in `inputs/`. `preview-inventory.json` records the
article and complete presentation manifests before challenge/edit.

## Qualification limits

This is a controlled, API-driven exercise with an authored subject and authored
comparison cases, not an autonomous reporting cycle, public delivery or evidence
of routine editorial performance. The case labels are visible to assessors; the
comparison is not blinded. Reader evidence comes from an agent and does not
establish human comprehension or substitute for the publisher's own reading.
GAZ-4 repair, convergence, integration and shipping remain outside this stage.
