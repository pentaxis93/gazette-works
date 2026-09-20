from __future__ import annotations

import hashlib
import json
import os
import stat
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest.mock import patch


PINNED_RUN = Path("/var/lib/orca/.local/share/weforge-method/4b71b59730ef5451b621a25569d9f4ba2e90c749/bin/weforge-run")


class PinnedRunBoundaryTests(unittest.TestCase):
    """Gazette's domain bridge against the real pinned Run supervisor."""

    def setUp(self):
        from gazette.records import create_newsroom, read_record, replace_record

        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.newsroom = self.root / "newsroom"
        create_newsroom(self.newsroom)
        (self.newsroom / "baselines" / "baseline.json").write_text(
            json.dumps({"schema_version": 1, "usable": True, "repositories": {}, "coverage_gaps": []}),
            encoding="utf-8",
        )
        record = read_record(self.newsroom)
        record.update({"active_cycle": "cycle-1", "stage": "observed",
                       "baseline_ref": "baselines/baseline.json"})
        replace_record(self.newsroom, record, record["revision"])
        self.routing = self.root / "routing.json"
        self.routing.write_text(json.dumps({
            "schema_version": 3,
            "models": {tier: {"harness": "codex", "model": "gpt-5.6-luna"}
                       for tier in ("specified", "established", "open", "foundational")},
            "harness_permissions": {"codex": {"sandbox": "workspace-write", "approval": "never",
                                                  "network_access": True}},
        }), encoding="utf-8")
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.fake = self.bin / "codex"
        self.fake.write_text(textwrap.dedent("""\
            #!/usr/bin/env python3
            import json, os, pathlib, re, subprocess, sys
            prompt = sys.stdin.read()
            path = re.search(r"Prepared invocation: (.+)", prompt).group(1).strip()
            capture = os.environ.get("GAZETTE_CAPTURE_PROMPT")
            if capture:
                pathlib.Path(capture).write_text(prompt, encoding="utf-8")
            capture_invocation = os.environ.get("GAZETTE_CAPTURE_INVOCATION")
            if capture_invocation:
                pathlib.Path(capture_invocation).write_bytes(pathlib.Path(path).read_bytes())
            outcome = os.environ.get("GAZETTE_FAKE_OUTCOME")
            generator = os.environ.get("GAZETTE_FAKE_GENERATOR")
            if generator:
                outcome = subprocess.check_output([sys.executable, generator, path], text=True).strip()
            proxy = os.environ.get("GAZETTE_CONTROL_PROXY")
            if proxy:
                original = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
                pathlib.Path(os.environ["GAZETTE_PROXY_TARGET"]).write_text(original["control_socket"], encoding="utf-8")
                original["control_socket"] = proxy
                proxied = pathlib.Path(path).with_name("gazette-proxied-invocation.json")
                proxied.write_text(json.dumps(original), encoding="utf-8")
                path = str(proxied)
            if outcome:
                helper_env = os.environ | {"PYTHONPATH": ".gazette-runtime"}
                returned = subprocess.run([sys.executable, "-m", "gazette.return_bridge", "submit",
                                           "--invocation", path, "--outcome", outcome], env=helper_env)
                if returned.returncode and not os.environ.get("GAZETTE_IGNORE_RETURN_ERROR"):
                    raise SystemExit(returned.returncode)
            hold = os.environ.get("GAZETTE_FAKE_HOLD")
            if hold:
                pathlib.Path(hold).write_text("submitted", encoding="utf-8")
                while not pathlib.Path(hold + ".release").exists():
                    import time; time.sleep(0.02)
            print('{"type":"thread.started","thread_id":"pinned-fixture","model":"gpt-5.6-luna","effort":"high"}')
            raise SystemExit(int(os.environ.get("GAZETTE_FAKE_EXIT", "0")))
        """), encoding="utf-8")
        self.fake.chmod(self.fake.stat().st_mode | stat.S_IXUSR)
        self.claude = self.bin / "claude"
        self.claude.write_text(textwrap.dedent("""\
            #!/usr/bin/env python3
            import os, pathlib, re, subprocess, sys
            prompt = sys.stdin.read()
            path = re.search(r"Prepared invocation: (.+)", prompt).group(1).strip()
            capture = os.environ.get("GAZETTE_CAPTURE_PROMPT")
            if capture:
                pathlib.Path(capture).write_text(prompt, encoding="utf-8")
            outcome = os.environ.get("GAZETTE_FAKE_OUTCOME")
            if outcome:
                helper_env = os.environ | {"PYTHONPATH": ".gazette-runtime"}
                subprocess.run([sys.executable, "-m", "gazette.return_bridge", "submit",
                                "--invocation", path, "--outcome", outcome], check=True, env=helper_env)
            print('{"type":"system","subtype":"init","session_id":"pinned-fixture","model":"claude-opus-5","effort":"high"}')
        """), encoding="utf-8")
        self.claude.chmod(self.claude.stat().st_mode | stat.S_IXUSR)

    def tearDown(self):
        self.temp.cleanup()

    def config(self, harness: str = "codex"):
        from gazette.config import Config

        model = "gpt-5.6-luna" if harness == "codex" else "claude-opus-5"
        permissions = ({"sandbox": "workspace-write", "approval": "never", "network_access": True}
                       if harness == "codex" else {"permission_mode": "acceptEdits", "permission_prompts": "none"})
        self.routing.write_text(json.dumps({
            "schema_version": 3,
            "models": {tier: {"harness": harness, "model": model}
                       for tier in ("specified", "established", "open", "foundational")},
            "harness_permissions": {harness: permissions},
        }), encoding="utf-8")

        return Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=self.root,
                      public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                      run_distribution=PINNED_RUN, routing_config=self.routing)

    def selection_outcome(self):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, read_record(self.newsroom), "select"),
            "brief": {"questions": [{
                "id": "question", "question": "What does the retained baseline establish?",
                "why_it_matters": "It gives readers an honest scope.",
                "evidence": ["baselines/baseline.json"], "hypotheses": ["A bounded explanation is useful."],
                "revisit_condition": "New retained evidence changes the answer.",
            }]},
            "dossier": {"story_id": "story", "commission": {
                "question": "What does the retained baseline establish?",
                "reader_value": "An honest explanation of retained observation.",
                "source_boundary": ["baselines/baseline.json"],
                "return_condition": "Return supported findings or no draft.",
                "initial_evidence": ["baselines/baseline.json"], "constraints": ["No invented novelty."],
            }, "source_findings": [], "challenge": None, "dispositions": []},
            "decision": {"kind": "commission", "reason": "The question is bounded and supported.",
                         "revisit_condition": "New retained evidence."},
            "evidence": ["baselines/baseline.json"],
        }

    def selection_disposition_outcome(self, kind="hold"):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, read_record(self.newsroom), "select"),
            "brief": {"questions": []},
            "decision": {
                "kind": kind,
                "reason": f"The available evidence supports a {kind}.",
                "revisit_condition": "A new retained observation changes the editorial basis.",
            },
            "evidence": ["baselines/baseline.json"],
        }

    def report_outcome(self):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, read_record(self.newsroom), "report"),
            "findings": [{"id": "finding", "claim": "The retained baseline is a bounded observation.",
                          "material": True, "kind": "observation",
                          "source_refs": ["baselines/baseline.json"],
                          "support": "The saved baseline records its collection scope.",
                          "limits": "It does not establish new activity."}],
            "gaps": [], "evidence": ["baselines/baseline.json"],
            "revisit_condition": "New retained evidence changes the explanation.",
        }

    def report_with_article_outcome(self):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, read_record(self.newsroom), "report"),
            "findings": [{"id": "finding", "claim": "The retained baseline is a bounded observation.",
                          "material": True, "kind": "observation",
                          "source_refs": ["baselines/baseline.json"],
                          "support": "The saved baseline records its collection scope.",
                          "limits": "It does not establish new activity."}],
            "gaps": [], "revisit_condition": "New retained evidence changes the explanation.",
            "sources": [{"id": "source", "origin": "https://example.invalid/source",
                         "public_url": "https://example.invalid/source",
                         "captured_at": "2026-09-20T00:00:00+00:00", "retrieval_outcome": "retrieved",
                         "source_object": "published source", "revision": "abc123",
                         "content_type": "text/plain", "body_base64": "cmV0YWluZWQgc291cmNlIGJ5dGVz"}],
            "article": {"title": "A bounded observation", "standfirst": "Gazette explains the retained baseline.",
                        "paragraphs": [{"text": "The retained baseline records an observation interval.",
                                        "citation_refs": ["stories/story/sources/source.json"]}],
                        "claims": [{"id": "claim", "finding_ids": ["finding"], "material": True}],
                        "uncertainty": "The account is limited to the retained interval.",
                        "disclosures": "Gazette conducted this reporting; review is internal Gazette review.",
                        "byline": "Gazette"},
            "evidence": ["baselines/baseline.json"],
        }

    def challenge_outcome(self):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        record = read_record(self.newsroom)
        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, record, "challenge"),
            "findings": [{"id": "challenge", "affected_claim_ids": ["claim"],
                          "article_ref": record["article_ref"], "dossier_ref": record["dossier_ref"],
                          "material": True, "evidence_refs": ["baselines/baseline.json"],
                          "finding": "The article keeps its uncertainty visible.",
                          "resolution_condition": "The exact article retains its uncertainty."}],
            "examination_limits": ["Only retained evidence was examined."],
            "evidence": ["baselines/baseline.json"],
        }

    def edit_disposition_outcome(self, kind):
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        return {
            "schema_version": 1,
            "expected_inputs": expected_inputs(self.newsroom, read_record(self.newsroom), "edit"),
            "brief": {"questions": []},
            "decision": {"kind": kind, "reason": f"The exact article supports a {kind}.",
                         "revisit_condition": "New retained evidence changes the editorial basis."},
            "dispositions": [{"finding_id": "challenge", "status": "resolved",
                              "evidence_refs": ["baselines/baseline.json"],
                              "reason": "The exact article states its uncertainty."}],
            "evidence": ["baselines/baseline.json"],
        }

    def environment(self, outcome: Path, capture: Path | None = None, invocation: Path | None = None,
                    hold: Path | None = None, generator: Path | None = None,
                    exit_after_submit: bool = False, proxy: Path | None = None,
                    proxy_target: Path | None = None, ignore_return_error: bool = False):
        root = Path(__file__).parents[1]
        existing = os.environ.get("PYTHONPATH")
        return os.environ | {
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "PYTHONPATH": f"{root}{os.pathsep}{existing}" if existing else str(root),
            "WEFORGE_ROUTING_CONFIG": str(self.routing),
            "GAZETTE_FAKE_OUTCOME": str(outcome),
            **({"GAZETTE_CAPTURE_PROMPT": str(capture)} if capture else {}),
            **({"GAZETTE_CAPTURE_INVOCATION": str(invocation)} if invocation else {}),
            **({"GAZETTE_FAKE_HOLD": str(hold)} if hold else {}),
            **({"GAZETTE_FAKE_GENERATOR": str(generator)} if generator else {}),
            **({"GAZETTE_FAKE_EXIT": "17"} if exit_after_submit else {}),
            **({"GAZETTE_CONTROL_PROXY": str(proxy)} if proxy else {}),
            **({"GAZETTE_PROXY_TARGET": str(proxy_target)} if proxy_target else {}),
            **({"GAZETTE_IGNORE_RETURN_ERROR": "1"} if ignore_return_error else {}),
        }

    def test_gazette_json_return_is_accepted_end_to_end(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        self.assertEqual(receipt.disposition, "continue")
        self.assertEqual(read_record(self.newsroom)["stage"], "observed")
        self.assertEqual(read_record(self.newsroom)["run"]["ownership"], "returning")
        run.record_receipt(self.newsroom, read_record(self.newsroom), receipt)
        self.assertEqual(read_record(self.newsroom)["stage"], "reporting")
        self.assertTrue(Path(receipt.result_path).is_file())

    def test_selection_hold_returns_terminal_fulfilled_receipt_from_proposed_record(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection-hold.json"
        outcome.write_text(json.dumps(self.selection_disposition_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        result = json.loads(Path(receipt.result_path).read_text(encoding="utf-8"))

        self.assertEqual(receipt.disposition, "fulfilled")
        self.assertEqual(result["checkpoint"]["sha256"],
                         hashlib.sha256((self.newsroom / "record.json").read_bytes()).hexdigest())
        self.assertEqual(result["reason"], "The available evidence supports a hold.")
        self.assertIn("baselines/baseline.json", result["evidence"])
        self.assertNotEqual(result["next_action"], "Gazette will select the next saved editorial stage")

    def test_selection_decline_returns_terminal_fulfilled_receipt_from_proposed_record(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection-decline.json"
        outcome.write_text(json.dumps(self.selection_disposition_outcome("decline")), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        result = json.loads(Path(receipt.result_path).read_text(encoding="utf-8"))

        self.assertEqual(receipt.disposition, "fulfilled")
        self.assertEqual(result["reason"], "The available evidence supports a decline.")
        self.assertIn("baselines/baseline.json", result["evidence"])
        self.assertNotEqual(result["next_action"], "Gazette will select the next saved editorial stage")

    def _reach_challenge(self):
        from gazette import run
        from gazette.records import read_record

        selection = self.root / "selection.json"
        selection.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(selection))
        run.record_receipt(self.newsroom, read_record(self.newsroom), receipt)

        report = self.root / "report-with-article.json"
        report.write_text(json.dumps(self.report_with_article_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "report",
                                    env=self.environment(report))
        run.record_receipt(self.newsroom, read_record(self.newsroom), receipt)

        challenge = self.root / "challenge.json"
        challenge.write_text(json.dumps(self.challenge_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "challenge",
                                    env=self.environment(challenge))
        run.record_receipt(self.newsroom, read_record(self.newsroom), receipt)

    def test_post_challenge_hold_returns_terminal_fulfilled_receipt(self):
        from gazette import run
        from gazette.records import read_record

        self._reach_challenge()
        outcome = self.root / "edit-hold.json"
        outcome.write_text(json.dumps(self.edit_disposition_outcome("hold")), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "edit",
                                    env=self.environment(outcome))
        result = json.loads(Path(receipt.result_path).read_text(encoding="utf-8"))

        self.assertEqual(receipt.disposition, "fulfilled")
        self.assertEqual(result["reason"], "The exact article supports a hold.")
        self.assertIn("stories/story/articles/", " ".join(result["evidence"]))

    def test_post_challenge_decline_returns_terminal_fulfilled_receipt(self):
        from gazette import run
        from gazette.records import read_record

        self._reach_challenge()
        outcome = self.root / "edit-decline.json"
        outcome.write_text(json.dumps(self.edit_disposition_outcome("decline")), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "edit",
                                    env=self.environment(outcome))
        result = json.loads(Path(receipt.result_path).read_text(encoding="utf-8"))

        self.assertEqual(receipt.disposition, "fulfilled")
        self.assertEqual(result["reason"], "The exact article supports a decline.")
        self.assertIn("stories/story/articles/", " ".join(result["evidence"]))

    def test_stale_active_invocation_association_is_rejected(self):
        from gazette import run
        from gazette.records import read_record
        import threading
        import time

        outcome = self.root / "selection.json"
        invocation = self.root / "invocation.json"
        hold = self.root / "hold"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        settled, failures = [], []
        worker = threading.Thread(target=lambda: settled.append(
            run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                              env=self.environment(outcome, invocation=invocation, hold=hold))),
            daemon=True)
        worker.start()
        deadline = time.monotonic() + 10
        while not hold.exists() and time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertTrue(hold.exists(), "fixture stage did not submit while its supervisor was live")
        stale = json.loads(invocation.read_text(encoding="utf-8"))
        stale["invocation_id"] = "00000000-0000-4000-8000-000000000001"
        stale_path = self.root / "stale-invocation.json"
        stale_path.write_text(json.dumps(stale), encoding="utf-8")
        result = subprocess.run([sys.executable, "-m", "gazette.return_bridge", "submit",
                                 "--invocation", str(stale_path), "--outcome", str(outcome)],
                                text=True, capture_output=True, env=self.environment(outcome))
        (self.root / "hold.release").write_text("release", encoding="utf-8")
        worker.join(timeout=10)
        self.assertFalse(worker.is_alive())
        self.assertFalse(failures)
        self.assertEqual(result.returncode, 4, result.stderr)
        self.assertIn("inactive", result.stderr)

    def test_prepared_entry_has_no_superpowers_policy_content(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        prompt = self.root / "prompt.txt"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                          env=self.environment(outcome, prompt))
        text = prompt.read_text(encoding="utf-8").casefold()
        self.assertNotIn("superpowers", text)
        self.assertIn("gazette editorial stage", text)

    def test_claude_adapter_prompt_has_no_superpowers_policy_content(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        prompt = self.root / "claude-prompt.txt"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        run.execute_stage(self.config("claude"), self.newsroom, read_record(self.newsroom), "select",
                          env=self.environment(outcome, prompt))
        text = prompt.read_text(encoding="utf-8").casefold()
        self.assertNotIn("superpowers", text)
        self.assertIn("gazette editorial stage", text)

    def test_resumed_stage_receives_current_basis(self):
        from gazette import run
        from gazette.records import read_record

        selection = self.root / "selection.json"
        selection.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        first = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                  env=self.environment(selection))
        run.record_receipt(self.newsroom, read_record(self.newsroom), first)
        expected = run.discover(self.config(), self.newsroom, env=self.environment(selection))["stage_basis"]
        report = self.root / "report.json"
        captured = self.root / "report-invocation.json"
        report.write_text(json.dumps(self.report_outcome()), encoding="utf-8")
        second = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "report",
                                   env=self.environment(report, invocation=captured))
        prepared = json.loads(captured.read_text(encoding="utf-8"))
        self.assertEqual(prepared["stage"]["basis"], expected)
        self.assertEqual(second.disposition, "continue")

    def test_reinspection_activates_a_return_after_submit_before_receipt_finalization(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        provisional = read_record(self.newsroom)
        self.assertEqual(provisional["run"]["ownership"], "returning")
        reconciled = run.reconcile_return(self.config(), self.newsroom, provisional,
                                          env=self.environment(outcome))
        self.assertTrue(reconciled)
        record = read_record(self.newsroom)
        self.assertEqual(record["stage"], "reporting")
        self.assertEqual(record["run"]["ownership"], "settled")
        self.assertEqual(record["run"]["invocation"], receipt.invocation_id)

    def test_lost_submit_response_reconciles_the_persisted_result_by_receipt_checkpoint(self):
        from gazette import run
        from gazette.records import read_record

        outcome, proxy, target = self.root / "selection.json", self.root / "proxy.sock", self.root / "target"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        forwarder = self.root / "drop-response.py"
        forwarder.write_text(textwrap.dedent("""\
            import os, socket, sys, time
            from pathlib import Path
            proxy, target_file = sys.argv[1:]
            try:
                os.unlink(proxy)
            except FileNotFoundError:
                pass
            listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            listener.bind(proxy)
            listener.listen(2)
            for exchange in range(2):
                client, _ = listener.accept()
                message = b""
                while True:
                    block = client.recv(65536)
                    if not block:
                        break
                    message += block
                deadline = time.monotonic() + 10
                while not Path(target_file).exists() and time.monotonic() < deadline:
                    time.sleep(.01)
                target = Path(target_file).read_text(encoding="utf-8")
                upstream = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                directory, name = os.path.dirname(target), os.path.basename(target)
                directory_fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
                try:
                    upstream.connect(f"/proc/self/fd/{directory_fd}/{name}")
                finally:
                    os.close(directory_fd)
                upstream.sendall(message)
                upstream.shutdown(socket.SHUT_WR)
                response = b""
                while True:
                    block = upstream.recv(65536)
                    if not block:
                        break
                    response += block
                upstream.close()
                if exchange == 0:
                    client.sendall(response)
                client.close()
            listener.close()
        """), encoding="utf-8")
        proxy_process = subprocess.Popen([sys.executable, str(forwarder), str(proxy), str(target)])
        try:
            receipt = run.execute_stage(
                self.config(), self.newsroom, read_record(self.newsroom), "select",
                env=self.environment(outcome, proxy=proxy, proxy_target=target, ignore_return_error=True),
            )
            provisional = read_record(self.newsroom)
            self.assertEqual(provisional["run"]["ownership"], "returning")
            self.assertTrue(Path(receipt.result_path).is_file())
            self.assertEqual(receipt.receipt["checkpoint"]["sha256"],
                             hashlib.sha256((self.newsroom / "record.json").read_bytes()).hexdigest())
            self.assertTrue(run.reconcile_return(
                self.config(), self.newsroom, provisional,
                env=self.environment(outcome, proxy=proxy, proxy_target=target, ignore_return_error=True),
            ))
            self.assertEqual(read_record(self.newsroom)["stage"], "reporting")
        finally:
            try:
                proxy_process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proxy_process.terminate()
                proxy_process.wait(timeout=10)

    def test_mismatched_receipt_cannot_activate_a_provisional_return(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        mismatched = dict(receipt.receipt)
        checkpoint = dict(mismatched["checkpoint"])
        checkpoint["sha256"] = "0" * 64
        mismatched["checkpoint"] = checkpoint
        invalid = run.RunReceipt(run_id=receipt.run_id, body=receipt.body,
                                 invocation_id=receipt.invocation_id, disposition=receipt.disposition,
                                 receipt=mismatched, result_path=receipt.result_path,
                                 invocation_path=receipt.invocation_path)
        with self.assertRaises(run.RunError):
            run.record_receipt(self.newsroom, read_record(self.newsroom), invalid)
        self.assertEqual(read_record(self.newsroom)["run"]["ownership"], "returning")

    def test_receipt_for_another_invocation_cannot_activate_a_provisional_return(self):
        from gazette import run
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        other_id = "00000000-0000-4000-8000-000000000001"
        mismatched = dict(receipt.receipt)
        mismatched["invocation_id"] = other_id
        invalid = run.RunReceipt(run_id=receipt.run_id, body=receipt.body, invocation_id=other_id,
                                 disposition=receipt.disposition, receipt=mismatched,
                                 result_path=receipt.result_path, invocation_path=receipt.invocation_path)
        with self.assertRaises(run.RunError):
            run.record_receipt(self.newsroom, read_record(self.newsroom), invalid)
        self.assertEqual(read_record(self.newsroom)["run"]["ownership"], "returning")

    def test_post_submit_supervisor_rejection_records_unaccepted_blocker(self):
        from gazette import run
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette.records import read_record

        outcome = self.root / "selection.json"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        before = sorted(path.name for path in (self.newsroom / "baselines").iterdir())
        with patch.dict(os.environ, self.environment(outcome, exit_after_submit=True), clear=True):
            self.assertEqual(run_editorial_cycle(self.config(), "cycle-1"), 2)
        record = read_record(self.newsroom)
        self.assertEqual(record["stage"], "blocked")
        self.assertEqual(record["blocker"]["kind"], "return_failure")
        self.assertEqual(record["blocker"]["unaccepted"]["stage"], "select")
        report = run.inspect(self.config(), self.newsroom, record["run"]["body"], record["run"]["id"])
        persisted = (Path(report["operational_dir"]) / record["run"]["id"] / "invocations"
                     / record["run"]["invocation"] / "result.json")
        self.assertTrue(persisted.is_file())
        with self.assertRaises(CycleError):
            run_editorial_cycle(self.config(), "different-cycle")
        self.assertEqual(sorted(path.name for path in (self.newsroom / "baselines").iterdir()), before)
        stopped = subprocess.run([str(PINNED_RUN), "stop", "--workspace", str(self.newsroom),
                                 "--body", record["run"]["body"], "--run", record["run"]["id"]],
                                text=True, capture_output=True, env=self.environment(outcome))
        self.assertEqual(stopped.returncode, 0, stopped.stderr)

    def test_reasoned_blocked_return_has_no_editorial_verdict_or_dependent_stage(self):
        from gazette import run
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette.editorial import expected_inputs
        from gazette.records import read_record

        expected = expected_inputs(self.newsroom, read_record(self.newsroom), "select")
        outcome = self.root / "blocked.json"
        outcome.write_text(json.dumps({
            "schema_version": 1,
            "expected_inputs": expected,
            "blocked": {
                "reason": "The supplied baseline association is unreadable.",
                "evidence_refs": ["baselines/baseline.json"],
            },
        }), encoding="utf-8")
        receipt = run.execute_stage(self.config(), self.newsroom, read_record(self.newsroom), "select",
                                    env=self.environment(outcome))
        self.assertEqual(receipt.disposition, "blocked")
        run.record_receipt(self.newsroom, read_record(self.newsroom), receipt)
        record = read_record(self.newsroom)
        self.assertEqual(record["stage"], "blocked")
        self.assertEqual(record["blocker"]["reason"], "The supplied baseline association is unreadable.")
        self.assertEqual(record["blocker"]["evidence_refs"], ["baselines/baseline.json"])
        self.assertEqual(record["blocker"]["expected_inputs"], expected)
        self.assertIsNone(record["editorial_outcome"])
        with self.assertRaises(CycleError):
            run_editorial_cycle(self.config(), "different-cycle")

    def test_finite_cycle_drives_four_pinned_run_stages_to_exact_approval(self):
        from gazette.cycle import run_editorial_cycle
        from gazette.records import read_record

        generator = self.root / "outcomes.py"
        generator.write_text(textwrap.dedent("""\
            import json, sys
            from pathlib import Path
            from gazette.editorial import expected_inputs
            from gazette.records import read_record
            invocation = json.loads(Path(sys.argv[1]).read_text())
            newsroom = Path(invocation["workspace"])
            record = read_record(newsroom)
            stage = {"observed": "select", "reporting": "report", "challenging": "challenge", "disposing": "edit"}[record["stage"]]
            common = {"schema_version": 1, "expected_inputs": expected_inputs(newsroom, record, stage), "evidence": ["baselines/baseline.json"]}
            if stage == "select":
                result = common | {"brief": {"questions": [{"id": "question", "question": "What does the retained baseline establish?", "why_it_matters": "It gives readers an honest scope.", "evidence": ["baselines/baseline.json"], "hypotheses": ["A bounded explanation is useful."], "revisit_condition": "New retained evidence changes the answer."}]}, "dossier": {"story_id": "story", "commission": {"question": "What does the retained baseline establish?", "reader_value": "An honest explanation.", "source_boundary": ["baselines/baseline.json"], "return_condition": "Return supported findings or no draft.", "initial_evidence": ["baselines/baseline.json"], "constraints": ["No invented novelty."]}, "source_findings": [], "challenge": None, "dispositions": []}, "decision": {"kind": "commission", "reason": "The question is bounded.", "revisit_condition": "New retained evidence."}}
            elif stage == "report":
                result = common | {"findings": [{"id": "finding", "claim": "The retained baseline is a bounded observation.", "material": True, "kind": "observation", "source_refs": ["baselines/baseline.json"], "support": "The saved baseline records its collection scope.", "limits": "It does not establish new activity."}], "gaps": [], "revisit_condition": "New retained evidence.", "sources": [{"id": "source", "origin": "https://example.invalid/source", "public_url": "https://example.invalid/source", "captured_at": "2026-09-20T00:00:00+00:00", "retrieval_outcome": "retrieved", "source_object": "published source", "revision": "abc123", "content_type": "text/plain", "body_base64": "cmV0YWluZWQgc291cmNlIGJ5dGVz"}], "article": {"title": "A bounded observation", "standfirst": "Gazette explains the retained baseline.", "paragraphs": [{"text": "The retained baseline records an observation interval.", "citation_refs": ["stories/story/sources/source.json"]}], "claims": [{"id": "claim", "finding_ids": ["finding"], "material": True}], "uncertainty": "The account is limited to the retained interval.", "disclosures": "Gazette conducted this reporting; any review is internal Gazette review.", "byline": "Gazette"}}
            elif stage == "challenge":
                result = common | {"findings": [{"id": "challenge", "affected_claim_ids": ["claim"], "article_ref": record["article_ref"], "dossier_ref": record["dossier_ref"], "material": True, "evidence_refs": ["baselines/baseline.json"], "finding": "The uncertainty must remain near the claim.", "resolution_condition": "The exact article retains its uncertainty."}], "examination_limits": ["Only retained evidence was examined."]}
            else:
                result = common | {"brief": {"questions": []}, "decision": {"kind": "approve", "reason": "The exact challenged article is useful at its supported scope.", "revisit_condition": "New evidence.", "article_ref": record["article_ref"]}, "dispositions": [{"finding_id": "challenge", "status": "resolved", "evidence_refs": ["baselines/baseline.json"], "reason": "The exact article states its uncertainty."}]}
            destination = Path(invocation["invocation_dir"]) / "outcome.json"
            destination.write_text(json.dumps(result))
            print(destination)
        """), encoding="utf-8")
        with patch.dict(os.environ, self.environment(self.root / "unused.json", generator=generator), clear=True):
            status = run_editorial_cycle(self.config(), "cycle-1")
        self.assertEqual(status, 0)
        record = read_record(self.newsroom)
        self.assertEqual(record["stage"], "settled")
        self.assertEqual(record["editorial_outcome"]["kind"], "approved")

    def _launch_active_stage(self, outcome: Path, hold: Path):
        """Launch through a separate coordinator process so it can be interrupted."""
        code = f'''\
from pathlib import Path
from gazette.config import Config
from gazette.records import read_record
from gazette.run import execute_stage
config = Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=Path({str(self.root)!r}),
                public_key="z6fixture", alias="Gazette", newsroom=Path({str(self.newsroom)!r}),
                run_distribution=Path({str(PINNED_RUN)!r}), routing_config=Path({str(self.routing)!r}))
execute_stage(config, config.newsroom, read_record(config.newsroom), "select")
'''
        return subprocess.Popen([sys.executable, "-c", code], text=True, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, env=self.environment(outcome, hold=hold))

    def _wait_for(self, path: Path):
        import time

        deadline = time.monotonic() + 10
        while not path.exists() and time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertTrue(path.exists(), "fixture stage did not reach its active post-submit hold")

    def test_interrupted_coordinator_blocks_different_cycle_before_any_write(self):
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette import run

        outcome, hold = self.root / "selection.json", self.root / "hold"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        coordinator = self._launch_active_stage(outcome, hold)
        self._wait_for(hold)
        before = (self.newsroom / "record.json").read_bytes()
        coordinator.kill()
        coordinator.communicate(timeout=10)
        with self.assertRaises(CycleError):
            run_editorial_cycle(self.config(), "different-cycle")
        self.assertEqual((self.newsroom / "record.json").read_bytes(), before)
        self.assertEqual(sorted(path.name for path in (self.newsroom / "baselines").iterdir()), ["baseline.json"])
        discovered = run.discover(self.config(), self.newsroom, env=self.environment(outcome))
        stopped = subprocess.run([str(PINNED_RUN), "stop", "--workspace", str(self.newsroom),
                                 "--body", discovered["body"], "--run", discovered["run_id"]],
                                text=True, capture_output=True, env=self.environment(outcome))
        self.assertEqual(stopped.returncode, 0, stopped.stderr)

    def test_recorded_stop_cannot_be_bypassed_by_changing_cycle_id(self):
        from gazette.cycle import CycleError, run_editorial_cycle
        from gazette import run
        from gazette.records import read_record

        outcome, hold = self.root / "selection.json", self.root / "hold"
        outcome.write_text(json.dumps(self.selection_outcome()), encoding="utf-8")
        coordinator = self._launch_active_stage(outcome, hold)
        self._wait_for(hold)
        discovered = run.discover(self.config(), self.newsroom, env=self.environment(outcome))
        before = (self.newsroom / "record.json").read_bytes()
        stopped = subprocess.run([str(PINNED_RUN), "stop", "--workspace", str(self.newsroom),
                                 "--body", discovered["body"], "--run", discovered["run_id"]],
                                text=True, capture_output=True, env=self.environment(outcome))
        self.assertEqual(stopped.returncode, 0, stopped.stderr)
        with self.assertRaises(CycleError):
            run_editorial_cycle(self.config(), "different-cycle")
        record = read_record(self.newsroom)
        self.assertEqual(record["stage"], "blocked")
        self.assertEqual(record["blocker"]["kind"], "return_failure")
        self.assertNotEqual((self.newsroom / "record.json").read_bytes(), before)
        self.assertEqual(sorted(path.name for path in (self.newsroom / "baselines").iterdir()), ["baseline.json"])
        coordinator.communicate(timeout=10)
