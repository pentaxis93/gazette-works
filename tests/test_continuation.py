from __future__ import annotations

import json
import hashlib
import tempfile
import unittest
from pathlib import Path


def _compact(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


class ContinuationTests(unittest.TestCase):
    """A settled current newsroom carries forward memory and publications only.

    Its commission's working material was removed when the commission ended, so
    an import copies observation memory, beat state, retained source bytes and
    the self-contained publication packages -- and nothing that named a draft.
    """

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
        beat_ref = "beats/weforge/revisions/1.json"
        (self.source / beat_ref).parent.mkdir(parents=True)
        (self.source / beat_ref).write_text(json.dumps({
            "schema_version": 1, "beat": "weforge", "revision": 1, "predecessor": None,
            "scope": "WeForge", "status": "active", "revision_note": "Established.",
            "orientation": [], "baselines": [], "trajectories": [], "threads": [], "leads": [],
        }))
        source_object = self.source / "sources" / "rad:z6source" / "objects" / "object"
        source_object.parent.mkdir(parents=True)
        source_object.write_bytes(b"independent git object bytes")
        (self.source / "practices").mkdir()
        (self.source / "practices" / "legacy.md").write_text("legacy practice")
        runtime = self.source / ".gazette-runtime" / "gazette"
        runtime.mkdir(parents=True)
        (runtime / "legacy.py").write_text("# legacy runtime")
        self.delivery_ref = self.publication("old", "old-release")
        record = read_record(self.source)
        record.update({
            "active_cycle": "old-cycle", "active_story": "old", "stage": "settled",
            "editorial_contract": 8, "baseline_ref": "baselines/old.json",
            "beat_refs": {"weforge": beat_ref},
            "editorial_outcome": {"kind": "approved", "reason": "The article was supported."},
            "delivery_ref": self.delivery_ref,
            "publication": {"status": "delivered", "action_id": "old",
                            "receipt_ref": self.delivery_ref,
                            "intent_ref": "publications/old/intent.json"},
            "cycles": {"old-cycle": {"stage": "settled", "story_id": "old",
                                     "outcome": {"kind": "approved", "reason": "The article was supported."},
                                     "delivery_ref": self.delivery_ref}},
        })
        replace_record(self.source, record, record["revision"])
        self.config = Config(seed_url="https://seed.invalid", node_id="node", rad_home=self.root,
                             public_key="key", alias="Gazette", newsroom=self.destination)

    def publication(self, action_id: str, release_id: str, *, story_id: str = "old",
                    html: bytes = b'<h1>Old</h1><p class="standfirst">Summary</p>') -> str:
        """Write one self-contained publication package, release, intent and receipt."""
        directory = self.source / "publications" / action_id
        article_bytes = _compact({"title": "Old story", "standfirst": "What readers were told.",
                                  "kind": "news", "establishes": ["The old fact is established."]})
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "article.json").write_bytes(article_bytes)
        record_bytes = _compact({"schema_version": 1, "story_id": story_id, "cycle_id": "old-cycle",
                                 "beat": "weforge",
                                 "article": {"path": "article.json",
                                             "sha256": hashlib.sha256(article_bytes).hexdigest()},
                                 "support": {}})
        (directory / "publication.json").write_bytes(record_bytes)
        article_path = f"stories/{story_id}/index.html"
        release = directory / "release"
        (release / article_path).parent.mkdir(parents=True, exist_ok=True)
        (release / article_path).write_bytes(html)
        manifest = {"release_id": release_id, "article": article_path,
                    "files": {article_path: hashlib.sha256(html).hexdigest()}}
        manifest_bytes = _compact(manifest)
        (release / "release.json").write_bytes(manifest_bytes)
        manifest_digest = hashlib.sha256(manifest_bytes).hexdigest()
        (directory / "intent.json").write_text(json.dumps({
            "schema_version": 1, "action_id": action_id, "release_id": release_id,
            "article": {"ref": f"publications/{action_id}/article.json",
                        "sha256": hashlib.sha256(article_bytes).hexdigest()},
            "publication": {"ref": f"publications/{action_id}/publication.json",
                            "sha256": hashlib.sha256(record_bytes).hexdigest()},
            "article_path": article_path, "predecessor_receipt_ref": None,
            "manifest_sha256": manifest_digest, "files": manifest["files"],
        }))
        (directory / "receipt.json").write_text(json.dumps({
            "schema_version": 1, "action_id": action_id, "release_id": release_id,
            "manifest_sha256": manifest_digest, "target": {"current": release_id},
            "public": {"manifest_sha256": manifest_digest,
                       "article_sha256": hashlib.sha256(html).hexdigest()},
        }))
        return f"publications/{action_id}/receipt.json"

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
        self.assertEqual(imported["delivery_ref"], self.delivery_ref)
        self.assertIsNone(imported["publication"])
        self.assertIsNone(imported["editorial_outcome"])
        self.assertIsNone(imported["run"])
        self.assertEqual(imported["editorial_contract"], 8)
        self.assertEqual(imported["cycles"]["old-cycle"]["story_id"], "old")
        self.assertEqual(imported["cycles"]["next-cycle"]["stage"], "idle")
        copied = self.destination / "sources" / "rad:z6source" / "objects" / "object"
        original = self.source / "sources" / "rad:z6source" / "objects" / "object"
        self.assertEqual(copied.read_bytes(), original.read_bytes())
        self.assertNotEqual(copied.stat().st_ino, original.stat().st_ino)
        # The import is proved by its own retention manifest; there is no inert
        # second image of the source newsroom.
        manifest = self.destination / imported["continuation"]["manifest_ref"]
        self.assertTrue(manifest.is_file())
        self.assertFalse((self.destination / "history").exists())
        self.assertFalse((self.destination / "practices").exists())
        self.assertTrue((self.destination / "publications" / "old" / "publication.json").is_file())
        before = (self.destination / "record.json").read_bytes()
        self.assertEqual(continue_newsroom(self.config, self.source, "next-cycle"), imported)
        self.assertEqual((self.destination / "record.json").read_bytes(), before)

    def test_earlier_contract_sources_are_refused_with_their_release(self):
        from gazette.continuation import ContinuationError, continue_newsroom
        from gazette.records import read_record, replace_record

        for contract in (3, 5, 6, None):
            with self.subTest(contract=contract):
                record = read_record(self.source)
                if contract is None:
                    record.pop("editorial_contract", None)
                else:
                    record["editorial_contract"] = contract
                replace_record(self.source, record, record["revision"])
                with self.assertRaisesRegex(ContinuationError, "84ec22f"):
                    continue_newsroom(self.config, self.source, "next-cycle")
                self.assertFalse(self.destination.exists())

    def test_settled_cleaned_contract_7_source_continues_as_contract_8(self):
        from gazette.continuation import continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record["editorial_contract"] = 7
        replace_record(self.source, record, record["revision"])

        imported = continue_newsroom(self.config, self.source, "next-cycle")

        self.assertEqual(imported["editorial_contract"], 8)
        self.assertEqual(imported["cycles"]["old-cycle"]["editorial_contract"], 7)

    def test_contract_7_source_must_be_settled_and_cleaned(self):
        from gazette.continuation import ContinuationError, continue_newsroom
        from gazette.records import read_record, replace_record

        record = read_record(self.source)
        record.update(editorial_contract=7, stage="investigating")
        replace_record(self.source, record, record["revision"])
        with self.assertRaisesRegex(ContinuationError, "not settled"):
            continue_newsroom(self.config, self.source, "next-cycle")

        record = read_record(self.source)
        record.update(stage="settled", dossier_ref="stories/old/revisions/1.json")
        replace_record(self.source, record, record["revision"])
        with self.assertRaisesRegex(ContinuationError, "finish cleanup"):
            continue_newsroom(self.config, self.source, "next-cycle")
        self.assertFalse(self.destination.exists())

    def test_continued_newsroom_starts_a_find_from_its_carried_memory(self):
        from unittest.mock import patch
        from gazette.continuation import continue_newsroom
        from gazette.cycle import _capture_new_cycle_baseline, prepare_stage
        from gazette.editorial import apply_stage_outcome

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
        expected = prepared["editorial_inputs"]["expected_inputs"]
        self.assertEqual(set(expected["beats"]), {"weforge"})
        self.assertNotIn("dossier", expected)
        self.assertNotIn("article", expected)

        baseline = "baselines/next.json"
        outcome = {
            "schema_version": 1, "expected_inputs": expected,
            "developments": [{"id": "continued-observation", "statement": "The continued baseline is retained.",
                              "new_to": ["gazette"], "evidence_refs": [baseline]}],
            "observation_limits": "Only the continued baseline was observed.",
            "candidates": [{
                "id": "continued-story", "proposition": "The continued newsroom has a new observation.",
                "kind": "news", "evidence_refs": [baseline], "contained_by": None,
                "assumes": [{"concept": "the old fact", "established_by": ["old"]}],
                "why_now": "The new cycle retained the observation.",
                "what_follows": "Reporting can establish what changed.",
                "disposition": {"kind": "selected", "reason": "It is the useful current story."},
            }],
            "decision": {"kind": "select", "candidate_id": "continued-story",
                         "reason": "The current observation warrants reporting.",
                         "revisit_condition": "New evidence changes the proposition."},
            "story": {"story_id": "continued-story", "beat": "weforge", "framing": {
                "attraction": "A continued newsroom has a newly retained observation.",
                "above_the_fold": "Readers first encounter what changed in the new cycle.",
                "limits": [], "evidence_refs": [baseline],
            }},
            "beats": {"weforge": {
                "scope": "WeForge and its current work.", "status": "active",
                "revision_note": "Revise beat state from the current observation.",
                "orientation": [], "baselines": [], "trajectories": [
                    {"id": "coverage", "statement": "The beat has one delivered story.",
                     "stories": ["old"], "refs": []},
                ], "threads": [], "leads": [],
            }},
            "evidence": [baseline],
        }
        advanced = apply_stage_outcome(self.destination, current, "find", outcome)
        # The carried beat revision advances; the delivered story is still nameable.
        self.assertEqual(advanced["beat_refs"], {"weforge": "beats/weforge/revisions/2.json"})
        beat = json.loads((self.destination / advanced["beat_refs"]["weforge"]).read_text())
        self.assertEqual(beat["trajectories"][0]["stories"], ["old"])

    def test_continued_newsroom_carries_beats_and_rebuilds_coverage_index(self):
        from unittest.mock import patch
        from gazette.continuation import continue_newsroom
        from gazette.cycle import _capture_new_cycle_baseline

        imported = continue_newsroom(self.config, self.source, "next-cycle")
        self.assertEqual(imported["beat_refs"], {"weforge": "beats/weforge/revisions/1.json"})

        def capture(_config, newsroom):
            reference = "baselines/next.json"
            (newsroom / reference).write_text(json.dumps({
                "schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": [],
            }))
            return reference, {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=capture):
            current, _reused, _usable = _capture_new_cycle_baseline(
                self.config, self.destination, imported, "next-cycle")
        self.assertEqual(current["beat_refs"], {"weforge": "beats/weforge/revisions/1.json"})
        index = json.loads((self.destination / current["coverage_index_ref"]).read_text())
        self.assertEqual([entry["story_id"] for entry in index["entries"]], ["old"])
        self.assertEqual(index["entries"][0]["title"], "Old story")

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
