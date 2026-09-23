#!/usr/bin/env python3
"""Deterministic stand-in for a Codex or Claude editorial agent.

Installed as ``codex`` or ``claude`` on a test PATH.  It runs in the newsroom
with its prompt on stdin, like a real stage agent, and uses only the newsroom's
``.gazette-runtime`` copy of Gazette.  ``GAZETTE_FAKE_PLAN`` (JSON) chooses a
behaviour per stage; a list chooses one per successive invocation of that
stage, repeating its last entry.  The default returns a valid outcome for a
complete story: commission, investigation, article, challenge and approval.
"""

from __future__ import annotations

import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

NEWSROOM = Path.cwd()
sys.path.insert(0, str(NEWSROOM / ".gazette-runtime"))

from gazette.editorial import expected_inputs  # noqa: E402
from gazette.records import read_record  # noqa: E402

READER = "Developer new to this project"
BASELINE = "baselines/baseline.json"
STORY = "bounded-story"
SOURCE = f"stories/{STORY}/sources/source.json"


def _digest(reference: str) -> dict:
    return {"ref": reference, "sha256": hashlib.sha256((NEWSROOM / reference).read_bytes()).hexdigest()}


def _json(reference: str) -> dict:
    return json.loads((NEWSROOM / reference).read_text(encoding="utf-8"))


def _source(source_id: str, body: bytes) -> dict:
    return {"id": source_id, "origin": os.environ["GAZETTE_FAKE_SOURCE_URL"],
            "public_url": os.environ["GAZETTE_FAKE_SOURCE_URL"], "captured_at": "2026-09-20T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": "published source", "revision": "abc123",
            "content_type": "text/plain", "body_base64": base64.b64encode(body).decode("ascii")}


def _beat(leads=None, note="Establish the beat.") -> dict:
    return {"scope": "Bounded Gazette fixture stories.", "status": "active", "revision_note": note,
            "orientation": [{"id": "fixture", "statement": "This beat covers the fixture subject.",
                             "refs": [BASELINE], "established_by": []}],
            "baselines": [], "trajectories": [],
            "threads": [{"id": "watch", "statement": "Watch for changed evidence.",
                         "why_it_matters": "It may change the account.",
                         "condition": "New retained evidence appears.", "refs": [BASELINE], "stories": []}],
            "leads": list(leads or [])}


def _find(record: dict, mode: str, _index: int) -> dict:
    kind = mode if mode in {"hold", "decline"} else "select"
    selected = {"id": "bounded-story", "proposition": "The retained baseline supports a bounded explanation.",
                "kind": "explainer", "evidence_refs": [BASELINE], "contained_by": None,
                "assumes": [{"concept": "the fixture subject", "established_by": []}],
                "why_now": "The subject has not yet been explained.",
                "what_follows": "Later changes can be compared with this account.",
                "disposition": {"kind": "selected", "reason": "It is the useful containing story."}}
    folded = {"id": "fixture-detail", "proposition": "One fixture detail belongs in the account.",
              "kind": "news", "evidence_refs": [BASELINE], "contained_by": "bounded-story",
              "assumes": [], "why_now": "It appears in the baseline.",
              "what_follows": "It will be explained inside the selected story.",
              "disposition": {"kind": "folded", "reason": "It belongs in the containing story."}}
    lead = {"id": "later-detail", "proposition": "A later detail may merit its own explanation.",
            "kind": "explainer", "evidence_refs": [BASELINE], "contained_by": None, "assumes": [],
            "why_now": "It is visible but not ready.", "what_follows": "New evidence may make it useful.",
            "disposition": {"kind": "lead", "reason": "Wait for new evidence."}}
    lead_state = {"id": "later-detail", "proposition": lead["proposition"], "kind": "explainer",
                  "contained_by": None, "assumes": [], "why_not_now": "Wait for new evidence.",
                  "refs": [BASELINE]}
    if kind == "select":
        candidates, beats = [selected, folded], {"fixture": _beat()}
    else:
        lead["disposition"]["kind"] = "lead" if kind == "hold" else "dropped"
        candidates = [lead]
        beats = {"fixture": _beat([lead_state] if kind == "hold" and mode != "lead-missing" else [])}
    if mode == "lead-missing":
        kind, candidates, beats = "hold", [lead], {"fixture": _beat()}
    result = {"developments": [{"id": "observed", "statement": "A bounded baseline was retained.",
                                "new_to": ["gazette", "readers"], "evidence_refs": [BASELINE]}],
              "observation_limits": "Only the retained baseline was observed.", "candidates": candidates,
              "decision": {"kind": kind, "reason": f"The retained evidence supports {kind}.",
                           "revisit_condition": "New retained evidence."},
              "beats": beats}
    if kind == "select":
        result["decision"]["candidate_id"] = "bounded-story"
        result["story"] = {"story_id": STORY, "beat": "fixture", "framing": {
            "attraction": "A small retained baseline sharply limits what Gazette can claim.",
            "above_the_fold": "Readers encounter the bounded observation before its mechanics.",
            "limits": ["The observation does not establish new activity."],
            "evidence_refs": [BASELINE],
        }}
    return result


def _commission(record: dict, mode: str, _index: int) -> dict:
    kind = "hold" if mode in {"hold", "hold-without-beats"} else "commission"
    result = {"decision": {"kind": kind, "reason": f"The selected story supports {kind}.",
                           "revisit_condition": "New retained evidence."}}
    if kind == "commission":
        result["commission"] = {"question": "What does the retained baseline establish?",
            "reader_value": "An honest explanation of retained observation.",
            "source_boundary": [BASELINE], "return_condition": "Return a supported complete story.",
            "initial_evidence": [BASELINE], "constraints": ["No invented novelty."],
            "kind": "explainer", "intended_reader": READER, "narrowing": None}
    elif mode != "hold-without-beats":
        result["beats"] = {"fixture": _beat(note="Hold the selected story for later.")}
    return result


def _finding(identifier: str, claim: str, sources: list[str]) -> dict:
    return {"id": identifier, "claim": claim, "material": True, "kind": "observation",
            "source_refs": sources, "support": "The retained source records it.",
            "limits": "It does not establish new activity."}


def _investigate(record: dict, mode: str, index: int) -> dict:
    dossier = _json(record["dossier_ref"])
    admitted = set(dossier["additional_sources"])
    findings = list(dossier["source_findings"])
    sources = []
    if SOURCE not in admitted:
        sources.append(_source("source", b"public source\n"))
        findings.append(_finding("finding-1", "The retained baseline is a bounded observation.", [BASELINE, SOURCE]))
    else:
        # Each further investigation retains another capture and a finding from it.
        sources.append(_source(f"source-{index + 1}", f"public source, capture {index + 1}\n".encode()))
        findings.append(_finding(f"capture-{index + 1}", f"Capture {index + 1} confirms the bounded interval.",
                                 [f"stories/{STORY}/sources/source-{index + 1}.json"]))
    if mode == "unsupported" and not any(f["id"] == "finding-2" for f in findings):
        findings.append({"id": "finding-2", "claim": "Contributor activity doubled during the interval.",
                         "material": True, "kind": "interpretation", "source_refs": [BASELINE],
                         "support": "Inferred by the investigator; no retained count supports it.",
                         "limits": "No earlier contributor count was retained."})
    gaps = []
    if mode in {"unavailable", "gap"}:
        gaps.append({"id": "gap-1", "question": "How many contributors took part before the interval?",
                     "limitation": "No public record of earlier participation was retained or can be retrieved.",
                     "evidence_refs": [BASELINE], "essential": mode == "unavailable",
                     "status": "unavailable" if mode == "unavailable" else "open"})
    response = None
    if record.get("investigation_request_ref"):
        request = _json(record["investigation_request_ref"])
        response = {"request": _digest(record["investigation_request_ref"]), "items": [{
            "item_id": item["id"], "status": "unavailable" if gaps else "addressed",
            "finding_ids": [findings[-1]["id"]], "gap_ids": [gap["id"] for gap in gaps],
            "explanation": "The requested point was investigated from a fresh capture.",
            "evidence_refs": [BASELINE]} for item in request["items"]]}
    return {"findings": findings, "finding_changes": [], "contradictions": [], "gaps": gaps,
            "open_questions": [], "sources": sources, "experiments": [],
            "revisit_condition": "New retained evidence.", "request_response": response}


def _write(record: dict, mode: str, index: int) -> dict:
    dossier = _json(record["dossier_ref"])
    findings = [finding["id"] for finding in dossier["source_findings"]]
    if mode == "request":
        return {"kind": "investigation_request", "request": {
            "reason": f"Round {index + 1}: the interval needs one more independent capture.",
            "items": [{"id": f"item-{index + 1}", "missing": "An independent capture of the interval.",
                       "why_it_matters": "A reader must know the interval is not a single observation.",
                       "establish": "Whether a second capture confirms the interval.",
                       "evidence_refs": [BASELINE]}]}}
    if mode == "unresolved":
        return {"kind": "unresolved", "reason": "The essential contributor count is unavailable.",
                "gap_ids": ["gap-1"], "revisit_condition": "A public contributor count becomes available."}
    citation = SOURCE
    if mode == "new-descriptor":
        # A descriptor the writer placed on disk is not admitted by the dossier.
        body = b"writer-gathered source\n"
        digest = hashlib.sha256(body).hexdigest()
        (NEWSROOM / "evidence" / digest).write_bytes(body)
        citation = f"stories/{STORY}/sources/writer-found.json"
        (NEWSROOM / citation).write_text(json.dumps({
            "schema_version": 1, "id": "writer-found", "origin": os.environ["GAZETTE_FAKE_SOURCE_URL"],
            "public_url": os.environ["GAZETTE_FAKE_SOURCE_URL"], "captured_at": "2026-09-20T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": "published source", "revision": "abc123",
            "content_type": "text/plain", "evidence_ref": f"evidence/{digest}", "sha256": digest}))
    paragraphs = [{"text": "The retained baseline records an observation interval.", "citation_refs": [citation]}]
    claims = [{"id": "claim-1", "finding_ids": [findings[0]], "material": True}]
    if mode == "unsupported":
        paragraphs.append({"text": "Contributor activity doubled during the interval.", "citation_refs": [SOURCE]})
        claims.append({"id": "claim-2", "finding_ids": ["finding-2"], "material": True})
    if len(findings) > 1 and mode != "unsupported":
        claims.append({"id": "claim-2", "finding_ids": findings[1:], "material": True})
    result = {"kind": "narrowed_article" if mode == "narrowed" else "article", "article": {
        "title": "A bounded observation", "standfirst": "Gazette explains the retained baseline.",
        "paragraphs": paragraphs, "claims": claims,
        "uncertainty": "The account is limited to the retained interval.",
        "disclosures": "Gazette conducted this reporting; review is internal Gazette review.",
        "byline": "Gazette", "kind": "explainer", "intended_reader": READER,
        "establishes": ["The retained baseline records a bounded observation."]},
        "framing": {
            "attraction": "The retained interval establishes less than a reader might expect.",
            "above_the_fold": "The page opens with the boundary on what the observation shows.",
            "limits": ["The interval does not establish a trend."],
            "evidence_refs": [BASELINE],
        }}
    if mode == "narrowed":
        result["narrowing"] = {"scope": "The interval itself, not participation trends.",
                               "reason": "Participation before the interval cannot be established.",
                               "gap_ids": ["gap-1"]}
    if mode == "sources":
        result["sources"] = [_source("writer-source", b"writer-gathered source\n")]
    return result


def _challenge(record: dict, mode: str, _index: int, assignment: str, directory: Path, notes: dict) -> dict:
    findings = [{"id": "challenge-1", "affected_claim_ids": ["claim-1"], "article_ref": record["article_ref"],
                 "dossier_ref": record["dossier_ref"], "material": True, "evidence_refs": [BASELINE],
                 "finding": "The uncertainty must remain near the claim.",
                 "resolution_condition": "The exact article retains its uncertainty."}]
    article = _json(record["article_ref"])
    if any(claim["finding_ids"] == ["finding-2"] for claim in article.get("claims", [])):
        findings.append({"id": "challenge-2", "affected_claim_ids": ["claim-2"],
                         "article_ref": record["article_ref"], "dossier_ref": record["dossier_ref"],
                         "material": True, "evidence_refs": [BASELINE],
                         "finding": "No retained evidence supports a doubling of contributor activity.",
                         "resolution_condition": "Remove the claim or retain a supporting count."})
    result = {"findings": findings, "examination_limits": ["Only retained evidence was examined."]}
    if mode != "skip-assessment":
        assessment = directory / "assessment.json"
        assessment.write_text(json.dumps({
            "opening_understanding": "A bounded observation exists.",
            "whole_story_understanding": "The article explains a retained interval.",
            "unanswered_questions": "What later evidence would change the account?",
            "detail_and_context": "The detail is proportionate to the evidence."}), encoding="utf-8")
        saved = subprocess.run([sys.executable, "-m", "gazette.outcome", "reader-assessment",
                                "--assignment", assignment, "--assessment", str(assessment)],
                               env=os.environ | {"PYTHONPATH": ".gazette-runtime"}, text=True,
                               capture_output=True)
        notes["reader_assessment_exit"] = saved.returncode
        reference = json.loads(saved.stdout)["reader_assessment_ref"]
        notes["reader_assessment_saved_before_outcome"] = (NEWSROOM / reference).is_file()
        result["reader_assessment_ref"] = reference
    return result


def _edit(record: dict, mode: str, index: int) -> dict:
    dossier = _json(record["dossier_ref"])
    challenge = dossier.get("challenge") or {}
    findings = list(challenge.get("findings", []))
    findings += list((dossier.get("edit_notes") or {}).get("editor_findings") or [])
    working = record.get("article_ref")
    kind = "approve" if working else "decline"
    if mode in {"decline", "request"}:
        kind = {"decline": "decline", "request": "investigation_request"}[mode]
    if mode == "approve-unresolved":
        kind = "approve"

    article, removed = (_json(working) if working else None), set()
    if article is not None and any(item["id"] == "challenge-2" for item in findings):
        # The editor repairs the article: the unsupported claim and the sentence
        # carrying it leave the story, and the rest is finished and published.
        removed = {"claim-2"}
        article = dict(article)
        article["claims"] = [claim for claim in article["claims"] if claim["id"] not in removed]
        article["paragraphs"] = [item for item in article["paragraphs"] if "doubled" not in item["text"]]

    dispositions = []
    for finding in findings:
        if mode == "approve-unresolved" and finding["id"] == "challenge-2":
            status, reason = "unresolved", "The doubling claim still has no retained support."
        elif set(finding.get("affected_claim_ids") or []) & removed:
            status, reason = "removed", "The unsupported claim is no longer in the story."
        elif kind == "approve":
            status, reason = "not-material", "The article already states this beside its claim."
        else:
            status, reason = "unresolved", "The commission ends before this concern is settled."
        dispositions.append({"finding_id": finding["id"], "status": status,
                             "evidence_refs": [BASELINE], "reason": reason})

    body = {"decision": {"kind": kind, "reason": f"The editorial basis supports a {kind}.",
                         "revisit_condition": "New retained evidence."},
            "editor_findings": [], "dispositions": dispositions,
            "beats": {} if kind == "investigation_request"
                     else {"fixture": _beat(note="Revise the beat after editing.")}}
    if kind == "investigation_request":
        body["request"] = {
            "reason": f"Round {index + 1}: the finished article needs one more capture.",
            "items": [{"id": f"edit-item-{index + 1}", "missing": "An independent capture of the interval.",
                       "why_it_matters": "The finished account rests on one observation.",
                       "establish": "Whether a second capture confirms the interval.",
                       "evidence_refs": [BASELINE]}]}
    if kind == "approve":
        body["article"] = article
    return body


def _mode(stage: str, directory: Path) -> tuple[str, int]:
    runs = sorted(path.name for path in (NEWSROOM / "invocations").iterdir() if f"-{stage}-" in path.name)
    index = runs.index(directory.name)
    chosen = json.loads(os.environ.get("GAZETTE_FAKE_PLAN", "{}")).get(stage, "valid")
    if isinstance(chosen, list):
        chosen = chosen[min(index, len(chosen) - 1)]
    return chosen, index


def main() -> int:
    prompt = sys.stdin.read()
    record = read_record(NEWSROOM)
    invocation = record["invocation"]
    stage = invocation["stage"]
    directory = NEWSROOM / invocation["dir"]
    assignment = f"assignments/{invocation['revision']:08d}-{stage}.json"
    mode, index = _mode(stage, directory)
    notes = {"argv": sys.argv, "pid": os.getpid(), "pgid": os.getpgid(0), "stage": stage, "mode": mode,
             "prompt_bytes": len(prompt.encode("utf-8")),
             "record_sha256_at_start": _digest("record.json")["sha256"],
             "assignment_expected_record": _json(assignment)["expected_inputs"]["record"]}
    if mode == "reject-model":
        print(f"error: model {sys.argv[sys.argv.index('--model') + 1]} is not available", file=sys.stderr)
        (directory / "fake-agent.json").write_text(json.dumps(notes), encoding="utf-8")
        return 1
    if mode == "missing":
        (directory / "fake-agent.json").write_text(json.dumps(notes), encoding="utf-8")
        return 0
    if stage == "challenge":
        body = _challenge(record, mode, index, assignment, directory, notes)
    else:
        body = {"find": _find, "commission": _commission, "investigate": _investigate,
                "write": _write, "edit": _edit}[stage](
            record, mode, index)
    outcome = {"schema_version": 1, "expected_inputs": expected_inputs(NEWSROOM, record, stage),
               "evidence": [BASELINE], **body}
    if mode == "invalid":
        outcome["expected_inputs"]["record"]["sha256"] = "0" * 64
    (directory / "outcome.json").write_text(json.dumps(outcome), encoding="utf-8")
    if stage == "write" and "article" in outcome:
        kinds = {finding["id"]: finding["kind"] for finding in _json(record["dossier_ref"])["source_findings"]}
        # Render the draft and read the page, as the write practice requires.
        rendered = subprocess.run([sys.executable, "-m", "gazette.outcome", "render", "--assignment", assignment,
                                   "--outcome", str(directory / "outcome.json"),
                                   "--output", str(directory / "render")],
                                  env=os.environ | {"PYTHONPATH": ".gazette-runtime"}, capture_output=True,
                                  text=True)
        notes["render_exit"] = rendered.returncode
        notes["render_stderr"] = rendered.stderr
        render = json.loads(rendered.stdout)["render"] if rendered.returncode == 0 else {}
        outcome["reader_pass"] = {
            "render": render, "opening_understanding": "The opening names a bounded observation.",
            "whole_story_understanding": "The page explains a retained interval.",
            "unanswered_questions": "What later evidence would change the account?",
            "detail_and_context": "One claim sits beside each marker.",
            "public_paths": [{"claim": f"The rendered sentence carrying {claim['id']}.", "claim_ids": [claim["id"]],
                              "location": f"Paragraph {position + 1}, marker [1].",
                              "public_path": "[1] the retained public source"}
                             for position, claim in enumerate(outcome["article"]["claims"])
                             if claim["material"] and any(kinds.get(item) == "observation"
                                                          for item in claim["finding_ids"])]}
        if mode == "no-pass":
            del outcome["reader_pass"]
        (directory / "outcome.json").write_text(json.dumps(outcome), encoding="utf-8")
    if stage == "edit" and outcome["decision"]["kind"] == "approve":
        # Render the finished article and read that page, as the edit practice requires.
        rendered = subprocess.run([sys.executable, "-m", "gazette.outcome", "render", "--assignment", assignment,
                                   "--outcome", str(directory / "outcome.json"),
                                   "--output", str(directory / "render")],
                                  env=os.environ | {"PYTHONPATH": ".gazette-runtime"}, capture_output=True,
                                  text=True)
        notes["render_exit"] = rendered.returncode
        notes["render_stderr"] = rendered.stderr
        outcome["final_render"] = json.loads(rendered.stdout)["render"] if rendered.returncode == 0 else {}
        (directory / "outcome.json").write_text(json.dumps(outcome), encoding="utf-8")
    checked = subprocess.run([sys.executable, "-m", "gazette.outcome", "check", "--assignment", assignment,
                              "--outcome", str(directory / "outcome.json")],
                             env=os.environ | {"PYTHONPATH": ".gazette-runtime"}, capture_output=True, text=True)
    notes["check_exit"] = checked.returncode
    notes["check_stderr"] = checked.stderr
    catalog = os.environ.get("GAZETTE_FAKE_CATALOG_REWRITE")
    if catalog and mode == "rewrite-catalog":
        # Change the configured catalog while the coordinator's command is running.
        Path(catalog).write_text(Path(catalog).read_text().replace("fixture-sol", "fixture-sol-next"))
    (directory / "fake-agent.json").write_text(json.dumps(notes), encoding="utf-8")
    gate = os.environ.get("GAZETTE_FAKE_GATE")
    if mode in {"wait", "group"} and gate:
        if mode == "group":
            straggler = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(300)"])
            Path(gate, "straggler.pid").write_text(str(straggler.pid), encoding="utf-8")
        Path(gate, "outcome-written").write_text(str(os.getpid()), encoding="utf-8")
        while not Path(gate, "release").exists():
            time.sleep(0.02)
    print(json.dumps({"type": "fake.completed", "stage": stage}))
    return 3 if mode == "exit" else 0


if __name__ == "__main__":
    raise SystemExit(main())
