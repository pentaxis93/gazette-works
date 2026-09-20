# GAZ-2 continued public trial

This record is subordinate to [the roadmap](../../roadmap.md). The publisher
authorized one autonomous continued cycle, followed by reader review; a hold is a
valid result and does not authorize retries. Edition composition, scheduling and
the separate publication repository remain deferred.

## Identity and retained evidence

Cycle `20260920-2` started at 2026-09-20 17:59 UTC from implementation commit
`07e9f1045136d55048d0e8771cccfdf49973da74`. The independently reviewed implementation
passed 107 tests before launch. The whole-result review and covering repair review
are retained under `/var/lib/orca/.local/state/gazette-dispatch/gaz2-final-review-evidence/`
and `gaz2-repair-review-evidence/`; copies accompany the trial.

The evidence root is `/var/lib/orca/.local/state/gazette-trials/20260920-2/`.
It contains `source.bundle`, `source.tar`, `source-manifest.json`, the pinned
`practices/`, configuration, tests, independent reviews and six synthetic editorial
scenario exercises. `newsroom/` owns the actual editorial history, source objects,
observations, Run records and any delivery. The original newsroom remains at
`../20260920-1/newsroom/`. Its 228 archived files independently verified unchanged
while this cycle reported; see `inert-archive-verification.json`.

## Actual observation

Current baseline:
`baselines/cd5b437d5f0ae4318a89eb83bb6e3a6f95ddf06cd4efbf87d90f44cf78b271ff.json`,
file SHA-256 `110059dbb370f666f5b9f647e9a5851068d7f8d8764394c87bb8024f12c44b90`.
Preceding usable same-source baseline:
`baselines/9e7a7dbacf4d6b3909ccbc0ecb8a15897afdbe93868a9b9da0caf01189780306.json`,
file SHA-256 `838bcc1470fb94db41f8e83a5f7a0763ea09e70f6d9ce2eaff9d6448581e4158`.
Full descriptors, captures, comparisons and separately delivered coverage are in
`source-baseline-differences.json` and `newsroom/contexts/20260920-2.json`.

Both repositories remain members. Gazette's public head changed from `bfa9a36` to
`7552b01`; Commons remains at `724e54d`. Current issue/patch captures are retained,
but the preceding baseline did not capture those channels, so interval activity
is unknown. A changed head is evidence to investigate, not a ready-made news claim.

Two Git retrieval failures are retained as gaps. Continuation omitted empty
directories, including Commons' `refs/`, although it independently copied the
files. The existing named-remote fetch also tries to prune and update the same
tracking ref. `source-retrieval-diagnostic.json` records the first failure against
the actual independent copies; `fetch-refspec-reproduction.json` reproduces the
second in a temporary repository. No coordinator repair changed the trial's
captured inputs or retried observation. These defects require local repair and
assessment after recording trial feedback; they do not authorize another trial.

## Editorial and delivery outcome

The four stages completed once. The editor approved the unchanged exact article
`eb3cc4deb52f31a17446567f737eb48aa152e95c8a65beada639bab42ec4c0e0`,
[Gazette’s first story: judgment, approval and delivery](https://gazette.weforge.build/stories/20260920-2-gazette-autonomy-and-delivery/index.html).
The publication receipt records delivered; independent HTTPS checks match all six
release files, including the original story and asset bytes. All 21 source links
resolve with a browser request identity (default Python requests were refused by
the external viewer; the initial result is separately retained). Chromium checks
pass at 1280, 390 and 320 pixels, with provenance closed/open and keyboard links.
The two homepage excerpts have explicit summary labels and full-story links.

Release: `release-4db8c4c5ef90a56f3b157731f5be9d5bc5cb3bf5b96d6acad1c995299ddf28d7`.
The exact receipt, article binding, four invocation count and unchanged completed
repeat are indexed in `trial-summary.json`. `public-verification.json`,
`public-browser-checks.json`, screenshots, `repeat-cycle.log` and
`historical-inspection.json` retain the individual checks. `newsroom.tar.gz` and
`newsroom-manifest.json` preserve the complete settled newsroom independently of
Git. All 228 original newsroom files still match the inert archive.

## Reader feedback, recorded before follow-up implementation

The full initial reader assessment is retained as `reader-first-review.md` outside
Git. It was written before inspecting this commission, dossier, challenge or decision;
the coordinator knows the project and is not a blinded newcomer. The runtime
challenger separately saved its immutable article-bound first reading before its
source examination; the command order is retained in `challenge-command-order.json`.

This is a defensible foundational explainer and a complete account. The opening
identifies the newspaper, its purpose, its affiliation and the bounded question.
It explains operator configuration and the editorial jobs before hashes, receipts
and delivery uncertainty. Commons receives enough context for its role in the
example. The evidence, operational intervention, limits and ending questions build
a mental model on which another article can build. Its technical distinctions have
a reader purpose. The timing is modest but legitimate: the first public-test
records let developers examine what an autonomy claim actually demonstrates.

The voice is often an audit of records rather than a vivid account. The headline
names categories more readily than a consequential question, and a concrete
version-mismatch example could teach the central distinction more naturally. The
late source-history qualification is harder to follow. These are opportunities
for future editorial improvement; the article does not fail the complete-story
commission. One satisfactory explainer and synthetic scenarios do not establish
routine news judgment across a broader territory.

After that first reading, inspection of the process strengthened the choice's
basis. Selection read the prior complete article, distinguished the changed public
Gazette material from unavailable activity comparisons, weighed broader Commons
context and the new retention issue, and explained why a project-level account
served readers better than a narrow lock-fix story. The challenge tested both
facts and choice and found no material concern. Editing explicitly sustained the
rationale and completeness against the exact unchanged article. No human-selected
headline, replacement subject, substantive revision or extra reporting round was
inserted.

## Post-trial repairs and final acceptance

After reader/process feedback was recorded, the two reproduced retrieval defects
were repaired without changing the pinned trial artifacts or commissioning another
article. The collector also now preserves an explicit activity gap when returned
issue/patch counts contradict listing counts: the selector correctly noticed Commons lists omitted historical
items, but the collector marked its pagination complete. Read-only diagnostics
showed state=closed returning an open issue and state=merged returning no patches;
this is not evidence of complete public activity. The repair marks uncertainty;
it neither infers the server's cause nor alters the live seed service.


Empty directories now survive the independent active/inert copies and are bound
by new completion manifests; old file-only manifests remain readable. Fetching
the explicit configured URL avoids the legacy competing refmap. Count mismatches
make activity comparison unavailable. The new regressions reproduce each defect;
all **110 tests pass**, and an independent covering review accepts the repairs
with **47 focused checks passing**. Its report and source hashes are retained at
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-post-trial-review-evidence/` and
copied into this trial's evidence root. `git diff --check` passes.

The final repaired source is separately retained as `final-source.bundle`,
`final-source.tar` and `final-source-manifest.json`. The original `source.*` files
continue to identify exactly what ran the trial. No second live collector/editorial
cycle is claimed. These bounds matter: the published story is one satisfactory
explainer, not proof of routine editorial reliability or a blinded reader study.
No next development unit or reporting round is selected.
