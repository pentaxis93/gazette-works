from __future__ import annotations

import json
import base64
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


class EditorialCycleTests(unittest.TestCase):
    """Retained editorial fixtures for Gazette's bounded four-stage commission."""

    def setUp(self):
        from gazette.records import create_newsroom, read_record, replace_record

        self.temp = tempfile.TemporaryDirectory()
        self.newsroom = Path(self.temp.name) / "newsroom"
        create_newsroom(self.newsroom)
        baseline = {
            "schema_version": 1,
            "usable": True,
            "repositories": {},
            "coverage_gaps": [],
        }
        (self.newsroom / "baselines").mkdir(exist_ok=True)
        (self.newsroom / "baselines" / "baseline.json").write_text(
            json.dumps(baseline), encoding="utf-8"
        )
        record = read_record(self.newsroom)
        record.update({"active_cycle": "cycle-1", "stage": "observed",
                       "baseline_ref": "baselines/baseline.json"})
        replace_record(self.newsroom, record, record["revision"])

    def tearDown(self):
        self.temp.cleanup()

    def record(self):
        from gazette.records import read_record

        return read_record(self.newsroom)

    def expected(self, stage: str):
        from gazette.editorial import expected_inputs

        return expected_inputs(self.newsroom, self.record(), stage)

    def apply(self, stage: str, outcome: dict):
        from gazette.editorial import apply_stage_outcome

        return apply_stage_outcome(self.newsroom, self.record(), stage, outcome)

    def selection(self, *, decision: str = "commission") -> dict:
        result = {
            "schema_version": 1,
            "expected_inputs": self.expected("select"),
            "brief": {
                "questions": [{
                    "id": "commons-explanation",
                    "question": "What can a developer learn from the retained Commons material?",
                    "why_it_matters": "It may explain a concrete collaboration practice.",
                    "evidence": ["baselines/baseline.json"],
                    "hypotheses": ["A bounded explanation may be useful."],
                    "revisit_condition": "New retained Commons evidence changes the answer.",
                }],
            },
            "decision": {
                "kind": decision,
                "reason": "The retained baseline supports this bounded inquiry.",
                "revisit_condition": "New retained evidence or an editorial review.",
            },
            "evidence": ["baselines/baseline.json"],
        }
        if decision == "commission":
            result["dossier"] = {
                "story_id": "commons-explained",
                "commission": {
                    "question": "What can a developer learn from the retained Commons material?",
                    "reader_value": "A developer receives a sourced explanation.",
                    "source_boundary": ["baselines/baseline.json"],
                    "return_condition": "Return supported findings and a draft only if justified.",
                    "initial_evidence": ["baselines/baseline.json"],
                    "constraints": ["No claim of new activity from historical material."],
                },
                "source_findings": [],
                "challenge": None,
                "dispositions": [],
            }
        return result

    def report(self, *, article: bool = True) -> dict:
        source_ref = "stories/commons-explained/sources/source-note.json"
        result = {
            "schema_version": 1,
            "expected_inputs": self.expected("report"),
            "findings": [{
                "id": "finding-1",
                "claim": "The retained baseline is a bounded observation, not a claim of new activity.",
                "material": True,
                "kind": "observation",
                "source_refs": ["baselines/baseline.json"],
                "support": "The baseline records the collection and its limits.",
                "limits": "It covers only the saved collection interval.",
            }],
            "gaps": [],
            "evidence": ["baselines/baseline.json"],
            "revisit_condition": "New retained evidence materially changes the explanation.",
            "sources": [{
                "id": "source-note", "origin": "https://example.invalid/source-note",
                "public_url": "https://example.invalid/source-note",
                "captured_at": "2026-09-20T00:00:00+00:00", "retrieval_outcome": "retrieved",
                "source_object": "published note", "revision": "abc123", "content_type": "text/plain",
                "body_base64": base64.b64encode(b"retained source bytes").decode("ascii"),
            }],
        }
        if article:
            result["article"] = {
                "title": "A bounded Commons observation",
                "standfirst": "Gazette explains what its retained baseline can and cannot show.",
                "paragraphs": [{
                    "text": "Gazette's retained baseline records an observation interval rather than a new event.",
                    "citation_refs": [source_ref],
                }],
                "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
                "uncertainty": "The account is limited to the retained collection interval.",
                "disclosures": "Gazette conducted this reporting and any later review is internal Gazette review.",
                "byline": "Gazette",
            }
        return result

    def challenge(self) -> dict:
        return {
            "schema_version": 1,
            "expected_inputs": self.expected("challenge"),
            "findings": [{
                "id": "challenge-1",
                "affected_claim_ids": ["claim-1"],
                "article_ref": self.record()["article_ref"],
                "dossier_ref": self.record()["dossier_ref"],
                "material": True,
                "evidence_refs": ["baselines/baseline.json"],
                "finding": "The stated uncertainty must remain close to the claim.",
                "resolution_condition": "The existing article must retain its explicit uncertainty.",
            }],
            "examination_limits": ["Only retained baseline evidence was available."],
            "evidence": ["baselines/baseline.json"],
        }

    def edit(self, *, decision: str = "approve", article_ref: str | None = None,
             dispositions: list[dict] | None = None) -> dict:
        record = self.record()
        outcome = {
            "schema_version": 1,
            "expected_inputs": self.expected("edit"),
            "decision": {
                "kind": decision,
                "reason": "The exact challenged article remains useful at its supported scope.",
                "revisit_condition": "New evidence or a needed substantive revision.",
            },
            "dispositions": dispositions if dispositions is not None else [{
                "finding_id": "challenge-1",
                "status": "resolved",
                "evidence_refs": ["baselines/baseline.json"],
                "reason": "The exact article already states that uncertainty beside its claim.",
            }],
            "brief": {"questions": []},
            "evidence": ["baselines/baseline.json"],
        }
        if decision == "approve" or article_ref is not None:
            outcome["decision"]["article_ref"] = (
                article_ref if article_ref is not None else record.get("article_ref")
            )
        return outcome

    def test_assignments_read_saved_brief_and_dossier_revisions(self):
        from gazette.cycle import prepare_stage

        self.apply("select", self.selection())
        report = prepare_stage(self.newsroom, self.record(), "report")
        self.assertIn(self.record()["brief_ref"], report["context"]["references"])
        self.assertIn(self.record()["dossier_ref"], report["context"]["references"])

        self.apply("report", self.report())
        challenge = prepare_stage(self.newsroom, self.record(), "challenge")
        self.assertIn(self.record()["article_ref"], challenge["context"]["references"])
        self.assertIn(self.record()["dossier_ref"], challenge["context"]["references"])

    def test_challenger_receives_exact_reporter_article_revision(self):
        from gazette.cycle import prepare_stage

        self.apply("select", self.selection())
        self.apply("report", self.report())
        article_ref = self.record()["article_ref"]
        prepared = prepare_stage(self.newsroom, self.record(), "challenge")
        self.assertEqual(prepared["editorial_inputs"]["article_ref"], article_ref)
        self.assertTrue((self.newsroom / article_ref).is_file())

    def test_prepared_stage_installs_gazettes_own_return_helper_in_newsroom(self):
        from gazette.cycle import prepare_stage

        prepared = prepare_stage(self.newsroom, self.record(), "select")
        helper = self.newsroom / ".gazette-runtime" / "gazette" / "return_bridge.py"
        self.assertTrue(helper.is_file())
        self.assertIn(".gazette-runtime", prepared["entry"]["text"])

    def test_stale_expected_digest_is_refused(self):
        from gazette.editorial import EditorialValidationError

        self.apply("select", self.selection())
        stale = self.report()
        stale["expected_inputs"]["brief"]["sha256"] = "0" * 64
        with self.assertRaises(EditorialValidationError):
            self.apply("report", stale)

    def test_stage_outcome_rejects_undefined_artifact_fields(self):
        from gazette.editorial import EditorialValidationError

        outcome = self.selection()
        outcome["unreviewed_instruction"] = "not an editorial artifact"
        with self.assertRaises(EditorialValidationError):
            self.apply("select", outcome)

    def test_decline_at_selection_terminates_without_article(self):
        self.apply("select", self.selection(decision="decline"))
        record = self.record()
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"]["kind"], "decline")
        self.assertIsNone(record["article_ref"])

    def test_no_supported_draft_skips_challenge_and_goes_to_disposition(self):
        self.apply("select", self.selection())
        report = self.report(article=False)
        report["gaps"] = ["The retained baseline cannot establish later activity."]
        self.apply("report", report)
        record = self.record()
        self.assertEqual(record["stage"], "disposing")
        self.assertIsNone(record["article_ref"])
        dossier = json.loads((self.newsroom / record["dossier_ref"]).read_text())
        self.assertEqual(dossier["reporting_gaps"], ["The retained baseline cannot establish later activity."])

    def test_canonical_article_is_immutable_under_its_story(self):
        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.assertTrue(self.record()["article_ref"].startswith("stories/commons-explained/articles/"))

    def test_report_retains_additional_source_bytes_and_experiment_record(self):
        self.apply("select", self.selection())
        report = self.report(article=False)
        report["sources"] = [{
            "id": "source-note", "origin": "https://example.invalid/source-note",
            "public_url": "https://example.invalid/source-note",
            "captured_at": "2026-09-20T00:00:00+00:00", "retrieval_outcome": "retrieved",
            "source_object": "published note",
            "revision": "abc123", "content_type": "text/plain",
            "body_base64": base64.b64encode(b"retained source bytes").decode("ascii"),
        }]
        report["experiments"] = [{
            "id": "experiment-1", "question": "Does the documented command answer the reporting question?",
            "method": "Run the command in an isolated Gazette workspace.",
            "commands": ["example --check"], "versions": {"example": "1.0"},
            "conditions": ["The fixture is isolated from source projects."],
            "environment": {"PATH": "/fixture/bin", "LANG": "C"},
            "inputs": ["fixture input"], "observations": ["The command completed."],
            "outputs": ["exit status 0", "fixture output"],
            "result": "The limited trial supports only its recorded conditions.",
            "limits": "It is not evidence of ecosystem-wide adoption.", "artifact_refs": [],
        }]
        self.apply("report", report)
        dossier = json.loads((self.newsroom / self.record()["dossier_ref"]).read_text())
        returned = json.loads((self.newsroom / self.record()["return_ref"]).read_text())
        source_ref = dossier["additional_sources"][0]
        source = json.loads((self.newsroom / source_ref).read_text())
        self.assertEqual((self.newsroom / source["evidence_ref"]).read_bytes(), b"retained source bytes")
        self.assertEqual(source["retrieval_outcome"], "retrieved")
        self.assertEqual(source["public_url"], "https://example.invalid/source-note")
        self.assertEqual(dossier["experiments"][0]["conditions"], ["The fixture is isolated from source projects."])
        self.assertEqual(dossier["experiments"][0]["environment"], {"PATH": "/fixture/bin", "LANG": "C"})
        self.assertEqual(dossier["experiments"][0]["outputs"], ["exit status 0", "fixture output"])
        self.assertEqual(returned["stage"], "report")
        self.assertEqual(returned["outcome"]["expected_inputs"], report["expected_inputs"])
        self.assertEqual(returned["outcome"]["evidence"], ["baselines/baseline.json"])
        self.assertEqual(returned["outcome"]["sources"][0]["retrieval_outcome"], "retrieved")

    def test_declared_nested_source_field_is_refused_not_discarded(self):
        from gazette.editorial import EditorialValidationError

        self.apply("select", self.selection())
        report = self.report(article=False)
        report["sources"][0]["unretained_note"] = "This must not disappear from the evidence record."
        with self.assertRaisesRegex(EditorialValidationError, "sources\\[0\\].*undefined field"):
            self.apply("report", report)

    def test_approved_article_citations_resolve_to_retained_public_provenance(self):
        from gazette.editorial import resolve_article_citations

        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        self.apply("edit", self.edit())
        citations = resolve_article_citations(self.newsroom, self.record()["article_ref"])
        self.assertEqual(len(citations), 1)
        self.assertEqual(citations[0]["public_url"], "https://example.invalid/source-note")
        self.assertEqual((self.newsroom / citations[0]["provenance"]["evidence_ref"]).read_bytes(),
                         b"retained source bytes")

    def test_post_challenge_hold_without_article_selection_is_recorded(self):
        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        held = self.edit(decision="hold")
        held["decision"]["reason"] = "A substantive clarification needs another cycle."
        held["decision"]["revisit_condition"] = "A challenged revision with the clarification."
        self.apply("edit", held)
        record = self.record()
        dossier = json.loads((self.newsroom / record["dossier_ref"]).read_text())
        self.assertEqual(record["editorial_outcome"]["kind"], "hold")
        self.assertEqual(dossier["decision"]["revisit_condition"], "A challenged revision with the clarification.")
        self.assertNotIn("article_ref", dossier["decision"])
        self.assertIsNotNone(dossier["challenge"]["article_ref"])
        self.assertIsNotNone(dossier["predecessor"])

    def test_post_challenge_decline_without_article_selection_is_recorded(self):
        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        declined = self.edit(decision="decline")
        declined["decision"]["reason"] = "The account lacks enough reader value for publication."
        declined["decision"]["revisit_condition"] = "New evidence establishes a useful answer."
        self.apply("edit", declined)
        dossier = json.loads((self.newsroom / self.record()["dossier_ref"]).read_text())
        self.assertEqual(self.record()["editorial_outcome"]["kind"], "decline")
        self.assertNotIn("article_ref", dossier["decision"])
        self.assertIsNotNone(dossier["challenge"]["article_ref"])

    def test_hold_cannot_declare_an_article_selection(self):
        from gazette.editorial import EditorialValidationError

        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        held = self.edit(decision="hold")
        held["decision"]["article_ref"] = self.record()["article_ref"]
        with self.assertRaisesRegex(EditorialValidationError, "only an approval may select"):
            self.apply("edit", held)

    def test_approval_of_replacement_draft_not_seen_by_challenger_is_refused(self):
        from gazette.editorial import EditorialValidationError, write_article

        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        replacement = write_article(self.newsroom, {
            **self.report()["article"], "title": "A replacement the challenger never read"
        })
        with self.assertRaises(EditorialValidationError):
            self.apply("edit", self.edit(article_ref=replacement))

    def test_approval_requires_dispositions_for_all_material_findings(self):
        from gazette.editorial import EditorialValidationError

        self.apply("select", self.selection())
        self.apply("report", self.report())
        self.apply("challenge", self.challenge())
        with self.assertRaises(EditorialValidationError):
            self.apply("edit", self.edit(dispositions=[]))

    def test_settled_hold_or_decline_allows_only_a_different_explicit_cycle(self):
        from gazette.config import Config
        from gazette.cycle import run_editorial_cycle
        from gazette.records import replace_record

        config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(self.temp.name),
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                        run_distribution=Path(self.temp.name) / "run",
                        routing_config=Path(self.temp.name) / "missing-routing.json")
        original_baseline = self.record()["baseline_ref"]
        for kind in ("hold", "decline"):
            with self.subTest(kind=kind):
                record = self.record()
                record.update({"active_cycle": "cycle-1", "stage": "settled",
                               "baseline_ref": original_baseline,
                               "editorial_outcome": {"kind": kind}, "publication": None})
                replace_record(self.newsroom, record, record["revision"])
                captured = []

                def fresh_baseline(_config, newsroom):
                    relative = f"baselines/fresh-{kind}.json"
                    (newsroom / relative).write_text(json.dumps({"schema_version": 1, "usable": True}),
                                                     encoding="utf-8")
                    captured.append(relative)
                    return relative, {"usable": True}

                with patch("gazette.observe.capture_baseline", side_effect=fresh_baseline):
                    self.assertEqual(run_editorial_cycle(config, "cycle-1"), 0)
                    self.assertEqual(captured, [])
                    self.assertEqual(run_editorial_cycle(config, f"later-explicit-cycle-{kind}"), 4)

                updated = self.record()
                self.assertEqual(updated["active_cycle"], f"later-explicit-cycle-{kind}")
                self.assertEqual(updated["baseline_ref"], captured[0])
                self.assertEqual(updated["stage"], "observed")

    def test_unresolved_approved_publication_blocks_a_different_cycle(self):
        from gazette.config import Config
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette.records import replace_record

        record = self.record()
        record.update({"active_cycle": "cycle-1", "stage": "settled",
                       "editorial_outcome": {"kind": "approved", "article_ref": "article.json"},
                       "publication": {"status": "pending"}})
        replace_record(self.newsroom, record, record["revision"])
        config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(self.temp.name),
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                        run_distribution=Path(self.temp.name) / "run",
                        routing_config=Path(self.temp.name) / "missing-routing.json")
        with self.assertRaisesRegex(CycleError, "unresolved publication"):
            run_editorial_cycle(config, "later-explicit-cycle")
        self.assertEqual(self.record()["active_cycle"], "cycle-1")
