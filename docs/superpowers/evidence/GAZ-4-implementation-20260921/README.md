# GAZ-4 local acceptance evidence

This bundle retains the local-only collection-to-selection demonstration for
GAZ-4 at source revision `fb2397ae2ab046859f8f7755beda1cd45a9168f6`.
It used `SeedFixture` only; it did not contact a live seed, run an editorial
cycle, publish, deploy, or modify the historical Story #3 newsroom.

`summary.json` records the two fresh baseline identities, selected prior
baseline, previous/current gaps and per-channel comparisons for the damaged
source and both independently usable-channel cases. Each case retains both
baseline JSON files, `selection-context.json`, captured HTTP response bytes and
fixture request paths. The damaged-source case also retains byte-derived parent
snapshots before and after collection, including refs, packed refs, object
digests, and `FETCH_HEAD` contents. Those snapshots are equal.

`manifest.json` records SHA-256 digests and byte sizes for the 33 generated
payload files (excluding this explanatory README and the manifest itself).
The implementation stage recomputed every listed digest after generation.

Verification associated with this bundle:

- `python3 -m unittest tests.test_observe tests.test_editorial_context` — 32 tests passed.
- `python3 -m unittest discover -s tests -p 'test_*.py'` — 138 tests passed in 75.510 seconds.

The first independent implementation assessment found the collector repairs
technically correct but blocked acceptance because the original temporary
demonstration readbacks were deleted. This retained bundle is the scoped repair
for that evidence finding; its follow-up assessment is recorded in the owning
roadmap.
