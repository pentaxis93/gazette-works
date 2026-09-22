"""New contracts preserve reader judgment without pretending to automate it."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from gazette.editorial import EditorialValidationError, save_reader_assessment
from gazette.records import create_newsroom
from tests.support.editorial import ContractFourNewsroom


class CompleteStoryContracts(ContractFourNewsroom, unittest.TestCase):
    def test_metadata_and_first_reader_assessment_are_exact_and_immutable(self):
        self.to_writing()
        writing = self.writing()
        writing["article"]["kind"] = "news"
        with self.assertRaisesRegex(EditorialValidationError, 'article.kind'):
            self.apply("write", writing)
        self.to_challenge()
        outcome = self.challenge(assessed=False)
        with self.assertRaisesRegex(EditorialValidationError, "reader_assessment_ref"):
            self.apply("challenge", outcome)
        value = {"opening_understanding": "An observation exists; the subject is unclear.",
                 "whole_story_understanding": "Only a summary, not a complete account.",
                 "unanswered_questions": "Why this project matters and what it enables.",
                 "detail_and_context": "Terms arrive before reasons to understand them."}
        ref = save_reader_assessment(self.newsroom, self.record(), value)
        original = (self.newsroom / ref).read_bytes()
        self.assertEqual(save_reader_assessment(self.newsroom, self.record(), value), ref)
        with self.assertRaisesRegex(EditorialValidationError, "immutable"):
            save_reader_assessment(self.newsroom, self.record(), value | {"opening_understanding": "Changed mind"})
        outcome["reader_assessment_ref"] = ref
        self.apply("challenge", outcome)
        edited = self.apply("edit", self.edit(decision="hold"))
        self.assertEqual(edited["editorial_outcome"]["kind"], "hold")
        self.assertEqual((self.newsroom / ref).read_bytes(), original)
        dossier = json.loads((self.newsroom / edited["dossier_ref"]).read_text())
        self.assertEqual(dossier["challenge"]["reader_assessment"]["ref"], ref)
        brief = json.loads((self.newsroom / edited["brief_ref"]).read_text())
        self.assertEqual(brief["coverage_context"], dossier["commission"]["coverage_context"])

    def test_challenge_rejects_incomplete_reader_assessment_written_outside_helper(self):
        self.to_challenge()
        record = self.record()
        ref = f"stories/{record['active_story']}/reader-assessments/{Path(record['article_ref']).name}"
        path = self.newsroom / ref
        path.parent.mkdir(parents=True)
        path.write_text(json.dumps({"schema_version": 1,
            "article": {"ref": record["article_ref"], "sha256": hashlib.sha256(
                (self.newsroom / record["article_ref"]).read_bytes()).hexdigest()},
            "intended_reader": "Developer new to this project"}))
        outcome = self.challenge(assessed=False)
        outcome["reader_assessment_ref"] = ref
        with self.assertRaisesRegex(EditorialValidationError, "reader_assessment"):
            self.apply("challenge", outcome)


class ObservationContextTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        create_newsroom(self.root)
        (self.root / "evidence/node").write_text('{"id":"seed"}')

    def tearDown(self):
        self.temp.cleanup()

    def baseline(self, name, time, *, usable=True, seed="https://seed.test", activity=None):
        value = {"usable": usable, "collection_started_at": time, "collection_ended_at": time,
                 "responses": [{"url": seed + "/api/v1/node", "status": 200, "evidence_ref": "evidence/node"}],
                 "repositories": {"project": {"seeded_membership": {"listing": True},
                     "head_observations": [{"ref": "main", "commit": "same"}],
                     "public_activity": activity or {}}}, "coverage_gaps": []}
        ref = f"baselines/{name}.json"
        (self.root / ref).write_text(json.dumps(value))
        return ref

    def test_initial_survey_does_not_invent_empty_prior_territory(self):
        from gazette.observe import selection_context
        current = self.baseline("current", "2026-09-20")
        result = selection_context(self.root, current)
        self.assertIsNone(result["previous"])
        self.assertEqual(result["mode"], "initial_survey")
        self.assertEqual(result["changes"][0]["membership"], "initially_observed")
        self.assertEqual(result["published_coverage"], [])

    def test_preceding_usable_same_source_with_gaps_and_non_git_activity(self):
        from gazette.observe import selection_context
        old = self.baseline("old", "2026-09-17", activity={"issues": {"complete": True, "responses": [{"sha256": "old"}]}})
        self.baseline("failed", "2026-09-18", usable=False)
        self.baseline("different-source", "2026-09-19", seed="https://elsewhere.test")
        current = self.baseline("current", "2026-09-20", activity={"issues": {"complete": True, "responses": [{"sha256": "new"}]}})
        result = selection_context(self.root, current)
        self.assertEqual(result["previous"]["ref"], old)
        change = result["changes"][0]
        self.assertEqual(change["heads"]["comparison"], "unchanged")
        self.assertEqual(change["public_activity"]["issues"]["comparison"], "changed")
        self.assertEqual(change["public_activity"]["patches"]["comparison"], "unavailable")

    def test_delivered_coverage_uses_receipt_html_digest_and_intent_article_digest(self):
        from gazette.observe import selection_context
        current = self.baseline("current", "2026-09-20")
        article_ref = "stories/old/articles/article.json"
        path = self.root / article_ref
        path.parent.mkdir(parents=True)
        path.write_text('{"title":"Earlier explanation"}')
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        publication = self.root / "publications/action-old"
        publication.mkdir()
        (publication / "intent.json").write_text(json.dumps({
            "article": {"ref": article_ref, "sha256": digest}, "release_id": "release-old",
            "manifest_sha256": "manifest", "article_path": "stories/old/index.html",
            "files": {"stories/old/index.html": "html-digest"}}))
        (publication / "receipt.json").write_text(json.dumps({
            "release_id": "release-old", "manifest_sha256": "manifest",
            "public": {"article_sha256": "html-digest"}}))
        result = selection_context(self.root, current)
        self.assertEqual(result["published_coverage"][0]["article"]["sha256"], digest)
