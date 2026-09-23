from __future__ import annotations

import json
import unittest
from pathlib import Path
from unittest.mock import patch

from tests.support.editorial import BASELINE, SOURCE, ContractNewsroom, source
from tests.test_agent_boundary import _fingerprint


class EditorialCycleTests(ContractNewsroom, unittest.TestCase):
    """Retained editorial fixtures for Gazette's current-contract commission."""

    def assert_refused_whole(self, stage: str, outcome: dict, message: str):
        from gazette.editorial import EditorialValidationError

        before = _fingerprint(self.newsroom)
        with self.assertRaisesRegex(EditorialValidationError, message):
            self.apply(stage, outcome)
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_find_select_creates_selection_beat_and_story_dossier(self):
        record = self.apply("find", self.find_outcome())
        self.assertEqual(record["stage"], "found")
        self.assertEqual(record["selection_ref"], "selections/cycle-1.json")
        self.assertEqual(record["beat_refs"], {"weforge": "beats/weforge/revisions/1.json"})
        dossier = self.dossier()
        selection = json.loads((self.newsroom / record["selection_ref"]).read_text())
        self.assertEqual((dossier["schema_version"], dossier["commission"]), (3, None))
        self.assertEqual(dossier["story"]["proposition"], selection["candidates"][0]["proposition"])
        self.assertEqual(dossier["story"]["folded"], ["gazette-launch"])
        self.assertEqual(dossier["selection"]["ref"], record["selection_ref"])

    def test_find_hold_settles_and_still_saves_beats(self):
        record = self.apply("find", self.find_outcome("hold"))
        self.assertEqual((record["stage"], record["editorial_outcome"]["kind"]), ("settled", "hold"))
        self.assertEqual(record["beat_refs"], {"weforge": "beats/weforge/revisions/1.json"})
        self.assertFalse(any((self.newsroom / "stories").iterdir()))
        selection = json.loads((self.newsroom / record["selection_ref"]).read_text())
        self.assertNotIn("story", selection)

    def test_find_select_accepts_a_candidate_reference_to_a_same_return_source(self):
        outcome = self.find_outcome()
        outcome["sources"] = [source()]
        outcome["candidates"][0]["evidence_refs"] = [SOURCE]

        record = self.apply("find", outcome)

        selection = json.loads((self.newsroom / record["selection_ref"]).read_text())
        self.assertEqual(selection["candidates"][0]["evidence_refs"], [SOURCE])
        inventory = {entry["ref"] for entry in self.dossier()["retained_evidence"]}
        self.assertIn(SOURCE, inventory)

    def test_find_refusals_write_nothing(self):
        cases = []
        folded = self.find_outcome()
        folded["candidates"][0]["disposition"]["kind"] = "folded"
        cases.append((folded, "exactly one selected"))
        wrong_beat = self.find_outcome()
        wrong_beat["story"]["beat"] = "missing"
        cases.append((wrong_beat, "story beat missing"))
        undefined = self.find_outcome()
        undefined["brief"] = {}
        cases.append((undefined, "undefined field.*brief"))
        for decision in ("hold", "decline"):
            empty_beats = self.find_outcome(decision)
            empty_beats["beats"] = {}
            cases.append((empty_beats, "find beats must not be empty"))
        for outcome, message in cases:
            with self.subTest(message=message):
                self.assert_refused_whole("find", outcome, message)

    def test_find_refuses_a_valid_then_invalid_multi_beat_return_whole(self):
        outcome = self.find_outcome()
        outcome["beats"]["other"] = self.beat_state()
        outcome["beats"]["other"]["status"] = "archived"
        self.assert_refused_whole("find", outcome, "beats.other.status")

    def test_commission_hold_requires_and_saves_beat_revision(self):
        self.apply("find", self.find_outcome())
        missing = self.commission_outcome("hold")
        del missing["beats"]
        empty = self.commission_outcome("hold")
        empty["beats"] = {}
        other = self.commission_outcome("hold")
        other["beats"] = {"other": self.beat_state()}
        for outcome, message in ((missing, "beats must be an object"),
                                 (empty, "story beat weforge"),
                                 (other, "story beat weforge")):
            self.assert_refused_whole("commission", outcome, message)
        multi = self.commission_outcome("hold")
        multi["beats"]["other"] = self.beat_state()
        multi["beats"]["other"]["status"] = "archived"
        self.assert_refused_whole("commission", multi, "beats.other.status")
        record = self.apply("commission", self.commission_outcome("hold"))
        self.assertEqual((record["stage"], record["editorial_outcome"]["kind"]), ("settled", "hold"))
        self.assertEqual(record["beat_refs"]["weforge"], "beats/weforge/revisions/2.json")
        revision = json.loads((self.newsroom / record["beat_refs"]["weforge"]).read_text())
        self.assertEqual(revision["updated_by"], "commission")

    def test_commission_refuses_beats_and_kind_change(self):
        self.apply("find", self.find_outcome())
        with_beats = self.commission_outcome()
        with_beats["beats"] = {"weforge": self.beat_state()}
        self.assert_refused_whole("commission", with_beats, "must not return beats")
        changed = self.commission_outcome()
        changed["commission"]["kind"] = "news"
        self.assert_refused_whole("commission", changed, "match story.kind")

    def test_expected_inputs_bind_beats_coverage_index_selection_and_change_context(self):
        self.apply("find", self.find_outcome())
        inputs = self.expected("commission")
        for key in ("beats", "coverage_index", "selection", "change_context"):
            self.assertIn(key, inputs)
        self.assertNotIn("brief", inputs)

    def test_assignments_read_saved_selection_commission_and_dossier_revisions(self):
        from gazette.cycle import prepare_stage

        self.to_investigating()
        investigate = prepare_stage(self.newsroom, self.record(), "investigate")
        for key in ("selection_ref", "dossier_ref", "commission_ref"):
            self.assertIn(self.record()[key], investigate["context"]["references"])
        self.assertEqual(investigate["editorial_inputs"]["commission_ref"], self.record()["commission_ref"])

        self.apply("investigate", self.investigation())
        write = prepare_stage(self.newsroom, self.record(), "write", public_base_url="https://gazette.example.invalid")
        self.assertIn(self.record()["dossier_ref"], write["context"]["references"])
        self.assertEqual(write["editorial_inputs"]["expected_inputs"]["retained_evidence"]["entries"],
                         len(self.dossier()["retained_evidence"]))

        self.apply("write", self.writing())
        challenge = prepare_stage(self.newsroom, self.record(), "challenge")
        self.assertIn(self.record()["article_ref"], challenge["context"]["references"])
        self.assertIn(self.record()["dossier_ref"], challenge["context"]["references"])

    def test_challenger_receives_exact_writer_article_revision(self):
        from gazette.cycle import prepare_stage

        self.to_challenge()
        article_ref = self.record()["article_ref"]
        prepared = prepare_stage(self.newsroom, self.record(), "challenge")
        self.assertEqual(prepared["editorial_inputs"]["article_ref"], article_ref)
        self.assertTrue((self.newsroom / article_ref).is_file())

    def test_prepared_stage_installs_gazettes_own_outcome_helper_in_newsroom(self):
        from gazette.cycle import prepare_stage

        prepare_stage(self.newsroom, self.record(), "find")
        helper = self.newsroom / ".gazette-runtime" / "gazette" / "outcome.py"
        self.assertTrue(helper.is_file())
        self.assertTrue((self.newsroom / "practices" / "investigate.md").is_file())
        self.assertTrue((self.newsroom / "practices" / "write.md").is_file())
        self.assertFalse((self.newsroom / "practices" / "report.md").exists())
        self.assertFalse((self.newsroom / ".gazette-runtime" / "gazette" / "routing.py").exists())

    def test_stale_expected_digest_is_refused(self):
        from gazette.editorial import EditorialValidationError

        self.to_investigating()
        stale = self.investigation()
        stale["expected_inputs"]["dossier"]["sha256"] = "0" * 64
        with self.assertRaises(EditorialValidationError):
            self.apply("investigate", stale)

    def test_stage_outcome_rejects_undefined_artifact_fields(self):
        from gazette.editorial import EditorialValidationError

        outcome = self.find_outcome()
        outcome["unreviewed_instruction"] = "not an editorial artifact"
        with self.assertRaises(EditorialValidationError):
            self.apply("find", outcome)

    def test_find_refuses_lead_candidate_missing_from_beat_leads(self):
        outcome = self.find_outcome("hold")
        outcome["beats"]["weforge"]["leads"] = []
        self.assert_refused_whole("find", outcome, "lead candidate.*missing")

    def test_decline_at_find_terminates_without_article(self):
        self.apply("find", self.find_outcome("decline"))
        record = self.record()
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"]["kind"], "decline")
        self.assertIsNone(record["article_ref"])

    def test_commission_goes_to_investigation_with_its_evidence_inventory(self):
        self.apply("find", self.find_outcome())
        record = self.apply("commission", self.commission_outcome())
        self.assertEqual(record["stage"], "investigating")
        self.assertEqual(record["commission_ref"], record["dossier_ref"])
        dossier = self.dossier()
        self.assertEqual(dossier["schema_version"], 3)
        self.assertIn(BASELINE, {entry["ref"] for entry in dossier["retained_evidence"]})
        self.assertEqual(dossier["source_findings"], [])

    def test_commission_accepts_initial_evidence_captured_in_the_same_return(self):
        self.apply("find", self.find_outcome())
        outcome = self.commission_outcome()
        captured_ref = f"stories/{self.record()['active_story']}/sources/commission-source.json"
        outcome["sources"] = [source("commission-source")]
        outcome["commission"]["initial_evidence"] = [captured_ref]

        self.apply("commission", outcome)

        self.assertEqual(self.dossier()["commission"]["initial_evidence"], [captured_ref])
        self.assertIn(captured_ref, {entry["ref"] for entry in self.dossier()["retained_evidence"]})

    def test_unavailable_evidence_skips_challenge_and_goes_to_disposition(self):
        self.to_writing(gaps=[self.gap()])
        self.apply("write", self.writing("unresolved"))
        record = self.record()
        self.assertEqual(record["stage"], "disposing")
        self.assertIsNone(record["article_ref"])
        self.assertEqual(self.dossier()["writing_result"]["gap_ids"], ["gap-1"])

    def test_canonical_article_is_immutable_under_its_story(self):
        self.to_writing()
        self.apply("write", self.writing())
        self.assertTrue(self.record()["article_ref"].startswith("stories/commons-explained/articles/"))

    def test_investigation_retains_additional_source_bytes_and_experiment_record(self):
        self.to_investigating()
        investigation = self.investigation()
        investigation["experiments"] = [{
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
        self.apply("investigate", investigation)
        dossier = self.dossier()
        returned = json.loads((self.newsroom / self.record()["return_ref"]).read_text())
        source_ref = dossier["additional_sources"][0]
        retained = json.loads((self.newsroom / source_ref).read_text())
        self.assertEqual((self.newsroom / retained["evidence_ref"]).read_bytes(), b"retained source bytes")
        self.assertEqual(retained["retrieval_outcome"], "retrieved")
        self.assertEqual(retained["public_url"], "https://example.invalid/source-note")
        inventory = {entry["ref"] for entry in dossier["retained_evidence"]}
        self.assertLessEqual({source_ref, retained["evidence_ref"]}, inventory)
        self.assertEqual(dossier["experiments"][0]["conditions"], ["The fixture is isolated from source projects."])
        self.assertEqual(dossier["experiments"][0]["environment"], {"PATH": "/fixture/bin", "LANG": "C"})
        self.assertEqual(dossier["experiments"][0]["outputs"], ["exit status 0", "fixture output"])
        self.assertEqual(returned["stage"], "investigate")
        self.assertEqual(returned["outcome"]["expected_inputs"], investigation["expected_inputs"])
        self.assertEqual(returned["outcome"]["sources"][0]["retrieval_outcome"], "retrieved")

    def test_declared_nested_source_field_is_refused_not_discarded(self):
        from gazette.editorial import EditorialValidationError

        self.to_investigating()
        investigation = self.investigation()
        investigation["sources"][0]["unretained_note"] = "This must not disappear from the evidence record."
        with self.assertRaisesRegex(EditorialValidationError, "sources\\[0\\].*undefined field"):
            self.apply("investigate", investigation)

    def test_approved_article_citations_resolve_to_retained_public_provenance(self):
        from gazette.editorial import resolve_article_citations

        self.to_disposing()
        self.apply("edit", self.edit())
        citations = resolve_article_citations(self.newsroom, self.record()["article_ref"])
        self.assertEqual(len(citations), 1)
        self.assertEqual(citations[0]["public_url"], "https://example.invalid/source-note")
        self.assertEqual((self.newsroom / citations[0]["provenance"]["evidence_ref"]).read_bytes(),
                         b"retained source bytes")

    def test_post_challenge_hold_without_article_selection_is_recorded(self):
        self.to_disposing()
        held = self.edit(decision="hold")
        held["decision"]["reason"] = "A substantive clarification needs another cycle."
        held["decision"]["revisit_condition"] = "A challenged revision with the clarification."
        self.apply("edit", held)
        record = self.record()
        dossier = self.dossier()
        self.assertEqual(record["editorial_outcome"]["kind"], "hold")
        self.assertEqual(dossier["decision"]["revisit_condition"], "A challenged revision with the clarification.")
        self.assertNotIn("article_ref", dossier["decision"])
        self.assertIsNotNone(dossier["challenge"]["article_ref"])
        self.assertIsNotNone(dossier["predecessor"])

    def test_post_challenge_decline_without_article_selection_is_recorded(self):
        self.to_disposing()
        declined = self.edit(decision="decline")
        declined["decision"]["reason"] = "The account lacks enough reader value for publication."
        declined["decision"]["revisit_condition"] = "New evidence establishes a useful answer."
        self.apply("edit", declined)
        dossier = self.dossier()
        self.assertEqual(self.record()["editorial_outcome"]["kind"], "decline")
        self.assertNotIn("article_ref", dossier["decision"])
        self.assertIsNotNone(dossier["challenge"]["article_ref"])

    def test_hold_cannot_declare_an_article_selection(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        held = self.edit(decision="hold")
        held["decision"]["article_ref"] = self.record()["article_ref"]
        with self.assertRaisesRegex(EditorialValidationError, "only an approval may select"):
            self.apply("edit", held)

    def test_approval_of_replacement_draft_not_seen_by_challenger_is_refused(self):
        from gazette.editorial import EditorialValidationError, write_article

        self.to_disposing()
        replacement = write_article(self.newsroom, self.article(title="A replacement the challenger never read"),
                                    story_id="commons-explained")
        with self.assertRaises(EditorialValidationError):
            self.apply("edit", self.edit(article_ref=replacement))

    def test_approval_requires_dispositions_for_all_material_findings(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        with self.assertRaises(EditorialValidationError):
            self.apply("edit", self.edit(dispositions=[]))

    def test_edit_requires_and_saves_the_story_beat(self):
        self.to_disposing()
        empty = self.edit()
        empty["beats"] = {}
        self.assert_refused_whole("edit", empty, "story beat weforge")
        other = self.edit()
        other["beats"] = {"other": self.beat_state()}
        self.assert_refused_whole("edit", other, "story beat weforge")
        multi = self.edit()
        multi["beats"]["other"] = self.beat_state()
        multi["beats"]["other"]["status"] = "archived"
        self.assert_refused_whole("edit", multi, "beats.other.status")
        record = self.apply("edit", self.edit())
        revision = json.loads((self.newsroom / record["beat_refs"]["weforge"]).read_text())
        self.assertEqual((revision["revision"], revision["updated_by"]), (2, "edit"))
        self.assertEqual(self.dossier()["beat_ref"], record["beat_refs"]["weforge"])

    def test_articles_require_nonempty_establishes_in_both_schemas(self):
        from gazette.editorial import EditorialValidationError, write_article

        self.to_writing()
        for article in (self.article(establishes=[]), {
                "schema_version": 2, "title": "A bounded observation", "standfirst": "It is bounded.",
                "body": [{"type": "paragraph", "text": "The baseline records an interval.",
                          "citation_refs": ["stories/commons-explained/sources/source-note.json"]}],
                "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
                "uncertainty": "Limited to the interval.", "disclosures": "Internal Gazette review.",
                "byline": "Gazette", "kind": "explainer", "intended_reader": "Developer new to this project",
                "establishes": []}):
            with self.subTest(schema=article.get("schema_version", 1)), \
                    self.assertRaisesRegex(EditorialValidationError, "establishes must not be empty"):
                write_article(self.newsroom, article, story_id="commons-explained")

    def test_saved_article_keeps_establishes_and_renderer_ignores_it(self):
        from gazette.editorial import render_candidate

        self.to_writing()
        proposition = "A proposition only later coverage should read."
        outcome = self.writing(article=self.article(establishes=[proposition]))
        files = render_candidate(self.newsroom, self.record(), outcome, "https://gazette.example.invalid")
        self.apply("write", outcome)
        article = json.loads((self.newsroom / self.record()["article_ref"]).read_text())
        self.assertEqual(article["establishes"], [proposition])
        self.assertNotIn(proposition.encode(), b"".join(files.values()))

    def test_settled_hold_or_decline_allows_only_a_different_explicit_cycle(self):
        from gazette.config import Config
        from gazette.cycle import run_editorial_cycle
        from gazette.records import replace_record

        config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(self.temp.name),
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom)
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
                self.assertEqual(updated["editorial_contract"], 6)

    def test_fresh_cycle_clears_prior_preview_and_commission_associations(self):
        from gazette.records import transition_to_cycle

        self.to_disposing()
        self.apply("edit", self.edit(decision="hold"))
        settled = self.record()
        self.assertIsInstance(settled["preview_ref"], str)
        fresh = transition_to_cycle(settled, "cycle-2")
        for key in ("preview_ref", "commission_ref", "investigation_request_ref", "dossier_ref", "article_ref"):
            self.assertIsNone(fresh[key], key)
        history = fresh["cycles"]["cycle-1"]
        self.assertEqual(history["preview_ref"], settled["preview_ref"])
        self.assertEqual(history["commission_ref"], settled["commission_ref"])
        self.assertEqual(history["editorial_contract"], 6)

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
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom)
        with self.assertRaisesRegex(CycleError, "unresolved publication"):
            run_editorial_cycle(config, "later-explicit-cycle")
        self.assertEqual(self.record()["active_cycle"], "cycle-1")
