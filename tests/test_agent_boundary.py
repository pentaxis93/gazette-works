from __future__ import annotations

from contextlib import ExitStack
import json
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

from gazette.agents import build_argv
from gazette.cycle import CycleError, _validate_output, run_editorial_cycle
from gazette.handover import (HandoverError, article, assemble_prompt, citation_refs,
                              finish_decision, learning, meeting_decision, source_descriptor)
from gazette.records import read_record, replace_record, write_immutable_json
from gazette.routing import Resolution
from tests.support.newsroom import baseline, configured, cycle_patches, fake_harness


class AgentBoundaryTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.config = configured(self.root)

    def tearDown(self): self.temporary.cleanup()

    def prime_pitching(self, invocation=None):
        baseline_ref = baseline(self.config)
        change = write_immutable_json(self.config.newsroom, "work/cycle-1/change.json", {"mode": "initial"})
        record = read_record(self.config.newsroom)
        replacement = record | {"active_cycle": "cycle-1", "stage": "pitching", "invocation": invocation,
            "progress": {"meeting_sendback": False, "finish_sendback": False,
                         "baseline_ref": baseline_ref, "change_ref": change}, "outcome": None}
        replace_record(self.config.newsroom, replacement, record["revision"])

    def execute_cycle(self, plan=None):
        with fake_harness(self.root, plan), ExitStack() as stack:
            for context in cycle_patches(self.config): stack.enter_context(context)
            return run_editorial_cycle(self.config, "cycle-1")

    def test_prompt_is_charter_then_current_craft_note_and_paths(self):
        prompt = assemble_prompt(self.config.newsroom, "standards", {"page": "/page", "output": "/out"})
        positions = [prompt.index(text) for text in ("# Charter", "# Current standards craft",
                                                     "# Hand-over", "# Concrete paths")]
        self.assertEqual(positions, sorted(positions))
        self.assertIn("Put the story above the fold", prompt)
        self.assertIn("# Current standards craft\n\n# Standards", prompt)
        self.assertIn("- page: /page", prompt)

    def test_repair_prompt_adds_only_mechanical_problem_and_repair_note(self):
        prompt = assemble_prompt(self.config.newsroom, "editor-meeting", {"pitches": "/p"},
                                 repair="meeting decision names an unknown pitch")
        self.assertIn("one mechanical repair attempt", prompt)
        self.assertIn("Problem: meeting decision names an unknown pitch", prompt)

    def test_codex_launch_argv_carries_model_and_effort(self):
        resolution = Resolution("writer", "advanced", "codex", "gpt-fixture", "high", "agents-default")
        argv = build_argv(resolution, Path("/tmp/invocation"))
        self.assertIn("gpt-fixture", argv); self.assertIn('model_reasoning_effort="high"', argv)

    def test_interrupted_partial_output_is_discarded_and_rerun_from_saved_inputs(self):
        directory = self.config.newsroom / "work/cycle-1/tasks/reporter-pitch-1/attempt-1"
        (directory / "output").mkdir(parents=True); (directory / "output/partial.md").write_text("partial")
        self.prime_pitching({"task": "reporter-pitch-1", "role": "reporter",
                             "dir": directory.relative_to(self.config.newsroom).as_posix(),
                             "serial": 1, "repair_count": 0, "repair_problem": None})
        self.assertEqual(self.execute_cycle(), 0)
        counts = json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())
        self.assertEqual(counts["reporter-pitch"], 1)

    def test_completed_usable_output_is_accepted_once_after_coordinator_loss(self):
        directory = self.config.newsroom / "work/cycle-1/tasks/reporter-pitch-1/attempt-1"
        output = directory / "output/pitches"; output.mkdir(parents=True)
        (output / "pitch-a.md").write_text("A pitch.\n")
        (directory / "output/recommendation.md").write_text("Recommend it.\n")
        (directory / "exit.json").write_text(json.dumps({
            "returncode": 0, "interrupted_by": 2,
        }))
        self.prime_pitching({"task": "reporter-pitch-1", "role": "reporter",
                             "dir": directory.relative_to(self.config.newsroom).as_posix(),
                             "serial": 1, "repair_count": 0, "repair_problem": None})
        self.assertEqual(self.execute_cycle(), 0)
        counts = json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())
        self.assertNotIn("reporter-pitch", counts)

    def test_recorded_coordinator_interruption_does_not_consume_the_repair(self):
        directory = self.config.newsroom / "work/cycle-1/tasks/reporter-pitch-1/attempt-1"
        (directory / "output").mkdir(parents=True)
        (directory / "exit.json").write_text(json.dumps({
            "returncode": -15, "group_killed": False, "interrupted_by": 15,
        }))
        self.prime_pitching({"task": "reporter-pitch-1", "role": "reporter",
                             "dir": directory.relative_to(self.config.newsroom).as_posix(),
                             "serial": 1, "repair_count": 0, "repair_problem": None})
        self.assertEqual(self.execute_cycle({"reporter-pitch": ["missing", "default"]}), 0)
        counts = json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())
        self.assertEqual(counts["reporter-pitch"], 2)

    def test_live_saved_process_prevents_rerun(self):
        directory = self.config.newsroom / "work/cycle-1/tasks/reporter-pitch-1/attempt-1"
        directory.mkdir(parents=True)
        self.prime_pitching({"task": "reporter-pitch-1", "role": "reporter",
                             "dir": directory.relative_to(self.config.newsroom).as_posix(),
                             "serial": 1, "repair_count": 0, "repair_problem": None})
        with fake_harness(self.root), patch("gazette.cycle.agents.invocation_liveness", return_value="agent is live"):
            with self.assertRaisesRegex(CycleError, "agent is live"):
                run_editorial_cycle(self.config, "cycle-1")

    def test_every_article_task_rejects_unrenderable_body_and_references(self):
        base = {
            "title": "A story",
            "standfirst": "A useful summary.",
            "body": [{"type": "paragraph", "text": "Supported."}],
            "uncertainty": "Bounded.",
            "disclosure": "Gazette covers its forge.",
        }
        malformed = {
            "paragraph": [{"type": "paragraph"}],
            "list": [{"type": "list", "style": "ordered", "items": "bad"}],
            "comparison": [{"type": "comparison", "headers": [{"text": "A"}],
                            "rows": [[]]}],
            "figure": [{"type": "figure", "asset": "evidence/assets/missing.png",
                        "alt": "Missing", "caption": "Missing."}],
            "citation": [{"type": "paragraph", "text": "Unsupported.",
                          "citations": ["evidence/sources/missing.json"]}],
        }
        for task in ("writer-1", "editor-finish-1", "editor-correction-notice"):
            for name, body in malformed.items():
                with self.subTest(task=task, malformed=name):
                    output = self.root / f"{task}-{name}"
                    output.mkdir()
                    (output / "article.json").write_text(json.dumps(base | {"body": body}))
                    if task.startswith("editor-finish"):
                        (output / "finish.md").write_text("Finish.\n")
                        (output / "decision.json").write_text('{"decision":"approve"}')
                    if task.startswith("editor-correction"):
                        (output / "notice.md").write_text("Correction.\n")
                    with self.assertRaises(HandoverError):
                        _validate_output(
                            self.config,
                            task,
                            output,
                            {"story_id": "story-1", "finish_sendback": False},
                        )

    def test_decision_validators_are_total_over_json_values(self):
        path = self.root / "decision.json"
        for validator, kwargs in (
                (meeting_decision, {"pitches": {"pitch.md"}, "send_back_used": False}),
                (finish_decision, {"send_back_used": False})):
            for decision in (None, 7, [], {}, True):
                with self.subTest(validator=validator.__name__, decision=decision):
                    path.write_text(json.dumps({"decision": decision}))
                    with self.assertRaises(HandoverError):
                        validator(path, **kwargs)
        malformed_fields = (
            (meeting_decision, {"decision": "assign", "pitch": []},
             {"pitches": {"pitch.md"}, "send_back_used": False}),
            (finish_decision, {"decision": "send_back", "target": []},
             {"send_back_used": False}),
        )
        for validator, value, kwargs in malformed_fields:
            with self.subTest(validator=validator.__name__, value=value):
                path.write_text(json.dumps(value))
                with self.assertRaises(HandoverError):
                    validator(path, **kwargs)

    def test_article_validator_is_total_over_nested_json_values(self):
        base = {"title": "A story", "standfirst": "A useful summary.",
                "body": [{"type": "paragraph", "text": "Supported."}],
                "uncertainty": "Bounded.", "disclosure": "Gazette covers its forge."}
        malformed = (
            [{"type": []}],
            [{"type": "list", "style": "ordered", "items": None}],
            [{"type": "list", "style": [], "items": [{"text": "Item"}]}],
            [{"type": "list", "style": "ordered", "items": [None]}],
            [{"type": "comparison", "headers": None, "rows": []}],
            [{"type": "comparison", "headers": [{"text": "A"}], "rows": [None]}],
            [{"type": "comparison", "headers": [{"text": "A"}], "rows": [[None]]}],
            [{"type": "paragraph", "text": "Supported.", "citations": None}],
            [{"type": "figure", "asset": None, "alt": "Figure", "caption": "Caption."}],
        )
        path = self.root / "article.json"
        for body in malformed:
            with self.subTest(body=body):
                path.write_text(json.dumps(base | {"body": body}))
                with self.assertRaises(HandoverError):
                    article(path)
        self.assertEqual(citation_refs(base | {"body": [
            {"type": "paragraph", "text": "Supported.", "items": 1}
        ]}), [])

    def test_source_descriptor_url_validation_is_total(self):
        descriptor = self.root / "source.json"
        base = {
            "captured_at": "2026-09-23T00:00:00Z",
            "description": "A source.",
            "file": "sources/source.txt",
        }
        for public_url in (
                "https://[", "https://source.invalid:not-a-port/item",
                "https://user:secret@source.invalid/item",
                "https://source.invalid/\nitem", "http://source.invalid/item"):
            with self.subTest(public_url=public_url):
                descriptor.write_text(json.dumps(base | {"public_url": public_url}))
                with self.assertRaises(HandoverError):
                    source_descriptor(descriptor)
        descriptor.write_text(json.dumps(base | {"public_url": "https://source.invalid/\ud800"}))
        with self.assertRaises(HandoverError):
            source_descriptor(descriptor)

    def test_malformed_reporter_source_url_receives_a_repair(self):
        self.prime_pitching()
        self.assertEqual(self.execute_cycle({
            "reporter-report": ["bad-source-url", "default"],
        }), 0)
        counts = json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())
        self.assertEqual(counts["reporter-report"], 2)

    def test_second_malformed_reporter_source_url_holds_for_review(self):
        self.prime_pitching()
        self.assertEqual(self.execute_cycle({"reporter-report": "bad-source-url"}), 0)
        counts = json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())
        outcome = json.loads((self.config.newsroom / "cycles/cycle-1.json").read_text())
        self.assertEqual(counts["reporter-report"], 2)
        self.assertEqual(counts["readers-editor"], 1)
        self.assertEqual(outcome["outcome"], "hold")

    def test_learning_validator_is_total_over_nested_json_values(self):
        path = self.root / "learning.json"
        malformed = (
            {"craft": [], "corrections": []},
            {"craft": {"reporter": None}, "corrections": []},
            {"craft": {}, "corrections": [None]},
            {"craft": {}, "corrections": [{"story_id": [], "notice": "notice.md"}]},
            {"craft": {}, "corrections": [{"story_id": "story", "notice": None}]},
        )
        for value in malformed:
            with self.subTest(value=value):
                path.write_text(json.dumps(value))
                with self.assertRaises(HandoverError):
                    learning(path)


if __name__ == "__main__": unittest.main()
