Assessment: **blocked pending three plan corrections**. No workspace files were changed.

1. **Preview binding omits presentation bytes — blocker.
   The plan binds article, figure, and HTML digests, but the rendered page links a hashed stylesheet; responsive/table/figure behavior is therefore not covered by the proposed reader assessment. Existing challenge validation binds only the article digest, and stage expected inputs contain no preview reference. See [publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:213), [editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:645).

   Improve the plan: preview manifest must cover every reader-visible file and configuration input—HTML, CSS, assets, canonical article/dossier refs and digests, renderer/base-URL identity. Persist its digest/reference in the challenging record and assignment; require the reader assessment, challenge, edit approval, and release preparation to verify it. Release must reuse those exact presentation bytes or reject/re-preview.

   Verify mutations to preview HTML/CSS/assets, article/dossier, base URL, or renderer inputs are rejected; a manually article-bound but preview-unbound assessment is rejected; released files exactly equal the assessed preview files.

2. **Asset type restriction is declarative, not byte-safe; three formats are unjustified — blocker.
   The plan allows PNG/JPEG/WebP based on supplied `media_type`, but does not require actual-byte validation, canonical descriptor/path validation, or resource bounds. A suffix/MIME claim alone cannot establish that untrusted base64 is a permitted raster. There is also no existing image dependency. See [pyproject.toml](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/pyproject.toml:1).

   The materially simpler sufficient alternative is **PNG-only** for GAZ-3: validate its structure, dimensions, and byte limit; derive the sole accepted `ref`, digest, and extension from retained bytes; reject any supplied descriptor not exactly equal to that derived value. It fully supports the controlled diagram/chart/infographic demonstration without a media subsystem. If JPEG/WebP are retained, the plan needs a justified vetted decoder/validator and equivalent limits.

   Verify mislabeled SVG/HTML/script, malformed images, oversized dimensions/bytes, cross-story refs, symlinks, digest/path/type mismatches, and duplicate/collision cases all fail before preview or release.

3. **Citation contract leaves a substantive-claim hole in headings and comparison headers — blocker.
   Version-2 headings have no citation field and comparison headers are unrestricted text, while the accepted design requires recoverable support for substantive claims. The current renderer tightly consumes each citation in paragraph order, so the new location model must be equally exact. See [publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:141).

   Keep the vocabulary small: restrict headings and table headers to navigational/descriptive labels, and require captions, paragraphs, or cited cells to carry any factual assertion. Alternatively add typed citation refs to substantive headers. Define canonical ordered locations for every cited part and make renderer consumption validate both location and ref.

   Verify a factual uncited heading/header is rejected, citations cannot be shifted between cells/elements, source deduplication retains distinct provenance, and citation markers/backlinks remain accessible.

Nonblocking clarification: define existing source `revision` as a truthful “version or dated snapshot” value and render it under that neutral label. This satisfies wider mutable-web research without inventing repository revisions or adding a research service.

Retained complexity is justified: v1/v2 dispatch, immutable retained assets, preview-before-challenge, and reuse of the release manifest are necessary to preserve legacy releases and prevent post-review substitutions. The five-element body vocabulary is proportionate; a general multimedia platform, new editorial stage, research service, or interactive runtime is not.

Evidence: the current source is paragraph-only at [editorial.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/editorial.py:294) and [publish.py](/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2/gazette/publish.py:128); it already has strong immutable-release and predecessor-preservation mechanisms. Relevant baseline tests passed: 46 tests across publication, cycle, and editorial-context suites. Limits: this is a pre-implementation assessment; no v2 renderer or controlled fixture exists yet.
