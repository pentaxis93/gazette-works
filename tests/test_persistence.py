"""Acceptance validates completely before writing, then commits through one atomic writer."""

from __future__ import annotations

import json
import os
import unittest
from pathlib import Path
from unittest.mock import patch

from gazette.editorial import EditorialValidationError
from tests.support.editorial import BASELINE, ContractNewsroom, source
from tests.test_agent_boundary import _fingerprint


class ImmutableWriterTests(unittest.TestCase):
    def setUp(self):
        import tempfile

        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_one_writer_publishes_complete_bytes_once(self):
        from gazette.records import RecordConflict, write_immutable_artifact

        # A write interrupted before publication leaves only a temporary sibling.
        (self.root / "returns").mkdir()
        (self.root / "returns" / ".a.json.x1y2.tmp").write_bytes(b"{\"partial")
        self.assertEqual(write_immutable_artifact(self.root, "returns/a.json", b"{}\n"), "returns/a.json")
        self.assertEqual((self.root / "returns" / "a.json").read_bytes(), b"{}\n")
        self.assertEqual(write_immutable_artifact(self.root, "returns/a.json", b"{}\n"), "returns/a.json")
        with self.assertRaisesRegex(RecordConflict, "collision"):
            write_immutable_artifact(self.root, "returns/a.json", b"[]\n")
        self.assertEqual((self.root / "returns" / "a.json").read_bytes(), b"{}\n")
        with patch("gazette.records.os.link", side_effect=OSError("stopped before publication")):
            with self.assertRaises(OSError):
                write_immutable_artifact(self.root, "stories/s/new.json", b"{}\n")
        self.assertFalse((self.root / "stories" / "s" / "new.json").exists())
        self.assertEqual([p.name for p in (self.root / "stories" / "s").iterdir()], [])
        (self.root / "linked").symlink_to(self.root / "returns")
        with self.assertRaisesRegex(RecordConflict, "symlink"):
            write_immutable_artifact(self.root, "linked/b.json", b"{}\n")

    def test_replay_of_an_unsynced_artifact_syncs_its_directories(self):
        from gazette import records

        # Stop after the complete file is linked but before any directory is synced.
        with patch.object(records, "_fsync_directory", side_effect=OSError("stopped before sync")):
            with self.assertRaises(OSError):
                records.write_immutable_artifact(self.root, "stories/s/revisions/1.json", b"{}\n")
        self.assertEqual((self.root / "stories/s/revisions/1.json").read_bytes(), b"{}\n")
        synced = []
        with patch.object(records, "_fsync_directory", side_effect=synced.append):
            records.write_immutable_artifact(self.root, "stories/s/revisions/1.json", b"{}\n")
        self.assertEqual(synced, [self.root / "stories/s/revisions", self.root / "stories/s",
                                  self.root / "stories", self.root])


class ValidateFirstTests(ContractNewsroom, unittest.TestCase):
    def assert_nothing_written(self, stage: str, outcome: dict, message: str):
        before = _fingerprint(self.newsroom)
        with self.assertRaisesRegex(EditorialValidationError, message):
            self.apply(stage, outcome)
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_invalid_outcomes_at_every_stage_leave_no_new_artifacts(self):
        finding = self.find_outcome()
        finding["brief"] = {}
        self.assert_nothing_written("find", finding, "undefined field.*brief")
        self.apply("find", self.find_outcome())

        commission = self.commission_outcome()
        commission["sources"] = [source()]
        del commission["commission"]["kind"]
        self.assert_nothing_written("commission", commission, "missing required field.*kind")
        self.apply("commission", self.commission_outcome())

        unrequested = {"request": {"ref": BASELINE, "sha256": "0" * 64}, "items": []}
        self.assert_nothing_written("investigate", self.investigation(request_response=unrequested), "must be null")
        self.apply("investigate", self.investigation())

        from tests.test_gaz3_preview import _png
        import base64
        writing = self.writing(assets=[{"id": "figure", "body_base64": base64.b64encode(_png()).decode()}])
        writing["article"]["claims"][0]["finding_ids"] = ["finding-9"]
        self.assert_nothing_written("write", writing, "unknown finding IDs")
        self.to_challenge()

        challenge = self.challenge()
        challenge["findings"][0]["affected_claim_ids"] = ["claim-9"]
        self.assert_nothing_written("challenge", challenge, "unknown article claim")
        challenge["findings"][0]["affected_claim_ids"] = ["claim-1"]
        self.apply("challenge", challenge)

        edit = self.edit(dispositions=[])
        edit["brief"] = {"questions": [{"id": "later", "question": "What changed?", "why_it_matters": "Readers.",
                                        "evidence": [BASELINE], "hypotheses": [], "revisit_condition": "New data."}]}
        self.assert_nothing_written("edit", edit, "every material challenge finding")

    def test_interrupted_commit_replays_once_at_every_stage(self):
        from gazette import editorial
        from gazette.records import write_immutable_artifact

        def outcomes():
            yield "find", self.find_outcome
            yield "commission", self.commission_outcome
            yield "investigate", self.investigation
            yield "write", self.writing
            yield "challenge", self.challenge
            yield "edit", self.edit

        for stage, build in outcomes():
            with self.subTest(stage=stage):
                if stage == "challenge":
                    from gazette.publish import prepare_preview
                    prepare_preview(self.config())
                outcome = build()
                before = self.record()
                _next, pending = editorial._plan_stage_outcome(self.newsroom, before, stage, outcome)
                expected = set(_fingerprint(self.newsroom)) | set(pending.files)
                self.assertGreater(len(pending.files), 1)
                calls = []

                def fail_after_first(newsroom, reference, payload):
                    if calls:
                        raise OSError("stopped between artifact writes")
                    calls.append(reference)
                    return write_immutable_artifact(newsroom, reference, payload)

                with patch.object(editorial, "write_immutable_artifact", side_effect=fail_after_first):
                    with self.assertRaises(OSError):
                        self.apply(stage, outcome)
                self.assertEqual(self.record(), before)
                with patch.object(editorial, "_write_record", side_effect=OSError("stopped before the root")):
                    with self.assertRaises(OSError):
                        self.apply(stage, outcome)
                self.assertEqual(self.record(), before)
                self.assertEqual(set(_fingerprint(self.newsroom)), expected)

                record = self.apply(stage, outcome)
                self.assertEqual(record["revision"], before["revision"] + 1)
                self.assertEqual(set(_fingerprint(self.newsroom)), expected)
                for reference, payload in pending.files.items():
                    self.assertEqual((self.newsroom / reference).read_bytes(), payload)
                self.assertFalse([p for p in self.newsroom.rglob("*.tmp") if ".git" not in p.parts])
                with self.assertRaises(EditorialValidationError):
                    self.apply(stage, outcome)
        self.assertEqual(self.record()["editorial_outcome"]["kind"], "approved")


if __name__ == "__main__":
    unittest.main()
