"""Render one article as the page files its reader receives.

Publication and the writer's own render both call this module, so the page the
writer reads and the preview the challenger reads are the same bytes by
construction.  It performs no delivery, network access or newsroom writes.
"""

from __future__ import annotations

import hashlib
from html import escape
import json
from pathlib import Path
from urllib.parse import urlsplit


# Preview manifests name this identity; the bytes it produces are unchanged
# since rendering moved out of the publication module.
RENDERER = "gazette.publish/1"


class RenderError(ValueError):
    """The article cannot be rendered as a complete page."""


def _sha256(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def _json_compact(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                       allow_nan=False) + "\n").encode("utf-8")


def _text(value: object, where: str) -> str:
    if not isinstance(value, str) or not value:
        raise RenderError(f"{where} must be non-empty text")
    return value


def _escape(value: object, where: str) -> str:
    return escape(_text(value, where), quote=True)


def _public_url(value: object, where: str) -> str:
    url = _text(value, where)
    parsed = urlsplit(url)
    if parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password:
        raise RenderError(f"{where} is not a validated public HTTPS URL")
    return url


def stylesheet() -> tuple[str, bytes]:
    """Return the content-addressed stylesheet name and bytes."""
    css = Path(__file__).with_name("site.css").read_bytes()
    return "site-" + _sha256(css) + ".css", css


def render_article(article: dict, story_id: str, citations: list[dict], public_base_url: str,
                   stylesheet: str) -> tuple[str, bytes, list[str]]:
    """Return the article page's path, bytes and source URLs in citation order."""
    required = {"title", "standfirst", "uncertainty", "disclosures", "byline"}
    if not required <= set(article) or article.get("byline") != "Gazette":
        raise RenderError("selected article has an invalid canonical public shape")
    position = 0
    rendered_paragraphs: list[str] = []
    sources: list[dict] = []
    source_numbers: dict[bytes, int] = {}
    def markers(citation_refs, location=None):
        nonlocal position
        if not isinstance(citation_refs, list): raise RenderError("selected article has invalid citations")
        references = []
        for citation_ref in citation_refs:
            if position >= len(citations):
                raise RenderError("citation resolution does not match the selected article")
            resolved = citations[position]
            position += 1
            if (resolved.get("citation_ref") != citation_ref or not isinstance(resolved.get("provenance"), dict)
                    or (location is not None and resolved.get("location") != location)):
                raise RenderError("citation resolution does not match the selected article")
            provenance = resolved["provenance"]
            url = _public_url(resolved.get("public_url"), "citation public URL")
            if provenance.get("public_url") != url:
                raise RenderError("citation provenance differs from its validated public URL")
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
        if not isinstance(body, list) or not body: raise RenderError("selected article has no body")
        for element_index, element in enumerate(body):
            if not isinstance(element, dict): raise RenderError("invalid body element")
            kind=element.get("type")
            if kind == "paragraph": rendered_paragraphs.append("<p>%s%s</p>" % (_escape(element.get("text"), "article paragraph"), markers(element.get("citation_refs"), {"element":element_index,"part":"paragraph"})))
            elif kind == "heading":
                level=element.get("level")
                if level not in (2,3,4): raise RenderError("invalid heading level")
                rendered_paragraphs.append("<h%d>%s%s</h%d>" % (level,_escape(element.get("text"),"heading"),markers(element.get("citation_refs"),{"element":element_index,"part":"heading"}),level))
            elif kind == "list":
                tag="ol" if element.get("style") == "ordered" else "ul" if element.get("style") == "unordered" else None
                if not tag or not isinstance(element.get("items"),list): raise RenderError("invalid list")
                rendered_paragraphs.append("<%s>%s</%s>" % (tag,"".join("<li>%s%s</li>" % (_escape(item.get("text"),"list item"),markers(item.get("citation_refs"),{"element":element_index,"part":"item","item":i})) for i,item in enumerate(element["items"])),tag))
            elif kind == "comparison":
                headers, rows=element.get("headers"),element.get("rows")
                if not isinstance(headers,list) or not isinstance(rows,list): raise RenderError("invalid comparison")
                head="".join("<th>%s%s</th>" % (_escape(cell.get("text"),"header"),markers(cell.get("citation_refs"),{"element":element_index,"part":"header","cell":i})) for i,cell in enumerate(headers))
                cells="".join("<tr>"+"".join("<td>%s%s</td>" % (_escape(cell.get("text"),"cell"),markers(cell.get("citation_refs"),{"element":element_index,"part":"cell","item":r,"cell":c})) for c,cell in enumerate(row))+"</tr>" for r,row in enumerate(rows))
                rendered_paragraphs.append("<div class=\"comparison\"><table><thead><tr>%s</tr></thead><tbody>%s</tbody></table></div>" % (head,cells))
            elif kind == "figure":
                asset=element.get("asset")
                if not isinstance(asset,dict) or asset.get("media_type") != "image/png": raise RenderError("invalid figure")
                rendered_paragraphs.append("<figure><img src=\"/%s\" alt=\"%s\"><figcaption>%s%s</figcaption></figure>" % (escape(asset.get("ref"),quote=True),escape(_text(element.get("alt"),"alt"),quote=True),_escape(element.get("caption"),"caption"),markers(element.get("citation_refs"),{"element":element_index,"part":"figure"})))
            else: raise RenderError("unknown body element")
    else:
      paragraphs = article.get("paragraphs")
      if not isinstance(paragraphs, list) or not paragraphs: raise RenderError("selected article has no paragraphs")
      for paragraph in paragraphs:
        if not isinstance(paragraph, dict) or not paragraph.get("citation_refs"): raise RenderError("selected article has an invalid paragraph")
        rendered_paragraphs.append(
            "<p>%s%s</p>" % (_escape(paragraph.get("text"), "article paragraph"), markers(paragraph["citation_refs"]))
        )
    if position != len(citations):
        raise RenderError("citation resolution contains unrendered citations")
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
        raise RenderError("article kind must be news or explainer")
    intended_reader = article.get("intended_reader")
    if intended_reader is not None and (not isinstance(intended_reader, str) or not intended_reader):
        raise RenderError("article intended reader must be non-empty text")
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


def render_files(article: dict, story_id: str, citations: list[dict], figures: dict[str, bytes],
                 public_base_url: str) -> tuple[dict[str, bytes], str, str, list[str]]:
    """Return every visible file of the article page, with its stylesheet, path and source URLs.

    ``figures`` maps each figure's asset reference to PNG bytes the caller has
    already validated; a figure without bytes cannot be rendered.
    """
    name, css = stylesheet()
    article_path, page, source_urls = render_article(article, story_id, citations, public_base_url, name)
    files = {name: css, article_path: page}
    if article.get("schema_version") == 2:
        for element in article.get("body", []):
            if isinstance(element, dict) and element.get("type") == "figure":
                reference = (element.get("asset") or {}).get("ref")
                if reference not in figures:
                    raise RenderError("a figure asset is unavailable")
                files[reference] = figures[reference]
    return files, name, article_path, source_urls


def digests(files: dict[str, bytes]) -> dict[str, str]:
    return {name: _sha256(data) for name, data in sorted(files.items())}
