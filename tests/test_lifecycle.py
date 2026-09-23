"""Working material lives only as long as the commission that needs it."""

from __future__ import annotations

import json
import unittest
from pathlib import Path
from unittest.mock import patch

from gazette.lifecycle import (LifecycleError, abandon_commission, clean_commission, cleanup_reason,
                               pending_cleanup, settle_working_material)
from gazette.records import replace_record
from gazette.retention import is_durable
from tests.support.editorial import SOURCE, STORY, ContractNewsroom


class DurableKindTests(unittest.TestCase):
    def test_durable_kinds_are_exactly_the_material_that_outlives_a_commission(self):
        for reference in ("evidence/" + "a" * 64, f"stories/{STORY}/sources/note.json",
                          "selections/cycle-1/sources/note.json", "baselines/baseline.json", "contexts/cycle-1.json",
                          "publications/action-one/article.json",
                          "publications/action-one/support/evidence/" + "b" * 64):
            with self.subTest(durable=reference):
                self.assertTrue(is_durable(reference))
        for reference in (f"stories/{STORY}/revisions/1.json", f"stories/{STORY}/articles/x.json",
                          f"stories/{STORY}/assets/y.png", "previews/preview-x.json",
                          "returns/x.json", "assignments/00000001-edit.json", "coverage/x.json",
                          "beats/weforge/revisions/1.json", "selections/cycle-1.json",
                          "record.json", "evidence/short", "../escape", "", None):
            with self.subTest(working=reference):
                self.assertFalse(is_durable(reference))


class CleanupTests(ContractNewsroom, unittest.TestCase):
    def files(self, *directories: str) -> set[str]:
        found = set()
        for name in directories:
            root = self.newsroom / name
            found.update(path.relative_to(self.newsroom).as_posix()
                         for path in root.rglob("*") if path.is_file())
        return found

    def delivered(self, record: dict) -> dict:
        """Mark the approval delivered, as a verified publication does."""
        updated = dict(record)
        updated["publication"] = {"status": "delivered", "action_id": "action-one",
                                  "receipt_ref": "publications/action-one/receipt.json"}
        updated["delivery_ref"] = "publications/action-one/receipt.json"
        package = self.newsroom / "publications" / "action-one"
        package.mkdir(parents=True, exist_ok=True)
        (package / "article.json").write_bytes((self.newsroom / record["article_ref"]).read_bytes())
        (package / "receipt.json").write_text("{}")
        replace_record(self.newsroom, updated, record["revision"])
        return self.record()

    def test_cleanup_waits_for_delivery_then_removes_working_material(self):
        self.to_disposing()
        approved = self.apply("edit", self.edit())
        self.assertIsNone(cleanup_reason(approved))

        record = self.delivered(approved)
        self.assertEqual(cleanup_reason(record), "approved")
        cleaned = clean_commission(self.newsroom, record)

        self.assertEqual(cleaned["stage"], "settled")
        self.assertIsNone(cleaned["cleanup"])
        for key in ("dossier_ref", "article_ref", "preview_ref", "selection_ref", "commission_ref",
                    "return_ref"):
            self.assertIsNone(cleaned[key], key)
        self.assertEqual(cleaned["editorial_outcome"]["kind"], "approved")
        self.assertEqual(cleaned["cycles"]["cycle-1"],
                         {"stage": "settled", "story_id": STORY,
                          "outcome": cleaned["editorial_outcome"],
                          "delivery_ref": "publications/action-one/receipt.json"})
        # Working directories are emptied; memory, beats and the package remain.
        self.assertEqual(self.files("stories", "previews", "returns", "assignments", "selections"), set())
        self.assertTrue((self.newsroom / cleaned["baseline_ref"]).is_file())
        self.assertTrue((self.newsroom / cleaned["coverage_index_ref"]).is_file())
        self.assertTrue((self.newsroom / cleaned["beat_refs"]["weforge"]).is_file())
        self.assertTrue((self.newsroom / "publications/action-one/article.json").is_file())

    def test_cleanup_keeps_the_durable_files_current_beat_state_references(self):
        self.to_investigating()
        self.apply("investigate", self.investigation())
        lead = {"id": "later", "proposition": "A later explanation may be useful.", "kind": "explainer",
                "contained_by": None, "assumes": [], "why_not_now": "Not yet.", "refs": [SOURCE]}
        self.apply("write", self.writing())
        from gazette.publish import prepare_preview
        prepare_preview(self.config())
        self.apply("challenge", self.challenge())
        record = self.apply("edit", self.edit(
            decision="decline",
            beats={"weforge": self.beat_state(leads=[lead], revision_note="Keep the lead.")}))

        source_evidence = json.loads((self.newsroom / SOURCE).read_text())["evidence_ref"]
        cleaned = clean_commission(self.newsroom, record)

        self.assertEqual(cleaned["editorial_outcome"]["kind"], "decline")
        # A source descriptor a lead names survives, and so do its retained bytes.
        self.assertTrue((self.newsroom / SOURCE).is_file())
        self.assertTrue((self.newsroom / source_evidence).is_file())
        self.assertFalse((self.newsroom / "stories" / STORY / "revisions").exists())

    def test_cleanup_is_refused_while_anything_is_unresolved(self):
        self.to_disposing()
        approved = self.apply("edit", self.edit())
        for publication in ({"status": "pending"}, {"status": "uncertain"}, {"status": "blocked"}):
            with self.subTest(publication=publication["status"]):
                record = dict(approved)
                record["publication"] = publication
                self.assertIsNone(cleanup_reason(record))
        pending = dict(approved)
        pending["invocation"] = {"stage": "edit", "dir": "invocations/x", "revision": approved["revision"]}
        pending["publication"] = {"status": "delivered"}
        self.assertIsNone(cleanup_reason(pending))
        blocked = dict(approved)
        blocked["stage"] = "blocked"
        self.assertIsNone(cleanup_reason(blocked))
        with self.assertRaisesRegex(LifecycleError, "cannot be removed yet"):
            clean_commission(self.newsroom, approved)

    def test_interrupted_cleanup_resumes_from_its_marker(self):
        self.to_disposing()
        record = self.delivered(self.apply("edit", self.edit()))
        with patch("gazette.lifecycle._remove_working_material",
                   side_effect=OSError("stopped between deletions")):
            with self.assertRaises(OSError):
                clean_commission(self.newsroom, record)
        interrupted = self.record()
        self.assertEqual(pending_cleanup(interrupted), "cycle-1")
        self.assertIsNone(interrupted["article_ref"])
        # Any later command finishes the owed cleanup, and repeating is harmless.
        finished = settle_working_material(self.newsroom, interrupted)
        self.assertIsNone(pending_cleanup(finished))
        self.assertEqual(self.files("stories", "previews", "returns"), set())
        self.assertEqual(settle_working_material(self.newsroom, finished), finished)

    def test_the_publication_package_reads_on_its_own_after_cleanup(self):
        """A published page carries its account and its support, not a dossier pointer."""
        from gazette.publish import prepare_publication

        self.to_disposing()
        record = self.apply("edit", self.edit())
        self.approved_dossier = self.dossier()
        prepared = prepare_publication(self.config())
        receipt_ref = f"publications/{prepared['action_id']}/receipt.json"
        updated = dict(record)
        updated["publication"] = {"status": "delivered", "action_id": prepared["action_id"],
                                  "receipt_ref": receipt_ref}
        updated["delivery_ref"] = receipt_ref
        (self.newsroom / receipt_ref).write_text("{}")
        replace_record(self.newsroom, updated, record["revision"])
        clean_commission(self.newsroom, self.record())
        self.assertEqual(self.files("stories"), set())

        package_ref = Path(prepared["package"]["publication"]["ref"])
        package = json.loads((self.newsroom / package_ref).read_text())
        self.assertEqual((package["story_id"], package["beat"], package["cycle_id"]),
                         (STORY, "weforge", "cycle-1"))
        self.assertTrue(package["source_findings"])
        self.assertTrue(package["commission"]["question"])
        self.assertNotIn('"framing"', json.dumps(package, sort_keys=True))
        self.assertIn(SOURCE, package["support"])
        admitted = {entry["ref"] for entry in self.approved_dossier["retained_evidence"]}
        self.assertEqual(set(package["support"]), admitted)
        for original, entry in package["support"].items():
            payload = self.newsroom / package_ref.parent / entry["path"]
            self.assertTrue(payload.is_file(), entry["path"])
            self.assertNotIn(b'"framing"', payload.read_bytes(), entry["path"])
        article = json.loads((self.newsroom / prepared["package"]["article"]["ref"]).read_text())
        self.assertEqual(article["title"], "A bounded Commons observation")

    def test_support_changed_after_approval_is_refused_before_packaging(self):
        from gazette.publish import PublicationError, prepare_publication

        self.to_disposing()
        self.apply("edit", self.edit())
        descriptor = json.loads((self.newsroom / SOURCE).read_text())
        descriptor["origin"] = "a substituted origin"
        (self.newsroom / SOURCE).write_text(json.dumps(descriptor))
        with self.assertRaisesRegex(PublicationError, "changed after it was admitted"):
            prepare_publication(self.config())
        self.assertFalse((self.newsroom / "publications").exists()
                         and any((self.newsroom / "publications").rglob("intent.json")))

    def test_cleanup_keeps_what_a_beat_cited_baseline_is_read_through(self):
        import hashlib

        self.to_disposing()
        body = b'{"id": "older-node"}'
        evidence = "evidence/" + hashlib.sha256(body).hexdigest()
        (self.newsroom / evidence).write_bytes(body)
        (self.newsroom / "baselines" / "older.json").write_text(json.dumps({
            "schema_version": 1, "usable": False, "collection_ended_at": "2000-01-01T00:00:00+00:00",
            "responses": [{"url": "https://seed.example/api/v1/node", "status": 200,
                           "evidence_ref": evidence}]}))
        lead = {"id": "older", "proposition": "An earlier observation may matter later.", "kind": "news",
                "contained_by": None, "assumes": [], "why_not_now": "Not yet.",
                "refs": ["baselines/older.json"]}
        record = self.apply("edit", self.edit(
            decision="decline", beats={"weforge": self.beat_state(leads=[lead], revision_note="Keep it.")}))
        clean_commission(self.newsroom, record)
        self.assertTrue((self.newsroom / "baselines" / "older.json").is_file())
        self.assertTrue((self.newsroom / evidence).is_file())

    def test_earlier_contract_history_is_never_cleaned(self):
        self.to_disposing()
        record = self.delivered(self.apply("edit", self.edit()))
        legacy = dict(record)
        legacy["editorial_contract"] = 6
        replace_record(self.newsroom, legacy, record["revision"])
        before = {path: path.read_bytes() for path in self.newsroom.rglob("*") if path.is_file()}
        self.assertEqual(settle_working_material(self.newsroom, self.record()), self.record())
        self.assertEqual({path: path.read_bytes() for path in self.newsroom.rglob("*") if path.is_file()},
                         before)

    def test_continuation_refuses_a_source_that_still_owes_cleanup(self):
        from gazette.continuation import source_settlement_reason

        self.to_disposing()
        record = self.apply("edit", self.edit(decision="decline"))
        self.assertRegex(source_settlement_reason(record), "finish cleanup")
        self.assertIsNone(source_settlement_reason(clean_commission(self.newsroom, record)))

    def test_coverage_index_reads_a_package_after_its_story_material_is_gone(self):
        import shutil

        from gazette.coverage import build_coverage_index

        self.to_disposing()
        self.apply("edit", self.edit())
        delivery = self.prepared_delivery()
        shutil.rmtree(self.newsroom / "stories")

        index = build_coverage_index(self.newsroom, {"delivery_ref": delivery})

        self.assertEqual([entry["story_id"] for entry in index["entries"]], [STORY])
        self.assertEqual(index["entries"][0]["beat"], "weforge")
        self.assertNotIn("dossier", index["entries"][0])

    def prepared_delivery(self) -> str:
        """Write the intent and receipt a verified delivery leaves, without a target."""
        import hashlib

        from gazette.publish import prepare_publication, _intent
        from gazette.records import write_immutable_json

        prepared = prepare_publication(self.config())
        intent = _intent(prepared, self.config(), {"initialized": True, "current": None})
        action = prepared["action_id"]
        write_immutable_json(self.newsroom, f"publications/{action}/intent.json", intent)
        intent_bytes = (self.newsroom / f"publications/{action}/intent.json").read_bytes()
        write_immutable_json(self.newsroom, f"publications/{action}/receipt.json", {
            "schema_version": 1, "action_id": action, "release_id": prepared["release_id"],
            "manifest_sha256": prepared["manifest_sha256"], "target": {"current": prepared["release_id"]},
            "verified_at": "2026-09-23T12:00:00+00:00",
            "intent": {"ref": f"publications/{action}/intent.json",
                       "sha256": hashlib.sha256(intent_bytes).hexdigest()},
            "public": {"manifest_sha256": prepared["manifest_sha256"],
                       "article_sha256": prepared["files"][prepared["article_path"]]},
        })
        return f"publications/{action}/receipt.json"


class AbandonTests(ContractNewsroom, unittest.TestCase):
    def test_abandonment_settles_the_commission_and_removes_its_material(self):
        self.to_disposing()
        record = abandon_commission(self.config(), "cycle-1", "The subject stopped being worth explaining.")
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"],
                         {"kind": "abandoned", "reason": "The subject stopped being worth explaining."})
        self.assertIsNone(record["article_ref"])
        self.assertIsNone(record["cleanup"])
        self.assertFalse(any((self.newsroom / "previews").rglob("*.json")))
        self.assertTrue((self.newsroom / record["beat_refs"]["weforge"]).is_file())

    def test_abandonment_refuses_unsettled_invocations_and_undelivered_approvals(self):
        self.to_disposing()
        record = self.record()
        pending = dict(record)
        pending["invocation"] = {"stage": "edit", "dir": "invocations/pending",
                                 "revision": record["revision"] + 1}
        (self.newsroom / "invocations" / "pending").mkdir(parents=True)
        replace_record(self.newsroom, pending, record["revision"])
        with self.assertRaisesRegex(LifecycleError, "unsettled stage invocation"):
            abandon_commission(self.config(), "cycle-1", "No longer useful.")

        record = self.record()
        approved = dict(record)
        approved.update({"invocation": None, "stage": "settled",
                         "editorial_outcome": {"kind": "approved", "article_ref": record["article_ref"]}})
        replace_record(self.newsroom, approved, record["revision"])
        with self.assertRaisesRegex(LifecycleError, "already settled"):
            abandon_commission(self.config(), "cycle-1", "No longer useful.")

    def test_abandonment_refuses_earlier_contract_work_unchanged(self):
        for stage, blocker in (("investigating", None),
                               ("blocked", {"kind": "observation_failure", "reason": "seed unavailable"})):
            with self.subTest(stage=stage):
                record = self.record()
                record.update(editorial_contract=7, stage=stage, blocker=blocker,
                              invocation={"dir": "invocations/legacy", "revision": record["revision"] + 1})
                replace_record(self.newsroom, record, record["revision"])
                before = (self.newsroom / "record.json").read_bytes()
                with patch("gazette.agents.invocation_liveness", return_value="running") as liveness:
                    with self.assertRaisesRegex(LifecycleError, "contract 7.*743f8c6"):
                        abandon_commission(self.config(), "cycle-1", "No longer useful.")
                    liveness.assert_not_called()
                self.assertEqual((self.newsroom / "record.json").read_bytes(), before)

    def test_abandonment_refuses_another_cycle_an_unresolved_publication_and_no_reason(self):
        self.to_disposing()
        with self.assertRaisesRegex(LifecycleError, "not this newsroom's active cycle"):
            abandon_commission(self.config(), "cycle-2", "No longer useful.")
        with self.assertRaisesRegex(LifecycleError, "substantive reason"):
            abandon_commission(self.config(), "cycle-1", "  ")
        record = self.record()
        blocked = dict(record)
        blocked["publication"] = {"status": "uncertain"}
        replace_record(self.newsroom, blocked, record["revision"])
        with self.assertRaisesRegex(LifecycleError, "publication action is unresolved"):
            abandon_commission(self.config(), "cycle-1", "No longer useful.")

    def test_a_blocked_commission_can_be_abandoned_deliberately(self):
        self.to_disposing()
        record = self.record()
        blocked = dict(record)
        blocked.update({"stage": "blocked", "blocker": {"kind": "agent_failure", "stage": "edit",
                                                        "reason": "the agent exited"}})
        replace_record(self.newsroom, blocked, record["revision"])
        settled = abandon_commission(self.config(), "cycle-1", "The blocker is not worth clearing.")
        self.assertEqual(settled["editorial_outcome"]["kind"], "abandoned")
        self.assertIsNone(settled["blocker"])


class AdmissionTests(ContractNewsroom, unittest.TestCase):
    def test_a_new_cycle_completes_an_owed_cleanup_before_observing(self):
        from gazette.cycle import run_editorial_cycle

        self.to_disposing()
        record = self.apply("edit", self.edit(decision="decline"))
        self.assertIsNotNone(cleanup_reason(record))
        config = self.config()
        captured = []

        def capture(_config, newsroom):
            reference = "baselines/next.json"
            (newsroom / reference).write_text(json.dumps({
                "schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": []}))
            captured.append(reference)
            # Cleanup ran before this cycle's own observation was captured.
            self.assertFalse([path for path in (newsroom / "previews").rglob("*") if path.is_file()])
            return reference, {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=capture):
            self.assertEqual(run_editorial_cycle(config, "cycle-2"), 4)
        self.assertEqual(captured, ["baselines/next.json"])
        current = self.record()
        self.assertEqual(current["active_cycle"], "cycle-2")
        self.assertIsNone(current["cleanup"])
        self.assertEqual(self.files_under("stories"), set())

    def files_under(self, name: str) -> set[str]:
        root = self.newsroom / name
        return {path.relative_to(self.newsroom).as_posix() for path in root.rglob("*") if path.is_file()}

    def test_a_settled_decline_is_cleaned_by_its_own_cycle_command(self):
        from gazette.cycle import run_editorial_cycle

        self.to_disposing()
        self.apply("edit", self.edit(decision="decline"))
        # Re-running the same cycle reuses the settled record and finishes cleanup.
        self.assertEqual(run_editorial_cycle(self.config(), "cycle-1"), 0)
        self.assertEqual(self.files_under("stories"), set())
        self.assertIsNone(self.record()["dossier_ref"])


if __name__ == "__main__":
    unittest.main()
