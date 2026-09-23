from __future__ import annotations

import hashlib
from html.parser import HTMLParser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import shutil
import ssl
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
from urllib.request import urlopen


ROOT = Path(__file__).parents[1]
OPS_PUBLISH = Path("/var/home/core/src/.orca-worktrees/weforge-gazette/ops-gaz1/host/gazette/publish")


class _Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.hrefs: list[str] = []

    def handle_starttag(self, tag, attrs):
        if tag == "a":
            value = dict(attrs).get("href")
            if value is not None:
                self.hrefs.append(value)


class LocalHTTPS:
    """A real TLS static server with one public-source fixture endpoint."""

    def __init__(self, root: Path, temporary: Path):
        self.root = root
        self.temporary = temporary
        self.block_article = threading.Event()
        self.block_article.set()
        self.article_requested = threading.Event()
        self.fail_article = False
        self.server: ThreadingHTTPServer | None = None
        self.thread: threading.Thread | None = None
        self.certificate = temporary / "certificate.pem"
        self.key = temporary / "key.pem"

    def __enter__(self):
        subprocess.run([
            "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-keyout", str(self.key), "-out", str(self.certificate), "-subj", "/CN=localhost",
            "-addext", "subjectAltName=DNS:localhost,IP:127.0.0.1",
        ], check=True, capture_output=True)
        fixture = self

        class Handler(SimpleHTTPRequestHandler):
            def __init__(self, *args, **kwargs):
                super().__init__(*args, directory=str(fixture.root / "current"), **kwargs)

            def log_message(self, _format, *_args):
                pass

            def do_GET(self):
                if self.path == "/source":
                    payload = b"public source\n"
                    self.send_response(200)
                    self.send_header("Content-Type", "text/plain")
                    self.send_header("Content-Length", str(len(payload)))
                    self.end_headers()
                    self.wfile.write(payload)
                    return
                if self.path.endswith("/index.html"):
                    fixture.article_requested.set()
                    if fixture.fail_article:
                        self.send_error(503, "readback unavailable")
                        return
                    fixture.block_article.wait(timeout=30)
                try:
                    super().do_GET()
                except BrokenPipeError:
                    # The interruption test intentionally kills a reader mid-response.
                    pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(self.certificate, self.key)
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        return self

    @property
    def url(self) -> str:
        assert self.server is not None
        return f"https://localhost:{self.server.server_port}"

    def __exit__(self, *_exc):
        assert self.server is not None and self.thread is not None
        self.block_article.set()
        self.server.shutdown()
        self.thread.join(timeout=5)
        self.server.server_close()


class LocalHTTP:
    """A deliberately plain local preview server, never a delivery target."""

    def __init__(self, root: Path):
        self.root = root

    def __enter__(self):
        root = self.root

        class Handler(SimpleHTTPRequestHandler):
            def __init__(self, *args, **kwargs):
                super().__init__(*args, directory=str(root), **kwargs)

            def log_message(self, _format, *_args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        return self

    @property
    def url(self) -> str:
        return f"http://127.0.0.1:{self.server.server_port}"

    def __exit__(self, *_exc):
        self.server.shutdown()
        self.thread.join(timeout=5)
        self.server.server_close()


class PublisherTests(unittest.TestCase):
    """Breaks caught: unsafe render, lost intent, and ambiguous target delivery."""

    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name)
        self.newsroom = self.root / "newsroom"
        self.target = self.root / "target"
        self.target.mkdir()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.ssh_log = self.root / "ssh-log"
        self.fake_ssh = self.bin / "ssh"
        self.fake_ssh.write_text("""#!/usr/bin/env python3
import os
import subprocess
import sys

operation = os.environ["GAZETTE_TEST_OPS_PUBLISH"]
arguments = sys.argv[3:]
if len(sys.argv) < 4 or sys.argv[2] != operation:
    raise SystemExit("unexpected remote operation")
if arguments and arguments[0] == "activate":
    with open(os.environ["GAZETTE_TEST_SSH_LOG"], "a", encoding="utf-8") as log:
        log.write("activate\\n")
payload = sys.stdin.buffer.read()
mode = os.environ.get("GAZETTE_TEST_SSH_MODE", "normal")
if mode == "replace-before-activate" and arguments and arguments[0] == "activate":
    forced = subprocess.run([
        sys.executable, operation, "activate", "--root", os.environ["GAZETTE_TEST_TARGET"],
        "--release-id", os.environ["GAZETTE_TEST_FORCED_ID"], "--expect-current",
        os.environ["GAZETTE_TEST_FORCED_PREVIOUS"],
    ], input=open(os.environ["GAZETTE_TEST_FORCED_ARCHIVE"], "rb").read(), capture_output=True)
    if forced.returncode:
        sys.stdout.buffer.write(forced.stdout)
        sys.stderr.buffer.write(forced.stderr)
        raise SystemExit(forced.returncode)
if mode == "truncate" and arguments and arguments[0] == "activate":
    payload = payload[:128]
result = subprocess.run([sys.executable, operation, *arguments], input=payload, capture_output=True)
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
raise SystemExit(result.returncode)
""", encoding="utf-8")
        self.fake_ssh.chmod(0o755)
        self.environment = os.environ | {
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "GAZETTE_TEST_OPS_PUBLISH": str(OPS_PUBLISH),
            "GAZETTE_TEST_SSH_LOG": str(self.ssh_log),
            "GAZETTE_TEST_TARGET": str(self.target),
        }

    def tearDown(self):
        self.temporary.cleanup()

    def _bind_final_preview(self, article_ref: str, base_url: str) -> dict:
        """Render and retain the page an editor approved, as the edit stage does."""
        from gazette.editorial import _preview_identity, resolve_article_citations
        from gazette.records import write_immutable_artifact, write_immutable_json
        from gazette.render import RENDERER, render_files

        article = json.loads((self.newsroom / article_ref).read_text())
        files, _css, _path, _urls = render_files(
            article, "story", resolve_article_citations(self.newsroom, article_ref), {}, base_url)
        hashes = {name: hashlib.sha256(data).hexdigest() for name, data in sorted(files.items())}
        pair = {"ref": article_ref,
                "sha256": hashlib.sha256((self.newsroom / article_ref).read_bytes()).hexdigest()}
        preview_id = _preview_identity(pair, base_url, hashes)
        for name, data in files.items():
            write_immutable_artifact(self.newsroom, f"previews/{preview_id}/{name}", data)
        reference = write_immutable_json(self.newsroom, f"previews/{preview_id}.json", {
            "schema_version": 1, "article": pair, "renderer": RENDERER,
            "base_url": base_url, "files": hashes})
        return {"ref": reference,
                "sha256": hashlib.sha256((self.newsroom / reference).read_bytes()).hexdigest()}

    def _selected_newsroom(self, *, title="A bounded observation", paragraph="The retained evidence is bounded.",
                           public_url="https://example.invalid/source", source_object="published source",
                           base_url="https://gazette.example.invalid", article_metadata=None):
        from gazette.editorial import write_article
        from gazette.records import create_newsroom, read_record, replace_record

        create_newsroom(self.newsroom)
        evidence = b"retained source bytes"
        digest = hashlib.sha256(evidence).hexdigest()
        (self.newsroom / "evidence" / digest).write_bytes(evidence)
        source = self.newsroom / "stories" / "story" / "sources" / "source.json"
        source.parent.mkdir(parents=True)
        source.write_text(json.dumps({
            "schema_version": 1, "id": "source", "origin": "https://example.invalid/origin",
            "public_url": public_url, "captured_at": "2026-09-20T00:00:00+00:00",
            "retrieval_outcome": "retrieved", "source_object": source_object,
            "revision": "abc123", "content_type": "text/plain",
            "evidence_ref": f"evidence/{digest}", "sha256": digest,
        }, sort_keys=True), encoding="utf-8")
        article_ref = write_article(self.newsroom, {
            "title": title, "standfirst": "A sourced explanation.",
            "paragraphs": [{"text": paragraph, "citation_refs": [str(source.relative_to(self.newsroom))]}],
            "claims": [{"id": "claim", "finding_ids": ["finding"], "material": True}],
            "uncertainty": "The account is limited to retained evidence.",
            "disclosures": "Gazette is affiliated with the work it covers when that relationship is relevant.",
            "byline": "Gazette",
            "establishes": ["The retained baseline records a bounded observation."],
        } | (article_metadata or {}), story_id="story")
        dossier = self.newsroom / "stories" / "story" / "revisions" / "1.json"
        dossier.parent.mkdir(parents=True)
        dossier.write_text(json.dumps({
            "schema_version": 1, "story_id": "story", "revision": 1, "article_ref": article_ref,
            "cycle_id": "cycle", "story": {"story_id": "story", "beat": "weforge"},
            "commission": {"question": "What does the retained evidence show?"},
            "source_findings": [], "contradictions": [], "gaps": [], "experiments": [],
            "retained_evidence": [
                {"ref": f"evidence/{digest}", "sha256": digest},
                {"ref": "stories/story/sources/source.json",
                 "sha256": hashlib.sha256(source.read_bytes()).hexdigest()},
            ],
            "decision": {"kind": "approve", "reason": "The article is supported.",
                         "revisit_condition": None},
        }, sort_keys=True), encoding="utf-8")
        preview = self._bind_final_preview(article_ref, base_url)
        dossier_ref = str(dossier.relative_to(self.newsroom))
        record = read_record(self.newsroom)
        record.update({
            "active_cycle": "cycle", "active_story": "story", "stage": "settled", "editorial_contract": 8,
            "article_ref": article_ref, "dossier_ref": dossier_ref, "preview_ref": preview["ref"],
            "editorial_outcome": {
                "kind": "approved", "reason": "The article is supported.", "revisit_condition": None,
                "article_ref": article_ref, "preview": preview,
                "dossier": {"ref": dossier_ref,
                            "sha256": hashlib.sha256(dossier.read_bytes()).hexdigest()}},
        })
        replace_record(self.newsroom, record, record["revision"])
        return article_ref

    def _config(self, public_base_url: str):
        from gazette.config import Config, PublicationConfig

        return Config(
            seed_url="https://seed.invalid", node_id="z6fixture", rad_home=self.root,
            public_key="z6fixture", alias="Gazette", newsroom=self.newsroom,
            publication=PublicationConfig(
                public_base_url=public_base_url, ssh_destination="fixture-target",
                release_root=self.target, publish_operation=OPS_PUBLISH,
            ),
        )

    def _ops_release(self, release_id: str, files: dict[str, bytes]) -> bytes:
        manifest = json.dumps({
            "release_id": release_id, "article": "index.html",
            "files": {name: hashlib.sha256(value).hexdigest() for name, value in files.items()},
        }, sort_keys=True).encode("utf-8")
        stream = io.BytesIO()
        with tarfile.open(fileobj=stream, mode="w") as archive:
            for name, data in [("release.json", manifest), *sorted(files.items())]:
                entry = tarfile.TarInfo(name)
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
        return stream.getvalue()

    def _activate_ops(self, release_id: str, files: dict[str, bytes], *expectation: str):
        result = subprocess.run([
            sys.executable, str(OPS_PUBLISH), "activate", "--root", str(self.target),
            "--release-id", release_id, *expectation,
        ], input=self._ops_release(release_id, files), capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr.decode())

    def _activate_count(self):
        return self.ssh_log.read_text().count("activate\n") if self.ssh_log.exists() else 0

    def _record_verified_delivery(self, release_id="old-release", files=None, *, legacy=False):
        """Install retained bytes plus a receipt, as a prior completed cycle would."""
        from gazette.records import read_record, replace_record, write_immutable_json

        files = {"index.html": b"old served homepage\n"} | (files or {
            "stories/earlier/index.html": (
                b'<!doctype html><h1>An earlier story</h1><p class="standfirst">Earlier context.</p>'
            ),
            "site.css": b"old stylesheet\n",
        })
        action_id = "action-old-release"
        release = self.newsroom / "publications" / action_id / "release"
        for name, content in files.items():
            target = release / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(content)
        article_path = next((name for name in files if name.startswith("stories/") and name.endswith("/index.html")),
                            "index.html")
        manifest = json.dumps({
            "release_id": release_id, "article": article_path,
            "files": {name: hashlib.sha256(content).hexdigest() for name, content in files.items()},
        }, sort_keys=True).encode("utf-8")
        (release / "release.json").write_bytes(manifest)
        self._activate_ops(release_id, files, "--expect-none")
        receipt_ref = f"publications/{action_id}/receipt.json"
        receipt = {"action_id": action_id, "target": {"current": release_id},
                   "manifest_sha256": hashlib.sha256(manifest).hexdigest(),
                   "public": {"manifest_sha256": hashlib.sha256(manifest).hexdigest(),
                              "article_sha256": hashlib.sha256(files[article_path]).hexdigest()}}
        if not legacy:
            receipt["release_id"] = release_id
        write_immutable_json(self.newsroom, receipt_ref, receipt)
        record = read_record(self.newsroom)
        record.update({"delivery_ref": receipt_ref, "publication": None})
        replace_record(self.newsroom, record, record["revision"])
        return files

    def _supersede_after_preparation(self, outcome: str):
        from gazette.records import read_record, replace_record

        record = read_record(self.newsroom)
        if outcome in {"hold", "decline"}:
            record["editorial_outcome"] = {"kind": outcome}
        else:
            from gazette.editorial import write_article

            article_ref = write_article(self.newsroom, {
                "title": "A different selected article",
                "standfirst": "A different sourced explanation.",
                "paragraphs": [{
                    "text": "The superseding article is a different exact revision.",
                    "citation_refs": ["stories/story/sources/source.json"],
                }],
                "claims": [{"id": "claim-different", "finding_ids": ["finding"], "material": True}],
                "uncertainty": "The account is limited to retained evidence.",
                "disclosures": "Gazette is affiliated with the work it covers when that relationship is relevant.",
                "byline": "Gazette",
                "establishes": ["The retained baseline records a bounded observation."],
            }, story_id="story")
            dossier = self.newsroom / "stories" / "story" / "revisions" / "2.json"
            dossier.write_text(json.dumps({
                "schema_version": 1, "story_id": "story", "revision": 2, "article_ref": article_ref,
                "decision": {"kind": "approve", "reason": "A different article.",
                             "revisit_condition": None},
            }, sort_keys=True), encoding="utf-8")
            preview = self._bind_final_preview(article_ref, "https://gazette.example.invalid")
            dossier_ref = str(dossier.relative_to(self.newsroom))
            record.update({
                "article_ref": article_ref, "dossier_ref": dossier_ref, "preview_ref": preview["ref"],
                "editorial_outcome": {
                    "kind": "approved", "reason": "A different article.", "revisit_condition": None,
                    "article_ref": article_ref, "preview": preview,
                    "dossier": {"ref": dossier_ref,
                                "sha256": hashlib.sha256(dossier.read_bytes()).hexdigest()}},
            })
        replace_record(self.newsroom, record, record["revision"])

    def _publish_after_supersession(self, outcome: str):
        from gazette import publish
        from gazette.publish import PublicationError, publish_selected

        self._selected_newsroom()
        original = publish.prepare_publication

        def prepare_then_supersede(config):
            prepared = original(config)
            self._supersede_after_preparation(outcome)
            return prepared

        with patch.object(publish, "prepare_publication", side_effect=prepare_then_supersede):
            with self.assertRaises(PublicationError):
                self._run(publish_selected, self._config("https://gazette.example.invalid"))
        self.assertFalse(self.ssh_log.exists())
        self.assertFalse(list((self.newsroom / "publications").rglob("receipt.json")))

    def test_hold_after_preparation_prevents_target_delivery(self):
        self._publish_after_supersession("hold")

    def test_decline_after_preparation_prevents_target_delivery(self):
        self._publish_after_supersession("decline")

    def test_changed_approved_selection_after_preparation_prevents_target_delivery(self):
        self._publish_after_supersession("different")

    def _run(self, function, *args, environment=None):
        old = os.environ.copy()
        os.environ.clear()
        os.environ.update(environment or self.environment)
        try:
            return function(*args)
        finally:
            os.environ.clear()
            os.environ.update(old)

    def test_held_and_declined_articles_are_refused_before_target_inspection(self):
        from gazette.publish import PublicationError, publish_selected
        from gazette.records import read_record, replace_record

        self._selected_newsroom()
        for outcome in ("hold", "decline"):
            with self.subTest(outcome=outcome):
                record = read_record(self.newsroom)
                record["editorial_outcome"] = {"kind": outcome}
                replace_record(self.newsroom, record, record["revision"])
                with self.assertRaisesRegex(PublicationError, "approved"):
                    self._run(publish_selected, self._config("https://gazette.example.invalid"))
        self.assertFalse(self.ssh_log.exists())

    def test_selected_digest_mismatch_is_refused_before_target_inspection(self):
        from gazette.publish import PublicationError, publish_selected
        from gazette.records import read_record, replace_record

        article_ref = self._selected_newsroom()
        record = read_record(self.newsroom)
        record["editorial_outcome"] = {"kind": "approved", "article_ref": article_ref + ".different"}
        replace_record(self.newsroom, record, record["revision"])
        with self.assertRaisesRegex(PublicationError, "selected"):
            self._run(publish_selected, self._config("https://gazette.example.invalid"))
        self.assertFalse(self.ssh_log.exists())

    def test_authored_and_source_html_are_escaped_and_non_https_citations_are_rejected(self):
        from gazette.publish import PublicationError, prepare_publication

        self._selected_newsroom(
            title='<script>alert("title")</script>',
            paragraph='<img src=x onerror="alert(1)"><a href="javascript:alert(2)">x</a>',
            source_object='<svg onload="alert(3)">',
        )
        prepared = self._run(prepare_publication, self._config("https://gazette.example.invalid"))
        page = (prepared["release_path"] / "stories" / "story" / "index.html").read_text(encoding="utf-8")
        self.assertNotIn("<script>alert", page)
        self.assertNotIn("<img src", page)
        self.assertIn("&lt;script&gt;alert", page)
        self.assertIn("onerror=&quot;alert(1)&quot;", page)
        self.assertIn("&lt;svg onload", page)
        source = next((self.newsroom / "stories" / "story" / "sources").glob("*.json"))
        document = json.loads(source.read_text())
        document["public_url"] = "http://not-public.invalid/source"
        source.write_text(json.dumps(document), encoding="utf-8")
        with self.assertRaises(PublicationError):
            self._run(prepare_publication, self._config("https://gazette.example.invalid"))

    def test_reader_rendering_uses_summary_links_numbered_citations_and_versioned_css(self):
        from gazette.editorial import write_article
        from gazette.publish import prepare_publication
        from gazette.records import read_record, replace_record

        self._selected_newsroom(article_metadata={"kind": "explainer", "intended_reader": "new contributors"})
        record = read_record(self.newsroom)
        prior = json.loads((self.newsroom / record["article_ref"]).read_text())
        prior.pop("schema_version", None)
        prior["paragraphs"][0]["citation_refs"] *= 2
        article_ref = write_article(self.newsroom, prior, story_id="story")
        dossier = self.newsroom / "stories" / "story" / "revisions" / "2.json"
        admitted = json.loads((self.newsroom / record["dossier_ref"]).read_text())["retained_evidence"]
        dossier.write_text(json.dumps({"schema_version": 1, "story_id": "story", "revision": 2,
                                       "article_ref": article_ref, "cycle_id": "cycle",
                                       "story": {"story_id": "story", "beat": "weforge"},
                                       "commission": {}, "source_findings": [], "contradictions": [],
                                       "gaps": [], "experiments": [], "retained_evidence": admitted,
                                       "decision": {"kind": "approve", "reason": "Supported.",
                                                    "revisit_condition": None}},
                                      sort_keys=True), encoding="utf-8")
        preview = self._bind_final_preview(article_ref, "https://gazette.example.invalid")
        dossier_ref = str(dossier.relative_to(self.newsroom))
        record.update({"article_ref": article_ref, "dossier_ref": dossier_ref,
                       "preview_ref": preview["ref"],
                       "editorial_outcome": {
                           "kind": "approved", "reason": "Supported.", "revisit_condition": None,
                           "article_ref": article_ref, "preview": preview,
                           "dossier": {"ref": dossier_ref,
                                       "sha256": hashlib.sha256(dossier.read_bytes()).hexdigest()}}})
        replace_record(self.newsroom, record, record["revision"])
        prepared = self._run(prepare_publication, self._config("https://gazette.example.invalid"))
        home = (prepared["release_path"] / "index.html").read_text()
        article = (prepared["release_path"] / "stories" / "story" / "index.html").read_text()
        self.assertIn("Summary", home)
        self.assertIn("Read full story", home)
        self.assertIn("Public test newspaper", home)
        self.assertIn('href="#citation-1"', article)
        self.assertEqual(article.count('class="source"'), 1)
        self.assertIn("<details><summary>Provenance</summary>", article)
        self.assertIn("Explainer", article)
        self.assertIn("For new contributors", article)
        self.assertTrue(any(name.startswith("site-") and name.endswith(".css") for name in prepared["files"]))
        css = next(prepared["release_path"] / name for name in prepared["files"] if name.startswith("site-"))
        self.assertIn(":focus-visible", css.read_text())
        self.assertIn("@media", css.read_text())

    def test_delivered_release_is_carried_from_a_legacy_receipt_without_rewriting_old_bytes(self):
        from gazette.publish import prepare_publication

        self._selected_newsroom()
        old = self._record_verified_delivery(legacy=True)
        prepared = self._run(prepare_publication, self._config("https://gazette.example.invalid"))
        for name, content in old.items():
            if name == "index.html":
                continue  # The homepage is deliberately rebuilt as the archive grows.
            self.assertEqual((prepared["release_path"] / name).read_bytes(), content)
        home = (prepared["release_path"] / "index.html").read_text()
        self.assertIn("An earlier story", home)
        self.assertIn("A bounded observation", home)
        self.assertEqual(prepared["manifest"]["previous_release"], "old-release")

    def test_preserved_story_collision_is_rejected_before_remote_inspection(self):
        from gazette.publish import PublicationError, prepare_publication

        self._selected_newsroom()
        self._record_verified_delivery(files={
            "stories/story/index.html": b'<h1>Different old story</h1><p class="standfirst">Old.</p>',
            "site.css": b"old stylesheet\n",
        })
        with self.assertRaisesRegex(PublicationError, "collides"):
            self._run(prepare_publication, self._config("https://gazette.example.invalid"))
        self.assertEqual(self._activate_count(), 0)  # no remote publication attempt

    def test_partial_upload_preserves_previously_served_release(self):
        from gazette.publish import publish_selected

        self._selected_newsroom()
        old = self._record_verified_delivery()
        environment = self.environment | {"GAZETTE_TEST_SSH_MODE": "truncate"}
        result = self._run(publish_selected, self._config("https://gazette.example.invalid"), environment=environment)
        self.assertEqual(result["status"], "pending")
        self.assertEqual((self.target / "current").resolve().name, "old-release")
        self.assertEqual((self.target / "current" / "stories" / "earlier" / "index.html").read_bytes(),
                         old["stories/earlier/index.html"])

    def test_first_publication_to_empty_initialized_target_records_observed_receipt(self):
        from gazette.publish import publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            result = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(result["status"], "delivered")
            self.assertEqual((self.target / "current").resolve().name, result["release_id"])
            receipt = json.loads((self.newsroom / result["receipt_ref"]).read_text())
            self.assertEqual(receipt["target"]["current"], result["release_id"])
            self.assertEqual(receipt["public"]["article_sha256"], hashlib.sha256(
                (result["release_path"] / "stories" / "story" / "index.html").read_bytes()).hexdigest())
            self.assertEqual(self._activate_count(), 1)

    def test_receipt_retry_reuses_timestamp_after_record_update_interruption(self):
        from gazette.publish import _finish_receipt
        from gazette.records import create_newsroom

        create_newsroom(self.newsroom)
        intent_ref = "publications/action-retry/intent.json"
        intent_path = self.newsroom / intent_ref
        intent_path.parent.mkdir(parents=True)
        intent_path.write_text('{"action_id":"action-retry"}\n', encoding="utf-8")
        common = {
            "schema_version": 1, "action_id": "action-retry", "release_id": "release-retry",
            "manifest_sha256": "manifest", "target": {"current": "release-retry"},
            "public": {"article_sha256": "article", "manifest_sha256": "manifest"},
        }
        readbacks = [
            common | {"verified_at": "2026-09-23T10:00:00+00:00"},
            common | {"verified_at": "2026-09-23T10:01:00+00:00"},
        ]
        with patch("gazette.publish._readback", side_effect=readbacks), patch(
            "gazette.publish._update_publication", side_effect=[RuntimeError("interrupted"), {}],
        ):
            with self.assertRaisesRegex(RuntimeError, "interrupted"):
                _finish_receipt(
                    self._config("https://gazette.example.invalid"),
                    {"action_id": "action-retry"}, {}, common["target"], intent_ref,
                )
            result = _finish_receipt(
                self._config("https://gazette.example.invalid"),
                {"action_id": "action-retry"}, {}, common["target"], intent_ref,
            )

        receipt = json.loads((self.newsroom / result["receipt_ref"]).read_bytes())
        self.assertEqual(receipt["verified_at"], "2026-09-23T10:00:00+00:00")
        self.assertEqual(receipt["intent"], {
            "ref": intent_ref, "sha256": hashlib.sha256(intent_path.read_bytes()).hexdigest(),
        })

    def test_repeat_delivered_release_does_not_rerender_after_styles_change(self):
        from gazette.publish import publish_selected
        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            first = self._run(publish_selected, self._config(server.url), environment=environment)
            with patch("gazette.publish.render_files", side_effect=AssertionError("must reuse delivered bytes")):
                repeated = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(repeated["release_id"], first["release_id"])
            self.assertEqual(self._activate_count(), 1)

    def test_prior_manifest_must_match_verified_receipt(self):
        from gazette.publish import prepare_publication, PublicationError
        self._selected_newsroom()
        self._record_verified_delivery()
        manifest = self.newsroom / "publications/action-old-release/release/release.json"
        value = json.loads(manifest.read_bytes())
        value["unexpected"] = "changed manifest"
        manifest.write_text(json.dumps(value))
        with self.assertRaisesRegex(PublicationError, "receipt"):
            self._run(prepare_publication, self._config("https://gazette.example.invalid"))

    def test_changed_predecessor_is_refused_without_switching(self):
        from gazette.publish import publish_selected

        self._selected_newsroom()
        self._record_verified_delivery()
        forced = self._ops_release("unexpected-release", {"index.html": b"unexpected\n"})
        forced_path = self.root / "forced.tar"
        forced_path.write_bytes(forced)
        environment = self.environment | {
            "GAZETTE_TEST_SSH_MODE": "replace-before-activate",
            "GAZETTE_TEST_FORCED_ID": "unexpected-release",
            "GAZETTE_TEST_FORCED_PREVIOUS": "old-release",
            "GAZETTE_TEST_FORCED_ARCHIVE": str(forced_path),
        }
        result = self._run(publish_selected, self._config("https://gazette.example.invalid"), environment=environment)
        self.assertEqual(result["status"], "blocked")
        self.assertEqual((self.target / "current").resolve().name, "unexpected-release")

    def test_interruption_after_switch_is_reconciled_without_another_upload(self):
        from gazette.publish import publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            server.block_article.clear()
            code = """\
from pathlib import Path
from gazette.config import Config, PublicationConfig
from gazette.publish import publish_selected
config = Config(seed_url='https://seed.invalid', node_id='z6fixture', rad_home=Path(__import__('sys').argv[1]),
                public_key='z6fixture', alias='Gazette', newsroom=Path(__import__('sys').argv[2]),
                publication=PublicationConfig(public_base_url=__import__('sys').argv[3], ssh_destination='fixture-target',
                                                release_root=Path(__import__('sys').argv[4]), publish_operation=Path(__import__('sys').argv[5])))
publish_selected(config)
"""
            child = subprocess.Popen([
                sys.executable, "-c", code, str(self.root), str(self.newsroom), server.url,
                str(self.target), str(OPS_PUBLISH),
            ], cwd=ROOT, env=environment, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            deadline = time.monotonic() + 10
            while not (self.target / "current").exists() and time.monotonic() < deadline:
                time.sleep(0.02)
            self.assertTrue((self.target / "current").exists())
            self.assertTrue(server.article_requested.wait(timeout=10))
            child.kill()
            child.communicate(timeout=10)
            server.block_article.set()
            result = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(result["status"], "delivered")
            self.assertEqual(self._activate_count(), 1)

    def test_rerun_after_readback_failure_completes_receipt_without_uploading_again(self):
        from gazette.publish import publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            server.fail_article = True
            first = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(first["status"], "uncertain")
            self.assertEqual(self._activate_count(), 1)
            server.fail_article = False
            second = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(second["status"], "delivered", second)
            self.assertEqual(self._activate_count(), 1)

    def test_repeated_unverifiable_current_release_becomes_blocked(self):
        # Break caught: treating repeated inability to verify served bytes as a safe retry.
        from gazette.publish import publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            server.fail_article = True
            first = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(first["status"], "uncertain")
            second = self._run(publish_selected, self._config(server.url), environment=environment)
            self.assertEqual(second["status"], "blocked")
            self.assertEqual(self._activate_count(), 1)

    def test_outstanding_target_lock_is_reported_without_racing(self):
        from gazette.publish import publish_selected

        self._selected_newsroom()
        holder = subprocess.Popen([
            sys.executable, "-c",
            "import fcntl, os, sys, time; fd=os.open(sys.argv[1], os.O_RDONLY); fcntl.flock(fd, fcntl.LOCK_EX); print('locked', flush=True); time.sleep(20)",
            str(self.target),
        ], stdout=subprocess.PIPE, text=True)
        try:
            self.assertEqual(holder.stdout.readline().strip(), "locked")
            result = self._run(publish_selected, self._config("https://gazette.example.invalid"))
            self.assertEqual(result["status"], "in-flight")
            self.assertFalse((self.target / "current").exists())
            self.assertEqual(self._activate_count(), 0)
        finally:
            holder.terminate()
            holder.wait(timeout=5)
            holder.stdout.close()

    def test_unexpected_target_release_stays_blocked_and_unresolved(self):
        from gazette.publish import PublicationError, prepare_publication, publish_selected

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            prepared = self._run(prepare_publication, self._config(server.url), environment=environment)
            self._activate_ops(prepared["release_id"], {
                "index.html": b"wrong release\n",
            }, "--expect-none")
            with self.assertRaisesRegex(PublicationError, "empty verified target"):
                self._run(publish_selected, self._config(server.url), environment=environment)

    def test_local_preview_serves_exact_selected_bytes_and_validated_source_links(self):
        from gazette.publish import prepare_publication

        with LocalHTTPS(self.target, self.root) as source:
            self._selected_newsroom(public_url=source.url + "/source", base_url=source.url)
            prepared = self._run(prepare_publication, self._config(source.url),
                                 environment=self.environment | {"SSL_CERT_FILE": str(source.certificate)})
            with LocalHTTP(prepared["release_path"]) as preview:
                article_url = preview.url + "/stories/story/index.html"
                page = urlopen(article_url, timeout=5).read()
                selected = (self.newsroom / prepared["article_ref"]).read_bytes()
                self.assertIn(b"The retained evidence is bounded.", page)
                self.assertEqual(hashlib.sha256(selected).hexdigest(), prepared["article_sha256"])
                links = _Links()
                links.feed(page.decode("utf-8"))
                self.assertIn(source.url + "/source", links.hrefs)
                context = ssl.create_default_context(cafile=str(source.certificate))
                self.assertEqual(urlopen(source.url + "/source", timeout=5, context=context).read(), b"public source\n")

    def test_settled_approved_cycle_delivers_through_the_publisher(self):
        # Break caught: treating an accepted editorial receipt as publication without delivery.
        from gazette.cycle import run_editorial_cycle
        from gazette.records import read_record

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            environment = self.environment | {"SSL_CERT_FILE": str(server.certificate)}
            status = self._run(run_editorial_cycle, self._config(server.url), "cycle", environment=environment)
            self.assertEqual(status, 0)
            self.assertEqual(read_record(self.newsroom)["publication"]["status"], "delivered")

    def test_fresh_editorial_approval_releases_the_lock_before_publication(self):
        from gazette.cycle import run_editorial_cycle
        from gazette.records import read_record, replace_record

        with LocalHTTPS(self.target, self.root) as server:
            self._selected_newsroom(public_url=server.url + "/source", base_url=server.url)
            record = read_record(self.newsroom)
            record['stage'] = 'disposing'
            record['editorial_contract'] = 8
            record['baseline_ref'] = 'baselines/existing.json'
            (self.newsroom / record['baseline_ref']).write_text('{}')
            approved = record.pop('editorial_outcome')
            replace_record(self.newsroom, record, record['revision'])
            from dataclasses import replace
            from tests.support.catalog import agents_config, write_catalog

            catalog = write_catalog(self.root / 'agent-types.toml')
            (self.bin / 'codex').write_text('#!/bin/sh\nexit 1\n')
            (self.bin / 'codex').chmod(0o755)
            config = replace(self._config(server.url), agents=agents_config(catalog))

            def approve(config, record, stage, **_launch):
                record['stage'] = 'settled'
                record['editorial_outcome'] = approved
                replace_record(config.newsroom, record, record['revision'])
                return read_record(config.newsroom)

            with patch('gazette.cycle.execute_stage', side_effect=approve):
                status = self._run(run_editorial_cycle, config, 'cycle',
                                   environment=self.environment | {'SSL_CERT_FILE': str(server.certificate)})
            self.assertEqual(status, 0)
            self.assertEqual(read_record(self.newsroom)['publication']['status'], 'delivered')


if __name__ == "__main__":
    unittest.main()
