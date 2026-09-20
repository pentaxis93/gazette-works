from __future__ import annotations

import json
import os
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
        self.run = self.root / "weforge-run"
        self.run.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
        self.run.chmod(self.run.stat().st_mode | stat.S_IXUSR)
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
[run]
distribution = "{self.run}"
routing_config = "{self.root / 'routing.json'}"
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
            result = _fetch(config, self.newsroom, RID, [])
            self.assertEqual(result['outcome'], 'fetched', result)
            self.assertTrue(result['delivered_heads'])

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
                        newsroom=self.newsroom, run_distribution=self.run,
                        routing_config=self.root / "routing.json")
        source = self.newsroom / "sources" / RID
        source.mkdir(parents=True)
        def run(command, **kwargs):
            if command[-3] == "for-each-ref":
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
