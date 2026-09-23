"""Editorial contract 4: separate investigation and writing, and the loop between them."""

from __future__ import annotations

import base64
import hashlib
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

from gazette.editorial import EditorialValidationError
from tests.support.editorial import BASELINE, SOURCE, STORY, ContractNewsroom, digest_ref, source
from tests.test_agent_boundary import AgentNewsroom, _fingerprint
from tests.test_gaz3_preview import _png

SECOND = f"stories/{STORY}/sources/second-capture.json"


class InvestigationWritingContracts(ContractNewsroom, unittest.TestCase):
    """Direct application of current-contract returns, without agents."""

    def request(self):
        self.apply("write", self.writing("investigation_request"))
        return self.record()

    def second_capture(self, **changes) -> dict:
        findings = [self.finding(), self.finding("finding-2", sources=[SECOND], claim="A second capture confirms it.")]
        return self.investigation(sources=[source("second-capture", b"second capture bytes")], findings=findings,
                                  request_response=self.response(finding_ids=["finding-2"])) | changes

    def chain(self) -> list[dict]:
        """Every dossier revision of the story, newest first."""
        revisions, reference = [], self.record()["dossier_ref"]
        while reference:
            revision = json.loads((self.newsroom / reference).read_text())
            revisions.append(revision)
            reference = revision["predecessor"]
        return revisions

    # The loop ----------------------------------------------------------------

    def test_writer_request_is_retained_and_answered_by_further_investigation(self):
        self.to_writing()
        base = self.record()["dossier_ref"]
        record = self.request()
        self.assertEqual(record["stage"], "investigating")
        request_ref = record["investigation_request_ref"]
        request = json.loads((self.newsroom / request_ref).read_text())
        self.assertEqual(request_ref, f"stories/{STORY}/investigation-requests/"
                         f"{hashlib.sha256((self.newsroom / request_ref).read_bytes()).hexdigest()}.json")
        self.assertEqual(request["base_dossier"], digest_ref(self.newsroom, base))
        self.assertEqual((request["origin_stage"], request["return_ref"]), ("write", record["return_ref"]))
        self.assertEqual(request["items"][0]["id"], "item-1")
        carrying = self.dossier()
        self.assertEqual(carrying["predecessor"], base)
        self.assertEqual(carrying["investigation_request"], digest_ref(self.newsroom, request_ref))
        self.assertEqual(carrying["writing_result"]["kind"], "investigation_request")
        self.assertIn("investigation_request", self.expected("investigate"))
        self.assertEqual(self.expected("investigate")["commission"], digest_ref(self.newsroom, record["commission_ref"]))

        record = self.apply("investigate", self.second_capture())
        self.assertEqual(record["stage"], "writing")
        self.assertIsNone(record["investigation_request_ref"])
        answered = self.dossier()
        self.assertEqual(answered["investigation_response"]["request"], digest_ref(self.newsroom, request_ref))
        self.assertEqual(answered["investigation_response"]["return_ref"], record["return_ref"])
        self.assertEqual(answered["investigation_response"]["items"][0]["finding_ids"], ["finding-2"])
        self.assertEqual(answered["additional_sources"], [SOURCE, SECOND])
        self.assertLessEqual({SOURCE, SECOND}, {entry["ref"] for entry in answered["retained_evidence"]})
        self.assertIsNone(answered["writing_result"])
        # The commission, the request and every earlier revision remain in the chain.
        chain = self.chain()
        self.assertEqual([revision["revision"] for revision in chain], [5, 4, 3, 2, 1])
        self.assertIsNone(chain[-1]["commission"])
        self.assertTrue(all(revision["commission"] == chain[0]["commission"] for revision in chain[:-1]))
        self.assertEqual(chain[1]["investigation_request"]["ref"], request_ref)

        article = self.article(paragraphs=[{"text": "Two captures record the same interval.",
                                            "citation_refs": [SOURCE, SECOND]}],
                               claims=[{"id": "claim-1", "finding_ids": ["finding-1", "finding-2"], "material": True}])
        record = self.apply("write", self.writing(article=article))
        self.assertEqual(record["stage"], "challenging")

    def test_repeated_investigation_rounds_have_no_counter_or_cap(self):
        self.to_writing()
        for round_ in range(1, 7):
            self.request()
            current = [self.finding()] + [self.finding(f"round-{n}", sources=[BASELINE]) for n in range(1, round_ + 1)]
            record = self.apply("investigate", self.investigation(
                findings=current, request_response=self.response(finding_ids=[f"round-{round_}"])))
            self.assertEqual(record["stage"], "writing")
        self.assertEqual(self.dossier()["revision"], 15)
        self.assertEqual(self.apply("write", self.writing())["stage"], "challenging")
        self.assertFalse({key for key in self.record() if "count" in key or "allowance" in key})

    def test_partial_and_unavailable_responses_must_name_their_gaps(self):
        self.to_writing()
        self.request()
        for status in ("partial", "unavailable"):
            with self.subTest(status=status):
                with self.assertRaisesRegex(EditorialValidationError, "must name the gaps"):
                    self.apply("investigate", self.investigation(request_response=self.response(status)))
                with self.assertRaisesRegex(EditorialValidationError, "unknown ID"):
                    self.apply("investigate", self.investigation(
                        request_response=self.response(status, gap_ids=["gap-1"])))
        gap = self.gap(essential=True, status="unavailable")
        record = self.apply("investigate", self.investigation(
            gaps=[gap], request_response=self.response("unavailable", finding_ids=(), gap_ids=["gap-1"])))
        self.assertEqual(record["stage"], "writing")
        self.assertEqual(self.dossier()["investigation_response"]["items"][0]["status"], "unavailable")

    def test_request_responses_answer_exactly_the_current_request(self):
        self.to_investigating()
        unrequested = {"request": {"ref": BASELINE, "sha256": "0" * 64}, "items": []}
        with self.assertRaisesRegex(EditorialValidationError, "must be null"):
            self.apply("investigate", self.investigation(request_response=unrequested))
        self.apply("investigate", self.investigation())
        with self.assertRaisesRegex(EditorialValidationError, "request.items must not be empty"):
            self.apply("write", self.writing("investigation_request", request={"reason": "x", "items": []}))
        self.request()
        old_pair = digest_ref(self.newsroom, self.record()["investigation_request_ref"])
        response = self.response()
        cases = {
            "was not requested": response | {"items": response["items"] + [dict(response["items"][0], item_id="item-9")]},
            "duplicate IDs": response | {"items": response["items"] * 2},
            "omits requested item": response | {"items": []},
            "current investigation request": response | {"request": dict(old_pair, sha256="0" * 64)},
        }
        for message, supplied in cases.items():
            with self.subTest(case=message), self.assertRaisesRegex(EditorialValidationError, message):
                self.apply("investigate", self.investigation(request_response=supplied))
        with self.assertRaisesRegex(EditorialValidationError, "request_response"):
            self.apply("investigate", self.investigation(request_response=None))
        self.apply("investigate", self.investigation())
        # A second request is a new artifact; the answered request's digest no longer applies.
        self.apply("write", self.writing("investigation_request", request={
            "reason": "Another point is missing.", "items": [{"id": "item-1", "missing": "Another capture.",
                                                             "why_it_matters": "It tests the interval.",
                                                             "establish": "A third capture.", "evidence_refs": []}]}))
        self.assertNotEqual(self.record()["investigation_request_ref"], old_pair["ref"])
        stale = self.investigation(request_response=self.response() | {"request": old_pair})
        with self.assertRaisesRegex(EditorialValidationError, "current investigation request"):
            self.apply("investigate", stale)

    def test_findings_are_corrected_or_withdrawn_with_reasons_and_evidence_stays_retained(self):
        self.to_investigating()
        self.apply("investigate", self.investigation(findings=[
            self.finding(), self.finding("finding-old", sources=[SOURCE], claim="An early, weaker reading.")]))
        self.request()
        corrected = self.finding(limits="It covers only the saved interval and one public capture.")
        base = dict(findings=[corrected], request_response=self.response())
        with self.assertRaisesRegex(EditorialValidationError, "without a finding_changes entry: finding-1, finding-old"):
            self.apply("investigate", self.investigation(**base))
        change = {"prior_id": "finding-1", "replacement_ids": ["finding-1"],
                  "reason": "A later capture narrows its limits.", "evidence_refs": [BASELINE]}
        withdrawal = {"prior_id": "finding-old", "replacement_ids": [],
                      "reason": "The later capture contradicts it.", "evidence_refs": [SOURCE]}
        for message, findings, changes in (
                ("finding-1, which is unchanged", [self.finding()], [change, withdrawal]),
                ("not a finding of the assigned dossier", [corrected], [dict(change, prior_id="finding-9"), withdrawal]),
                ("unknown ID", [corrected], [dict(change, replacement_ids=["finding-9"]), withdrawal])):
            with self.subTest(case=message), self.assertRaisesRegex(EditorialValidationError, message):
                self.apply("investigate", self.investigation(**(base | {"findings": findings, "finding_changes": changes})))
        self.apply("investigate", self.investigation(**base, finding_changes=[change, withdrawal]))
        dossier = self.dossier()
        self.assertEqual([finding["id"] for finding in dossier["source_findings"]], ["finding-1"])
        self.assertEqual(dossier["finding_changes"][1]["prior_id"], "finding-old")
        self.assertIn(SOURCE, {entry["ref"] for entry in dossier["retained_evidence"]})
        superseded = self.chain()[2]
        self.assertIn("finding-old", {finding["id"] for finding in superseded["source_findings"]})
        withdrawn = self.writing(article=self.article(claims=[{"id": "claim-1", "finding_ids": ["finding-old"],
                                                               "material": True}]))
        with self.assertRaisesRegex(EditorialValidationError, "unknown finding IDs: finding-old"):
            self.apply("write", withdrawn)

    # Narrowing and unavailable evidence --------------------------------------

    def test_supported_narrowing_is_explicit_and_goes_to_challenge(self):
        self.to_writing(gaps=[self.gap(essential=False, status="open")])
        for gap_ids, message in (([], "at least one dossier gap"), (["gap-9"], "unknown ID")):
            narrowed = self.writing("narrowed_article")
            narrowed["narrowing"]["gap_ids"] = gap_ids
            with self.subTest(gaps=gap_ids), self.assertRaisesRegex(EditorialValidationError, message):
                self.apply("write", narrowed)
        record = self.apply("write", self.writing("narrowed_article"))
        self.assertEqual(record["stage"], "challenging")
        result = self.dossier()["writing_result"]
        self.assertEqual(result["kind"], "narrowed_article")
        self.assertEqual(result["narrowing"]["gap_ids"], ["gap-1"])
        self.assertEqual(result["return_ref"], record["return_ref"])

    def test_unresolved_writing_needs_unavailable_essential_gaps_and_edit_cannot_approve(self):
        for gap, allowed in ((self.gap(essential=False), False), (self.gap(status="open"), False),
                             (self.gap(), True)):
            with self.subTest(gap=gap):
                self.tearDown()
                self.setUp()
                self.to_writing(gaps=[gap])
                if not allowed:
                    with self.assertRaisesRegex(EditorialValidationError, "essential gaps investigation found unavailable"):
                        self.apply("write", self.writing("unresolved"))
                    continue
                record = self.apply("write", self.writing("unresolved"))
        self.assertEqual((record["stage"], record["article_ref"]), ("disposing", None))
        with self.assertRaisesRegex(EditorialValidationError, "cannot approve"):
            self.apply("edit", self.edit(decision="decline", dispositions=[]) | {"decision": {
                "kind": "approve", "reason": "x", "revisit_condition": "y"}})
        # A decline carries no article at all, and a request cannot invent one.
        with self.assertRaisesRegex(EditorialValidationError, "undefined field.*article"):
            self.apply("edit", self.edit(decision="decline", dispositions=[], article={"title": "x"}))
        with self.assertRaisesRegex(EditorialValidationError, "no working article"):
            self.apply("edit", self.edit(decision="investigation_request", dispositions=[],
                                         article={"title": "x"}))
        declined = self.apply("edit", self.edit(decision="decline", dispositions=[]))
        self.assertEqual((declined["stage"], declined["editorial_outcome"]["kind"]), ("settled", "decline"))

    # The writing boundary ----------------------------------------------------

    def test_writing_returns_only_one_closed_variant_and_no_evidence(self):
        self.to_writing()
        article = self.writing()
        report_shaped = {key: value for key, value in article.items() if key != "kind"} | {
            "findings": [], "gaps": [], "revisit_condition": "x"}
        cases = [
            ("undefined field\\(s\\): sources", article | {"sources": [source("writer-source")]}),
            ("undefined field\\(s\\): experiments", article | {"experiments": []}),
            ("undefined field\\(s\\): findings", article | {"findings": []}),
            ("undefined field\\(s\\): request", article | {"request": {"reason": "x", "items": []}}),
            ("undefined field\\(s\\): article", self.writing("investigation_request") | {"article": self.article()}),
            ("undefined field\\(s\\): assets", self.writing("unresolved", gap_ids=["gap-1"]) | {"assets": []}),
            ("outcome.kind must be one of", article | {"kind": "report"}),
            ("outcome.kind must be one of", report_shaped),
        ]
        for message, outcome in cases:
            with self.subTest(case=message), self.assertRaisesRegex(EditorialValidationError, message):
                self.apply("write", outcome)
        self.assertEqual(self.record()["stage"], "writing")

    def test_investigation_cannot_return_an_article(self):
        self.to_investigating()
        for field, value in (("article", self.article()), ("assets", [])):
            with self.subTest(field=field), self.assertRaisesRegex(EditorialValidationError, f"undefined field\\(s\\): {field}"):
                self.apply("investigate", self.investigation(**{field: value}))

    def v2_article(self, citation: str) -> dict:
        return {"schema_version": 2, "title": "A bounded Commons observation", "standfirst": "It is bounded.",
                "body": [
                    {"type": "heading", "level": 2, "text": "What the evidence shows", "citation_refs": [citation]},
                    {"type": "paragraph", "text": "The baseline records an interval.", "citation_refs": [citation]},
                    {"type": "list", "style": "unordered", "items": [{"text": "It is retained.", "citation_refs": [citation]}]},
                    {"type": "comparison", "headers": [{"text": "Evidence", "citation_refs": [citation]}],
                     "rows": [[{"text": "Bounded interval", "citation_refs": [citation]}]]},
                    {"type": "figure", "asset": self.asset, "alt": "A two-part relationship diagram.",
                     "caption": "Drawn from the retained source.", "citation_refs": [citation]}],
                "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
                "establishes": ["The baseline records a bounded interval."],
                "uncertainty": "Limited to the interval.", "disclosures": "Internal Gazette review.",
                "byline": "Gazette", "kind": "explainer", "intended_reader": "Developer new to this project"}

    def test_every_article_location_cites_only_sources_the_dossier_admitted(self):
        self.to_writing()
        image = _png()
        digest = hashlib.sha256(image).hexdigest()
        self.asset = {"ref": f"stories/{STORY}/assets/{digest}.png", "sha256": digest, "media_type": "image/png"}
        assets = [{"id": "relationship", "body_base64": base64.b64encode(image).decode()}]
        # A syntactically valid descriptor placed on disk after investigation is not admitted.
        body = b"writer-gathered bytes"
        blob = hashlib.sha256(body).hexdigest()
        (self.newsroom / "evidence" / blob).write_bytes(body)
        unadmitted = f"stories/{STORY}/sources/writer-found.json"
        (self.newsroom / unadmitted).write_text(json.dumps({
            "schema_version": 1, "id": "writer-found", "origin": "https://example.invalid/found",
            "public_url": "https://example.invalid/found", "captured_at": "2026-09-21T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": "page", "revision": "r1", "content_type": "text/plain",
            "evidence_ref": f"evidence/{blob}", "sha256": blob}))
        admitted = self.v2_article(SOURCE)
        locations = [(0,), (1,), (2, "items", 0), (3, "headers", 0), (3, "rows", 0, 0), (4,)]
        for location in locations:
            article = json.loads(json.dumps(admitted))
            element = article["body"][location[0]]
            for step in location[1:]:
                element = element[step]
            element["citation_refs"] = [unadmitted]
            with self.subTest(location=location), \
                    self.assertRaisesRegex(EditorialValidationError, "not admitted"):
                self.apply("write", self.writing(article=article, assets=assets))
        paragraphs = self.article(paragraphs=[{"text": "The interval.", "citation_refs": [unadmitted]}])
        with self.assertRaisesRegex(EditorialValidationError, "not admitted"):
            self.apply("write", self.writing(article=paragraphs))
        # A figure must show a PNG supplied with this return, not one placed on disk.
        (self.newsroom / self.asset["ref"]).parent.mkdir(parents=True, exist_ok=True)
        (self.newsroom / self.asset["ref"]).write_bytes(image)
        with self.assertRaisesRegex(EditorialValidationError, "PNG supplied in this writing return"):
            self.apply("write", self.writing(article=admitted))
        record = self.apply("write", self.writing(article=admitted, assets=assets))
        self.assertEqual(record["stage"], "challenging")
        self.assertEqual(self.dossier()["writing_result"]["assets"], [self.asset])

    def test_writing_names_only_retained_evidence_and_supported_material_findings(self):
        self.to_writing(findings=[self.finding(), self.finding("unsupported", sources=[])])
        (self.newsroom / "notes").mkdir()
        (self.newsroom / "notes" / "writer.txt").write_text("not retained")
        with self.assertRaisesRegex(EditorialValidationError, "outcome.evidence\\[0\\] is not retained"):
            self.apply("write", self.writing(evidence=["notes/writer.txt"]))
        request = self.writing("investigation_request")
        request["request"]["items"][0]["evidence_refs"] = ["notes/writer.txt"]
        with self.assertRaisesRegex(EditorialValidationError, "is not retained evidence"):
            self.apply("write", request)
        claims = [{"id": "claim-1", "finding_ids": ["unsupported"], "material": True}]
        with self.assertRaisesRegex(EditorialValidationError, "without retained support"):
            self.apply("write", self.writing(article=self.article(claims=claims)))
        claims[0]["material"] = False
        self.assertEqual(self.apply("write", self.writing(article=self.article(claims=claims)))["stage"], "challenging")

    def test_article_metadata_must_match_the_commission(self):
        self.to_writing()
        for field in ("kind", "intended_reader"):
            with self.subTest(field=field), self.assertRaisesRegex(EditorialValidationError, f"article.{field}"):
                self.apply("write", self.writing(article=self.article(**{field: "news"})))

    # Binding, staleness and interruption --------------------------------------

    def test_changed_retained_evidence_stops_the_next_stage(self):
        self.to_writing()
        outcome = self.writing()
        descriptor = json.loads((self.newsroom / SOURCE).read_text())
        evidence = self.newsroom / descriptor["evidence_ref"]
        original = evidence.read_bytes()
        evidence.write_bytes(b"altered after admission")
        for call in (lambda: self.expected("write"), lambda: self.apply("write", outcome)):
            with self.assertRaisesRegex(EditorialValidationError, "does not match its admitted digest"):
                call()
        evidence.write_bytes(original)
        self.assertEqual(self.apply("write", outcome)["stage"], "challenging")

    def test_stale_returns_cannot_replace_newer_evidence(self):
        self.to_writing()
        stale_article = self.writing()
        self.request()
        stale_request_answer = self.investigation()
        self.apply("investigate", stale_request_answer)
        with self.assertRaisesRegex(EditorialValidationError, "stale"):
            self.apply("write", stale_article)
        self.request()
        with self.assertRaisesRegex(EditorialValidationError, "stale"):
            self.apply("investigate", stale_request_answer)
        with self.assertRaisesRegex(EditorialValidationError, "cannot run from record stage"):
            self.apply("write", self.writing() | {"expected_inputs": self.expected("write")})

    def test_interrupted_acceptance_in_either_direction_completes_once(self):
        from gazette import editorial

        self.to_writing()
        for stage, outcome in (("write", self.writing("investigation_request")), ("investigate", None)):
            outcome = outcome or self.investigation()
            before = self.record()
            with patch.object(editorial, "_write_record", side_effect=RuntimeError("stopped before the root")):
                with self.assertRaisesRegex(RuntimeError, "before the root"):
                    self.apply(stage, outcome)
            self.assertEqual(self.record(), before)
            files = _fingerprint(self.newsroom)
            real_commit = editorial._Pending.commit

            def partial(pending):
                pending.files = dict(list(pending.files.items())[:1])
                real_commit(pending)
                raise RuntimeError("stopped during retention")

            with patch.object(editorial._Pending, "commit", partial), self.assertRaises(RuntimeError):
                self.apply(stage, outcome)
            record = self.apply(stage, outcome)
            self.assertEqual(record["revision"], before["revision"] + 1)
            written = set(_fingerprint(self.newsroom)) - {"record.json"}
            self.assertEqual(written, set(files) - {"record.json"})
            with self.assertRaisesRegex(EditorialValidationError, "stale|cannot run"):
                self.apply(stage, outcome)

    def test_conflicting_existing_artifact_is_not_overwritten(self):
        from gazette.editorial import _plan_stage_outcome

        self.to_writing()
        self.request()
        outcome = self.second_capture()
        _record, pending = _plan_stage_outcome(self.newsroom, self.record(), "investigate", outcome)
        dossier_ref = next(ref for ref in pending.files if "/revisions/" in ref)
        (self.newsroom / dossier_ref).write_text("{}")
        before = self.record()
        with self.assertRaisesRegex(EditorialValidationError, "collision"):
            self.apply("investigate", outcome)
        self.assertEqual(self.record(), before)
        self.assertEqual((self.newsroom / dossier_ref).read_text(), "{}")

    def test_outcome_check_validates_investigation_and_writing_without_writing(self):
        from gazette.cycle import _open_invocation, assignment_ref, prepare_stage

        self.to_investigating()

        def check(stage: str, outcome: dict) -> subprocess.CompletedProcess:
            record = _open_invocation(self.newsroom, self.record(), stage)
            prepare_stage(self.newsroom, record, stage, public_base_url="https://gazette.example.invalid")
            outcome["expected_inputs"] = self.expected(stage)
            path = Path(self.temp.name) / f"{stage}-outcome.json"
            path.write_text(json.dumps(outcome))
            before = _fingerprint(self.newsroom)
            result = subprocess.run(
                [sys.executable, "-m", "gazette.outcome", "check", "--assignment",
                 assignment_ref(record["revision"], stage), "--outcome", str(path)],
                cwd=self.newsroom, capture_output=True, text=True,
                env=os.environ | {"PYTHONPATH": ".gazette-runtime", "PYTHONDONTWRITEBYTECODE": "1"})
            self.assertEqual(_fingerprint(self.newsroom), before)
            return result

        valid = check("investigate", self.investigation())
        self.assertEqual(valid.returncode, 0, valid.stderr)
        self.assertFalse((self.newsroom / SOURCE).exists())
        invalid = check("investigate", self.investigation(findings=[self.finding(sources=["absent.json"])]))
        self.assertEqual(invalid.returncode, 3)
        self.assertIn("findings[0].source_refs[0]", invalid.stderr)
        from gazette.records import read_record, replace_record
        record = read_record(self.newsroom)
        replace_record(self.newsroom, dict(record, invocation=None), record["revision"])
        self.apply("investigate", self.investigation())
        unadmitted = check("write", self.writing(article=self.article(
            paragraphs=[{"text": "x", "citation_refs": [SOURCE.replace("source-note", "absent")]}])))
        self.assertEqual(unadmitted.returncode, 3)
        self.assertEqual(check("write", self.writing()).returncode, 0)


class InvestigationLoopTests(AgentNewsroom, unittest.TestCase):
    """The coordinator runs the loop with separate fake investigation and writing agents."""

    def dossiers(self) -> list[dict]:
        story = self.newsroom / "stories" / "bounded-story" / "revisions"
        return [json.loads((story / f"{n}.json").read_text()) for n in range(1, len(list(story.iterdir())) + 1)]

    def test_writer_requests_repeat_beyond_the_old_four_invocations(self):
        with patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle({"write": ["request", "request", "request", "article"]}), 0)
        self.assertEqual(self.stages(), ["find", "commission"] + ["investigate", "write"] * 4 + ["challenge", "edit"])
        record = self.record()
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")
        responses = [d["investigation_response"] for d in self.dossiers() if d["investigation_response"]]
        requests = [d["investigation_request"] for d in self.dossiers() if d["investigation_request"]]
        self.assertEqual(len(requests), 3)
        self.assertEqual([response["request"] for response in responses], requests)
        final = self.dossiers()[-1]
        self.assertEqual(len(final["additional_sources"]), 4)
        for directory in self.invocations():
            self.assertEqual(self.notes(directory)["check_exit"], 0, self.notes(directory)["check_stderr"])

    def test_unavailable_evidence_goes_to_edit_for_a_decline(self):
        with self.keeping_working_material():
            self.assertEqual(self.cycle({"investigate": "unavailable", "write": "unresolved",
                                         "edit": "decline"}), 0)
        record = self.record()
        self.assertEqual(self.stages(), ["find", "commission", "investigate", "write", "edit"])
        self.assertEqual(record["editorial_outcome"]["kind"], "decline")
        self.assertIsNone(record["article_ref"])
        self.assertIsNone(record.get("preview_ref"))
        self.assertFalse((self.target / "current").exists())

    def test_narrowed_article_proceeds_through_preview_and_challenge(self):
        with patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle({"investigate": "gap", "write": "narrowed"}), 0)
        self.assertEqual(self.stages(), ["find", "commission", "investigate", "write", "challenge", "edit"])
        record = self.record()
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")
        self.assertEqual(self.dossiers()[3]["writing_result"]["narrowing"]["gap_ids"], ["gap-1"])

    def test_writer_cannot_return_sources_or_cite_a_descriptor_it_placed(self):
        for mode, message in (("sources", "undefined field"), ("new-descriptor", "not admitted")):
            with self.subTest(mode=mode):
                self.tearDown()
                self.setUp()
                self.assertEqual(self.cycle({"write": mode}), 2)
                self.assert_blocked("write", message)
                note = self.notes(self.invocations()[-1])
                self.assertEqual(note["check_exit"], 3)
                self.assertIn(message, note["check_stderr"])

    def test_interruption_is_recovered_once_in_both_directions(self):
        from gazette.cycle import recover_invocation

        plan = {"write": ["request", "article"]}
        for inject, recovered_stage in (("before-apply:write:1", "investigating"),
                                        ("before-apply:investigate:2", "writing")):
            with self.subTest(inject=inject):
                self.tearDown()
                self.setUp()
                coordinator = self.coordinator(plan, inject=inject)
                coordinator.communicate(timeout=60)
                self.assertEqual(coordinator.returncode, 9)
                pending = self.record()
                recovered = recover_invocation(self.newsroom, pending)
                self.assertEqual((recovered["stage"], recovered["revision"]), (recovered_stage, pending["revision"] + 1))
                self.assertEqual(recover_invocation(self.newsroom, recovered), recovered)
                with patch("gazette.cycle._deliver_settled_approval", return_value=0):
                    self.assertEqual(self.cycle(plan), 0)
                self.assertEqual(self.stages(), ["find", "commission", "investigate", "write", "investigate", "write",
                                                 "challenge", "edit"])
                self.assertEqual(self.record()["editorial_outcome"]["kind"], "approved")


if __name__ == "__main__":
    unittest.main()
