"""Editorial contract 5: the writer renders its candidate article and reads that page."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

from gazette.editorial import EditorialValidationError
from tests.support.editorial import BASELINE, SOURCE, STORY, ContractFourNewsroom, source
from tests.test_agent_boundary import AgentNewsroom, _fingerprint

SECOND = f"stories/{STORY}/sources/second-capture.json"
OTHER_URL = "https://other.example.invalid"


def _files(root: Path) -> dict[str, bytes]:
    return {path.relative_to(root).as_posix(): path.read_bytes() for path in root.rglob("*") if path.is_file()}


class ReaderPassContracts(ContractFourNewsroom, unittest.TestCase):
    """Direct application of writing returns, without agents."""

    def test_article_variants_require_a_reader_pass(self):
        self.to_writing(gaps=[self.gap(essential=False, status="open")])
        for kind in ("article", "narrowed_article"):
            with self.subTest(kind=kind):
                outcome = self.writing(kind)
                del outcome["reader_pass"]
                before = self.record()
                with self.assertRaisesRegex(EditorialValidationError, "missing required field.*reader_pass"):
                    self.apply("write", outcome)
                self.assertEqual(self.record(), before)

    def test_request_and_unresolved_returns_need_no_render(self):
        self.to_writing(gaps=[self.gap()])
        request = self.writing("investigation_request")
        with self.assertRaisesRegex(EditorialValidationError, "undefined field.*reader_pass"):
            self.apply("write", request | {"reader_pass": self.reader_pass(self.writing())})
        self.assertEqual(self.apply("write", request)["stage"], "investigating")
        self.assertIsNone(self.dossier()["writing_result"]["reader_pass"])
        self.apply("investigate", self.investigation(gaps=[self.gap()], request_response=self.response(
            status="unavailable", gap_ids=["gap-1"])))
        self.assertEqual(self.apply("write", self.writing("unresolved"))["stage"], "disposing")
        self.assertIsNone(self.dossier()["writing_result"]["reader_pass"])

    def test_accepted_pass_is_retained_against_the_exact_article_and_page(self):
        self.to_writing()
        outcome = self.writing()
        record = self.apply("write", outcome)
        saved = self.dossier()["writing_result"]["reader_pass"]
        self.assertTrue(saved["ref"].startswith(f"stories/{STORY}/reader-passes/"))
        document = json.loads((self.newsroom / saved["ref"]).read_text())
        self.assertEqual(document["article"]["ref"], record["article_ref"])
        self.assertEqual(document["render"], outcome["reader_pass"]["render"])
        self.assertEqual(document["public_paths"], outcome["reader_pass"]["public_paths"])
        self.assertEqual(set(document["render"]["files"]),
                         {f"stories/{STORY}/index.html", *(n for n in document["render"]["files"] if n.startswith("site-"))})

    def test_a_pass_for_another_page_is_refused(self):
        self.to_writing()
        outcome = self.writing()
        # The writer revised the article after rendering and reading it.
        outcome["article"]["paragraphs"][0]["text"] = "A revised sentence the writer never read on the page."
        with self.assertRaisesRegex(EditorialValidationError, "does not match a render of the returned article"):
            self.apply("write", outcome)
        outcome = self.writing()
        outcome["reader_pass"]["render"]["files"] = {}
        with self.assertRaisesRegex(EditorialValidationError, "does not match a render"):
            self.apply("write", outcome)

    def test_each_public_path_entry_names_a_path_or_states_there_is_none(self):
        self.to_writing()
        for entries, message in (
                ([{"claim": "c", "claim_ids": ["claim-1"], "location": "l", "public_path": "p",
                   "no_public_path": "n"}], "exactly one"),
                ([{"claim": "c", "claim_ids": ["claim-1"], "location": "l"}], "exactly one"),
                ([{"claim": "c", "location": "l", "public_path": "p"}], "claim_ids"),
                ([{"claim": "c", "claim_ids": ["claim-9"], "location": "l", "public_path": "p"}], "unknown ID"),
                ([{"claim": "A limitation.", "claim_ids": [], "location": "Uncertainty.", "no_public_path": "n"}],
                 "no entry for material observation claim.*claim-1"),
                ([], "no entry for material observation claim.*claim-1")):
            with self.subTest(entries=entries):
                outcome = self.writing()
                outcome["reader_pass"]["public_paths"] = entries
                with self.assertRaisesRegex(EditorialValidationError, message):
                    self.apply("write", outcome)

    def test_only_material_observation_claims_must_be_named(self):
        self.to_writing(findings=[self.finding(), self.finding("finding-2", kind="interpretation")])
        claims = [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True},
                  {"id": "claim-2", "finding_ids": ["finding-2"], "material": True},
                  {"id": "claim-3", "finding_ids": ["finding-1"], "material": False}]
        outcome = self.writing(article=self.article(claims=claims))
        self.assertEqual([entry["claim_ids"] for entry in outcome["reader_pass"]["public_paths"]], [["claim-1"]])
        self.assertEqual(self.apply("write", outcome)["stage"], "challenging")

    # The case this comes from, and the three routes out of it ---------------

    def c1_article(self, **changes) -> dict:
        """One paragraph carrying three claims behind a single marker that establishes none of them."""
        return self.article(**{"paragraphs": [{
            "text": "Gazette's Git retrieval failed, its activity collection was incomplete and signatures "
                    "were unverified.", "citation_refs": [SOURCE]}]} | changes)

    def test_rewriting_the_claim_to_what_its_citation_supports(self):
        self.to_writing()
        outcome = self.writing(article=self.article(paragraphs=[{
            "text": "The published note records the observation interval Gazette used.", "citation_refs": [SOURCE]}]))
        outcome["reader_pass"]["public_paths"] = [{
            "claim": "The published note records the observation interval.", "claim_ids": ["claim-1"],
            "location": "First paragraph, [1].",
            "public_path": "[1] https://example.invalid/source-note records the interval."}]
        self.assertEqual(self.apply("write", outcome)["stage"], "challenging")

    def test_moving_the_limitation_to_uncertainty_as_a_newsroom_observation(self):
        self.to_writing()
        article = self.c1_article(
            paragraphs=[{"text": "The published note records the observation interval Gazette used.",
                         "citation_refs": [SOURCE]}],
            uncertainty="Gazette's own collection recorded a failed Git retrieval, an incomplete activity "
                        "collection and unverified signatures; these are newsroom observations with no public "
                        "source a reader can follow.")
        outcome = self.writing(article=article)
        outcome["reader_pass"]["public_paths"] = [
            {"claim": "The published note records the interval.", "claim_ids": ["claim-1"],
             "location": "First paragraph, [1].", "public_path": "[1] https://example.invalid/source-note"},
            {"claim": "The collection failed, was incomplete and signatures were unverified.", "claim_ids": [],
             "location": "Uncertainty section.",
             "no_public_path": "These rest on Gazette's retained baseline, which has no public path; they are "
                               "stated as the newsroom's own observation, uncited."}]
        record = self.apply("write", outcome)
        saved = json.loads((self.newsroom / self.dossier()["writing_result"]["reader_pass"]["ref"]).read_text())
        self.assertEqual(saved["public_paths"][1]["no_public_path"],
                         outcome["reader_pass"]["public_paths"][1]["no_public_path"])
        self.assertEqual(record["stage"], "challenging")

    def test_requesting_investigation_of_a_citable_public_basis(self):
        self.to_writing()
        request = self.writing("investigation_request")
        request["request"]["items"][0].update(
            missing="A public source for the retrieval failure the draft's single marker cannot carry.",
            establish="Whether a public capture records the failed retrieval.")
        self.apply("write", request)
        self.apply("investigate", self.investigation(
            sources=[source("second-capture", b"public record of the failed retrieval")],
            findings=[self.finding(), self.finding("finding-2", sources=[SECOND],
                                                   claim="A public capture records the failed retrieval.")],
            request_response=self.response(finding_ids=["finding-2"])))
        article = self.c1_article(
            paragraphs=[{"text": "A public capture records that the Git retrieval failed.", "citation_refs": [SECOND]}],
            claims=[{"id": "claim-1", "finding_ids": ["finding-2"], "material": True}])
        outcome = self.writing(article=article)
        self.apply("write", outcome)
        preview = self.to_challenge_preview()
        self.assertEqual(preview["files"], outcome["reader_pass"]["render"]["files"])

    def to_challenge_preview(self) -> dict:
        from gazette.editorial import writer_render_problem
        from gazette.publish import prepare_preview

        preview = prepare_preview(self.config())
        self.assertIsNone(writer_render_problem(self.newsroom, self.record()))
        return preview

    # Binding the pass to the exact page -------------------------------------

    def test_preview_that_is_not_the_page_the_writer_read_blocks_before_challenge(self):
        from gazette.cycle import _prepare_pending_preview

        self.to_writing()
        outcome = self.writing()
        # Accepted as a true render, but for a base URL the coordinator's preview does not use.
        outcome["reader_pass"] = self.reader_pass(outcome, OTHER_URL)
        self.apply("write", outcome)
        record = _prepare_pending_preview(self.config(), self.record())
        self.assertEqual(record["stage"], "blocked")
        blocker = record["blocker"]
        self.assertEqual((blocker["kind"], blocker["stage"]), ("render_mismatch", "challenge"))
        self.assertIn(OTHER_URL, blocker["reason"])
        self.assertEqual(blocker["preview_ref"], record["preview_ref"])
        self.assertEqual(_prepare_pending_preview(self.config(), record), record)
        from gazette.records import admission_reason
        from gazette.cycle import CycleError, run_editorial_cycle
        for cycle_id in ("cycle-1", "cycle-2"):
            self.assertEqual(admission_reason(record, cycle_id), "blocked editorial commission")
            with self.assertRaisesRegex(CycleError, "blocked editorial commission"):
                run_editorial_cycle(self.config(), cycle_id)
            self.assertEqual(self.record(), record)

    def test_a_defect_in_the_render_chain_names_the_differing_files(self):
        from gazette.cycle import _prepare_pending_preview
        from gazette import render

        self.to_writing()
        self.apply("write", self.writing())
        with patch.object(render, "stylesheet", return_value=("site-" + "0" * 64 + ".css", b"changed")):
            record = _prepare_pending_preview(self.config(), self.record())
        self.assertEqual(record["stage"], "blocked")
        self.assertIn("differ from the page the writer read", record["blocker"]["reason"])
        self.assertIn("site-" + "0" * 64 + ".css", record["blocker"]["reason"])

    def test_the_writers_pass_cannot_satisfy_the_challenge_assessment(self):
        self.to_challenge()
        outcome = self.challenge(assessed=False)
        outcome["reader_assessment_ref"] = self.dossier()["writing_result"]["reader_pass"]["ref"]
        with self.assertRaises(EditorialValidationError):
            self.apply("challenge", outcome)
        self.assertEqual(self.record()["stage"], "challenging")

    def test_settled_contract_four_approval_remains_publishable(self):
        from gazette.publish import prepare_publication
        from gazette.records import replace_record

        self.to_disposing()
        self.apply("edit", self.edit())
        record = self.record()
        replace_record(self.newsroom, dict(record, editorial_contract=4), record["revision"])
        self.assertEqual(prepare_publication(self.config())["article_ref"], record["article_ref"])

    # The writer's render command --------------------------------------------

    def open_write(self) -> tuple[str, Path]:
        from gazette.cycle import _open_invocation, assignment_ref, prepare_stage

        record = _open_invocation(self.newsroom, self.record(), "write")
        prepare_stage(self.newsroom, record, "write", public_base_url="https://gazette.example.invalid")
        return assignment_ref(record["revision"], "write"), self.newsroom / record["invocation"]["dir"]

    def helper(self, *arguments: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, "-m", "gazette.outcome", *arguments], cwd=self.newsroom,
                              capture_output=True, text=True,
                              env=os.environ | {"PYTHONPATH": ".gazette-runtime", "PYTHONDONTWRITEBYTECODE": "1"})

    def render(self, assignment: str, directory: Path, outcome: dict, output: Path | None = None):
        (directory / "outcome.json").write_text(json.dumps(outcome))
        return self.helper("render", "--assignment", assignment, "--outcome", str(directory / "outcome.json"),
                           "--output", str(output or directory / "render"))

    def test_render_changes_nothing_but_its_own_output_and_may_repeat(self):
        self.to_writing()
        assignment, directory = self.open_write()
        first_draft = self.writing(article=self.article(title="A first draft title"))
        outside = lambda: {k: v for k, v in _fingerprint(self.newsroom).items()
                           if not k.startswith(directory.relative_to(self.newsroom).as_posix())}
        before = outside()
        first = self.render(assignment, directory, first_draft)
        self.assertEqual(first.returncode, 0, first.stderr)
        second = self.render(assignment, directory, self.writing())
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(outside(), before)
        printed = json.loads(second.stdout)
        self.assertNotEqual(json.loads(first.stdout)["render"], printed["render"])
        rendered = _files(directory / "render")
        self.assertEqual(set(rendered), set(printed["render"]["files"]))
        self.assertIn(b"A bounded Commons observation", rendered[f"stories/{STORY}/index.html"])

        # The writer's page and the coordinator's preview are the same bytes.
        final = self.writing()
        final["reader_pass"]["render"] = printed["render"]
        (directory / "outcome.json").write_text(json.dumps(final))
        checked = self.helper("check", "--assignment", assignment, "--outcome", str(directory / "outcome.json"))
        self.assertEqual(checked.returncode, 0, checked.stderr)
        from gazette.records import replace_record
        record = self.record()
        replace_record(self.newsroom, dict(record, invocation=None), record["revision"])
        self.apply("write", final | {"expected_inputs": self.expected("write")})
        preview = self.to_challenge_preview()
        root = self.newsroom / Path(preview["preview_ref"]).with_suffix("")
        self.assertEqual(_files(root), rendered)

    def test_render_writes_only_inside_the_write_invocation(self):
        self.to_writing()
        assignment, directory = self.open_write()
        before = _fingerprint(self.newsroom)
        for output in (self.newsroom / "stories", directory, directory.parent / "elsewhere"):
            with self.subTest(output=output):
                result = self.render(assignment, directory, self.writing(), output)
                self.assertEqual(result.returncode, 3)
                self.assertIn("must be the write invocation's", result.stderr)
        before[(directory / "outcome.json").relative_to(self.newsroom).as_posix()] = \
            _fingerprint(self.newsroom)[(directory / "outcome.json").relative_to(self.newsroom).as_posix()]
        self.assertEqual(_fingerprint(self.newsroom), before)

    def test_render_never_follows_a_symlinked_output(self):
        self.to_writing()
        assignment, directory = self.open_write()
        notes = directory / "writer-notes"
        notes.mkdir()
        (notes / "keep.txt").write_text("kept")
        (directory / "render").symlink_to(notes, target_is_directory=True)
        for output in (directory / "render", notes):
            with self.subTest(output=output):
                result = self.render(assignment, directory, self.writing(), output)
                self.assertEqual(result.returncode, 3)
        self.assertEqual((notes / "keep.txt").read_text(), "kept")
        self.assertEqual(sorted(p.name for p in notes.iterdir()), ["keep.txt"])

    def test_installed_renderer_is_part_of_the_runtime_boundary(self):
        from gazette.cycle import install_newsroom_practices, runtime_conflict

        install_newsroom_practices(self.newsroom)
        for name in ("render.py", "site.css"):
            with self.subTest(name=name):
                installed = self.newsroom / ".gazette-runtime" / "gazette" / name
                original = installed.read_bytes()
                installed.write_bytes(original + b"\n")
                self.assertEqual(runtime_conflict(self.newsroom), f".gazette-runtime/gazette/{name}")
                installed.write_bytes(original)
        self.assertIsNone(runtime_conflict(self.newsroom))

    def test_check_refuses_a_pass_rendered_for_another_base_url(self):
        self.to_writing()
        assignment, directory = self.open_write()
        outcome = self.writing()
        outcome["reader_pass"] = self.reader_pass(outcome, OTHER_URL)
        (directory / "outcome.json").write_text(json.dumps(outcome))
        checked = self.helper("check", "--assignment", assignment, "--outcome", str(directory / "outcome.json"))
        self.assertEqual(checked.returncode, 3)
        self.assertIn("render base URL", checked.stderr)


class ReaderPassCycleTests(AgentNewsroom, unittest.TestCase):
    """The coordinator with fake agents that render and read, as the write practice requires."""

    def test_writer_render_is_the_preview_challenge_reads(self):
        with patch("gazette.cycle._deliver_settled_approval", return_value=0):
            self.assertEqual(self.cycle(), 0)
        self.assertEqual(self.stages(), ["select", "investigate", "write", "challenge", "edit"])
        write = next(path for path in self.invocations() if "-write-" in path.name)
        self.assertEqual(self.notes(write)["render_exit"], 0, self.notes(write)["render_stderr"])
        preview = self.newsroom / Path(self.record()["preview_ref"]).with_suffix("")
        self.assertEqual(_files(write / "render"), _files(preview))
        challenge = next(path for path in self.invocations() if "-challenge-" in path.name)
        self.assertTrue(self.notes(challenge)["reader_assessment_saved_before_outcome"])

    def test_writing_without_a_reader_pass_blocks_the_stage(self):
        self.assertEqual(self.cycle({"write": "no-pass"}), 2)
        self.assert_blocked("write", "reader_pass")
        self.assertIsNone(self.record().get("preview_ref"))

    def test_unfinished_contract_four_commission_is_refused_unchanged(self):
        from gazette.cycle import CycleError
        from gazette.records import replace_record

        record = self.record()
        replace_record(self.newsroom, dict(record, editorial_contract=4, stage="writing"), record["revision"])
        before = _fingerprint(self.newsroom)
        with self.assertRaisesRegex(CycleError, "contract 4.*a6ff453 or earlier.*--continue-from"):
            self.cycle()
        self.assertEqual(_fingerprint(self.newsroom), before)


if __name__ == "__main__":
    unittest.main()
