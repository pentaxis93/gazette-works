#!/usr/bin/env python3
"""Deterministic stand-in for a Codex or Claude editorial agent.

Installed as ``codex`` or ``claude`` on a test PATH.  It runs in the newsroom
with its prompt on stdin, like a real stage agent, and uses only the newsroom's
``.gazette-runtime`` copy of Gazette.  ``GAZETTE_FAKE_PLAN`` (JSON) chooses a
behaviour per stage; the default returns a valid outcome for a complete story.
"""

from __future__ import annotations

import base64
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


def _digest(reference: str) -> dict:
    import hashlib
    return {"ref": reference, "sha256": hashlib.sha256((NEWSROOM / reference).read_bytes()).hexdigest()}


def _select(record: dict, mode: str) -> dict:
    coverage = {"observation_context": _digest(record["selection_context_ref"]), "developments": [],
                "published_coverage": [],
                "missing_context": [{"assessment": "No delivered explanation of this subject.",
                                     "evidence_refs": [BASELINE]}],
                "saved_leads": "Assess the territory afresh."}
    kind = {"hold": "hold", "decline": "decline"}.get(mode, "commission")
    result = {
        "brief": {"questions": [{
            "id": "bounded-question", "question": "What does the retained baseline establish?",
            "why_it_matters": "It gives readers an honest scope.", "evidence": [BASELINE],
            "hypotheses": ["A bounded explanation is useful."],
            "revisit_condition": "New retained evidence changes the answer."}],
            "coverage_context": coverage},
        "decision": {"kind": kind, "reason": f"The retained evidence supports a {kind}.",
                     "revisit_condition": "New retained evidence."},
    }
    if kind == "commission":
        result["dossier"] = {"story_id": "bounded-story", "commission": {
            "question": "What does the retained baseline establish?",
            "reader_value": "An honest explanation of retained observation.",
            "source_boundary": [BASELINE], "return_condition": "Return supported findings or no draft.",
            "initial_evidence": [BASELINE], "constraints": ["No invented novelty."],
            "coverage_context": coverage, "kind": "explainer", "intended_reader": READER,
            "selection_rationale": {"why_now": "Unexplained context matters.",
                                    "why_this_scope": "Explain the reader's decision first.",
                                    "evidence_refs": [BASELINE]}},
            "source_findings": [], "challenge": None, "dispositions": []}
    return result


def _report(record: dict, mode: str) -> dict:
    source = "stories/bounded-story/sources/source.json"
    findings = [{"id": "finding-1", "claim": "The retained baseline is a bounded observation.",
                 "material": True, "kind": "observation", "source_refs": [BASELINE],
                 "support": "The saved baseline records its collection scope.",
                 "limits": "It does not establish new activity."}]
    paragraphs = [{"text": "The retained baseline records an observation interval.", "citation_refs": [source]}]
    claims = [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}]
    if mode == "unsupported":
        # A material claim the retained evidence does not support.
        findings.append({"id": "finding-2", "claim": "Contributor activity doubled during the interval.",
                         "material": True, "kind": "interpretation", "source_refs": [BASELINE],
                         "support": "Inferred by the reporter; no retained count supports it.",
                         "limits": "No earlier contributor count was retained."})
        paragraphs.append({"text": "Contributor activity doubled during the interval.", "citation_refs": [source]})
        claims.append({"id": "claim-2", "finding_ids": ["finding-2"], "material": True})
    return {
        "findings": findings, "gaps": [], "revisit_condition": "New retained evidence.",
        "sources": [{"id": "source", "origin": os.environ["GAZETTE_FAKE_SOURCE_URL"],
                     "public_url": os.environ["GAZETTE_FAKE_SOURCE_URL"],
                     "captured_at": "2026-09-20T00:00:00+00:00", "retrieval_outcome": "retrieved",
                     "source_object": "published source", "revision": "abc123", "content_type": "text/plain",
                     "body_base64": base64.b64encode(b"public source\n").decode("ascii")}],
        "article": {"title": "A bounded observation", "standfirst": "Gazette explains the retained baseline.",
                    "paragraphs": paragraphs, "claims": claims,
                    "uncertainty": "The account is limited to the retained interval.",
                    "disclosures": "Gazette conducted this reporting; review is internal Gazette review.",
                    "byline": "Gazette", "kind": "explainer", "intended_reader": READER},
    }


def _challenge(record: dict, mode: str, assignment: str, directory: Path, notes: dict) -> dict:
    findings = [{"id": "challenge-1", "affected_claim_ids": ["claim-1"], "article_ref": record["article_ref"],
                 "dossier_ref": record["dossier_ref"], "material": True, "evidence_refs": [BASELINE],
                 "finding": "The uncertainty must remain near the claim.",
                 "resolution_condition": "The exact article retains its uncertainty."}]
    article = json.loads((NEWSROOM / record["article_ref"]).read_text(encoding="utf-8"))
    if any(claim["id"] == "claim-2" for claim in article.get("claims", [])):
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


def _edit(record: dict, mode: str) -> dict:
    dossier = json.loads((NEWSROOM / record["dossier_ref"]).read_text(encoding="utf-8"))
    material = [f["id"] for f in (dossier.get("challenge") or {}).get("findings", []) if f["material"]]
    unsupported = "challenge-2" in material
    kind = {"hold": "hold", "decline": "decline"}.get(mode, "hold" if unsupported else "approve")
    if mode == "approve-unresolved":
        kind = "approve"
    dispositions = [{"finding_id": finding, "status": "unresolved" if finding == "challenge-2" else "resolved",
                     "evidence_refs": [BASELINE],
                     "reason": ("The doubling claim has no retained support." if finding == "challenge-2"
                                else "The exact article states its uncertainty.")} for finding in material]
    decision = {"kind": kind, "reason": f"The exact challenged article supports a {kind}.",
                "revisit_condition": "New retained evidence."}
    if kind == "approve":
        decision["article_ref"] = record["article_ref"]
    return {"brief": {"questions": []}, "decision": decision, "dispositions": dispositions}


def main() -> int:
    prompt = sys.stdin.read()
    record = read_record(NEWSROOM)
    invocation = record["invocation"]
    stage = invocation["stage"]
    directory = NEWSROOM / invocation["dir"]
    assignment = f"assignments/{invocation['revision']:08d}-{stage}.json"
    mode = json.loads(os.environ.get("GAZETTE_FAKE_PLAN", "{}")).get(stage, "valid")
    notes = {"argv": sys.argv, "pid": os.getpid(), "pgid": os.getpgid(0), "stage": stage, "mode": mode,
             "prompt_bytes": len(prompt.encode("utf-8")),
             "record_sha256_at_start": _digest("record.json")["sha256"],
             "assignment_expected_record": json.loads((NEWSROOM / assignment).read_text())["expected_inputs"]["record"]}
    if mode == "missing":
        (directory / "fake-agent.json").write_text(json.dumps(notes), encoding="utf-8")
        return 0
    builders = {"select": _select, "report": _report, "edit": _edit}
    body = (_challenge(record, mode, assignment, directory, notes) if stage == "challenge"
            else builders[stage](record, mode))
    outcome = {"schema_version": 1, "expected_inputs": expected_inputs(NEWSROOM, record, stage),
               "evidence": [BASELINE], **body}
    if mode == "invalid":
        outcome["expected_inputs"]["record"]["sha256"] = "0" * 64
    (directory / "outcome.json").write_text(json.dumps(outcome), encoding="utf-8")
    checked = subprocess.run([sys.executable, "-m", "gazette.outcome", "check", "--assignment", assignment,
                              "--outcome", str(directory / "outcome.json")],
                             env=os.environ | {"PYTHONPATH": ".gazette-runtime"}, capture_output=True)
    notes["check_exit"] = checked.returncode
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
