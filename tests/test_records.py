from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class RecordBehaviorTests(unittest.TestCase):
    """Breaks caught: stale writes, lock races, and cycle-ID bypasses."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_stale_record_revision_is_refused(self):
        from gazette.records import RecordConflict, create_newsroom, read_record, replace_record
        newsroom = self.root / "newsroom"
        create_newsroom(newsroom)
        record = read_record(newsroom)
        replace_record(newsroom, record, 0)
        with self.assertRaises(RecordConflict):
            replace_record(newsroom, record, 0)

    def test_held_lock_reports_in_flight_command(self):
        from gazette.records import LockBusy, create_newsroom, newsroom_lock
        newsroom = self.root / "newsroom"
        create_newsroom(newsroom)
        with newsroom_lock(newsroom):
            code = "from gazette.records import newsroom_lock; import sys; newsroom_lock(sys.argv[1]).__enter__()"
            result = subprocess.run([sys.executable, "-c", code, str(newsroom)], text=True, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("in-flight", result.stderr)

    def test_unfinished_or_stopped_record_refuses_new_cycle(self):
        from gazette.records import admission_reason
        record = {"active_cycle": "old", "baseline_ref": "baselines/old.json", "stage": "report", "run": {"ownership": "live"}, "publication": None}
        self.assertIn("ownership", admission_reason(record, "new"))
        record["run"] = None
        record["stop"] = {"effective": True}
        self.assertIn("stop", admission_reason(record, "new"))
        record["stop"] = None
        record["stage"] = "settled"
        self.assertIsNone(admission_reason(record, "new"))
        self.assertEqual(admission_reason(record, "old"), "reuse")

    def test_blocked_active_cycle_is_admitted_for_observation_retry(self):
        from gazette.records import admission_reason
        record = {"active_cycle": "cycle", "baseline_ref": "baselines/partial.json",
                  "stage": "blocked", "run": None, "stop": None, "publication": None}
        self.assertIsNone(admission_reason(record, "cycle"))

    def test_active_cycle_safety_conditions_still_refuse(self):
        from gazette.records import admission_reason
        for field, value, expected in (
            ("run", {"ownership": "live"}, "ownership"),
            ("stop", {"effective": True}, "stop"),
            ("publication", {"status": "unresolved"}, "publication"),
            ("publication", {"status": "pending"}, "publication"),
            ("publication", {"status": "uncertain"}, "publication"),
            ("publication", {"status": "blocked"}, "publication"),
        ):
            record = {"active_cycle": "cycle", "baseline_ref": "baselines/old.json",
                      "stage": "observed", "run": None, "stop": None, "publication": None}
            record[field] = value
            self.assertIn(expected, admission_reason(record, "cycle"))
