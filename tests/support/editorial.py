"""A current-contract newsroom and stage outcomes applied directly, without agents."""

from __future__ import annotations

import base64
import hashlib
import json
import tempfile
from pathlib import Path

READER = "Developer new to this project"
BASE_URL = "https://gazette.example.invalid"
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


class ContractNewsroom:
    """Mixin for unittest cases: an observed current-contract cycle and outcome builders."""

    def setUp(self):
        from gazette.coverage import write_coverage_index
        from gazette.records import create_newsroom, read_record, replace_record

        self.temp = tempfile.TemporaryDirectory()
        self.newsroom = Path(self.temp.name) / "newsroom"
        create_newsroom(self.newsroom)
        (self.newsroom / BASELINE).write_text(json.dumps(
            {"schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": []}), encoding="utf-8")
        record = read_record(self.newsroom)
        record.update({"active_cycle": "cycle-1", "stage": "observed", "baseline_ref": BASELINE,
                       "change_context_ref": BASELINE, "editorial_contract": 8})
        record["coverage_index_ref"] = write_coverage_index(self.newsroom, record)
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

    def apply(self, stage: str, outcome: dict, base_url: str = BASE_URL):
        from gazette.editorial import apply_stage_outcome

        return apply_stage_outcome(self.newsroom, self.record(), stage, outcome, base_url)

    def config(self, base_url: str = BASE_URL):
        from gazette.config import Config, PublicationConfig

        root = Path(self.temp.name)
        return Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=root,
                      public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                      publication=PublicationConfig(base_url, "fixture-target", root / "release", root / "publish"))

    # Finding and commissioning ---------------------------------------------

    def framing(self, **changes) -> dict:
        return {"attraction": "A familiar baseline records less than readers may assume.",
                "above_the_fold": "The observation is bounded before its mechanism is explained.",
                "limits": ["The retained interval does not establish adoption or growth."],
                "evidence_refs": [BASELINE]} | changes

    def beat_state(self, *, leads: list[dict] | None = None, revision_note: str = "Establish the beat.") -> dict:
        return {"scope": "WeForge and its Commons collaboration work.", "status": "active",
                "revision_note": revision_note,
                "orientation": [{"id": "weforge", "statement": "WeForge is the subject of this beat.",
                                 "refs": [BASELINE], "established_by": []}],
                "baselines": [], "trajectories": [],
                "threads": [{"id": "watch-work", "statement": "Watch the retained work for material change.",
                             "why_it_matters": "A change may create a later story.",
                             "condition": "Retained evidence shows a material change.",
                             "refs": [BASELINE], "stories": []}],
                "leads": list(leads or [])}

    def find_outcome(self, decision: str = "select") -> dict:
        if decision == "select":
            candidates = [
                {"id": "weforge-exists", "proposition": "WeForge is building a forge around Radicle for agentic work.",
                 "kind": "explainer", "evidence_refs": [BASELINE], "contained_by": None,
                 "assumes": [{"concept": "WeForge", "established_by": []}],
                 "why_now": "The first retained observation makes the project visible.",
                 "what_follows": "Readers can understand later Commons mechanisms.",
                 "disposition": {"kind": "selected", "reason": "It is the containing story."}},
                {"id": "gazette-launch", "proposition": "Gazette is part of the initial WeForge work.",
                 "kind": "news", "evidence_refs": [BASELINE], "contained_by": "weforge-exists",
                 "assumes": [{"concept": "WeForge", "established_by": []}],
                 "why_now": "Gazette appears in the retained baseline.",
                 "what_follows": "Its role can be disclosed in the containing story.",
                 "disposition": {"kind": "folded", "reason": "It belongs inside the selected account."}},
            ]
            beats = {"weforge": self.beat_state()}
        else:
            disposition = "lead" if decision == "hold" else "dropped"
            candidates = [{
                "id": "commons-protocol", "proposition": "Commons defines a collaboration protocol.",
                "kind": "explainer", "evidence_refs": [BASELINE], "contained_by": None,
                "assumes": [{"concept": "WeForge", "established_by": []}],
                "why_now": "The protocol is present in retained material.",
                "what_follows": "A later explanation may show how it works.",
                "disposition": {"kind": disposition, "reason": "More context is needed."},
            }]
            lead = {"id": "commons-protocol", "proposition": "Commons defines a collaboration protocol.",
                    "kind": "explainer", "contained_by": None,
                    "assumes": [{"concept": "WeForge", "established_by": []}],
                    "why_not_now": "More context is needed.", "refs": [BASELINE]}
            beats = {"weforge": self.beat_state(leads=[lead] if decision == "hold" else [])}
        result = {"schema_version": 1, "expected_inputs": self.expected("find"),
                  "developments": [{"id": "initial-observation", "statement": "The baseline records WeForge work.",
                                    "new_to": ["gazette", "readers"], "evidence_refs": [BASELINE]}],
                  "observation_limits": "Only the retained baseline was observed.",
                  "candidates": candidates,
                  "decision": {"kind": decision, "reason": "The candidates were compared at their useful scope.",
                               "revisit_condition": "New retained evidence changes the choice."},
                  "beats": beats, "evidence": [BASELINE]}
        if decision == "select":
            result["decision"]["candidate_id"] = "weforge-exists"
            result["story"] = {"story_id": STORY, "beat": "weforge", "framing": self.framing()}
        return result

    def commission_outcome(self, decision: str = "commission") -> dict:
        result = {"schema_version": 1, "expected_inputs": self.expected("commission"),
                  "decision": {"kind": decision, "reason": "The selected story has a reportable inquiry.",
                               "revisit_condition": "New retained evidence changes the reporting basis."},
                  "evidence": [BASELINE]}
        if decision == "commission":
            result["commission"] = {
                "question": "What is WeForge building around Radicle?",
                "reader_value": "A developer receives a sourced explanation.",
                "source_boundary": [BASELINE], "return_condition": "Return a supported complete story.",
                "initial_evidence": [BASELINE], "constraints": ["No claim of adoption from one observation."],
                "kind": "explainer", "intended_reader": READER, "narrowing": None}
        else:
            result["beats"] = {"weforge": self.beat_state(
                leads=[{"id": "weforge-exists", "proposition": "WeForge is building a forge around Radicle.",
                        "kind": "explainer", "contained_by": None,
                        "assumes": [{"concept": "WeForge", "established_by": []}],
                        "why_not_now": "The current material cannot support the commission.",
                        "refs": [BASELINE]}], revision_note="Hold the selected story as a lead.")}
        return result

    def to_investigating(self):
        self.apply("find", self.find_outcome())
        return self.apply("commission", self.commission_outcome())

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
                "byline": "Gazette", "kind": "explainer", "intended_reader": READER,
                "establishes": ["Gazette retained a bounded observation of WeForge."]} | changes

    def reader_pass(self, outcome: dict, base_url: str = BASE_URL) -> dict:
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
            result["framing"] = self.framing(
                attraction="The bounded interval is the useful finding, not evidence of a trend.",
                above_the_fold="Readers first encounter what the observation can and cannot establish.")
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
        self.to_investigating()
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

    def working_article(self, **changes) -> dict:
        """The saved working article as an editing return may hand it back."""
        return json.loads((self.newsroom / self.record()["article_ref"]).read_text()) | changes

    def final_render(self, outcome: dict, base_url: str = BASE_URL) -> dict:
        """The binding the edit render_command prints for the article this outcome returns."""
        from gazette.editorial import EditorialValidationError, render_candidate
        from gazette.render import digests

        try:
            files = digests(render_candidate(self.newsroom, self.record(), outcome, base_url))
        except EditorialValidationError:
            files = {}
        return {"base_url": base_url, "files": files}

    def disposition(self, finding_id: str = "challenge-1", status: str = "not-material", **changes) -> dict:
        return {"finding_id": finding_id, "status": status, "evidence_refs": [BASELINE],
                "reason": "The article already states that uncertainty beside its claim, so no reader "
                          "is misled."} | changes

    def editor_finding(self, identifier: str = "editor-1", **changes) -> dict:
        return {"id": identifier, "affected_claim_ids": ["claim-1"], "material": True,
                "finding": "The opening buries the bounded scope of the observation.",
                "evidence_refs": [BASELINE]} | changes

    def edit_request(self) -> dict:
        return {"reason": "The narrowing needs an independent capture before it can be published.",
                "items": [{"id": "item-1", "missing": "An independent capture of the interval.",
                           "why_it_matters": "The article's central claim rests on one observation.",
                           "establish": "Whether a second capture confirms the interval.",
                           "evidence_refs": [BASELINE]}]}

    def edit(self, *, decision: str = "approve", article: dict | None = None,
             dispositions: list[dict] | None = None, editor_findings: list[dict] | None = None,
             beats: dict | None = None, request: dict | None = None, assets: list[dict] | None = None,
             base_url: str = BASE_URL, **changes) -> dict:
        """One editing return: approve the finished article, request reporting, or decline."""
        findings = [] if editor_findings is None else editor_findings
        outcome = {"schema_version": 1, "expected_inputs": self.expected("edit"),
                   "decision": {"kind": decision,
                                "reason": "The article is useful and supported at its stated scope.",
                                "revisit_condition": "New evidence changes the account."},
                   "editor_findings": findings,
                   "dispositions": dispositions if dispositions is not None else [
                       self.disposition(), *(self.disposition(item["id"]) for item in findings)],
                   "beats": ({} if decision == "investigation_request" else
                             {"weforge": self.beat_state(revision_note="Revise the beat after editing.")}),
                   "evidence": [BASELINE]}
        if beats is not None:
            outcome["beats"] = beats
        if decision == "investigation_request":
            outcome["request"] = request if request is not None else self.edit_request()
        if article is not None or decision == "approve":
            outcome["article"] = article if article is not None else self.working_article()
        if assets is not None:
            outcome["assets"] = assets
        outcome |= changes
        if decision == "approve" and "final_render" not in changes:
            outcome["final_render"] = self.final_render(outcome, base_url)
        return outcome

    def to_disposing(self, writing: dict | None = None):
        preview = self.to_challenge(writing)
        self.apply("challenge", self.challenge())
        return preview
