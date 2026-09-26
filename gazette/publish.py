"""Immutable release construction and conditional, read-back delivery."""

from __future__ import annotations

from datetime import date, datetime, timezone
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
from contextlib import nullcontext
from urllib.error import HTTPError, URLError
from urllib.parse import urljoin
from urllib.request import urlopen

from .records import (canonical_json_bytes, newsroom_lock, read_record,
                      replace_record, sha256_bytes, write_immutable_artifact, write_immutable_json)


class PublicationError(RuntimeError):
    pass


class ReadbackMismatch(PublicationError):
    pass


_IDENTIFIER = re.compile(r"[a-z0-9][a-z0-9-]{0,127}\Z")
_STORY_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")
_STORY_PAGE = re.compile(r"stories/[^/]+/index\.html")
_BYLINE = "<p>By Gazette</p>"
_PUBLISHED = re.compile(r'<time datetime="(\d{4}-\d{2}-\d{2})">')


def _sha256(value: bytes) -> str:
    return sha256_bytes(value)


def _relative(value: object, where: str) -> PurePosixPath:
    if not isinstance(value, str) or not value:
        raise PublicationError(f"{where} must be a non-empty relative path")
    path = PurePosixPath(value)
    if path.is_absolute() or any(part in {"", ".", ".."} for part in path.parts):
        raise PublicationError(f"{where} must be a safe relative path")
    return path


def _pair(newsroom: Path, reference: str, where: str) -> dict:
    path = newsroom.joinpath(*_relative(reference, where).parts)
    if path.is_symlink() or not path.is_file():
        raise PublicationError(f"{where} is not a regular retained artifact")
    return {"ref": reference, "sha256": _sha256(path.read_bytes())}


def _publication_config(config):
    publication = getattr(config, "publication", None)
    if publication is None:
        raise PublicationError("a strict [publication] configuration is required for delivery")
    return publication


def stage_candidate(newsroom: Path, key: str, story_id: str, article_path: Path,
                    rendered: Path, source_refs: list[str], *, correction: bool = False,
                    notice: str | None = None) -> str:
    """Persist an editor-selected page outside working storage before delivery."""
    if not _IDENTIFIER.fullmatch(key) or not _STORY_ID.fullmatch(story_id):
        raise PublicationError("publication candidate key or story ID is invalid")
    newsroom, rendered = Path(newsroom), Path(rendered)
    base = f"publications/candidates/{key}"
    article_bytes = Path(article_path).read_bytes()
    rendered_article = rendered / "article.json"
    if rendered_article.is_symlink() or not rendered_article.is_file() or rendered_article.read_bytes() != article_bytes:
        raise PublicationError("rendered candidate does not contain the selected article")
    article_ref = write_immutable_artifact(newsroom, f"{base}/article.json", article_bytes)
    files = {}
    for path in sorted(rendered.rglob("*")):
        if path.is_dir() and not path.is_symlink():
            continue
        if path.is_symlink() or not path.is_file():
            raise PublicationError("rendered candidate contains a non-regular file")
        relative = path.relative_to(rendered).as_posix()
        if relative == "article.json":
            continue
        _relative(relative, "rendered candidate file")
        reference = write_immutable_artifact(newsroom, f"{base}/page/{relative}", path.read_bytes())
        files[relative] = _pair(newsroom, reference, "rendered candidate file")
    public_article = f"stories/{story_id}/index.html"
    if public_article not in files or len([name for name in files if name.startswith("site-")]) != 1:
        raise PublicationError("rendered candidate lacks its story page or stylesheet")
    for reference in source_refs:
        _pair(newsroom, reference, "held source")
    meta = {"key": key, "story_id": story_id, "article": _pair(newsroom, article_ref, "candidate article"),
            "article_path": public_article, "files": files, "sources": list(source_refs),
            "correction": bool(correction), "notice": notice}
    return write_immutable_json(newsroom, f"{base}/candidate.json", meta)


def _selection(newsroom: Path) -> dict:
    record = read_record(newsroom)
    reference = record.get("selection_ref")
    if not isinstance(reference, str):
        raise PublicationError("there is no selected page to publish")
    pair = _pair(newsroom, reference, "publication selection")
    try:
        value = json.loads((newsroom / reference).read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise PublicationError("publication selection is unreadable") from exc
    if not isinstance(value, dict) or not _STORY_ID.fullmatch(value.get("story_id", "")):
        raise PublicationError("publication selection has an invalid shape")
    article = value.get("article")
    if not isinstance(article, dict) or article != _pair(newsroom, article.get("ref"), "selected article"):
        raise PublicationError("publication selection article changed")
    files = value.get("files")
    if not isinstance(files, dict) or not files:
        raise PublicationError("publication selection has no page files")
    selected_files = {}
    for name, file_pair in files.items():
        _relative(name, "selected page path")
        if not isinstance(file_pair, dict) or file_pair != _pair(newsroom, file_pair.get("ref"), "selected page file"):
            raise PublicationError("publication selection page file changed")
        selected_files[name] = (newsroom / file_pair["ref"]).read_bytes()
    for source in value.get("sources", []):
        _pair(newsroom, source, "selected held source")
    return {"record": record, "selection_ref": reference, "selection": value,
            "selection_sha256": pair["sha256"], "files": selected_files}


def _release_tree(path: Path) -> dict[str, bytes]:
    result = {}
    if not path.is_dir() or path.is_symlink():
        return result
    for item in path.rglob("*"):
        if item.is_dir() and not item.is_symlink():
            continue
        if item.is_symlink() or not item.is_file():
            return {}
        result[item.relative_to(path).as_posix()] = item.read_bytes()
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
        for name, payload in files.items():
            target = stage.joinpath(*_relative(name, "release file").parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("xb") as handle:
                handle.write(payload)
                handle.flush()
                os.fsync(handle.fileno())
        os.replace(stage, release)
    finally:
        if stage.exists():
            shutil.rmtree(stage, ignore_errors=True)
    return release


class _Excerpt(HTMLParser):
    def __init__(self):
        super().__init__()
        self.title = []
        self.standfirst = []
        self.inside = None
        self.published = None
    def handle_starttag(self, tag, attrs):
        if tag == "time" and self.published is None:
            self.published = dict(attrs).get("datetime")
        classes = (dict(attrs).get("class") or "").split()
        if tag == "h1":
            self.inside = "title"
        elif tag == "p" and "standfirst" in classes:
            self.inside = "standfirst"
    def handle_endtag(self, tag):
        if tag in {"h1", "p"}:
            self.inside = None
    def handle_data(self, data):
        if self.inside:
            getattr(self, self.inside).append(data)


class _Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.urls = []
    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if tag == "a" and values.get("class") == "source" and values.get("href"):
            self.urls.append(values["href"])


def _stories(files: dict[str, bytes]) -> list[dict]:
    stories = []
    for path, payload in sorted(files.items()):
        if not _STORY_PAGE.fullmatch(path):
            continue
        parser = _Excerpt()
        try:
            parser.feed(payload.decode())
        except UnicodeDecodeError as exc:
            raise PublicationError("preserved story is not UTF-8") from exc
        title = "".join(parser.title).strip()
        standfirst = "".join(parser.standfirst).strip()
        if not title or not standfirst:
            raise PublicationError("story has no homepage excerpt")
        if not parser.published:
            raise PublicationError("story has no publication date")
        stories.append({"path": path, "title": title, "standfirst": standfirst,
                        "published": parser.published})
    return sorted(stories, key=lambda story: story["published"], reverse=True)


def _home(stories: list[dict], stylesheet: str) -> bytes:
    entries = "".join(f'<article><h2>{escape(story["title"])}</h2><p>{escape(story["standfirst"])}</p>'
                      f'<p><a href="/{escape(story["path"], quote=True)}">Read full story</a></p></article>'
                      for story in stories)
    return (f'<!doctype html>\n<html lang="en"><head><meta charset="utf-8"><meta name="viewport" '
            f'content="width=device-width, initial-scale=1"><title>Gazette</title><link rel="stylesheet" '
            f'href="/{escape(stylesheet, quote=True)}"></head><body><main><h1>Gazette</h1>{entries}'
            f'</main></body></html>\n').encode()


def _feed(stories: list[dict], public_base_url: str) -> bytes:
    base = public_base_url.rstrip("/") + "/"
    return canonical_json_bytes({"stories": [
        {"title": story["title"], "standfirst": story["standfirst"],
         "url": urljoin(base, story["path"].removesuffix("index.html")),
         "published": story["published"]}
        for story in stories]})


def _today() -> str:
    return datetime.now(timezone.utc).date().isoformat()


def _published_in(page: bytes | None) -> str | None:
    if page is None:
        return None
    match = _PUBLISHED.search(page.decode("utf-8", "replace"))
    return match.group(1) if match else None


def _dated(page: bytes, published: str) -> bytes:
    if _published_in(page) is not None:
        return page
    text = page.decode()
    if text.count(_BYLINE) != 1:
        raise PublicationError("story page has no byline to date")
    day = date.fromisoformat(published)
    stamp = f'<time datetime="{published}">{day.day} {day:%B %Y}</time>'
    return text.replace(_BYLINE, f"<p>By Gazette · {stamp}</p>").encode()


def _first_deliveries(newsroom: Path) -> dict[str, str]:
    first: dict[str, str] = {}
    for receipt_path in sorted((newsroom / "publications").glob("*/receipt.json")):
        try:
            receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
            manifest = json.loads((receipt_path.parent / "release" / "release.json").read_text(encoding="utf-8"))
            verified = datetime.fromisoformat(receipt["verified_at"]).astimezone(timezone.utc).date().isoformat()
            names = list(manifest["files"])
        except (OSError, ValueError, KeyError, TypeError) as exc:
            raise PublicationError(f"delivery receipt {receipt_path.parent.name} cannot date its stories") from exc
        for name in names:
            if _STORY_PAGE.fullmatch(name) and (name not in first or verified < first[name]):
                first[name] = verified
    return first


def _date_stories(newsroom: Path, action_id: str, article_path: str,
                  previous: dict[str, bytes], files: dict[str, bytes]) -> dict[str, bytes]:
    prepared_before = _release_tree(newsroom / "publications" / action_id / "release")
    first_deliveries = None
    dated = dict(files)
    for name, page in files.items():
        if not _STORY_PAGE.fullmatch(name):
            continue
        published = (_published_in(page) or _published_in(previous.get(name))
                     or _published_in(prepared_before.get(name)))
        if published is None:
            if first_deliveries is None:
                first_deliveries = _first_deliveries(newsroom)
            published = first_deliveries.get(name)
        if published is None:
            if name != article_path:
                raise PublicationError(f"delivered story {name} has no known first delivery")
            published = _today()
        dated[name] = _dated(page, published)
    return dated


def _receipt_delivery(newsroom: Path, record: dict) -> dict | None:
    reference = record.get("delivery_ref")
    if not isinstance(reference, str):
        return None
    receipt_pair = _pair(newsroom, reference, "latest delivery receipt")
    receipt = json.loads((newsroom / reference).read_text(encoding="utf-8"))
    release_id, action_id = receipt.get("release_id"), receipt.get("action_id")
    if not _IDENTIFIER.fullmatch(release_id or "") or not _IDENTIFIER.fullmatch(action_id or ""):
        raise PublicationError("latest delivery receipt is invalid")
    release = newsroom / "publications" / action_id / "release"
    files = _release_tree(release)
    if not files or "release.json" not in files:
        raise PublicationError("latest local release is missing")
    manifest = json.loads(files["release.json"])
    if manifest.get("release_id") != release_id or receipt.get("manifest_sha256") != _sha256(files["release.json"]):
        raise PublicationError("latest delivery receipt disagrees with its release")
    declared = manifest.get("files")
    if (not isinstance(declared, dict) or set(files) != set(declared) | {"release.json"}
            or any(not isinstance(digest, str) or _sha256(files.get(name, b"")) != digest
                   for name, digest in declared.items())):
        raise PublicationError("latest local release bytes differ from its manifest")
    return {"receipt_ref": reference, "receipt_pair": receipt_pair, "receipt": receipt,
            "release_id": release_id, "release_path": release, "files": files, "manifest": manifest}


def prepare_publication(config) -> dict:
    newsroom = Path(config.newsroom)
    publication = _publication_config(config)
    selected = _selection(newsroom)
    predecessor = _receipt_delivery(newsroom, selected["record"])
    previous = {} if predecessor is None else predecessor["files"]
    carried = {name: payload for name, payload in previous.items()
               if name not in {"index.html", "feed.json", "release.json"}}
    article_path = selected["selection"]["article_path"]
    for name, payload in selected["files"].items():
        if name in carried and name != article_path and carried[name] != payload:
            raise PublicationError("new page collides with preserved delivered content")
        carried[name] = payload
    stylesheets = [name for name in selected["files"] if re.fullmatch(r"site-[0-9a-f]{64}\.css", name)]
    if len(stylesheets) != 1:
        raise PublicationError("selected page lacks exactly one stylesheet")
    action_id = "action-" + _sha256(canonical_json_bytes({
        "selection": selected["selection_sha256"], "target": {
            "public_base_url": publication.public_base_url, "ssh_destination": publication.ssh_destination,
            "release_root": str(publication.release_root)},
        "predecessor": predecessor["release_id"] if predecessor else None}))
    carried = _date_stories(newsroom, action_id, article_path, previous, carried)
    stories = _stories(carried)
    content = carried | {"index.html": _home(stories, stylesheets[0]),
                         "feed.json": _feed(stories, publication.public_base_url)}
    hashes = {name: _sha256(payload) for name, payload in sorted(content.items())}
    release_id = "release-" + _sha256(canonical_json_bytes({"selection": selected["selection_sha256"], "files": hashes}))
    manifest = {"release_id": release_id, "article": article_path, "files": hashes}
    if predecessor:
        manifest["previous_release"] = predecessor["release_id"]
    manifest_bytes = canonical_json_bytes(manifest)
    release = _write_release(newsroom, action_id, content | {"release.json": manifest_bytes})
    parser = _Links()
    parser.feed(content[article_path].decode())
    return selected | {"action_id": action_id, "release_id": release_id, "article_path": article_path,
                       "source_urls": parser.urls, "files_hashes": hashes, "manifest": manifest,
                       "manifest_bytes": manifest_bytes, "manifest_sha256": _sha256(manifest_bytes),
                       "release_path": release, "predecessor": predecessor}


def _archive(prepared: dict) -> bytes:
    files = _release_tree(prepared["release_path"])
    if files.get("release.json") != prepared["manifest_bytes"]:
        raise PublicationError("local release differs from its prepared manifest")
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w") as archive:
        for name, payload in sorted(files.items()):
            entry = tarfile.TarInfo(name)
            entry.size = len(payload)
            entry.mode = 0o644
            entry.mtime = 0
            entry.uid = entry.gid = 0
            entry.uname = entry.gname = ""
            archive.addfile(entry, io.BytesIO(payload))
    return stream.getvalue()


def _remote(config, arguments: list[str], payload: bytes | None = None) -> tuple[int, dict]:
    publication = _publication_config(config)
    try:
        completed = subprocess.run(["ssh", publication.ssh_destination, str(publication.publish_operation), *arguments],
                                   input=b"" if payload is None else payload, capture_output=True, timeout=30)
    except (OSError, subprocess.SubprocessError) as exc:
        raise PublicationError(f"target operation could not be reached: {exc}") from exc
    try:
        report = json.loads(completed.stdout.decode())
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PublicationError("target operation did not return its required JSON report") from exc
    if not isinstance(report, dict):
        raise PublicationError("target operation returned a non-object report")
    return completed.returncode, report


def _inspect(config) -> dict:
    code, report = _remote(config, ["inspect", "--root", str(_publication_config(config).release_root)])
    if report.get("in_flight"):
        return {"in_flight": True}
    if code:
        raise PublicationError(f"target inspection failed: {report.get('error', 'unknown error')}")
    if not isinstance(report.get("initialized"), bool) or not isinstance(report.get("releases"), list):
        raise PublicationError("target inspection has an invalid shape")
    current = report.get("current")
    if current is not None and not _IDENTIFIER.fullmatch(current):
        raise PublicationError("target inspection has an invalid current release")
    releases = report["releases"]
    if any(not isinstance(release, str) or not _IDENTIFIER.fullmatch(release)
           for release in releases):
        raise PublicationError("target inspection has an invalid release inventory")
    if len(set(releases)) != len(releases):
        raise PublicationError("target inspection has a duplicate release inventory")
    if current is not None and current not in releases:
        raise PublicationError("target inspection current is absent from its release inventory")
    return {"initialized": report["initialized"], "current": current,
            "releases": sorted(releases)}


def _intent(prepared: dict, config, target: dict) -> dict:
    if not target.get("initialized"):
        raise PublicationError("publication target is not initialized")
    predecessor = prepared.get("predecessor")
    expected = predecessor["release_id"] if predecessor else None
    if expected is None and (target.get("current") is not None or target.get("releases")):
        raise PublicationError("an initial delivery requires an empty verified target")
    if expected is not None and target.get("current") != expected:
        raise PublicationError("target current differs from the last verified delivery")
    publication = _publication_config(config)
    return {"action_id": prepared["action_id"], "release_id": prepared["release_id"],
            "selection": {"ref": prepared["selection_ref"], "sha256": prepared["selection_sha256"]},
            "article_path": prepared["article_path"], "files": prepared["files_hashes"],
            "manifest_sha256": prepared["manifest_sha256"],
            "intended_url": urljoin(publication.public_base_url + "/", prepared["article_path"]),
            "expected_current": expected, "predecessor_receipt_ref": predecessor["receipt_ref"] if predecessor else None,
            "target": {"ssh_destination": publication.ssh_destination, "release_root": str(publication.release_root)}}


def _intent_matches(intent: object, prepared: dict) -> bool:
    return isinstance(intent, dict) and all((intent.get("action_id") == prepared["action_id"],
        intent.get("release_id") == prepared["release_id"], intent.get("files") == prepared["files_hashes"],
        intent.get("manifest_sha256") == prepared["manifest_sha256"],
        intent.get("selection") == {"ref": prepared["selection_ref"], "sha256": prepared["selection_sha256"]},
        intent.get("expected_current") == (prepared["predecessor"]["release_id"] if prepared["predecessor"] else None)))


def _update(newsroom: Path, record: dict, **values) -> dict:
    replacement = dict(record)
    publication = dict(replacement.get("publication") or {})
    publication.update(values)
    replacement["publication"] = publication
    if publication.get("receipt_ref"):
        replacement["delivery_ref"] = publication["receipt_ref"]
    replace_record(newsroom, replacement, record["revision"])
    return read_record(newsroom)


def _readback(config, prepared: dict, target: dict) -> dict:
    base = _publication_config(config).public_base_url + "/"
    try:
        context = ssl.create_default_context()
        public = {}
        for name, digest in prepared["files_hashes"].items():
            payload = urlopen(urljoin(base, name), timeout=10, context=context).read()
            if _sha256(payload) != digest:
                raise ReadbackMismatch(f"public release content differs at {name}")
            public[name] = payload
        manifest_bytes = urlopen(urljoin(base, "release.json"), timeout=10, context=context).read()
    except HTTPError as exc:
        exc.close()
        if exc.code == 404:
            raise ReadbackMismatch("public release is missing selected content") from exc
        raise PublicationError(f"public readback failed: {exc}") from exc
    except (URLError, OSError) as exc:
        raise PublicationError(f"public readback failed: {exc}") from exc
    if manifest_bytes != prepared["manifest_bytes"]:
        raise ReadbackMismatch("public manifest differs")
    parser = _Links()
    parser.feed(public[prepared["article_path"]].decode())
    if parser.urls != prepared["source_urls"]:
        raise ReadbackMismatch("public source links differ")
    return {"action_id": prepared["action_id"], "release_id": prepared["release_id"],
            "manifest_sha256": prepared["manifest_sha256"],
            "target": _receipt_target(target),
            "verified_at": datetime.now(timezone.utc).isoformat(),
            "public": {"article_url": urljoin(base, prepared["article_path"]),
                       "article_sha256": prepared["files_hashes"][prepared["article_path"]],
                       "manifest_url": urljoin(base, "release.json"),
                       "manifest_sha256": prepared["manifest_sha256"], "source_urls": parser.urls}}


def _receipt_target(target: dict) -> dict:
    return {"initialized": target.get("initialized"), "current": target.get("current")}


def _finish(config, prepared: dict, record: dict, target: dict, intent_ref: str) -> dict:
    receipt = _readback(config, prepared, target)
    receipt["target"] = _receipt_target(target)
    receipt_ref = f"publications/{prepared['action_id']}/receipt.json"
    receipt["intent"] = _pair(Path(config.newsroom), intent_ref, "publication intent")
    receipt_path = Path(config.newsroom) / receipt_ref
    if receipt_path.is_file() and not receipt_path.is_symlink():
        try:
            existing = json.loads(receipt_path.read_text())
        except (OSError, ValueError):
            existing = None
        if isinstance(existing, dict):
            stored = dict(existing)
            candidate = dict(receipt)
            stored.pop("verified_at", None)
            candidate.pop("verified_at", None)
            if stored == candidate and isinstance(existing.get("verified_at"), str):
                receipt["verified_at"] = existing["verified_at"]
    write_immutable_json(config.newsroom, receipt_ref, receipt)
    _update(Path(config.newsroom), record, action_id=prepared["action_id"], status="delivered",
            intent_ref=intent_ref, receipt_ref=receipt_ref)
    return prepared | {"status": "delivered", "intent_ref": intent_ref, "receipt_ref": receipt_ref}


def _blocked(newsroom: Path, record: dict, prepared: dict, intent_ref: str, reason: str) -> dict:
    _update(newsroom, record, action_id=prepared["action_id"], status="blocked", intent_ref=intent_ref, reason=reason)
    return prepared | {"status": "blocked", "intent_ref": intent_ref, "reason": reason}


def _reconcile_delivered(config, selected: dict, record: dict, saved: dict) -> dict:
    newsroom = Path(config.newsroom)
    delivery = _receipt_delivery(newsroom, record)
    if delivery is None or saved.get("receipt_ref") != delivery["receipt_ref"]:
        raise PublicationError("delivered publication is missing its verified receipt")
    intent_ref = saved.get("intent_ref")
    if not isinstance(intent_ref, str):
        raise PublicationError("delivered publication is missing its retained intent")
    try:
        intent = json.loads((newsroom / intent_ref).read_text())
    except (OSError, ValueError) as exc:
        raise PublicationError("delivered publication intent cannot be read") from exc
    selection_pair = {"ref": selected["selection_ref"], "sha256": selected["selection_sha256"]}
    if intent.get("selection") != selection_pair:
        raise PublicationError("a fresh selection must clear its prior delivered publication")
    manifest = delivery["manifest"]
    manifest_bytes = delivery["files"]["release.json"]
    article_path = manifest.get("article")
    parser = _Links()
    parser.feed(delivery["files"][article_path].decode())
    prepared = selected | {"action_id": saved["action_id"], "release_id": delivery["release_id"],
        "article_path": article_path, "source_urls": parser.urls, "files_hashes": manifest["files"],
        "manifest": manifest, "manifest_bytes": manifest_bytes,
        "manifest_sha256": _sha256(manifest_bytes), "release_path": delivery["release_path"],
        "predecessor": None}
    target = _inspect(config)
    if target.get("in_flight"):
        return prepared | {"status": "in-flight", "intent_ref": intent_ref}
    if target.get("current") != delivery["release_id"]:
        raise PublicationError("target current differs from the last verified delivery")
    _readback(config, prepared, target)
    return prepared | {"status": "delivered", "intent_ref": intent_ref,
                       "receipt_ref": delivery["receipt_ref"]}


def publish_selected(config, *, _locked: bool = False) -> dict:
    """Deliver or reconcile one exact selection, never blind-retrying activation."""
    newsroom = Path(config.newsroom)
    with (nullcontext() if _locked else newsroom_lock(newsroom)):
        selected = _selection(newsroom)
        record = selected["record"]
        saved = record.get("publication") or {}
        if saved.get("status") == "delivered":
            return _reconcile_delivered(config, selected, record, saved)
        prepared = prepare_publication(config)
        record = read_record(newsroom)
        saved = record.get("publication") or {}
        intent_ref = f"publications/{prepared['action_id']}/intent.json"
        if saved and saved.get("action_id") not in {None, prepared["action_id"]}:
            raise PublicationError("another publication action is unresolved")
        if isinstance(saved.get("intent_ref"), str):
            intent_ref = saved["intent_ref"]
            try:
                intent = json.loads((newsroom / intent_ref).read_text())
            except (OSError, ValueError) as exc:
                raise PublicationError("saved publication intent cannot be read") from exc
            if not _intent_matches(intent, prepared):
                raise PublicationError("saved intent differs from selected release")
        else:
            target = _inspect(config)
            if target.get("in_flight"):
                return prepared | {"status": "in-flight"}
            intent = _intent(prepared, config, target)
            write_immutable_json(newsroom, intent_ref, intent)
            record = _update(newsroom, record, action_id=prepared["action_id"], status="pending", intent_ref=intent_ref)
        target = _inspect(config)
        if target.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        expected = intent.get("expected_current")
        if saved.get("status") == "blocked":
            if target.get("current") != prepared["release_id"]:
                return prepared | {"status": "blocked", "intent_ref": intent_ref,
                                   "reason": saved.get("reason")}
            try:
                return _finish(config, prepared, record, target, intent_ref)
            except (ReadbackMismatch, PublicationError) as exc:
                return _blocked(newsroom, record, prepared, intent_ref, str(exc))
        if target.get("current") == prepared["release_id"]:
            try:
                return _finish(config, prepared, record, target, intent_ref)
            except ReadbackMismatch as exc:
                return _blocked(newsroom, record, prepared, intent_ref, str(exc))
            except PublicationError as exc:
                if saved.get("status") == "uncertain":
                    return _blocked(newsroom, record, prepared, intent_ref, f"target remains unverifiable: {exc}")
                _update(newsroom, record, action_id=prepared["action_id"], status="uncertain",
                        intent_ref=intent_ref, reason=str(exc))
                return prepared | {"status": "uncertain", "intent_ref": intent_ref, "reason": str(exc)}
        if target.get("current") != expected:
            return _blocked(newsroom, record, prepared, intent_ref, "target current differs from recorded predecessor")
        arguments = ["activate", "--root", str(_publication_config(config).release_root),
                     "--release-id", prepared["release_id"]]
        arguments += ["--expect-none"] if expected is None else ["--expect-current", expected]
        code, activation = _remote(config, arguments, _archive(prepared))
        if activation.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        observed = _inspect(config)
        if observed.get("in_flight"):
            return prepared | {"status": "in-flight", "intent_ref": intent_ref}
        if observed.get("current") == prepared["release_id"]:
            try:
                return _finish(config, prepared, record, observed, intent_ref)
            except ReadbackMismatch as exc:
                return _blocked(newsroom, record, prepared, intent_ref, str(exc))
            except PublicationError as exc:
                _update(newsroom, record, action_id=prepared["action_id"], status="uncertain",
                        intent_ref=intent_ref, reason=str(exc))
                return prepared | {"status": "uncertain", "intent_ref": intent_ref, "reason": str(exc)}
        if observed.get("current") != expected:
            return _blocked(newsroom, record, prepared, intent_ref,
                            str(activation.get("error", "target current changed unexpectedly")))
        if code:
            return prepared | {"status": "pending", "intent_ref": intent_ref}
        raise PublicationError("target activation did not select the release it reported")
