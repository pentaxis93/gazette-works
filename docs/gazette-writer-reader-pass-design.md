# The writer reads its own rendered page

Before the reader pass was introduced, the writer returned structured article
JSON without seeing the rendered page. The renderer resolves citation paths to
retained sources, numbers them across the article, places their markers and
applies the stylesheet. Challenge opened that page as a first reader, and edit
disposed of what challenge found.

This document records the rationale for closing that gap: the writer renders its
candidate article and records a reader pass before returning it. The design is
implemented as editorial contract 5. The [runtime documentation](../README.md)
remains the guide to the current cycle. Editorial contract 7 extends rendering
to the editor, who can revise and approve the finished page without another
challenge. Its publication packages and cleanup supersede earlier archive and
legacy-continuation assumptions. Contract 8 adds the
[Above-the-Fold doctrine](gazette-above-the-fold-design.md) to the same pass:
`opening_understanding` answers what makes the opening worth continuing, and
`detail_and_context` identifies where the page delivers it. These judgments use
the existing fields. Each writer article return also supplies current `framing`,
reassessed against retained reporting; non-article returns refuse it.

## The evidence for it

Trial `20260922-2` produced a complete, useful article and the editor held it. The
sole challenge finding, C1, was a citation the page could not carry: one paragraph
asserted that a Git retrieval failed, that an activity collection was incomplete
and that signatures were unverified, with a single marker resolving to a one-item
issues API response that establishes none of them. A following Uncertainty section
widened those claims with no marker at all.

The claims were accurate. The editor said so. Three retained findings established
them, and the article's claim inventory named all three, so the machine checks
passed: citations resolved to admitted source descriptors, and every material claim
named current findings. What failed was recoverability at the rendered location,
and that is visible only on the page.

Two conditions produced it, and only the first is addressed here.

The writer could not see the page. In its own data, "this paragraph cites the
issues API" is a reasonable-looking association. On the page, one superscript sits
after a sentence carrying three separate claims.

The supporting evidence was mostly uncitable. Those three findings rest on retained
baselines, the selection context and evidence blobs. Article citations name public
source descriptors only, so at that location the single citable artifact was the
one that could not carry the claims.

## What the writer does

Before returning an `article` or `narrowed_article`, the writer renders its
candidate article and saves a reader pass. The coordinator refuses either variant
without one. `investigation_request` and `unresolved` returns carry no article and
need no render.

The render is a command the writer runs in its own invocation, like the existing
outcome check. It writes the rendered files into the invocation directory. Nothing
enters the newsroom and no record changes: an unaccepted article is not editorial
state. The writer may render repeatedly while revising.

The reader pass keeps the four fields challenge's assessment already uses —
what the opening conveys, what the whole story conveys, unanswered questions, and
whether detail and context serve the reader — so both stages answer the same
questions about the same page. It adds one field this failure calls for: for each
material limitation and each material observation claim, the rendered location and
the public path a reader can follow from that location, or an explicit statement
that no public path exists there.

That last field is where the second condition surfaces as an editorial decision
rather than an accident. Finding no public path, the writer rewrites the claim to
what its citation supports, states it as a newsroom observation in the article's
uncertainty field rather than attaching a citation that cannot carry it, or returns
an `investigation_request` to establish a citable public basis. The investigation
loop already exists for this and went unused in `20260922-2`. Nothing about
articles, citations or publication changes.

## Binding the pass to the exact page

The reader pass records the digest of each rendered file. After the writing return
is accepted, the coordinator prepares the preview as it does today, and refuses to
advance to challenge unless the preview's visible files match the digests the
writer recorded. The writer provably reviewed the page challenge reads.

The match is exact because rendering depends only on the article bytes, the source
descriptors its citations name, the stylesheet and the configured base URL. It does
not depend on the dossier revision the coordinator writes on acceptance. A mismatch
is a defect in that chain, not an expected difference, and it blocks the stage with
its reason rather than substituting either rendering.

Challenge keeps its independence. It opens the preview and saves its own first-reader
assessment before reading the dossier, as it does now. Only after that may it read
the writer's pass, as one more retained input — useful for seeing what the writer
claimed to have checked, and worthless as a substitute for reading the page itself.
The writer's pass never satisfies the challenge assessment requirement.

## Where the renderer lives

At the time of this design, the renderer sat in `publish.py` alongside release
construction, the SSH delivery call and readback. The newsroom runtime deliberately excludes that module,
and delivery code has no place in a stage workspace.

The implementation extracted rendering of an article and its citations into
`render.py`, which takes an article, its resolved citations, the stylesheet and the base URL and
returns the files. Publication keeps release construction and delivery and calls
it. The new module joins the newsroom runtime alongside the existing helpers, so
one renderer serves the writer's command and the coordinator's preview, and their
bytes match by construction rather than by a second implementation agreeing with
the first.

## Contract and compatibility

The writing return gains a required field for two of its four variants, so this is
editorial contract 5. An unfinished contract-4 commission is refused by the message
used by that release: finish it with the release that started it, then continue
into a fresh newsroom. Contract 5 allowed settled contract-4 history, including
trial `20260922-2`, to remain continuable and publishable. Contract 7 supersedes
that compatibility: legacy work must use its own release. Contract 8 accepts only
settled, cleaned contract-7 or contract-8 sources through continuation into a fresh
newsroom. It refuses in-flight contract-7 work naming the last release, `743f8c6`,
and does not extend settled contract-7 history in place.

The write practice gains the render command, the reader pass and the three routes
available when a rendered citation cannot carry its claim. The challenge practice
gains the ordering rule for the writer's pass. Selection, investigation and edit
kept their duties in contract 5. Contract 7 now makes edit responsible for
finishing the story, using both readings and the reporting, and rendering and
reading its final page. It can request investigation within the commission and
revise without reopening writing or challenge when a working article exists.

## Verification

Demonstrate that a writing return without a reader pass is refused for both article
variants and not required for the other two, and that a pass naming digests other
than the accepted article's render blocks before challenge with its reason.

Exercise the case this comes from: a draft whose rendered citation does not support
its sentence, then each of the three routes out — a rewritten claim, a limitation
moved to uncertainty as a newsroom observation, and an investigation request that
establishes a public basis and returns to writing.

Show that the writer's render leaves the newsroom and the record unchanged, that
repeated renders are permitted, and that the coordinator's preview and the writer's
render produce identical visible files from the same article and sources. Confirm
challenge still saves its own assessment before any other reading, and that the
writer's pass cannot satisfy that requirement. Retain the existing preview,
approval and publication tests unchanged.

## What this does not do

It adds no round cap, no second writing invocation and no post-challenge rewriting
loop. It does not let the writer publish, approve or bypass challenge. It does not
make internal evidence citable; a later independent decision could add a public
methodology note, and this design deliberately leaves that open. Seeing the page is
not a guarantee of judging it well: it removes an asymmetry, and challenge and edit
remain the independent readers.
