Verdict: **blocked; do not integrate.**

1. The normal `gazette cycle` path never creates the required pre-challenge preview. It records each stage receipt and immediately selects the next stage, with no `prepare_preview` call ([cycle.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/cycle.py:272)). New cycles retain `editorial_contract: 2` ([cycle.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/cycle.py:216)); only the manually invoked preview helper upgrades it to 3 ([editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:761)). Consequently, a production v2 cycle can challenge without a preview ([editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:915)) and release by re-rendering rather than reusing assessed bytes ([publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:612)). The focused tests manually call `prepare_preview` ([test_gaz3_preview.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/tests/test_gaz3_preview.py:80)), masking this runtime-path failure.

2. README documentation is stale/incomplete for GAZ-3. It describes canonical articles as paragraphs only ([README.md](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/README.md:187)) and describes article-first assessment ([README.md](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/README.md:89)), but omits v2 elements/PNG figures, the `preview` command, preview-first assessment, immutable presentation binding, and assessed-byte reuse. This fails the requested accurate README/docs coverage.

The needed repair is small: have the cycle prepare/associate the preview immediately after a report produces a draft, ensure the ensuing challenge is contract-3-bound, add an end-to-end cycle regression, then document the v1/v2 and preview workflow.

Independent positive coverage:

- The v1/v2 rendering, localized citation matching, strict PNG validation and release-time PNG revalidation are substantively sound ([editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:583), [publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:130), [publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:556)).
- The report-source ordering repair is present: sources are retained before finding validation ([editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:883)).
- Retained evidence is recoverable: archive SHA-256 is `40487b…25157`; local evidence records 23 correct citation targets/backlinks, 1280/390/320 layouts without overflow, and byte-equal assessed HTML/CSS/PNG release files. It remains explicitly local-only, with no delivery receipt.
- No GAZ-4 repair or public/live delivery was introduced in the GAZ-3-specific commits.

Checks run:

- `python3 -m unittest discover -s tests -p 'test_*.py'`: **129 passed** in 71.904s.
- `python3 -m unittest tests.test_gaz3_preview`: **19 passed**.
- `python3 -m gazette --help`: confirms the `preview` CLI exists.
- `git diff --check` reports four trailing Markdown spaces in retained historical assessment text; nonfunctional, but the check is not clean.

History-equivalence confirmed:

- `rad/main` is exactly `7552b01c954bc3855dbd6c49731688027c7759f4`.
- Original 14-commit head `738b32e…` and reshaped 10-commit head `a85aafc…` both have tree `cca71a3966ce4dddb8933e7df182e35166309b68`.
- The four folded commits are only `75cc9bf`, `6ba08f8`, `cab46ac`, and `738b32e`, each a roadmap-only bookkeeping change. Per-tree mapping preserves every substantive checkpoint.
- Practice blobs match exactly: charter `8aac006…`, select `8454356…`, report `38e9f005…`, challenge `265e038…`, edit `3177b6…`.

Complexity is otherwise proportionate: the bounded element vocabulary, strict PNG parser, and immutable preview manifest are justified by the required safety and review/release identity guarantees. The missing cycle transition is a local integration omission, not a reason for additional machinery.

I made no workspace changes; the pre-existing modified roadmap and untracked review-evidence directory were left untouched.