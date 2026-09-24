from __future__ import annotations

import base64
import binascii
from contextlib import redirect_stderr
import io
import json
import struct
import tempfile
import zlib
from pathlib import Path
import unittest
from unittest.mock import patch

import gazette.render as render_module
from gazette.__main__ import main
from gazette.handover import HandoverError, article
from gazette.records import create_newsroom, write_immutable_artifact, write_immutable_json
from gazette.render import RenderError, render_to_directory, resolve_citations, validate_png


PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")


def png_chunk(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", binascii.crc32(kind + data) & 0xffffffff)


def make_png(*, color_type=6, bit_depth=8, compressed=None, include_idat=True,
             include_iend=True, trailing=b"") -> bytes:
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color_type, 1)
    row_bytes = (channels * bit_depth + 7) // 8
    raw = b"\0" + b"\0" * row_bytes
    ihdr = struct.pack(">IIBBBBB", 1, 1, bit_depth, color_type, 0, 0, 0)
    chunks = [png_chunk(b"IHDR", ihdr)]
    if color_type == 3:
        chunks.append(png_chunk(b"PLTE", b"\0\0\0"))
    if include_idat:
        chunks.append(png_chunk(b"IDAT", zlib.compress(raw) if compressed is None else compressed))
    if include_iend:
        chunks.append(png_chunk(b"IEND", b""))
    return b"\x89PNG\r\n\x1a\n" + b"".join(chunks) + trailing


class RenderTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        self.newsroom = self.root / "newsroom"; create_newsroom(self.newsroom)
        body_ref = write_immutable_artifact(self.newsroom, "evidence/held/source", b"source bytes")
        self.source_ref = write_immutable_json(self.newsroom, "evidence/sources/source.json", {
            "public_url": "https://source.invalid/item", "captured_at": "2026-09-23T00:00:00Z",
            "description": "source description", "revision": "abc", "file": body_ref})
        self.article = {"title": "The code moves house. Its memory stays behind.",
                        "standfirst": "A trial export leaves the reasons for code changes on the old host.",
                        "body": [{"type": "paragraph", "text": "In this hypothetical move, the code arrives but the review discussions stay behind.",
                                  "citations": [self.source_ref]}],
                        "uncertainty": "The trial covers one export; whether the discussions can travel separately is still unknown.",
                        "disclosure": "Gazette covers the forge of which it is a part."}

    def tearDown(self): self.temporary.cleanup()

    def render(self, value=None):
        path = self.root / "article.json"; path.write_text(json.dumps(value or self.article))
        output = self.root / "page"
        return render_to_directory(self.newsroom, path, "story-1", output,
                                   "https://gazette.invalid"), output

    def test_renders_article_and_copy_with_gazette_byline(self):
        result, output = self.render(); page = (output / result["article_path"]).read_text()
        self.assertIn("By Gazette", page); self.assertIn("the code arrives but the review discussions stay behind", page)
        self.assertEqual(json.loads((output / "article.json").read_text()), self.article)

    def test_citation_names_a_held_descriptor_and_bytes(self):
        _result, output = self.render(); page = next((output / "stories").rglob("index.html")).read_text()
        self.assertIn('href="https://source.invalid/item"', page)
        self.assertIn("source description", page)

    def test_missing_held_bytes_are_rejected(self):
        (self.newsroom / "evidence/held/source").unlink()
        with self.assertRaisesRegex(RenderError, "bytes.*missing"): self.render()

    def test_missing_descriptor_is_rejected(self):
        self.article["body"][0]["citations"] = ["evidence/sources/missing.json"]
        with self.assertRaisesRegex(RenderError, "descriptor.*missing"): self.render()

    def test_citation_outside_held_storage_is_rejected(self):
        self.article["body"][0]["citations"] = ["craft/reporter.md"]
        with self.assertRaisesRegex(RenderError, "held source descriptor"): self.render()

    def test_body_supports_headings_lists_and_comparisons(self):
        self.article["body"] = [
            {"type": "heading", "level": 2, "text": "A turn"},
            {"type": "list", "style": "unordered", "items": [{"text": "One"}, {"text": "Two"}]},
            {"type": "comparison", "headers": [{"text": "Before"}, {"text": "After"}],
             "rows": [[{"text": "A"}, {"text": "B"}]]}]
        _result, output = self.render(); page = next((output / "stories").rglob("index.html")).read_text()
        self.assertIn("<h2>A turn</h2>", page); self.assertIn("<li>One</li>", page); self.assertIn("<table>", page)

    def test_png_figure_is_copied(self):
        ref = write_immutable_artifact(self.newsroom, "evidence/assets/figure.png", PNG)
        self.article["body"] = [{"type": "figure", "asset": ref, "alt": "One pixel",
                                 "caption": "A tiny figure."}]
        _result, output = self.render(); self.assertEqual((output / ref).read_bytes(), PNG)

    def test_non_png_figure_is_rejected(self):
        ref = write_immutable_artifact(self.newsroom, "evidence/assets/figure.png", b"not png")
        self.article["body"] = [{"type": "figure", "asset": ref, "alt": "Bad", "caption": "Bad"}]
        with self.assertRaisesRegex(RenderError, "not a PNG"): self.render()

    def test_unsafe_figure_path_is_rejected(self):
        self.article["body"] = [{"type": "figure", "asset": "../figure.png", "alt": "Bad", "caption": "Bad"}]
        with self.assertRaises((RenderError, HandoverError)): self.render()

    def test_article_has_one_public_shape(self):
        path = self.root / "unsupported.json"
        unsupported = dict(self.article); unsupported["paragraphs"] = unsupported.pop("body")
        path.write_text(json.dumps(unsupported))
        with self.assertRaisesRegex(HandoverError, "title, standfirst, body"):
            article(path)

    def test_correction_notice_is_visible(self):
        path = self.root / "article.json"; path.write_text(json.dumps(self.article)); output = self.root / "page"
        result = render_to_directory(self.newsroom, path, "story-1", output, "https://gazette.invalid",
                                     correction_notice="Gazette corrected the central claim.")
        self.assertIn("corrected the central claim", (output / result["article_path"]).read_text())

    def test_story_ids_are_rejected_by_direct_and_command_interfaces(self):
        path = self.root / "article.json"; path.write_text(json.dumps(self.article))
        for story_id in ("/absolute", "../escaped", "a/b", ".", "..", "bad\nline", "x" * 129):
            with self.subTest(story_id=story_id):
                output = self.root / f"output-{len(story_id)}"
                with self.assertRaises(RenderError):
                    render_to_directory(self.newsroom, path, story_id, output,
                                        "https://gazette.invalid")
                self.assertFalse((self.root / "escaped").exists())
        error = io.StringIO()
        with redirect_stderr(error):
            code = main(["render", "--newsroom", str(self.newsroom), "--article", str(path),
                         "--story", "../../escaped", "--output", str(self.root / "cli-output"),
                         "--base-url", "https://gazette.invalid"])
        self.assertEqual(code, 2)
        self.assertIn("story ID", error.getvalue())
        self.assertFalse((self.root.parent / "escaped").exists())

    def test_renderer_contains_every_generated_file(self):
        path = self.root / "article.json"; path.write_text(json.dumps(self.article))
        output = self.root / "contained"
        with patch("gazette.render.render_files", return_value=(
                {"../escaped": b"bad"}, "site.css", "stories/story-1/index.html", [])):
            with self.assertRaises(RenderError):
                render_to_directory(self.newsroom, path, "story-1", output,
                                    "https://gazette.invalid")
        self.assertFalse((self.root / "escaped").exists())

    def test_renderer_refuses_unowned_nonempty_destinations(self):
        path = self.root / "article.json"; path.write_text(json.dumps(self.article))
        direct = self.root / "unowned-direct"; direct.mkdir()
        (direct / "valuable.txt").write_bytes(b"keep direct")
        with self.assertRaisesRegex(RenderError, "not Gazette render output"):
            render_to_directory(self.newsroom, path, "story-1", direct,
                                "https://gazette.invalid")
        self.assertEqual((direct / "valuable.txt").read_bytes(), b"keep direct")

        command = self.root / "unowned-command"; command.mkdir()
        (command / "valuable.txt").write_bytes(b"keep command")
        error = io.StringIO()
        with redirect_stderr(error):
            code = main(["render", "--newsroom", str(self.newsroom),
                         "--article", str(path), "--story", "story-1",
                         "--output", str(command),
                         "--base-url", "https://gazette.invalid"])
        self.assertEqual(code, 2)
        self.assertIn("not Gazette render output", error.getvalue())
        self.assertEqual((command / "valuable.txt").read_bytes(), b"keep command")

    def test_renderer_replaces_its_recognized_output(self):
        _result, output = self.render()
        (output / "obsolete.txt").write_text("old")
        revised = dict(self.article) | {"title": "A revised story"}
        result, replaced = self.render(revised)
        self.assertEqual(replaced, output)
        self.assertIn("A revised story", (output / result["article_path"]).read_text())
        self.assertFalse((output / "obsolete.txt").exists())

    def test_render_write_failure_preserves_the_installed_output(self):
        _result, output = self.render()
        before = {
            item.relative_to(output).as_posix(): item.read_bytes()
            for item in output.rglob("*") if item.is_file()
        }
        path = self.root / "article.json"
        path.write_text(json.dumps(dict(self.article) | {"title": "Uninstalled"}))
        original = Path.write_bytes

        def write_bytes(target, payload):
            if Path(target).suffix == ".css":
                raise OSError("render write failed")
            return original(target, payload)

        with patch.object(Path, "write_bytes", autospec=True, side_effect=write_bytes):
            with self.assertRaisesRegex(OSError, "render write failed"):
                render_to_directory(self.newsroom, path, "story-1", output,
                                    "https://gazette.invalid")
        after = {
            item.relative_to(output).as_posix(): item.read_bytes()
            for item in output.rglob("*") if item.is_file()
        }
        self.assertEqual(after, before)

    def test_render_install_failure_restores_the_installed_output(self):
        _result, output = self.render()
        before = {
            item.relative_to(output).as_posix(): item.read_bytes()
            for item in output.rglob("*") if item.is_file()
        }
        path = self.root / "article.json"
        path.write_text(json.dumps(dict(self.article) | {"title": "Uninstalled"}))
        original = render_module.os.replace
        failed = {"value": False}

        def replace(source, target):
            if (not failed["value"] and Path(source).name.startswith(".page.gazette-render-")
                    and Path(target) == output):
                failed["value"] = True
                raise OSError("render install failed")
            return original(source, target)

        with patch("gazette.render.os.replace", side_effect=replace):
            with self.assertRaisesRegex(OSError, "render install failed"):
                render_to_directory(self.newsroom, path, "story-1", output,
                                    "https://gazette.invalid")
        after = {
            item.relative_to(output).as_posix(): item.read_bytes()
            for item in output.rglob("*") if item.is_file()
        }
        self.assertEqual(after, before)

    def test_png_validator_accepts_supported_color_types(self):
        for color_type, bit_depth in ((0, 1), (2, 8), (3, 4), (4, 8), (6, 16)):
            with self.subTest(color_type=color_type, bit_depth=bit_depth):
                validate_png(make_png(color_type=color_type, bit_depth=bit_depth))

    def test_png_validator_rejects_structural_and_compression_failures(self):
        valid = make_png()
        bad_crc = bytearray(valid); bad_crc[29] ^= 1
        bad_length = bytearray(valid); bad_length[8:12] = struct.pack(">I", 1000)
        cases = {
            "truncated": valid[:-1],
            "bad chunk length": bytes(bad_length),
            "bad CRC": bytes(bad_crc),
            "illegal IHDR": make_png(color_type=1),
            "missing IDAT": make_png(include_idat=False),
            "empty IDAT": make_png(compressed=b""),
            "missing IEND": make_png(include_iend=False),
            "trailing data": make_png(trailing=b"after"),
            "bad zlib": make_png(compressed=b"not-zlib"),
            "wrong decompressed size": make_png(compressed=zlib.compress(b"\0" * 20)),
        }
        for name, payload in cases.items():
            with self.subTest(name=name), self.assertRaises(RenderError):
                validate_png(payload)

    def test_indexed_png_rejects_a_sample_outside_its_palette(self):
        payload = make_png(
            color_type=3,
            bit_depth=1,
            compressed=zlib.compress(b"\0\x80"),
        )
        with self.assertRaisesRegex(RenderError, "palette index"):
            validate_png(payload)


if __name__ == "__main__": unittest.main()
