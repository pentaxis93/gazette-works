# GAZ-2 recovery checkpoint

This is subordinate to [the roadmap](../../roadmap.md). It replaces the transient
checkpoint written at the publisher's context-window warning; that checkpoint is
preserved in trial-source commit `07e9f10`, its source bundle and source tar.
Do not restart implementation or launch another live reporting cycle.

## Completed work

- The supplied plan and exact eight reading questions were implemented. Read
  [the reading notes](GAZ-2-reading-notes.md) and current roadmap acceptance criteria.
- Whole-result independent review and a covering approval-replay repair review
  accepted the implementation before the trial. The pinned trial source is
  `07e9f1045136d55048d0e8771cccfdf49973da74`, with 107 tests passing before launch.
- Exactly one continued cycle, `20260920-2`, ran selection, reporting, challenge
  and editing. It approved and delivered the unchanged article
  `eb3cc4deb52f31a17446567f737eb48aa152e95c8a65beada639bab42ec4c0e0`.
- [Trial evidence and reader feedback](GAZ-2-public-trial.md) record the choice,
  complete article, qualifications, reader-first assessment and process inspection.
  No new headline or subject was supplied to the newsroom.
- Six public files match retained bytes; all 21 source links resolve with a
  browser request identity, with two representative source pages rendered in
  Chromium. Desktop/mobile wrapping and keyboard checks pass. The previous
  article/assets remain unchanged. Repeating the completed cycle kept its record
  unchanged and retained exactly four editorial invocations.
- All 228 original newsroom files remain unchanged. Full source, practices,
  newsroom, Run records, editorial and delivery evidence are independently retained
  at `/var/lib/orca/.local/state/gazette-trials/20260920-2/`.

## Post-trial repairs and remaining checkpoint

The trial exposed omitted empty Git directories and a preexisting named-remote
fetch/refmap conflict. Selection also noticed activity counts contradicting the
returned population. After reader/process feedback was recorded, local repairs
preserved and verified empty directories, fetched the configured URL without the
conflicting refmap, and marked count mismatches as coverage gaps. The trial's
runtime and baseline retain their original bytes and honest gaps. No second live
trial exercises these repairs.

The complete repaired suite passes **110 tests**. The covering post-trial review
accepted all repairs with no blockers and independently passed 47 focused checks.
It is retained at
`/var/lib/orca/.local/state/gazette-dispatch/gaz2-post-trial-review-evidence/REPORT.md`.
Earlier whole-result and repair reports remain in the sibling
`gaz2-final-review-evidence/` and `gaz2-repair-review-evidence/` directories.

GAZ-2 is complete. The final verified source and trial source are archived separately;
see the roadmap and trial record. All dispatches and the four live editorial
invocations are settled. Next is publisher review of the public article and saved
feedback. No new development unit, reporting round or publication is selected.
