# GAZ-4: reliable observations implementation plan

The commissioning editor needs to distinguish incomplete public activity from
inactivity and read Git material from the intended source repository. This plan
repairs the two observed collector defects using the existing baseline, evidence
and selection-context contracts. Python's standard library, Git and the existing
local HTTP fixture are sufficient.

The binding scope is [GAZ-4 in the work record](../../roadmap.md#gaz-4-reliable-observations-for-the-next-commission),
under the [accepted product design](../specs/2026-09-19-gazette-design.md).
Implementation belongs to a later coordinator-selected `$orchestrate GAZ-4`
stage. These tasks are not authorization to integrate, ship or start a live cycle.

## Required result and limits

A local collection must retain the nested listing advertising five issues and ten
patches alongside endpoint results containing one issue and zero patches. Both
channels become incomplete and selection comparison reports `unavailable`.
A channel whose count matches remains independently usable. An inherited source
missing `refs/` inside a newsroom Git repository must fail before fetch, leave the
parent's refs, objects and `FETCH_HEAD` unchanged, and expose a retrieval gap.
A valid bare source must support initial and repeated collection.

Preserve top-level count support, independent endpoint failures, pagination,
retained response bytes, and the distinction between advertised heads and retrieved
heads. Do not recompute completeness for historical baselines. Original Story #3
inputs, article, verdicts and delivery evidence remain untouched. No automatic
source reconstruction, collector redesign, broader API support, data migration,
new service, article, outreach, live collection, deployment or publication belongs
in this implementation. Runtime editorial practice does not acquire a dependency
on development methodology.

## Source basis and design choices

Planning inspected `gazette/observe.py`, `tests/test_observe.py`,
`tests/test_editorial_context.py` and `tests/support/fixture.py` at selection commit
`204a577`, plus the retained read-only diagnosis
`/var/lib/orca/.local/state/gazette-trials/20260920-3/collection-root-causes.json`.
The diagnosis identifies the nested count dictionaries and demonstrates that
`git -C SOURCE rev-parse --absolute-git-dir` resolves to the newsroom parent,
whereas explicit `--git-dir SOURCE` rejects the damaged source.

`capture_baseline` currently sums only top-level nonempty dictionaries of
nonnegative integers. Its existing `public_activity_count_mismatch` gap already
retains the listed count, returned count and listing evidence reference.
`selection_context` already makes comparison unavailable unless both observations
mark that channel complete. `_fetch` currently uses `git -C` for fetch, ref listing
and commit inspection. Its failed result becomes a `retrieval_failed` coverage gap.

Use those mechanisms without a new schema or collector abstraction:

- Examine count dictionaries at the existing top-level location and at
  `item['payloads']['xyz.radicle.project']['meta'][kind]`. The dotted project name
  is one literal dictionary key. Traverse defensively when containers are absent
  or are not dictionaries. Keep the existing eligibility rule: a nonempty mapping
  of nonnegative integers, excluding booleans. Missing or malformed counts do not
  become zero and do not crash collection; retain the existing pagination-based
  behavior when no valid counts exist.
- When both supported locations contain valid counts, check both. A contradictory
  valid count must not be hidden by a matching count at another location or by a
  later listing. Any contradiction makes only that channel incomplete. Reuse the
  gap fields and retained listing bytes; a new normalized metadata schema is
  unnecessary. Preserve endpoint-failure incompleteness and its gap rather than
  promoting it when counts happen to match. The implementer may use a small local
  helper to avoid repetition, but no generalized payload parser is needed.
- Initialize an absent source with the existing bare initialization. Before adding
  its remote or fetching, validate the intended source with explicit
  `git --git-dir SOURCE rev-parse --is-bare-repository`, requiring successful exit
  and exactly `true`. Apply the same validation to an inherited existing source;
  do not initialize or repair a damaged existing directory. Use explicit
  `--git-dir SOURCE` for all subsequent source operations, including remote setup,
  fetch, ref enumeration and commit date inspection. This prevents ancestor
  discovery and confines commands even after the initial check. Retain URL fetch
  with `+refs/*:refs/*` and `--prune` to avoid legacy origin refmap conflicts.
- Validation failure returns the existing failed retrieval shape with a clear
  error naming the intended source and validation failure. Do not enumerate refs,
  inspect commits or claim retrieved heads after failure. Keep listing-derived
  advertised heads and membership available; head comparison describes advertised
  observations, not successful retrieval. No selection-context contract change is
  expected: its existing gaps expose retrieval failure to the editor.

These are revisable implementation choices serving the required behavior. Merely
checking that the directory exists is insufficient: the defect occurs in an
existing directory. A filesystem-only `refs/` check would duplicate Git's repository
recognition and fail to establish bare-repository semantics. Explicit Git targeting
plus one bare validation is the smallest sufficient approach; rebuilding damaged
sources would add mutation and recovery policy without improving this unit's
required honest-gap outcome.

## Task 1: preserve honest activity completeness

Files: `gazette/observe.py` and `tests/test_observe.py`. Reuse `SeedFixture` and
`listing`; change the fixture only if a concrete case cannot be expressed by its
existing `pages` and `activity_pages` arguments.

- [ ] Add focused regression cases before changing count handling. Reproduce nested
  issues `{open: 1, closed: 4}` and patches `{open: 0, draft: 0, archived: 0,
  merged: 10}` against one issue and an empty patch list. Assert independent false
  completeness flags, `(5, 1)` and `(10, 0)` mismatch gaps, retained listing bytes
  and retained activity response bytes through their evidence references.
- [ ] Cover one matching and one contradictory channel in both directions, matching
  zero counts, preserved top-level support, and a top-level match plus nested
  contradiction. Use small table-driven cases for missing/malformed containers
  and invalid totals (including booleans); they must not create zero-count claims
  or exceptions. Existing endpoint-failure and pagination tests remain the baseline.
- [ ] Implement the bounded count lookup and contradiction rule above. Run
  `python3 -m unittest tests.test_observe`; confirm regression failures before the
  repair concern completeness, not imports or setup.

## Task 2: bind collection to the intended bare source

Files: `gazette/observe.py` and `tests/test_observe.py`.

- [ ] Build a temporary newsroom Git parent with a distinctive commit and ref;
  create the inherited source as a bare repository and remove its `refs/` directory
  to reproduce the retained defect. Keep all mutation in the temporary fixture.
  Snapshot parent refs (including packed refs), object file names and contents,
  and `FETCH_HEAD` existence/bytes before collection. Exercise both absent and
  existing sentinel `FETCH_HEAD` where practical in the same test structure.
- [ ] Run collection against the existing local seed. Require a failed retrieval
  with a useful source-validation reason and `retrieval_failed` gap. Verify that
  no Git HTTP fetch request for this RID occurred, the parent snapshots are equal,
  and no delivered heads, retrieved=true flag or parent commit dates are claimed.
  Listing-derived observations and public activity remain available.
- [ ] Implement explicit Git targeting and bare validation. Reject an ordinary
  non-bare source as well as a damaged one. Extend the current mock-based
  `test_for_each_ref_failure_is_recorded_as_retrieval_gap` to allow successful
  validation before its intended ref-list failure, so it still tests that failure.
- [ ] Exercise initial and repeated collection of a valid bare source, checking
  delivered heads and retrieved advertised commit dates. Preserve the existing
  legacy tracking-refmap regression, missing repository gap, and absent advertised
  head tests. Run `python3 -m unittest tests.test_observe` and commit the coherent
  collector repairs and tests on `gazette-dev`.

## Task 3: demonstrate the collection-to-selection result and assess it

Files: primarily `tests/test_observe.py`; use the existing context tests in
`tests/test_editorial_context.py` for any narrowly needed comparison coverage.
Record acceptance in `docs/roadmap.md` with a short linked evidence note under
`docs/superpowers/evidence/` if detailed readbacks need a home.

- [ ] Capture two fresh baselines from the same local seed into a temporary
  newsroom using `capture_baseline`, then call `selection_context` on the second.
  Do not use repeated `cycle` calls as proof of fresh collection: the current
  repeat-cycle contract reuses a baseline. Assert the selected prior baseline
  identity and unavailable issue/patch comparison for the nested contradiction.
  Include the one-complete-channel case to prove independent comparison remains
  usable: explicitly assert issues remain comparable when only patches contradict,
  and patches remain comparable when only issues contradict. Verify mismatch and
  retrieval gaps survive into selection context.
- [ ] Include the invalid inherited source condition in the local demonstration,
  retaining the before/after parent snapshots and inspectable baseline/context
  readbacks. Preserve any earlier baseline bytes exactly. This demonstration may
  be the focused integration tests with retained results; no separate executable
  harness or full editorial cycle is necessary.
- [ ] Run `python3 -m unittest tests.test_observe tests.test_editorial_context`
  and `python3 -m unittest discover -s tests -p 'test_*.py'` to completion. Record
  actual results, code revision and the local-only limits. No seed service or
  Radicle network access is required for these fixtures.
- [ ] Commission independent assessment of the completed two-repair path and its
  acceptance evidence before accepting implementation. For this small coupled
  unit, combine the representative-path and whole-result assessment boundaries;
  pause for a fresh approach judgment if consequential assumptions fail. Preserve
  later convergence's independent review obligations. Repair blocking findings,
  rerun affected checks, update the owning record and commit scoped work before
  returning to the coordinator.

## Planning verification and assessment

Planning runs only existing tests and inspects source; the new regression cases
and demonstration above belong to implementation. The existing command
`python3 -m unittest tests.test_observe tests.test_editorial_context` passed 24 tests
in 12.764 seconds on 2026-09-21. This is baseline evidence, not repair verification.

The [independent approach assessment](../evidence/GAZ-4-plan-assessment-20260921/result.json)
found the plan ready with no blocking findings after inspecting the source and
retained diagnosis. It accepted the bounded count handling, explicit Git targeting,
evidence flow and use of existing fixtures as proportionate. Its non-blocking
caution is made explicit in Task 3: assert usable comparison for each matching
channel separately. The assessor ran no checks and verified no future regression
result. The configured general/medium route and terminal worker evidence are
retained beside its response; served model/effort telemetry was unavailable.

Planning is ready. Implementation, integration and shipping remain incomplete;
return control to the coordinator with `continue`. The next action is to implement
this plan through a supplied `$orchestrate GAZ-4` stage.
