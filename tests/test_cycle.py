from __future__ import annotations

from contextlib import ExitStack
from dataclasses import replace
import json
import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import gazette.cycle as cycle_module
from gazette.craft import craft_text
from gazette.cycle import CycleError, abandon_cycle, run_editorial_cycle
from gazette.observe import _write_baseline
from gazette.publish import ReadbackMismatch
from gazette.records import RecordConflict, read_record, replace_record, write_immutable_json
from tests.support.bindings import use_bindings
from tests.support.newsroom import (baseline, configured, cycle_patches,
                                    delivered_side_effect, delivery_boundary_patches,
                                    fake_harness)


class CycleTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.config = configured(self.root)

    def tearDown(self): self.temporary.cleanup()

    def execute_cycle(self, cycle="cycle-1", plan=None):
        with fake_harness(self.root, plan), ExitStack() as stack:
            for context in cycle_patches(self.config): stack.enter_context(context)
            return run_editorial_cycle(self.config, cycle)

    def counts(self):
        return json.loads((self.config.newsroom / "work/.fake-counts.json").read_text())

    def result(self, cycle="cycle-1"):
        return json.loads((self.config.newsroom / "cycles" / f"{cycle}.json").read_text())

    def coverage(self): return json.loads((self.config.newsroom / "coverage.json").read_text())

    def test_complete_day_routes_all_five_roles_and_cleans_work(self):
        self.assertEqual(self.execute_cycle(), 0)
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertEqual(set(self.counts()), {"reporter-pitch", "editor-meeting", "reporter-report",
                                             "writer", "standards", "editor-finish", "readers-editor"})
        self.assertFalse((self.config.newsroom / "work/cycle-1").exists())
        self.assertEqual(len(self.coverage()["stories"]), 1)

    def test_editor_can_assign_alternate_pitch(self):
        self.execute_cycle(plan={"editor-meeting": "alternate"})
        article_ref = self.coverage()["stories"][0]["versions"][0]["article"]["ref"]
        article = json.loads((self.config.newsroom / article_ref).read_text())
        self.assertEqual(article["title"], "The alternate account")

    def test_meeting_send_back_is_available_once(self):
        self.execute_cycle(plan={"editor-meeting": ["send_back", "default"]})
        self.assertEqual(self.counts()["reporter-pitch"], 2)
        self.assertEqual(self.counts()["editor-meeting"], 2)
        self.assertEqual(self.result()["outcome"], "approved")

    def test_meeting_hold_still_receives_review(self):
        self.execute_cycle(plan={"editor-meeting": "hold"})
        self.assertEqual(self.result()["outcome"], "hold")
        self.assertEqual(self.counts()["readers-editor"], 1)
        self.assertEqual(self.coverage()["stories"], [])

    def test_writer_send_back_reruns_standards_on_rewritten_story(self):
        self.execute_cycle(plan={"editor-finish": ["send_writer", "default"]})
        counts = self.counts()
        self.assertEqual(counts["writer"], 2); self.assertEqual(counts["standards"], 2)
        self.assertEqual(counts["reporter-report"], 1); self.assertEqual(counts["editor-finish"], 2)

    def test_reporter_send_back_reruns_reporter_writer_and_standards(self):
        self.execute_cycle(plan={"editor-finish": ["send_reporter", "default"]})
        counts = self.counts()
        for role in ("reporter-report", "writer", "standards", "editor-finish"):
            self.assertEqual(counts[role], 2)

    def test_second_finishing_send_back_is_repaired_to_terminal_decision(self):
        self.execute_cycle(plan={"editor-finish": ["send_writer", "send_again", "default"]})
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertEqual(self.counts()["editor-finish"], 3)
        self.assertEqual(self.counts()["writer"], 2)

    def test_unknown_pitch_gets_one_mechanical_repair(self):
        self.execute_cycle(plan={"editor-meeting": ["unknown", "alternate"]})
        self.assertEqual(self.counts()["editor-meeting"], 2)
        article_ref = self.coverage()["stories"][0]["versions"][0]["article"]["ref"]
        self.assertEqual(json.loads((self.config.newsroom / article_ref).read_text())["title"],
                         "The alternate account")

    def test_second_unusable_hand_over_holds_and_reviews(self):
        self.execute_cycle(plan={"editor-meeting": ["unknown", "unknown"]})
        self.assertEqual(self.result()["outcome"], "hold")
        self.assertEqual(self.counts()["editor-meeting"], 2)
        self.assertEqual(self.counts()["readers-editor"], 1)

    def test_article_render_failures_are_repaired_before_acceptance(self):
        for mode in ("bad-paragraph", "bad-list", "bad-comparison",
                     "bad-citation", "bad-figure"):
            with self.subTest(mode=mode):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    config = configured(root)
                    with fake_harness(root, {"writer": [mode, "default"]}), ExitStack() as stack:
                        for context in cycle_patches(config):
                            stack.enter_context(context)
                        self.assertEqual(run_editorial_cycle(config, "cycle-render"), 0)
                    counts = json.loads((config.newsroom / "work/.fake-counts.json").read_text())
                    self.assertEqual(counts["writer"], 2)
                finally:
                    temporary.cleanup()

    def test_second_unrenderable_article_holds_without_accepting_it(self):
        self.execute_cycle(plan={"writer": ["bad-paragraph", "bad-paragraph"]})
        self.assertEqual(self.result()["outcome"], "hold")
        self.assertEqual(self.counts()["writer"], 2)
        self.assertEqual(self.counts()["readers-editor"], 1)

    def test_second_unrenderable_finish_holds_and_reviews(self):
        self.execute_cycle(plan={"editor-finish": ["bad-figure", "bad-figure"]})
        self.assertEqual(self.result()["outcome"], "hold")
        self.assertEqual(self.counts()["editor-finish"], 2)
        self.assertEqual(self.counts()["readers-editor"], 1)

    def test_unhashable_and_nested_handovers_receive_one_repair(self):
        cases = (
            ("editor-meeting", "decision-array"),
            ("writer", "type-array"),
            ("writer", "null-list"),
            ("editor-finish", "decision-array"),
            ("readers-editor", "malformed-learning"),
        )
        for task, malformed in cases:
            with self.subTest(task=task):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    config = configured(root)
                    with fake_harness(root, {task: [malformed, "default"]}), ExitStack() as stack:
                        for context in cycle_patches(config):
                            stack.enter_context(context)
                        self.assertEqual(run_editorial_cycle(config, "cycle-shape"), 0)
                    counts = json.loads((config.newsroom / "work/.fake-counts.json").read_text())
                    self.assertEqual(counts[task], 2)
                finally:
                    temporary.cleanup()

    def test_second_editor_rounds_receive_their_prior_challenges(self):
        self.execute_cycle(plan={
            "editor-meeting": ["send_back", "require-prior"],
            "editor-finish": ["send_writer", "require-prior"],
        })
        self.assertEqual(self.result()["outcome"], "approved")

    def test_editorial_direction_reaches_every_role_on_first_and_return_rounds(self):
        self.execute_cycle(plan={
            "editor-meeting": ["send_back", "require-context"],
            "reporter-report": "require-direction",
            "writer": "require-direction",
            "editor-finish": ["require-context-send_reporter", "require-context"],
            "readers-editor": "require-review-inputs",
        })
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertEqual(self.counts()["reporter-report"], 2)
        self.assertEqual(self.counts()["writer"], 2)

    def test_writer_relaunched_after_coordinator_loss_keeps_its_direction(self):
        original = cycle_module.agents.launch
        lost = {"value": False}
        def launch(resolution, newsroom, directory, prompt, **kwargs):
            if "/tasks/writer-1/" in str(directory) + "/" and not lost["value"]:
                lost["value"] = True
                raise RuntimeError("lost coordinator")
            return original(resolution, newsroom, directory, prompt, **kwargs)
        with patch("gazette.cycle.agents.launch", side_effect=launch):
            with self.assertRaisesRegex(RuntimeError, "lost coordinator"):
                self.execute_cycle(plan={"writer": "require-direction"})
        self.assertEqual(self.execute_cycle(plan={"writer": "require-direction"}), 0)
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertEqual(self.counts()["writer"], 1)

    def test_only_delivered_stories_reach_the_next_meeting_as_coverage(self):
        self.execute_cycle("cycle-1", plan={"editor-meeting": "coverage-0", "editor-finish": "spike"})
        self.assertEqual(self.result("cycle-1")["outcome"], "spike")
        self.execute_cycle("cycle-2", plan={"editor-meeting": "coverage-0"})
        self.assertEqual(self.result("cycle-2")["outcome"], "approved")
        self.execute_cycle("cycle-3", plan={"editor-meeting": "coverage-1", "editor-finish": "spike"})
        self.assertEqual(self.result("cycle-3")["outcome"], "spike")
        self.assertEqual([story["story_id"] for story in self.coverage()["stories"]], ["cycle-2"])

    def test_writer_note_is_given_to_finishing_editor(self):
        self.execute_cycle(plan={
            "writer": "note",
            "editor-finish": "require-writer-note",
        })
        self.assertEqual(self.result()["outcome"], "approved")

    def test_finishing_editor_revises_declared_mixed_article_without_loss(self):
        self.execute_cycle(plan={
            "reporter-report": "png",
            "writer": "mixed",
            "editor-finish": "edit-title",
        })
        article_ref = self.coverage()["stories"][0]["versions"][0]["article"]["ref"]
        value = json.loads((self.config.newsroom / article_ref).read_text())
        self.assertEqual(value["title"], "A carefully edited account")
        self.assertEqual(
            [element["type"] for element in value["body"]],
            ["paragraph", "list", "comparison", "figure"],
        )
        self.assertIn("citations", value["body"][0])

    def test_finishing_no_change_approval_preserves_declared_mixed_article(self):
        self.execute_cycle(plan={
            "reporter-report": "png",
            "writer": "mixed",
        })
        article_ref = self.coverage()["stories"][0]["versions"][0]["article"]["ref"]
        value = json.loads((self.config.newsroom / article_ref).read_text())
        self.assertEqual(value["title"], "The code moves house. Its memory stays behind.")
        self.assertEqual(
            [element["type"] for element in value["body"]],
            ["paragraph", "list", "comparison", "figure"],
        )

    def test_returning_writer_revises_the_validated_finishing_article(self):
        for target in ("writer", "reporter"):
            with self.subTest(target=target):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    config = configured(root)
                    plan = {
                        "reporter-report": "png",
                        "writer": ["mixed", "revise-current"],
                        "editor-finish": [f"edit-title-send-{target}", "default"],
                    }
                    with fake_harness(root, plan), ExitStack() as stack:
                        for context in cycle_patches(config):
                            stack.enter_context(context)
                        self.assertEqual(run_editorial_cycle(config, f"return-{target}"), 0)
                    result = json.loads(
                        (config.newsroom / f"cycles/return-{target}.json").read_text()
                    )
                    self.assertEqual(result["outcome"], "approved", result)
                    coverage = json.loads((config.newsroom / "coverage.json").read_text())
                    article_ref = coverage["stories"][0]["versions"][0]["article"]["ref"]
                    value = json.loads((config.newsroom / article_ref).read_text())
                    self.assertEqual(value["title"], "A carefully edited account")
                    self.assertEqual(
                        value["standfirst"],
                        "The returning writer made the requested narrow revision.",
                    )
                    self.assertEqual(
                        [element["type"] for element in value["body"]],
                        ["paragraph", "list", "comparison", "figure"],
                    )
                    self.assertIn("citations", value["body"][0])
                finally:
                    temporary.cleanup()

    def test_unresolvable_citation_is_repaired_before_standards(self):
        self.execute_cycle(plan={"writer": ["bad-citation", "default"]})
        self.assertEqual(self.counts()["writer"], 2)
        self.assertEqual(self.counts()["standards"], 1)

    def test_reader_editor_failure_keeps_outcome_and_craft_unchanged(self):
        head = subprocess.run(["git", "-C", str(self.config.newsroom / "craft"), "rev-parse", "HEAD"],
                              text=True, capture_output=True, check=True).stdout.strip()
        self.execute_cycle(plan={"readers-editor": "missing"})
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertFalse(self.result()["reviewed"])
        after = subprocess.run(["git", "-C", str(self.config.newsroom / "craft"), "rev-parse", "HEAD"],
                               text=True, capture_output=True, check=True).stdout.strip()
        self.assertEqual(head, after); self.assertEqual(self.counts()["readers-editor"], 2)

    def test_reader_editor_revision_is_ordinary_craft_history(self):
        self.execute_cycle(plan={"readers-editor": "revise"})
        self.assertIn("learned fixture lesson", craft_text(self.config.newsroom, "reporter").lower())
        message = subprocess.run(["git", "-C", str(self.config.newsroom / "craft"),
                                  "show", "-s", "--format=%s", "HEAD"], text=True,
                                 capture_output=True, check=True).stdout.strip()
        self.assertEqual(message, "Revise the reporter's craft")
        changed = subprocess.run(["git", "-C", str(self.config.newsroom / "craft"),
                                  "diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"],
                                 text=True, capture_output=True, check=True).stdout.splitlines()
        self.assertEqual(changed, ["reporter.md"])
        self.assertFalse((self.config.newsroom / "work/cycle-1").exists())

    def test_reader_editor_receives_current_outcome(self):
        self.execute_cycle(plan={"readers-editor": "require-review-inputs"})
        self.assertEqual(self.result()["outcome"], "approved")
        self.assertTrue(self.result()["reviewed"])

    def test_spike_is_reviewed_and_cleaned(self):
        self.execute_cycle(plan={"editor-finish": "spike"})
        self.assertEqual(self.result()["outcome"], "spike")
        self.assertEqual(self.counts()["readers-editor"], 1)
        self.assertFalse((self.config.newsroom / "work/cycle-1").exists())

    def test_correction_is_editor_only_and_precedes_next_observation(self):
        self.execute_cycle(plan={"readers-editor": "correct"})
        pending = next((self.config.newsroom / "corrections").glob("*.json"))
        original = self.coverage()["stories"][0]
        with fake_harness(self.root, {}), ExitStack() as stack:
            reference = self.config.newsroom / baseline(self.config)
            def observed(*_args):
                resolved = self.config.newsroom / "corrections/resolved" / pending.name
                self.assertTrue(resolved.exists(), "correction must finish before observation")
                return reference.relative_to(self.config.newsroom).as_posix(), {}
            stack.enter_context(patch("gazette.cycle.capture_baseline", side_effect=observed))
            stack.enter_context(patch("gazette.cycle.change_context", return_value={"mode": "comparison"}))
            stack.enter_context(patch("gazette.cycle.publish_selected",
                                      side_effect=delivered_side_effect(self.config)))
            run_editorial_cycle(self.config, "cycle-2")
        corrected = next(item for item in self.coverage()["stories"] if item["story_id"] == original["story_id"])
        self.assertEqual([version["kind"] for version in corrected["versions"]], ["article", "correction"])
        self.assertEqual(self.counts()["editor-correction"], 1)
        self.assertEqual(self.counts()["reporter-report"], 2)  # one normal report in each cycle only

    def test_correction_render_exhaustion_holds_review_and_leaves_notice_pending(self):
        self.execute_cycle(plan={"readers-editor": "correct"})
        pending = next((self.config.newsroom / "corrections").glob("*.json"))
        with fake_harness(self.root, {
                "editor-correction": ["bad-paragraph", "bad-paragraph"]}), ExitStack() as stack:
            for context in cycle_patches(self.config):
                stack.enter_context(context)
            self.assertEqual(run_editorial_cycle(self.config, "cycle-correction-hold"), 0)
        self.assertEqual(self.result("cycle-correction-hold")["outcome"], "hold")
        self.assertTrue(pending.exists())
        self.assertFalse((self.config.newsroom / "corrections/resolved" / pending.name).exists())
        self.assertFalse((self.config.newsroom / "work/cycle-correction-hold").exists())

        with fake_harness(self.root), ExitStack() as stack:
            reference = self.config.newsroom / baseline(self.config)

            def observed(*_args):
                resolved = self.config.newsroom / "corrections/resolved" / pending.name
                self.assertTrue(resolved.exists())
                return reference.relative_to(self.config.newsroom).as_posix(), {}

            stack.enter_context(patch("gazette.cycle.capture_baseline", side_effect=observed))
            stack.enter_context(patch("gazette.cycle.change_context", return_value={"mode": "comparison"}))
            stack.enter_context(patch(
                "gazette.cycle.publish_selected",
                side_effect=delivered_side_effect(self.config),
            ))
            self.assertEqual(run_editorial_cycle(self.config, "cycle-correction-retry"), 0)
        self.assertTrue((self.config.newsroom / "corrections/resolved" / pending.name).exists())

    def test_observation_checkpoints_survive_each_coordinator_loss_boundary(self):
        for boundary in ("baseline", "change", "transition"):
            with self.subTest(boundary=boundary):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    config = configured(root)
                    captures = {"count": 0}
                    comparisons = {"count": 0}
                    failed = {"value": False}

                    def capture(_config, newsroom):
                        captures["count"] += 1
                        reference, _manifest = _write_baseline(newsroom, {
                            "schema_version": 1,
                            "usable": True,
                            "collection_started_at": "2026-09-23T00:00:00+00:00",
                            "collection_ended_at": "2026-09-23T00:00:01+00:00",
                            "responses": [],
                            "repositories": {},
                            "coverage_gaps": [],
                            "capture": captures["count"],
                        })
                        return reference, {}

                    def compare(_newsroom, _reference):
                        comparisons["count"] += 1
                        return {"comparison": "stable"}

                    original_atomic = cycle_module._atomic_json
                    original_save = cycle_module._save

                    def atomic(path, value):
                        if (not failed["value"] and boundary == "baseline"
                                and value.get("phase") == "baseline"):
                            failed["value"] = True
                            raise RuntimeError("lost after baseline capture")
                        if (not failed["value"] and boundary == "change"
                                and value.get("phase") == "complete"):
                            failed["value"] = True
                            raise RuntimeError("lost after change artifact")
                        return original_atomic(path, value)

                    def save(newsroom, record, **values):
                        if (not failed["value"] and boundary == "transition"
                                and values.get("stage") == "pitching"):
                            failed["value"] = True
                            raise RuntimeError("lost after observation pointer")
                        return original_save(newsroom, record, **values)

                    with fake_harness(root), patch(
                            "gazette.cycle.capture_baseline", side_effect=capture), patch(
                            "gazette.cycle.change_context", side_effect=compare), patch(
                            "gazette.cycle.publish_selected",
                            side_effect=delivered_side_effect(config)), patch(
                            "gazette.cycle._atomic_json", side_effect=atomic), patch(
                            "gazette.cycle._save", side_effect=save):
                        with self.assertRaisesRegex(RuntimeError, "lost after"):
                            run_editorial_cycle(config, f"observation-{boundary}")
                        self.assertEqual(
                            run_editorial_cycle(config, f"observation-{boundary}"), 0
                        )
                    self.assertEqual(captures["count"], 1)
                    self.assertLessEqual(comparisons["count"], 2)
                finally:
                    temporary.cleanup()

    def test_completed_cycle_id_is_idempotent(self):
        self.execute_cycle(); counts = self.counts().copy()
        with fake_harness(self.root, {}):
            self.assertEqual(run_editorial_cycle(self.config, "cycle-1"), 0)
        self.assertEqual(self.counts(), counts)

    def test_completed_record_recovers_cleanup_crash(self):
        original = cycle_module.shutil.rmtree
        failed = {"value": False}

        def remove(path, *args, **kwargs):
            if (not failed["value"]
                    and Path(path) == self.config.newsroom / "work/cycle-cleanup"):
                failed["value"] = True
                raise RuntimeError("cleanup interrupted")
            return original(path, *args, **kwargs)

        with fake_harness(self.root), ExitStack() as stack:
            for context in cycle_patches(self.config):
                stack.enter_context(context)
            with patch("gazette.cycle.shutil.rmtree", side_effect=remove):
                with self.assertRaisesRegex(RuntimeError, "cleanup interrupted"):
                    run_editorial_cycle(self.config, "cycle-cleanup")
                self.assertTrue((self.config.newsroom / "cycles/cycle-cleanup.json").is_file())
                critiques = list((self.config.newsroom / "work/cycle-cleanup").glob(
                    "tasks/readers-editor/attempt-*/output/critique.md"
                ))
                self.assertEqual(len(critiques), 1)
                self.assertTrue(critiques[0].read_text().strip())
                self.assertEqual(run_editorial_cycle(self.config, "cycle-cleanup"), 0)
        self.assertFalse((self.config.newsroom / "work/cycle-cleanup").exists())
        self.assertIsNone(read_record(self.config.newsroom)["active_cycle"])

    def test_cleanup_failure_retains_active_cycle_until_retry_removes_work(self):
        original = cycle_module.shutil.rmtree
        skipped = {"value": False}

        def remove(path, *args, **kwargs):
            if (not skipped["value"]
                    and Path(path) == self.config.newsroom / "work/cycle-retained"):
                skipped["value"] = True
                return None
            return original(path, *args, **kwargs)

        with fake_harness(self.root), ExitStack() as stack:
            for context in cycle_patches(self.config):
                stack.enter_context(context)
            with patch("gazette.cycle.shutil.rmtree", side_effect=remove):
                with self.assertRaisesRegex(CycleError, "working folder could not be removed"):
                    run_editorial_cycle(self.config, "cycle-retained")
                self.assertTrue((self.config.newsroom / "work/cycle-retained").is_dir())
                self.assertEqual(
                    read_record(self.config.newsroom)["active_cycle"], "cycle-retained"
                )
                self.assertEqual(run_editorial_cycle(self.config, "cycle-retained"), 0)
        self.assertFalse((self.config.newsroom / "work/cycle-retained").exists())
        self.assertIsNone(read_record(self.config.newsroom)["active_cycle"])

    def test_unreadable_bindings_fail_before_claiming_id(self):
        before = read_record(self.config.newsroom)
        with use_bindings(self.root / "missing.toml"), self.assertRaisesRegex(
                CycleError, "agent bindings .* cannot be read"):
            run_editorial_cycle(self.config, "unbound")
        self.assertEqual(read_record(self.config.newsroom), before)
        self.assertFalse((self.config.newsroom / "cycles/unbound.json").exists())
        self.assertFalse((self.config.newsroom / "work/unbound").exists())

    def test_blocked_delivery_cannot_be_abandoned_and_resumes_without_activation(self):
        reference = baseline(self.config)
        remote_patch, readback_patch, state = delivery_boundary_patches(
            self.config, [ReadbackMismatch("wrong bytes"), None]
        )
        with fake_harness(self.root), patch(
                "gazette.cycle.capture_baseline", return_value=(reference, {})), patch(
                "gazette.cycle.change_context", return_value={"mode": "initial"}), remote_patch, readback_patch:
            self.assertEqual(run_editorial_cycle(self.config, "cycle-blocked"), 1)
            self.assertEqual(read_record(self.config.newsroom)["publication"]["status"], "blocked")
            self.assertTrue((self.config.newsroom / "work/cycle-blocked").is_dir())
            with self.assertRaisesRegex(CycleError, "publication prevents abandonment"):
                abandon_cycle(self.config, "cycle-blocked", "Stop this cycle.")
            self.assertEqual(run_editorial_cycle(self.config, "cycle-blocked"), 0)
        self.assertEqual(state["activations"], 1)
        self.assertEqual(len(self.coverage()["stories"][0]["versions"]), 1)

    def test_delivered_receipt_crash_resumes_coverage_once(self):
        reference = baseline(self.config)
        remote_patch, readback_patch, state = delivery_boundary_patches(self.config)
        with fake_harness(self.root), patch(
                "gazette.cycle.capture_baseline", return_value=(reference, {})), patch(
                "gazette.cycle.change_context", return_value={"mode": "initial"}), remote_patch, readback_patch:
            with patch("gazette.cycle._record_delivery", side_effect=RuntimeError("lost coordinator")):
                with self.assertRaisesRegex(RuntimeError, "lost coordinator"):
                    run_editorial_cycle(self.config, "cycle-receipt")
            self.assertEqual(read_record(self.config.newsroom)["publication"]["status"], "delivered")
            with self.assertRaisesRegex(CycleError, "publication prevents abandonment"):
                abandon_cycle(self.config, "cycle-receipt", "Stop this cycle.")
            self.assertEqual(run_editorial_cycle(self.config, "cycle-receipt"), 0)
        self.assertEqual(state["activations"], 1)
        self.assertEqual(len(self.coverage()["stories"][0]["versions"]), 1)

    def test_reporter_png_survives_candidate_release_readback_and_coverage(self):
        reference = baseline(self.config)
        remote_patch, readback_patch, state = delivery_boundary_patches(self.config)
        with fake_harness(self.root, {
                "reporter-report": "png", "writer": "figure"}), patch(
                "gazette.cycle.capture_baseline", return_value=(reference, {})), patch(
                "gazette.cycle.change_context", return_value={"mode": "initial"}), remote_patch, readback_patch:
            self.assertEqual(run_editorial_cycle(self.config, "cycle-figure"), 0)
        asset = next((self.config.newsroom / "evidence/assets").glob("*.png"))
        relative = asset.relative_to(self.config.newsroom).as_posix()
        candidates = list((self.config.newsroom / "publications/candidates").glob("*/page"))
        self.assertTrue(any((candidate / relative).is_file() for candidate in candidates))
        releases = list((self.config.newsroom / "publications").glob("action-*/release"))
        self.assertTrue(any((release / relative).is_file() for release in releases))
        self.assertTrue(any(relative in files for files in state["readback_files"]))
        article_ref = self.coverage()["stories"][0]["versions"][0]["article"]["ref"]
        article = json.loads((self.config.newsroom / article_ref).read_text())
        self.assertEqual(article["body"][-1]["asset"], relative)

    def test_abandonment_records_the_reason_without_a_review(self):
        record = read_record(self.config.newsroom)
        replace_record(self.config.newsroom, record | {"active_cycle": "cycle-x", "stage": "review",
                       "progress": {}, "outcome": None}, record["revision"])
        work = self.config.newsroom / "work/cycle-x"
        work.mkdir(parents=True); (work / "observation.json").write_text("{}")
        with fake_harness(self.root, {}):
            self.assertEqual(abandon_cycle(self.config, "cycle-x", "Stop this cycle.\n"), 0)
        result = self.result("cycle-x")
        self.assertEqual(result["outcome"], "abandoned")
        self.assertEqual(result["reason"], "Stop this cycle.")
        self.assertFalse(result["reviewed"])
        self.assertFalse((self.config.newsroom / "work/.fake-counts.json").exists())
        self.assertFalse(work.exists())
        self.assertIsNone(read_record(self.config.newsroom)["active_cycle"])

    def test_abandon_refuses_unfounded_paths_without_changing_them(self):
        for existing in (False, True):
            with self.subTest(existing=existing):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    target = root / "unfounded"
                    if existing:
                        target.mkdir()
                    config = replace(self.config, rad_home=root, newsroom=target)
                    with self.assertRaises(RecordConflict):
                        abandon_cycle(config, "cycle-x", "Nothing to abandon.")
                    self.assertEqual(target.exists(), existing)
                    if existing:
                        self.assertEqual(list(target.iterdir()), [])

                    with fake_harness(root), patch("gazette.cycle.verify_seed"), patch(
                            "gazette.cycle.capture_baseline",
                            side_effect=lambda *_args: (baseline(config), {})), patch(
                            "gazette.cycle.change_context", return_value={"mode": "initial"}), patch(
                            "gazette.cycle.publish_selected",
                            side_effect=delivered_side_effect(config)):
                        self.assertEqual(run_editorial_cycle(config, "first-cycle"), 0)
                    self.assertEqual(
                        json.loads((target / "cycles/first-cycle.json").read_text())["outcome"],
                        "approved",
                    )
                finally:
                    temporary.cleanup()

    def test_abandonment_is_refused_after_reader_review_starts(self):
        states = (
            ({"task": None, "invocation": None, "progress": {}}, True),
            ({"task": "readers-editor", "invocation": {
                "task": "readers-editor", "role": "readers-editor",
                "dir": "work/cycle-x/tasks/readers-editor/attempt-1",
                "serial": 1, "repair_count": 0, "repair_problem": None,
            }, "progress": {}}, False),
            ({"task": "readers-editor", "invocation": None,
             "progress": {"accepted_tasks": {"readers-editor":
                 "work/cycle-x/tasks/readers-editor/attempt-1/output"}}}, False),
            ({"task": "readers-editor", "invocation": None,
             "progress": {"accepted_tasks": {"readers-editor":
                 "work/cycle-x/tasks/readers-editor/attempt-1/output"},
                 "craft_updated": True}}, False),
        )
        for index, (state, outcome_saved) in enumerate(states):
            with self.subTest(state=index):
                temporary = tempfile.TemporaryDirectory()
                try:
                    root = Path(temporary.name)
                    config = configured(root)
                    record = read_record(config.newsroom)
                    replace_record(config.newsroom, record | {
                        "active_cycle": "cycle-x", "stage": "review", "outcome": "spike",
                        **state,
                    }, record["revision"])
                    if outcome_saved:
                        outcome = config.newsroom / "work/cycle-x/review-outcome.json"
                        outcome.parent.mkdir(parents=True)
                        outcome.write_text('{"cycle":"cycle-x","outcome":"spike"}\n')
                    with patch("gazette.cycle.agents.invocation_liveness", return_value=None):
                        with self.assertRaisesRegex(CycleError, "reader review"):
                            abandon_cycle(config, "cycle-x", "Change the outcome.")
                    self.assertEqual(read_record(config.newsroom)["outcome"], "spike")
                finally:
                    temporary.cleanup()


if __name__ == "__main__": unittest.main()
