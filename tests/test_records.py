from __future__ import annotations

import json
import subprocess
import tempfile
import threading
from pathlib import Path
import unittest
from unittest.mock import patch

import gazette.craft as craft_module
from gazette.craft import ROLES
from gazette.records import (LockBusy, RecordConflict, create_newsroom, read_record, replace_record,
                             newsroom_lock, validate_cycle_id, write_immutable_artifact)


class RecordTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.newsroom = Path(self.temporary.name) / "newsroom"

    def tearDown(self): self.temporary.cleanup()

    def test_new_layout_has_only_persistent_newsroom_stores(self):
        create_newsroom(self.newsroom)
        for name in ("craft", "beats", "sources", "baselines", "evidence", "publications",
                     "corrections", "cycles", "work"):
            self.assertTrue((self.newsroom / name).is_dir())
        self.assertFalse((self.newsroom / "charter.md").exists())

    def test_existing_nonempty_directory_is_refused(self):
        self.newsroom.mkdir(); (self.newsroom / "record.json").write_text('{"unexpected":true}')
        with self.assertRaisesRegex(RecordConflict, "is not a Gazette newsroom"):
            create_newsroom(self.newsroom)

    def test_reader_refuses_unknown_record_fields(self):
        create_newsroom(self.newsroom)
        value = read_record(self.newsroom); value["unexpected"] = True
        (self.newsroom / "record.json").write_text(json.dumps(value))
        with self.assertRaisesRegex(RecordConflict, "is not a Gazette newsroom"):
            read_record(self.newsroom)

    def test_atomic_revision_conflict(self):
        create_newsroom(self.newsroom); record = read_record(self.newsroom)
        replace_record(self.newsroom, record | {"stage": "observing"}, 0)
        with self.assertRaisesRegex(RecordConflict, "revision conflict"):
            replace_record(self.newsroom, record, 0)

    def test_immutable_writer_accepts_identical_replay(self):
        create_newsroom(self.newsroom)
        self.assertEqual(write_immutable_artifact(self.newsroom, "evidence/x", b"x"), "evidence/x")
        self.assertEqual(write_immutable_artifact(self.newsroom, "evidence/x", b"x"), "evidence/x")

    def test_immutable_writer_rejects_collision(self):
        create_newsroom(self.newsroom); write_immutable_artifact(self.newsroom, "evidence/x", b"x")
        with self.assertRaisesRegex(RecordConflict, "collision"):
            write_immutable_artifact(self.newsroom, "evidence/x", b"y")

    def test_immutable_writer_rejects_escape(self):
        create_newsroom(self.newsroom)
        with self.assertRaisesRegex(RecordConflict, "relative"):
            write_immutable_artifact(self.newsroom, "../outside", b"x")

    def test_cycle_identifier_is_path_safe(self):
        self.assertEqual(validate_cycle_id("20260923-1"), "20260923-1")
        for value in ("../x", "x/y", "", None):
            with self.subTest(value=value), self.assertRaises(RecordConflict): validate_cycle_id(value)

    def test_valid_newsroom_lock_refuses_a_concurrent_command(self):
        create_newsroom(self.newsroom)
        with newsroom_lock(self.newsroom):
            with self.assertRaises(LockBusy):
                with newsroom_lock(self.newsroom):
                    self.fail("concurrent command acquired the newsroom lock")

    def test_interrupted_initialization_retries_from_an_atomic_staging_directory(self):
        for boundary in ("git-init", *ROLES, "founding-commit"):
            with self.subTest(boundary=boundary):
                target = Path(self.temporary.name) / f"newsroom-{boundary}"
                failed = {"value": False}
                original_git = craft_module._git
                original_write = Path.write_bytes

                def git(craft, *arguments, **kwargs):
                    result = original_git(craft, *arguments, **kwargs)
                    matches = (
                        boundary == "git-init" and arguments[:1] == ("init",)
                    ) or (
                        boundary == "founding-commit" and "commit" in arguments
                    )
                    if matches and not failed["value"]:
                        failed["value"] = True
                        raise RuntimeError(f"interrupted at {boundary}")
                    return result

                def write_bytes(path, payload):
                    result = original_write(path, payload)
                    if (boundary in ROLES and path.name == f"{boundary}.md"
                            and not failed["value"]):
                        failed["value"] = True
                        raise RuntimeError(f"interrupted at {boundary}")
                    return result

                with patch("gazette.craft._git", side_effect=git), patch.object(
                        Path, "write_bytes", autospec=True, side_effect=write_bytes):
                    with self.assertRaisesRegex(RuntimeError, "interrupted at"):
                        create_newsroom(target)
                create_newsroom(target)
                self.assertIsNone(read_record(target)["active_cycle"])
                commits = subprocess.run(
                    ["git", "-C", str(target / "craft"), "rev-list", "--count", "HEAD"],
                    check=True,
                    text=True,
                    capture_output=True,
                ).stdout.strip()
                self.assertEqual(commits, "1")
                self.assertEqual(
                    {path.name for path in (target / "craft").glob("*.md")},
                    {f"{role}.md" for role in ROLES},
                )

    def test_concurrent_founders_never_share_initialization_storage(self):
        initialized = threading.Event()
        resume = threading.Event()
        results = []
        original_git = craft_module._git

        def git(craft, *arguments, **kwargs):
            result = original_git(craft, *arguments, **kwargs)
            if (threading.current_thread().name == "founder-a"
                    and arguments[:1] == ("init",)):
                initialized.set()
                self.assertTrue(resume.wait(5))
            return result

        def found():
            try:
                create_newsroom(self.newsroom)
                results.append("created")
            except Exception as exc:
                results.append(exc)

        with patch("gazette.craft._git", side_effect=git):
            first = threading.Thread(target=found, name="founder-a")
            first.start()
            self.assertTrue(initialized.wait(5))
            second = threading.Thread(target=found, name="founder-b")
            second.start(); second.join(5)
            resume.set(); first.join(5)
        self.assertFalse(first.is_alive() or second.is_alive())
        self.assertEqual(results.count("created"), 1)
        self.assertTrue(any(isinstance(result, LockBusy) for result in results))
        self.assertIsNone(read_record(self.newsroom)["active_cycle"])
        self.assertEqual(self.git_count(self.newsroom / "craft"), "1")

    def test_layout_requires_a_valid_craft_head_with_every_role(self):
        create_newsroom(self.newsroom)
        craft = self.newsroom / "craft"
        subprocess.run(["git", "-C", str(craft), "rm", "reporter.md"],
                       check=True, capture_output=True)
        subprocess.run(["git", "-C", str(craft), "-c", "user.name=Gazette", "-c",
                        "user.email=gazette@weforge.build", "commit", "-m", "Remove role"],
                       check=True, capture_output=True)
        with self.assertRaisesRegex(RecordConflict, "not a Gazette newsroom"):
            read_record(self.newsroom)

    @staticmethod
    def git_count(craft: Path) -> str:
        return subprocess.run(
            ["git", "-C", str(craft), "rev-list", "--count", "HEAD"],
            check=True, text=True, capture_output=True,
        ).stdout.strip()


if __name__ == "__main__": unittest.main()
