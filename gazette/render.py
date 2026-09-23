"""Validate and render the one Gazette article shape."""

from __future__ import annotations

import binascii
import hashlib
from html import escape
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import struct
import tempfile
import zlib

from .handover import HandoverError, article as read_article, citation_refs, safe_relative, source_descriptor


RENDERER = "gazette.render/1"
_RENDER_MARKER = ".gazette-render"
_RENDER_MARKER_BYTES = (RENDERER + "\n").encode()
_STORY_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")
_MAX_PNG_BYTES = 64 * 1024 * 1024
_MAX_PNG_DECOMPRESSED = 64 * 1024 * 1024


class RenderError(ValueError):
    pass


def _sha256(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def stylesheet() -> tuple[str, bytes]:
    css = Path(__file__).with_name("site.css").read_bytes()
    return f"site-{_sha256(css)}.css", css


def validate_story_id(story_id: object) -> str:
    if not isinstance(story_id, str) or not _STORY_ID.fullmatch(story_id):
        raise RenderError("story ID must contain only letters, digits, '.', '_' or '-'")
    return story_id


def _text(value: object, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise RenderError(f"{where} must be nonblank text")
    return value


def resolve_citations(newsroom: Path, article: dict) -> list[dict]:
    result = []
    try:
        refs = citation_refs(article)
    except HandoverError as exc:
        raise RenderError(str(exc)) from exc
    for reference in refs:
        if not reference.startswith("evidence/") or not reference.endswith(".json"):
            raise RenderError(f"citation {reference} is not a held source descriptor")
        descriptor_path = Path(newsroom) / reference
        if descriptor_path.is_symlink() or not descriptor_path.is_file():
            raise RenderError(f"held source descriptor {reference} is missing")
        try:
            descriptor = source_descriptor(descriptor_path)
            retained = safe_relative(descriptor["file"], "held source file")
        except HandoverError as exc:
            raise RenderError(str(exc)) from exc
        if not retained.startswith("evidence/"):
            raise RenderError(f"held source descriptor {reference} names storage outside evidence")
        body = Path(newsroom) / retained
        if body.is_symlink() or not body.is_file():
            raise RenderError(f"held source bytes {retained} are missing")
        result.append({"ref": reference, **descriptor})
    return result


def validate_png(value: bytes) -> None:
    if (not isinstance(value, bytes) or len(value) < 57 or len(value) > _MAX_PNG_BYTES
            or value[:8] != b"\x89PNG\r\n\x1a\n"):
        raise RenderError("figure asset is not a PNG")
    cursor = 8
    ihdr = None
    palette = None
    idat = []
    seen_idat = False
    idat_closed = False
    seen_iend = False
    while cursor < len(value):
        if len(value) - cursor < 12:
            raise RenderError("figure PNG has a truncated chunk")
        length = struct.unpack(">I", value[cursor:cursor + 4])[0]
        end = cursor + 12 + length
        if end > len(value):
            raise RenderError("figure PNG has an invalid chunk length")
        kind = value[cursor + 4:cursor + 8]
        data = value[cursor + 8:cursor + 8 + length]
        checksum = struct.unpack(">I", value[cursor + 8 + length:end])[0]
        if (len(kind) != 4 or any(not (65 <= byte <= 90 or 97 <= byte <= 122) for byte in kind)
                or 97 <= kind[2] <= 122):
            raise RenderError("figure PNG has an invalid chunk type")
        if binascii.crc32(kind + data) & 0xffffffff != checksum:
            raise RenderError("figure PNG has an invalid chunk checksum")
        if cursor == 8 and kind != b"IHDR":
            raise RenderError("figure PNG does not begin with IHDR")
        if kind == b"IHDR":
            if ihdr is not None or cursor != 8 or length != 13:
                raise RenderError("figure PNG has an invalid IHDR")
            ihdr = data
        elif kind == b"PLTE":
            if palette is not None or seen_idat or not length or length % 3 or length > 768:
                raise RenderError("figure PNG has an invalid palette")
            palette = data
        elif kind == b"IDAT":
            if idat_closed:
                raise RenderError("figure PNG image data is not consecutive")
            seen_idat = True
            idat.append(data)
        elif kind == b"IEND":
            if length or not seen_idat or end != len(value):
                raise RenderError("figure PNG has an invalid terminal chunk")
            seen_iend = True
            cursor = end
            break
        elif kind[0] & 32 == 0:
            raise RenderError("figure PNG has an unknown critical chunk")
        if seen_idat and kind != b"IDAT":
            idat_closed = True
        cursor = end
    if ihdr is None or not seen_iend or cursor != len(value) or not idat or not b"".join(idat):
        raise RenderError("figure PNG is incomplete")
    width, height, bit_depth, color_type, compression, filtering, interlace = struct.unpack(">IIBBBBB", ihdr)
    depths = {0: {1, 2, 4, 8, 16}, 2: {8, 16}, 3: {1, 2, 4, 8}, 4: {8, 16}, 6: {8, 16}}
    if (not width or not height or width > 10000 or height > 10000
            or bit_depth not in depths.get(color_type, set()) or compression != 0
            or filtering != 0 or interlace not in {0, 1}):
        raise RenderError("figure PNG dimensions or IHDR fields are invalid")
    if color_type == 3:
        if palette is None or len(palette) // 3 > 2 ** bit_depth:
            raise RenderError("figure PNG palette is missing or too large")
    elif color_type in {0, 4} and palette is not None:
        raise RenderError("figure PNG color type cannot use a palette")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color_type]
    bits_per_pixel = channels * bit_depth
    if interlace == 0:
        passes = [(width, height)]
    else:
        passes = []
        for x, y, dx, dy in ((0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8),
                             (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)):
            pass_width = (width - x + dx - 1) // dx if width > x else 0
            pass_height = (height - y + dy - 1) // dy if height > y else 0
            if pass_width and pass_height:
                passes.append((pass_width, pass_height))
    expected = sum(rows * (1 + (columns * bits_per_pixel + 7) // 8)
                   for columns, rows in passes)
    if expected > _MAX_PNG_DECOMPRESSED:
        raise RenderError("figure PNG decompressed data exceeds its bound")
    try:
        decompressor = zlib.decompressobj()
        decoded = decompressor.decompress(b"".join(idat), expected + 1)
        if decompressor.unconsumed_tail or len(decoded) > expected:
            raise RenderError("figure PNG decompressed data exceeds its declared size")
        decoded += decompressor.flush(expected + 1 - len(decoded))
    except zlib.error as exc:
        raise RenderError("figure PNG image data does not decompress") from exc
    if (not decompressor.eof or decompressor.unused_data or len(decoded) != expected):
        raise RenderError("figure PNG decompressed data has the wrong size")
    palette_entries = len(palette) // 3 if palette is not None else 0
    offset = 0
    for columns, rows in passes:
        row_bytes = (columns * bits_per_pixel + 7) // 8
        previous = bytes(row_bytes)
        for _row in range(rows):
            filter_type = decoded[offset]
            if filter_type > 4:
                raise RenderError("figure PNG has an invalid row filter")
            start = offset + 1
            row = _unfilter_png_row(decoded[start:start + row_bytes], previous,
                                    max(1, (bits_per_pixel + 7) // 8), filter_type)
            if color_type == 3:
                mask = (1 << bit_depth) - 1
                for column in range(columns):
                    bit = column * bit_depth
                    sample = (row[bit // 8] >> (8 - bit_depth - bit % 8)) & mask
                    if sample >= palette_entries:
                        raise RenderError("figure PNG uses a palette index that is not defined")
            previous = row
            offset = start + row_bytes


def _unfilter_png_row(filtered: bytes, previous: bytes, bytes_per_pixel: int,
                      filter_type: int) -> bytes:
    row = bytearray(len(filtered))
    for index, value in enumerate(filtered):
        left = row[index - bytes_per_pixel] if index >= bytes_per_pixel else 0
        above = previous[index]
        upper_left = previous[index - bytes_per_pixel] if index >= bytes_per_pixel else 0
        if filter_type == 0:
            predictor = 0
        elif filter_type == 1:
            predictor = left
        elif filter_type == 2:
            predictor = above
        elif filter_type == 3:
            predictor = (left + above) // 2
        else:
            candidate = left + above - upper_left
            distances = (abs(candidate - left), abs(candidate - above),
                         abs(candidate - upper_left))
            predictor = (left, above, upper_left)[distances.index(min(distances))]
        row[index] = (value + predictor) & 0xff
    return bytes(row)


def resolve_figures(newsroom: Path, article: dict) -> dict[str, bytes]:
    figures = {}
    for element in article["body"]:
        if element.get("type") != "figure":
            continue
        try:
            reference = safe_relative(element.get("asset"), "figure asset")
        except HandoverError as exc:
            raise RenderError(str(exc)) from exc
        if not reference.startswith("evidence/") or not reference.endswith(".png"):
            raise RenderError("figure asset must be a held PNG under evidence")
        path = Path(newsroom) / reference
        if path.is_symlink() or not path.is_file():
            raise RenderError(f"figure asset {reference} is missing")
        payload = path.read_bytes()
        validate_png(payload)
        figures[reference] = payload
    return figures


def _markers(refs: object, citations: list[dict], position: list[int], sources: list[dict]) -> str:
    if refs is None:
        refs = []
    if not isinstance(refs, list):
        raise RenderError("citations must be a list")
    result = []
    for reference in refs:
        if position[0] >= len(citations) or citations[position[0]]["ref"] != reference:
            raise RenderError("citation order does not match held sources")
        item = citations[position[0]]
        position[0] += 1
        sources.append(item)
        number = len(sources)
        result.append(f'<sup class="citation-marker"><a href="#citation-{number}" '
                      f'id="citation-ref-{number}">[{number}]</a></sup>')
    return "".join(result)


def render_article(article: dict, story_id: str, citations: list[dict], public_base_url: str,
                   stylesheet_name: str, *, correction_notice: str | None = None) -> tuple[str, bytes, list[str]]:
    validate_story_id(story_id)
    position = [0]
    sources = []
    body = []
    def cell(item: dict, tag: str) -> str:
        return f"<{tag}>{escape(_text(item.get('text'), tag))}{_markers(item.get('citations'), citations, position, sources)}</{tag}>"
    for element in article["body"]:
        kind = element.get("type")
        if kind == "paragraph":
            body.append(cell(element, "p"))
        elif kind == "heading":
            level = element.get("level")
            if level not in (2, 3, 4):
                raise RenderError("heading level must be 2, 3 or 4")
            body.append(cell(element, f"h{level}"))
        elif kind == "list":
            tag = {"ordered": "ol", "unordered": "ul"}.get(element.get("style"))
            if tag is None or not isinstance(element.get("items"), list) or not element["items"]:
                raise RenderError("list body element is invalid")
            body.append(f"<{tag}>" + "".join(cell(item, "li") for item in element["items"]) + f"</{tag}>")
        elif kind == "comparison":
            headers, rows = element.get("headers"), element.get("rows")
            if not isinstance(headers, list) or not headers or not isinstance(rows, list) or not rows:
                raise RenderError("comparison body element is invalid")
            if any(not isinstance(row, list) or len(row) != len(headers) for row in rows):
                raise RenderError("comparison rows must match its headers")
            head = "".join(cell(item, "th") for item in headers)
            rows_html = "".join("<tr>" + "".join(cell(item, "td") for item in row) + "</tr>" for row in rows)
            body.append(f'<div class="comparison"><table><thead><tr>{head}</tr></thead><tbody>{rows_html}</tbody></table></div>')
        elif kind == "figure":
            reference = safe_relative(element.get("asset"), "figure asset")
            caption = escape(_text(element.get("caption"), "figure caption"))
            alt = escape(_text(element.get("alt"), "figure alternative"), quote=True)
            body.append(f'<figure><img src="/{escape(reference, quote=True)}" alt="{alt}">'
                        f'<figcaption>{caption}{_markers(element.get("citations"), citations, position, sources)}</figcaption></figure>')
        else:
            raise RenderError("unknown article body element")
    if position[0] != len(citations):
        raise RenderError("citation resolution contains unused sources")
    rendered_sources = []
    for number, source in enumerate(sources, 1):
        detail = f"Captured {escape(source['captured_at'])}"
        if source.get("revision"):
            detail += f" · revision {escape(source['revision'])}"
        rendered_sources.append(f'<li id="citation-{number}"><a class="source" href="{escape(source["public_url"], quote=True)}">'
                                f'[{number}] {escape(source["description"])}</a> {detail} '
                                f'<a href="#citation-ref-{number}">↩</a></li>')
    correction = (f'<aside class="correction"><h2>Correction</h2><p>{escape(correction_notice)}</p></aside>'
                  if correction_notice else "")
    article_path = f"stories/{story_id}/index.html"
    page = f'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{escape(article["title"])} — Gazette</title><link rel="stylesheet" href="/{stylesheet_name}"></head>
<body><header><p><a href="/">Gazette</a> · {escape(public_base_url)}</p></header><main><article>
<h1>{escape(article["title"])}</h1><p class="standfirst">{escape(article["standfirst"])}</p><p>By Gazette</p>{correction}
{''.join(body)}<section><h2>Sources</h2><ol class="citations">{''.join(rendered_sources)}</ol></section>
<section><h2>Uncertainty</h2><p>{escape(article["uncertainty"])}</p></section>
<section><h2>Affiliation and disclosure</h2><p>{escape(article["disclosure"])}</p></section>
</article></main><footer><p>Published by Gazette.</p></footer></body></html>\n'''
    return article_path, page.encode(), [source["public_url"] for source in sources]


def render_files(article: dict, story_id: str, citations: list[dict], figures: dict[str, bytes],
                 public_base_url: str, *, correction_notice: str | None = None) -> tuple[dict[str, bytes], str, str, list[str]]:
    validate_story_id(story_id)
    name, css = stylesheet()
    article_path, page, urls = render_article(article, story_id, citations, public_base_url, name,
                                               correction_notice=correction_notice)
    required = {element["asset"] for element in article["body"] if element.get("type") == "figure"}
    if set(figures) != required:
        raise RenderError("figure bytes do not match the article")
    return {name: css, article_path: page, **figures}, name, article_path, urls


def _is_owned_render(destination: Path) -> bool:
    marker = destination / _RENDER_MARKER
    if marker.is_symlink() or not marker.is_file():
        return False
    try:
        return marker.read_bytes() == _RENDER_MARKER_BYTES
    except OSError:
        return False


def _install_render(staging: Path, destination: Path, replacing: bool) -> None:
    if not replacing:
        os.replace(staging, destination)
        return
    backup = Path(tempfile.mkdtemp(
        prefix=f".{destination.name}.gazette-previous-", dir=destination.parent
    ))
    backup.rmdir()
    os.replace(destination, backup)
    try:
        os.replace(staging, destination)
    except BaseException:
        os.replace(backup, destination)
        raise
    shutil.rmtree(backup)


def render_to_directory(newsroom: Path, article_path: Path, story_id: str, destination: Path,
                        public_base_url: str, *, correction_notice: str | None = None) -> dict:
    validate_story_id(story_id)
    try:
        document = read_article(article_path)
    except HandoverError as exc:
        raise RenderError(str(exc)) from exc
    citations = resolve_citations(newsroom, document)
    figures = resolve_figures(newsroom, document)
    files, stylesheet_name, page_path, urls = render_files(
        document, story_id, citations, figures, public_base_url, correction_notice=correction_notice)
    destination = Path(destination)
    references = [*files, "article.json", _RENDER_MARKER]
    for reference in [*files, "article.json"]:
        if not isinstance(reference, str):
            raise RenderError("rendered file reference must be text")
        relative = PurePosixPath(reference)
        if relative.is_absolute() or any(part in {"", ".", ".."} for part in relative.parts):
            raise RenderError("rendered file escaped the output directory")
    if destination.is_symlink():
        raise RenderError("render output directory is a symlink")
    if destination.exists() and not destination.is_dir():
        raise RenderError("render output path is not a directory")
    replacing = destination.exists() and any(destination.iterdir())
    if replacing and not _is_owned_render(destination):
        raise RenderError("render output directory is not Gazette render output")
    destination.parent.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(
        prefix=f".{destination.name}.gazette-render-", dir=destination.parent
    ))
    try:
        targets = {
            reference: staging.joinpath(*PurePosixPath(reference).parts)
            for reference in references
        }
        for reference, payload in files.items():
            target = targets[reference]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(payload)
        targets["article.json"].write_bytes(Path(article_path).read_bytes())
        targets[_RENDER_MARKER].write_bytes(_RENDER_MARKER_BYTES)
        _install_render(staging, destination, replacing)
    finally:
        if staging.exists():
            shutil.rmtree(staging)
    return {"article": document, "article_path": page_path, "stylesheet": stylesheet_name,
            "source_urls": urls, "files": {name: _sha256(payload) for name, payload in files.items()}}
