# Story Finding Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace Gazette's single selection stage with a story-finding stage and a commissioning stage, replace the coverage brief with per-beat state, and give both stages a coverage index of what readers have been told.

**Architecture:** The coordinator in `gazette/cycle.py` gains one record stage (`found`) between `observed` and `investigating`; `gazette/editorial.py` gains `_find` and `_commission` transitions and loses `_select`. Two new modules own the new memory: `gazette/coverage.py` builds the derived index from delivery receipts, and `gazette/beats.py` validates authored beat state. Practices in `gazette/practices/` are rewritten to match. Editorial contract becomes 6; contract-5 records are refused for new launches exactly as contract 4 is today.

**Tech Stack:** Python 3.11+, standard library only, `unittest` (`python3 -m unittest`), fixtures in `tests/support/`.

**Spec:** `docs/gazette-story-finding-design.md`

## Global Constraints

- Editorial contract is `6`; `19b8cd8` remains the last four-stage release, `a6ff453` the last contract-4 release, and `f170fcd` the last contract-5 release.
- Six configured stage keys: `find`, `commission`, `investigate`, `write`, `challenge`, `edit`. No implicit assignment; the old five-key table is a configuration error naming the missing key.
- Every stage outcome uses `schema_version: 1` and echoes `expected_inputs` exactly. The coordinator alone writes `record.json`; all other artifacts are immutable and content- or revision-addressed.
- Beat state is replaced whole per revision, never appended; the canonical JSON bytes of one beat revision must not exceed `65536`.
- Only delivered articles (verified receipts) enter the coverage index.
- Article validation requires `establishes` on every newly written article (both schema versions 1 and 2); the renderer does not display it.
- No scoring, ranking, or candidate-count rule anywhere in code; the coordinator checks shape, references and consistency only.
- Practices are the agents' contract; keep every field name in a practice identical to the validator.

## Review Focus

1. A continued newsroom from contract 5 has `brief_ref` and no `beat_refs`; the first find must receive the legacy brief as a reference and be able to create the first beat. (Test in Task 7.)
2. A delivery receipt whose intent no longer matches must not enter the coverage index; a mismatched entry silently teaching the finder that a held story was published is the worst failure of this design. (Test in Task 1.)
3. A find return that names a candidate as `lead` but omits it from the beat's leads, or selects a candidate it also folds, must be refused whole with nothing written. (Test in Task 4.)
4. A commission return on the `commission` decision must not be able to smuggle in a beat revision, and a `hold` must not be accepted without one. (Test in Task 4.)
5. An edit `beats` map that omits the story's own beat, or a beat state whose `established_by` names an undelivered story, must be refused. (Tests in Tasks 2 and 6.)

---

## Contracts

These shapes are the source of truth for Tasks 2 through 6. Every practice and validator uses these exact names.

### Record fields

`initial_record()` adds `"beat_refs": {}`, `"coverage_index_ref": None`, `"selection_ref": None` and renames `selection_context_ref` to `change_context_ref`. `brief_ref` stays in the record shape as legacy memory (read, never written by contract 6). `beat_refs` maps beat id to `beats/<beat>/revisions/<n>.json`. `cycle_snapshot`, `transition_to_cycle`, `_cycle_update` and the `inspect` summary carry `beat_refs`, `coverage_index_ref`, `selection_ref` and `change_context_ref`. `transition_to_cycle` keeps `beat_refs` and `coverage_index_ref` as memory and clears `selection_ref`.

Stage map: `STAGES = {"observed": "find", "found": "commission", "investigating": "investigate", "writing": "write", "challenging": "challenge", "disposing": "edit"}`; `_STAGE_BEFORE` is its inverse.

### Coverage index (`coverage/<sha256>.json`)

```json
{"schema_version": 1, "entries": [
  {"sequence": 1, "story_id": "...", "cycle_id": "...", "beat": "weforge" | null,
   "verified_at": "2026-09-23T10:00:00+00:00" | null,
   "title": "...", "standfirst": "...", "kind": "news" | "explainer" | null,
   "public_path": "stories/<story>/index.html",
   "article": {"ref": "...", "sha256": "..."}, "dossier": {"ref": "...", "sha256": "..."},
   "receipt": {"ref": "...", "sha256": "..."},
   "establishes": ["..."]}
]}
```

Entries are ordered by `sequence`, which follows the `predecessor_receipt_ref` chain from the record's latest delivery back to the first. `beat` comes from the dossier's `story.beat` when present. `verified_at` is a new receipt field (Task 1); legacy receipts give `null`.

### Beat state (authored part, one document per beat)

```json
{"scope": "text", "status": "active" | "retired", "revision_note": "text",
 "orientation": [{"id": "...", "statement": "...", "refs": ["..."], "established_by": ["story-id"]}],
 "baselines": [{"id": "...", "statement": "...", "as_of": "text", "refs": ["..."]}],
 "trajectories": [{"id": "...", "statement": "...", "stories": ["story-id"], "refs": ["..."]}],
 "threads": [{"id": "...", "statement": "...", "why_it_matters": "...", "condition": "...", "refs": ["..."], "stories": ["story-id"]}],
 "leads": [{"id": "...", "proposition": "...", "kind": "news" | "explainer", "contained_by": "text" | null,
            "assumes": [{"concept": "...", "established_by": ["story-id"]}], "why_not_now": "...", "refs": ["..."]}]}
```

Rules: ids unique within each list; every entry has at least one `refs` item or one story id (leads and baselines need `refs`); `refs` are canonical newsroom-relative retained files, including files the same return adds; `established_by` ids must be in the coverage index; `stories` ids must have `stories/<id>/revisions/1.json`; text fields nonempty; canonical bytes at most `65536`. The coordinator saves `{"schema_version": 1, "beat": id, "revision": n, "predecessor": ref | null, "updated_by": "find" | "commission" | "edit", "cycle_id": ..., ...authored}` at `beats/<beat>/revisions/<n>.json`. A beat id is an ID (`_ID` pattern).

### Find return

```json
{"schema_version": 1, "expected_inputs": {...},
 "developments": [{"id": "...", "statement": "...", "new_to": ["world" | "gazette" | "readers"], "evidence_refs": ["..."]}],
 "observation_limits": "text",
 "candidates": [{"id": "...", "proposition": "...", "kind": "news" | "explainer", "evidence_refs": ["..."],
                 "contained_by": "candidate-id" | null,
                 "assumes": [{"concept": "...", "established_by": ["story-id"]}],
                 "why_now": "...", "what_follows": "...",
                 "disposition": {"kind": "selected" | "folded" | "lead" | "dropped", "reason": "..."}}],
 "decision": {"kind": "select" | "hold" | "decline", "reason": "...", "revisit_condition": "...", "candidate_id": "..."},
 "story": {"story_id": "...", "beat": "beat-id"},
 "beats": {"beat-id": <authored beat state>},
 "sources": [...optional, investigate capture shape...],
 "evidence": ["..."]}
```

Rules: `developments` `evidence_refs` and `candidates` `evidence_refs` nonempty; `new_to` nonempty subset; `contained_by` names another candidate; exactly one candidate `selected` when `decision.kind == "select"` and it equals `decision.candidate_id`; no `selected`, no `folded` and no `candidate_id` otherwise; `story` present only for select; `story.story_id` not previously commissioned; `story.beat` must be a key of `beats`; every candidate with disposition `lead` must have a lead with the same `id` in `beats[story.beat].leads` (for select) or in some returned beat (for hold/decline); `beats` may add beats or retire existing ones; a beat not in `beats` is unchanged.

Coordinator effects on select: save `selections/<cycle>.json` (`{"schema_version": 1, "cycle_id", "developments", "observation_limits", "candidates", "decision", "evidence", "story": {"story_id", "beat", "proposition", "kind", "assumes", "contained_by", "why_now", "what_follows", "folded": [candidate ids]}, "beats": {beat: ref}}`), save beat revisions, save dossier revision 1 (schema 3) with `commission: null`, `story` (the same object as the selection's story), `selection: {ref, sha256}`, `beat_ref`, then `stage: "found"`, `active_story`, `selection_ref`, `beat_refs` updated, `dossier_ref`, `commission_ref: None`. On hold/decline: save selection and beats, `stage: "settled"`, `editorial_outcome` from the decision.

### Commission return

```json
{"schema_version": 1, "expected_inputs": {...},
 "decision": {"kind": "commission" | "hold", "reason": "...", "revisit_condition": "..."},
 "commission": {"question", "reader_value", "return_condition", "source_boundary": [], "initial_evidence": [],
                "constraints": [], "kind", "intended_reader", "narrowing": "text" | null},
 "beats": {"beat-id": <authored beat state>},
 "sources": [...optional...], "evidence": ["..."]}
```

Rules: `commission` required for `commission`, refused for `hold`; `beats` required (nonempty, containing the story's beat) for `hold`, refused for `commission`; `commission.kind` equals `story.kind`. Effects on commission: dossier revision 2 with `commission` set; `stage: "investigating"`, `commission_ref` = revision 2 ref. On hold: beat revisions saved with `updated_by: "commission"`, dossier revision 2 with `decision`, `stage: "settled"`, `editorial_outcome: {"kind": "hold", ...}`.

### Edit return

As today, with `brief` replaced by `beats` (required, nonempty, must include the story's beat). Saved with `updated_by: "edit"`.

### Article

`establishes`: required nonempty list of nonempty text, on both schema versions. Coverage index reads it; renderer ignores it.

### Expected inputs

`expected_inputs()` adds `coverage_index` `{ref, sha256}` when the record names one, `selection` when `selection_ref` is set, `change_context` (renamed from `selection_context`), and `beats` as `{beat_id: {ref, sha256}}` (present, possibly empty, for every stage). `brief` is included only when a legacy `brief_ref` exists.

---

### Task 1: Coverage index module

**Files:**
- Create: `gazette/coverage.py`
- Modify: `gazette/publish.py:673-721` (`_readback` return, `_finish_receipt`)
- Modify: `gazette/observe.py:264-353` (remove `published_coverage` and `coverage_brief` from the context; rename function to `change_context`)
- Modify: `gazette/records.py:150-158` (`create_newsroom` adds `coverage`, `beats`, `selections` directories)
- Test: `tests/test_coverage.py` (new), `tests/test_editorial_context.py` (move the delivered-coverage test)

**Interfaces:**
- Produces: `coverage.build_coverage_index(newsroom: Path, record: dict) -> dict` (pure), `coverage.write_coverage_index(newsroom: Path, record: dict) -> str` (returns `coverage/<sha256>.json`, idempotent for identical content via `write_immutable_json`), `coverage.delivered_story_ids(index: dict) -> set[str]`.
- Produces: `observe.change_context(newsroom, current_ref) -> dict` with keys `schema_version, mode, current, previous, changes, gaps, limits` only.
- Consumes: `publish._receipt_delivery` for chain walking (reuse it for the head; walk `predecessor_receipt_ref` from each intent).

- [ ] **Step 1: Write failing tests** in `tests/test_coverage.py`. Build a temp newsroom with `create_newsroom`; write two publications like `tests/test_continuation.py` `setUp` does (intent + receipt + release manifest + article JSON with `establishes` and a `stories/<id>/revisions/1.json` dossier containing `cycle_id` and `story: {"beat": "weforge"}`), chain the second intent's `predecessor_receipt_ref` to the first receipt, set `record["delivery_ref"]` to the second receipt. Assert: two entries in sequence order 1, 2; `establishes`, `beat`, `cycle_id`, `title` populated; a third publication directory whose receipt `manifest_sha256` differs from its intent is absent; a legacy article without `establishes` yields `[]` and a legacy receipt without `verified_at` yields `null`; `write_coverage_index` returns the same ref twice and the file's digest equals its name; `delivered_story_ids` returns both ids.
- [ ] **Step 2: Run** `python3 -m unittest tests.test_coverage -v`; expect ImportError.
- [ ] **Step 3: Implement** `gazette/coverage.py`. Walk from `_receipt_delivery(newsroom, record)` (returns `None` when nothing delivered) through `intent["predecessor_receipt_ref"]`, verifying each step with the same checks `observe.selection_context` used (`release_id`, `manifest_sha256`, `article_sha256`, and that the retained article's digest matches the intent). Stop at `None`. Reverse to number sequences from 1. Read the article for `title`, `standfirst`, `kind`, `establishes`; read the intent's `dossier.ref` for `cycle_id` and `story.beat`. Add `verified_at` (`datetime.now(timezone.utc).isoformat()`) to `_readback`'s returned receipt. Delete the receipt loop from `observe.selection_context`, rename it `change_context`, and update its docstring and `limits` text to drop the "read published articles" clause. Add the three directories to `create_newsroom`.
- [ ] **Step 4: Move** `test_delivered_coverage_uses_receipt_html_digest_and_intent_article_digest` from `tests/test_editorial_context.py` into `tests/test_coverage.py` against `build_coverage_index`; update the two remaining context tests to call `change_context` and drop the `published_coverage` assertion. Update `tests/test_observe.py` imports of `selection_context`.
- [ ] **Step 5: Run** `python3 -m unittest`; expect all green except any test referencing the removed `published_coverage` key (fix those in this task).
- [ ] **Step 6: Commit** `Build a coverage index from verified delivery receipts`.

### Task 2: Beat state validation

**Files:**
- Create: `gazette/beats.py`
- Test: `tests/test_beats.py`

**Interfaces:**
- Produces: `beats.BEAT_STATE_LIMIT = 65536`; `beats.validate_beat_state(pending, beat_id: str, supplied, *, delivered: set[str], updated_by: str, cycle_id: str, predecessor_ref: str | None) -> str` returning the new revision ref, staging the document through `pending.json` (import `_Pending`, `_fields`, `_text`, `_id`, `_list`, `_object`, `EditorialValidationError` from `gazette.editorial`); `beats.beat_revision_ref(beat_id, revision) -> str`.
- Consumes: `records.canonical_json_bytes` for the size check; `pending.refs` for `refs` (this admits files the return adds).

- [ ] **Step 1: Write failing tests** in `tests/test_beats.py` using a temp newsroom and a `_Pending`. A helper `state(**overrides)` builds a valid document with one entry per section referencing `baselines/baseline.json`. Assert: a valid state saves at `beats/weforge/revisions/1.json` with `schema_version 1`, `beat`, `revision 1`, `predecessor None`, `updated_by`, `cycle_id`; a second call with `predecessor_ref` set yields revision 2 and names its predecessor; duplicate ids within `threads` are refused; an orientation entry with empty `refs` and empty `established_by` is refused; a lead with empty `refs` is refused; `established_by: ["never-delivered"]` is refused with a message naming the story; `stories: ["no-such-story"]` in a trajectory is refused; an undefined section key is refused; `status: "archived"` is refused; a `scope` of 70,000 characters is refused with "65536"; an invalid beat id is refused; after any refusal `pending.files` is unchanged.
- [ ] **Step 2: Run** `python3 -m unittest tests.test_beats -v`; expect ImportError.
- [ ] **Step 3: Implement** `gazette/beats.py` following the Contracts section exactly. Check the size on `canonical_json_bytes` of the full saved document. Read the predecessor to derive the next revision number (reuse `editorial._next_revision`).
- [ ] **Step 4: Run** the beat tests; expect PASS.
- [ ] **Step 5: Commit** `Validate authored beat state as a bounded, referenced document`.

### Task 3: Practices for contract 6

**Files:**
- Create: `gazette/practices/find.md`
- Rename: `gazette/practices/select.md` to `gazette/practices/commission.md` (`git mv`), then rewrite
- Modify: `gazette/practices/edit.md`, `gazette/practices/write.md`, `gazette/practices/challenge.md`, `gazette/practices/charter.md`, `gazette/practices/investigate.md` (one paragraph referencing the commission's story)

No unit tests; Task 4 installs and reads these files. Write them from the spec and the Contracts section. Each practice's return-contract section lists every field with the same names the validator uses.

- [ ] **Step 1: Write `find.md`.** Sections: role and inputs (charter, change context, baseline, coverage index, every beat's scope line, the full state of beats the changes touch, a legacy `brief_ref` when present as archive material); "Establish what is new" (the three baselines: world, Gazette, readers; grep the coverage index rather than reading it); "Generate candidates as propositions" (one or two plain sentences; the shapes of a strong story from the spec; climb the containing-story ladder for every candidate; list what each assumes and grep `establishes` in the index for each concept; why now and what follows); "Choose by judgment" (record the comparison in `decision.reason`; dispose of every other candidate as folded, lead or dropped; new versus mature beat needs no rule); "Revise the beat state" (the five sections, the governing rule, the revision note, what leaves the state and why, creating or retiring a beat); "Retrieve history when a subject has prior coverage"; the return contract verbatim from Contracts; the blocked return and check command boilerplate copied from `investigate.md`.
- [ ] **Step 2: Rewrite `commission.md`** from `select.md`. Remove observation assessment, coverage assessment, brief and selection rationale. Keep: charter references, what a commission is (question, reader value, return condition, source boundary, initial evidence, constraints, kind, intended reader), "the story is fixed; you may narrow with a reason", "what the reader must be told first comes from the story's `assumes` with no `established_by`", hold when the story cannot be commissioned from available material with a beat revision, the return contract from Contracts.
- [ ] **Step 3: Edit `edit.md`.** Replace every "coverage brief" instruction with the beat revision: what this story established or failed to establish, threads and leads to revise, what leaves the state; judge the article against the dossier's `story` and the selection record's `why_now` and `what_follows` instead of `selection_rationale` and `coverage_context`; return `beats` instead of `brief` in the contract section.
- [ ] **Step 4: Edit `write.md`** to require `establishes` in the article (plain propositions the story makes available to later coverage; not claims of significance; checked by challenge against the page) and to say the writer reads the dossier's `story` for the proposition. Edit `challenge.md` to check each `establishes` proposition against the rendered page and report an unestablished one as a material finding. Edit `charter.md`'s "Leave a newsroom another invocation can use" to describe beat state and the coverage index instead of the coverage brief. Edit `investigate.md` where it names the commission's inputs to mention the story proposition.
- [ ] **Step 5: Commit** `Author find and commission practices and revise the others for beat state`.

### Task 4: Find and commission stages

**Files:**
- Modify: `gazette/editorial.py` (contract, stage tables, `expected_inputs`, `_next_dossier`, `_select` replaced by `_find` and `_commission`, `_TRANSITIONS`, `_article_document` for `establishes`, `_decision` optional keys)
- Modify: `gazette/cycle.py` (`STAGES`, `_PRACTICES`, `_WORK`, `_RETURN`, `_input_references`, `prepare_stage` editorial inputs, `_capture_new_cycle_baseline` writes the coverage index, `_LEGACY_RELEASES`)
- Modify: `gazette/routing.py:26-31` (`AGENT_STAGES`, `STAGE_KEYS` identity for six stages)
- Modify: `gazette/config.py:104-110` (legacy diagnostic names six keys)
- Modify: `gazette/records.py` (`initial_record`, `cycle_snapshot`, `transition_to_cycle`)
- Modify: `gazette/outcome.py:107-140` (`_existing_refs` for find and commission)
- Modify: `gazette/__main__.py:44-50` (inspect summary keys)
- Modify: `config/gazette.example.toml`, `tests/support/catalog.py` (`STAGES`), `tests/test_agent_routing.py` (`AGENTS` text and key-count assertions)
- Modify: `tests/support/editorial.py`, `tests/support/fake_agent.py`, `tests/test_cycle.py`, `tests/test_persistence.py`, `tests/test_agent_boundary.py`, `tests/test_investigation_writing.py`, `tests/test_reader_pass.py`, `tests/test_gaz3_preview.py` (fixture setups set `editorial_contract: 6` and `change_context_ref`)

**Interfaces:**
- Consumes: `coverage.write_coverage_index`, `coverage.delivered_story_ids`, `beats.validate_beat_state`.
- Produces: `editorial.EDITORIAL_CONTRACT == 6`; `editorial._find`, `editorial._commission`; fixture helpers `ContractNewsroom.find_outcome(decision="select")`, `.commission_outcome(decision="commission")`, `.to_investigating()` (applies find then commission); fake agent modes `find` (`valid`, `hold`, `decline`, `invalid`, `missing`, `exit`, `lead-missing`) and `commission` (`valid`, `hold`, `hold-without-beats`).

- [ ] **Step 1: Write failing tests** in `tests/test_cycle.py` (replace the selection tests) and `tests/test_persistence.py`:
  - `test_find_select_creates_selection_beat_and_story_dossier`: after `apply("find", self.find_outcome())`, record stage is `found`, `selection_ref` is `selections/cycle-1.json`, `beat_refs == {"weforge": "beats/weforge/revisions/1.json"}`, dossier revision 1 has `schema_version 3`, `commission None`, `story.proposition` equal to the selected candidate's, `story.folded == ["gazette-launch"]`, `selection` digest pair matches the file.
  - `test_find_hold_settles_and_still_saves_beats`: `decision hold` with the candidate retained as lead; record settled, outcome hold, `beat_refs` set, no `stories/` directory created.
  - `test_find_refuses_lead_candidate_missing_from_beat_leads`, `test_find_refuses_selected_candidate_also_folded`, `test_find_refuses_story_beat_not_in_beats`, `test_find_refuses_recommissioned_story_id`, `test_find_refuses_undefined_field` (`brief` key), each asserting nothing new is written (reuse `_fingerprint` from `tests/test_persistence.py`).
  - `test_commission_sets_commission_and_goes_to_investigation`: after `to_investigating()`, stage `investigating`, `commission_ref` is dossier revision 2, dossier `commission.kind == story.kind`, retained inventory includes the baseline.
  - `test_commission_hold_requires_and_saves_beat_revision`: hold without `beats` refused with "beats"; hold with `beats` settles, `beat_refs["weforge"]` ends in `/2.json`, revision 2 has `updated_by: "commission"`.
  - `test_commission_refuses_beats_on_commission` and `test_commission_refuses_kind_change`.
  - `test_expected_inputs_bind_beats_coverage_index_and_selection`: after find, `expected("commission")` contains `beats.weforge`, `coverage_index`, `selection`, `change_context` pairs and no `brief`.
  - In `tests/test_persistence.py`, extend the every-stage invalid-outcome and replay tests with `find` and `commission`.
- [ ] **Step 2: Run** `python3 -m unittest tests.test_cycle`; expect failures on missing helpers.
- [ ] **Step 3: Update fixtures.** In `tests/support/editorial.py` rename the mixin to `ContractNewsroom` (keep `ContractFourNewsroom = ContractNewsroom` for one commit, then drop it), set `editorial_contract: 6`, `change_context_ref`, write a coverage index into the fixture via `write_coverage_index` and set `coverage_index_ref`. Add `beat_state()` (valid document with one orientation entry, one thread, and leads for any candidate disposed as lead), `find_outcome(decision="select")` with two candidates (`weforge-exists` selected with `contained_by None`, `gazette-launch` folded, and for hold a `commons-protocol` lead), `commission_outcome(decision="commission")`, `to_investigating()`. Update `article()` with `establishes`. Update `edit()` to return `beats`. Replace `to_writing` to call `to_investigating()`.
- [ ] **Step 4: Implement** the code changes listed under Files, following Contracts. Notes: `_find` derives `story` from the selected candidate and writes it into both the selection record and the dossier; `_next_dossier` sets `beat_ref` from `record["beat_refs"][prior["story"]["beat"]]` and carries `story` and `selection`; bump dossier `schema_version` to 3 at `editorial.py:840`, `941` and `1041`, and in `_previous_dossier`; `_capture_new_cycle_baseline` calls `write_coverage_index` after a usable baseline and stores `coverage_index_ref`; `_input_references` for `find` lists charter, `find.md`, baseline, change context, coverage index, every beat ref and a legacy `brief_ref`; for `commission` the same plus the dossier; `prepare_stage` `editorial_inputs` add `beat_refs`, `coverage_index_ref`, `selection_ref`; `_LEGACY_RELEASES[5] = ("the contract that found and commissioned in one selection stage", "the last contract-5 release, f170fcd")`.
- [ ] **Step 5: Update the fake agent** with `_find` and `_commission` builders (valid returns mirroring the fixtures; `lead-missing` omits the lead from the beat; `hold-without-beats` omits `beats`), rename the dispatch table, and add `establishes` to its articles and `beats` to `_edit`. In `tests/test_agent_boundary.py` replace `FIVE` with `SIX = ["find", "commission", "investigate", "write", "challenge", "edit"]`, unpack six invocations, assert six pids, set `editorial_contract: 6` and `change_context_ref` in `setUp`, change plan keys from `select` to `find`, and add `test_commission_hold_settles_after_two_invocations` and `test_find_lead_missing_blocks_with_invalid_outcome`.
- [ ] **Step 6: Run** `python3 -m unittest`; iterate until green. The old `test_editorial_context.CompleteStoryContracts` brief assertion becomes an assertion that the held dossier's `beat_ref` equals `record["beat_refs"]["weforge"]`.
- [ ] **Step 7: Commit** `Find the story, then commission it: two stages under editorial contract 6`.

### Task 5: Outcome helper and prompt facts

**Files:**
- Modify: `gazette/outcome.py` (`_existing_refs`: for `find`, every `developments[].evidence_refs` and `candidates[].evidence_refs`; for `commission`, `commission.source_boundary` and `commission.initial_evidence` when present)
- Modify: `gazette/cycle.py` (`_WORK["find"]`, `_WORK["commission"]`, `_RETURN["find"]`, `_RETURN["commission"]` written from the Contracts section in the same register as the existing entries)
- Test: `tests/test_agent_boundary.py` (extend the existing check-command matrix at lines 360-400 with `find` and `commission` cases: an evidence ref that does not exist exits 3; a valid return exits 0)

- [ ] **Step 1: Write the two matrix cases** and run; expect failure for `find` because `_existing_refs` ignores candidate refs.
- [ ] **Step 2: Implement** and run `python3 -m unittest tests.test_agent_boundary`; expect PASS.
- [ ] **Step 3: Commit** `Preflight find and commission references and describe their assignments`.

### Task 6: Edit returns beat state; articles declare what they establish

**Files:**
- Modify: `gazette/editorial.py` (`_edit`: `beats` replaces `brief`; `_OUTCOME_FIELDS`/`_OUTCOME_REQUIRED` for `edit`; `_article_document` requires `establishes`)
- Modify: `gazette/coverage.py` only if `establishes` reading needs adjustment (it should not)
- Test: `tests/test_cycle.py`, `tests/test_reader_pass.py`, `tests/test_gaz3_preview.py`, `tests/test_investigation_writing.py`

- [ ] **Step 1: Write failing tests**: `test_edit_requires_the_story_beat_in_beats` (a `beats` map with a different beat id is refused with the story's beat name; an empty map is refused); `test_edit_saves_beat_revision_with_updated_by_edit`; `test_article_requires_nonempty_establishes` for both schema versions; `test_challenge_can_read_establishes_from_article` (the saved article JSON contains the list unchanged); `test_renderer_ignores_establishes` (rendered HTML does not contain the proposition text).
- [ ] **Step 2: Run**; expect failures.
- [ ] **Step 3: Implement.** In `_edit`, validate `beats` through `validate_beat_state` with `updated_by="edit"`, refuse when the story's beat is absent, update `beat_refs`, and pass the updated record to `_next_dossier`. Remove the `_brief` function and `_coverage_context` once nothing references them. Add `establishes` to `_article_document`'s required sets and copy it into the document.
- [ ] **Step 4: Run** `python3 -m unittest`; expect PASS.
- [ ] **Step 5: Commit** `Edit revises beat state and articles declare what they establish`.

### Task 7: Continuation, legacy refusal and recovery

**Files:**
- Modify: `gazette/continuation.py` (nothing structural; `_copy_retained_artifacts` already copies `beats/`, `selections/`, `coverage/`; `transition_to_cycle` carries `beat_refs`)
- Modify: `gazette/cycle.py:82-97` (`legacy_refusal` treats contract 5 as legacy for launches and pending recovery)
- Modify: `gazette/routing.py:185-247` (`launch_provenance_problem` rejects a launch whose `stage_key` is `select`)
- Test: `tests/test_continuation.py`, `tests/test_continuation_safety.py`, `tests/test_agent_boundary.py`

- [ ] **Step 1: Write failing tests**: `test_continued_legacy_newsroom_offers_brief_to_first_find` (source has `brief_ref` and no `beat_refs`; after import, `prepare_stage(..., "find")` references include `briefs/1.json` and `expected_inputs` contains `brief` but `beats == {}`); `test_continued_newsroom_carries_beat_refs_and_rebuilds_coverage_index` (source has `beat_refs` and one delivery; after import and `_capture_new_cycle_baseline` with a fixture seed, `beat_refs` unchanged and `coverage_index_ref` names a file whose entries include the old story); `test_unfinished_contract_five_record_is_refused_for_launch` (record at contract 5 stage `observed` with agents configured raises `CycleError` naming `f170fcd`); `test_settled_contract_five_history_continues` (settled contract-5 source imports and its `brief_ref` survives).
- [ ] **Step 2: Run**; expect failures.
- [ ] **Step 3: Implement** the small changes and run the whole suite; expect PASS.
- [ ] **Step 4: Commit** `Continue settled contract-5 history and refuse its unfinished work`.

### Task 8: Documentation and configuration

**Files:**
- Modify: `README.md` (setup: six stage keys; cycle description: find, commission; beat state and coverage index paragraphs replacing the brief paragraphs; contract 6 and legacy sentences; newsroom layout: `beats/`, `selections/`, `coverage/`)
- Modify: `docs/operations.md` (stage keys, contract 6, `f170fcd`, retention list adds beat revisions, selection records and coverage indexes)
- Modify: `docs/roadmap.md` (link the story-finding design under the implemented designs paragraph; add a shipped outcome once the acceptance trial has run, not before)
- Modify: `config/gazette.example.toml` (six keys with the example assignment: `find = "advanced"`, `commission = "general"`, `write = "advanced"`, the rest `general`)
- Modify: `docs/gazette-agent-routing-design.md` (one sentence at the top noting that contract 6 split its select stage; see the story-finding design)

- [ ] **Step 1: Make the edits.** Keep the README's structure; replace paragraphs rather than appending.
- [ ] **Step 2: Verify** with `grep -rn "brief\|select stage\|five stage\|contract 5" README.md docs/operations.md config/` and resolve every hit that is not historical.
- [ ] **Step 3: Run** `python3 -m unittest` one final time and record the result in the commit body.
- [ ] **Step 4: Commit** `Document story finding, beat state and the coverage index`.

---

## Acceptance beyond the tests

The fixture suite establishes mechanics only. After integration, rerun the Zero History trial from a fresh newsroom (delete the site's stories first, per the live-test procedure) and then run a second cycle on the same newsroom. Inspect `selections/<cycle>.json`, `beats/weforge/revisions/1.json` and the commission. The judgment of whether the chosen story is the right one belongs to the publisher.
