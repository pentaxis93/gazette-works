"""Continuation must preserve evidence while discarding execution authority."""
import json
import subprocess
from unittest.mock import patch
import unittest
from tests import test_continuation
from gazette.records import read_record, replace_record, newsroom_lock, LockBusy
from gazette.continuation import continue_newsroom, ContinuationError


class ContinuationSafetyTests(unittest.TestCase):
    tearDown = test_continuation.ContinuationTests.tearDown

    publication = test_continuation.ContinuationTests.publication

    def setUp(self):
        test_continuation.ContinuationTests.setUp(self)
        # A second delivered publication, whose receipt is the newsroom's latest.
        self.delivery_ref = self.publication('action-old', 'release-old')
        record = read_record(self.source)
        record.update(active_story='old', delivery_ref=self.delivery_ref,
                      publication={'status': 'delivered', 'action_id': 'action-old',
                                   'receipt_ref': self.delivery_ref,
                                   'intent_ref': 'publications/action-old/intent.json'})
        replace_record(self.source, record, record['revision'])

    def test_source_lock_prevents_import(self):
        with newsroom_lock(self.source):
            with self.assertRaises((LockBusy,ContinuationError)):
                continue_newsroom(self.config,self.source,'new-cycle')
        self.assertFalse(self.destination.exists())

    def test_empty_git_directories_and_objects_survive_independent_import(self):
        original = self.source / 'sources/empty-refs'
        subprocess.run(['git', 'init', '--bare', str(original)], check=True, capture_output=True)
        blob = subprocess.run(['git', '--git-dir', str(original), 'hash-object', '-w', '--stdin'],
                              input=b'retained object', check=True, capture_output=True).stdout.decode().strip()
        continue_newsroom(self.config, self.source, 'new-cycle')
        copied = self.destination / 'sources/empty-refs'
        self.assertTrue((copied / 'refs').is_dir())
        result = subprocess.run(['git', '--git-dir', str(copied), 'cat-file', 'blob', blob],
                                check=True, capture_output=True)
        self.assertEqual(result.stdout, b'retained object')

    def test_complete_import_repeats_without_source(self):
        first=continue_newsroom(self.config,self.source,'new-cycle')
        self.source.rename(self.root/'unavailable')
        self.assertEqual(continue_newsroom(self.config,self.source,'new-cycle'),first)

    def test_repeat_verifies_imported_bytes_even_without_source(self):
        """A completed import is proved by the destination's own retained bytes."""
        continue_newsroom(self.config, self.source, 'new-cycle')
        (self.destination / 'evidence/proof').write_bytes(b'corrupted')
        self.source.rename(self.root / 'unavailable')
        with self.assertRaisesRegex(ContinuationError, 'evidence/proof is missing or changed'):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_repeat_rejects_missing_completion_manifest(self):
        first = continue_newsroom(self.config, self.source, 'new-cycle')
        (self.destination / first['continuation']['manifest_ref']).unlink()
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_hold_still_verifies_previous_delivered_bytes(self):
        record = read_record(self.source)
        record.update(publication=None, editorial_outcome={'kind': 'hold'})
        replace_record(self.source, record, record['revision'])
        (self.source / 'publications/action-old/release/stories/old/index.html').write_bytes(b'corrupted')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_delivered_package_bytes_must_match_the_intent(self):
        """The delivery's own package is what a later newsroom can still read."""
        for name in ('article.json', 'publication.json'):
            with self.subTest(payload=name):
                path = self.source / 'publications/action-old' / name
                original = path.read_bytes()
                path.write_bytes(original + b' ')
                with self.assertRaisesRegex(ContinuationError, 'package'):
                    continue_newsroom(self.config, self.source, 'new-cycle')
                path.write_bytes(original)
        self.assertFalse(self.destination.exists())

    def test_initial_import_rejects_source_cycle_ids_before_copy(self):
        for kind in ('approved', 'hold'):
            with self.subTest(kind=kind):
                record = read_record(self.source)
                record['editorial_outcome'] = {'kind': kind, 'reason': 'Supported.'}
                record['run'] = {'id': 'old-run', 'body': 'old-body', 'ownership': 'settled'}
                record['cycles']['earlier-cycle'] = {'stage': 'settled'}
                replace_record(self.source, record, record['revision'])
                before = (self.source / 'record.json').read_bytes()
                for cycle_id in ('old-cycle', 'earlier-cycle'):
                    with self.subTest(cycle_id=cycle_id), patch(
                            'gazette.continuation._copy_retained_artifacts',
                            side_effect=AssertionError('reused cycle reached copying')):
                        with self.assertRaisesRegex(ContinuationError, 'new cycle ID'):
                            continue_newsroom(self.config, self.source, cycle_id)
                        self.assertFalse(self.destination.exists())
                        self.assertEqual((self.source / 'record.json').read_bytes(), before)

    def test_import_copies_source_objects_and_leaves_the_source_git_behind(self):
        journal = self.source / '.git/weforge/runs/journal.json'
        journal.parent.mkdir(parents=True)
        journal.write_text('{"historical":"run"}')
        continue_newsroom(self.config, self.source, 'new-cycle')
        active = self.destination / 'sources/rad:z6source/objects/object'
        original = self.source / 'sources/rad:z6source/objects/object'
        self.assertEqual(active.read_bytes(), b'independent git object bytes')
        self.assertNotEqual(active.stat().st_ino, original.stat().st_ino)
        active.write_bytes(b'changed active source')
        self.assertEqual(original.read_bytes(), b'independent git object bytes')
        self.assertFalse((self.destination / '.git/weforge').exists())

    def test_blocked_source_does_not_become_fresh_authority(self):
        record=read_record(self.source);record.update(stage='blocked',blocker={'kind':'observation_failure'})
        replace_record(self.source,record,record['revision'])
        with self.assertRaises(ContinuationError):continue_newsroom(self.config,self.source,'new-cycle')

    def test_approved_without_verified_receipt_is_refused(self):
        record=read_record(self.source);record['editorial_outcome']={'kind':'approved','reason':'Supported.'}
        replace_record(self.source,record,record['revision'])
        (self.source/record['delivery_ref']).unlink()
        with self.assertRaises(ContinuationError):continue_newsroom(self.config,self.source,'new-cycle')

    def test_git_alternates_cannot_escape_independent_copy(self):
        alternates=self.source/'sources/rad:z6source/objects/info/alternates';alternates.parent.mkdir()
        alternates.write_text('/some/external/objects\n')
        with self.assertRaises(ContinuationError):continue_newsroom(self.config,self.source,'new-cycle')

    def test_stopped_settled_approval_cannot_replay_delivery(self):
        from dataclasses import replace
        from gazette.cycle import run_editorial_cycle, CycleError
        config = replace(self.config, newsroom=self.source)
        record = read_record(self.source)
        record.update(editorial_outcome={"kind": "approved", "reason": "Supported."},
                      stop={"effective": True})
        replace_record(self.source, record, record["revision"])
        with patch("gazette.publish.publish_selected") as deliver:
            with self.assertRaises(CycleError):
                run_editorial_cycle(config, "old-cycle")
            deliver.assert_not_called()

    def test_settled_legacy_run_association_is_not_carried_forward(self):
        record = read_record(self.source)
        record['run'] = {'id': 'old-run', 'body': 'old-body', 'ownership': 'settled'}
        replace_record(self.source, record, record['revision'])
        continued = continue_newsroom(self.config, self.source, "new-cycle")
        self.assertIsNone(continued["run"])
        self.assertNotIn("run", continued["cycles"]["old-cycle"])

    def test_receipt_label_without_verified_bytes_is_insufficient(self):
        record = read_record(self.source)
        (self.source / record["delivery_ref"]).write_text('{}')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, "new-cycle")

    def test_import_retains_arbitrary_retained_material_independently(self):
        (self.source / "reporting").mkdir()
        (self.source / "reporting" / "notes.txt").write_text("original reporting")
        continue_newsroom(self.config, self.source, "new-cycle")
        copied = self.destination / "reporting" / "notes.txt"
        self.assertEqual(copied.read_text(), "original reporting")
        copied.write_text("later reporting")
        self.assertEqual((self.source / "reporting" / "notes.txt").read_text(), "original reporting")

    def test_destination_inside_source_is_rejected_before_copy(self):
        from dataclasses import replace
        config = replace(self.config, newsroom=self.source / "child")
        with patch("gazette.continuation._copy_retained_artifacts", side_effect=AssertionError("nested import reached copy")):
            with self.assertRaises(ContinuationError):
                continue_newsroom(config, self.source, "new-cycle")

    def test_same_approved_cycle_can_reconcile_uncertain_delivery(self):
        from dataclasses import replace
        from gazette.cycle import run_editorial_cycle
        config = replace(self.config, newsroom=self.source)
        record = read_record(self.source)
        record.update(editorial_outcome={"kind": "approved", "reason": "Supported."},
                      publication={"status": "uncertain"})
        replace_record(self.source, record, record["revision"])
        with patch("gazette.cycle._deliver_settled_approval", return_value=0) as deliver:
            self.assertEqual(run_editorial_cycle(config, "old-cycle"), 0)
            deliver.assert_called_once()

    def test_different_cycle_cannot_discard_undelivered_approval(self):
        from dataclasses import replace
        from gazette.cycle import run_editorial_cycle, CycleError
        config = replace(self.config, newsroom=self.source)
        record = read_record(self.source)
        record.update(editorial_outcome={"kind": "approved", "reason": "Supported."},
                      publication=None)
        replace_record(self.source, record, record["revision"])
        with patch("gazette.observe.capture_baseline", side_effect=AssertionError("lost approval")):
            with self.assertRaises(CycleError):
                run_editorial_cycle(config, "new-cycle")
