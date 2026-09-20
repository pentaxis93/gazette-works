"""Deterministic local Gazette release preparation and conditional delivery."""

from __future__ import annotations

from html import escape
from html.parser import HTMLParser
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import ssl
import subprocess
import tarfile
import tempfile
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.parse import urljoin, urlsplit
from urllib.request import urlopen

from .editorial import EditorialValidationError, resolve_article_citations
from .records import (RecordConflict, newsroom_lock, read_record, replace_record,
                      sha256_bytes, write_immutable_json)


class PublicationError(RuntimeError):
    """The selected article cannot safely be prepared or reconciled."""


class ReadbackMismatch(PublicationError):
    """The target is reachable but is serving bytes other than this release."""


_IDENTIFIER = re.compile(r"[a-z0-9][a-z0-9-]{0,127}\Z")
_STORY_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")


def _json_compact(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                       allow_nan=False) + "\n").encode("utf-8")


def _sha256(value: bytes) -> str:
    return sha256_bytes(value)


def _text(value: object, where: str) -> str:
    if not isinstance(value, str) or not value:
        raise PublicationError(f"{where} must be non-empty text")
    return value


def _relative(reference: object, where: str) -> PurePosixPath:
    if not isinstance(reference, str) or not reference:
        raise PublicationError(f"{where} must be a non-empty relative path")
    path = PurePosixPath(reference)
    if path.is_absolute() or any(part in ("", ".", "..") for part in path.parts):
        raise PublicationError(f"{where} must be a safe relative path")
    return path


def _article_selection(newsroom: Path) -> dict:
    record = read_record(newsroom)
    outcome = record.get("editorial_outcome")
    if not isinstance(outcome, dict) or outcome.get("kind") != "approved":
        raise PublicationError("only an approved editorial outcome is publishable")
    article_ref = record.get("article_ref")
    if not isinstance(article_ref, str) or outcome.get("article_ref") != article_ref:
        raise PublicationError("the selected article does not match the approved outcome")
    article_path = _relative(article_ref, "selected article")
    if (len(article_path.parts) != 4 or article_path.parts[0] != "stories"
            or article_path.parts[2] != "articles" or not _STORY_ID.fullmatch(article_path.parts[1])):
        raise PublicationError("selected article is not a canonical story article")
    source = newsroom.joinpath(*article_path.parts)
    if not source.is_file() or source.is_symlink():
        raise PublicationError("selected article is not a regular retained artifact")
    article_bytes = source.read_bytes()
    article_digest = _sha256(article_bytes)
    if article_path.name != f"{article_digest}.json":
        raise PublicationError("selected article digest does not match its retained revision")
    try:
        article = json.loads(article_bytes.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PublicationError("selected article is not valid JSON") from exc
    if not isinstance(article, dict):
        raise PublicationError("selected article is not an object")

    dossier_ref = record.get("dossier_ref")
    if not isinstance(dossier_ref, str):
        raise PublicationError("approved article has no selected dossier")
    dossier_path = _relative(dossier_ref, "selected dossier")
    dossier_source = newsroom.joinpath(*dossier_path.parts)
    if not dossier_source.is_file() or dossier_source.is_symlink():
        raise PublicationError("selected dossier is not a regular retained artifact")
    dossier_bytes = dossier_source.read_bytes()
    try:
        dossier = json.loads(dossier_bytes.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PublicationError("selected dossier is not valid JSON") from exc
    if (not isinstance(dossier, dict) or dossier.get("article_ref") != article_ref
            or not isinstance(dossier.get("decision"), dict)
            or dossier["decision"].get("article_ref") != article_ref):
        raise PublicationError("selected dossier does not approve the exact selected article")
    story_id = record.get("active_story")
    if story_id != article_path.parts[1] or not isinstance(story_id, str):
        raise PublicationError("selected article does not match the active story")
    return {
        "record": record, "article_ref": article_ref, "article": article,
        "article_sha256": article_digest, "dossier_ref": dossier_ref,
        "dossier_sha256": _sha256(dossier_bytes), "story_id": story_id,
        "active_cycle": record.get("active_cycle"),
    }


def _public_url(value: object, where: str) -> str:
    url = _text(value, where)
    parsed = urlsplit(url)
    if parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password:
        raise PublicationError(f"{where} is not a validated public HTTPS URL")
    return url


def _escape(value: object, where: str) -> str:
    return escape(_text(value, where), quote=True)


def _render_article(selection: dict, citations: list[dict], public_base_url: str) -> tuple[str, bytes, list[str]]:
    article = selection["article"]
    required = {"title", "standfirst", "paragraphs", "uncertainty", "disclosures", "byline"}
    if not required <= set(article) or article.get("byline") != "Gazette":
        raise PublicationError("selected article has an invalid canonical public shape")
    paragraphs = article["paragraphs"]
    if not isinstance(paragraphs, list) or not paragraphs:
        raise PublicationError("selected article has no paragraphs")
    position = 0
    rendered_paragraphs: list[str] = []
    expected_urls: list[str] = []
    for paragraph_number, paragraph in enumerate(paragraphs, start=1):
        if not isinstance(paragraph, dict) or not isinstance(paragraph.get("citation_refs"), list):
            raise PublicationError("selected article has an invalid paragraph")
        citation_refs = paragraph["citation_refs"]
        if not citation_refs:
            raise PublicationError("selected article paragraph has no citation")
        rendered_citations = []
        for citation_number, citation_ref in enumerate(citation_refs, start=1):
            if position >= len(citations):
                raise PublicationError("citation resolution does not match the selected article")
            resolved = citations[position]
            position += 1
            if resolved.get("citation_ref") != citation_ref or not isinstance(resolved.get("provenance"), dict):
                raise PublicationError("citation resolution does not match the selected article")
            provenance = resolved["provenance"]
            url = _public_url(resolved.get("public_url"), "citation public URL")
            if provenance.get("public_url") != url:
                raise PublicationError("citation provenance differs from its validated public URL")
            expected_urls.append(url)
            rendered_citations.append(
                "<li class=\"citation\"><a class=\"source\" href=\"%s\">Source %d.%d</a> — %s; captured %s; revision %s.</li>"
                % (escape(url, quote=True), paragraph_number, citation_number,
                   _escape(provenance.get("source_object"), "citation source object"),
                   _escape(provenance.get("captured_at"), "citation capture date"),
                   _escape(provenance.get("revision"), "citation revision"))
            )
        rendered_paragraphs.append(
            "<p>%s</p><ol class=\"citations\">%s</ol>"
            % (_escape(paragraph.get("text"), "article paragraph"), "".join(rendered_citations))
        )
    if position != len(citations):
        raise PublicationError("citation resolution contains unrendered citations")
    story_id = selection["story_id"]
    article_path = f"stories/{story_id}/index.html"
    page = """<!doctype html>
<html lang=\"en\">
<head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title} — Gazette</title><link rel=\"stylesheet\" href=\"/site.css\"></head>
<body><header><p><a href=\"/\">Gazette</a> · {identity}</p><p class=\"test-publication\">Public test newspaper · Experimental reporting for reader review</p></header>
<main><article><h1>{title}</h1><p class=\"standfirst\">{standfirst}</p><p>By Gazette</p>{paragraphs}
<section><h2>Uncertainty</h2><p>{uncertainty}</p></section>
<section><h2>Affiliation and disclosure</h2><p>{disclosures}</p></section>
<section><h2>Internal review</h2><p>Gazette's editorial challenge is internal review. It is not independent, external, third-party endorsement.</p></section>
</article></main><footer><p>Published by Gazette.</p></footer></body></html>
""".format(
        title=_escape(article.get("title"), "article title"),
        identity=escape(public_base_url, quote=True),
        standfirst=_escape(article.get("standfirst"), "article standfirst"),
        paragraphs="".join(rendered_paragraphs),
        uncertainty=_escape(article.get("uncertainty"), "article uncertainty"),
        disclosures=_escape(article.get("disclosures"), "article disclosures"),
    )
    return article_path, page.encode("utf-8"), expected_urls


def _render_home(selection: dict, article_path: str) -> bytes:
    article = selection["article"]
    return ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">"
            "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Gazette</title>"
            "<link rel=\"stylesheet\" href=\"/site.css\"></head><body><main><h1>Gazette</h1>"
            "<p class=\"test-publication\">Public test newspaper · Experimental reporting for reader review</p>"
            "<article><h2><a href=\"/%s\">%s</a></h2><p>%s</p></article>"
            "</main></body></html>\n" % (
                escape(article_path, quote=True), _escape(article.get("title"), "article title"),
                _escape(article.get("standfirst"), "article standfirst"),
            )).encode("utf-8")


def _release_tree(path: Path) -> dict[str, bytes]:
    result: dict[str, bytes] = {}
    if not path.is_dir() or path.is_symlink():
        return result
    for entry in path.rglob("*"):
        if entry.is_symlink() or not entry.is_file():
            if entry.is_dir() and not entry.is_symlink():
                continue
            return {}
        result[entry.relative_to(path).as_posix()] = entry.read_bytes()
    return result


def _write_release(newsroom: Path, action_id: str, files: dict[str, bytes]) -> Path:
    action = newsroom / "publications" / action_id
    action.mkdir(parents=True, exist_ok=True)
    release = action / "release"
    if release.exists():
        if _release_tree(release) != files:
            raise PublicationError("local immutable release differs from the selected bytes")
        return release
    stage = Path(tempfile.mkdtemp(prefix=".release-", dir=action))
    try:
        for name, content in files.items():
            relative = _relative(name, "release content path")
            target = stage.joinpath(*relative.parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("xb") as handle:
                handle.write(content)
                handle.flush()
                os.fsync(handle.fileno())
        os.replace(stage, release)
    finally:
        if stage.exists():
            shutil.rmtree(stage, ignore_errors=True)
    return release


def _publication_config(config):
    publication = getattr(config, "publication", None)
    if publication is None:
        raise PublicationError("a strict [publication] configuration is required for delivery")
    return publication


def prepare_publication(config) -> dict:
    """Save a complete deterministic local preview of the exact approved article.

    This does not inspect or mutate a target, and deliberately does not create a
    delivery intent.  It is useful evidence for review before any delivery call.
    """
    publication = _publication_config(config)
    newsroom = Path(config.newsroom)
    try:
        selection = _article_selection(newsroom)
        citations = resolve_article_citations(newsroom, selection["article_ref"])
    except (EditorialValidationError, RecordConflict) as exc:
        raise PublicationError(f"selected article citations cannot be resolved: {exc}") from exc
    article_path, article_bytes, source_urls = _render_article(selection, citations, publication.public_base_url)
    css = Path(__file__).with_name("site.css").read_bytes()
    content = {
        "index.html": _render_home(selection, article_path),
        article_path: article_bytes,
        "site.css": css,
    }
    hashes = {name: _sha256(bytes_) for name, bytes_ in sorted(content.items())}
    release_id = "release-" + _sha256(_json_compact({
        "article_ref": selection["article_ref"], "article_sha256": selection["article_sha256"],
        "files": hashes,
    }))
    if not _IDENTIFIER.fullmatch(release_id):
        raise PublicationError("derived release ID is invalid")
    manifest = {"release_id": release_id, "article": article_path, "files": hashes}
    manifest_bytes = _json_compact(manifest)
    action_id = "action-" + _sha256(_json_compact({
        "article": {"ref": selection["article_ref"], "sha256": selection["article_sha256"]},
        "dossier": {"ref": selection["dossier_ref"], "sha256": selection["dossier_sha256"]},
        "target": {"public_base_url": publication.public_base_url,
                   "ssh_destination": publication.ssh_destination,
                   "release_root": str(publication.release_root)},
    }))
    if not _IDENTIFIER.fullmatch(action_id):
        raise PublicationError("derived action ID is invalid")
    release = _write_release(newsroom, action_id, content | {"release.json": manifest_bytes})
    return {
        "action_id": action_id, "release_id": release_id, "article_ref": selection["article_ref"],
        "article_sha256": selection["article_sha256"], "dossier_ref": selection["dossier_ref"],
        "dossier_sha256": selection["dossier_sha256"], "story_id": selection["story_id"],
        "active_cycle": selection["active_cycle"],
        "article_path": article_path,
        "source_urls": source_urls, "files": hashes, "manifest": manifest,
        "manifest_sha256": _sha256(manifest_bytes), "manifest_bytes": manifest_bytes,
        "release_path": release,
    }


def _revalidate_selection(newsroom: Path, prepared: dict) -> None:
    """Reject a preview whose exact editorial selection is no longer current."""
    try:
        current = _article_selection(newsroom)
    except PublicationError as exc:
        raise PublicationError(f"editorial selection changed before delivery: {exc}") from exc
    for key in ("article_ref", "article_sha256", "dossier_ref", "dossier_sha256", "story_id", "active_cycle"):
        if current.get(key) != prepared.get(key):
            raise PublicationError("editorial selection changed before delivery")


def _archive(prepared: dict) -> bytes:
    entries = _release_tree(prepared["release_path"])
    if entries.get("release.json") != prepared["manifest_bytes"]:
        raise PublicationError("local release is not the prepared manifest and content")
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w") as archive:
        for name, content in sorted(entries.items()):
            _relative(name, "release content path")
            entry = tarfile.TarInfo(name)
            entry.size = len(content)
            entry.mode = 0o644
            entry.mtime = 0
            entry.uid = entry.gid = 0
            entry.uname = entry.gname = ""
            archive.addfile(entry, io.BytesIO(content))
    return stream.getvalue()


def _remote(config, arguments: list[str], payload: bytes | None = None) -> tuple[int, dict]:
    publication = _publication_config(config)
    command = ["ssh", publication.ssh_destination, str(publication.publish_operation), *arguments]
    try:
        # Even inspection travels through the target-side command.  Close stdin
        # explicitly so an interactive invoking terminal cannot hold that read
        # open in an SSH wrapper.
        completed = subprocess.run(command, input=b"" if payload is None else payload,
                                   capture_output=True, timeout=30)
    except (OSError, subprocess.SubprocessError) as exc:
        raise PublicationError(f"target operation could not be reached: {exc}") from exc
    try:
        document = json.loads(completed.stdout.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        detail = completed.stderr.decode("utf-8", errors="replace").strip()
        raise PublicationError(
            "target operation did not return its required JSON report"
            + (f": {detail}" if detail else "")
        ) from exc
    if not isinstance(document, dict):
        raise PublicationError("target operation returned a non-object report")
    return completed.returncode, document


def _inspect(config) -> dict:
    code, report = _remote(config, ["inspect", "--root", str(_publication_config(config).release_root)])
    if report.get("in_flight"):
        return {"in_flight": True}
    if code:
        raise PublicationError(f"target inspection failed: {report.get('error', 'unknown error')}")
    if not isinstance(report.get("initialized"), bool) or not isinstance(report.get("releases"), list):
        raise PublicationError("target inspection has an invalid shape")
    current = report.get("current")
    if current is not None and (not isinstance(current, str) or not _IDENTIFIER.fullmatch(current)):
        raise PublicationError("target inspection has an invalid current release")
    return report


def _intent(prepared: dict, config, target: dict) -> dict:
    if not target.get("initialized"):
        raise PublicationError("publication target is not initialized")
    return {
        "schema_version": 1, "action_id": prepared["action_id"], "release_id": prepared["release_id"],
        "article": {"ref": prepared["article_ref"], "sha256": prepared["article_sha256"]},
        "dossier": {"ref": prepared["dossier_ref"], "sha256": prepared["dossier_sha256"]},
        "article_path": prepared["article_path"], "files": prepared["files"],
        "manifest_sha256": prepared["manifest_sha256"],
        "intended_url": urljoin(_publication_config(config).public_base_url + "/", prepared["article_path"]),
        "expected_target": {"initialized": True, "current": target.get("current")},
        "target": {"ssh_destination": _publication_config(config).ssh_destination,
                   "release_root": str(_publication_config(config).release_root)},
    }


def _intent_matches(intent: object, prepared: dict) -> bool:
    return isinstance(intent, dict) and all((
        intent.get("action_id") == prepared["action_id"],
        intent.get("release_id") == prepared["release_id"],
        intent.get("article") == {"ref": prepared["article_ref"], "sha256": prepared["article_sha256"]},
        intent.get("dossier") == {"ref": prepared["dossier_ref"], "sha256": prepared["dossier_sha256"]},
        intent.get("files") == prepared["files"],
        intent.get("manifest_sha256") == prepared["manifest_sha256"],
    ))


def _update_publication(newsroom: Path, record: dict, **values: object) -> dict:
    publication = dict(record.get("publication") or {})
    publication.update(values)
    replacement = dict(record)
    replacement["publication"] = publication
    if isinstance(publication.get("receipt_ref"), str):
        replacement["delivery_ref"] = publication["receipt_ref"]
    replace_record(newsroom, replacement, record["revision"])
    return read_record(newsroom)


class _Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.urls: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "a":
            values = dict(attrs)
            href = values.get("href")
            if values.get("class") == "source" and href is not None:
                self.urls.append(href)


def _readback(config, prepared: dict, target: dict) -> dict:
    base = _publication_config(config).public_base_url + "/"
    article_url = urljoin(base, prepared["article_path"])
    manifest_url = urljoin(base, "release.json")
    try:
        context = ssl.create_default_context()
        manifest_bytes = urlopen(manifest_url, timeout=10, context=context).read()
        article_bytes = urlopen(article_url, timeout=10, context=context).read()
    except HTTPError as exc:
        exc.close()
        if exc.code == 404:
            raise ReadbackMismatch("public release is missing its selected manifest or article") from exc
        raise PublicationError(f"public readback failed: {exc}") from exc
    except (URLError, OSError) as exc:
        raise PublicationError(f"public readback failed: {exc}") from exc
    if manifest_bytes != prepared["manifest_bytes"]:
        raise ReadbackMismatch("public manifest bytes do not match the selected release")
    local_article = (prepared["release_path"] / prepared["article_path"]).read_bytes()
    if article_bytes != local_article:
        raise ReadbackMismatch("public article bytes do not match the selected release")
    parser = _Links()
    try:
        parser.feed(article_bytes.decode("utf-8"))
    except UnicodeDecodeError as exc:
        raise PublicationError("public article is not UTF-8") from exc
    if parser.urls != prepared["source_urls"]:
        raise ReadbackMismatch("public article source links do not match validated citations")
    return {
        "schema_version": 1, "action_id": prepared["action_id"], "release_id": prepared["release_id"],
        "manifest_sha256": prepared["manifest_sha256"], "target": target,
        "public": {"article_url": article_url, "article_sha256": _sha256(article_bytes),
                   "manifest_url": manifest_url, "manifest_sha256": _sha256(manifest_bytes),
                   "source_urls": parser.urls},
    }


def _finish_receipt(config, prepared: dict, record: dict, target: dict, intent_ref: str) -> dict:
    receipt = _readback(config, prepared, target)
    receipt_ref = f"publications/{prepared['action_id']}/receipt.json"
    write_immutable_json(config.newsroom, receipt_ref, receipt)
    _update_publication(Path(config.newsroom), record, action_id=prepared["action_id"], status="delivered",
                        intent_ref=intent_ref, receipt_ref=receipt_ref)
    return prepared | {"status": "delivered", "intent_ref": intent_ref, "receipt_ref": receipt_ref}


def _blocked(newsroom: Path, record: dict, prepared: dict, intent_ref: str, reason: str) -> dict:
    _update_publication(newsroom, record, action_id=prepared["action_id"], status="blocked",
                        intent_ref=intent_ref, reason=reason)
    return prepared | {"status": "blocked", "intent_ref": intent_ref}


def publish_selected(config) -> dict:
    """Deliver or reconcile one exact approved selection, never blind-retrying it."""
    newsroom = Path(config.newsroom)
    with newsroom_lock(newsroom):
        prepared = prepare_publication(config)
        _revalidate_selection(newsroom, prepared)
        record = read_record(newsroom)
        saved = record.get("publication") or {}
        intent_ref = f"publications/{prepared['action_id']}/intent.json"
        if saved and saved.get("action_id") not in {None, prepared["action_id"]}:
            raise PublicationError("another selected publication action is unresolved")
        if saved.get("status") == "blocked":
            return prepared | {"status": "blocked", "intent_ref": saved.get("intent_ref")}

        if isinstance(saved.get("intent_ref"), str):
            try:
                intent = json.loads((newsroom / saved["intent_ref"]).read_text(encoding="utf-8"))
            except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
                raise PublicationError("saved publication intent cannot be read") from exc
            if not _intent_matches(intent, prepared):
                raise PublicationError("saved publication intent differs from the exact selected release")
            intent_ref = saved["intent_ref"]
        else:
            target = _inspect(config)
            if target.get("in_flight"):
                return prepared | {"status": "in-flight"}
            intent = _intent(prepared, config, target)
            try:
                write_immutable_json(newsroom, intent_ref, intent)
            except RecordConflict as exc:
                raise PublicationError(f"publication intent cannot be retained: {exc}") from exc
            record = _update_publication(newsroom, record, action_id=prepared["action_id"], status="pending",
                                         intent_ref=intent_ref)

        target = _inspect(config)
        if target.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        expected = intent.get("expected_target", {}).get("current")
        if target.get("current") == prepared["release_id"]:
            try:
                return _finish_receipt(config, prepared, record, target, intent_ref)
            except ReadbackMismatch as exc:
                return _blocked(newsroom, record, prepared, intent_ref, str(exc))
            except PublicationError as exc:
                if saved.get("status") == "uncertain":
                    return _blocked(newsroom, record, prepared, intent_ref,
                                    f"target remains unverifiable on reconciliation: {exc}")
                _update_publication(newsroom, record, action_id=prepared["action_id"], status="uncertain",
                                    intent_ref=intent_ref, reason=str(exc))
                return prepared | {"status": "uncertain", "intent_ref": intent_ref, "reason": str(exc)}
        if target.get("current") != expected:
            return _blocked(newsroom, record, prepared, intent_ref, "target current differs from the recorded predecessor")

        activation_arguments = ["activate", "--root", str(_publication_config(config).release_root),
                                "--release-id", prepared["release_id"]]
        activation_arguments.extend(["--expect-none"] if expected is None else ["--expect-current", expected])
        code, activation = _remote(config, activation_arguments, _archive(prepared))
        if activation.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        observed = _inspect(config)
        if observed.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        if observed.get("current") == prepared["release_id"]:
            try:
                return _finish_receipt(config, prepared, record, observed, intent_ref)
            except ReadbackMismatch as exc:
                return _blocked(newsroom, record, prepared, intent_ref, str(exc))
            except PublicationError as exc:
                _update_publication(newsroom, record, action_id=prepared["action_id"], status="uncertain",
                                    intent_ref=intent_ref, reason=str(exc))
                return prepared | {"status": "uncertain", "intent_ref": intent_ref, "reason": str(exc)}
        if observed.get("current") != expected:
            reason = activation.get("error", "target current differs from the recorded predecessor")
            return _blocked(newsroom, record, prepared, intent_ref, str(reason))
        if code:
            return prepared | {"status": "pending", "intent_ref": intent_ref}
        raise PublicationError("target activation did not select the release it reported")
