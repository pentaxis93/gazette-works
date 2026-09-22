"""A current-contract newsroom and stage outcomes applied directly, without agents."""

from __future__ import annotations

import base64
import hashlib
import json
import tempfile
from pathlib import Path

READER = "Developer new to this project"
BASELINE = "baselines/baseline.json"
STORY = "commons-explained"
SOURCE = f"stories/{STORY}/sources/source-note.json"
SOURCE_BYTES = b"retained source bytes"


def digest_ref(newsroom: Path, reference: str) -> dict:
    return {"ref": reference, "sha256": hashlib.sha256((newsroom / reference).read_bytes()).hexdigest()}


def source(source_id: str = "source-note", body: bytes = SOURCE_BYTES) -> dict:
    return {"id": source_id, "origin": f"https://example.invalid/{source_id}",
            "public_url": f"https://example.invalid/{source_id}", "captured_at": "2026-09-20T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": "published note", "revision": "abc123",
            "content_type": "text/plain", "body_base64": base64.b64encode(body).decode("ascii")}


class ContractFourNewsroom:
    """Mixin for unittest cases: an observed current-contract cycle and outcome builders."""

    def setUp(self):
        from gazette.records import create_newsroom, read_record, replace_record

        self.temp = tempfile.TemporaryDirectory()
        self.newsroom = Path(self.temp.name) / "newsroom"
        create_newsroom(self.newsroom)
        (self.newsroom / BASELINE).write_text(json.dumps(
            {"schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": []}), encoding="utf-8")
        record = read_record(self.newsroom)
        record.update({"active_cycle": "cycle-1", "stage": "observed", "baseline_ref": BASELINE,
                       "selection_context_ref": BASELINE, "editorial_contract": 5})
        replace_record(self.newsroom, record, record["revision"])

    def tearDown(self):
        self.temp.cleanup()

    def record(self):
        from gazette.records import read_record

        return read_record(self.newsroom)

    def dossier(self) -> dict:
        return json.loads((self.newsroom / self.record()["dossier_ref"]).read_text())

    def expected(self, stage: str):
        from gazette.editorial import expected_inputs

        return expected_inputs(self.newsroom, self.record(), stage)

    def apply(self, stage: str, outcome: dict):
        from gazette.editorial import apply_stage_outcome

        return apply_stage_outcome(self.newsroom, self.record(), stage, outcome)

    def config(self, base_url: str = "https://gazette.example.invalid"):
        from gazette.config import Config, PublicationConfig

        root = Path(self.temp.name)
        return Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=root,
                      public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                      publication=PublicationConfig(base_url, "fixture-target", root / "release", root / "publish"))

    # Selection --------------------------------------------------------------

    def coverage(self) -> dict:
        return {"observation_context": digest_ref(self.newsroom, BASELINE), "developments": [],
                "published_coverage": [],
                "missing_context": [{"assessment": "No delivered explanation of this subject.",
                                     "evidence_refs": [BASELINE]}],
                "saved_leads": "Retain the prior narrow lead, but assess the territory afresh."}

    def selection(self, *, decision: str = "commission") -> dict:
        coverage = self.coverage()
        result = {
            "schema_version": 1, "expected_inputs": self.expected("select"),
            "brief": {"questions": [{
                "id": "commons-explanation",
                "question": "What can a developer learn from the retained Commons material?",
                "why_it_matters": "It may explain a concrete collaboration practice.",
                "evidence": [BASELINE], "hypotheses": ["A bounded explanation may be useful."],
                "revisit_condition": "New retained Commons evidence changes the answer."}],
                "coverage_context": coverage},
            "decision": {"kind": decision, "reason": "The retained baseline supports this bounded inquiry.",
                         "revisit_condition": "New retained evidence or an editorial review."},
            "evidence": [BASELINE],
        }
        if decision == "commission":
            result["dossier"] = {"story_id": STORY, "commission": {
                "question": "What can a developer learn from the retained Commons material?",
                "reader_value": "A developer receives a sourced explanation.",
                "source_boundary": [BASELINE], "return_condition": "Return a supported complete story.",
                "initial_evidence": [BASELINE], "constraints": ["No claim of new activity from historical material."],
                "coverage_context": coverage, "kind": "explainer", "intended_reader": READER,
                "selection_rationale": {"why_now": "Unexplained context matters to interpreting the observed work.",
                                        "why_this_scope": "Explain the reader's decision before technical mechanisms.",
                                        "evidence_refs": [BASELINE]}},
                "source_findings": [], "challenge": None, "dispositions": []}
        return result

    # Investigation ----------------------------------------------------------

    def finding(self, identifier: str = "finding-1", sources: list[str] | None = None, **changes) -> dict:
        return {"id": identifier, "claim": "The retained baseline is a bounded observation, not a claim of new activity.",
                "material": True, "kind": "observation",
                "source_refs": [BASELINE, SOURCE] if sources is None else sources,
                "support": "The baseline records the collection and its limits.",
                "limits": "It covers only the saved collection interval."} | changes

    def investigation(self, **changes) -> dict:
        admitted = SOURCE in self.dossier()["additional_sources"]
        current = self.dossier()["source_findings"]
        result = {
            "schema_version": 1, "expected_inputs": self.expected("investigate"),
            "findings": current or [self.finding()], "finding_changes": [], "contradictions": [], "gaps": [],
            "open_questions": [], "sources": [] if admitted else [source()], "experiments": [],
            "evidence": [BASELINE], "revisit_condition": "New retained evidence materially changes the explanation.",
            "request_response": self.response() if self.record().get("investigation_request_ref") else None,
        }
        return result | changes

    def gap(self, identifier: str = "gap-1", *, essential: bool = True, status: str = "unavailable") -> dict:
        return {"id": identifier, "question": "How many contributors took part before the interval?",
                "limitation": "No public record of earlier participation exists in retained or public sources.",
                "evidence_refs": [BASELINE], "essential": essential, "status": status}

    def response(self, status: str = "addressed", finding_ids=("finding-1",), gap_ids=()) -> dict:
        record = self.record()
        request = json.loads((self.newsroom / record["investigation_request_ref"]).read_text())
        return {"request": digest_ref(self.newsroom, record["investigation_request_ref"]),
                "items": [{"item_id": item["id"], "status": status, "finding_ids": list(finding_ids),
                           "gap_ids": list(gap_ids), "explanation": "Investigated from retained captures.",
                           "evidence_refs": [BASELINE]} for item in request["items"]]}

    # Writing ----------------------------------------------------------------

    def article(self, **changes) -> dict:
        return {"title": "A bounded Commons observation",
                "standfirst": "Gazette explains what its retained baseline can and cannot show.",
                "paragraphs": [{"text": "Gazette's retained baseline records an observation interval rather than a new event.",
                                "citation_refs": [SOURCE]}],
                "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
                "uncertainty": "The account is limited to the retained collection interval.",
                "disclosures": "Gazette conducted this reporting and any later review is internal Gazette review.",
                "byline": "Gazette", "kind": "explainer", "intended_reader": READER} | changes

    def reader_pass(self, outcome: dict, base_url: str = "https://gazette.example.invalid") -> dict:
        """The writer's reading of the page its outcome renders to; a placeholder if it cannot render."""
        from gazette.editorial import EditorialValidationError, render_candidate
        from gazette.render import digests

        try:
            files = digests(render_candidate(self.newsroom, self.record(), outcome, base_url))
        except EditorialValidationError:
            files = {}
        return {"render": {"base_url": base_url, "files": files},
                "opening_understanding": "The opening names a bounded observation.",
                "whole_story_understanding": "The page explains a retained interval and its limits.",
                "unanswered_questions": "What later evidence would change the account?",
                "detail_and_context": "Each paragraph carries one claim beside its marker.",
                "public_paths": [{"claim": "The baseline records an observation interval.", "claim_ids": ["claim-1"],
                                  "location": "First paragraph, marker [1].",
                                  "public_path": "[1] https://example.invalid/source-note"}]}

    def writing(self, kind: str = "article", **changes) -> dict:
        result = {"schema_version": 1, "expected_inputs": self.expected("write"), "kind": kind,
                  "evidence": [BASELINE]}
        if kind in {"article", "narrowed_article"}:
            result["article"] = self.article()
        if kind == "narrowed_article":
            result["narrowing"] = {"scope": "The interval itself, not participation trends.",
                                   "reason": "Earlier participation cannot be established.", "gap_ids": ["gap-1"]}
        if kind == "investigation_request":
            result["request"] = {"reason": "The account needs an independent capture of the interval.",
                                 "items": [{"id": "item-1", "missing": "An independent capture of the interval.",
                                            "why_it_matters": "One observation cannot show a pattern.",
                                            "establish": "Whether a second capture confirms the interval.",
                                            "evidence_refs": [BASELINE]}]}
        if kind == "unresolved":
            result.update(reason="The essential participation count is unavailable.", gap_ids=["gap-1"],
                          revisit_condition="A public participation count becomes available.")
        result |= changes
        if kind in {"article", "narrowed_article"} and "reader_pass" not in changes:
            result["reader_pass"] = self.reader_pass(result)
        return result

    def to_writing(self, **investigation):
        self.apply("select", self.selection())
        return self.apply("investigate", self.investigation(**investigation))

    # Challenge and edit -----------------------------------------------------

    def to_challenge(self, writing: dict | None = None):
        from gazette.publish import prepare_preview

        if self.record()["stage"] in {"observed", "investigating"}:
            self.to_writing()
        self.apply("write", writing or self.writing())
        return prepare_preview(self.config())

    def assess(self) -> str:
        from gazette.editorial import save_reader_assessment

        return save_reader_assessment(self.newsroom, self.record(), {
            "opening_understanding": "A bounded observation exists.",
            "whole_story_understanding": "The article explains a retained interval.",
            "unanswered_questions": "What later evidence would change the account?",
            "detail_and_context": "The detail is proportionate to the evidence."})

    def challenge(self, *, assessed: bool = True) -> dict:
        """A challenge outcome; ``assessed`` first saves the reader assessment through the helper."""
        record = self.record()
        outcome = {"schema_version": 1, "expected_inputs": self.expected("challenge"),
                "findings": [{"id": "challenge-1", "affected_claim_ids": ["claim-1"],
                              "article_ref": record["article_ref"], "dossier_ref": record["dossier_ref"],
                              "material": True, "evidence_refs": [BASELINE],
                              "finding": "The stated uncertainty must remain close to the claim.",
                              "resolution_condition": "The existing article must retain its explicit uncertainty."}],
                "examination_limits": ["Only retained baseline evidence was available."],
                "evidence": [BASELINE]}
        if assessed:
            outcome["reader_assessment_ref"] = self.assess()
        return outcome

    def edit(self, *, decision: str = "approve", article_ref: str | None = None,
             dispositions: list[dict] | None = None) -> dict:
        outcome = {"schema_version": 1, "expected_inputs": self.expected("edit"),
                   "decision": {"kind": decision,
                                "reason": "The exact challenged article remains useful at its supported scope.",
                                "revisit_condition": "New evidence or a needed substantive revision."},
                   "dispositions": dispositions if dispositions is not None else [{
                       "finding_id": "challenge-1", "status": "resolved", "evidence_refs": [BASELINE],
                       "reason": "The exact article already states that uncertainty beside its claim."}],
                   "brief": {"questions": []}, "evidence": [BASELINE]}
        if decision == "approve" or article_ref is not None:
            outcome["decision"]["article_ref"] = article_ref if article_ref is not None else self.record()["article_ref"]
        return outcome

    def to_disposing(self, writing: dict | None = None):
        preview = self.to_challenge(writing)
        self.apply("challenge", self.challenge())
        return preview
