"""Focused GAZ-3 contracts: PNG-only drafts and preview-bound approval."""

from __future__ import annotations

import base64
import hashlib
import json
import struct
import unittest
import zlib
from pathlib import Path

from gazette.config import Config, PublicationConfig
from gazette.editorial import EditorialValidationError, save_reader_assessment
from gazette.publish import PublicationError, prepare_preview, prepare_publication
from tests import test_editorial_context


def _png(width: int = 2, height: int = 2) -> bytes:
    def chunk(kind: bytes, value: bytes) -> bytes:
        return struct.pack(">I", len(value)) + kind + value + struct.pack(">I", zlib.crc32(kind + value) & 0xffffffff)
    raw = b"\0" + b"\0\0\0" * width
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw * height)) + chunk(b"IEND", b"")


class PreviewBoundContracts(test_editorial_context.CompleteStoryContracts):
    def config(self, base_url: str = "https://gazette.example.invalid") -> Config:
        root = Path(self.temp.name)
        return Config(seed_url="https://seed.invalid", node_id="z6fixture", rad_home=root,
                      public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
                      run_distribution=root / "run", routing_config=root / "routing.json",
                      publication=PublicationConfig(base_url, "fixture-target", root / "release", root / "publish"))

    def v2_report(self) -> dict:
        report = self.report()
        image = _png()
        digest = hashlib.sha256(image).hexdigest()
        source = "stories/commons-explained/sources/source-note.json"
        report["assets"] = [{"id": "relationship", "body_base64": base64.b64encode(image).decode()}]
        report["article"] = {
            "schema_version": 2,
            "title": "A bounded Commons observation",
            "standfirst": "Gazette explains the relationship in its retained evidence.",
            "body": [
                {"type": "heading", "level": 2, "text": "What the evidence shows", "citation_refs": [source]},
                {"type": "paragraph", "text": "The retained baseline records an observation interval rather than a new event.", "citation_refs": [source]},
                {"type": "comparison", "headers": [{"text": "Evidence", "citation_refs": [source]}], "rows": [[{"text": "Bounded interval", "citation_refs": [source]}]]},
                {"type": "figure", "asset": {"ref": f"stories/commons-explained/assets/{digest}.png", "sha256": digest, "media_type": "image/png"}, "alt": "A two-part relationship diagram.", "caption": "Illustrative relationship drawn from the retained source.", "citation_refs": [source]},
            ],
            "claims": [{"id": "claim-1", "finding_ids": ["finding-1"], "material": True}],
            "uncertainty": "The account is limited to the retained collection interval.",
            "disclosures": "Gazette conducted this reporting and any later review is internal Gazette review.",
            "byline": "Gazette", "kind": "explainer", "intended_reader": "Developer new to this project",
        }
        return report

    def preview_to_approval(self):
        self.select_complete()
        self.apply("report", self.v2_report())
        preview = prepare_preview(self.config())
        assessment = save_reader_assessment(self.newsroom, self.record(), {
            "opening_understanding": "A bounded observation exists.",
            "whole_story_understanding": "The relationship is explained with a labelled diagram.",
            "unanswered_questions": "What later evidence would change the account?",
            "detail_and_context": "The visual adds a small, sourced comparison.",
        })
        challenge = self.challenge()
        challenge["expected_inputs"] = self.expected("challenge")
        challenge["reader_assessment_ref"] = assessment
        self.apply("challenge", challenge)
        edit = self.edit()
        edit["expected_inputs"] = self.expected("edit")
        self.apply("edit", edit)
        return preview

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

    def test_approval_requires_the_challenged_preview_and_valid_png(self):
        self.select_complete()
        report = self.v2_report()
        report["assets"][0]["body_base64"] = base64.b64encode(b"<svg onload=alert(1)>").decode()
        with self.assertRaisesRegex(EditorialValidationError, "PNG"):
            self.apply("report", report)

        self.apply("report", self.v2_report())
        prepare_preview(self.config())
        challenge = self.challenge()
        challenge["expected_inputs"] = self.expected("challenge")
        challenge["reader_assessment_ref"] = save_reader_assessment(self.newsroom, self.record(), {
            "opening_understanding": "A draft exists.", "whole_story_understanding": "A relationship is shown.",
            "unanswered_questions": "What changes it?", "detail_and_context": "The diagram has text alternative.",
        })
        self.apply("challenge", challenge)
        record = self.record()
        record["preview_ref"] = record["article_ref"]
        from gazette.records import replace_record
        replace_record(self.newsroom, record, record["revision"])
        edit = self.edit(); edit["expected_inputs"] = self.expected("edit")
        with self.assertRaisesRegex(EditorialValidationError, "preview"):
            self.apply("edit", edit)

    def test_v2_factual_heading_and_header_need_local_citations(self):
        self.select_complete()
        report = self.v2_report()
        report["article"]["body"][0]["citation_refs"] = []
        with self.assertRaisesRegex(EditorialValidationError, "citation_refs"):
            self.apply("report", report)
        report = self.v2_report()
        report["article"]["body"][2]["headers"][0]["citation_refs"] = []
        with self.assertRaisesRegex(EditorialValidationError, "citation_refs"):
            self.apply("report", report)


if __name__ == "__main__":
    unittest.main()
