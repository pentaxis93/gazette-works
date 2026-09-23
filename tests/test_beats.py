from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from gazette.beats import BEAT_STATE_LIMIT, beat_revision_ref, validate_beat_state
from gazette.editorial import EditorialValidationError, _Pending
from gazette.records import create_newsroom


class BeatStateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.newsroom = Path(self.temp.name)
        create_newsroom(self.newsroom)
        (self.newsroom / "baselines" / "baseline.json").write_text("{}\n", encoding="utf-8")

    def tearDown(self):
        self.temp.cleanup()

    def state(self, **overrides):
        value = {
            "scope": "The WeForge project and its surrounding ecosystem.",
            "status": "active",
            "revision_note": "Established the initial beat state.",
            "orientation": [{
                "id": "orientation", "statement": "WeForge is the subject of this beat.",
                "refs": ["baselines/baseline.json"], "established_by": ["delivered"],
            }],
            "baselines": [{
                "id": "baseline", "statement": "One repository is currently observed.",
                "as_of": "2026-09-23", "refs": ["baselines/baseline.json"],
            }],
            "trajectories": [{
                "id": "trajectory", "statement": "The project is accumulating components.",
                "stories": ["published"], "refs": [],
            }],
            "threads": [{
                "id": "thread", "statement": "A protocol proposal remains open.",
                "why_it_matters": "It may change collaboration.",
                "condition": "The proposal is adopted or rejected.",
                "refs": [], "stories": ["published"],
            }],
            "leads": [{
                "id": "lead", "proposition": "The protocol changes who may decide.",
                "kind": "explainer", "contained_by": None,
                "assumes": [{"concept": "WeForge", "established_by": ["delivered"]}],
                "why_not_now": "The protocol remains unsettled.",
                "refs": ["baselines/baseline.json"],
            }],
        }
        value.update(overrides)
        return value

    def validate(self, pending: _Pending, supplied, *, beat_id="weforge", predecessor=None):
        return validate_beat_state(
            pending,
            beat_id,
            supplied,
            delivered={"delivered"},
            known_stories={"delivered", "published"},
            updated_by="find",
            cycle_id="cycle-one",
            predecessor_ref=predecessor,
        )

    def assert_refused_unchanged(self, pending, supplied, pattern=None, *, beat_id="weforge"):
        before = dict(pending.files)
        context = self.assertRaisesRegex(EditorialValidationError, pattern) if pattern else self.assertRaises(
            EditorialValidationError
        )
        with context:
            self.validate(pending, supplied, beat_id=beat_id)
        self.assertEqual(pending.files, before)

    def test_valid_state_stages_full_first_revision(self):
        pending = _Pending(self.newsroom)

        reference = self.validate(pending, self.state())

        self.assertEqual(reference, "beats/weforge/revisions/1.json")
        self.assertEqual(beat_revision_ref("weforge", 1), reference)
        document = json.loads(pending.files[reference])
        self.assertEqual(document["schema_version"], 1)
        self.assertEqual(document["beat"], "weforge")
        self.assertEqual(document["revision"], 1)
        self.assertIsNone(document["predecessor"])
        self.assertEqual(document["updated_by"], "find")
        self.assertEqual(document["cycle_id"], "cycle-one")

    def test_predecessor_advances_revision_and_is_named(self):
        first = _Pending(self.newsroom)
        predecessor = self.validate(first, self.state())
        first.commit()
        second = _Pending(self.newsroom)

        reference = self.validate(second, self.state(revision_note="Refined the beat."), predecessor=predecessor)

        self.assertEqual(reference, "beats/weforge/revisions/2.json")
        document = json.loads(second.files[reference])
        self.assertEqual(document["revision"], 2)
        self.assertEqual(document["predecessor"], predecessor)

    def test_refs_can_name_a_durable_artifact_staged_by_the_same_return(self):
        pending = _Pending(self.newsroom)
        digest = "a" * 64
        pending.add(f"evidence/{digest}", b"new evidence\n")
        orientation = self.state()["orientation"]
        orientation[0]["refs"] = [f"evidence/{digest}"]

        reference = self.validate(pending, self.state(orientation=orientation))

        self.assertIn(reference, pending.files)

    def test_refs_to_working_material_are_refused(self):
        """Beat memory outlives its commission, so it may not name what cleanup removes."""
        pending = _Pending(self.newsroom)
        working = "stories/published/revisions/1.json"
        (self.newsroom / working).parent.mkdir(parents=True, exist_ok=True)
        (self.newsroom / working).write_text("{}\n", encoding="utf-8")
        for section, entry in (
            ("orientation", {"id": "o", "statement": "s", "refs": [working], "established_by": []}),
            ("baselines", {"id": "b", "statement": "s", "as_of": "2026-09-23", "refs": [working]}),
            ("leads", {"id": "l", "proposition": "p", "kind": "news", "contained_by": None,
                       "assumes": [], "why_not_now": "n", "refs": [working]}),
        ):
            with self.subTest(section=section):
                self.assert_refused_unchanged(pending, self.state(**{section: [entry]}),
                                              "not durable beat evidence")

    def test_predecessor_revision_needs_no_predecessor_file(self):
        """Older beat revisions are removed with the commission that wrote them."""
        pending = _Pending(self.newsroom)

        reference = self.validate(pending, self.state(), predecessor="beats/weforge/revisions/4.json")

        self.assertEqual(reference, "beats/weforge/revisions/5.json")
        self.assertEqual(json.loads(pending.files[reference])["predecessor"],
                         "beats/weforge/revisions/4.json")

    def test_duplicate_ids_and_entries_without_support_are_refused_atomically(self):
        pending = _Pending(self.newsroom)
        thread = self.state()["threads"][0]
        invalid_states = (
            (self.state(threads=[thread, dict(thread)]), "duplicate"),
            (self.state(orientation=[{
                "id": "empty", "statement": "Unsupported.", "refs": [], "established_by": [],
            }]), "orientation"),
            (self.state(leads=[{
                "id": "lead", "proposition": "Unsupported lead.", "kind": "news",
                "contained_by": None, "assumes": [], "why_not_now": "Not yet.", "refs": [],
            }]), "refs"),
        )
        for supplied, pattern in invalid_states:
            with self.subTest(pattern=pattern):
                self.assert_refused_unchanged(pending, supplied, pattern)

    def test_undelivered_establishment_and_missing_story_are_refused_atomically(self):
        pending = _Pending(self.newsroom)
        orientation = self.state()["orientation"]
        orientation[0]["established_by"] = ["never-delivered"]
        self.assert_refused_unchanged(
            pending, self.state(orientation=orientation), "never-delivered",
        )

        trajectories = self.state()["trajectories"]
        trajectories[0]["stories"] = ["no-such-story"]
        self.assert_refused_unchanged(
            pending, self.state(trajectories=trajectories), "no-such-story",
        )

    def test_bad_shape_status_size_and_beat_id_are_refused_atomically(self):
        pending = _Pending(self.newsroom)
        invalid_states = (
            (self.state(undefined=[]), "undefined"),
            (self.state(status="archived"), "status"),
            (self.state(scope="x" * 70_000), str(BEAT_STATE_LIMIT)),
        )
        for supplied, pattern in invalid_states:
            with self.subTest(pattern=pattern):
                self.assert_refused_unchanged(pending, supplied, pattern)
        self.assert_refused_unchanged(pending, self.state(), "identifier", beat_id="not/a/beat")


if __name__ == "__main__":
    unittest.main()
