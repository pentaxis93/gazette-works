from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import gazette.craft as craft_module
from gazette.craft import CraftError, apply_learning, craft_text
from gazette.records import create_newsroom


class CraftTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.newsroom = self.root / "newsroom"; create_newsroom(self.newsroom)

    def tearDown(self): self.temporary.cleanup()

    def git(self, *args):
        return subprocess.run(["git", "-C", str(self.newsroom / "craft"), *args], check=True,
                              text=True, capture_output=True).stdout.strip()

    def test_founding_craft_is_seeded_once_with_explicit_identity(self):
        first = self.git("rev-parse", "HEAD")
        self.assertEqual(self.git("show", "-s", "--format=%an <%ae>"), "Gazette <gazette@weforge.build>")
        self.assertIn("# Reporter", craft_text(self.newsroom, "reporter"))
        self.assertEqual(first, self.git("rev-parse", "HEAD"))

    def test_package_charter_is_not_in_newsroom(self):
        self.assertFalse((self.newsroom / "charter.md").exists())

    def test_revision_commits_only_replaced_role_files(self):
        replacement = self.root / "reporter.md"; replacement.write_text("# Reporter\n\nNew learning.\n")
        before = self.git("rev-list", "--count", "HEAD")
        self.assertTrue(apply_learning(self.newsroom, {"reporter": replacement}))
        self.assertEqual(int(self.git("rev-list", "--count", "HEAD")), int(before) + 1)
        self.assertEqual(self.git("show", "-s", "--format=%s", "HEAD"),
                         "Revise the reporter's craft")
        self.assertEqual(self.git("diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD"),
                         "reporter.md")
        self.assertIn("New learning", craft_text(self.newsroom, "reporter"))

    def test_replay_does_not_duplicate_learning(self):
        replacement = self.root / "reporter.md"; replacement.write_text("# Reporter\n\nRevised.\n")
        apply_learning(self.newsroom, {"reporter": replacement})
        head = self.git("rev-parse", "HEAD")
        self.assertFalse(apply_learning(self.newsroom, {"reporter": replacement}))
        self.assertEqual(self.git("rev-parse", "HEAD"), head)

    def test_committed_head_ignores_uncommitted_craft(self):
        authoritative = craft_text(self.newsroom, "reporter")
        (self.newsroom / "craft" / "reporter.md").write_text("uncommitted\n")
        self.assertEqual(craft_text(self.newsroom, "reporter"), authoritative)

    def test_uncommitted_worktree_is_not_folded_into_learning(self):
        (self.newsroom / "craft" / "writer.md").write_text("uncommitted\n")
        with self.assertRaisesRegex(CraftError, "uncommitted"):
            apply_learning(self.newsroom, {})

    def test_all_proposals_are_checked_before_head_moves(self):
        replacement = self.root / "reporter.md"; replacement.write_text("replacement\n")
        head = self.git("rev-parse", "HEAD")
        with self.assertRaisesRegex(CraftError, "writer"):
            apply_learning(self.newsroom,
                           {"reporter": replacement, "writer": self.root / "missing.md"})
        self.assertEqual(self.git("rev-parse", "HEAD"), head)

    def test_existing_newsroom_keeps_learned_craft(self):
        replacement = self.root / "reporter.md"; replacement.write_text("# Learned reporter\n")
        apply_learning(self.newsroom, {"reporter": replacement})
        with self.assertRaisesRegex(Exception, "is not a Gazette newsroom"):
            create_newsroom(self.newsroom)
        self.assertIn("Learned", craft_text(self.newsroom, "reporter"))

    def test_ref_update_recovery_rematerializes_role_files_without_another_commit(self):
        replacement = self.root / "reporter.md"; replacement.write_text("# Recovered reporter\n")
        original = craft_module._atomic_materialize
        interrupted = {"value": False}

        def materialize(craft, reference):
            if not interrupted["value"]:
                interrupted["value"] = True
                raise RuntimeError("stopped after craft ref update")
            return original(craft, reference)

        with patch("gazette.craft._atomic_materialize", side_effect=materialize):
            with self.assertRaisesRegex(RuntimeError, "after craft ref"):
                apply_learning(self.newsroom, {"reporter": replacement})
        head = self.git("rev-parse", "HEAD")
        self.assertFalse(apply_learning(self.newsroom, {"reporter": replacement}))
        self.assertEqual(self.git("rev-parse", "HEAD"), head)
        self.assertEqual((self.newsroom / "craft/reporter.md").read_text(),
                         "# Recovered reporter\n")


if __name__ == "__main__": unittest.main()
