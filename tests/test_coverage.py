from __future__ import annotations

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from gazette.coverage import CoverageError, build_coverage_index, delivered_story_ids, write_coverage_index
from gazette.records import create_newsroom, read_record, replace_record


def _json_bytes(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


class CoverageIndexTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.newsroom = Path(self.temp.name)
        create_newsroom(self.newsroom)

    def tearDown(self):
        self.temp.cleanup()

    def publication(
        self,
        story_id: str,
        *,
        predecessor: str | None = None,
        establishes: list[str] | None = None,
        verified_at: str | None = "2026-09-23T10:00:00+00:00",
        mismatch: str | None = None,
    ) -> str:
        action_id = f"action-{story_id}"
        release_id = f"release-{story_id}"
        # The publication's own package: what reader memory reads after the
        # commission that produced it has been cleaned up.
        article_ref = f"publications/{action_id}/article.json"
        record_ref = f"publications/{action_id}/publication.json"
        article = {
            "title": f"Title {story_id}",
            "standfirst": f"Standfirst {story_id}",
        }
        if establishes is not None:
            article.update({"kind": "news", "establishes": establishes})
        article_path = self.newsroom / article_ref
        article_path.parent.mkdir(parents=True, exist_ok=True)
        article_path.write_bytes(_json_bytes(article))
        record_path = self.newsroom / record_ref
        record_path.write_bytes(_json_bytes({
            "schema_version": 1, "story_id": story_id, "cycle_id": f"cycle-{story_id}",
            "beat": "weforge",
        }))

        public_path = f"stories/{story_id}/index.html"
        html = f"<h1>{story_id}</h1>".encode()
        files = {public_path: hashlib.sha256(html).hexdigest()}
        copy_path = f"stories/{story_id}/copy.html"
        if mismatch == "article_path":
            # The retained release holds an identical copy, so only the exact
            # article path binding can tell which page the intent delivered.
            files[copy_path] = files[public_path]
        manifest = {"release_id": release_id, "article": public_path, "files": files}
        manifest_bytes = _json_bytes(manifest)
        publication = self.newsroom / "publications" / action_id
        release = publication / "release"
        (release / public_path).parent.mkdir(parents=True, exist_ok=True)
        (release / public_path).write_bytes(html)
        if mismatch == "article_path":
            (release / copy_path).write_bytes(html)
        (release / "release.json").write_bytes(manifest_bytes)

        manifest_digest = hashlib.sha256(manifest_bytes).hexdigest()
        intent = {
            "action_id": action_id,
            "release_id": release_id,
            "article": {
                "ref": article_ref,
                "sha256": hashlib.sha256(article_path.read_bytes()).hexdigest(),
            },
            "publication": {
                "ref": record_ref,
                "sha256": hashlib.sha256(record_path.read_bytes()).hexdigest(),
            },
            "article_path": public_path,
            "files": files,
            "manifest_sha256": manifest_digest,
            "predecessor_receipt_ref": predecessor,
        }
        if mismatch == "release_id":
            intent["release_id"] = "release-other"
        elif mismatch == "manifest_sha256":
            intent["manifest_sha256"] = "0" * 64
        elif mismatch == "article_sha256":
            intent["files"] = {public_path: "1" * 64}
        elif mismatch == "retained_article_sha256":
            intent["article"] = {"ref": article_ref, "sha256": "2" * 64}
        elif mismatch == "action_id":
            intent["action_id"] = "action-other"
        elif mismatch == "article_path":
            intent["article_path"] = copy_path
        elif mismatch == "manifest_files":
            intent["files"] = {**files, f"stories/{story_id}/extra.html": "4" * 64}
        elif mismatch == "publication_sha256":
            intent["publication"] = {"ref": record_ref, "sha256": "3" * 64}
        elif mismatch == "foreign_package":
            intent["article"] = {"ref": "publications/action-elsewhere/article.json",
                                 "sha256": intent["article"]["sha256"]}
        intent_bytes = _json_bytes(intent)
        (publication / "intent.json").write_bytes(intent_bytes)

        receipt = {
            "action_id": action_id,
            "release_id": release_id,
            "manifest_sha256": manifest_digest,
            "public": {
                "manifest_sha256": manifest_digest,
                "article_sha256": files[public_path],
            },
        }
        if verified_at is not None:
            receipt["verified_at"] = verified_at
            receipt["intent"] = {
                "ref": f"publications/{action_id}/intent.json",
                "sha256": hashlib.sha256(intent_bytes).hexdigest(),
            }
        receipt_ref = f"publications/{action_id}/receipt.json"
        (publication / "receipt.json").write_bytes(_json_bytes(receipt))
        return receipt_ref

    def test_builds_verified_chain_in_delivery_order_with_legacy_defaults(self):
        first = self.publication("first", establishes=None, verified_at=None)
        second = self.publication("second", predecessor=first, establishes=["The second fact."])

        index = build_coverage_index(self.newsroom, {"delivery_ref": second})

        self.assertEqual([entry["sequence"] for entry in index["entries"]], [1, 2])
        self.assertEqual([entry["story_id"] for entry in index["entries"]], ["first", "second"])
        self.assertEqual(index["entries"][0]["verified_at"], None)
        self.assertEqual(index["entries"][0]["establishes"], [])
        self.assertEqual(index["entries"][0]["kind"], None)
        second_entry = index["entries"][1]
        self.assertEqual(second_entry["establishes"], ["The second fact."])
        self.assertEqual(second_entry["beat"], "weforge")
        self.assertEqual(second_entry["cycle_id"], "cycle-second")
        self.assertEqual(second_entry["title"], "Title second")

    def test_each_intent_mismatch_refuses_the_chain(self):
        for mismatch in (
            "release_id", "manifest_sha256", "article_sha256", "retained_article_sha256",
            "action_id", "publication_sha256", "article_path", "manifest_files",
        ):
            with self.subTest(mismatch=mismatch), tempfile.TemporaryDirectory() as temporary:
                self.newsroom = Path(temporary)
                create_newsroom(self.newsroom)
                first = self.publication("first", establishes=["A verified fact."])
                bad = self.publication(
                    "held", predecessor=first, establishes=["An unverified claim."], mismatch=mismatch,
                )

                with self.assertRaisesRegex(CoverageError, f"{bad}.*mismatch"):
                    build_coverage_index(self.newsroom, {"delivery_ref": bad})

    def test_package_must_belong_to_its_own_publication_action(self):
        first = self.publication("first", establishes=["A verified fact."])
        bad = self.publication("held", predecessor=first, establishes=["A claim."],
                               mismatch="foreign_package")

        with self.assertRaisesRegex(CoverageError, "not this publication's own"):
            build_coverage_index(self.newsroom, {"delivery_ref": bad})

    def test_missing_intent_refuses_the_chain(self):
        first = self.publication("first", establishes=["A verified fact."])
        second = self.publication("second", predecessor=first, establishes=["A second fact."])
        (self.newsroom / second).with_name("intent.json").unlink()

        with self.assertRaisesRegex(CoverageError, f"{second}.*no readable"):
            build_coverage_index(self.newsroom, {"delivery_ref": second})

    def test_current_receipt_requires_its_intent_descriptor(self):
        receipt_ref = self.publication("current", establishes=["A verified fact."])
        receipt_path = self.newsroom / receipt_ref
        receipt = json.loads(receipt_path.read_bytes())
        del receipt["intent"]
        receipt_path.write_bytes(_json_bytes(receipt))

        with self.assertRaisesRegex(CoverageError, f"{receipt_ref}.*intent descriptor is missing"):
            build_coverage_index(self.newsroom, {"delivery_ref": receipt_ref})

    def test_substituted_intent_cannot_redirect_the_predecessor_walk(self):
        first = self.publication("first", establishes=["A verified fact."])
        second = self.publication("second", predecessor=first, establishes=["A second fact."])
        substituted = self.publication("substituted", establishes=["A substituted fact."])
        second_intent_path = (self.newsroom / second).with_name("intent.json")
        second_intent = json.loads(second_intent_path.read_bytes())
        second_intent["predecessor_receipt_ref"] = substituted
        second_intent_path.write_bytes(_json_bytes(second_intent))

        with self.assertRaisesRegex(CoverageError, f"{second}.*intent descriptor mismatch"):
            build_coverage_index(self.newsroom, {"delivery_ref": second})

    def test_receipt_chain_cycle_is_a_coverage_refusal(self):
        first = self.publication("first", predecessor="publications/action-second/receipt.json",
                                 establishes=["A first fact."])
        second = self.publication("second", predecessor=first, establishes=["A second fact."])

        with self.assertRaisesRegex(CoverageError, "chain returns to"):
            build_coverage_index(self.newsroom, {"delivery_ref": second})

    def test_cycle_refuses_an_unverified_chain_before_observing_and_can_retry(self):
        from unittest.mock import patch
        from gazette.cycle import CycleError, _capture_new_cycle_baseline

        receipt = self.publication("held", establishes=["An unverified claim."])
        intent_path = (self.newsroom / receipt).with_name("intent.json")
        intent_bytes = intent_path.read_bytes()
        intent_path.unlink()
        record = read_record(self.newsroom)
        record["delivery_ref"] = receipt
        replace_record(self.newsroom, record, record["revision"])
        record = read_record(self.newsroom)
        before = (self.newsroom / "record.json").read_bytes()

        def capture(_config, newsroom):
            return "baselines/new.json", {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=capture) as observed:
            with self.assertRaisesRegex(CycleError, f"{receipt}.*no readable"):
                _capture_new_cycle_baseline(object(), self.newsroom, record, "cycle-new")
            observed.assert_not_called()
            self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
            for directory in ("contexts", "coverage"):
                self.assertEqual(list((self.newsroom / directory).glob("*")), [])

            intent_path.write_bytes(intent_bytes)
            with patch("gazette.observe.change_context", return_value={"schema_version": 1}):
                updated, reused, usable = _capture_new_cycle_baseline(
                    object(), self.newsroom, record, "cycle-new")
        self.assertEqual((updated["stage"], reused, usable), ("observed", False, True))
        self.assertEqual(updated["change_context_ref"], "contexts/cycle-new.json")
        index = json.loads((self.newsroom / updated["coverage_index_ref"]).read_bytes())
        self.assertEqual([entry["story_id"] for entry in index["entries"]], ["held"])

    def test_entries_expose_the_package_article_and_publication_descriptors(self):
        receipt = self.publication("old", establishes=["Earlier explanation."])

        index = build_coverage_index(self.newsroom, {"delivery_ref": receipt})

        entry = index["entries"][0]
        self.assertNotIn("dossier", entry)
        for name in ("article", "publication"):
            descriptor = entry[name]
            self.assertEqual(descriptor["ref"], f"publications/action-old/{name}.json")
            self.assertEqual(
                descriptor["sha256"],
                hashlib.sha256((self.newsroom / descriptor["ref"]).read_bytes()).hexdigest(),
            )

    def test_write_is_content_addressed_idempotent_and_story_ids_are_exposed(self):
        first = self.publication("first", establishes=["The first fact."])
        second = self.publication("second", predecessor=first, establishes=["The second fact."])
        record = {"delivery_ref": second}

        first_ref = write_coverage_index(self.newsroom, record)
        second_ref = write_coverage_index(self.newsroom, record)

        self.assertEqual(first_ref, second_ref)
        payload = (self.newsroom / first_ref).read_bytes()
        self.assertEqual(hashlib.sha256(payload).hexdigest(), Path(first_ref).stem)
        self.assertEqual(delivered_story_ids(json.loads(payload)), {"first", "second"})


if __name__ == "__main__":
    unittest.main()
