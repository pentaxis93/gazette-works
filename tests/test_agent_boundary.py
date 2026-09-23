"""Gazette's direct editorial-agent boundary with a deterministic fake harness."""

from __future__ import annotations

import base64
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import ssl
import subprocess
import sys
import time
import unittest
from unittest.mock import patch
from urllib.request import urlopen

from tests import test_publish
from tests.support.catalog import STAGES, agents_config, write_catalog
from tests.test_publish import OPS_PUBLISH, LocalHTTPS


ROOT = Path(__file__).parents[1]
FAKE_AGENT = Path(__file__).with_name("support") / "fake_agent.py"
SIX = ["find", "commission", "investigate", "write", "challenge", "edit"]

COORDINATOR = r'''
import json, os, sys
from pathlib import Path
from unittest.mock import patch
from gazette.config import AgentsConfig, Config, PublicationConfig
from gazette.cycle import run_editorial_cycle
from gazette import agents

args = json.loads(sys.argv[1])
config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path(args["root"]),
                public_key="z6fixture", alias="Gazette", newsroom=Path(args["newsroom"]),
                publication=PublicationConfig("https://gazette.example.invalid", "fixture-target",
                                              Path(args["target"]), Path(args["publish"])),
                agents=AgentsConfig(Path(args["catalog"]), "high", args["stages"]))
inject = args.get("inject")
real_launch = agents.launch
if inject == "before-spawn":
    patch("gazette.agents.launch", side_effect=lambda *a, **k: os._exit(9)).start()
elif inject == "before-release":
    patch("gazette.agents.start_token", side_effect=lambda pid: os._exit(9)).start()
elif inject and inject.startswith("before-apply"):
    # "before-apply[:stage[:n]]" dies after the n-th launch of that stage settles.
    parts = inject.split(":")
    stage = parts[1] if len(parts) > 1 else "find"
    nth = int(parts[2]) if len(parts) > 2 else 1
    launched = []
    def launch_then_die(*a, **k):
        facts = real_launch(*a, **k)
        launched.append(k["facts"]["stage"])
        if launched[-1] == stage and launched.count(stage) == nth:
            os._exit(9)
        return facts
    patch("gazette.agents.launch", side_effect=launch_then_die).start()
sys.exit(run_editorial_cycle(config, "cycle-1"))
'''


def _sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _fingerprint(root: Path) -> dict[str, str]:
    """Every newsroom file's digest, except the empty lock file taking the lock creates."""
    return {p.relative_to(root).as_posix(): _sha(p) for p in sorted(root.rglob("*"))
            if p.is_file() and p.name != ".gazette.lock"}


class AgentNewsroom:
    """An observed current-contract newsroom, a fixture catalog and fake codex/claude harnesses."""

    setUp_publisher = test_publish.PublisherTests.setUp
    tearDown = test_publish.PublisherTests.tearDown

    def setUp(self):
        from gazette.coverage import write_coverage_index
        from gazette.records import create_newsroom, read_record, replace_record

        self.setUp_publisher()
        create_newsroom(self.newsroom)
        (self.newsroom / "baselines" / "baseline.json").write_text(
            json.dumps({"schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": []}),
            encoding="utf-8")
        record = read_record(self.newsroom)
        record.update({"active_cycle": "cycle-1", "stage": "observed", "baseline_ref": "baselines/baseline.json",
                       "change_context_ref": "baselines/baseline.json", "editorial_contract": 8})
        record["coverage_index_ref"] = write_coverage_index(self.newsroom, record)
        replace_record(self.newsroom, record, record["revision"])
        for name in ("codex", "claude"):
            shutil.copyfile(FAKE_AGENT, self.bin / name)
            (self.bin / name).chmod(0o755)
        self.gate = self.root / "gate"
        self.gate.mkdir()
        self.catalog = write_catalog(self.root / "agent-types.toml")
        self.environment = self.environment | {
            "PYTHONPATH": str(ROOT), "PYTHONDONTWRITEBYTECODE": "1",
            "GAZETTE_FAKE_SOURCE_URL": "https://example.invalid/source", "GAZETTE_FAKE_GATE": str(self.gate),
        }

    def config(self, url: str = "https://gazette.example.invalid", *, stages: dict | None = None,
               effort: str = "high"):
        from gazette.config import Config, PublicationConfig

        return Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=self.root,
                      public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                      publication=PublicationConfig(url, "fixture-target", self.target, OPS_PUBLISH),
                      agents=agents_config(self.catalog, effort=effort, stages=stages or STAGES))

    def env(self, plan: dict | None = None, **extra):
        return self.environment | {"GAZETTE_FAKE_PLAN": json.dumps(plan or {})} | extra

    def record(self):
        from gazette.records import read_record

        return read_record(self.newsroom)

    def cycle(self, plan: dict | None = None, config=None, cycle_id: str = "cycle-1", **extra) -> int:
        from gazette.cycle import run_editorial_cycle

        with patch.dict(os.environ, self.env(plan, **extra), clear=True):
            return run_editorial_cycle(config or self.config(), cycle_id)

    def keeping_working_material(self):
        """Suspend end-of-commission cleanup so a test can inspect what it removes."""
        return patch("gazette.cycle._settle_working_material", side_effect=lambda _config, record: record)

    def invocations(self) -> list[Path]:
        directory = self.newsroom / "invocations"
        return sorted(directory.iterdir()) if directory.exists() else []

    def stages(self) -> list[str]:
        return [path.name.split("-")[1] for path in self.invocations()]

    def notes(self, directory: Path) -> dict:
        return json.loads((directory / "fake-agent.json").read_text(encoding="utf-8"))

    def launch(self, directory: Path) -> dict:
        return json.loads((directory / "launch.json").read_text(encoding="utf-8"))

    def coordinator(self, plan: dict | None = None, inject: str | None = None, **extra) -> subprocess.Popen:
        args = {"root": str(self.root), "newsroom": str(self.newsroom), "target": str(self.target),
                "publish": str(OPS_PUBLISH), "inject": inject, "catalog": str(self.catalog), "stages": STAGES}
        return subprocess.Popen([sys.executable, "-c", COORDINATOR, json.dumps(args)], cwd=ROOT,
                                env=self.env(plan, **extra), stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def wait_for(self, predicate, what: str, timeout: float = 20.0):
        deadline = time.monotonic() + timeout
        while not predicate():
            if time.monotonic() >= deadline:
                self.fail(f"timed out waiting for {what}")
            time.sleep(0.02)

    def gone(self, pid: int) -> bool:
        from gazette.agents import start_token

        return start_token(pid) is None

    def assert_blocked(self, stage: str, reason: str):
        record = self.record()
        self.assertEqual(record["stage"], "blocked")
        blocker = record["blocker"]
        self.assertEqual((blocker["kind"], blocker["stage"]), ("agent_failure", stage))
        self.assertIn(reason, blocker["reason"])
        self.assertTrue((self.newsroom / blocker["invocation_dir"]).is_dir())
        self.assertIsNone(record["editorial_outcome"])
        return record


class AgentBoundaryTests(AgentNewsroom, unittest.TestCase):
    # Complete cycles --------------------------------------------------------

    def test_six_stage_approval_publishes_exact_article_with_readback(self):
        with LocalHTTPS(self.target, self.root) as server, self.keeping_working_material():
            self.environment |= {"SSL_CERT_FILE": str(server.certificate),
                                 "GAZETTE_FAKE_SOURCE_URL": server.url + "/source"}
            self.assertEqual(self.cycle(config=self.config(server.url)), 0)
            record = self.record()
            self.assertEqual(record["stage"], "settled")
            outcome = record["editorial_outcome"]
            self.assertEqual(outcome["kind"], "approved")
            self.assertEqual(outcome["article_ref"], record["article_ref"])
            self.assertEqual(record["publication"]["status"], "delivered")

            find, commission, investigate, write, challenge, edit = self.invocations()
            dossier = json.loads((self.newsroom / record["dossier_ref"]).read_text())
            self.assertEqual(dossier["challenge"]["article_ref"], record["article_ref"])
            intent = json.loads((self.newsroom / record["publication"]["intent_ref"]).read_text())
            receipt = json.loads((self.newsroom / record["publication"]["receipt_ref"]).read_text())
            preview = json.loads((self.newsroom / record["preview_ref"]).read_text())
            # The intent names the publication's own package, not the commission's
            # working article and dossier.
            action = record["publication"]["action_id"]
            self.assertEqual(intent["article"]["ref"], f"publications/{action}/article.json")
            self.assertEqual(intent["publication"]["ref"], f"publications/{action}/publication.json")
            self.assertNotIn("dossier", intent)
            self.assertEqual(intent["article"]["sha256"], _sha(self.newsroom / record["article_ref"]))
            self.assertEqual(preview["article"]["ref"], record["article_ref"])
            self.assertEqual(preview["article"]["sha256"], intent["article"]["sha256"])
            current = self.target / "current"
            for name, digest in preview["files"].items():
                self.assertEqual(_sha(current / name), digest)
            self.assertEqual(_sha(current / "release.json"), intent["manifest_sha256"])
            self.assertEqual(receipt["manifest_sha256"], intent["manifest_sha256"])
            manifest = json.loads((current / "release.json").read_text())
            context = ssl.create_default_context(cafile=str(server.certificate))
            with urlopen(f"{server.url}/{manifest['article']}", context=context) as response:
                public = response.read()
            self.assertEqual(hashlib.sha256(public).hexdigest(), receipt["public"]["article_sha256"])
            self.assertEqual(hashlib.sha256(public).hexdigest(), manifest["files"][manifest["article"]])

        # Six separate processes; each echoed a still-current assignment and passed check.
        notes = [self.notes(directory) for directory in (find, commission, investigate, write, challenge, edit)]
        self.assertEqual([n["stage"] for n in notes], SIX)
        self.assertEqual(len({n["pid"] for n in notes}), 6)
        for note in notes:
            self.assertEqual(note["check_exit"], 0, note["check_stderr"])
            self.assertEqual(note["assignment_expected_record"]["sha256"], note["record_sha256_at_start"])
        # The challenger saved its reader assessment before its outcome, through the helper.
        self.assertEqual(notes[4]["reader_assessment_exit"], 0)
        self.assertTrue(notes[4]["reader_assessment_saved_before_outcome"])
        self.assertTrue((self.newsroom / dossier["challenge"]["reader_assessment"]["ref"]).is_file())
        # It received its own references and the exact article, not another stage's process output.
        prompt = (challenge / "prompt.txt").read_text()
        self.assertIn(record["article_ref"], prompt)
        self.assertIn(record["preview_ref"], prompt)
        for other in (find, commission, investigate, write, edit):
            self.assertNotIn(other.name, prompt)
        for directory in (find, commission, investigate, write, challenge, edit):
            text = (directory / "prompt.txt").read_text().casefold()
            self.assertNotIn("superpowers", text)
            self.assertEqual(self.launch(directory)["argv"][1:3], ["exec", "--dangerously-bypass-approvals-and-sandbox"])
            self.assertEqual(json.loads((directory / "exit.json").read_text())["returncode"], 0)
            self.assertFalse((directory / "release").exists())

    def test_mutating_selected_bytes_before_release_is_refused(self):
        from gazette.publish import PublicationError, prepare_publication, publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self.environment |= {"SSL_CERT_FILE": str(server.certificate),
                                 "GAZETTE_FAKE_SOURCE_URL": server.url + "/source"}
            config = self.config(server.url)
            with patch("gazette.cycle._deliver_settled_approval", return_value=0):
                self.assertEqual(self.cycle(config=config), 0)
            record = self.record()
            self.assertEqual(record["editorial_outcome"]["kind"], "approved")

            def refused(path: Path):
                original = path.read_bytes()
                path.write_bytes(original + b" ")
                try:
                    with patch.dict(os.environ, self.environment, clear=True):
                        try:
                            result = publish_selected(config)
                        except PublicationError:
                            result = {"status": "refused"}
                    self.assertNotEqual(result["status"], "delivered")
                    self.assertFalse((self.target / "current").exists())
                finally:
                    path.write_bytes(original)

            for reference in (record["article_ref"], record["dossier_ref"], record["preview_ref"]):
                with self.subTest(mutated=reference):
                    refused(self.newsroom / reference)
            with self.subTest(mutated="release manifest"):
                refused(Path(prepare_publication(config)["release_path"]) / "release.json")
            with patch.dict(os.environ, self.environment, clear=True):
                self.assertEqual(publish_selected(config)["status"], "delivered")

    def test_unsupported_material_claim_is_removed_and_the_rest_is_approved(self):
        """One challenge, an actual repair, and a finished publication decision."""
        with self.keeping_working_material(), \
                patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle({"investigate": "unsupported", "write": "unsupported"}), 0)
        record = self.record()
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")
        self.assertEqual(self.stages(), SIX)
        dossier = json.loads((self.newsroom / record["dossier_ref"]).read_text())
        removed = [d["finding_id"] for d in dossier["dispositions"] if d["status"] == "removed"]
        self.assertEqual(removed, ["challenge-2"])
        challenged = json.loads((self.newsroom / dossier["challenge"]["article_ref"]).read_text())
        approved = json.loads((self.newsroom / record["article_ref"]).read_text())
        self.assertIn("claim-2", {claim["id"] for claim in challenged["claims"]})
        self.assertNotIn("claim-2", {claim["id"] for claim in approved["claims"]})

    def test_approval_over_unresolved_material_finding_blocks_without_verdict(self):
        self.assertEqual(self.cycle({"investigate": "unsupported", "write": "unsupported",
                                     "edit": "approve-unresolved"}), 2)
        record = self.assert_blocked("edit", "leaves finding challenge-2 unresolved")
        self.assertEqual(record["blocker"]["kind"], "agent_failure")
        self.assertFalse((self.target / "current").exists())

    def test_find_hold_or_decline_settles_after_one_invocation(self):
        from gazette.records import read_record

        for kind in ("hold", "decline"):
            with self.subTest(kind=kind):
                if kind == "decline":
                    self.tearDown()
                    self.setUp()
                with self.keeping_working_material():
                    self.assertEqual(self.cycle({"find": kind}), 0)
                record = read_record(self.newsroom)
                self.assertEqual((record["stage"], record["editorial_outcome"]["kind"]), ("settled", kind))
                self.assertEqual(len(self.invocations()), 1)

    def test_commission_hold_settles_after_two_invocations(self):
        with self.keeping_working_material():
            self.assertEqual(self.cycle({"commission": "hold"}), 0)
        self.assertEqual((self.record()["stage"], self.record()["editorial_outcome"]["kind"]),
                         ("settled", "hold"))
        self.assertEqual(self.stages(), ["find", "commission"])

    def test_find_lead_missing_blocks_with_invalid_outcome(self):
        self.assertEqual(self.cycle({"find": "lead-missing"}), 2)
        self.assert_blocked("find", "lead candidate")

    def test_post_challenge_decline_is_recorded_without_publication(self):
        with self.keeping_working_material():
            self.assertEqual(self.cycle({"edit": "decline"}), 0)
        record = self.record()
        self.assertEqual(record["editorial_outcome"]["kind"], "decline")
        self.assertNotIn("article_ref", record["editorial_outcome"])
        self.assertEqual(self.stages(), SIX)
        self.assertFalse((self.target / "current").exists())

    def test_editor_requests_reporting_and_finishes_the_same_commission(self):
        """An editing request returns to editing with the working article, not to writing."""
        with self.keeping_working_material(), \
                patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle({"edit": ["request", "approve"]}), 0)
        record = self.record()
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")
        self.assertEqual(self.stages(), [*SIX, "investigate", "edit"])
        request = json.loads((self.invocations()[5] / "outcome.json").read_text())
        self.assertEqual(request["decision"]["kind"], "investigation_request")
        dossier = json.loads((self.newsroom / record["dossier_ref"]).read_text())
        # The challenge that informed the finished article was the only one.
        self.assertEqual(self.stages().count("challenge"), 1)
        self.assertIsNotNone(dossier["challenge"])

    # Outcome acceptance -----------------------------------------------------

    def test_invalid_outcome_blocks_with_invocation_and_reason(self):
        self.assertEqual(self.cycle({"find": "invalid"}), 2)
        self.assert_blocked("find", "invalid outcome")
        self.assertEqual(self.notes(self.invocations()[0])["check_exit"], 3)

    def test_missing_outcome_blocks(self):
        self.assertEqual(self.cycle({"find": "missing"}), 2)
        self.assert_blocked("find", "no outcome.json")

    def test_nonzero_exit_blocks_even_a_valid_outcome(self):
        self.assertEqual(self.cycle({"find": "exit"}), 2)
        self.assert_blocked("find", "status 3")
        self.assertEqual(self.notes(self.invocations()[0])["check_exit"], 0)

    def test_challenge_without_reader_assessment_is_not_accepted(self):
        self.assertEqual(self.cycle({"challenge": "skip-assessment"}), 2)
        record = self.record()
        self.assertEqual(record["blocker"]["stage"], "challenge")
        self.assertIn("reader_assessment_ref", record["blocker"]["reason"])

    def test_blocked_stage_refuses_further_admission(self):
        from gazette.cycle import CycleError

        self.assertEqual(self.cycle({"find": "missing"}), 2)
        before = (self.newsroom / "record.json").read_bytes()
        for cycle_id in ("cycle-1", "different-cycle"):
            with self.subTest(cycle_id=cycle_id), self.assertRaises(CycleError):
                self.cycle(cycle_id=cycle_id)
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)

    def test_outcome_is_applied_once_and_replay_is_refused(self):
        from gazette.cycle import recover_invocation
        from gazette.editorial import EditorialValidationError, apply_stage_outcome

        start = self.record()["revision"]
        with self.keeping_working_material():
            self.assertEqual(self.cycle({"edit": "decline"}), 0)
        record = self.record()
        # Each stage writes the invocation reference, then applies its outcome once.
        self.assertEqual(record["revision"], start + 12 + 1)  # plus the preview association
        self.assertEqual(recover_invocation(self.newsroom, record), record)
        before = (self.newsroom / "record.json").read_bytes()
        for index, stage in enumerate(SIX[:4]):
            replayed = json.loads((self.invocations()[index] / "outcome.json").read_text())
            with self.subTest(stage=stage), self.assertRaises(EditorialValidationError):
                apply_stage_outcome(self.newsroom, record, stage, replayed)
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)

    def test_check_is_a_pure_preflight_with_distinct_exit_codes(self):
        from gazette.cycle import _open_invocation, prepare_stage
        from gazette.editorial import expected_inputs
        from gazette.records import replace_record
        from tests.support.fake_agent import _find

        record = _open_invocation(self.newsroom, self.record(), "find")
        prepare_stage(self.newsroom, record, "find")
        assignment = f"assignments/{record['revision']:08d}-find.json"
        outcome = self.root / "outcome.json"

        def check():
            return subprocess.run([sys.executable, "-m", "gazette.outcome", "check", "--assignment", assignment,
                                   "--outcome", str(outcome)], cwd=self.newsroom, capture_output=True,
                                  env=self.environment | {"PYTHONPATH": ".gazette-runtime"}).returncode

        valid = {"schema_version": 1, "expected_inputs": expected_inputs(self.newsroom, record, "find"),
                 "evidence": ["baselines/baseline.json"], **_find(record, "valid", 0)}
        cases = [("valid", json.dumps(valid), 0), ("invalid JSON", "{", 2),
                 ("duplicate key", '{"a": 1, "a": 2}', 2),
                 ("stale digest", json.dumps(valid | {"expected_inputs": {"record": {}}}), 3),
                 ("missing evidence", json.dumps(valid | {"evidence": ["baselines/absent.json"]}), 3)]
        for name, text, code in cases:
            with self.subTest(case=name):
                outcome.write_text(text, encoding="utf-8")
                before = _fingerprint(self.newsroom)
                self.assertEqual(check(), code)
                self.assertEqual(_fingerprint(self.newsroom), before)
        outcome.write_text(json.dumps(valid), encoding="utf-8")
        replace_record(self.newsroom, self.record(), self.record()["revision"])
        self.assertEqual(check(), 4)

    def test_check_fully_preflights_find_and_commission_without_writing(self):
        from gazette.cycle import _open_invocation, assignment_ref, execute_stage, prepare_stage
        from gazette.editorial import expected_inputs
        from tests.support.fake_agent import _commission, _find

        def check(record, stage, outcome):
            path = self.root / f"{stage}-outcome.json"
            path.write_text(json.dumps(outcome), encoding="utf-8")
            return subprocess.run(
                [sys.executable, "-m", "gazette.outcome", "check", "--assignment",
                 assignment_ref(record["revision"], stage), "--outcome", str(path)],
                cwd=self.newsroom, capture_output=True,
                env=self.environment | {"PYTHONPATH": ".gazette-runtime"},
            ).returncode

        record = _open_invocation(self.newsroom, self.record(), "find")
        prepare_stage(self.newsroom, record, "find")
        skeletal_find = {"schema_version": 1,
                         "expected_inputs": expected_inputs(self.newsroom, record, "find"), "evidence": []}
        self.assertEqual(check(record, "find", skeletal_find), 3)
        finding = {**skeletal_find, **_find(record, "valid", 0)}
        before = _fingerprint(self.newsroom)
        self.assertEqual(check(record, "find", finding), 0)
        self.assertEqual(_fingerprint(self.newsroom), before)
        invalid_finding = json.loads(json.dumps(finding))
        invalid_finding["candidates"][0]["evidence_refs"] = ["baselines/absent.json"]
        self.assertEqual(check(record, "find", invalid_finding), 3)
        same_return_ref = "stories/bounded-story/sources/check-source.json"
        same_return = json.loads(json.dumps(finding))
        same_return["sources"] = [{
            "id": "check-source", "origin": "https://example.invalid/check-source",
            "public_url": "https://example.invalid/check-source", "captured_at": "2026-09-23T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": "check source", "revision": "one",
            "content_type": "text/plain", "body_base64": base64.b64encode(b"check source\n").decode(),
        }]
        same_return["candidates"][0]["evidence_refs"] = [same_return_ref]
        self.assertEqual(check(record, "find", same_return), 0)
        self.assertEqual(_fingerprint(self.newsroom), before)

        self.tearDown()
        self.setUp()
        with patch.dict(os.environ, self.env(), clear=True):
            record = execute_stage(self.config(), self.record(), "find")
        record = _open_invocation(self.newsroom, record, "commission")
        prepare_stage(self.newsroom, record, "commission")
        skeletal_commission = {"schema_version": 1,
                               "expected_inputs": expected_inputs(self.newsroom, record, "commission"),
                               "evidence": []}
        self.assertEqual(check(record, "commission", skeletal_commission), 3)
        commission = {**skeletal_commission, **_commission(record, "valid", 0)}
        before = _fingerprint(self.newsroom)
        self.assertEqual(check(record, "commission", commission), 0)
        self.assertEqual(_fingerprint(self.newsroom), before)
        invalid_commission = json.loads(json.dumps(commission))
        invalid_commission["commission"]["initial_evidence"] = ["baselines/absent.json"]
        self.assertEqual(check(record, "commission", invalid_commission), 3)
        same_return_ref = "stories/bounded-story/sources/commission-source.json"
        same_return = json.loads(json.dumps(commission))
        same_return["sources"] = [{
            "id": "commission-source", "origin": "https://example.invalid/commission-source",
            "public_url": "https://example.invalid/commission-source",
            "captured_at": "2026-09-23T00:00:00+00:00", "retrieval_outcome": "retrieved",
            "source_object": "commission source", "revision": "one", "content_type": "text/plain",
            "body_base64": base64.b64encode(b"commission source\n").decode(),
        }]
        same_return["commission"]["initial_evidence"] = [same_return_ref]
        self.assertEqual(check(record, "commission", same_return), 0)
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_malformed_semantic_collections_fail_check_and_recovery(self):
        from gazette.cycle import (_open_invocation, _prepare_pending_preview, assignment_ref,
                                   execute_stage, prepare_stage, recover_invocation)
        from gazette.editorial import expected_inputs

        cases = [
            ("evidence", "find", {"evidence": 1}),
            ("blocked evidence", "find", {"blocked": {"reason": "cannot proceed",
                                                          "evidence_refs": 1}}),
            ("investigation findings", "investigate", {"findings": 1}),
            ("writing kind", "write", {"kind": "report"}),
            ("findings", "challenge", {"findings": 1}),
            ("dispositions", "edit", {"dispositions": 1}),
        ]
        for index, (name, target, malformed) in enumerate(cases):
            with self.subTest(field=name):
                if index:
                    self.tearDown()
                    self.setUp()
                record = self.record()
                with patch.dict(os.environ, self.env(), clear=True):
                    for stage in SIX:
                        if stage == target:
                            break
                        record = execute_stage(self.config(), record, stage)
                        record = _prepare_pending_preview(self.config(), record)
                record = _open_invocation(self.newsroom, record, target)
                prepare_stage(self.newsroom, record, target, public_base_url=self.config().publication.public_base_url)
                outcome = {"schema_version": 1,
                           "expected_inputs": expected_inputs(self.newsroom, record, target),
                           **malformed}
                directory = self.newsroom / record["invocation"]["dir"]
                outcome_path = directory / "outcome.json"
                outcome_path.write_text(json.dumps(outcome), encoding="utf-8")
                assignment = assignment_ref(record["revision"], target)
                before_check = _fingerprint(self.newsroom)
                checked = subprocess.run(
                    [sys.executable, "-m", "gazette.outcome", "check", "--assignment", assignment,
                     "--outcome", str(outcome_path)], cwd=self.newsroom, capture_output=True,
                    env=self.environment | {"PYTHONPATH": ".gazette-runtime"})
                self.assertEqual(checked.returncode, 3)
                self.assertEqual(_fingerprint(self.newsroom), before_check)

                before_files = {key: value for key, value in before_check.items() if key != "record.json"}
                # This invocation was opened without a launch, so it has no launch facts.
                recovered = recover_invocation(self.newsroom, record)
                self.assertEqual(recovered["stage"], "blocked")
                self.assertEqual(recovered["revision"], record["revision"] + 1)
                self.assertEqual({key: value for key, value in _fingerprint(self.newsroom).items()
                                  if key != "record.json"}, before_files)
                self.assertEqual(recover_invocation(self.newsroom, recovered), recovered)

    # Launch handshake and recovery -----------------------------------------

    def test_coordinator_death_before_spawn_is_recovered_as_abandoned(self):
        from gazette.cycle import CycleError

        coordinator = self.coordinator(inject="before-spawn")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        directory = self.invocations()[0]
        self.assertFalse((directory / "child.pid").exists())
        with self.assertRaisesRegex(CycleError, "blocked"):
            self.cycle()
        self.assert_blocked("find", "abandoned invocation")

    def test_coordinator_death_before_release_never_runs_the_harness(self):
        from gazette.cycle import recover_invocation

        coordinator = self.coordinator(inject="before-release")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        directory = self.invocations()[0]
        wrapper = int((directory / "child.pid").read_text())
        self.wait_for(lambda: self.gone(wrapper), "the unreleased wrapper to exit")
        self.assertFalse((directory / "process.json").exists())
        self.assertTrue((directory / "release").exists())
        self.assertFalse((directory / "fake-agent.json").exists())
        recover_invocation(self.newsroom, self.record())
        self.assert_blocked("find", "abandoned invocation")

    def test_live_agent_outcome_is_not_applied_until_it_settles(self):
        from gazette.cycle import CycleError, recover_invocation

        coordinator = self.coordinator({"find": "wait"})
        self.wait_for(lambda: (self.gate / "outcome-written").exists(), "the agent's outcome")
        coordinator.kill()
        coordinator.communicate(timeout=10)
        agent = int((self.gate / "outcome-written").read_text())
        before = (self.newsroom / "record.json").read_bytes()
        try:
            for cycle_id in ("cycle-1", "different-cycle"):
                with self.subTest(cycle_id=cycle_id):
                    with self.assertRaisesRegex(CycleError, "still live"):
                        self.cycle(cycle_id=cycle_id)
            self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
        finally:
            (self.gate / "release").write_text("go")
        self.wait_for(lambda: self.gone(agent), "the released agent to exit")
        revision = self.record()["revision"]
        recovered = recover_invocation(self.newsroom, self.record())
        self.assertEqual((recovered["stage"], recovered["revision"]), ("found", revision + 1))
        self.assertEqual(recover_invocation(self.newsroom, recovered), recovered)

    def test_coordinator_death_after_exit_before_apply_is_recovered_once(self):
        from gazette.cycle import recover_invocation

        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        record = self.record()
        self.assertEqual(record["stage"], "observed")
        recovered = recover_invocation(self.newsroom, record)
        self.assertEqual((recovered["stage"], recovered["revision"]), ("found", record["revision"] + 1))
        self.assertEqual(recover_invocation(self.newsroom, recovered), recovered)

    def test_agentless_cycle_recovers_settled_valid_invocation_before_observing(self):
        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        pending = self.record()
        config = replace(self.config(), agents=None)
        self.assertEqual(self.cycle(config=config), 4)
        recovered = self.record()
        self.assertEqual((recovered["stage"], recovered["revision"]),
                         ("found", pending["revision"] + 1))
        self.assertEqual(len(self.invocations()), 1)

    def test_agentless_cycle_blocks_abandoned_invocation_once(self):
        from gazette.cycle import CycleError

        coordinator = self.coordinator(inject="before-spawn")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        pending = self.record()
        config = replace(self.config(), agents=None)
        with self.assertRaisesRegex(CycleError, "blocked"):
            self.cycle(config=config)
        blocked = self.assert_blocked("find", "abandoned invocation")
        self.assertEqual(blocked["revision"], pending["revision"] + 1)
        before = (self.newsroom / "record.json").read_bytes()
        with self.assertRaisesRegex(CycleError, "blocked"):
            self.cycle(config=config)
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
        self.assertEqual(len(self.invocations()), 1)

    def test_agentless_cycle_refuses_live_invocation_until_it_settles(self):
        from gazette.cycle import CycleError

        coordinator = self.coordinator({"find": "wait"})
        self.wait_for(lambda: (self.gate / "outcome-written").exists(), "the agent's outcome")
        coordinator.kill()
        coordinator.communicate(timeout=10)
        agent = int((self.gate / "outcome-written").read_text())
        before = (self.newsroom / "record.json").read_bytes()
        config = replace(self.config(), agents=None)
        try:
            with self.assertRaisesRegex(CycleError, "still live"):
                self.cycle(config=config)
            self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
            self.assertEqual(len(self.invocations()), 1)
        finally:
            (self.gate / "release").write_text("go")
        self.wait_for(lambda: self.gone(agent), "the released agent to exit")
        self.assertEqual(self.cycle(config=config), 4)
        self.assertEqual(self.record()["stage"], "found")

    def test_sigterm_terminates_the_agent_process_group(self):
        coordinator = self.coordinator({"find": "group"})
        self.wait_for(lambda: (self.gate / "straggler.pid").exists(), "the agent's child process")
        agent = int((self.gate / "outcome-written").read_text())
        straggler = int((self.gate / "straggler.pid").read_text())
        coordinator.send_signal(signal.SIGTERM)
        coordinator.communicate(timeout=30)
        self.assertNotEqual(coordinator.returncode, 0)
        self.wait_for(lambda: self.gone(agent) and self.gone(straggler), "the agent group to terminate")
        directory = self.invocations()[0]
        self.assertEqual(json.loads((directory / "exit.json").read_text())["interrupted_by"], signal.SIGTERM)
        self.assert_blocked("find", "agent exited")

    def test_leader_exit_waits_for_group_and_terminates_stragglers(self):
        from gazette.agents import launch
        from gazette.routing import Resolution

        bin_ = self.root / "straggler-bin"
        bin_.mkdir()
        (bin_ / "codex").write_text(
            "#!/usr/bin/env python3\nimport subprocess, sys, pathlib\n"
            "p = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(300)'])\n"
            f"pathlib.Path({str(self.gate / 'straggler.pid')!r}).write_text(str(p.pid))\n")
        (bin_ / "codex").chmod(0o755)
        directory = self.root / "invocation"
        directory.mkdir()
        facts = launch(Resolution("commission", "general", "codex", "gpt-fixture", "high", "agents-default"),
                       self.newsroom, directory, "prompt",
                       env=self.environment | {"PATH": f"{bin_}:{os.environ['PATH']}"}, settle_grace=0.3)
        self.assertEqual(facts["returncode"], 0)
        self.assertTrue(facts["group_killed"])
        straggler = int((self.gate / "straggler.pid").read_text())
        self.wait_for(lambda: self.gone(straggler), "the straggler to be reaped")

    def test_persistent_process_group_stays_pending_without_exit_or_apply(self):
        from gazette import agents
        from gazette.cycle import CycleError, execute_stage, pending_invocation, recover_invocation

        ticks = iter(range(0, 1000, 10))
        with patch("gazette.agents._group_present", return_value=True), \
                patch("gazette.agents.os.killpg") as killpg, \
                patch("gazette.agents.time.monotonic", side_effect=lambda: next(ticks)), \
                patch("gazette.agents.time.sleep"):
            self.assertEqual(agents._settle_group(9876, 0), (True, False))
        self.assertEqual([call.args[1] for call in killpg.call_args_list],
                         [signal.SIGTERM, signal.SIGKILL])

        with patch.dict(os.environ, self.env(), clear=True), \
                patch("gazette.agents._settle_group", return_value=(True, False)):
            with self.assertRaisesRegex(CycleError, "still running after termination attempts"):
                execute_stage(self.config(), self.record(), "find")
        pending = self.record()
        invocation = pending_invocation(pending)
        self.assertIsNotNone(invocation)
        directory = self.newsroom / invocation["dir"]
        self.assertFalse((directory / "exit.json").exists())
        self.assertEqual(pending["stage"], "observed")
        self.assertIsNone(pending.get("brief_ref"))

        before = (self.newsroom / "record.json").read_bytes()
        with patch("gazette.agents._group_present", return_value=True):
            with self.assertRaisesRegex(CycleError, "still live"):
                recover_invocation(self.newsroom, pending)
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
        with patch("gazette.agents._group_present", return_value=False):
            recovered = recover_invocation(self.newsroom, pending)
        self.assertEqual(recovered["stage"], "found")
        self.assertIsNone(pending_invocation(recovered))

    def test_liveness_uses_the_start_token_not_the_pid_alone(self):
        from gazette.agents import invocation_liveness, start_token

        directory = self.root / "invocation"
        directory.mkdir()
        process = {"pid": os.getpid(), "pgid": os.getpgid(0), "start_token": "reused-pid-token"}
        (directory / "process.json").write_text(json.dumps(process))
        self.assertIsNone(invocation_liveness(directory))
        process["start_token"] = start_token(os.getpid())
        (directory / "process.json").write_text(json.dumps(process))
        self.assertIn(str(os.getpid()), invocation_liveness(directory))

    # Harnesses and semantic routing -----------------------------------------

    def test_argv_for_both_harnesses(self):
        from gazette.agents import build_argv
        from gazette.routing import Resolution

        directory = Path("/newsroom/invocations/x")
        self.assertEqual(build_argv(Resolution("write", "advanced", "codex", "gpt-m", "xhigh", "catalog"), directory), [
            "codex", "exec", "--dangerously-bypass-approvals-and-sandbox", "--model", "gpt-m",
            "-c", 'model_reasoning_effort="xhigh"', "--json", "--output-last-message",
            "/newsroom/invocations/x/last-message.txt"])
        self.assertEqual(build_argv(Resolution("write", "long_running", "claude", "claude-m[1m]", "low", "catalog"),
                                    directory), [
            "claude", "--print", "--dangerously-skip-permissions", "--model", "claude-m[1m]", "--effort", "low",
            "--output-format", "stream-json", "--verbose"])

    def test_six_stage_types_resolve_to_exact_recorded_launch_settings(self):
        stages = {"find": "advanced", "commission": "general", "investigate": "general", "write": "long_running",
                  "challenge": "focused", "edit": "mechanical"}
        with patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle(config=self.config(stages=stages, effort="medium")), 0)
        catalog_sha = _sha(self.catalog)
        expected = {"find": ("find", "advanced", "codex", "fixture-astra", "medium", "agents-default"),
                    "commission": ("commission", "general", "codex", "fixture-sol", "medium", "agents-default"),
                    "investigate": ("investigate", "general", "codex", "fixture-sol", "medium", "agents-default"),
                    "write": ("write", "long_running", "claude", "claude-fixture[1m]", "high", "catalog"),
                    "challenge": ("challenge", "focused", "codex", "fixture-terra", "medium", "agents-default"),
                    "edit": ("edit", "mechanical", "codex", "fixture-luna", "medium", "agents-default")}
        self.assertEqual(self.stages(), SIX)
        for directory in self.invocations():
            launch = self.launch(directory)
            stage = launch["stage"]
            key, semantic, harness, model, effort, source = expected[stage]
            with self.subTest(stage=stage):
                self.assertEqual((launch["stage_key"], launch["semantic_type"], launch["harness"], launch["model"],
                                  launch["effort"], launch["effort_source"]),
                                 (key, semantic, harness, model, effort, source))
                self.assertEqual(launch["catalog"], {"configured_path": str(self.catalog), "format_version": 1,
                                                     "sha256": catalog_sha,
                                                     "snapshot_ref": f"catalogs/{catalog_sha}.toml"})
                self.assertEqual(launch["argv"][0], str(self.bin / harness))
                self.assertEqual(launch["argv"][launch["argv"].index("--model") + 1], model)
                if harness == "claude":
                    self.assertEqual(launch["argv"][1:], ["--print", "--dangerously-skip-permissions", "--model",
                                                          model, "--effort", effort, "--output-format",
                                                          "stream-json", "--verbose"])
                else:
                    self.assertIn(f'model_reasoning_effort="{effort}"', launch["argv"])
                self.assertEqual(self.notes(directory)["argv"][1:], launch["argv"][1:])
                self.assertEqual(launch["assignment"]["ref"], f"assignments/{directory.name[:8]}-{stage}.json")
                self.assertEqual(launch["editorial_contract"], 8)
        self.assertEqual((self.newsroom / f"catalogs/{catalog_sha}.toml").read_bytes(), self.catalog.read_bytes())

    def test_catalog_change_takes_effect_on_the_next_command_not_mid_command(self):
        original_sha = _sha(self.catalog)
        with patch("gazette.cycle._deliver_settled_approval", return_value=0), \
                self.keeping_working_material():
            status = self.cycle({"investigate": "rewrite-catalog", "edit": "decline"},
                                GAZETTE_FAKE_CATALOG_REWRITE=str(self.catalog))
        self.assertEqual(status, 0)
        self.assertNotEqual(_sha(self.catalog), original_sha)
        # The investigation changed the configured file; later stages of the same command kept the snapshot.
        for directory in self.invocations():
            launch = self.launch(directory)
            self.assertEqual(launch["catalog"]["sha256"], original_sha)
            if launch["semantic_type"] == "general":
                self.assertEqual(launch["model"], "fixture-sol")

        before = {path.name for path in self.invocations()}

        def fresh_baseline(_config, newsroom):
            (newsroom / "baselines" / "next.json").write_text(json.dumps({"schema_version": 1, "usable": True}))
            return "baselines/next.json", {"usable": True}

        with patch("gazette.observe.capture_baseline", side_effect=fresh_baseline), \
                self.keeping_working_material():
            self.assertEqual(self.cycle({"find": "hold"}, config=self.config(stages=dict(STAGES, find="general")),
                                        cycle_id="cycle-2"), 0)
        new = [path for path in self.invocations() if path.name not in before]
        self.assertEqual(len(new), 1)
        launch = self.launch(new[0])
        self.assertEqual((launch["semantic_type"], launch["model"]), ("general", "fixture-sol-next"))
        self.assertEqual(launch["catalog"]["sha256"], _sha(self.catalog))
        self.assertTrue((self.newsroom / launch["catalog"]["snapshot_ref"]).is_file())
        self.assertTrue((self.newsroom / f"catalogs/{original_sha}.toml").is_file())

    def test_recovery_uses_saved_launch_facts_after_the_catalog_disappears(self):
        from gazette.routing import RoutingError

        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        pending = self.record()
        self.catalog.unlink()
        with self.assertRaisesRegex(RoutingError, "cannot be read"):
            self.cycle()
        # The saved find outcome was applied; no new invocation was opened.
        recovered = self.record()
        self.assertEqual((recovered["stage"], recovered["revision"]), ("found", pending["revision"] + 1))
        self.assertEqual(len(self.invocations()), 1)
        self.assertIsNone(recovered.get("blocker"))

    def test_tampered_catalog_snapshot_blocks_recovery_without_a_replacement_launch(self):
        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        snapshot = next((self.newsroom / "catalogs").iterdir())
        snapshot.write_text(snapshot.read_text().replace("fixture-astra", "fixture-other"))
        from gazette.cycle import CycleError
        with self.assertRaisesRegex(CycleError, "blocked"):
            self.cycle()
        self.assert_blocked("find", "launch provenance")
        self.assertEqual(len(self.invocations()), 1)

    def test_tampered_launch_facts_block_recovery(self):
        from gazette.cycle import recover_invocation

        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        directory = self.invocations()[0]
        launch = self.launch(directory)
        launch["model"] = "fixture-substitute"
        (directory / "launch.json").write_text(json.dumps(launch))
        recover_invocation(self.newsroom, self.record())
        self.assert_blocked("find", "does not match its catalog snapshot")

    def test_provider_rejection_blocks_without_fallback(self):
        self.assertEqual(self.cycle({"find": "reject-model"}), 2)
        self.assert_blocked("find", "status 1")
        self.assertEqual(len(self.invocations()), 1)
        self.assertIn("fixture-astra", (self.invocations()[0] / "stderr.log").read_text())

    def test_missing_executable_or_invalid_catalog_is_refused_before_new_work(self):
        from gazette.routing import RoutingError

        before = _fingerprint(self.newsroom)
        (self.bin / "claude").unlink()
        stages = dict(STAGES, write="long_running")
        path = f"{self.bin}:{os.path.dirname(sys.executable)}"
        if shutil.which("claude", path=path):
            self.skipTest("a real claude is installed beside the Python interpreter")
        with self.assertRaisesRegex(RoutingError, "agents.stages.write"):
            self.cycle(config=self.config(stages=stages), PATH=path)
        for text, message in (("format_version = 2\n[tiers.general]\n", "format_version 2"),
                              ("format_version = 1\n[tiers", "not valid TOML")):
            self.catalog.write_text(text)
            with self.subTest(catalog=message), self.assertRaisesRegex(RoutingError, message):
                self.cycle()
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_claude_harness_runs_a_stage_with_its_argv_recorded(self):
        from gazette.cycle import execute_stage

        with patch.dict(os.environ, self.env(), clear=True):
            record = execute_stage(self.config(stages=dict(STAGES, find="long_running")), self.record(),
                                   "find")
        self.assertEqual(record["stage"], "found")
        directory = self.invocations()[0]
        launch = self.launch(directory)
        self.assertEqual(launch["argv"][0], str(self.bin / "claude"))
        self.assertEqual(launch["argv"][1:], ["--print", "--dangerously-skip-permissions", "--model",
                                              "claude-fixture[1m]", "--effort", "high", "--output-format",
                                              "stream-json", "--verbose"])
        self.assertEqual(self.notes(directory)["argv"][1:], launch["argv"][1:])
        self.assertNotIn("superpowers", (directory / "prompt.txt").read_text().casefold())

    def test_unavailable_harness_is_a_reported_launch_failure(self):
        from gazette.cycle import execute_stage

        (self.bin / "claude").unlink()
        path = f"{self.bin}:{os.path.dirname(sys.executable)}"
        if shutil.which("claude", path=path):
            self.skipTest("a real claude is installed beside the Python interpreter")
        with patch.dict(os.environ, self.env(PATH=path), clear=True):
            execute_stage(self.config(stages=dict(STAGES, find="long_running")), self.record(), "find")
        self.assert_blocked("find", "launch failure")
        self.assertFalse((self.invocations()[0] / "fake-agent.json").exists())


class _Abort(BaseException):
    """Stops a coordinator after a launch, like a crash, without a signal handler."""


class ContinuationRoutingTests(AgentNewsroom, unittest.TestCase):
    """--continue-from reads the catalog once, and never before recovery of existing work."""

    def continued(self, plan: dict, *, launch=None):
        from gazette import agents
        from gazette.__main__ import _cycle

        def fresh_baseline(_config, newsroom):
            (newsroom / "baselines" / "next.json").write_text(json.dumps({"schema_version": 1, "usable": True}))
            return "baselines/next.json", {"usable": True}

        config = replace(self.config(), newsroom=self.destination)
        with patch.dict(os.environ, self.env(plan), clear=True), \
                patch("gazette.__main__.verify_operational_config"), \
                patch("gazette.observe.capture_baseline", side_effect=fresh_baseline), \
                patch("gazette.cycle._deliver_settled_approval", return_value=0), \
                patch("gazette.agents.launch", side_effect=launch or agents.launch):
            return _cycle(config, "cycle-2", str(self.newsroom))

    def setUp(self):
        super().setUp()
        self.assertEqual(self.cycle({"find": "hold"}), 0)
        self.destination = self.root / "continued"

    def launches(self) -> list[dict]:
        """Launch facts of this destination's own invocations, not imported history."""
        imported = {path.name for path in self.invocations()}
        return [json.loads((path / "launch.json").read_text())
                for path in sorted((self.destination / "invocations").iterdir()) if path.name not in imported]

    def test_one_catalog_snapshot_serves_import_and_launch(self):
        from gazette import continuation, routing

        original = _sha(self.catalog)
        real_continue, real_load = continuation.continue_newsroom, routing.load_snapshot

        def import_then_change_catalog(*args):
            result = real_continue(*args)
            self.catalog.write_text(self.catalog.read_text().replace("fixture-astra", "fixture-astra-next"))
            return result

        with patch("gazette.__main__.continue_newsroom", side_effect=import_then_change_catalog), \
                patch("gazette.routing.load_snapshot", side_effect=real_load) as load, \
                self.keeping_working_material():
            self.assertEqual(self.continued({"find": "hold"}), 0)
        self.assertEqual(load.call_count, 1)
        launch = self.launches()[0]
        self.assertEqual((launch["model"], launch["catalog"]["sha256"]), ("fixture-astra", original))
        self.assertNotEqual(_sha(self.catalog), original)

    def test_repeated_continuation_recovers_before_reading_a_missing_catalog(self):
        from gazette import agents, routing
        from gazette.records import read_record
        from gazette.routing import RoutingError

        real_launch = agents.launch

        def launch_then_stop(*args, **kwargs):
            real_launch(*args, **kwargs)
            raise _Abort()

        with self.assertRaises(_Abort):
            self.continued({}, launch=launch_then_stop)
        pending = read_record(self.destination)
        self.assertIsNotNone(pending["invocation"])
        self.catalog.unlink()
        with patch("gazette.routing.load_snapshot", wraps=routing.load_snapshot) as load:
            with self.assertRaisesRegex(RoutingError, "cannot be read"):
                self.continued({})
        self.assertEqual(load.call_count, 1)
        recovered = read_record(self.destination)
        self.assertEqual((recovered["stage"], recovered["revision"]), ("found", pending["revision"] + 1))
        self.assertIsNone(recovered.get("blocker"))
        self.assertEqual(len(self.launches()), 1)


class LaunchProvenanceTests(AgentNewsroom, unittest.TestCase):
    """Recovery accepts an outcome only with complete, self-consistent saved launch facts."""

    def test_each_saved_launch_fact_is_required_and_checked(self):
        from gazette.cycle import recover_invocation

        coordinator = self.coordinator(inject="before-apply")
        coordinator.communicate(timeout=30)
        self.assertEqual(coordinator.returncode, 9)
        backup = self.root / "pending-newsroom"
        shutil.copytree(self.newsroom, backup, symlinks=True)
        directory = self.invocations()[0].relative_to(self.newsroom)
        saved = self.launch(self.invocations()[0])
        required = ["schema_version", "stage", "stage_key", "invocation_dir", "editorial_contract", "assignment",
                    "catalog", "semantic_type", "harness", "model", "effort", "effort_source", "argv", "cwd", "stdin"]
        argv = saved["argv"]
        altered = {
            "stage_key": "write", "stage_key.retired": "select",
            "invocation_dir": "invocations/other", "editorial_contract": 3,
            "assignment": dict(saved["assignment"], sha256="0" * 64),
            "catalog": dict(saved["catalog"], configured_path="agent-types.toml"),
            "catalog.format": dict(saved["catalog"], format_version=2),
            "effort": "low", "effort_source": "catalog",
            "argv": argv[:argv.index("--model") + 1] + ["fixture-other"] + argv[argv.index("--model") + 2:],
            "argv.extra": argv + ["--sandbox"], "argv.executable": ["/usr/bin/other"] + argv[1:],
            "cwd": "/tmp", "stdin": "other.txt",
        }
        cases = [(f"missing {field}", {k: v for k, v in saved.items() if k != field}) for field in required]
        cases += [(f"altered {name}", dict(saved, **{name.split(".")[0]: value})) for name, value in altered.items()]
        cases.append(("assignment bytes", saved))
        for name, launch in cases:
            with self.subTest(case=name):
                shutil.rmtree(self.newsroom)
                shutil.copytree(backup, self.newsroom, symlinks=True)
                (self.newsroom / directory / "launch.json").write_text(json.dumps(launch))
                if name == "assignment bytes":
                    path = self.newsroom / saved["assignment"]["ref"]
                    path.write_bytes(path.read_bytes() + b" ")
                recover_invocation(self.newsroom, self.record())
                self.assert_blocked("find", "launch provenance")
                self.assertEqual(len(self.invocations()), 1)
        shutil.rmtree(self.newsroom)
        shutil.copytree(backup, self.newsroom, symlinks=True)
        pending = self.record()
        self.catalog.unlink()
        recovered = recover_invocation(self.newsroom, pending)
        self.assertEqual((recovered["stage"], recovered["revision"]), ("found", pending["revision"] + 1))
        self.assertEqual(recover_invocation(self.newsroom, recovered), recovered)


class LegacyContractTests(AgentNewsroom, unittest.TestCase):
    """Unfinished earlier-contract commissions are refused, not reinterpreted."""

    def legacy(self, contract, stage: str, **values):
        from gazette.records import replace_record

        record = self.record()
        record.update(stage=stage, **values)
        if contract is None:
            record.pop("editorial_contract")
        else:
            record["editorial_contract"] = contract
        replace_record(self.newsroom, record, record["revision"])

    def test_unsettled_legacy_newsroom_is_refused_and_left_unchanged(self):
        from gazette.cycle import CycleError

        cases = [(2, "reporting", {}), (3, "challenging", {"preview_ref": "previews/old.json"}),
                 (2, "disposing", {}), (None, "observed", {}),
                 (3, "reporting", {"invocation": {"stage": "report", "dir": "invocations/legacy-report"}})]
        for contract, stage, values in cases:
            with self.subTest(contract=contract, stage=stage):
                self.tearDown()
                self.setUp()
                if "invocation" in values:
                    values["invocation"]["revision"] = self.record()["revision"] + 1
                    (self.newsroom / values["invocation"]["dir"]).mkdir(parents=True)
                self.legacy(contract, stage, **values)
                before = _fingerprint(self.newsroom)
                for config in (self.config(), replace(self.config(), agents=None)):
                    if config.agents is None and "invocation" not in values:
                        continue
                    with self.assertRaisesRegex(CycleError, "19b8cd8 or earlier.*fresh newsroom"):
                        self.cycle(config=config)
                self.assertEqual(_fingerprint(self.newsroom), before)

    def test_unfinished_earlier_contract_records_are_refused_for_launch(self):
        from gazette.cycle import CycleError

        for contract, release in ((5, "f170fcd"), (6, "84ec22f"), (7, "743f8c6")):
            with self.subTest(contract=contract):
                self.tearDown()
                self.setUp()
                self.legacy(contract, "observed")
                before = _fingerprint(self.newsroom)
                with self.assertRaisesRegex(CycleError, release):
                    self.cycle()
                self.assertEqual(_fingerprint(self.newsroom), before)

    def test_preview_refuses_a_legacy_challenging_draft_without_writing(self):
        from gazette.publish import PublicationError, prepare_preview

        self.legacy(3, "challenging", article_ref="stories/old/articles/draft.json")
        before = _fingerprint(self.newsroom)
        with self.assertRaisesRegex(PublicationError, "contract-8"):
            prepare_preview(self.config())
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_undelivered_legacy_approval_is_refused_and_delivered_history_is_not(self):
        from gazette.cycle import CycleError, legacy_refusal

        self.legacy(6, "settled", editorial_outcome={"kind": "approved"})
        before = _fingerprint(self.newsroom)
        with patch("gazette.cycle._deliver_settled_approval", side_effect=AssertionError("delivered")):
            with self.assertRaisesRegex(CycleError, "84ec22f"):
                self.cycle()
        self.assertEqual(_fingerprint(self.newsroom), before)
        delivered = self.record() | {"publication": {"status": "delivered"}}
        self.assertIsNone(legacy_refusal(delivered, launching=True))

if __name__ == "__main__":
    unittest.main()
