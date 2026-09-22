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

from .editorial import (EditorialValidationError, associate_preview, preview_manifest,
                        read_retained_png, resolve_article_citations, verified_reader_assessment)
from .records import (RecordConflict, newsroom_lock, read_record, replace_record,
                      sha256_bytes, write_immutable_artifact, write_immutable_json)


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


def _article_selection(newsroom: Path, *, approved: bool = True) -> dict:
    record = read_record(newsroom)
    outcome = record.get("editorial_outcome")
    if approved and (not isinstance(outcome, dict) or outcome.get("kind") != "approved"):
        raise PublicationError("only an approved editorial outcome is publishable")
    article_ref = record.get("article_ref")
    if not isinstance(article_ref, str) or (approved and outcome.get("article_ref") != article_ref):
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
    if not isinstance(dossier, dict) or dossier.get("article_ref") != article_ref:
        raise PublicationError("selected dossier does not approve the exact selected article")
    if approved and (not isinstance(dossier.get("decision"), dict)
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


def _render_article(selection: dict, citations: list[dict], public_base_url: str,
                    stylesheet: str) -> tuple[str, bytes, list[str]]:
    article = selection["article"]
    required = {"title", "standfirst", "uncertainty", "disclosures", "byline"}
    if not required <= set(article) or article.get("byline") != "Gazette":
        raise PublicationError("selected article has an invalid canonical public shape")
    position = 0
    rendered_paragraphs: list[str] = []
    sources: list[dict] = []
    source_numbers: dict[bytes, int] = {}
    def markers(citation_refs, location=None):
        nonlocal position
        if not isinstance(citation_refs, list): raise PublicationError("selected article has invalid citations")
        references = []
        for citation_ref in citation_refs:
            if position >= len(citations):
                raise PublicationError("citation resolution does not match the selected article")
            resolved = citations[position]
            position += 1
            if (resolved.get("citation_ref") != citation_ref or not isinstance(resolved.get("provenance"), dict)
                    or (location is not None and resolved.get("location") != location)):
                raise PublicationError("citation resolution does not match the selected article")
            provenance = resolved["provenance"]
            url = _public_url(resolved.get("public_url"), "citation public URL")
            if provenance.get("public_url") != url:
                raise PublicationError("citation provenance differs from its validated public URL")
            # A source descriptor is only shared when its complete retained
            # provenance is byte-for-byte alike.  Similar-looking sources with a
            # different capture or retained evidence remain separately visible.
            descriptor = _json_compact({"public_url": url, "provenance": provenance})
            number = source_numbers.get(descriptor)
            if number is None:
                number = len(sources) + 1
                source_numbers[descriptor] = number
                sources.append({"number": number, "url": url, "provenance": provenance,
                                "backlinks": []})
            reference_id = f"citation-ref-{number}-{len(sources[number - 1]['backlinks']) + 1}"
            sources[number - 1]["backlinks"].append(reference_id)
            references.append(
                '<sup class="citation-marker"><a href="#citation-%d" id="%s" aria-label="Citation %d">[%d]</a></sup>'
                % (number, reference_id, number, number)
            )
        return "".join(references)

    if article.get("schema_version") == 2:
        body = article.get("body")
        if not isinstance(body, list) or not body: raise PublicationError("selected article has no body")
        for element_index, element in enumerate(body):
            if not isinstance(element, dict): raise PublicationError("invalid body element")
            kind=element.get("type")
            if kind == "paragraph": rendered_paragraphs.append("<p>%s%s</p>" % (_escape(element.get("text"), "article paragraph"), markers(element.get("citation_refs"), {"element":element_index,"part":"paragraph"})))
            elif kind == "heading":
                level=element.get("level")
                if level not in (2,3,4): raise PublicationError("invalid heading level")
                rendered_paragraphs.append("<h%d>%s%s</h%d>" % (level,_escape(element.get("text"),"heading"),markers(element.get("citation_refs"),{"element":element_index,"part":"heading"}),level))
            elif kind == "list":
                tag="ol" if element.get("style") == "ordered" else "ul" if element.get("style") == "unordered" else None
                if not tag or not isinstance(element.get("items"),list): raise PublicationError("invalid list")
                rendered_paragraphs.append("<%s>%s</%s>" % (tag,"".join("<li>%s%s</li>" % (_escape(item.get("text"),"list item"),markers(item.get("citation_refs"),{"element":element_index,"part":"item","item":i})) for i,item in enumerate(element["items"])),tag))
            elif kind == "comparison":
                headers, rows=element.get("headers"),element.get("rows")
                if not isinstance(headers,list) or not isinstance(rows,list): raise PublicationError("invalid comparison")
                head="".join("<th>%s%s</th>" % (_escape(cell.get("text"),"header"),markers(cell.get("citation_refs"),{"element":element_index,"part":"header","cell":i})) for i,cell in enumerate(headers))
                cells="".join("<tr>"+"".join("<td>%s%s</td>" % (_escape(cell.get("text"),"cell"),markers(cell.get("citation_refs"),{"element":element_index,"part":"cell","item":r,"cell":c})) for c,cell in enumerate(row))+"</tr>" for r,row in enumerate(rows))
                rendered_paragraphs.append("<div class=\"comparison\"><table><thead><tr>%s</tr></thead><tbody>%s</tbody></table></div>" % (head,cells))
            elif kind == "figure":
                asset=element.get("asset")
                if not isinstance(asset,dict) or asset.get("media_type") != "image/png": raise PublicationError("invalid figure")
                rendered_paragraphs.append("<figure><img src=\"/%s\" alt=\"%s\"><figcaption>%s%s</figcaption></figure>" % (escape(asset.get("ref"),quote=True),escape(_text(element.get("alt"),"alt"),quote=True),_escape(element.get("caption"),"caption"),markers(element.get("citation_refs"),{"element":element_index,"part":"figure"})))
            else: raise PublicationError("unknown body element")
    else:
      paragraphs = article.get("paragraphs")
      if not isinstance(paragraphs, list) or not paragraphs: raise PublicationError("selected article has no paragraphs")
      for paragraph in paragraphs:
        if not isinstance(paragraph, dict) or not paragraph.get("citation_refs"): raise PublicationError("selected article has an invalid paragraph")
        rendered_paragraphs.append(
            "<p>%s%s</p>" % (_escape(paragraph.get("text"), "article paragraph"), markers(paragraph["citation_refs"]))
        )
    if position != len(citations):
        raise PublicationError("citation resolution contains unrendered citations")
    story_id = selection["story_id"]
    article_path = f"stories/{story_id}/index.html"
    rendered_sources = []
    for source in sources:
        provenance = source["provenance"]
        backlinks = " ".join(
            '<a class="citation-backlink" href="#%s" aria-label="Back to citation %d">↩</a>'
            % (reference, source["number"])
            for reference in source["backlinks"]
        )
        rendered_sources.append(
            '<li class="citation" id="citation-%d"><a class="source" href="%s">[%d] %s</a> %s'
            '<details><summary>Provenance</summary><dl><dt>Captured</dt><dd>%s</dd>'
            '<dt>Revision</dt><dd>%s</dd><dt>Evidence</dt><dd>%s</dd></dl></details></li>'
            % (source["number"], escape(source["url"], quote=True), source["number"],
               _escape(provenance.get("source_object"), "citation source object"), backlinks,
               _escape(provenance.get("captured_at"), "citation capture date"),
               _escape(provenance.get("revision"), "citation revision"),
               _escape(provenance.get("evidence_ref"), "citation evidence reference"))
        )
    kind = article.get("kind")
    if kind is not None and kind not in {"news", "explainer"}:
        raise PublicationError("article kind must be news or explainer")
    intended_reader = article.get("intended_reader")
    if intended_reader is not None and (not isinstance(intended_reader, str) or not intended_reader):
        raise PublicationError("article intended reader must be non-empty text")
    metadata = ""
    if kind is not None:
        metadata += '<p class="article-kind">%s</p>' % escape(kind.title(), quote=True)
    if intended_reader is not None:
        metadata += '<p class="intended-reader">For %s</p>' % _escape(intended_reader, "article intended reader")
    page = """<!doctype html>
<html lang=\"en\">
<head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title} — Gazette</title><link rel=\"stylesheet\" href=\"/{stylesheet}\"></head>
<body><header><p><a href=\"/\">Gazette</a> · {identity}</p><p class=\"test-publication\">Public test newspaper · Experimental reporting for reader review</p></header>
<main><article><h1>{title}</h1>{metadata}<p class=\"standfirst\">{standfirst}</p><p>By Gazette</p>{paragraphs}
<section aria-labelledby=\"sources-heading\"><h2 id=\"sources-heading\">Sources</h2><ol class=\"citations\">{sources}</ol></section>
<section><h2>Uncertainty</h2><p>{uncertainty}</p></section>
<section><h2>Affiliation and disclosure</h2><p>{disclosures}</p></section>
<section><h2>Internal review</h2><p>Gazette's editorial challenge is internal review. It is not independent, external, third-party endorsement.</p></section>
</article></main><footer><p>Published by Gazette.</p></footer></body></html>
""".format(
        title=_escape(article.get("title"), "article title"),
        identity=escape(public_base_url, quote=True),
        stylesheet=escape(stylesheet, quote=True),
        standfirst=_escape(article.get("standfirst"), "article standfirst"),
        metadata=metadata,
        paragraphs="".join(rendered_paragraphs),
        sources="".join(rendered_sources),
        uncertainty=_escape(article.get("uncertainty"), "article uncertainty"),
        disclosures=_escape(article.get("disclosures"), "article disclosures"),
    )
    return article_path, page.encode("utf-8"), [source["url"] for source in sources]


def _render_home(stories: list[dict], stylesheet: str) -> bytes:
    excerpts = []
    for story in stories:
        excerpts.append(
            '<article><h2>%s</h2><p class="summary-label">Summary</p><p>%s</p>'
            '<p><a class="read-full" href="/%s">Read full story<span class="visually-hidden">: %s</span></a></p></article>'
            % (_escape(story["title"], "story title"), _escape(story["standfirst"], "story standfirst"),
               escape(story["path"], quote=True), _escape(story["title"], "story title"))
        )
    return ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">"
            "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Gazette</title>"
            "<link rel=\"stylesheet\" href=\"/%s\"></head><body><main><h1>Gazette</h1>"
            "<p class=\"test-publication\">Public test newspaper · Experimental reporting for reader review</p>"
            "%s</main></body></html>\n" % (escape(stylesheet, quote=True), "".join(excerpts))).encode("utf-8")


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


class _Excerpt(HTMLParser):
    """Read only the two public strings needed to rebuild an archive listing."""

    def __init__(self):
        super().__init__()
        self.title: list[str] = []
        self.standfirst: list[str] = []
        self._inside: str | None = None

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        classes = (dict(attrs).get("class") or "").split()
        if tag == "h1":
            self._inside = "title"
        elif tag == "p" and "standfirst" in classes:
            self._inside = "standfirst"

    def handle_endtag(self, tag: str) -> None:
        if (tag == "h1" and self._inside == "title") or (tag == "p" and self._inside == "standfirst"):
            self._inside = None

    def handle_data(self, data: str) -> None:
        if self._inside == "title":
            self.title.append(data)
        elif self._inside == "standfirst":
            self.standfirst.append(data)


def _release_manifest(release: Path, expected_release: str) -> tuple[dict, dict[str, bytes]]:
    files = _release_tree(release)
    try:
        manifest = json.loads(files["release.json"].decode("utf-8"))
    except (KeyError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PublicationError("verified delivery has no readable local release manifest") from exc
    if not isinstance(manifest, dict) or manifest.get("release_id") != expected_release:
        raise PublicationError("verified delivery does not match its local release")
    declared = manifest.get("files")
    if not isinstance(declared, dict) or not declared:
        raise PublicationError("verified delivery has an invalid local release manifest")
    for name, digest in declared.items():
        _relative(name, "verified release content path")
        if not isinstance(digest, str) or files.get(name) is None or _sha256(files[name]) != digest:
            raise PublicationError("verified delivery local release bytes do not match its manifest")
    if set(files) != set(declared) | {"release.json"}:
        raise PublicationError("verified delivery local release has an unexpected file")
    return manifest, files


def _receipt_delivery(newsroom: Path, record: dict) -> dict | None:
    """Return the last delivery that the record itself says was read back.

    Older records stored the receipt only under ``publication.receipt_ref``;
    newer transitions retain it in ``delivery_ref`` while clearing publication.
    Both forms are intentionally accepted, but an unverified target current is
    never substituted for a receipt.
    """
    publication = record.get("publication")
    reference = record.get("delivery_ref")
    if not isinstance(reference, str) and isinstance(publication, dict) and publication.get("status") == "delivered":
        reference = publication.get("receipt_ref")
    if reference is None:
        return None
    receipt_path = _relative(reference, "latest delivery receipt")
    source = newsroom.joinpath(*receipt_path.parts)
    if not source.is_file() or source.is_symlink():
        raise PublicationError("latest delivery receipt is not a regular retained artifact")
    try:
        receipt = json.loads(source.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PublicationError("latest delivery receipt cannot be read") from exc
    if not isinstance(receipt, dict):
        raise PublicationError("latest delivery receipt is not an object")
    release_id = receipt.get("release_id")
    target = receipt.get("target")
    if not isinstance(release_id, str) and isinstance(target, dict):
        release_id = target.get("current")
    if not isinstance(release_id, str) or not _IDENTIFIER.fullmatch(release_id):
        raise PublicationError("latest delivery receipt has no valid release")
    if isinstance(target, dict) and target.get("current") not in {None, release_id}:
        raise PublicationError("latest delivery receipt disagrees about its release")
    if (len(receipt_path.parts) != 3 or receipt_path.parts[0] != "publications"
            or receipt_path.name != "receipt.json"
            or not _IDENTIFIER.fullmatch(receipt_path.parts[1])):
        raise PublicationError("latest delivery receipt path is invalid")
    action_id = receipt_path.parts[1]
    if receipt.get("action_id", action_id) != action_id:
        raise PublicationError("latest delivery receipt action disagrees with its path")
    release = source.parent / "release"
    manifest, files = _release_manifest(release, release_id)
    digest = _sha256(files["release.json"])
    public = receipt.get("public", {})
    if (receipt.get("manifest_sha256") != digest
            or public.get("manifest_sha256") != digest
            or public.get("article_sha256") != manifest["files"].get(manifest.get("article"))):
        raise PublicationError("latest delivery receipt does not verify its retained manifest and article")
    return {"receipt_ref": reference, "receipt": receipt, "release_id": release_id,
            "release_path": release, "manifest": manifest, "files": files}


def _previous_excerpts(files: dict[str, bytes]) -> list[dict]:
    stories = []
    for path, content in sorted(files.items()):
        match = re.fullmatch(r"stories/([^/]+)/index\.html", path)
        if not match:
            continue
        parser = _Excerpt()
        try:
            parser.feed(content.decode("utf-8"))
        except UnicodeDecodeError as exc:
            raise PublicationError("preserved article is not UTF-8") from exc
        title, standfirst = "".join(parser.title).strip(), "".join(parser.standfirst).strip()
        if not title or not standfirst:
            raise PublicationError("preserved article has no readable homepage excerpt")
        stories.append({"path": path, "title": title, "standfirst": standfirst})
    return stories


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


def _figure_files(newsroom: Path, selection: dict) -> dict[str, bytes]:
    files: dict[str, bytes] = {}
    if selection["article"].get("schema_version") != 2:
        return files
    for element in selection["article"].get("body", []):
        if element.get("type") != "figure":
            continue
        asset = element.get("asset", {})
        try:
            value = read_retained_png(newsroom, selection["story_id"], asset, "selected figure asset")
        except EditorialValidationError as exc:
            raise PublicationError("selected figure asset is unavailable") from exc
        files[asset["ref"]] = value
    return files


def _draft_files(newsroom: Path, selection: dict, public_base_url: str) -> tuple[dict[str, bytes], str, str, list[str]]:
    try:
        citations = resolve_article_citations(newsroom, selection["article_ref"])
    except EditorialValidationError as exc:
        raise PublicationError(f"selected article citations cannot be resolved: {exc}") from exc
    css = Path(__file__).with_name("site.css").read_bytes()
    stylesheet = "site-" + _sha256(css) + ".css"
    article_path, article_bytes, source_urls = _render_article(selection, citations, public_base_url, stylesheet)
    return {stylesheet: css, article_path: article_bytes, **_figure_files(newsroom, selection)}, stylesheet, article_path, source_urls


def _write_preview(newsroom: Path, preview_id: str, files: dict[str, bytes], manifest: dict) -> str:
    try:
        for name, content in files.items():
            _relative(name, "preview file")
            write_immutable_artifact(newsroom, f"previews/{preview_id}/{name}", content)
        return write_immutable_json(newsroom, f"previews/{preview_id}.json", manifest)
    except RecordConflict as exc:
        raise PublicationError(f"immutable preview file collision: {exc}") from None


def prepare_preview(config) -> dict:
    """Render the current challenging draft locally and associate its immutable manifest."""
    publication = _publication_config(config)
    newsroom = Path(config.newsroom)
    try:
        if read_record(newsroom).get("editorial_contract") != 4:
            raise PublicationError("a preview can be prepared only for a contract-4 commission; finish an "
                                   "earlier commission with the Gazette release that started it")
        selection = _article_selection(newsroom, approved=False)
    except RecordConflict as exc:
        raise PublicationError(f"draft selection cannot be read: {exc}") from exc
    if selection["record"].get("stage") != "challenging":
        raise PublicationError("a preview requires a current challenging draft")
    files, _stylesheet, article_path, source_urls = _draft_files(newsroom, selection, publication.public_base_url)
    hashes = {name: _sha256(data) for name, data in sorted(files.items())}
    preview_id = "preview-" + _sha256(_json_compact({
        "article": {"ref": selection["article_ref"], "sha256": selection["article_sha256"]},
        "dossier": {"ref": selection["dossier_ref"], "sha256": selection["dossier_sha256"]},
        "renderer": "gazette.publish/1", "base_url": publication.public_base_url, "files": hashes,
    }))
    manifest = {"schema_version": 1,
                "article": {"ref": selection["article_ref"], "sha256": selection["article_sha256"]},
                "dossier": {"ref": selection["dossier_ref"], "sha256": selection["dossier_sha256"]},
                "renderer": "gazette.publish/1", "base_url": publication.public_base_url, "files": hashes}
    reference = _write_preview(newsroom, preview_id, files, manifest)
    try:
        updated = associate_preview(newsroom, selection["record"], reference)
        checked = preview_manifest(newsroom, reference)
    except (EditorialValidationError, RecordConflict) as exc:
        raise PublicationError(f"draft preview cannot be associated: {exc}") from exc
    return {"preview_ref": reference, "preview_sha256": checked["sha256"], "files": hashes,
            "article_path": article_path, "source_urls": source_urls, "record_revision": updated["revision"]}


def _assessed_preview(newsroom: Path, selection: dict, public_base_url: str) -> tuple[dict, dict[str, bytes], str, str, list[str]]:
    record = selection["record"]
    reference = record.get("preview_ref")
    if not isinstance(reference, str):
        raise PublicationError("approved article has no assessed preview")
    try:
        manifest = preview_manifest(newsroom, reference)
    except EditorialValidationError as exc:
        raise PublicationError(f"assessed preview is invalid: {exc}") from exc
    if manifest["article"] != {"ref": selection["article_ref"], "sha256": selection["article_sha256"]}:
        raise PublicationError("assessed preview does not name the approved article")
    if manifest["base_url"] != public_base_url:
        raise PublicationError("assessed preview was rendered with a different public base URL")
    challenge = selection["record"].get("editorial_outcome")
    dossier = selection["record"].get("dossier_ref")
    # The approval dossier may be newer than the writing dossier in the preview,
    # but it must preserve the challenge's exact preview association.
    try:
        current_dossier = json.loads((newsroom / _relative(dossier, "approved dossier")).read_text(encoding="utf-8"))
    except (OSError, ValueError, PublicationError) as exc:
        raise PublicationError("approved dossier cannot verify its assessed preview") from exc
    if not isinstance(challenge, dict) or challenge.get("dossier") != {"ref": dossier, "sha256": selection["dossier_sha256"]}:
        raise PublicationError("approved editorial outcome does not bind its exact dossier")
    preview_pair = {"ref": reference, "sha256": manifest["sha256"]}
    if not isinstance(current_dossier.get("challenge"), dict) or current_dossier["challenge"].get("preview") != preview_pair:
        raise PublicationError("approved dossier does not preserve the assessed preview")
    try:
        verified_reader_assessment(newsroom, current_dossier["challenge"])
    except EditorialValidationError as exc:
        raise PublicationError(f"approved article's reader assessment is invalid: {exc}") from exc
    challenged_dossier = manifest["dossier"]
    if (current_dossier["challenge"].get("article_ref") != selection["article_ref"]
            or current_dossier["challenge"].get("dossier_ref") != challenged_dossier["ref"]
            or _sha256((newsroom / _relative(challenged_dossier["ref"], "challenged dossier")).read_bytes())
            != challenged_dossier["sha256"]):
        raise PublicationError("approved dossier does not preserve the challenged article and dossier")
    root = newsroom / "previews" / Path(reference).stem
    files: dict[str, bytes] = {}
    for name, digest in manifest["files"].items():
        path = root / _relative(name, "assessed preview file")
        if path.is_symlink() or not path.is_file() or _sha256(path.read_bytes()) != digest:
            raise PublicationError("assessed preview file changed or is missing")
        files[name] = path.read_bytes()
    article_path = next((name for name in files if name == f"stories/{selection['story_id']}/index.html"), None)
    stylesheet = next((name for name in files if name.startswith("site-") and name.endswith(".css")), None)
    if article_path is None or stylesheet is None:
        raise PublicationError("assessed preview lacks article HTML or stylesheet")
    for element in selection["article"].get("body", []):
        if element.get("type") != "figure":
            continue
        try:
            retained = read_retained_png(newsroom, selection["story_id"], element.get("asset"),
                                         "assessed figure asset")
        except EditorialValidationError as exc:
            raise PublicationError("assessed preview has an invalid retained figure") from exc
        if files.get(element["asset"]["ref"]) != retained:
            raise PublicationError("assessed preview figure differs from retained PNG bytes")
    links = _Links(); links.feed(files[article_path].decode("utf-8"))
    citations = resolve_article_citations(newsroom, selection["article_ref"])
    if any(url not in {item["public_url"] for item in citations} for url in links.urls):
        raise PublicationError("assessed preview sources differ from retained citations")
    return manifest, files, stylesheet, article_path, links.urls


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
    saved = selection["record"].get("publication") or {}
    predecessor = _receipt_delivery(newsroom, selection["record"])
    if saved.get("status") == "delivered":
        if predecessor is None or saved.get("receipt_ref") != predecessor["receipt_ref"]:
            raise PublicationError("delivered publication is missing its verified receipt")
        try:
            intent = json.loads((newsroom / _relative(saved.get("intent_ref"), "delivered intent")).read_text())
        except (OSError, ValueError) as exc:
            raise PublicationError("delivered publication intent cannot be read") from exc
        if not _intent_selects(intent, selection):
            raise PublicationError("a fresh cycle must clear its prior delivered publication")
        manifest = predecessor["manifest"]
        manifest_bytes = predecessor["files"]["release.json"]
        if (intent.get("release_id") != predecessor["release_id"]
                or intent.get("manifest_sha256") != _sha256(manifest_bytes)
                or intent.get("files") != manifest["files"]):
            raise PublicationError("delivered intent differs from its verified release")
        parser = _Links()
        parser.feed(predecessor["files"][manifest["article"]].decode("utf-8"))
        if any(url not in {item["public_url"] for item in citations} for url in parser.urls):
            raise PublicationError("delivered sources differ from retained article citations")
        return {**selection, "action_id": intent["action_id"], "release_id": predecessor["release_id"],
                "article_path": manifest["article"], "source_urls": parser.urls,
                "files": manifest["files"], "manifest": manifest, "manifest_bytes": manifest_bytes,
                "manifest_sha256": _sha256(manifest_bytes), "release_path": predecessor["release_path"],
                "predecessor": predecessor}
    # Contract 3 and 4 approvals release the exact preview their challenger
    # assessed; earlier settled approvals render from their retained draft.
    assessed = selection["record"].get("editorial_contract") in {3, 4}
    if assessed:
        _preview, new_files, stylesheet, article_path, source_urls = _assessed_preview(
            newsroom, selection, publication.public_base_url)
    else:
        new_files, stylesheet, article_path, source_urls = _draft_files(
            newsroom, selection, publication.public_base_url)
    carried: dict[str, bytes] = {}
    previous_stories: list[dict] = []
    if predecessor is not None:
        previous_stories = _previous_excerpts(predecessor["files"])
        carried = {name: value for name, value in predecessor["files"].items()
                   if name not in {"index.html", "release.json"}}
    for name, content in new_files.items():
        if name in carried and carried[name] != content:
            raise PublicationError("new release collides with preserved delivered content")
        carried[name] = content
    stories = [story for story in previous_stories if story["path"] != article_path]
    stories.append({"path": article_path, "title": selection["article"].get("title"),
                    "standfirst": selection["article"].get("standfirst")})
    content = {
        **carried,
        "index.html": _render_home(stories, stylesheet),
    }
    hashes = {name: _sha256(bytes_) for name, bytes_ in sorted(content.items())}
    release_id = "release-" + _sha256(_json_compact({
        "article_ref": selection["article_ref"], "article_sha256": selection["article_sha256"],
        "files": hashes,
    }))
    if not _IDENTIFIER.fullmatch(release_id):
        raise PublicationError("derived release ID is invalid")
    manifest = {"release_id": release_id, "article": article_path, "files": hashes}
    if predecessor is not None:
        manifest["previous_release"] = predecessor["release_id"]
    manifest_bytes = _json_compact(manifest)
    action_id = "action-" + _sha256(_json_compact({
        "article": {"ref": selection["article_ref"], "sha256": selection["article_sha256"]},
        "dossier": {"ref": selection["dossier_ref"], "sha256": selection["dossier_sha256"]},
        "target": {"public_base_url": publication.public_base_url,
                   "ssh_destination": publication.ssh_destination,
                   "release_root": str(publication.release_root)},
        "predecessor": predecessor["release_id"] if predecessor is not None else None,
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
        "release_path": release, "predecessor": predecessor,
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
    predecessor = prepared.get("predecessor")
    expected = predecessor["release_id"] if predecessor is not None else None
    if target.get("current") != expected:
        if predecessor is None:
            raise PublicationError("an initial delivery requires an empty verified target")
        raise PublicationError("target current differs from the last verified delivery")
    return {
        "schema_version": 1, "action_id": prepared["action_id"], "release_id": prepared["release_id"],
        "article": {"ref": prepared["article_ref"], "sha256": prepared["article_sha256"]},
        "dossier": {"ref": prepared["dossier_ref"], "sha256": prepared["dossier_sha256"]},
        "article_path": prepared["article_path"], "files": prepared["files"],
        "manifest_sha256": prepared["manifest_sha256"],
        "intended_url": urljoin(_publication_config(config).public_base_url + "/", prepared["article_path"]),
        "expected_target": {"initialized": True, "current": expected},
        "predecessor_receipt_ref": predecessor["receipt_ref"] if predecessor is not None else None,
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
        intent.get("expected_target", {}).get("current")
        == (prepared["predecessor"]["release_id"] if prepared.get("predecessor") is not None else None),
        intent.get("predecessor_receipt_ref")
        == (prepared["predecessor"]["receipt_ref"] if prepared.get("predecessor") is not None else None),
    ))


def _intent_selects(intent: object, prepared: dict) -> bool:
    """Compare immutable editorial authority without requiring a new render."""
    return isinstance(intent, dict) and all((
        intent.get("article") == {"ref": prepared["article_ref"], "sha256": prepared["article_sha256"]},
        intent.get("dossier") == {"ref": prepared["dossier_ref"], "sha256": prepared["dossier_sha256"]},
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
        for path, digest in prepared["files"].items():
            if path == prepared["article_path"]:
                continue
            content = urlopen(urljoin(base, path), timeout=10, context=context).read()
            if _sha256(content) != digest:
                raise ReadbackMismatch(f"public release content differs at {path}")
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
        # A delivered action is historical state, not an unresolved lock on a
        # fresh cycle.  Its receipt remains in delivery_ref and is the basis for
        # this release's carried content and conditional activation.
        if isinstance(saved, dict) and saved.get("status") == "delivered":
            previous = prepared.get("predecessor")
            saved_intent_ref = saved.get("intent_ref")
            if previous is None or saved.get("receipt_ref") != previous.get("receipt_ref"):
                raise PublicationError("delivered publication is missing its latest verified receipt")
            if not isinstance(saved_intent_ref, str):
                raise PublicationError("delivered publication is missing its retained intent")
            try:
                delivered_intent = json.loads((newsroom / _relative(saved_intent_ref, "delivered intent")).read_text("utf-8"))
            except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
                raise PublicationError("delivered publication intent cannot be read") from exc
            if _intent_selects(delivered_intent, prepared):
                target = _inspect(config)
                if target.get("in_flight"):
                    return {"status": "in-flight"}
                if target.get("current") != previous["release_id"]:
                    raise PublicationError("target current differs from the last verified delivery")
                _readback(config, prepared, target)
                return prepared | {"status": "delivered", "intent_ref": saved_intent_ref,
                                   "receipt_ref": previous["receipt_ref"],
                                   "release_id": previous["release_id"]}
            raise PublicationError("a fresh cycle must clear its prior delivered publication")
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
