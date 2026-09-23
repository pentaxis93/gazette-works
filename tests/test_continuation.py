from __future__ import annotations

import json
import hashlib
import tempfile
import unittest
from pathlib import Path


class ContinuationTests(unittest.TestCase):
    def setUp(self):
        from gazette.config import Config
        from gazette.records import create_newsroom, read_record, replace_record

        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.source = self.root / "settled-newsroom"
        self.destination = self.root / "continued-newsroom"
        create_newsroom(self.source)
        (self.source / "evidence" / "proof").write_bytes(b"original evidence")
        (self.source / "baselines" / "old.json").write_text(json.dumps({
            "schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": [],
        }))
        (self.source / "briefs" / "1.json").write_text('{"revision": 1}')
        source_object = self.source / "sources" / "rad:z6source" / "objects" / "object"
        source_object.parent.mkdir(parents=True)
        source_object.write_bytes(b"independent git object bytes")
        (self.source / "stories" / "old" / "articles").mkdir(parents=True)
        (self.source / "stories" / "old" / "articles" / "1.json").write_text('{"title": "old"}')
        dossier_ref = "stories/old/revisions/1.json"
        (self.source / dossier_ref).parent.mkdir(parents=True, exist_ok=True)
        (self.source / dossier_ref).write_text(json.dumps({
            "cycle_id": "old-cycle", "story": {"beat": "weforge"},
        }))
        publication = self.source / "publications" / "old"
        (publication / "release" / "stories" / "old").mkdir(parents=True)
        article_html = b"<h1>Old</h1>"
        (publication / "release" / "stories" / "old" / "index.html").write_bytes(article_html)
        manifest = {"release_id": "old-release", "article": "stories/old/index.html",
                    "files": {"stories/old/index.html": hashlib.sha256(article_html).hexdigest()}}
        manifest_bytes = (json.dumps(manifest, sort_keys=True, separators=(",", ":")) + "\n").encode()
        (publication / "release" / "release.json").write_bytes(manifest_bytes)
        article_ref = "stories/old/articles/1.json"
        article_digest = hashlib.sha256((self.source / article_ref).read_bytes()).hexdigest()
        (publication / "intent.json").write_text(json.dumps({
            "action_id": "old", "release_id": "old-release", "article": {"ref": article_ref, "sha256": article_digest},
            "dossier": {"ref": dossier_ref, "sha256": hashlib.sha256(
                (self.source / dossier_ref).read_bytes()).hexdigest()},
            "article_path": "stories/old/index.html", "predecessor_receipt_ref": None,
            "manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(), "files": manifest["files"],
        }))
        (publication / "receipt.json").write_text(json.dumps({
            "action_id": "old", "release_id": "old-release",
            "manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(), "public": {"manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(), "article_sha256": hashlib.sha256(article_html).hexdigest()},
        }))
        (self.source / "practices").mkdir()
        (self.source / "practices" / "legacy.md").write_text("legacy practice")
        runtime = self.source / ".gazette-runtime" / "gazette"
        runtime.mkdir(parents=True)
        (runtime / "legacy.py").write_text("# legacy runtime")
        record = read_record(self.source)
        record.update({
            "active_cycle": "old-cycle", "stage": "settled", "baseline_ref": "baselines/old.json",
            "brief_ref": "briefs/1.json", "article_ref": article_ref,
            "editorial_outcome": {"kind": "hold"}, "delivery_ref": "publications/old/receipt.json",
            "publication": {"status": "delivered", "receipt_ref": "publications/old/receipt.json", "intent_ref": "publications/old/intent.json"},
            "cycles": {"old-cycle": {"stage": "settled", "baseline_ref": "baselines/old.json"}},
        })
        replace_record(self.source, record, record["revision"])
        self.config = Config(seed_url="https://seed.invalid", node_id="node", rad_home=self.root,
                             public_key="key", alias="Gazette", newsroom=self.destination)

    def tearDown(self):
        self.temp.cleanup()

    def test_import_is_independent_repeatable_and_has_fresh_authority(self):
        from gazette.continuation import continue_newsroom
        from gazette.records import read_record

        source_revision = read_record(self.source)["revision"]
        imported = continue_newsroom(self.config, self.source, "next-cycle")
        self.assertEqual(imported["revision"], source_revision + 1)
        self.assertEqual(imported["active_cycle"], "next-cycle")
        self.assertEqual(imported["stage"], "idle")
        self.assertEqual(imported["brief_ref"], "briefs/1.json")
        self.assertEqual(imported["delivery_ref"], "publications/old/receipt.json")
        self.assertIsNone(imported["publication"])
        self.assertIsNone(imported["editorial_outcome"])
        self.assertIsNone(imported["run"])
        self.assertEqual(imported["editorial_contract"], 6)
        self.assertEqual(imported["cycles"]["old-cycle"]["article_ref"], "stories/old/articles/1.json")
        self.assertEqual(imported["cycles"]["next-cycle"]["stage"], "idle")
        copied = self.destination / "sources" / "rad:z6source" / "objects" / "object"
        original = self.source / "sources" / "rad:z6source" / "objects" / "object"
        self.assertEqual(copied.read_bytes(), original.read_bytes())
        self.assertNotEqual(copied.stat().st_ino, original.stat().st_ino)
        archive = self.destination / imported["continuation"]["archive_ref"]
        self.assertTrue(archive.is_file())
        self.assertTrue((archive.parent / "practices" / "legacy.md").is_file())
        self.assertFalse((self.destination / "practices").exists())
        before = (self.destination / "record.json").read_bytes()
        self.assertEqual(continue_newsroom(self.config, self.source, "next-cycle"), imported)
        self.assertEqual((self.destination / "record.json").read_bytes(), before)

    def test_settled_contract_three_history_continues_under_the_current_contract(self):
        from gazette.continuation import continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record.update(editorial_contract=3, preview_ref="previews/old.json", dossier_ref="stories/old/revisions/3.json")
        replace_record(self.source, record, record["revision"])
        imported = continue_newsroom(self.config, self.source, "next-cycle")
        self.assertEqual(imported["editorial_contract"], 6)
        for key in ("preview_ref", "dossier_ref", "commission_ref", "investigation_request_ref"):
            self.assertIsNone(imported[key], key)
        history = imported["cycles"]["old-cycle"]
        self.assertEqual((history["editorial_contract"], history["preview_ref"]), (3, "previews/old.json"))

    def test_continued_legacy_newsroom_offers_brief_to_first_find(self):
        from unittest.mock import patch
        from gazette.continuation import continue_newsroom
        from gazette.cycle import _capture_new_cycle_baseline, prepare_stage
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record["editorial_contract"] = 5
        record.pop("beat_refs", None)
        replace_record(self.source, record, record["revision"])
        imported = continue_newsroom(self.config, self.source, "next-cycle")

        def capture(_config, newsroom):
            reference = "baselines/next.json"
            (newsroom / reference).write_text(json.dumps({
                "schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": [],
            }))
            return reference, {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=capture):
            current, _reused, _usable = _capture_new_cycle_baseline(
                self.config, self.destination, imported, "next-cycle")
        prepared = prepare_stage(self.destination, current, "find")
        self.assertIn("briefs/1.json", prepared["context"]["references"])
        self.assertIn("brief", prepared["editorial_inputs"]["expected_inputs"])
        self.assertEqual(prepared["editorial_inputs"]["expected_inputs"]["beats"], {})

        from gazette.editorial import apply_stage_outcome

        baseline = "baselines/next.json"
        outcome = {
            "schema_version": 1,
            "expected_inputs": prepared["editorial_inputs"]["expected_inputs"],
            "developments": [{"id": "continued-observation", "statement": "The continued baseline is retained.",
                              "new_to": ["gazette"], "evidence_refs": [baseline]}],
            "observation_limits": "Only the continued baseline was observed.",
            "candidates": [{
                "id": "continued-story", "proposition": "The continued newsroom has a new observation.",
                "kind": "news", "evidence_refs": [baseline], "contained_by": None, "assumes": [],
                "why_now": "The new cycle retained the observation.",
                "what_follows": "Reporting can establish what changed.",
                "disposition": {"kind": "selected", "reason": "It is the useful current story."},
            }],
            "decision": {"kind": "select", "candidate_id": "continued-story",
                         "reason": "The current observation warrants reporting.",
                         "revisit_condition": "New evidence changes the proposition."},
            "story": {"story_id": "continued-story", "beat": "weforge"},
            "beats": {"weforge": {
                "scope": "WeForge and its current work.", "status": "active",
                "revision_note": "Create beat state from the legacy brief and current observation.",
                "orientation": [], "baselines": [], "trajectories": [], "threads": [], "leads": [],
            }},
            "evidence": [baseline],
        }
        advanced = apply_stage_outcome(self.destination, current, "find", outcome)
        self.assertEqual(advanced["beat_refs"], {"weforge": "beats/weforge/revisions/1.json"})
        beat = json.loads((self.destination / advanced["beat_refs"]["weforge"]).read_text())
        self.assertEqual(beat["revision"], 1)

    def test_continued_newsroom_carries_beats_and_rebuilds_coverage_index(self):
        from unittest.mock import patch
        from gazette.continuation import continue_newsroom
        from gazette.cycle import _capture_new_cycle_baseline
        from gazette.records import read_record, replace_record

        article_ref = "stories/old/articles/1.json"
        (self.source / article_ref).write_text(json.dumps({
            "title": "Old story", "standfirst": "What readers were told.", "kind": "news",
            "establishes": ["The old fact is established."],
        }))
        dossier_ref = "stories/old/revisions/1.json"
        (self.source / dossier_ref).parent.mkdir(parents=True, exist_ok=True)
        (self.source / dossier_ref).write_text(json.dumps({
            "cycle_id": "old-cycle", "story": {"beat": "weforge"},
        }))
        beat_ref = "beats/weforge/revisions/1.json"
        (self.source / beat_ref).parent.mkdir(parents=True, exist_ok=True)
        (self.source / beat_ref).write_text(json.dumps({"scope": "WeForge", "revision": 1}))
        intent_path = self.source / "publications/old/intent.json"
        intent = json.loads(intent_path.read_text())
        intent.update({
            "article": {"ref": article_ref, "sha256": hashlib.sha256(
                (self.source / article_ref).read_bytes()).hexdigest()},
            "dossier": {"ref": dossier_ref, "sha256": hashlib.sha256(
                (self.source / dossier_ref).read_bytes()).hexdigest()},
            "article_path": "stories/old/index.html", "predecessor_receipt_ref": None,
        })
        intent_path.write_text(json.dumps(intent))
        record = read_record(self.source)
        record.update(editorial_contract=6, beat_refs={"weforge": beat_ref})
        replace_record(self.source, record, record["revision"])
        imported = continue_newsroom(self.config, self.source, "next-cycle")
        self.assertEqual(imported["beat_refs"], {"weforge": beat_ref})

        def capture(_config, newsroom):
            reference = "baselines/next.json"
            (newsroom / reference).write_text(json.dumps({
                "schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": [],
            }))
            return reference, {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=capture):
            current, _reused, _usable = _capture_new_cycle_baseline(
                self.config, self.destination, imported, "next-cycle")
        self.assertEqual(current["beat_refs"], {"weforge": beat_ref})
        index = json.loads((self.destination / current["coverage_index_ref"]).read_text())
        self.assertEqual([entry["story_id"] for entry in index["entries"]], ["old"])

    def test_settled_contract_five_history_continues_with_legacy_brief(self):
        from gazette.continuation import continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record["editorial_contract"] = 5
        replace_record(self.source, record, record["revision"])
        imported = continue_newsroom(self.config, self.source, "next-cycle")
        self.assertEqual((imported["editorial_contract"], imported["brief_ref"]), (6, "briefs/1.json"))

    def test_unresolved_approval_is_never_imported_as_history(self):
        from gazette.continuation import ContinuationError, continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record.update(editorial_outcome={"kind": "approved"}, publication=None)
        replace_record(self.source, record, record["revision"])
        with self.assertRaisesRegex(ContinuationError, "unresolved publication"):
            continue_newsroom(self.config, self.source, "next-cycle")
        self.assertFalse(self.destination.exists())

    def test_unsettled_invocation_or_legacy_run_association_is_not_history(self):
        from gazette.continuation import ContinuationError, continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record["invocation"] = {"stage": "edit", "dir": "invocations/pending", "revision": record["revision"] + 1}
        replace_record(self.source, record, record["revision"])
        with self.assertRaisesRegex(ContinuationError, "unresolved agent invocation"):
            continue_newsroom(self.config, self.source, "next-cycle")
        record = read_record(self.source)
        record.update(invocation=None, run={"id": "run", "body": "body", "ownership": "returning"})
        replace_record(self.source, record, record["revision"])
        with self.assertRaisesRegex(ContinuationError, "unresolved Run ownership"):
            continue_newsroom(self.config, self.source, "next-cycle")
        self.assertFalse(self.destination.exists())

    def test_historical_cycle_cannot_be_recommissioned(self):
        from gazette.records import RecordConflict, read_record, transition_to_cycle

        continued = transition_to_cycle(read_record(self.source), "new-cycle")
        with self.assertRaisesRegex(RecordConflict, "historical cycle"):
            transition_to_cycle(continued, "old-cycle")
