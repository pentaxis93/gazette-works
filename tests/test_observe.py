from __future__ import annotations

import json
import os
import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

from gazette.config import Config, PublicationConfig
from gazette.observe import (ObservationError, _evidence, capture_baseline,
                             change_context, read_baseline, verify_seed)
from gazette.records import _fsync_directory, create_newsroom
from tests.support.fixture import NODE_ID, RID, SeedFixture, listing, make_bare_repo


class ObserveTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.head = make_bare_repo(self.root); self.newsroom = self.root / "newsroom"; create_newsroom(self.newsroom)

    def tearDown(self): self.temporary.cleanup()

    def config(self, url, node=NODE_ID):
        return Config(url, node, self.root, "key", "Gazette", self.newsroom,
                      PublicationConfig("https://gazette.invalid", "host", Path("/srv"), Path("/op")))

    def test_captures_seed_inventory_repository_and_public_activity(self):
        pages = [[listing(RID, self.head)]]
        with SeedFixture(self.root, pages=pages, activity_pages={"issues": [[]], "patches": [[]]}) as seed:
            reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        self.assertTrue((self.newsroom / reference).is_file())
        repository = manifest["repositories"][RID]
        self.assertEqual(repository["retrieval"]["outcome"], "fetched")
        self.assertTrue(repository["public_activity"]["issues"]["complete"])

    def test_public_activity_includes_merged_and_closed_items(self):
        patches = [{"id": "a", "state": {"status": "open"}},
                   {"id": "b", "state": {"status": "merged"}},
                   {"id": "c", "state": {"status": "archived"}}]
        with SeedFixture(self.root, pages=[[listing(RID, self.head)]],
                         activity_pages={"issues": [[]], "patches": [patches]}) as seed:
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        self.assertEqual(manifest["repositories"][RID]["public_activity"]["patches"]["returned_count"], 3)

    def test_response_bytes_are_retained_by_digest(self):
        with SeedFixture(self.root, pages=[[listing(RID, self.head)]]) as seed:
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        for response in manifest["responses"]:
            self.assertTrue((self.newsroom / response["evidence_ref"]).is_file())

    def test_seed_identity_mismatch_stops_observation(self):
        with SeedFixture(self.root, pages=[], node_id="other") as seed:
            with self.assertRaisesRegex(ObservationError, "node ID"):
                verify_seed(self.config(seed.url))

    def test_missing_activity_is_an_explicit_gap(self):
        fail = f"/api/v1/repos/{RID}/issues"
        with SeedFixture(self.root, pages=[[listing(RID, self.head)]], fail_path=fail) as seed:
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        self.assertIn("public_activity_unavailable", {gap["kind"] for gap in manifest["coverage_gaps"]})

    def test_change_context_compares_current_with_prior_observation(self):
        with SeedFixture(self.root, pages=[[listing(RID, self.head)]]) as seed:
            first, _ = capture_baseline(self.config(seed.url), self.newsroom)
            second, _ = capture_baseline(self.config(seed.url), self.newsroom)
        context = change_context(self.newsroom, second)
        self.assertEqual(context["mode"], "comparison")
        self.assertEqual(context["previous"]["ref"], first)

    def test_invalid_repository_ids_are_recorded_without_filesystem_or_git_use(self):
        outside = self.root / "outside.git"
        invalid = [str(outside), "../../outside.git", "rad:z/escape", "rad:z\x00bad", "not-a-rid"]
        pages = [[{"rid": value, "refs": {"refs": {}}} for value in invalid]]
        policies = [{"rid": value} for value in invalid]
        with SeedFixture(self.root, pages=pages, inventory=invalid, policies=policies) as seed, \
                patch("gazette.observe.subprocess.run") as run:
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        self.assertFalse(run.called)
        self.assertFalse(outside.exists())
        self.assertEqual(manifest["repositories"], {})
        self.assertEqual(
            {gap["kind"] for gap in manifest["coverage_gaps"]},
            {"invalid_repository_id"},
        )

    def test_malformed_repository_response_containers_make_observation_unusable(self):
        cases = (
            ({"not": "an array"}, [], []),
            ([], {"not": "an array"}, []),
            ([], [], {"not": "an array"}),
        )
        for inventory, policies, pages in cases:
            with self.subTest(inventory=inventory, policies=policies, pages=pages):
                with SeedFixture(self.root, pages=[pages], inventory=inventory,
                                 policies=policies) as seed:
                    reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
                self.assertFalse(manifest["usable"])
                self.assertIn("array", manifest["blocker"]["error"])
                self.assertEqual(read_baseline(self.newsroom, reference), manifest)

    def test_malformed_policy_and_listing_elements_do_not_supply_repository_ids(self):
        with SeedFixture(self.root, pages=[[RID]], inventory=[], policies=[RID]) as seed:
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        self.assertEqual(manifest["repositories"], {})
        self.assertEqual(
            [gap["kind"] for gap in manifest["coverage_gaps"]],
            ["invalid_repository_entry", "invalid_repository_entry"],
        )

    def test_invalid_observed_heads_never_reach_git(self):
        real_run = subprocess.run
        cases = ("option", "short", "control", "invalid-ref")
        for index, case in enumerate(cases):
            outside = self.root / f"outside-{index}"
            commit = {
                "option": f"--output={outside}",
                "short": "0" * 39,
                "control": "0" * 40 + "\n",
                "invalid-ref": self.head,
            }[case]
            ref = "refs/heads/bad\nname" if case == "invalid-ref" else "refs/heads/main"
            with self.subTest(commit=commit, ref=ref):
                page = [{"rid": RID, "refs": {"refs": {ref: commit}}}]
                with SeedFixture(self.root, pages=[page]) as seed, \
                        patch("gazette.observe.subprocess.run", side_effect=real_run) as run:
                    _reference, manifest = capture_baseline(
                        self.config(seed.url), self.newsroom)
                self.assertFalse(outside.exists())
                self.assertIn(
                    "invalid_observed_head",
                    {gap["kind"] for gap in manifest["coverage_gaps"]},
                )
                for invocation in run.call_args_list:
                    arguments = invocation.args[0]
                    self.assertNotIn(commit, arguments)
                    self.assertNotIn(ref, arguments)

    def test_noncommit_observed_object_is_a_retrieval_gap(self):
        blob = subprocess.run(
            ["git", "--git-dir", str(self.root / f"{RID}.git"),
             "rev-parse", "HEAD:README.md"],
            check=True, text=True, capture_output=True,
        ).stdout.strip()
        commands = []
        real_run = subprocess.run

        def run(*args, **kwargs):
            result = real_run(*args, **kwargs)
            if "show" in args[0]:
                commands.append(result)
            return result

        with SeedFixture(self.root, pages=[[listing(RID, blob)]]) as seed, \
                patch("gazette.observe.subprocess.run", side_effect=run):
            _reference, manifest = capture_baseline(self.config(seed.url), self.newsroom)
        repository = manifest["repositories"][RID]
        self.assertEqual(repository["retrieval"]["outcome"], "fetched_with_gaps")
        self.assertIn(
            "observed_head_not_retrieved",
            {gap["kind"] for gap in manifest["coverage_gaps"]},
        )
        self.assertEqual(len(commands), 1)
        self.assertNotEqual(commands[0].returncode, 0)
        self.assertLess(len(commands[0].stdout), 128)

    def test_observation_evidence_survives_interruption_at_immutable_install(self):
        payload = b"complete response bytes"
        original_link = os.link
        for boundary in ("before", "after"):
            with self.subTest(boundary=boundary):
                newsroom = self.root / f"newsroom-{boundary}"
                create_newsroom(newsroom)
                interrupted = {"value": False}

                def link(source, target):
                    if not interrupted["value"]:
                        interrupted["value"] = True
                        if boundary == "after":
                            original_link(source, target)
                        raise RuntimeError(f"interrupted {boundary} install")
                    return original_link(source, target)

                with patch("gazette.records.os.link", side_effect=link):
                    with self.assertRaisesRegex(RuntimeError, "interrupted"):
                        _evidence(newsroom, payload)
                with patch("gazette.records._fsync_directory",
                           wraps=_fsync_directory) as sync_directory:
                    digest = _evidence(newsroom, payload)
                self.assertEqual((newsroom / "evidence" / digest).read_bytes(), payload)
                sync_directory.assert_any_call(newsroom / "evidence")

    def test_baseline_validation_rejects_changed_or_missing_evidence(self):
        with SeedFixture(self.root, pages=[[listing(RID, self.head)]]) as seed:
            reference, _manifest = capture_baseline(self.config(seed.url), self.newsroom)
        manifest = json.loads((self.newsroom / reference).read_text())
        evidence = self.newsroom / manifest["responses"][0]["evidence_ref"]
        evidence.unlink()
        with self.assertRaisesRegex(ObservationError, "evidence"):
            read_baseline(self.newsroom, reference)


if __name__ == "__main__": unittest.main()
