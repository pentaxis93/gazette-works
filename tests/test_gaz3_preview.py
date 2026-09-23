"""Focused GAZ-3 contracts: PNG-only drafts and preview-bound approval."""

from __future__ import annotations

import base64
import hashlib
import json
import struct
import unittest
import zlib
from pathlib import Path
from unittest.mock import patch

from gazette.editorial import EditorialValidationError, save_reader_assessment, write_article
from gazette.publish import PublicationError, prepare_preview, prepare_publication
from tests.support.editorial import SOURCE, ContractNewsroom


def _chunk(kind: bytes, value: bytes) -> bytes:
    return struct.pack(">I", len(value)) + kind + value + struct.pack(">I", zlib.crc32(kind + value) & 0xffffffff)


def _png(width: int = 2, height: int = 2, *, include_idat: bool = True) -> bytes:
    def chunk(kind: bytes, value: bytes) -> bytes:
        return _chunk(kind, value)
    raw = b"\0" + b"\0\0\0" * width
    parts = [b"\x89PNG\r\n\x1a\n", chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))]
    if include_idat:
        parts.append(chunk(b"IDAT", zlib.compress(raw * height)))
    return b"".join(parts + [chunk(b"IEND", b"")])


def _png_with_idat(payload: bytes) -> bytes:
    return (b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
            + _chunk(b"IDAT", payload) + _chunk(b"IEND", b""))


def _png_parts(*, bit_depth: int, color_type: int, row: bytes, palette: bytes | None = None,
               extra: bytes = b"") -> bytes:
    parts = [b"\x89PNG\r\n\x1a\n", _chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, bit_depth, color_type, 0, 0, 0))]
    if palette is not None:
        parts.append(_chunk(b"PLTE", palette))
    if extra:
        parts.append(extra)
    return b"".join(parts + [_chunk(b"IDAT", zlib.compress(row)), _chunk(b"IEND", b"")])


class PreviewBoundContracts(ContractNewsroom, unittest.TestCase):
    def v2_report(self) -> dict:
        """A writing return with a schema-2 article and one derived PNG figure."""
        if self.record()["stage"] in {"observed", "investigating"}:
            self.to_writing()
        report = self.writing()
        image = _png()
        digest = hashlib.sha256(image).hexdigest()
        source = SOURCE
        report["assets"] = [{"id": "relationship", "body_base64": base64.b64encode(image).decode()}]
        report["article"] = {
            "schema_version": 2,
            "title": "A bounded Commons observation",
            "standfirst": "Gazette explains the relationship in its retained evidence.",
            "body": [
                {"type": "heading", "level": 2, "text": "What the evidence shows", "citation_refs": [source]},
                {"type": "paragraph", "text": "The retained baseline records an observation interval rather than a new event.", "citation_refs": [source]},
                {"type": "list", "style": "unordered", "items": [{"text": "The source is retained before publication.", "citation_refs": [source]}]},
                {"type": "comparison", "headers": [{"text": "Evidence", "citation_refs": [source]}], "rows": [[{"text": "Bounded interval", "citation_refs": [source]}]]},
                {"type": "figure", "asset": {"ref": f"stories/commons-explained/assets/{digest}.png", "sha256": digest, "media_type": "image/png"}, "alt": "A two-part relationship diagram.", "caption": "Illustrative relationship drawn from the retained source.", "citation_refs": [source]},
            ],
            "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
            "establishes": ["The retained baseline records a bounded observation."],
            "uncertainty": "The account is limited to the retained collection interval.",
            "disclosures": "Gazette conducted this reporting and any later review is internal Gazette review.",
            "byline": "Gazette", "kind": "explainer", "intended_reader": "Developer new to this project",
        }
        report["reader_pass"] = self.reader_pass(report)
        return report

    def preview_to_approval(self):
        preview = self.to_disposing(self.v2_report())
        self.apply("edit", self.edit())
        return preview

    def test_cycle_prepares_and_binds_preview_before_challenge(self):
        """The normal routed path cannot send a draft-only challenge."""
        from gazette.cycle import run_editorial_cycle
        from gazette.records import read_record

        self.apply("write", self.v2_report())
        from dataclasses import replace
        from tests.support.catalog import agents_config, write_catalog

        catalog = write_catalog(Path(self.temp.name) / "agent-types.toml")
        config = replace(self.config(), agents=agents_config(catalog))
        stages = []

        def challenge_only(_config, record, stage, **_launch):
            stages.append(stage)
            self.assertEqual(stage, "challenge")
            self.assertEqual(record["editorial_contract"], 8)
            self.assertIsInstance(record.get("preview_ref"), str)
            return dict(record, stage="blocked")

        with patch("gazette.cycle.execute_stage", side_effect=challenge_only), \
                patch("gazette.routing.verify_executables"):
            self.assertEqual(run_editorial_cycle(config, "cycle-1"), 2)

        self.assertEqual(stages, ["challenge"])
        record = read_record(self.newsroom)
        self.assertEqual(record["editorial_contract"], 8)
        self.assertIsInstance(record.get("preview_ref"), str)

    def test_preview_manifest_binds_all_reader_visible_bytes_and_release_reuses_them(self):
        preview = self.preview_to_approval()
        prepared = prepare_publication(self.config())
        preview_root = self.newsroom / "previews" / Path(preview["preview_ref"]).stem
        for name, digest in preview["files"].items():
            self.assertEqual(hashlib.sha256((prepared["release_path"] / name).read_bytes()).hexdigest(), digest)
            self.assertEqual((prepared["release_path"] / name).read_bytes(), (preview_root / name).read_bytes())

    def test_preview_css_or_base_url_mutation_is_refused(self):
        preview = self.preview_to_approval()
        css = next(name for name in preview["files"] if name.endswith(".css"))
        preview_path = self.newsroom / "previews" / Path(preview["preview_ref"]).stem / css
        preview_path.write_bytes(b"changed")
        with self.assertRaisesRegex(PublicationError, "preview"):
            prepare_publication(self.config())

    def test_preview_rejects_changed_base_url_article_and_dossier_inputs(self):
        self.preview_to_approval()
        with self.assertRaisesRegex(PublicationError, "base URL"):
            prepare_publication(self.config("https://different.example.invalid"))

        record = self.record()
        article = self.newsroom / record["article_ref"]
        article.write_bytes(article.read_bytes() + b" ")
        with self.assertRaises(PublicationError):
            prepare_publication(self.config())

    def test_reader_assessment_requires_the_exact_preview_and_renderer(self):
        self.apply("write", self.v2_report())
        preview = prepare_preview(self.config())
        assessment = save_reader_assessment(self.newsroom, self.record(), {
            "opening_understanding": "A draft exists.", "whole_story_understanding": "A relationship is shown.",
            "unanswered_questions": "What changes it?", "detail_and_context": "The diagram has text alternative.",
        })
        assessment_path = self.newsroom / assessment
        document = json.loads(assessment_path.read_text())
        del document["preview"]
        assessment_path.write_text(json.dumps(document))
        challenge = self.challenge(assessed=False)
        challenge["reader_assessment_ref"] = assessment
        with self.assertRaisesRegex(EditorialValidationError, "reader_assessment"):
            self.apply("challenge", challenge)

        manifest = self.newsroom / preview["preview_ref"]
        value = json.loads(manifest.read_text())
        value["renderer"] = "gazette.publish/unknown"
        manifest.write_text(json.dumps(value))
        with self.assertRaisesRegex(EditorialValidationError, "renderer"):
            save_reader_assessment(self.newsroom, self.record(), {
                "opening_understanding": "A draft exists.", "whole_story_understanding": "A relationship is shown.",
                "unanswered_questions": "What changes it?", "detail_and_context": "The diagram has text alternative.",
            })

    def test_v2_rendering_has_all_element_locations_and_responsive_presentation(self):
        preview = self.preview_to_approval()
        prepared = prepare_publication(self.config())
        article = (prepared["release_path"] / prepared["article_path"]).read_text()
        self.assertIn("<ul>", article)
        self.assertIn('class="comparison"', article)
        self.assertIn("<figure>", article)
        stylesheet = next(name for name in preview["files"] if name.endswith(".css"))
        css = (prepared["release_path"] / stylesheet).read_text()
        self.assertIn("figure img", css)
        self.assertIn("overflow-x: auto", css)

        from gazette.editorial import resolve_article_citations
        locations = [item["location"] for item in resolve_article_citations(self.newsroom, self.record()["article_ref"])]
        self.assertEqual(locations, [
            {"element": 0, "part": "heading"}, {"element": 1, "part": "paragraph"},
            {"element": 2, "part": "item", "item": 0}, {"element": 3, "part": "header", "cell": 0},
            {"element": 3, "part": "cell", "item": 0, "cell": 0}, {"element": 4, "part": "figure"},
        ])

    def test_approval_binds_its_own_final_render_and_valid_png(self):
        report = self.v2_report()
        report["assets"][0]["body_base64"] = base64.b64encode(b"<svg onload=alert(1)>").decode()
        with self.assertRaisesRegex(EditorialValidationError, "PNG"):
            self.apply("write", report)

        self.apply("write", self.v2_report())
        challenged = prepare_preview(self.config())
        self.apply("challenge", self.challenge())
        # A render of some other page is not the page this approval finished.
        substituted = self.edit()
        substituted["final_render"]["files"] = dict(substituted["final_render"]["files"],
                                                    **{"site-" + "0" * 64 + ".css": "0" * 64})
        with self.assertRaisesRegex(EditorialValidationError, "final_render does not match"):
            self.apply("edit", substituted)
        substituted = self.edit()
        substituted["final_render"]["base_url"] = "https://other.example.invalid"
        with self.assertRaisesRegex(EditorialValidationError, "assignment's render base URL"):
            self.apply("edit", substituted)

        record = self.apply("edit", self.edit(
            article=self.working_article(standfirst="Gazette explains its retained evidence precisely."),
            dispositions=[self.disposition(status="corrected",
                                           reason="The standfirst now states the bounded scope.")]))
        # The approval selects its own preview of the finished article.
        self.assertNotEqual(record["preview_ref"], challenged["preview_ref"])
        manifest = json.loads((self.newsroom / record["preview_ref"]).read_text())
        self.assertEqual(manifest["article"]["ref"], record["article_ref"])
        self.assertNotIn("dossier", manifest)
        self.assertEqual(record["editorial_outcome"]["preview"]["ref"], record["preview_ref"])

    def test_reused_retained_figure_needs_no_second_upload(self):
        """Editing keeps a figure the story already retains, verified against its bytes."""
        self.to_disposing(self.v2_report())
        record = self.apply("edit", self.edit(
            article=self.working_article(title="A bounded Commons relationship"),
            dispositions=[self.disposition(status="corrected", reason="The title now names the relationship.")]))
        approved = json.loads((self.newsroom / record["article_ref"]).read_text())
        figure = next(item for item in approved["body"] if item["type"] == "figure")
        self.assertTrue((self.newsroom / figure["asset"]["ref"]).is_file())
        self.assertIn(figure["asset"]["ref"], json.loads(
            (self.newsroom / record["preview_ref"]).read_text())["files"])

    def test_v2_factual_heading_and_header_need_local_citations(self):
        report = self.v2_report()
        report["article"]["body"][0]["citation_refs"] = []
        with self.assertRaisesRegex(EditorialValidationError, "citation_refs"):
            self.apply("write", report)
        report = self.v2_report()
        report["article"]["body"][3]["headers"][0]["text"] = "Measured interval"
        report["article"]["body"][3]["headers"][0]["citation_refs"] = []
        with self.assertRaisesRegex(EditorialValidationError, "citation_refs"):
            self.apply("write", report)

    def test_v2_navigation_labels_can_be_uncited_but_factual_labels_cannot(self):
        report = self.v2_report()
        report["article"]["body"][0].update(text="How this guide works", citation_refs=[])
        report["article"]["body"][3]["headers"][0]["citation_refs"] = []
        report["reader_pass"] = self.reader_pass(report)
        self.apply("write", report)

    def test_png_validation_rejects_malformed_and_replaced_retained_bytes(self):
        self.to_writing()
        cases = {
            "missing image data": _png(include_idat=False),
            "invalid chunk checksum": _png()[:-1] + b"x",
            "invalid image data": _png_with_idat(b"not-zlib"),
            "invalid chunk flags": _png_parts(bit_depth=8, color_type=2, row=b"\0\0\0\0", extra=_chunk(b"abct", b"x")),
            "oversized indexed palette": _png_parts(bit_depth=1, color_type=3, row=b"\0\0", palette=b"\0\0\0" * 3),
            "out-of-range palette index": _png_parts(bit_depth=1, color_type=3, row=b"\0\x80", palette=b"\0\0\0"),
            "oversized dimensions": _png(4001, 4000),
            "oversized bytes": b"x" * (5 * 1024 * 1024 + 1),
        }
        for name, data in cases.items():
            with self.subTest(name=name):
                report = self.v2_report()
                report["assets"][0]["body_base64"] = base64.b64encode(data).decode()
                with self.assertRaises(EditorialValidationError):
                    self.apply("write", report)

        report = self.v2_report()
        malformed = _png(include_idat=False)
        digest = hashlib.sha256(malformed).hexdigest()
        retained = self.newsroom / "stories/commons-explained/assets" / f"{digest}.png"
        retained.parent.mkdir(parents=True)
        retained.write_bytes(malformed)
        report["assets"] = []
        report["article"]["body"][-1]["asset"].update(ref=f"stories/commons-explained/assets/{digest}.png", sha256=digest)
        with self.assertRaisesRegex(EditorialValidationError, "PNG"):
            self.apply("write", report)

        report = self.v2_report()
        report["assets"] = []
        report["article"]["body"][-1]["asset"]["ref"] = "stories/other/assets/" + report["article"]["body"][-1]["asset"]["sha256"] + ".png"
        with self.assertRaisesRegex(EditorialValidationError, "PNG supplied in this writing return"):
            self.apply("write", report)

        report = self.v2_report()
        rgba_palette = _png_parts(bit_depth=8, color_type=6, row=b"\0\0\0\0\0", palette=b"\0\0\0")
        report["assets"][0]["body_base64"] = base64.b64encode(rgba_palette).decode()
        digest = hashlib.sha256(rgba_palette).hexdigest()
        report["article"]["body"][-1]["asset"].update(ref=f"stories/commons-explained/assets/{digest}.png", sha256=digest)
        report["reader_pass"] = self.reader_pass(report)
        self.apply("write", report)

    def test_png_asset_paths_reject_duplicate_collision_and_symlinks(self):
        report = self.v2_report()
        report["assets"].append({"id": "same-bytes", "body_base64": report["assets"][0]["body_base64"]})
        with self.assertRaisesRegex(EditorialValidationError, "duplicate"):
            self.apply("write", report)

        report = self.v2_report()
        data = _png(3, 3)
        digest = hashlib.sha256(data).hexdigest()
        report["assets"][0]["body_base64"] = base64.b64encode(data).decode()
        report["article"]["body"][-1]["asset"].update(ref=f"stories/commons-explained/assets/{digest}.png", sha256=digest)
        collision = self.newsroom / "stories/commons-explained/assets" / f"{digest}.png"
        collision.parent.mkdir(parents=True, exist_ok=True)
        collision.write_bytes(b"not the retained PNG")
        with self.assertRaisesRegex(EditorialValidationError, "collision"):
            self.apply("write", report)

        report = self.v2_report()
        outside = Path(self.temp.name) / "outside-assets"
        outside.mkdir()
        (outside / f"{digest}.png").write_bytes(data)
        linked = self.newsroom / "stories/symlink"
        linked.mkdir()
        (linked / "assets").symlink_to(outside, target_is_directory=True)
        report["assets"] = []
        report["article"]["body"][-1]["asset"].update(ref=f"stories/symlink/assets/{digest}.png", sha256=digest)
        with self.assertRaisesRegex(EditorialValidationError, "symlink"):
            write_article(self.newsroom, report["article"], story_id="symlink")

    def test_publication_revalidates_png_bytes_and_parent_or_leaf_symlinks(self):
        from gazette.publish import _figure_files

        invalid = _png_with_idat(b"not-zlib")
        invalid_digest = hashlib.sha256(invalid).hexdigest()
        path = self.newsroom / "stories/commons-explained/assets" / f"{invalid_digest}.png"
        path.parent.mkdir(parents=True)
        path.write_bytes(invalid)
        descriptor = {"ref": f"stories/commons-explained/assets/{invalid_digest}.png", "sha256": invalid_digest, "media_type": "image/png"}
        selection = {"story_id": "commons-explained", "article": {"schema_version": 2, "body": [{"type": "figure", "asset": descriptor}]}}
        with self.assertRaises(PublicationError):
            _figure_files(self.newsroom, selection)

        data = _png()
        digest = hashlib.sha256(data).hexdigest()
        outside = Path(self.temp.name) / "outside-png"
        outside.mkdir()
        (outside / f"{digest}.png").write_bytes(data)
        parent_story = self.newsroom / "stories/parent-link"
        parent_story.mkdir()
        (parent_story / "assets").symlink_to(outside, target_is_directory=True)
        descriptor = {"ref": f"stories/parent-link/assets/{digest}.png", "sha256": digest, "media_type": "image/png"}
        selection["story_id"], selection["article"]["body"][0]["asset"] = "parent-link", descriptor
        with self.assertRaises(PublicationError):
            _figure_files(self.newsroom, selection)

        leaf = self.newsroom / "stories/leaf-link/assets"
        leaf.mkdir(parents=True)
        (leaf / f"{digest}.png").symlink_to(outside / f"{digest}.png")
        descriptor = {"ref": f"stories/leaf-link/assets/{digest}.png", "sha256": digest, "media_type": "image/png"}
        selection["story_id"], selection["article"]["body"][0]["asset"] = "leaf-link", descriptor
        with self.assertRaises(PublicationError):
            _figure_files(self.newsroom, selection)

    def test_assessed_release_revalidates_the_retained_figure(self):
        self.preview_to_approval()
        article = json.loads((self.newsroom / self.record()["article_ref"]).read_text())
        asset = article["body"][-1]["asset"]
        (self.newsroom / asset["ref"]).write_bytes(_png_with_idat(b"not-zlib"))
        with self.assertRaisesRegex(PublicationError, "retained figure"):
            prepare_publication(self.config())

    def test_approved_dossier_keeps_challenged_lineage_and_asset_paths_stay_scoped(self):
        self.preview_to_approval()
        record = self.record()
        dossier_path = self.newsroom / record["dossier_ref"]
        dossier = json.loads(dossier_path.read_text())
        dossier["challenge"]["article_ref"] = "stories/other/articles/unbound.json"
        dossier_path.write_text(json.dumps(dossier))
        with self.assertRaisesRegex(PublicationError, "exact dossier"):
            prepare_publication(self.config())

        from gazette.editorial import read_retained_png
        with self.assertRaisesRegex(EditorialValidationError, "story_id"):
            read_retained_png(self.newsroom, "../../escape", {"ref": "stories/../../escape/assets/" + "0" * 64 + ".png", "sha256": "0" * 64, "media_type": "image/png"}, "test asset")

    def test_renderer_rejects_shifted_citation_locations(self):
        self.apply("write", self.v2_report())
        record = self.record()
        article = json.loads((self.newsroom / record["article_ref"]).read_text())
        from gazette.editorial import resolve_article_citations
        from gazette.render import RenderError, render_article
        citations = resolve_article_citations(self.newsroom, record["article_ref"])
        citations[0], citations[1] = citations[1], citations[0]
        with self.assertRaisesRegex(RenderError, "citation resolution"):
            render_article(article, "commons-explained", citations, "https://gazette.example.invalid", "site.css")

    def test_approved_challenge_findings_cannot_change_before_release(self):
        self.preview_to_approval()
        dossier_path = self.newsroom / self.record()["dossier_ref"]
        approved_bytes = dossier_path.read_bytes()
        prepare_publication(self.config())
        for mutation in ("addition", "removal", "content"):
            with self.subTest(mutation=mutation):
                dossier = json.loads(approved_bytes)
                findings = dossier["challenge"]["findings"]
                if mutation == "addition":
                    findings.append({**findings[0], "id": "unapproved-finding"})
                elif mutation == "removal":
                    findings.clear()
                else:
                    findings[0]["finding"] = "A different editorial basis."
                dossier_path.write_text(json.dumps(dossier))
                with self.assertRaisesRegex(PublicationError, "exact dossier"):
                    prepare_publication(self.config())
        dossier_path.write_bytes(approved_bytes)
        prepare_publication(self.config())

    def reader_assessment(self) -> Path:
        dossier = json.loads((self.newsroom / self.record()["dossier_ref"]).read_text())
        return self.newsroom / dossier["challenge"]["reader_assessment"]["ref"]

    def test_edit_requires_the_challengers_unchanged_reader_assessment(self):
        self.to_disposing(self.v2_report())
        path = self.reader_assessment()
        original = path.read_bytes()
        edit = self.edit()
        altered = json.loads(original)
        altered["opening_understanding"] = "A different first reading."
        for name, change in (("deleted", path.unlink), ("altered", lambda: path.write_text(json.dumps(altered)))):
            with self.subTest(assessment=name):
                change()
                with self.assertRaisesRegex(EditorialValidationError, "reader assessment"):
                    self.expected("edit")
                with self.assertRaisesRegex(EditorialValidationError, "reader assessment"):
                    self.apply("edit", edit)
                path.write_bytes(original)
        self.assertIn("reader_assessment", edit["expected_inputs"])
        self.assertEqual(self.apply("edit", edit)["editorial_outcome"]["kind"], "approved")

    def test_publication_does_not_depend_on_the_challenged_draft_or_its_assessment(self):
        """Publication serves the editor's approved page, not an archive of earlier drafts."""
        import shutil

        challenged_preview = self.to_disposing(self.v2_report())
        challenged_article = self.record()["article_ref"]
        assessment = self.reader_assessment()
        record = self.apply("edit", self.edit(
            article=self.working_article(standfirst="Gazette explains exactly what it retained."),
            dispositions=[self.disposition(status="corrected", reason="The standfirst is now exact.")]))
        prepare_publication(self.config())

        assessment.unlink()
        (self.newsroom / challenged_article).unlink()
        (self.newsroom / challenged_preview["preview_ref"]).unlink()
        shutil.rmtree(self.newsroom / "previews" / Path(challenged_preview["preview_ref"]).stem)

        prepared = prepare_publication(self.config())
        self.assertEqual(prepared["article_ref"], record["article_ref"])

    def test_investigation_findings_can_reference_sources_retained_by_that_investigation(self):
        self.to_investigating()
        reference = SOURCE
        self.apply("investigate", self.investigation(findings=[self.finding(sources=[reference])]))
        dossier = json.loads((self.newsroom / self.record()["dossier_ref"]).read_text())
        self.assertEqual(dossier["source_findings"][0]["source_refs"], [reference])
        source = json.loads((self.newsroom / reference).read_text())
        self.assertEqual((self.newsroom / source["evidence_ref"]).read_bytes(), b"retained source bytes")


if __name__ == "__main__":
    unittest.main()
