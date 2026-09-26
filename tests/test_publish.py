from __future__ import annotations

import json
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch
from urllib.parse import urlsplit

import gazette.publish as publish_module
from gazette.config import Config, PublicationConfig
from gazette.publish import (PublicationError, ReadbackMismatch, _readback, prepare_publication,
                             publish_selected, stage_candidate)
from gazette.records import create_newsroom, read_record, replace_record, write_immutable_artifact, write_immutable_json
from gazette.render import render_to_directory


class Response:
    def __init__(self, payload): self.payload = payload
    def read(self): return self.payload


class PublishTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.newsroom = self.root / "newsroom"; create_newsroom(self.newsroom)
        self.config = Config("https://seed.invalid", "node", self.root, "key", "Gazette", self.newsroom,
                             PublicationConfig("https://gazette.invalid", "host", Path("/srv/gazette"), Path("/op")))
        body = write_immutable_artifact(self.newsroom, "evidence/held/source", b"source")
        self.source = write_immutable_json(self.newsroom, "evidence/sources/source.json", {
            "public_url": "https://source.invalid/item", "captured_at": "2026-09-23T00:00:00Z",
            "description": "source", "file": body})
        self.select("Original title", "candidate-one")

    def tearDown(self): self.temporary.cleanup()

    def select(self, title: str, key: str, *, correction=False, story_id="story-1"):
        article = {"title": title, "standfirst": "A useful summary.",
                   "body": [{"type": "paragraph", "text": "Supported.", "citations": [self.source]}],
                   "uncertainty": "Bounded.", "disclosure": "Gazette covers its forge."}
        source = self.root / f"{key}.json"; source.write_text(json.dumps(article))
        rendered = self.root / f"rendered-{key}"
        render_to_directory(self.newsroom, source, story_id, rendered, "https://gazette.invalid",
                            correction_notice="Changed." if correction else None)
        reference = stage_candidate(self.newsroom, key, story_id, source, rendered, [self.source],
                                    correction=correction, notice="Changed." if correction else None)
        record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"selection_ref": reference, "publication": None}, record["revision"])
        return reference

    @staticmethod
    def readback(prepared, target):
        return {"action_id": prepared["action_id"], "release_id": prepared["release_id"],
                "manifest_sha256": prepared["manifest_sha256"], "target": target,
                "verified_at": "2026-09-23T00:00:00Z", "public": {}}

    def deliver(self, current=None):
        activated = {"value": False}; calls = []
        def remote(_config, arguments, payload=None):
            calls.append((list(arguments), payload))
            if arguments[0] == "inspect":
                release = prepare_publication(self.config)["release_id"] if activated["value"] else current
                releases = [release] if release else []
                return 0, {"initialized": True, "current": release, "releases": releases}
            self.assertTrue((self.newsroom / "publications" / prepare_publication(self.config)["action_id"] / "intent.json").exists())
            activated["value"] = True; return 0, {"activated": True}
        with patch("gazette.publish._remote", side_effect=remote), \
             patch("gazette.publish._readback", side_effect=lambda c, p, t: self.readback(p, t)):
            result = publish_selected(self.config)
        return result, calls

    def publish_story(self, story_id, title, key, day, current):
        record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"publication": None}, record["revision"])
        self.select(title, key, story_id=story_id)
        with patch("gazette.publish._today", return_value=day):
            result, _calls = self.deliver(current)
        self.assertEqual(result["status"], "delivered")
        return result

    def test_prepares_immutable_release_before_target_access(self):
        prepared = prepare_publication(self.config)
        self.assertTrue((prepared["release_path"] / "release.json").is_file())
        self.assertTrue((prepared["release_path"] / "stories/story-1/index.html").is_file())
        self.assertIsNone(read_record(self.newsroom).get("publication"))

    def test_new_story_is_dated_when_its_release_is_first_prepared(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            prepared = prepare_publication(self.config)
        page = (prepared["release_path"] / "stories/story-1/index.html").read_text()
        self.assertIn('<p>By Gazette · <time datetime="2026-09-26">26 September 2026</time></p>', page)

    def test_prepared_release_keeps_its_date_on_a_later_day(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            first = prepare_publication(self.config)
        with patch("gazette.publish._today", return_value="2026-09-27"):
            again = prepare_publication(self.config)
        self.assertEqual(again["release_id"], first["release_id"])

    def test_correction_keeps_the_original_publication_date(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            self.deliver()
        record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"publication": None}, record["revision"])
        self.select("Corrected title", "candidate-two", correction=True)
        with patch("gazette.publish._today", return_value="2026-10-02"):
            prepared = prepare_publication(self.config)
        page = (prepared["release_path"] / "stories/story-1/index.html").read_text()
        self.assertIn('<time datetime="2026-09-26">', page)
        self.assertNotIn("2026-10-02", page)

    def test_undated_delivered_story_is_backfilled_with_its_first_delivery(self):
        with patch("gazette.publish._date_stories", side_effect=lambda _n, _a, _p, _prev, files: files), \
             patch("gazette.publish._stories", return_value=[]):
            first, _ = self.deliver()
        record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"publication": None}, record["revision"])
        self.select("Second title", "candidate-two", story_id="story-2")
        with patch("gazette.publish._today", return_value="2026-09-26"):
            prepared = prepare_publication(self.config)
        earlier = (prepared["release_path"] / "stories/story-1/index.html").read_text()
        later = (prepared["release_path"] / "stories/story-2/index.html").read_text()
        self.assertIn('<time datetime="2026-09-23">23 September 2026</time>', earlier)
        self.assertIn('<time datetime="2026-09-26">', later)

    def test_release_writes_a_feed_of_its_stories(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            prepared = prepare_publication(self.config)
        feed = json.loads((prepared["release_path"] / "feed.json").read_text())
        self.assertEqual(feed, {"stories": [{
            "title": "Original title", "standfirst": "A useful summary.",
            "url": "https://gazette.invalid/stories/story-1/", "published": "2026-09-26"}]})
        self.assertIn("feed.json", prepared["manifest"]["files"])

    def test_feed_and_homepage_list_newest_first(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            first, _ = self.deliver()
        second = self.publish_story("story-2", "Later title", "candidate-two", "2026-09-27", first["release_id"])
        feed = json.loads((second["release_path"] / "feed.json").read_text())
        self.assertEqual([story["url"] for story in feed["stories"]], [
            "https://gazette.invalid/stories/story-2/", "https://gazette.invalid/stories/story-1/"])
        home = (second["release_path"] / "index.html").read_text()
        self.assertLess(home.index("Later title"), home.index("Original title"))

    def test_stories_published_the_same_day_keep_path_order(self):
        with patch("gazette.publish._today", return_value="2026-09-26"):
            first, _ = self.deliver()
        second = self.publish_story("story-0", "Earlier path", "candidate-two", "2026-09-26", first["release_id"])
        feed = json.loads((second["release_path"] / "feed.json").read_text())
        self.assertEqual([story["url"] for story in feed["stories"]], [
            "https://gazette.invalid/stories/story-0/", "https://gazette.invalid/stories/story-1/"])

    def test_initial_delivery_requires_empty_initialized_target(self):
        with patch("gazette.publish._remote", return_value=(0, {"initialized": True, "current": "release-other", "releases": ["release-other"]})):
            with self.assertRaisesRegex(PublicationError, "initial delivery requires an empty"):
                publish_selected(self.config)

    def test_initial_delivery_refuses_orphan_release_inventory(self):
        target = {"initialized": True, "current": None, "releases": ["release-orphan"]}
        with patch("gazette.publish._remote", return_value=(0, target)):
            with self.assertRaisesRegex(PublicationError, "initial delivery requires an empty"):
                publish_selected(self.config)

    def test_inspection_refuses_current_missing_from_inventory(self):
        target = {"initialized": True, "current": "release-other", "releases": []}
        with patch("gazette.publish._remote", return_value=(0, target)):
            with self.assertRaisesRegex(PublicationError, "absent from its release inventory"):
                publish_selected(self.config)

    def test_intent_is_durable_before_activation(self):
        result, calls = self.deliver()
        self.assertEqual(result["status"], "delivered")
        activation = next(arguments for arguments, payload in calls if arguments[0] == "activate")
        self.assertIn("--expect-none", activation)
        self.assertTrue((self.newsroom / result["intent_ref"]).is_file())

    def test_delivered_selection_reconciles_without_new_release_or_upload(self):
        first, _ = self.deliver(); uploads = []
        with patch("gazette.publish._remote", side_effect=lambda _c, arguments, payload=None:
                   (uploads.append(arguments) or (0, {"initialized": True, "current": first["release_id"], "releases": [first["release_id"]]}))), \
             patch("gazette.publish._readback", side_effect=lambda c, p, t: self.readback(p, t)):
            repeated = publish_selected(self.config)
        self.assertEqual(repeated["release_id"], first["release_id"])
        self.assertFalse(any(arguments[0] == "activate" for arguments in uploads))

    def test_release_is_content_immutable(self):
        prepared = prepare_publication(self.config)
        (prepared["release_path"] / "index.html").write_text("changed")
        with self.assertRaisesRegex(PublicationError, "immutable release differs"):
            prepare_publication(self.config)

    def test_uncertain_activation_reconciles_without_second_upload(self):
        activated = {"value": False}; uploads = {"count": 0}
        def first(_config, arguments, payload=None):
            if arguments[0] == "inspect": return 0, {"initialized": True, "current": None, "releases": []}
            uploads["count"] += 1; activated["value"] = True
            raise PublicationError("reply lost")
        with patch("gazette.publish._remote", side_effect=first):
            with self.assertRaisesRegex(PublicationError, "reply lost"): publish_selected(self.config)
        prepared = prepare_publication(self.config)
        def second(_config, arguments, payload=None):
            self.assertEqual(arguments[0], "inspect")
            return 0, {"initialized": True, "current": prepared["release_id"],
                       "releases": [prepared["release_id"]]}
        with patch("gazette.publish._remote", side_effect=second), \
             patch("gazette.publish._readback", side_effect=lambda c, p, t: self.readback(p, t)):
            result = publish_selected(self.config)
        self.assertEqual(result["status"], "delivered"); self.assertEqual(uploads["count"], 1)

    def test_receipt_recovery_ignores_unrelated_inventory_changes(self):
        prepared = prepare_publication(self.config)
        state = {"current": None, "activations": 0, "inspections": 0, "readbacks": 0}

        def remote(_config, arguments, payload=None):
            if arguments[0] == "activate":
                state["activations"] += 1
                state["current"] = prepared["release_id"]
                return 0, {"activated": True}
            state["inspections"] += 1
            releases = [] if state["current"] is None else [
                prepared["release_id"],
                "release-old" if state["inspections"] == 2 else "release-new",
            ]
            if state["inspections"] % 2:
                releases.reverse()
            return 0, {"initialized": True, "current": state["current"], "releases": releases,
                       "checked_at": f"inspection-{state['inspections']}"}

        def readback(_config, current, target):
            state["readbacks"] += 1
            return {"action_id": current["action_id"], "release_id": current["release_id"],
                    "manifest_sha256": current["manifest_sha256"], "target": target,
                    "verified_at": f"readback-{state['readbacks']}", "public": {}}

        original_update = publish_module._update
        lost = {"value": False}

        def update(newsroom, record, **values):
            if values.get("status") == "delivered" and not lost["value"]:
                lost["value"] = True
                raise RuntimeError("coordinator stopped after receipt")
            return original_update(newsroom, record, **values)

        with patch("gazette.publish._remote", side_effect=remote), \
                patch("gazette.publish._readback", side_effect=readback), \
                patch("gazette.publish._update", side_effect=update):
            with self.assertRaisesRegex(RuntimeError, "after receipt"):
                publish_selected(self.config)
            result = publish_selected(self.config)
        self.assertEqual(result["status"], "delivered")
        self.assertEqual(state["activations"], 1)
        self.assertEqual(read_record(self.newsroom)["publication"]["status"], "delivered")
        receipt = json.loads((self.newsroom / result["receipt_ref"]).read_text())
        self.assertEqual(receipt["target"], {
            "initialized": True,
            "current": prepared["release_id"],
        })

    def test_readback_mismatch_blocks_delivery(self):
        activated = {"value": False}
        def remote(_config, arguments, payload=None):
            if arguments[0] == "activate": activated["value"] = True; return 0, {}
            current = prepare_publication(self.config)["release_id"] if activated["value"] else None
            releases = [current] if current else []
            return 0, {"initialized": True, "current": current, "releases": releases}
        with patch("gazette.publish._remote", side_effect=remote), \
             patch("gazette.publish._readback", side_effect=ReadbackMismatch("wrong bytes")):
            result = publish_selected(self.config)
        self.assertEqual(result["status"], "blocked")
        self.assertEqual(read_record(self.newsroom)["publication"]["status"], "blocked")

    def test_https_readback_checks_every_release_file(self):
        prepared = prepare_publication(self.config); files = {
            name: (prepared["release_path"] / name).read_bytes() for name in prepared["files_hashes"]}
        files["release.json"] = prepared["manifest_bytes"]
        requested = []
        def open_(url, **_kwargs):
            path = urlsplit(url).path.lstrip("/"); requested.append(path); return Response(files[path])
        with patch("gazette.publish.urlopen", side_effect=open_):
            receipt = _readback(self.config, prepared, {"current": prepared["release_id"]})
        self.assertEqual(set(requested), set(files)); self.assertEqual(receipt["public"]["source_urls"], ["https://source.invalid/item"])

    def test_correction_replaces_story_and_retains_prior_release(self):
        first, _calls = self.deliver(); prior_release = first["release_path"]
        record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"publication": None}, record["revision"])
        self.select("Corrected title", "candidate-two", correction=True)
        prepared = prepare_publication(self.config)
        self.assertEqual(prepared["manifest"]["previous_release"], first["release_id"])
        self.assertTrue(prior_release.is_dir())
        page = (prepared["release_path"] / "stories/story-1/index.html").read_text()
        self.assertIn("Corrected title", page); self.assertIn("Correction", page)
        self.assertEqual(page.count("<h1>Corrected title</h1>"), 1)

    def test_later_delivery_requires_verified_predecessor(self):
        first, _ = self.deliver(); record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"publication": None}, record["revision"])
        self.select("Second title", "candidate-two")
        with patch("gazette.publish._remote", return_value=(0, {"initialized": True, "current": None, "releases": []})):
            with self.assertRaisesRegex(PublicationError, "last verified delivery"):
                publish_selected(self.config)


if __name__ == "__main__": unittest.main()
