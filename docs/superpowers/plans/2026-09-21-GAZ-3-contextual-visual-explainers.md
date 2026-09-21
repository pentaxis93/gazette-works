# GAZ-3: contextual and visual explainers — implementation plan

Status: Implemented and controlled demonstration independently accepted; ready
for a coordinator-selected converge stage. The [demonstration record](../evidence/GAZ-3-controlled-demonstration.md)
links the 129-test full suite, localized report-source repair, reader assessment,
evidence/process assessment and verified local release. The original independent
[pre-implementation assessment](../evidence/GAZ-3-plan-assessment-20260921/result.json)
remains the approach evidence. This plan covers only GAZ-3 implementation; it
does not itself authorize a live reporting cycle, collector repair, convergence,
integration, shipping, or public delivery.

## Outcome and boundary

Human and agent developers unfamiliar with a subject can read a sourced
explainer that establishes the relevant wider problem, the subject's distinctive
contribution, and consequential limits. The newsroom can research credible
public material beyond the seeded beat and choose prose, a comparison, or a
substantive static figure to teach that account. A controlled fixture story
passes through report, rendered reader-first challenge, edit, and an exact local
release without claiming selection or public delivery.

The accepted [explanatory-journalism design](../specs/2026-09-21-gazette-explanatory-journalism-design.md)
is binding on reader outcome, retained evidence, review, compatibility, and the
demonstration. The following are implementation choices: a version-2 article
with a small ordered body vocabulary; immutable raster figure files; and a
`preview` CLI that prepares the exact challenged rendering locally. A new
research service, a fifth editorial stage, an interactive runtime, outreach and
reply handling, and GAZ-4 collector repair are excluded.

## Settled representation and flow

Keep every version-1 paragraph-only article readable and releasable without
rewriting its historical bytes. New articles use `schema_version: 2` and replace
the top-level `paragraphs` with ordered `body` elements. Common article metadata,
claims, uncertainty, disclosures, byline, kind, and intended reader remain
unchanged.

| Element | Exact fields | Citation rule |
| --- | --- | --- |
| `paragraph` | `type`, `text`, `citation_refs` | Nonempty typed source references. |
| `heading` | `type`, `level`, `text`, `citation_refs` | Levels 2–4. Navigation headings use an empty list; a substantive heading carries typed support at its own location. |
| `list` | `type`, `style`, `items` | `style` is `ordered` or `unordered`; every item is `{text, citation_refs}` and has support. |
| `comparison` | `type`, `headers`, `rows` | Every header and cell is `{text, citation_refs}`; each row matches header width. Descriptive headers may have an empty list, but substantive headers carry typed support. This represents a small accessible table rather than a general data format. |
| `figure` | `type`, `asset`, `alt`, `caption`, `citation_refs` | `asset` is exactly `{ref, sha256, media_type}`; its bytes and digest must match a retained asset. Caption and visual relationship receive citations when substantive; `alt` explains the figure's information, not its decoration. |

Reporting accepts an optional `assets` collection alongside additional public
sources. Each item has only `id` and `body_base64`. Validation decodes it exactly
once, accepts only structurally valid PNG bytes, enforces a 5 MiB byte limit and
a 16-megapixel dimension limit, then derives (rather than trusts) the one
descriptor: `image/png`, `stories/<story>/assets/<sha256>.png`, and its digest.
It rejects cross-story references, symlinks, collisions, mismatched paths or
digests, malformed dimensions, and every supplied type/suffix claim. The
reporter then places that derived descriptor in a figure element. No SVG, HTML,
script, remote image URL, JPEG, WebP, or executable page content enters the
publication input. PNG-only is the smallest safe static asset surface for the
controlled diagram/chart/infographic demonstration without adding an image
decoder dependency; later formats require a separately justified validator.

Generalize citation resolution from paragraphs to cited body parts, returning a
stable ordered location (`element`, `part` of `body`/`header`/`item`/`cell`/`figure`,
and optional item/cell index) with each typed retained provenance record. The
renderer consumes exactly that ordered location and reference rather than merely
the next source. Deduplicate public source listings only when the complete
provenance is identical, as today. A figure's source assertions are challenged
like textual assertions; an illustrative figure must be labelled as such where a
reader encounters it. Existing source `revision` records a truthful version or
dated snapshot and renders under that neutral label, never as an invented Git
revision.

Add `python3 -m gazette preview --config PATH`. It is a local-only operation for
the reporter's current exact draft in the `challenging` state. It validates the
draft/dossier association and all cited source and figure digests, renders through
the same element renderer used by release, and writes an immutable preview
directory plus manifest. The manifest covers every reader-visible file (article
HTML, hashed stylesheet, and every figure asset), canonical article/dossier refs
and digests, all file digests, renderer/version identity, and the public base URL
used in links. Store its ref/digest in the challenging record and stage
assignment. The reader-assessment helper binds its immutable assessment to that
complete manifest before any dossier or source evidence is opened. Challenge,
edit approval, and release preparation reject an absent, mismatched, missing-asset,
changed-config, or stale assessment/preview. Release reuses the exact assessed
article HTML, stylesheet, and assets (adding only its release/home manifest
material), or refuses to release until an appropriate new preview and challenge
exist.

Release preparation validates and reuses the assessed preview presentation bytes,
copies its retained asset bytes under deterministic `assets/<sha256>.png` paths,
and includes every file and hash in the existing immutable release manifest. It
rejects an unknown element, invalid element shape, forbidden type, absent or
digest-mismatched asset, unresolved/mislocated citation, changed preview input,
or mismatch between the approved selection and the assessed bytes. Existing pages
and assets retain their byte-preservation and collision checks. The normal local
release remains the post-approval preview entry; `preview` is deliberately the
pre-challenge entry and never contacts a target.

## Implementation steps

1. Update `gazette/editorial.py`'s canonical article validation and citation
   resolver for v1/v2 dispatch. Add exact body/location validators and PNG-only
   immutable asset retention (signature/chunk/dimension/byte-limit checks), ensure
   article digests incorporate derived figure descriptors, and extend report/dossier
   validation so assets are retained before the article references them. Preserve
   v1 output byte-for-byte and reject unknown fields rather than silently losing
   new body data.

2. Extend `gazette/publish.py` with one normalized body rendering path for v1
   paragraphs and v2 elements. Render escaped headings, lists, semantic tables,
   figures with alt text/captions, exact localized citation markers, and a single
   provenance list; generate deterministic PNG paths and include their bytes in
   the release tree. Keep current escaping, HTTPS citation, article/dossier
   selection, predecessor preservation, manifest, and delivery-readback checks.
   Adjust `gazette/site.css` only for responsive figures/tables and accessible
   focus/readability; do not introduce a design system.

3. Add the local draft-preview builder and `preview` subcommand in
   `gazette/__main__.py` (with the smallest supporting publication/editorial
   helper). Have `gazette/cycle.py` prepare the preview after a report draft and
   pass its immutable reference to the challenger. Extend the record's expected
   inputs, reader-assessment storage, challenge validation, edit approval, and
   release preparation to bind and verify the preview manifest's complete file
   set, article/dossier, renderer and base-URL inputs. Preview failures leave the
   commission unready; they neither publish nor create a substitute article.

4. Revise `gazette/practices/report.md`, `challenge.md`, and `edit.md` and any
   assignment construction they rely on. Reporting must frame a reader question,
   permit relevant credible public research beyond seed membership, retain actual
   source bytes/origin/capture/version-or-dated-snapshot information, distinguish
   added research from seed observation, and choose a form that teaches. Challenge
   must first read the rendered preview, including narrow-screen and text
   alternative meaning, save the preview-bound assessment, then inspect dossier
   and evidence for visual claims, labels, quantities, omissions, and citations.
   Editing must judge relevance, contribution, limits, and intelligibility in the
   actual form. None of these changes require outside-source outreach.

5. Extend existing focused tests rather than adding a test harness. Cover v1
   acceptance/rendering and old-release byte preservation; each v2 element;
   per-location citation resolution (including substantive heading/header support
   and no shifted cell/element citations); PNG signature/dimension/byte/path/story/
   digest/collision failures; escaping and no executable asset input; preview
   state/association/all-file/config-input mutations; reader assessment binding;
   responsive semantic rendering; release manifest/readback inclusion and exact
   preview-byte reuse; and refusal to substitute an altered or missing figure
   after challenge/approval. Retain existing publication interruption and
   collision coverage.

6. Build a controlled newsroom fixture, not a new live cycle: one explainer uses
   retained public HTTPS context outside the seeded repositories and a substantive
   retained raster figure that teaches a relationship, comparison, or mechanism.
   Drive it through report, preview, reader-first challenge, edit, and verified
   local release. Record the fixture source/asset/article/preview/release digests,
   reader assessment, evidence review, mobile/narrow rendering and text-alternative
   observations. Compare it with the accurate-but-contextless walkthrough and an
   engaging unsupported-significance variant; the assessment must distinguish
   reader understanding from evidence validity and release mechanics.

## Checks and assessment boundaries

Run the focused editorial/publication tests while each contract is changed, then
`python3 -m unittest discover -s tests -p 'test_*.py'` before requesting
convergence. Inspect the controlled preview manually at a narrow viewport and
without relying on the image: the story must still communicate its problem,
contribution, tradeoffs, and the visual's relationship. Confirm release manifest
hashes cover the article and every figure asset; verify local served bytes match
the manifest and citations point only to retained validated public HTTPS sources.

The independent approach assessment has inspected this plan and the critical
editorial/publication contracts. Its three blockers—complete preview presentation
binding, byte-safe asset scope, and exact citations for headings/comparison
headers—are incorporated above; its route, response, limits, and retained
complexity rationale are retained in
[`GAZ-3-plan-assessment-20260921`](../evidence/GAZ-3-plan-assessment-20260921/result.json).
After a representative controlled path works, commission another independent
assessment of the implementation and fixture evidence; convergence then supplies
the final whole-contribution assessment. The plan assessment does not substitute
for either later boundary.

## Ready handoff

The implementation and controlled demonstration are complete. The invoking
coordinator may select `$converge GAZ-3` (Claude: `/converge GAZ-3`) under the run's
retained endpoint. The implementation stage returns `continue` without launching
that next stage. GAZ-4 repair, live reporting and production delivery remain
excluded; agent assessments do not supply the publisher's own reader judgment.
