Assessment: blocked. Task 2 should not be accepted or used as Task 3’s interface yet.

1. Post-challenge hold/decline repair: resolved.

[`_edit`](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:612) requires `article_ref` only for approval, rejects it for holds/declines, and preserves the challenged revision in the dossier. The new direct tests cover both valid post-challenge hold and decline without article selection.

This preserves the exact-challenged-revision rule. No blocker remains for the original hold finding.

2. Provisional-return repair: mostly sound, but introduces a blocking terminal-disposition regression.

The provisional state, association checks, receipt checkpoint digest match, failed-receipt blocker, and narrow domain `blocked` return are coherent. A matching accepted receipt alone activates `returning.next_record`; absent or mismatched receipts do not advance anything. The real-supervisor tests exercise accepted-result reconciliation, lost submit response, nonzero post-submit rejection, bad digest, another invocation, and a reasoned blocked return.

However, [`submit`](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/return_bridge.py:179) builds `proposed`, stores it under `returning.next_record`, then passes the old/provisional `final` root record into [`_result_for`](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/return_bridge.py:146). That root has no new `editorial_outcome`.

I reproduced this through the real pinned supervisor with a valid selection-time hold:

```text
Run disposition: continue
After receipt: stage=settled, Gazette outcome=hold, recorded Run disposition=continue
```

This violates the required transition: a selection-time hold/decline must return `fulfilled`, not `continue`. It also makes the Run receipt’s reason generic and omits the newly proposed output references.

The small sufficient repair is to derive result disposition, reason, and evidence from `proposed`/`returning.next_record`, while continuing to hash the provisional `final` record for the checkpoint. Add real-supervisor tests for selection-time hold and decline asserting `fulfilled`, terminal next action, and receipt content. This blocks acceptance.

Receipt tracing limits:

- No receipt: reconciliation returns `False`; no successor or baseline is admitted.
- Wrong digest or invocation: reconciliation raises; no transition activates.
- Accepted receipt after coordinator crash: reconciliation activates the saved next state.
- Failed receipt: it becomes an `unaccepted` `return_failure` blocker.
- A supervisor that dies before recording any receipt remains `returning`; Gazette safely refuses work, but does not itself materialize the pinned runtime’s failed receipt. That requires Run-level recovery/inspection and is not covered by the tests.

3. Citation/provenance repair: resolved for Task 3’s resolver boundary.

[`write_article`](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:251) requires typed per-paragraph `citation_refs`; source provenance requires a public HTTPS URL, retrieval outcome, retained bytes, and matching SHA-256. Experiments retain the promised conditions, environment, and outputs; strict nested fields prevent silent loss.

[`resolve_article_citations`](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:305) deterministically emits citations in paragraph/reference order and rejects missing, malformed, non-HTTPS, or digest-mismatched provenance. I manually removed a cited provenance file in a temporary newsroom; resolution failed as required.

It is a resolver, not an approval gate: Task 3 must still require `editorial_outcome.kind == "approved"` and verify the selected article digest before rendering. It correctly does not decide whether evidence substantively supports prose.

Complexity is proportionate. The provisional saved transition and receipt matching address the concrete post-submit crash window; strict source/experiment structures directly serve publication. The growth of `editorial.py` to 703 lines is mostly explicit standard-library validation, not unnecessary framework machinery. The defect is a revisable data-flow mistake—using the provisional root as the semantic result—not evidence that the provisional-return design needs replacement.

Verification performed:

- `python3 -m unittest discover -s tests -p 'test_*.py'`
- 49 tests passed in 35.095s.
- Inspected the requested Gazette modules, all five practices, both test files, the full pinned `protocol.py` and `supervisor.py`.
- Did not modify files, start/manage any Run, assess Task 3 implementation, or run a live newsroom cycle.