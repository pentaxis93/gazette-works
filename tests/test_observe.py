from __future__ import annotations

import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tests.support.fixture import NODE_ID, RID, SeedFixture, listing, make_bare_repo


class ObserveCommandTests(unittest.TestCase):
    """Breaks caught: omitted show=all, lost pages/gaps/heads, and rewrites."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.git_root = self.root / "git"
        self.git_root.mkdir()
        self.head = make_bare_repo(self.git_root)
        self.newsroom = self.root / "newsroom"
        self.rad_home = self.root / "rad"
        self.rad_home.mkdir()
        self.rad_bin = self.root / "bin"
        self.rad_bin.mkdir()
        rad = self.rad_bin / "rad"
        rad.write_text("#!/bin/sh\ncase \"$1\" in --version) echo rad-1 ;; self) [ \"$2\" = --did ] && echo z6Gazette || echo Gazette ;; esac\n", encoding="utf-8")
        rad.chmod(rad.stat().st_mode | stat.S_IXUSR)

    def tearDown(self):
        self.temp.cleanup()

    def config(self, url: str, *, node_id: str = NODE_ID, extra: str = "") -> Path:
        path = self.root / "gazette.toml"
        path.write_text(f'''[seed]
base_url = "{url}"
node_id = "{node_id}"
[identity]
rad_home = "{self.rad_home}"
public_key = "z6Gazette"
alias = "Gazette"
[newsroom]
path = "{self.newsroom}"
[publication]
public_base_url = "https://gazette.example.invalid"
ssh_destination = "fixture-target"
release_root = "{self.root / 'publication'}"
publish_operation = "{self.root / 'publish'}"
{extra}''', encoding="utf-8")
        return path

    def cycle(self, config: Path, cycle: str = "cycle-one") -> subprocess.CompletedProcess[str]:
        env = os.environ | {"PATH": f"{self.rad_bin}:{os.environ['PATH']}"}
        return subprocess.run([sys.executable, "-m", "gazette", "cycle", "--config", str(config), "--cycle", cycle], cwd=Path(__file__).parents[1], text=True, capture_output=True, env=env)

    def manifest(self) -> dict:
        record = json.loads((self.newsroom / "record.json").read_text())
        return json.loads((self.newsroom / record["baseline_ref"]).read_text())

    def git_parent_snapshot(self) -> dict:
        git_dir = self.newsroom / ".git"
        refs = subprocess.run(
            ["git", "--git-dir", str(git_dir), "for-each-ref", "--format=%(refname) %(objectname)"],
            check=True, text=True, capture_output=True).stdout
        packed = git_dir / "packed-refs"
        objects = {path.relative_to(git_dir).as_posix(): path.read_bytes()
                   for path in sorted((git_dir / "objects").rglob("*")) if path.is_file()}
        fetch_head = git_dir / "FETCH_HEAD"
        return {"refs": refs, "packed_refs": packed.read_bytes() if packed.exists() else None,
                "objects": objects,
                "fetch_head": fetch_head.read_bytes() if fetch_head.exists() else None}

    def test_uses_show_all_and_retains_repository(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        self.assertIn("show=all", "\n".join(seed.requests))
        manifest = self.manifest()
        self.assertEqual(manifest["repositories"][RID]["seeded_membership"], {"inventory": True, "listing": True, "policy": True})
        self.assertEqual(manifest["repositories"][RID]["retrieval"]["outcome"], "fetched")
        self.assertTrue(all("sha256" in response and "evidence_digest" in response for response in manifest["responses"]))

    def test_public_activity_is_captured_with_independent_completeness(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]],
                         activity_pages={"issues": [[{"id": str(n)} for n in range(100)],
                                                     [{"id": "last"}]]}) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        activity = manifest["repositories"][RID]["public_activity"]
        self.assertTrue(activity["issues"]["complete"])
        self.assertEqual(len(activity["issues"]["responses"]), 2)
        self.assertFalse(activity["patches"]["complete"])
        self.assertTrue(any(gap.get("activity") == "patches" for gap in manifest["coverage_gaps"]))
        for response in activity["issues"]["responses"]:
            self.assertTrue((self.newsroom / response["evidence_ref"]).is_file())

    def test_listing_count_mismatch_is_an_activity_gap(self):
        item = listing(RID, self.head) | {"issues": {"open": 1, "closed": 4}}
        with SeedFixture(self.git_root, pages=[[item]],
                         activity_pages={"issues": [[{"id": "only-open"}]]}) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        self.assertFalse(manifest["repositories"][RID]["public_activity"]["issues"]["complete"])
        gap = next(g for g in manifest['coverage_gaps'] if g['kind'] == 'public_activity_count_mismatch')
        self.assertEqual((gap['listed_count'], gap['returned_count']), (5, 1))
        self.assertTrue((self.newsroom / gap['listing_evidence_ref']).is_file())

    def test_nested_listing_counts_make_each_contradictory_channel_incomplete(self):
        item = listing(RID, self.head) | {"payloads": {"xyz.radicle.project": {"meta": {
            "issues": {"open": 1, "closed": 4},
            "patches": {"open": 0, "draft": 0, "archived": 0, "merged": 10},
        }}}}
        with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                "issues": [[{"id": "only-open"}]], "patches": [[]]}) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        activity = manifest["repositories"][RID]["public_activity"]
        self.assertFalse(activity["issues"]["complete"])
        self.assertFalse(activity["patches"]["complete"])
        mismatches = {(gap["activity"], gap["listed_count"], gap["returned_count"]): gap
                      for gap in manifest["coverage_gaps"]
                      if gap["kind"] == "public_activity_count_mismatch"}
        self.assertEqual(set(mismatches), {("issues", 5, 1), ("patches", 10, 0)})
        for gap in mismatches.values():
            self.assertTrue((self.newsroom / gap["listing_evidence_ref"]).is_file())
        for channel in activity.values():
            for response in channel["responses"]:
                self.assertTrue((self.newsroom / response["evidence_ref"]).is_file())

    def test_nested_counts_keep_matching_channel_complete_in_both_directions(self):
        cases = (
            ("issues-match", {"issues": {"open": 1}, "patches": {"merged": 2}}, True, False),
            ("patches-match", {"issues": {"open": 2}, "patches": {"merged": 0}}, False, True),
        )
        original_newsroom = self.newsroom
        try:
            for name, counts, issues_complete, patches_complete in cases:
                with self.subTest(name=name):
                    self.newsroom = self.root / f"newsroom-{name}"
                    item = listing(RID, self.head) | {"payloads": {
                        "xyz.radicle.project": {"meta": counts}}}
                    with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                            "issues": [[{"id": "one"}]], "patches": [[]]}) as seed:
                        result = self.cycle(self.config(seed.url), name)
                    self.assertEqual(result.returncode, 4, result.stderr)
                    activity = self.manifest()["repositories"][RID]["public_activity"]
                    self.assertEqual(activity["issues"]["complete"], issues_complete)
                    self.assertEqual(activity["patches"]["complete"], patches_complete)
        finally:
            self.newsroom = original_newsroom

    def test_each_valid_count_location_can_expose_a_contradiction(self):
        item = listing(RID, self.head) | {
            "issues": {"open": 1},
            "payloads": {"xyz.radicle.project": {"meta": {
                "issues": {"open": 5}, "patches": {"merged": 0}}}},
        }
        with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                "issues": [[{"id": "one"}]], "patches": [[]]}) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        activity = manifest["repositories"][RID]["public_activity"]
        self.assertFalse(activity["issues"]["complete"])
        self.assertTrue(activity["patches"]["complete"])
        self.assertTrue(any(gap["kind"] == "public_activity_count_mismatch"
                            and gap["activity"] == "issues" and gap["listed_count"] == 5
                            for gap in manifest["coverage_gaps"]))

    def test_malformed_or_invalid_counts_do_not_claim_zero_or_raise(self):
        invalid_meta = (
            None,
            [],
            {},
            {"issues": None},
            {"issues": {}},
            {"issues": {"open": True}},
            {"issues": {"open": -1}},
            {"issues": {"open": "0"}},
        )
        items = []
        for meta in invalid_meta:
            item = listing(RID, self.head)
            if meta is not None:
                item["payloads"] = {"xyz.radicle.project": {"meta": meta}}
            items.append(item)
        with SeedFixture(self.git_root, pages=[items], activity_pages={
                "issues": [[]], "patches": [[]]}) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        activity = manifest["repositories"][RID]["public_activity"]
        self.assertTrue(activity["issues"]["complete"])
        self.assertTrue(activity["patches"]["complete"])
        self.assertFalse(any(gap["kind"] == "public_activity_count_mismatch"
                             for gap in manifest["coverage_gaps"]))

    def test_repeat_fetch_ignores_conflicting_legacy_tracking_refmap(self):
        from gazette.config import load_config
        from gazette.observe import _fetch
        from gazette.records import create_newsroom
        create_newsroom(self.newsroom)
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            config = load_config(self.config(seed.url))
            source = self.newsroom / 'sources' / RID
            subprocess.run(['git', 'init', '--bare', str(source)], check=True, capture_output=True)
            subprocess.run(['git', '-C', str(source), 'remote', 'add', 'origin', seed.url + '/' + RID + '.git'], check=True)
            # Recreate a source collected by the prior named-remote fetch.
            subprocess.run(['git', '-C', str(source), 'fetch', 'origin', '+refs/*:refs/*'], check=True, capture_output=True)
            work = self.git_root / 'work'
            (work / 'README.md').write_text('changed source\n')
            subprocess.run(['git', '-C', str(work), 'commit', '-am', 'changed'], check=True, capture_output=True)
            remote = self.git_root / (RID + '.git')
            subprocess.run(['git', '-C', str(work), 'push', str(remote), 'HEAD'], check=True, capture_output=True)
            subprocess.run(['git', '--git-dir', str(remote), 'update-server-info'], check=True)
            heads = [{"ref": "refs/heads/main", "commit": self.head}]
            result = _fetch(config, self.newsroom, RID, heads)
            self.assertEqual(result['outcome'], 'fetched', result)
            self.assertTrue(result['delivered_heads'])
            self.assertTrue(heads[0]["retrieved"])
            self.assertIsNotNone(heads[0]["authored_at"])
            self.assertIsNotNone(heads[0]["committed_at"])

    def test_invalid_inherited_source_never_touches_newsroom_parent(self):
        from gazette.config import load_config
        from gazette.observe import capture_baseline
        from gazette.records import create_newsroom

        original_newsroom = self.newsroom
        try:
            for sentinel in (False, True):
                with self.subTest(sentinel_fetch_head=sentinel):
                    self.newsroom = self.root / f"newsroom-parent-{sentinel}"
                    create_newsroom(self.newsroom)
                    subprocess.run(["git", "-C", str(self.newsroom), "config", "user.email", "parent@example.invalid"], check=True)
                    subprocess.run(["git", "-C", str(self.newsroom), "config", "user.name", "Parent"], check=True)
                    (self.newsroom / "parent.txt").write_text("distinctive parent\n", encoding="utf-8")
                    subprocess.run(["git", "-C", str(self.newsroom), "add", "parent.txt"], check=True)
                    subprocess.run(["git", "-C", str(self.newsroom), "commit", "-m", "parent"], check=True, capture_output=True)
                    subprocess.run(["git", "-C", str(self.newsroom), "branch", "distinctive-parent"], check=True)
                    subprocess.run(["git", "-C", str(self.newsroom), "pack-refs", "--all"], check=True)
                    if sentinel:
                        (self.newsroom / ".git" / "FETCH_HEAD").write_bytes(b"sentinel fetch head\n")
                    source = self.newsroom / "sources" / RID
                    subprocess.run(["git", "init", "--bare", str(source)], check=True, capture_output=True)
                    shutil.rmtree(source / "refs")
                    before = self.git_parent_snapshot()
                    item = listing(RID, self.head)
                    with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                            "issues": [[]], "patches": [[]]}) as seed:
                        _ref, manifest = capture_baseline(load_config(self.config(seed.url)), self.newsroom)
                    repository = manifest["repositories"][RID]
                    self.assertEqual(repository["retrieval"]["outcome"], "failed")
                    self.assertIn(str(source), repository["retrieval"]["error"])
                    self.assertIn("bare repository validation", repository["retrieval"]["error"])
                    self.assertTrue(any(gap["kind"] == "retrieval_failed" and gap["rid"] == RID
                                        for gap in manifest["coverage_gaps"]))
                    self.assertFalse(any(f"/{RID}.git" in request for request in seed.requests))
                    self.assertEqual(self.git_parent_snapshot(), before)
                    self.assertNotIn("delivered_heads", repository["retrieval"])
                    observation = repository["head_observations"][0]
                    self.assertNotIn("retrieved", observation)
                    self.assertNotIn("authored_at", observation)
                    self.assertTrue(repository["public_activity"]["issues"]["complete"])
        finally:
            self.newsroom = original_newsroom

    def test_non_bare_inherited_source_is_rejected_before_fetch(self):
        from gazette.config import load_config
        from gazette.observe import capture_baseline
        from gazette.records import create_newsroom

        create_newsroom(self.newsroom)
        source = self.newsroom / "sources" / RID
        subprocess.run(["git", "init", str(source)], check=True, capture_output=True)
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]], activity_pages={
                "issues": [[]], "patches": [[]]}) as seed:
            _ref, manifest = capture_baseline(load_config(self.config(seed.url)), self.newsroom)
        retrieval = manifest["repositories"][RID]["retrieval"]
        self.assertEqual(retrieval["outcome"], "failed")
        self.assertIn("bare repository validation", retrieval["error"])
        self.assertFalse(any(f"/{RID}.git" in request for request in seed.requests))

    def test_fresh_baselines_retain_contradictions_and_invalid_source_gaps_in_context(self):
        from gazette.config import load_config
        from gazette.observe import capture_baseline, change_context
        from gazette.records import create_newsroom

        create_newsroom(self.newsroom)
        subprocess.run(["git", "-C", str(self.newsroom), "config", "user.email", "parent@example.invalid"], check=True)
        subprocess.run(["git", "-C", str(self.newsroom), "config", "user.name", "Parent"], check=True)
        (self.newsroom / "parent.txt").write_text("acceptance parent\n", encoding="utf-8")
        subprocess.run(["git", "-C", str(self.newsroom), "add", "parent.txt"], check=True)
        subprocess.run(["git", "-C", str(self.newsroom), "commit", "-m", "parent"], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(self.newsroom), "branch", "acceptance-parent"], check=True)
        subprocess.run(["git", "-C", str(self.newsroom), "pack-refs", "--all"], check=True)
        (self.newsroom / ".git" / "FETCH_HEAD").write_bytes(b"acceptance sentinel\n")
        source = self.newsroom / "sources" / RID
        subprocess.run(["git", "init", "--bare", str(source)], check=True, capture_output=True)
        shutil.rmtree(source / "refs")
        parent_before = self.git_parent_snapshot()
        item = listing(RID, self.head) | {"payloads": {"xyz.radicle.project": {"meta": {
            "issues": {"open": 1, "closed": 4}, "patches": {"merged": 10},
        }}}}
        with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                "issues": [[{"id": "one"}]], "patches": [[]]}) as seed:
            config = load_config(self.config(seed.url))
            first_ref, first = capture_baseline(config, self.newsroom)
            first_bytes = (self.newsroom / first_ref).read_bytes()
            second_ref, second = capture_baseline(config, self.newsroom)
            context = change_context(self.newsroom, second_ref)
        self.assertNotEqual(first_ref, second_ref)
        self.assertEqual(context["previous"]["ref"], first_ref)
        self.assertEqual((self.newsroom / first_ref).read_bytes(), first_bytes)
        self.assertEqual(self.git_parent_snapshot(), parent_before)
        change = context["changes"][0]
        self.assertEqual(change["public_activity"]["issues"]["comparison"], "unavailable")
        self.assertEqual(change["public_activity"]["patches"]["comparison"], "unavailable")
        for gaps in (context["gaps"]["previous"], context["gaps"]["current"]):
            self.assertTrue(any(gap["kind"] == "retrieval_failed" for gap in gaps))
            self.assertEqual({(gap["activity"], gap["listed_count"], gap["returned_count"])
                              for gap in gaps if gap["kind"] == "public_activity_count_mismatch"},
                             {("issues", 5, 1), ("patches", 10, 0)})
        self.assertEqual(first["baseline_id"], Path(first_ref).stem)
        self.assertEqual(second["baseline_id"], Path(second_ref).stem)
        self.assertTrue(json.dumps(context, sort_keys=True))

    def test_fresh_baselines_compare_each_independently_complete_channel(self):
        from gazette.config import load_config
        from gazette.observe import capture_baseline, change_context
        from gazette.records import create_newsroom

        original_newsroom = self.newsroom
        cases = (
            ("issues-usable", {"issues": {"open": 1}, "patches": {"merged": 2}}, "issues", "patches"),
            ("patches-usable", {"issues": {"open": 2}, "patches": {"merged": 0}}, "patches", "issues"),
        )
        try:
            for name, counts, usable, unavailable in cases:
                with self.subTest(name=name):
                    self.newsroom = self.root / name
                    create_newsroom(self.newsroom)
                    item = listing(RID, self.head) | {"payloads": {
                        "xyz.radicle.project": {"meta": counts}}}
                    with SeedFixture(self.git_root, pages=[[item]], activity_pages={
                            "issues": [[{"id": "one"}]], "patches": [[]]}) as seed:
                        config = load_config(self.config(seed.url))
                        first_ref, _first = capture_baseline(config, self.newsroom)
                        second_ref, _second = capture_baseline(config, self.newsroom)
                        context = change_context(self.newsroom, second_ref)
                    self.assertEqual(context["previous"]["ref"], first_ref)
                    activity = context["changes"][0]["public_activity"]
                    self.assertEqual(activity[usable]["comparison"], "unchanged")
                    self.assertEqual(activity[unavailable]["comparison"], "unavailable")
        finally:
            self.newsroom = original_newsroom

    def test_head_observation_retains_listing_response_capture(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        response = next(item for item in manifest["responses"] if "/api/v1/repos?" in item["url"])
        observation = manifest["repositories"][RID]["head_observations"][0]
        self.assertEqual(observation["captured_at"], response["captured_at"])
        self.assertEqual(observation["evidence_ref"], response["evidence_ref"])

    def test_absent_advertised_head_is_an_observation_gap(self):
        absent = "a" * 40
        with SeedFixture(self.git_root, pages=[[listing(RID, absent)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        retrieval = manifest["repositories"][RID]["retrieval"]
        self.assertEqual(retrieval["outcome"], "fetched_with_gaps")
        self.assertFalse(manifest["repositories"][RID]["head_observations"][0]["retrieved"])
        self.assertTrue(any(gap["kind"] == "observed_head_not_retrieved" and gap["commit"] == absent
                            for gap in manifest["coverage_gaps"]))

    def test_retrieval_records_delivered_heads_separately_from_advertised_heads(self):
        advertised = "b" * 40
        with SeedFixture(self.git_root, pages=[[listing(RID, advertised)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        repository = self.manifest()["repositories"][RID]
        delivered = repository["retrieval"]["delivered_heads"]
        self.assertTrue(delivered)
        self.assertNotEqual(set(delivered.values()), {advertised})
        self.assertEqual(repository["head_observations"][0]["commit"], advertised)

    def test_endpoint_failure_records_blocker_and_inspect_surfaces_blocked_state(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]],
                         fail_path="/api/v1/node/policies/repos") as seed:
            config = self.config(seed.url)
            result = self.cycle(config)
            inspect = subprocess.run([sys.executable, "-m", "gazette", "inspect", "--config", str(config), "--cycle", "cycle-one"],
                                     cwd=Path(__file__).parents[1], text=True, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(inspect.returncode, 0, inspect.stderr)
        record = json.loads((self.newsroom / "record.json").read_text())
        self.assertEqual(record["stage"], "blocked")
        self.assertIsNotNone(record["baseline_ref"])
        manifest = json.loads((self.newsroom / record["baseline_ref"]).read_text())
        self.assertFalse(manifest["usable"])
        self.assertEqual(manifest["blocker"]["path"], "/api/v1/node/policies/repos")
        self.assertIn('"stage": "blocked"', inspect.stdout)
        self.assertIn('"blocker"', inspect.stdout)

    def test_blocked_cycle_retries_and_clears_blocker_when_seed_recovers(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]],
                         fail_path="/api/v1/node/policies/repos") as seed:
            config = self.config(seed.url)
            first = self.cycle(config)
            seed.fail_path = None
            second = self.cycle(config)
        self.assertEqual(first.returncode, 2, first.stderr)
        self.assertEqual(second.returncode, 4, second.stderr)
        record = json.loads((self.newsroom / "record.json").read_text())
        self.assertEqual(record["stage"], "observed")
        self.assertNotIn("blocker", record)
        self.assertNotIn("reused", second.stdout)
        self.assertGreaterEqual(seed.requests.count("/api/v1/node"), 2)

    def test_for_each_ref_failure_is_recorded_as_retrieval_gap(self):
        from gazette.observe import _fetch
        from gazette.config import Config
        config = Config(seed_url="https://seed.invalid", node_id=NODE_ID,
                        rad_home=self.rad_home, public_key="z6Gazette", alias="Gazette",
                        newsroom=self.newsroom)
        source = self.newsroom / "sources" / RID
        source.mkdir(parents=True)
        def run(command, **kwargs):
            if "rev-parse" in command:
                return subprocess.CompletedProcess(command, 0, stdout="true\n", stderr="")
            if "for-each-ref" in command:
                raise subprocess.CalledProcessError(128, command, stderr="ref listing failed")
            return subprocess.CompletedProcess(command, 0, stdout="", stderr="")
        with patch("gazette.observe.subprocess.run", side_effect=run):
            result = _fetch(config, self.newsroom, RID, [])
        self.assertEqual(result, {"outcome": "failed", "error": "ref listing failed"})

    def test_paginates_and_keeps_changed_head_observations(self):
        newer = "b" * 40
        first_page = [listing(RID, self.head) for _ in range(100)]
        with SeedFixture(self.git_root, pages=[first_page, [listing(RID, newer)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        heads = [item["commit"] for item in manifest["repositories"][RID]["head_observations"]]
        self.assertEqual((len(heads), heads[0], heads[-1]), (101, self.head, newer))
        self.assertTrue(any(gap["kind"] == "head_changed_during_collection" for gap in manifest["coverage_gaps"]))

    def test_html_spa_fallback_is_never_accepted_as_a_git_retrieval(self):
        """A seed that answers a non-.git path with 200 HTML must not count as retrieval.

        The live seed routes only ``/<rid>.git`` to radicle-httpd; any other path
        falls through to the Explorer single-page app, which answers 200 with HTML.
        A collector that appended no ``.git``, or that trusted the status code,
        would record an HTML page as retrieved source material.
        """
        spa = self.git_root / "rad:z6TESTrepository"
        spa.mkdir()
        (spa / "info").mkdir()
        (spa / "info" / "refs").write_text("<!doctype html><html><body>explorer</body></html>", encoding="utf-8")
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        retrieval = manifest["repositories"][RID]["retrieval"]
        self.assertEqual(retrieval["outcome"], "fetched")
        self.assertTrue(retrieval["delivered_heads"], "the .git endpoint must deliver refs")
        self.assertTrue(any("%s.git" % RID in request for request in seed.requests))

    def test_missing_git_repository_is_a_retrieval_gap(self):
        missing = "rad:z6Missing"
        with SeedFixture(self.git_root, pages=[[listing(missing, "a" * 40)]], inventory=[missing]) as seed:
            result = self.cycle(self.config(seed.url))
        self.assertEqual(result.returncode, 4, result.stderr)
        manifest = self.manifest()
        self.assertEqual(manifest["repositories"][missing]["seeded_membership"]["inventory"], True)
        self.assertEqual(manifest["repositories"][missing]["retrieval"]["outcome"], "failed")
        self.assertTrue(any(gap["kind"] == "retrieval_failed" and gap["rid"] == missing for gap in manifest["coverage_gaps"]))

    def test_repeat_reuses_baseline_without_rewriting_evidence(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            first = self.cycle(self.config(seed.url))
            evidence = next((self.newsroom / "evidence").iterdir())
            before = (evidence.stat().st_ino, evidence.stat().st_mtime_ns)
            second = self.cycle(self.config(seed.url))
        self.assertEqual(first.returncode, 4, first.stderr)
        self.assertEqual(second.returncode, 4, second.stderr)
        self.assertIn("reused", second.stdout)
        self.assertEqual((evidence.stat().st_ino, evidence.stat().st_mtime_ns), before)
        self.assertEqual(seed.requests.count("/api/v1/node"), 2)

    def test_bad_identity_or_seed_fails_before_newsroom_write(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]], node_id="wrong") as seed:
            result = self.cycle(self.config(seed.url))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("seed node ID", result.stderr)
        self.assertFalse(self.newsroom.exists())

    def test_missing_profile_wrong_key_and_wrong_alias_fail_before_newsroom_write(self):
        with SeedFixture(self.git_root, pages=[]) as seed:
            self.rad_home.rmdir()
            missing = self.cycle(self.config(seed.url))
            self.rad_home.mkdir()
            wrong_key = self.config(seed.url)
            wrong_key.write_text(wrong_key.read_text().replace("z6Gazette", "z6Wrong"), encoding="utf-8")
            key_result = self.cycle(wrong_key)
            wrong_alias = self.config(seed.url)
            wrong_alias.write_text(wrong_alias.read_text().replace('alias = "Gazette"', 'alias = "Other"'), encoding="utf-8")
            alias_result = self.cycle(wrong_alias)
        self.assertIn("RAD_HOME", missing.stderr)
        self.assertIn("public key", key_result.stderr)
        self.assertIn("alias", alias_result.stderr)
        self.assertFalse(self.newsroom.exists())

    def test_strict_config_rejects_editorial_key(self):
        with SeedFixture(self.git_root, pages=[]) as seed:
            result = self.cycle(self.config(seed.url, extra="headline = \"smuggled\"\n"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("headline", result.stderr)
        self.assertFalse(self.newsroom.exists())

    def test_agent_configuration_errors_are_reported_before_newsroom_write(self):
        legacy = '[agent]\nharness = "codex"\nmodel = "gpt-fixture"\neffort = "high"\n'
        missing = (f'[agents]\ncatalog = "{self.root / "absent-agent-types.toml"}"\n[agents.stages]\n'
                   'find = "advanced"\ncommission = "general"\ninvestigate = "general"\nwrite = "advanced"\n'
                   'challenge = "general"\nedit = "general"\n')
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            old = self.cycle(self.config(seed.url, extra=legacy))
            absent = self.cycle(self.config(seed.url, extra=missing))
        self.assertEqual(old.returncode, 2)
        self.assertIn("[agent] is no longer supported", old.stderr)
        self.assertEqual(absent.returncode, 2)
        self.assertIn("agent catalog", absent.stderr)
        self.assertFalse(self.newsroom.exists())

    def test_inspect_does_not_read_the_agent_catalog(self):
        missing = (f'[agents]\ncatalog = "{self.root / "absent-agent-types.toml"}"\n[agents.stages]\n'
                   'find = "advanced"\ncommission = "general"\ninvestigate = "general"\nwrite = "advanced"\n'
                   'challenge = "general"\nedit = "general"\n')
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            self.assertEqual(self.cycle(self.config(seed.url)).returncode, 4)
            inspect = subprocess.run([sys.executable, "-m", "gazette", "inspect", "--config",
                                      str(self.config(seed.url, extra=missing))],
                                     cwd=Path(__file__).parents[1], text=True, capture_output=True)
        self.assertEqual(inspect.returncode, 0, inspect.stderr)
        self.assertEqual(json.loads(inspect.stdout)["editorial_contract"], 8)

    def test_new_cycle_is_refused_and_inspect_never_uses_network(self):
        with SeedFixture(self.git_root, pages=[[listing(RID, self.head)]]) as seed:
            first = self.cycle(self.config(seed.url))
            different = self.cycle(self.config(seed.url), "cycle-two")
            before_inspect = len(seed.requests)
            inspect = subprocess.run([sys.executable, "-m", "gazette", "inspect", "--config", str(self.config(seed.url)), "--cycle", "cycle-one"], cwd=Path(__file__).parents[1], text=True, capture_output=True)
        self.assertEqual(first.returncode, 4, first.stderr)
        self.assertNotEqual(different.returncode, 0)
        self.assertIn("unfinished", different.stderr)
        self.assertEqual(inspect.returncode, 0, inspect.stderr)
        self.assertIn('"settlement": "unfinished"', inspect.stdout)
        self.assertEqual(len(seed.requests), before_inspect)
