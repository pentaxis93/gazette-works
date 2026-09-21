Assessment: blocked. No workspace changes made.

Remaining blockers:

1. `gazette/editorial.py:509-511` rejects a standards-valid `PLTE` chunk on RGBA (color type 6) PNGs. The PNG specification permits PLTE for types 2 and 6, with 1–256 entries.[W3C PNG specification](https://www.w3.org/TR/png-3/) A direct valid RGBA+PLTE probe was rejected. Allow type 6 while preserving placement/count rules and add regression coverage.

2. Approved release mutation binding is incomplete. `gazette/publish.py:531-536` checks only the current dossier’s preview pair. Mutating the approved dossier’s challenge `article_ref`, `dossier_ref`, or findings still lets `prepare_publication` succeed. The existing test at `tests/test_gaz3_preview.py:115-124` mutates only the article. Bind and validate the approved dossier’s exact challenge article/dossier lineage, with dossier mutation tests.

3. `_asset_path` (`gazette/editorial.py:318-330`) does not reject `..` components before filesystem access. A direct probe made `read_retained_png` accept `stories/../../escape/...` outside the newsroom. Normal stage IDs are validated earlier, limiting ordinary reachability, but the canonical helper itself is not path-safe. Reject invalid story IDs/traversal before access and add coverage.

Verification: focused suites 62 passed; full suite 126 passed; `git diff --check` passed. Retention, article writing, preview, approved-release PNG validation, citation-location binding, v1 continuity, all five v2 elements, and assessed-byte reuse otherwise pass inspection/tests.

Limits: controlled demonstration, convergence, integration, shipping, GAZ-4, reporting/practice changes, and browser inspection were excluded.