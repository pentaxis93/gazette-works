Accepted — no blocking defects found.

- `cycle.py` invokes `_prepare_pending_preview` before `stage_for_record` and after each accepted receipt ([cycle.py:284-315](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/cycle.py:284)).
- Its guard restricts preparation to challenging records with contract `2` or `3` and no `preview_ref` ([cycle.py:59-73](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/cycle.py:59)).
- `prepare_preview` writes immutable preview files/manifest, then associates and rereads the record before challenge ([publish.py:482-510](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:482)).
- Contract-3 challenge without a preview is rejected ([editorial.py:911-918](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette/editorial.py:911)).
- Contract-less legacy records and already-bound records bypass preview preparation without publication configuration. The legacy pinned-cycle test passes.

Verification:

- Focused GAZ-3 suite: 20 passed.
- Full suite: 130 passed, OK in 70.7s.
- Direct no-preview contract-3 rejection probe passed.
- `git diff --check` for commit `5b12887` passed.

The repair-review report’s earlier full-suite failure is not reproducible on the exact current commit; the fresh full-suite run supersedes it.

Limit: the focused regression begins with a report already applied, so the report-return transition is source-inspected rather than independently exercised end-to-end. No files were modified; pre-existing roadmap/evidence changes remain untouched.