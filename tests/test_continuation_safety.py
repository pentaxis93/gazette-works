"""Continuation must preserve evidence while discarding execution authority."""
import hashlib
import json
import subprocess
import shutil
from pathlib import Path
from unittest.mock import patch
import unittest
from tests import test_continuation
from gazette.records import read_record, replace_record, newsroom_lock, LockBusy
from gazette.continuation import continue_newsroom, ContinuationError


class ContinuationSafetyTests(unittest.TestCase):
    tearDown = test_continuation.ContinuationTests.tearDown

    def setUp(self):
        test_continuation.ContinuationTests.setUp(self)
        # A receipt's claim is backed by its exact manifest, HTML and article.
        pub=self.source/'publications/action-old';release=pub/'release';release.mkdir(parents=True)
        article_path='stories/old/index.html';html=b'<h1>Old</h1><p class="standfirst">Summary</p>'
        (release/'stories/old').mkdir(parents=True);(release/article_path).write_bytes(html)
        manifest={'release_id':'release-old','article':article_path,'files':{article_path:hashlib.sha256(html).hexdigest()}}
        data=(json.dumps(manifest,sort_keys=True,separators=(',',':'))+'\n').encode()
        (release/'release.json').write_bytes(data)
        receipt={'schema_version':1,'action_id':'action-old','release_id':'release-old',
                 'manifest_sha256':hashlib.sha256(data).hexdigest(),'target':{'current':'release-old'},
                 'public':{'article_sha256':hashlib.sha256(html).hexdigest(),'manifest_sha256':hashlib.sha256(data).hexdigest()}}
        (pub/'receipt.json').write_text(json.dumps(receipt))
        record=read_record(self.source)
        article={'ref':record['article_ref'],'sha256':hashlib.sha256((self.source/record['article_ref']).read_bytes()).hexdigest()}
        (pub/'intent.json').write_text(json.dumps({'action_id':'action-old','release_id':'release-old','article':article,
                                                 'manifest_sha256':receipt['manifest_sha256'],'files':manifest['files'],
                                                 'article_path':article_path}))
        record.update(active_story='old',delivery_ref='publications/action-old/receipt.json',
                      publication={'status':'delivered','action_id':'action-old',
                                   'receipt_ref':'publications/action-old/receipt.json',
                                   'intent_ref':'publications/action-old/intent.json'})
        replace_record(self.source,record,record['revision'])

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
        first = continue_newsroom(self.config, self.source, 'new-cycle')
        archive = (self.destination / first['continuation']['archive_ref']).parent
        for base in (self.destination, archive):
            copied = base / 'sources/empty-refs'
            self.assertTrue((copied / 'refs').is_dir())
            result = subprocess.run(['git', '--git-dir', str(copied), 'cat-file', 'blob', blob],
                                    check=True, capture_output=True)
            self.assertEqual(result.stdout, b'retained object')
        shutil.rmtree(archive / 'sources/empty-refs/refs')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_complete_import_repeats_without_source(self):
        first=continue_newsroom(self.config,self.source,'new-cycle')
        self.source.rename(self.root/'unavailable')
        self.assertEqual(continue_newsroom(self.config,self.source,'new-cycle'),first)

    def test_repeat_verifies_inert_archive_even_without_source(self):
        first = continue_newsroom(self.config, self.source, 'new-cycle')
        archive = (self.destination / first['continuation']['archive_ref']).parent
        (archive / 'evidence/proof').write_bytes(b'corrupted')
        self.source.rename(self.root / 'unavailable')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_repeat_rejects_missing_completion_manifest(self):
        first = continue_newsroom(self.config, self.source, 'new-cycle')
        (self.destination / first['continuation']['archive_ref']).unlink()
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_hold_still_verifies_previous_delivered_bytes(self):
        record = read_record(self.source)
        record.update(publication=None, editorial_outcome={'kind': 'hold'})
        replace_record(self.source, record, record['revision'])
        (self.source / 'publications/action-old/release/stories/old/index.html').write_bytes(b'corrupted')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_approval_must_be_the_delivered_article(self):
        record = read_record(self.source)
        record['editorial_outcome'] = {'kind': 'approved', 'article_ref': 'stories/other/articles/1.json'}
        replace_record(self.source, record, record['revision'])
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, 'new-cycle')

    def test_initial_import_rejects_source_cycle_ids_before_copy(self):
        for kind in ('approved', 'hold'):
            with self.subTest(kind=kind):
                record = read_record(self.source)
                record['editorial_outcome'] = {'kind': kind, 'article_ref': record['article_ref']}
                record['run'] = {'id': 'old-run', 'body': 'old-body', 'ownership': 'settled'}
                record['cycles']['earlier-cycle'] = {'stage': 'settled'}
                replace_record(self.source, record, record['revision'])
                before = (self.source / 'record.json').read_bytes()
                for cycle_id in ('old-cycle', 'earlier-cycle'):
                    with self.subTest(cycle_id=cycle_id), patch(
                            'gazette.continuation._source_discovery',
                            return_value={'execution_status': 'returned', 'stop_requested': False}), patch(
                            'gazette.continuation._copy_retained_artifacts',
                            side_effect=AssertionError('reused cycle reached copying')):
                        with self.assertRaisesRegex(ContinuationError, 'new cycle ID'):
                            continue_newsroom(self.config, self.source, cycle_id)
                        self.assertFalse(self.destination.exists())
                        self.assertEqual((self.source / 'record.json').read_bytes(), before)

    def test_archive_keeps_source_objects_and_run_journal_inert(self):
        journal=self.source/'.git/weforge/runs/journal.json';journal.parent.mkdir(parents=True)
        journal.write_text('{"historical":"run"}')
        first=continue_newsroom(self.config,self.source,'new-cycle')
        archive=(self.destination/first['continuation']['archive_ref']).parent
        self.assertTrue(any(p.name=='journal.json' for p in archive.rglob('*')))
        copies=[p for p in archive.rglob('object') if p.is_file()]
        self.assertEqual(len(copies),1)
        active=self.destination/'sources/rad:z6source/objects/object'
        self.assertNotEqual(active.stat().st_ino,copies[0].stat().st_ino)
        active.write_bytes(b'changed active source')
        self.assertEqual(copies[0].read_bytes(),b'independent git object bytes')
        self.assertFalse((self.destination/'.git/weforge').exists())

    def test_blocked_source_does_not_become_fresh_authority(self):
        record=read_record(self.source);record.update(stage='blocked',blocker={'kind':'observation_failure'})
        replace_record(self.source,record,record['revision'])
        with self.assertRaises(ContinuationError):continue_newsroom(self.config,self.source,'new-cycle')

    def test_approved_without_verified_receipt_is_refused(self):
        record=read_record(self.source);record['editorial_outcome']={'kind':'approved','article_ref':record['article_ref']}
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
        record.update(editorial_outcome={"kind": "approved", "article_ref": record["article_ref"]},
                      stop={"effective": True})
        replace_record(self.source, record, record["revision"])
        with patch("gazette.publish.publish_selected") as deliver:
            with self.assertRaises(CycleError):
                run_editorial_cycle(config, "old-cycle")
            deliver.assert_not_called()

    def test_source_inspection_runs_in_source_newsroom_before_destination_exists(self):
        from dataclasses import replace
        routing = self.root / "routing.json"
        routing.write_text('{}')
        config = replace(self.config, routing_config=routing)
        def discover(observed_config, newsroom):
            self.assertEqual(observed_config.newsroom, self.source)
            self.assertEqual(newsroom, self.source)
            return {"execution_status": "returned", "stop_requested": False}
        with patch("gazette.run.discover", side_effect=discover):
            continue_newsroom(config, self.source, "new-cycle")

    def test_receipt_label_without_verified_bytes_is_insufficient(self):
        record = read_record(self.source)
        (self.source / record["delivery_ref"]).write_text('{}')
        with self.assertRaises(ContinuationError):
            continue_newsroom(self.config, self.source, "new-cycle")

    def test_archive_retains_arbitrary_editorial_evidence(self):
        (self.source / "reporting").mkdir()
        (self.source / "reporting" / "notes.txt").write_text("original reporting")
        record = continue_newsroom(self.config, self.source, "new-cycle")
        archive = (self.destination / record["continuation"]["archive_ref"]).parent
        copies = [p for p in archive.rglob("notes.txt") if p.is_file()]
        self.assertEqual(len(copies), 1)
        (self.destination / "reporting" / "notes.txt").write_text("later reporting")
        self.assertEqual(copies[0].read_text(), "original reporting")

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
        record.update(editorial_outcome={"kind": "approved", "article_ref": record["article_ref"]},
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
        record.update(editorial_outcome={"kind": "approved", "article_ref": record["article_ref"]},
                      publication=None)
        replace_record(self.source, record, record["revision"])
        with patch("gazette.observe.capture_baseline", side_effect=AssertionError("lost approval")):
            with self.assertRaises(CycleError):
                run_editorial_cycle(config, "new-cycle")
