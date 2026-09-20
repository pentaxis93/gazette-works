# GAZ-1 public trial, 2026-09-20

## Retained inputs and operational delivery

The independent artifact root is
`/var/lib/orca/.local/state/gazette-trials/20260920-1/`. It contains the actual
newsroom, source repositories and response bytes, installed practices and runtime,
code bundles, software manifests, host installation and identity readbacks.
These artifacts survive source-history reconstruction. No private key is copied
into the trial evidence.

The product ran at `b06b8bc6be28c4856b4b053076786ebe469393d2`, with source
hashes in `software-ready.json` and all 73 tests passing in
`/var/lib/orca/.local/state/gazette-dispatch/public-trial-tests-final.log`.
The last repair releases the newsroom lock before entering the independently
locked publisher, allowing fresh approval and delivery in one `cycle` invocation.
A regression first reproduced the nested-lock failure and now passes.
The rendered home and article pages visibly identify this as a public test.

The captured baseline is
`9e7a7dbacf4d6b3909ccbc0ecb8a15897afdbe93868a9b9da0caf01189780306`,
collected at 13:41:31–13:41:32 UTC. Inventory, policy and listing agree on two
repositories, fetched without gaps:

| Source | Observed main |
| --- | --- |
| Commons `rad:z6k5SHCkrAeE5ZMJiURaLvBkEN3c` | `724e54d569ec4452744fd942247cbeae4b08a067` |
| Gazette `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW` | `bfa9a36b470594d9b955b3edd5e73a55746e92e1` |

Compared with planning, Commons is unchanged and the newly public rebuilt Gazette
has joined the territory. Differences from the earlier Commons-only rehearsal
cannot be attributed solely to software or practice improvements. The synthetic
[unsupported-claim case](GAZ-1-adverse-public-trial.md) is a separate fixture, not
a previous public reporting round.

Ops `ea2060d` supplies installed tooling `97281673a371a1713ecc`; its commissioning
documentation is integrated at `88893ca`. The publisher's DNS addition resolves to
`162.19.220.109`; trusted HTTPS works. Before the trial, the empty site returned
404 and the confined publisher returned an empty release pointer. The real
restricted SSH key can invoke only the fixed publisher/root; arbitrary commands,
alternate roots and forwarding were refused. Existing seed Explorer/API/raw/Git
routes remained available. See [hosting review](GAZ-1-hosting-public-trial-review.md)
and `hosting-readback.json`.

Babbie Ops `d733d03697ea272105edd886e07791bf9d8042f1` is integrated and deployed.
Gazette's Quadlet runs immutable image
`sha256:677eafcdffa53494564eea126f5e8c395be5df99336d36428ed647983e60e4c4`,
with a single private profile mount. Its process and store SELinux categories
match; store/profile mode is 0700 and private-key mode 0600. The node listens on
8777 and connected to public peers. The generated unit is wanted by the user
default target; actual reboot behavior was not exercised. Its DID is
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`, alias Gazette.
Only `config.json` and `keys/radicle.pub` were exported for operator verification;
the private key remains in the dedicated node. See
[identity review](GAZ-1-identity-public-trial-review.md) and `identity-readback.log`.

## Editorial outcome

The cycle selected, reported, challenged and approved **“Why agreement can leave a
history unselected”**, then delivered it in the same command. No headline, angle,
draft or verdict was supplied by the operator. The source-based explanation
compares prepared Commons fixtures, explicitly disclaims observed evaluator
execution or live repair, and discloses WeForge affiliation. Its deeper reporting
value and accessibility remain matters for reader review.

- Article: `stories/20260920-1-commons-selection/articles/3b97932dbe58725eb5785595181285eb9b7f7a341eba046010c9380aa9a6c4d1.json`.
- Brief: `briefs/1.json` (selection), `briefs/2.json` (editorial continuation).
- Dossiers: revisions 1–4 retain commission, reporting, challenge and decision.
- Challenge: revision 3 names article `3b97932…` and reporting dossier 2; it found
  no surviving material concern after checking source hashes, raw records and
  expected observations. Its examination limits remain in full.
- Decision: revision 4 approves the unchanged exact article, with future revisit
  conditions. Four separate Run invocations received accepted receipts.
- Release: `release-1238a500065617a75342389f95f05a8aa4d80ebbcce1245d1dd96a1dc0d6520d`.
- Publication directory: `publications/action-2827187f19f4fd9e138c68d41afbfda846a5634630f9f84fa1611c815661eb37/`,
  retaining intent, complete rendered release and served-result receipt.

Public article:
<https://gazette.weforge.build/stories/20260920-1-commons-selection/index.html>.
`delivery-verification.json` proves exact home, article, stylesheet and manifest
bytes against the local immutable release. The home and article display the test
label. `browser-source-verification.json` records all 16 distinct cited sources:
15 Explorer links load the named revision/file in Chromium and expose raw bytes
identical to retained evidence; the remaining seed API listing also loads.
An initial Python HTTP client check received 403 through the external Explorer’s
redirect chain; normal browser navigation succeeded. That failed probe is not
counted as link verification.

Repeating the same `cycle` succeeded without a fifth editorial invocation. The
receipt hash, release bytes, target inspection and `current` symlink inode/mtime/
ctime remained identical (`repeat-verification.json`, both delivery verification
files and pointer readbacks). Installed practices/runtime match the captured
software hashes (`installed-code-verification.json`).

Desktop and 390-pixel mobile screenshots are retained as `browser-0.png` and
`browser-mobile.png`. A clear presentation weakness remains: verbose citation
metadata interrupts the story, and long unbroken paths/hashes expand the mobile
page to 578 pixels. This is recorded for the first reader/design review; the
article text and release have not been silently changed after approval.

The [final independent assessment](GAZ-1-final-public-trial-review.md) accepted
`fc7830b`, confirmed GAZ-1’s demonstration and found no blocker. Seven focused tests
passed in that review, supplementing the 73-test suite. Readability/terminology and
deeper observed reporting remain nonblocking topics for the publisher’s review.
Both newsrooms are also preserved in verified tar archives, with their hashes in
`newsroom-archives.sha256`.

The authorized history reconstruction retains a public tag for the cited Gazette
`bfa9a36` source,
in addition to the independent bundles, so its existing article source link keeps
a reachable revision. The legacy main checkout contains unrelated uncommitted
Spec Kit changes and remains untouched; this owned worktree publishes the rebuilt
source to the new repository’s `main`.

History equivalence and integration readbacks are retained as
`history-equivalence.json` and `integration-final.json` in the trial root. The
final tree equals the accepted implementation plus these assessment/status records;
earlier commits receive only the example DID correction, and the static-publication
commit receives the label and lock-handoff repairs with their regression. MIT stays
in every revision. The public baseline tag is `gazette-trial-20260920-1-source`.
