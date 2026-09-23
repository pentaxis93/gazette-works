from __future__ import annotations

import json
import unittest
from pathlib import Path
from unittest.mock import patch

from gazette.editorial import EditorialValidationError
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
        self.assertEqual((dossier["schema_version"], dossier["commission"]), (4, None))
        self.assertEqual(dossier["story"]["proposition"], selection["candidates"][0]["proposition"])
        self.assertEqual(dossier["story"]["folded"], ["gazette-launch"])
        self.assertEqual(dossier["selection"]["ref"], record["selection_ref"])

    def test_find_requires_exact_supported_framing_and_retains_it(self):
        cases = []
        missing = self.find_outcome()
        missing["story"].pop("framing")
        cases.append((missing, "missing required field.*framing"))
        for field in ("attraction", "above_the_fold", "limits", "evidence_refs"):
            outcome = self.find_outcome()
            outcome["story"]["framing"].pop(field)
            cases.append((outcome, f"missing required field.*{field}"))
        extra = self.find_outcome()
        extra["story"]["framing"]["who"] = "finder"
        cases.append((extra, "undefined field.*who"))
        empty_attraction = self.find_outcome()
        empty_attraction["story"]["framing"]["attraction"] = " "
        cases.append((empty_attraction, "attraction must be nonempty text"))
        empty_refs = self.find_outcome()
        empty_refs["story"]["framing"]["evidence_refs"] = []
        cases.append((empty_refs, "evidence_refs must not be empty"))
        unknown_ref = self.find_outcome()
        unknown_ref["story"]["framing"]["evidence_refs"] = ["evidence/unknown"]
        cases.append((unknown_ref, "does not resolve to a readable artifact"))
        for outcome, message in cases:
            with self.subTest(message=message):
                self.assert_refused_whole("find", outcome, message)

        selected = self.find_outcome()
        expected = selected["story"]["framing"]
        record = self.apply("find", selected)
        selection = json.loads((self.newsroom / record["selection_ref"]).read_text())
        # The selection record is admitted, packageable support; framing is
        # working material kept only in the dossier.
        self.assertNotIn("framing", selection["story"])
        self.assertEqual(self.dossier()["framing"], expected)
        self.assertNotIn("framing", self.dossier()["story"])
        self.assertLessEqual(set(expected["evidence_refs"]),
                             {item["ref"] for item in self.dossier()["retained_evidence"]})

    def test_commission_and_investigation_carry_framing_unchanged(self):
        original = self.find_outcome()["story"]["framing"]
        self.apply("find", self.find_outcome())
        self.apply("commission", self.commission_outcome())
        self.assertEqual(self.dossier()["framing"], original)
        self.apply("investigate", self.investigation())
        self.assertEqual(self.dossier()["framing"], original)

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
        outcome["story"]["framing"]["evidence_refs"] = [SOURCE]

        record = self.apply("find", outcome)

        selection = json.loads((self.newsroom / record["selection_ref"]).read_text())
        self.assertEqual(selection["candidates"][0]["evidence_refs"], [SOURCE])
        self.assertEqual(self.dossier()["framing"]["evidence_refs"], [SOURCE])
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
        self.assertEqual(dossier["schema_version"], 4)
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

    def test_writing_variants_enforce_and_replace_only_supported_framing(self):
        self.to_writing(gaps=[self.gap()])
        for kind in ("article", "narrowed_article"):
            outcome = self.writing(kind)
            outcome.pop("framing")
            with self.subTest(kind=kind):
                self.assert_refused_whole("write", outcome, "missing required field.*framing")
        for kind in ("investigation_request", "unresolved"):
            outcome = self.writing(kind)
            outcome["framing"] = self.framing()
            with self.subTest(kind=kind):
                self.assert_refused_whole("write", outcome, "undefined field.*framing")

        (self.newsroom / "notes").mkdir()
        (self.newsroom / "notes" / "unretained.txt").write_text("not admitted", encoding="utf-8")
        unretained = self.writing()
        unretained["framing"]["evidence_refs"] = ["notes/unretained.txt"]
        self.assert_refused_whole("write", unretained, "not retained evidence")

        accepted = self.writing()
        expected = accepted["framing"]
        self.apply("write", accepted)
        self.assertEqual(self.dossier()["framing"], expected)
        self.assertNotIn("framing", self.dossier()["writing_result"])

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

    def test_editing_has_no_hold_decision(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        held = self.edit(decision="decline")
        held["decision"]["kind"] = "hold"
        with self.assertRaisesRegex(EditorialValidationError, "decision.kind is not valid"):
            self.apply("edit", held)

    def test_post_challenge_decline_records_its_reason_without_an_article(self):
        self.to_disposing()
        declined = self.edit(decision="decline")
        declined["decision"]["reason"] = "The account lacks enough reader value for publication."
        declined["decision"]["revisit_condition"] = "New evidence establishes a useful answer."
        self.apply("edit", declined)
        dossier = self.dossier()
        record = self.record()
        self.assertEqual(record["editorial_outcome"]["kind"], "decline")
        self.assertEqual(record["editorial_outcome"]["revisit_condition"],
                         "New evidence establishes a useful answer.")
        self.assertNotIn("article_ref", record["editorial_outcome"])
        self.assertIsNotNone(dossier["challenge"]["article_ref"])

    def test_decline_carries_no_article_render_or_assets(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        for field, value in (("article", self.working_article()),
                             ("final_render", {"base_url": "https://gazette.example.invalid", "files": {}}),
                             ("assets", [])):
            declined = self.edit(decision="decline")
            declined[field] = value
            with self.subTest(field=field), self.assertRaisesRegex(
                    EditorialValidationError, "undefined field"):
                self.apply("edit", declined)

    def test_approval_of_an_editorially_revised_article_needs_no_second_challenge(self):
        self.to_disposing()
        challenged = self.record()["article_ref"]
        revised = self.working_article(title="A narrower Commons observation")
        record = self.apply("edit", self.edit(
            article=revised, dispositions=[self.disposition(status="corrected",
                                                            reason="The opening now states the narrower scope.")]))
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")
        self.assertNotEqual(record["article_ref"], challenged)
        approved = json.loads((self.newsroom / record["article_ref"]).read_text())
        self.assertEqual(approved["title"], "A narrower Commons observation")
        # One challenge, and its record still names the draft that was read.
        self.assertEqual(self.dossier()["challenge"]["article_ref"], challenged)

    def test_unchanged_approval_reuses_the_same_canonical_article(self):
        self.to_disposing()
        challenged = self.record()["article_ref"]
        record = self.apply("edit", self.edit())
        self.assertEqual(record["article_ref"], challenged)

    def test_edit_approval_keeps_or_replaces_the_current_framing(self):
        self.to_disposing()
        current = self.dossier()["framing"]
        self.apply("edit", self.edit())
        self.assertEqual(self.dossier()["framing"], current)

        self.tearDown()
        self.setUp()
        self.to_disposing()
        replacement = self.framing(
            attraction="The explicit reporting limit is the strongest useful account.",
            above_the_fold="The finished page leads with the limit readers need.", limits=[])
        self.apply("edit", self.edit(framing=replacement))
        self.assertEqual(self.dossier()["framing"], replacement)

    def test_edit_framing_requires_an_article_and_retained_evidence(self):
        self.to_disposing()
        declined = self.edit(decision="decline")
        declined["framing"] = self.framing()
        self.assert_refused_whole("edit", declined, "undefined field.*framing")

        articleless = self.edit(decision="investigation_request")
        articleless["framing"] = self.framing()
        self.assert_refused_whole("edit", articleless, "only when it carries an article")

        (self.newsroom / "notes").mkdir()
        (self.newsroom / "notes" / "unretained.txt").write_text("not admitted", encoding="utf-8")
        unretained = self.edit(framing=self.framing(evidence_refs=["notes/unretained.txt"]))
        self.assert_refused_whole("edit", unretained, "not retained evidence")

    def test_edit_request_with_an_article_may_replace_framing(self):
        self.to_disposing()
        replacement = self.framing(
            attraction="The working article's qualification now carries the story.",
            above_the_fold="The qualified finding appears before the reporting request.")
        requested = self.edit(
            decision="investigation_request", article=self.working_article(), framing=replacement,
            dispositions=[self.disposition(status="unresolved", reason="More reporting is needed.")])
        self.apply("edit", requested)
        self.assertEqual(self.dossier()["framing"], replacement)

    def test_framing_preflight_is_write_free_at_find_write_and_edit(self):
        from gazette.editorial import preflight_stage_outcome
        from gazette.publish import prepare_preview

        finding = self.find_outcome()
        before = _fingerprint(self.newsroom)
        preflight_stage_outcome(self.newsroom, self.record(), "find", finding)
        self.assertEqual(_fingerprint(self.newsroom), before)
        self.apply("find", finding)
        self.apply("commission", self.commission_outcome())
        self.apply("investigate", self.investigation())

        writing = self.writing()
        before = _fingerprint(self.newsroom)
        preflight_stage_outcome(self.newsroom, self.record(), "write", writing)
        self.assertEqual(_fingerprint(self.newsroom), before)
        self.apply("write", writing)
        prepare_preview(self.config())
        self.apply("challenge", self.challenge())

        editing = self.edit(framing=self.framing(
            attraction="The final limit is the page's most useful revelation.",
            above_the_fold="The final page leads with its evidentiary boundary."))
        before = _fingerprint(self.newsroom)
        preflight_stage_outcome(self.newsroom, self.record(), "edit", editing,
                                "https://gazette.example.invalid")
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_correction_requires_an_actually_changed_article(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        with self.assertRaisesRegex(EditorialValidationError, "final article is unchanged"):
            self.apply("edit", self.edit(dispositions=[self.disposition(status="corrected")]))

    def test_removal_requires_the_affected_claims_to_be_gone(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        with self.assertRaisesRegex(EditorialValidationError, "still affects claims"):
            self.apply("edit", self.edit(dispositions=[self.disposition(status="removed")]))

    def test_approval_requires_a_disposition_for_every_finding(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        with self.assertRaisesRegex(EditorialValidationError, "needs a disposition"):
            self.apply("edit", self.edit(dispositions=[]))
        # A nonmaterial challenge finding is accounted for too.
        with self.assertRaisesRegex(EditorialValidationError, "needs a disposition"):
            self.apply("edit", self.edit(editor_findings=[self.editor_finding()],
                                         dispositions=[self.disposition()]))

    def test_editor_findings_are_disposed_of_like_challenge_findings(self):
        self.to_disposing()
        record = self.apply("edit", self.edit(editor_findings=[self.editor_finding()]))
        dossier = self.dossier()
        self.assertEqual([item["id"] for item in dossier["editor_findings"]], ["editor-1"])
        self.assertEqual(dossier["editor_findings"][0]["article_ref"],
                         dossier["challenge"]["article_ref"])
        self.assertEqual({item["finding_id"] for item in dossier["dispositions"]},
                         {"challenge-1", "editor-1"})
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")

    def test_edit_request_keeps_the_working_article_and_returns_to_editing(self):
        self.to_disposing()
        challenged = self.record()["article_ref"]
        requested = self.apply("edit", self.edit(
            decision="investigation_request",
            editor_findings=[self.editor_finding()],
            dispositions=[self.disposition(status="unresolved",
                                           reason="The point needs reporting this dossier lacks."),
                          self.disposition("editor-1", status="unresolved",
                                           reason="The opening needs the same reporting.")]))
        self.assertEqual(requested["stage"], "investigating")
        self.assertEqual(requested["article_ref"], challenged)
        request = json.loads((self.newsroom / requested["investigation_request_ref"]).read_text())
        self.assertEqual(request["origin_stage"], "edit")
        notes = self.dossier()["edit_notes"]
        self.assertEqual([item["id"] for item in notes["editor_findings"]], ["editor-1"])

        record = self.apply("investigate", self.investigation())
        # Reporting returns to editing, not to writing: the article and the
        # challenge are still there, and the editor's own finding is carried.
        self.assertEqual(record["stage"], "disposing")
        self.assertEqual(record["article_ref"], challenged)
        self.assertIsNotNone(self.dossier()["challenge"])
        self.assertEqual([item["id"] for item in self.dossier()["edit_notes"]["editor_findings"]],
                         ["editor-1"])

        # Both findings, carried and challenged, must still be disposed of.
        with self.assertRaisesRegex(EditorialValidationError, "missing: editor-1"):
            self.apply("edit", self.edit(dispositions=[self.disposition()]))
        approved = self.apply("edit", self.edit(
            article=self.working_article(title="A narrower Commons observation"),
            dispositions=[self.disposition(status="corrected", reason="The claim is now narrower."),
                          self.disposition("editor-1", status="corrected",
                                           reason="The opening now states the scope first.")]))
        self.assertEqual(approved["editorial_outcome"]["kind"], "approved")

    def test_a_withdrawn_finding_must_be_repaired_before_approval(self):
        """The working article is revalidated when the editor next returns it."""
        self.to_disposing()
        self.apply("edit", self.edit(decision="investigation_request",
                                     dispositions=[self.disposition(
                                         status="unresolved", reason="It needs reporting.")]))
        replacement = self.finding("finding-2")
        self.apply("investigate", self.investigation(
            findings=[replacement],
            finding_changes=[{"prior_id": "finding-1", "replacement_ids": ["finding-2"],
                              "reason": "The original finding was restated from the same capture.",
                              "evidence_refs": [BASELINE]}],
            request_response=self.response(finding_ids=("finding-2",))))
        with self.assertRaisesRegex(EditorialValidationError, "unknown finding IDs: finding-1"):
            self.apply("edit", self.edit())
        repaired = self.working_article()
        repaired["claims"] = [{"id": "claim-1", "finding_ids": ["finding-2"], "material": True}]
        record = self.apply("edit", self.edit(
            article=repaired,
            dispositions=[self.disposition(status="corrected",
                                           reason="The claim now rests on the restated finding.")]))
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")

    def test_a_rendered_or_saved_candidate_cannot_publish(self):
        from gazette.editorial import prepare_stage_outcome, render_candidate
        from gazette.publish import PublicationError, prepare_publication

        self.to_disposing()
        outcome = self.edit(article=self.working_article(title="A rendered candidate"),
                            dispositions=[self.disposition(status="corrected", reason="Retitled.")])
        render_candidate(self.newsroom, self.record(), outcome, "https://gazette.example.invalid")
        with self.assertRaisesRegex(PublicationError, "approved"):
            prepare_publication(self.config())
        # Saving the outcome's artifacts is still not acceptance.
        before = self.record()
        prepare_stage_outcome(self.newsroom, before, "edit", outcome, "https://gazette.example.invalid")
        self.assertEqual(self.record(), before)
        with self.assertRaisesRegex(PublicationError, "approved"):
            prepare_publication(self.config())
        self.apply("edit", outcome)
        self.assertEqual(prepare_publication(self.config())["article_ref"], self.record()["article_ref"])

    def test_editor_findings_cannot_reuse_a_challenge_finding_id_or_unknown_claim(self):
        from gazette.editorial import EditorialValidationError

        self.to_disposing()
        with self.assertRaisesRegex(EditorialValidationError, "repeats an existing finding ID"):
            self.apply("edit", self.edit(editor_findings=[self.editor_finding("challenge-1")],
                                         dispositions=[self.disposition()]))
        with self.assertRaisesRegex(EditorialValidationError, "unknown ID"):
            self.apply("edit", self.edit(
                editor_findings=[self.editor_finding(affected_claim_ids=["claim-missing"])]))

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
                self.assertEqual(updated["editorial_contract"], 8)

    def test_settled_contract_7_history_is_continued_not_extended_in_place(self):
        from gazette.config import Config
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette.lifecycle import clean_commission
        from gazette.records import replace_record

        config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(self.temp.name),
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom)
        legacy = clean_commission(self.newsroom, self.apply("find", self.find_outcome("hold")))
        legacy["editorial_contract"] = 7
        replace_record(self.newsroom, legacy, legacy["revision"])
        before = (self.newsroom / "record.json").read_bytes()
        with self.assertRaisesRegex(CycleError, "--continue-from.*743f8c6"):
            run_editorial_cycle(config, "cycle-2")
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)

    def test_unfinished_contract_7_work_is_refused_without_agents(self):
        from gazette.config import Config
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette.records import read_record, replace_record

        config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(self.temp.name),
                        public_key="z6fixture", alias="Gazette", newsroom=self.newsroom)
        for stage, blocker in (("observed", None), ("investigating", None),
                               ("blocked", {"kind": "observation_failure", "reason": "seed unavailable"})):
            with self.subTest(stage=stage):
                legacy = read_record(self.newsroom)
                legacy.update(editorial_contract=7, stage=stage, blocker=blocker)
                replace_record(self.newsroom, legacy, legacy["revision"])
                before = (self.newsroom / "record.json").read_bytes()
                with patch("gazette.observe.capture_baseline") as capture:
                    with self.assertRaisesRegex(CycleError, "743f8c6"):
                        run_editorial_cycle(config, legacy["active_cycle"])
                    capture.assert_not_called()
                self.assertEqual((self.newsroom / "record.json").read_bytes(), before)

    def test_fresh_cycle_clears_working_refs_and_keeps_only_durable_history(self):
        from gazette.records import transition_to_cycle

        self.to_disposing()
        self.apply("edit", self.edit(decision="decline"))
        settled = self.record()
        self.assertIsInstance(settled["preview_ref"], str)
        fresh = transition_to_cycle(settled, "cycle-2")
        for key in ("preview_ref", "commission_ref", "investigation_request_ref", "dossier_ref", "article_ref"):
            self.assertIsNone(fresh[key], key)
        history = fresh["cycles"]["cycle-1"]
        # History records the result and the memory, never working pointers.
        for key in ("preview_ref", "commission_ref", "dossier_ref", "article_ref", "selection_ref",
                    "return_ref", "return_refs", "investigation_request_ref"):
            self.assertNotIn(key, history, key)
        self.assertEqual(history["editorial_outcome"]["kind"], "decline")
        self.assertEqual(history["active_story"], "commons-explained")
        self.assertEqual(history["editorial_contract"], 8)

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
