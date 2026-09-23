# Implement editor finishing under contract 7

Implements the accepted [editor-finishing design](../../gazette-editor-finishing-design.md)
as one coherent contract change: the editor finishes and reads the article, may
request reporting within the commission, and approves the exact final page;
publication uses that approval; publications carry their own support; editorial
working material is removed when the commission ends.

Based on source at `84ec22f`. Keep the six stages, routing keys, article schemas
1 and 2 and the shared renderer. Add no second challenge, review panel, quota,
scheduler, held-article backlog, legacy adapter or migration. Runtime prose
(practices and agent-facing text in `cycle.py`) is authored separately by the
advanced tier; code workers implement interfaces and diagnostics only.

## Contract, returns and transitions

`EDITORIAL_CONTRACT = 7`. `legacy_refusal` names contract 6's last release,
`84ec22f`. Outcomes keep `schema_version: 1`, strict fields, exact
`expected_inputs`, `_Pending` staging and coordinator-owned transitions.

Edit return fields: `schema_version`, `expected_inputs`, `decision`, `beats`,
`evidence`, `editor_findings`, `dispositions`, plus variant fields.
`decision` is `{kind, reason, revisit_condition}` with `revisit_condition` text or
null; agent-authored `decision.article_ref` is removed (the coordinator derives
the selection).

| `decision.kind` | Variant fields | Result |
| --- | --- | --- |
| `approve` | `article`, `final_render`; optional `assets` | Final article and preview selected; `settled`, outcome `approved`. Requires a challenged article in this commission. |
| `investigation_request` | `request`; optional `article`, `assets` (only when a working article exists) | Save the working article and editor notes, create an edit-origin request, go to `investigating`. |
| `decline` | none | `settled`, outcome `decline`. |

`hold` is no longer an edit decision (find/commission holds unchanged). With no
article (writer returned `unresolved`), only `investigation_request` or `decline`
are valid; article/assets are refused.

**Article validation.** Generalise `_written_article` so edit reuses it:
kind and intended reader match the commission; citations only to admitted
source descriptors; claims name dossier findings with retained support; figures
may reuse the story's already-retained PNGs (loaded and verified, not
re-uploaded) or supply new validated PNGs. No new sources, experiments or
findings in edit. An unchanged approval returns the same article and normalises
to the same content-addressed ref.

**Editor findings** (`editor_findings`): `{id, affected_claim_ids, material,
finding, evidence_refs}`; IDs unique and disjoint from challenge finding IDs;
affected claim IDs must exist in the working article (the article the edit was
assigned). Empty affected list allowed for framing/structure concerns.
Findings recorded by an earlier edit return in the same commission (before an
investigation request) are carried and must still be disposed of.

**Dispositions**: `{finding_id, status, reason, evidence_refs}`. Every challenge
finding and every editor finding (current and carried) is disposed of exactly
once, material or not. Statuses:

- `corrected` — valid only if the final article differs from the article the
  concern was raised against.
- `removed` — valid only if every affected claim ID of that finding is absent
  from the final article (and the finding has at least one affected claim).
- `disagreed` — requires nonempty `evidence_refs`.
- `not-material` — reason must explain the reader effect (practice duty; not
  mechanically checked).
- `unresolved` — allowed only with `investigation_request` or `decline`.

The challenge's material flag does not override the editor's judgment. These
checks are all that is mechanical; whether the correction works is editorial.

**Investigation origin and routing.** Extract the writer's request validator
from `_write` and reuse it for edit. The saved request document replaces
`writer_return_ref` with `origin_stage` (`write`/`edit`) and `return_ref`,
derived from the applied stage. `_investigate` routes: edit origin with a working
article → `disposing`, preserving `article_ref`, the challenge, the working edit
notes (editor findings and their basis article digests, last dispositions) and
the request/response for the editor; otherwise → `writing` as today (clearing
draft fields). The working article may cite a finding the investigation
withdrew; it is revalidated only when the editor next returns it.
No mechanical duplicate-request detector: repeated futile requests are practice
guidance, and the latest unavailable response stays visible to the editor.

```
writing --article--> challenging --> disposing
writing --request--> investigating --(origin write or no article)--> writing
writing --unresolved--> disposing
disposing --request--> investigating --(origin edit + article)--> disposing
disposing --approve/decline--> settled   (approve -> publication)
```

## Final render and approval

- Assignment: edit gets `render.base_url` like write; `_invocation_facts` gives
  edit a `render_command`; `render_candidate`/`render_outcome` accept edit
  outcomes (approve or request carrying an article; with no `article`, render
  the current working article). The render still only replaces the invocation's
  `render/` directory and prints `{base_url, files}`.
- `final_render` is exactly that printed binding. No comprehension essay or
  saved reader-pass: the editor's reading is a practice duty; the software binds
  identity.
- Preview manifest drops the whole-dossier binding: `{schema_version, article,
  renderer, base_url, files}`. The challenge keeps binding its dossier through
  its own record. Because rendering is deterministic and previews are
  content-addressed, an unchanged article re-renders to the same preview; no
  separate reuse mechanism is needed.
- `check` gives edit the full write-free preflight (`preflight_stage_outcome`
  gains edit; remove the shallow `_existing_refs` edit branch). Preflight
  renders the returned article with the assignment's base URL and compares with
  `final_render`.
- Apply: re-render in memory, compare, stage the article, preview files and
  manifest in `_Pending`, then one record replacement selects them:
  `article_ref`, `preview_ref` = final preview, `editorial_outcome =
  {kind: approved, reason, revisit_condition, article_ref, preview: {ref,
  sha256}, dossier: {ref, sha256}}`. Apply needs the base URL: pass it
  explicitly (the saved assignment carries it; the coordinator also refuses an
  approval whose assignment URL differs from the configured one).
- `_prepare_pending_preview` / `writer_render_problem` remain for the writer →
  challenge path only.
- Nothing short of an applied approval makes an article publishable.

## Publication

`_article_selection` (approved) verifies the approved outcome: article pair,
final preview pair, dossier pair, active story. `_assessed_preview` is replaced
by `_approved_preview`: manifest names the approved article, base URL equals
the configured one, every visible file exists with its digest, exactly HTML +
one stylesheet + the article's figure assets, figure bytes equal retained PNGs,
source links equal the article's citations. It never opens the challenge, the
reader assessment, the writer's reader pass or the challenged draft. Remove the
pre-contract-3 re-render branch. Stale inputs, changed base URL, substituted
preview/HTML/CSS/PNG → refuse before target contact. Delivery protocol
(intent, conditional activation, readback, receipt, uncertain/blocked states) is
unchanged except for the package below.

### Self-contained publication package

`prepare_publication` writes, beside `release/`, in
`publications/<action-id>/`:

- `article.json` — exact final article bytes;
- `publication.json` — story ID, cycle ID, beat, article descriptor, and the
  account: the final dossier's `story`, `commission`, `source_findings`,
  `contradictions`, `gaps`, `experiments` (copied values, not refs), plus a
  support manifest `{original_ref: {path, sha256}}`;
- `support/` — copies of every file in the final dossier's retained-evidence
  inventory, each checked against its admitted digest, including citation
  source descriptors and their evidence blobs. (Review found that restricting
  this to durable kinds left accounts with dangling references.)

Payloads are written (immutable writer) before the intent. The intent names
the package's `article.json` and `publication.json` (relative refs under
`publications/<action>/`) instead of `stories/...` article and dossier refs.
Continuation copies `publications/` as it does today.

**Durable kinds** (one predicate in a small `gazette/retention.py`, shared by
packaging, beat validation and cleanup): `evidence/<digest>`,
`stories/<id>/sources/*`, `baselines/*.json`, `contexts/*.json`, and files
inside a `publications/<action>/` package. Dossiers, articles, previews,
assessments, reader passes, requests, returns, assignments, invocations,
selections, coverage snapshots and beat revisions are working material.

### Coverage

`coverage._verified_entry` reads the package: verify `article.json` and
`publication.json` digests against the intent, take title/standfirst/kind/
`establishes` from the article and story/cycle/beat from `publication.json`.
Entries expose `article` and `publication` descriptors instead of `dossier`.
Keep every receipt-chain check.

## Working-state lifecycle

**Beat references.** In `beats.py`, beat entry `refs` must be durable kinds
(still allowing files staged by the same return). The `stories` list accepts
known story identities (active story, stories in the record's cycle entries,
delivered stories) instead of requiring `stories/<id>/revisions/1.json`; same
change for `_find`'s story-ID reuse refusal. Drop the requirement that the beat
predecessor file exist: next revision number comes from the current revision;
the `predecessor` field may remain as a plain ref but is never read.

**Cleanup** (`gazette/lifecycle.py`), run under the newsroom lock:

- when: after publication is verified delivered (from `publish_selected` via
  the cycle after the publication lock is released, and on any later command
  that finds a delivered but uncleaned commission); after an edit decline; after
  a find/commission hold or decline settles; after explicit abandonment.
  Never inside validation/preflight, never with a pending invocation, never
  while publication is pending/uncertain/blocked.
- keep: `record.json`, lock, installed `practices/` and `.gazette-runtime/`,
  top-level `sources/` (observation repository mirrors), `publications/`,
  current beat revisions and the durable files they reference (plus a source
  descriptor's `evidence_ref`), current `baseline_ref` and the latest usable
  baseline, current `change_context_ref`, current `coverage_index_ref`.
- delete: everything else under Gazette-owned working directories
  (`assignments/`, `invocations/`, `returns/`, `previews/`, `stories/`,
  `selections/`, `catalogs/`, `contexts/`, `coverage/`, `baselines/`,
  `beats/*/revisions/` older revisions, `evidence/`, `briefs/`), except the keep
  set. Refuse symlinks/escapes; deleting an already-absent file succeeds.
- order: first replace the record (compact the active cycle to
  `{stage, story_id, outcome kind/reason, delivery_ref}`, clear working refs,
  set `cleanup: {cycle_id}`), then delete, then clear the marker. Admission
  completes a pending cleanup before new work. `_cycle_update`/`cycle_snapshot`
  stop accumulating `return_refs` and working pointers in history.
- An uncertain delivery keeps everything; cleanup waits for the receipt.

**Abandonment.** `gazette abandon --config PATH --cycle ID --reason TEXT`:
active cycle only; lock held; refuse a live or unsettled invocation (run the
cycle command to settle it first), approved-but-undelivered work, or
pending/uncertain/blocked publication. Records terminal kind `abandoned` with
the reason, then cleanup. A blocked commission is not abandoned automatically.

**Continuation.** `--continue-from` accepts only contract-7 settled sources
(older contracts refused with the 84ec22f guidance). Since a settled contract-7
newsroom is already cleaned, copying retained artifacts copies only memory and
publication packages. Retire `_archive_runtime` and the `history/` inert
image and its repeat validation if they only serve earlier contracts; keep
atomic import, disjointness, lock and receipt verification.

## Order (one worker, sequential)

1. Contract 7 edit validation, dispositions, editor findings, request origin and
   routing, `_investigate` routing; fixture builders in `tests/support/`.
2. Edit render/check/apply binding, manifest simplification, record selection.
3. Publication selection, package, intent and coverage.
4. `retention.py`, beat reference rules, `lifecycle.py`, cleanup call sites,
   `abandon` command, admission of pending cleanup, continuation.
5. Advanced-tier prose (separate worker) for `edit.md`, `charter.md`,
   `investigate.md`, `write.md`, `challenge.md`, `find.md`/`commission.md` where
   beat-ref rules changed, and `_WORK`/`_RETURN`/reading order in `cycle.py`;
   then adapt `tests/support/fake_agent.py`.
6. Docs: `docs/gazette-design.md`, `docs/gazette-explanatory-journalism-design.md`
   (mandatory rechallenge superseded), `docs/operations.md`, README; mark the
   design doc implemented. Full suite: `python3 -m unittest discover -s tests -t .`

## Checks (map to the design's demonstrations)

1. Repair: challenged draft with a material finding → edit returns revised
   article with `corrected` disposition, approved, one challenge only. Unchanged
   approval with clean challenge. `corrected` with unchanged article refused;
   `removed` with surviving claim refused; missing disposition for a
   nonmaterial finding refused; editor finding disposed.
2. Publication serves final preview bytes (v2 with figure); tamper article,
   manifest, HTML, CSS, PNG, base URL → refused before target. Delete the
   challenged draft, challenge preview and reader assessment after approval;
   publication still succeeds.
3. Clean challenge + edit changing title/standfirst/structure approved.
4. Edit request with working article → investigation → back to edit with the
   working article and notes; withdrawn finding must be repaired before
   approval. No-article request → writing → challenge. Unavailable response →
   decline or narrowed approval accepted; no hold.
5. Edit `check` write-free for every variant and late errors; interruption
   between artifact commit and record replacement recovers once; a rendered or
   saved candidate cannot publish.
6. Cleanup after delivery, decline and abandonment; not after a blocker alone;
   not with uncertain delivery; interrupted cleanup resumes. After cleanup (and
   with `stories/` deleted), coverage index and a second publication still work;
   beat refs survive; package readable on its own.

Superseded tests to replace (not delete for green): edit-hold and
exact-challenged-selection cases in `test_cycle.py`, `test_agent_boundary.py`,
`test_investigation_writing.py`, `test_publish.py`; challenged-preview /
reader-assessment publication cases in `test_gaz3_preview.py`; contract-4
approval in `test_reader_pass.py`; legacy continuation and inert-archive cases
in `test_continuation*.py`; predecessor retention in `test_beats.py`;
dossier-based coverage in `test_coverage.py`.

## Acceptance beyond fixtures

- **Controlled replay** (no live agent, local fake target): construct a
  contract-7 newsroom from the retained trial's article, source captures and
  findings (read-only use of
  `/var/lib/orca/.local/state/gazette-trials/20260923-2/newsroom`: article
  `stories/weforge-project-homes-20260923/articles/6d5be8d0….json`, challenge
  finding on claim `no-use-established`), a challenge with the same concern, and
  an edit return narrowing the external-use statement (uncertainty,
  `establishes`, disclosures) to what the four retained Commons documents
  support. Approve, deliver locally, verify bytes, coverage and cleanup.
  Optionally one live edit agent on the same constructed newsroom to see
  whether it repairs and improves the writing.
- **Fresh autonomous trial** after integration: zero history (clear site and
  old newsrooms per operations), fresh contract-7 newsroom, live agents.
