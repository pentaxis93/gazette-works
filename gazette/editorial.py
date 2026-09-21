"""Gazette-owned editorial artifacts and finite-commission transition checks.

The module checks record association and the shapes that make an editorial return
inspectable.  It deliberately does not decide whether evidence warrants prose:
that remains the editor's judgment recorded in the returned artifacts.
"""

from __future__ import annotations

import base64
import hashlib
import json
import os
from pathlib import Path
import re
import stat
from typing import Any, Iterable
from urllib.parse import urlsplit
import zlib

from .records import replace_record


class EditorialValidationError(ValueError):
    """A returned editorial artifact cannot advance the saved commission."""


_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")
_STAGE_BEFORE = {"select": "observed", "report": "reporting",
                 "challenge": "challenging", "edit": "disposing"}
_OUTCOME_FIELDS = {
    "select": {"schema_version", "expected_inputs", "brief", "dossier", "decision", "evidence", "sources"},
    "report": {"schema_version", "expected_inputs", "findings", "gaps", "article", "evidence", "revisit_condition", "sources", "assets", "experiments"},
    "challenge": {"schema_version", "expected_inputs", "findings", "examination_limits", "evidence", "reader_assessment_ref"},
    "edit": {"schema_version", "expected_inputs", "brief", "decision", "dispositions", "evidence"},
}
_OUTCOME_REQUIRED = {
    "select": {"schema_version", "expected_inputs", "brief", "decision", "evidence"},
    "report": {"schema_version", "expected_inputs", "findings", "gaps", "evidence", "revisit_condition"},
    "challenge": {"schema_version", "expected_inputs", "findings", "examination_limits", "evidence"},
    "edit": {"schema_version", "expected_inputs", "brief", "decision", "evidence"},
}


def _json_bytes(value: Any) -> bytes:
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)
            + "\n").encode("utf-8")


def _sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def _text(value: Any, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise EditorialValidationError(f"{where} must be nonempty text")
    return value


def _id(value: Any, where: str) -> str:
    if not isinstance(value, str) or not _ID.fullmatch(value):
        raise EditorialValidationError(f"{where} must be an identifier")
    return value


def _list(value: Any, where: str) -> list:
    if not isinstance(value, list):
        raise EditorialValidationError(f"{where} must be a list")
    return value


def _object(value: Any, where: str) -> dict:
    if not isinstance(value, dict):
        raise EditorialValidationError(f"{where} must be an object")
    return value


def _fields(value: Any, where: str, required: Iterable[str], optional: Iterable[str] = ()) -> dict:
    """Return an exact record shape so authored detail cannot disappear silently."""
    source = _object(value, where)
    required, optional = set(required), set(optional)
    unknown = sorted(set(source) - required - optional)
    if unknown:
        raise EditorialValidationError(f"{where} has undefined field(s): {', '.join(unknown)}")
    missing = sorted(required - set(source))
    if missing:
        raise EditorialValidationError(f"{where} is missing required field(s): {', '.join(missing)}")
    return source


def _regular_ref(newsroom: Path, reference: Any, where: str) -> str:
    if not isinstance(reference, str) or not reference:
        raise EditorialValidationError(f"{where} must be a nonempty relative artifact reference")
    path = Path(reference)
    if path.is_absolute() or ".." in path.parts or str(path) != path.as_posix():
        raise EditorialValidationError(f"{where} is not a canonical newsroom artifact reference")
    candidate = newsroom / path
    try:
        resolved = candidate.resolve(strict=True)
        newsroom_real = newsroom.resolve(strict=True)
        info = os.stat(resolved)
    except OSError as exc:
        raise EditorialValidationError(f"{where} does not resolve to a readable artifact: {exc}") from None
    if resolved != candidate or os.path.commonpath((str(resolved), str(newsroom_real))) != str(newsroom_real):
        raise EditorialValidationError(f"{where} must resolve to its canonical newsroom path")
    if not stat.S_ISREG(info.st_mode):
        raise EditorialValidationError(f"{where} must reference a regular file")
    return reference


def _digest_ref(newsroom: Path, reference: str) -> dict:
    _regular_ref(newsroom, reference, "artifact reference")
    return {"ref": reference, "sha256": _sha256_bytes((newsroom / reference).read_bytes())}


def _validate_refs(newsroom: Path, values: Iterable[Any], where: str) -> list[str]:
    references = _list(values, where)
    return [_regular_ref(newsroom, value, f"{where}[{index}]")
            for index, value in enumerate(references)]


def _read_json(newsroom: Path, reference: str, where: str) -> dict:
    _regular_ref(newsroom, reference, where)
    try:
        value = json.loads((newsroom / reference).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise EditorialValidationError(f"{where} is not readable JSON: {exc}") from None
    return _object(value, where)


def _immutable(newsroom: Path, directory: str, name: str, value: dict) -> str:
    target = newsroom / directory / name
    target.parent.mkdir(parents=True, exist_ok=True)
    payload = _json_bytes(value)
    if target.exists():
        if target.read_bytes() != payload:
            raise EditorialValidationError(f"immutable artifact collision at {target.relative_to(newsroom)}")
    else:
        fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "wb") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
    return str(target.relative_to(newsroom))


def _next_revision(newsroom: Path, reference: str | None, where: str) -> tuple[int, str | None]:
    if reference is None:
        return 1, None
    prior = _read_json(newsroom, reference, where)
    revision = prior.get("revision")
    if not isinstance(revision, int) or revision < 1:
        raise EditorialValidationError(f"{where}.revision must be a positive integer")
    return revision + 1, reference


def _brief(newsroom: Path, predecessor: str | None, supplied: Any, *, updated_by: str) -> str:
    source = _fields(supplied, "brief", {"questions"}, {"coverage_context"})
    questions = _list(source.get("questions"), "brief.questions")
    normal = []
    for index, question in enumerate(questions):
        value = _fields(question, f"brief.questions[{index}]", {
            "id", "question", "why_it_matters", "evidence", "hypotheses", "revisit_condition",
        })
        normal.append({
            "id": _id(value.get("id"), f"brief.questions[{index}].id"),
            "question": _text(value.get("question"), f"brief.questions[{index}].question"),
            "why_it_matters": _text(value.get("why_it_matters"), f"brief.questions[{index}].why_it_matters"),
            "evidence": _validate_refs(newsroom, value.get("evidence"), f"brief.questions[{index}].evidence"),
            "hypotheses": [_text(item, f"brief.questions[{index}].hypotheses")
                           for item in _list(value.get("hypotheses"), f"brief.questions[{index}].hypotheses")],
            "revisit_condition": _text(value.get("revisit_condition"), f"brief.questions[{index}].revisit_condition"),
        })
    if len({item["id"] for item in normal}) != len(normal):
        raise EditorialValidationError("brief.questions contains duplicate IDs")
    revision, predecessor = _next_revision(newsroom, predecessor, "brief predecessor")
    document = {"schema_version": 1, "revision": revision, "predecessor": predecessor,
                "updated_by": updated_by, "questions": normal}
    if "coverage_context" in source:
        document["coverage_context"] = _coverage_context(newsroom, source["coverage_context"])
    elif predecessor:
        prior = _read_json(newsroom, predecessor, "brief predecessor")
        if "coverage_context" in prior:
            document["coverage_context"] = prior["coverage_context"]
    return _immutable(newsroom, "briefs", f"{revision}.json", document)


def _commission(newsroom: Path, value: Any) -> dict:
    source = _fields(value, "dossier.commission", {
        "question", "reader_value", "return_condition", "source_boundary", "initial_evidence", "constraints",
    }, {"kind", "intended_reader", "selection_rationale", "coverage_context"})
    fields = ("question", "reader_value", "return_condition")
    result = {field: _text(source.get(field), f"dossier.commission.{field}") for field in fields}
    result["source_boundary"] = _validate_refs(newsroom, source.get("source_boundary"), "dossier.commission.source_boundary")
    result["initial_evidence"] = _validate_refs(newsroom, source.get("initial_evidence"), "dossier.commission.initial_evidence")
    result["constraints"] = [_text(item, "dossier.commission.constraints")
                             for item in _list(source.get("constraints"), "dossier.commission.constraints")]
    for field in ("kind", "intended_reader"):
        if field in source:
            result[field] = _text(source[field], f"dossier.commission.{field}")
    if "kind" in result and result["kind"] not in {"news", "explainer"}:
        raise EditorialValidationError("commission.kind must be news or explainer")
    if "selection_rationale" in source:
        rationale = _fields(source["selection_rationale"], "selection_rationale",
                            {"why_now", "why_this_scope", "evidence_refs"})
        result["selection_rationale"] = {
            "why_now": _text(rationale["why_now"], "selection_rationale.why_now"),
            "why_this_scope": _text(rationale["why_this_scope"], "selection_rationale.why_this_scope"),
            "evidence_refs": _validate_refs(newsroom, rationale["evidence_refs"], "selection_rationale.evidence_refs")}
        if not result["selection_rationale"]["evidence_refs"]:
            raise EditorialValidationError("selection rationale needs retained evidence")
    if "coverage_context" in source:
        result["coverage_context"] = _coverage_context(newsroom, source["coverage_context"])
    return result


def _coverage_context(newsroom: Path, supplied: Any) -> dict:
    value = _fields(supplied, "coverage_context", {
        "observation_context", "developments", "published_coverage", "missing_context", "saved_leads"})
    context = _fields(value["observation_context"], "observation_context", {"ref", "sha256"})
    if context != _digest_ref(newsroom, context["ref"]):
        raise EditorialValidationError("coverage observation context digest mismatch")
    result = {"observation_context": context,
              "saved_leads": _text(value["saved_leads"], "coverage_context.saved_leads")}
    for name in ("developments", "published_coverage", "missing_context"):
        notes = []
        for note in _list(value[name], f"coverage_context.{name}"):
            note = _fields(note, f"coverage_context.{name}", {"assessment", "evidence_refs"})
            refs = _validate_refs(newsroom, note["evidence_refs"], f"coverage_context.{name}.evidence_refs")
            if not refs:
                raise EditorialValidationError("coverage assessment needs retained evidence")
            notes.append({"assessment": _text(note["assessment"], f"coverage_context.{name}.assessment"),
                          "evidence_refs": refs})
        result[name] = notes
    return result


def _report_findings(newsroom: Path, supplied: Any) -> list[dict]:
    result = []
    for index, finding in enumerate(_list(supplied, "findings")):
        value = _fields(finding, f"findings[{index}]", {
            "id", "claim", "material", "kind", "source_refs", "support", "limits",
        })
        material = value.get("material")
        if not isinstance(material, bool):
            raise EditorialValidationError(f"findings[{index}].material must be boolean")
        kind = _text(value.get("kind"), f"findings[{index}].kind")
        if kind not in {"observation", "attribution", "interpretation", "experiment"}:
            raise EditorialValidationError(f"findings[{index}].kind is not a Gazette finding kind")
        result.append({"id": _id(value.get("id"), f"findings[{index}].id"),
                       "claim": _text(value.get("claim"), f"findings[{index}].claim"),
                       "material": material, "kind": kind,
                       "source_refs": _validate_refs(newsroom, value.get("source_refs"), f"findings[{index}].source_refs"),
                       "support": _text(value.get("support"), f"findings[{index}].support"),
                       "limits": _text(value.get("limits"), f"findings[{index}].limits")})
    if len({item["id"] for item in result}) != len(result):
        raise EditorialValidationError("findings contains duplicate IDs")
    return result


def _public_url(value: Any, where: str) -> str:
    url = _text(value, where)
    parsed = urlsplit(url)
    if parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password:
        raise EditorialValidationError(f"{where} must be a public HTTPS URL")
    return url


_SOURCE_FIELDS = {
    "schema_version", "id", "origin", "public_url", "captured_at", "retrieval_outcome",
    "source_object", "revision", "content_type", "evidence_ref", "sha256",
}


def _source_provenance(newsroom: Path, reference: Any, where: str) -> tuple[str, dict]:
    citation_ref = _regular_ref(newsroom, reference, where)
    source = _fields(_read_json(newsroom, citation_ref, where), where, _SOURCE_FIELDS)
    if source.get("schema_version") != 1:
        raise EditorialValidationError(f"{where}.schema_version must be 1")
    _id(source.get("id"), f"{where}.id")
    _text(source.get("origin"), f"{where}.origin")
    _public_url(source.get("public_url"), f"{where}.public_url")
    _text(source.get("captured_at"), f"{where}.captured_at")
    _text(source.get("retrieval_outcome"), f"{where}.retrieval_outcome")
    _text(source.get("source_object"), f"{where}.source_object")
    _text(source.get("revision"), f"{where}.revision")
    _text(source.get("content_type"), f"{where}.content_type")
    evidence_ref = _regular_ref(newsroom, source.get("evidence_ref"), f"{where}.evidence_ref")
    digest = source.get("sha256")
    if not isinstance(digest, str) or _sha256_bytes((newsroom / evidence_ref).read_bytes()) != digest:
        raise EditorialValidationError(f"{where}.sha256 does not match retained source bytes")
    return citation_ref, source


def _citation_refs(newsroom: Path, value: Any, where: str, *, required: bool = True) -> list[str]:
    refs = [_source_provenance(newsroom, item, f"{where}[{index}]")[0]
            for index, item in enumerate(_list(value, where))]
    if required and not refs:
        raise EditorialValidationError(f"{where} must not be empty")
    return refs


_NAVIGATIONAL_LABEL = re.compile(
    r"how (?:this|the) (?:guide|story|article|report) works|overview|context|background|details|"
    r"sources|limits|comparison|evidence|before|after\Z", re.IGNORECASE,
)


def _label_citations(newsroom: Path, value: Any, where: str) -> list[str]:
    """Permit a deliberately small set of non-factual navigation labels uncited."""
    text = _text(value["text"], where + ".text")
    refs = _citation_refs(newsroom, value["citation_refs"], where + ".citation_refs", required=False)
    if not refs and not _NAVIGATIONAL_LABEL.fullmatch(text.strip()):
        raise EditorialValidationError(where + ".citation_refs must support a substantive label")
    return refs


def _asset_path(newsroom: Path, story_id: str, digest: str, where: str) -> Path:
    """Return a retained asset path only when no component is a symlink."""
    _id(story_id, where + ".story_id")
    path = newsroom / "stories" / story_id / "assets" / f"{digest}.png"
    try:
        relative = path.relative_to(newsroom)
    except ValueError:
        raise EditorialValidationError(where + " is outside the newsroom") from None
    current = newsroom
    for part in relative.parts:
        current /= part
        if current.is_symlink():
            raise EditorialValidationError(where + " must not traverse a symlink")
    return path


def _body(newsroom: Path, body: Any, story_id: str) -> list[dict]:
    result = []
    for index, element in enumerate(_list(body, "article.body")):
        item = _object(element, f"article.body[{index}]")
        kind = item.get("type")
        where = f"article.body[{index}]"
        if kind == "paragraph":
            value = _fields(item, where, {"type", "text", "citation_refs"})
            result.append({"type": kind, "text": _text(value["text"], where + ".text"),
                           "citation_refs": _citation_refs(newsroom, value["citation_refs"], where + ".citation_refs")})
        elif kind == "heading":
            value = _fields(item, where, {"type", "level", "text", "citation_refs"})
            if value["level"] not in (2, 3, 4): raise EditorialValidationError(where + ".level must be 2 through 4")
            result.append({"type": kind, "level": value["level"], "text": _text(value["text"], where + ".text"),
                           "citation_refs": _label_citations(newsroom, value, where)})
        elif kind == "list":
            value = _fields(item, where, {"type", "style", "items"})
            if value["style"] not in ("ordered", "unordered"): raise EditorialValidationError(where + ".style is invalid")
            items=[]
            for pos, entry in enumerate(_list(value["items"], where + ".items")):
                entry=_fields(entry, where + f".items[{pos}]", {"text", "citation_refs"})
                items.append({"text": _text(entry["text"], where + ".items.text"), "citation_refs": _citation_refs(newsroom, entry["citation_refs"], where + ".items.citation_refs")})
            if not items: raise EditorialValidationError(where + ".items must not be empty")
            result.append({"type": kind, "style": value["style"], "items": items})
        elif kind == "comparison":
            value = _fields(item, where, {"type", "headers", "rows"})
            def cells(raw, label, allow_empty=False):
                out=[]
                for pos, cell in enumerate(_list(raw, label)):
                    cell=_fields(cell, label + f"[{pos}]", {"text", "citation_refs"})
                    out.append({"text": _text(cell["text"], label + ".text"), "citation_refs": _citation_refs(newsroom, cell["citation_refs"], label + ".citation_refs", required=not allow_empty)})
                return out
            headers=cells(value["headers"], where + ".headers", allow_empty=True)
            for position, header in enumerate(headers):
                if not header["citation_refs"] and not _NAVIGATIONAL_LABEL.fullmatch(header["text"].strip()):
                    raise EditorialValidationError(where + f".headers[{position}].citation_refs must support a substantive label")
            if not headers: raise EditorialValidationError(where + ".headers must not be empty")
            rows=[cells(row, where + f".rows[{pos}]") for pos,row in enumerate(_list(value["rows"], where + ".rows"))]
            if not rows or any(len(row) != len(headers) for row in rows): raise EditorialValidationError(where + ".rows must match headers")
            result.append({"type":kind,"headers":headers,"rows":rows})
        elif kind == "figure":
            value=_fields(item, where, {"type","asset","alt","caption","citation_refs"})
            asset=_fields(value["asset"], where + ".asset", {"ref","sha256","media_type"})
            read_retained_png(newsroom, story_id, asset, where + ".asset")
            result.append({"type":kind,"asset":dict(asset),"alt":_text(value["alt"],where+".alt"),"caption":_text(value["caption"],where+".caption"),"citation_refs":_citation_refs(newsroom,value["citation_refs"],where+".citation_refs")})
        else: raise EditorialValidationError(where + ".type is not supported")
    if not result: raise EditorialValidationError("article.body must not be empty")
    return result


def write_article(newsroom: Path, supplied: Any, *, story_id: str = "unassigned") -> str:
    """Write a canonical immutable article and return its newsroom-relative reference."""
    source = _object(supplied, "article")
    v2 = source.get("schema_version") == 2
    source = _fields(source, "article", {"schema_version", "title", "standfirst", "body", "claims", "uncertainty", "disclosures", "byline"} if v2 else {"title", "standfirst", "paragraphs", "claims", "uncertainty", "disclosures", "byline"}, {"kind", "intended_reader"})
    paragraphs = []
    if not v2:
        for index, paragraph in enumerate(_list(source.get("paragraphs"), "article.paragraphs")):
            value = _fields(paragraph, f"article.paragraphs[{index}]", {"text", "citation_refs"})
            citations = [_source_provenance(newsroom, item, f"article.paragraphs[{index}].citation_refs[{position}]")[0]
                         for position, item in enumerate(_list(value.get("citation_refs"),
                                                              f"article.paragraphs[{index}].citation_refs"))]
            if not citations:
                raise EditorialValidationError(f"article.paragraphs[{index}].citation_refs must not be empty")
            paragraphs.append({"text": _text(value.get("text"), f"article.paragraphs[{index}].text"),
                               "citation_refs": citations})
    if not v2 and not paragraphs:
        raise EditorialValidationError("article.paragraphs must not be empty")
    claims = []
    for index, claim in enumerate(_list(source.get("claims"), "article.claims")):
        value = _fields(claim, f"article.claims[{index}]", {"id", "finding_ids", "material"})
        material = value.get("material")
        if not isinstance(material, bool):
            raise EditorialValidationError(f"article.claims[{index}].material must be boolean")
        findings = [_id(item, f"article.claims[{index}].finding_ids")
                    for item in _list(value.get("finding_ids"), f"article.claims[{index}].finding_ids")]
        if not findings:
            raise EditorialValidationError(f"article.claims[{index}].finding_ids must not be empty")
        claims.append({"id": _id(value.get("id"), f"article.claims[{index}].id"),
                       "finding_ids": findings, "material": material})
    if len({claim["id"] for claim in claims}) != len(claims):
        raise EditorialValidationError("article.claims contains duplicate IDs")
    document = {"schema_version": 2 if v2 else 1,
                "title": _text(source.get("title"), "article.title"), "standfirst": _text(source.get("standfirst"), "article.standfirst"), "claims": claims,
                "uncertainty": _text(source.get("uncertainty"), "article.uncertainty"),
                "disclosures": _text(source.get("disclosures"), "article.disclosures"), "byline": _text(source.get("byline"), "article.byline")}
    document["body" if v2 else "paragraphs"] = _body(newsroom, source["body"], story_id) if v2 else paragraphs
    if document["byline"] != "Gazette":
        raise EditorialValidationError("article.byline must be Gazette")
    for field in ("kind", "intended_reader"):
        if field in source:
            document[field] = _text(source[field], f"article.{field}")
    if "kind" in document and document["kind"] not in {"news", "explainer"}:
        raise EditorialValidationError("article.kind must be news or explainer")
    digest = _sha256_bytes(_json_bytes(document))
    _id(story_id, "article.story_id")
    return _immutable(newsroom, f"stories/{story_id}/articles", f"{digest}.json", document)


def _validate_article_findings(newsroom: Path, article_ref: str, findings: list[dict]) -> None:
    article = _read_json(newsroom, article_ref, "article")
    finding_ids = {finding["id"] for finding in findings}
    cited = {source for claim in article["claims"] for source in claim["finding_ids"]}
    unknown = sorted(cited - finding_ids)
    if unknown:
        raise EditorialValidationError("article claims cite unknown finding IDs: " + ", ".join(unknown))


def resolve_article_citations(newsroom: Path, article_ref: str) -> list[dict]:
    """Resolve an article's typed citations to immutable public-source provenance."""
    article = _read_json(Path(newsroom), article_ref, "article")
    citations = []
    if article.get("schema_version") == 2:
        parts=[]
        for index, element in enumerate(_list(article.get("body"), "article.body")):
            if element["type"] in {"paragraph", "heading", "figure"}: parts.append(({"element":index,"part":element["type"]}, element["citation_refs"]))
            elif element["type"] == "list": parts += [({"element":index,"part":"item","item":i}, item["citation_refs"]) for i,item in enumerate(element["items"])]
            elif element["type"] == "comparison": parts += [({"element":index,"part":"header","cell":i}, cell["citation_refs"]) for i,cell in enumerate(element["headers"])] + [({"element":index,"part":"cell","item":r,"cell":c}, cell["citation_refs"]) for r,row in enumerate(element["rows"]) for c,cell in enumerate(row)]
        for location, refs in parts:
            for reference in refs:
                citation_ref, provenance = _source_provenance(Path(newsroom), reference, "article.body citation")
                citations.append({"location":location,"citation_ref":citation_ref,"public_url":provenance["public_url"],"provenance":provenance})
        return citations
    for paragraph_index, paragraph in enumerate(_list(article.get("paragraphs"), "article.paragraphs")):
        value = _fields(paragraph, f"article.paragraphs[{paragraph_index}]", {"text", "citation_refs"})
        for citation_index, reference in enumerate(_list(value.get("citation_refs"),
                                                         f"article.paragraphs[{paragraph_index}].citation_refs")):
            citation_ref, provenance = _source_provenance(
                Path(newsroom), reference,
                f"article.paragraphs[{paragraph_index}].citation_refs[{citation_index}]",
            )
            citations.append({"citation_ref": citation_ref, "public_url": provenance["public_url"],
                              "provenance": provenance})
    return citations


def _validate_png(data: bytes) -> tuple[int, int]:
    """Accept one bounded, structurally complete PNG without image libraries."""
    if len(data) > 5 * 1024 * 1024:
        raise EditorialValidationError("PNG asset exceeds 5 MiB")
    if len(data) < 57 or data[:8] != b"\x89PNG\r\n\x1a\n":
        raise EditorialValidationError("asset is not a PNG")
    offset, width, height, saw_ihdr, saw_idat, saw_iend = 8, 0, 0, False, False, False
    bit_depth = color_type = interlace = None
    idat, idat_closed, palette_entries = [], False, None
    while offset < len(data):
        if offset + 12 > len(data):
            raise EditorialValidationError("asset has a truncated PNG chunk")
        length = int.from_bytes(data[offset:offset + 4], "big")
        end = offset + 12 + length
        if end > len(data):
            raise EditorialValidationError("asset has a truncated PNG chunk")
        kind, payload = data[offset + 4:offset + 8], data[offset + 8:offset + 8 + length]
        if (zlib.crc32(kind + payload) & 0xffffffff) != int.from_bytes(data[offset + 8 + length:end], "big"):
            raise EditorialValidationError("asset has an invalid PNG checksum")
        if (not all(65 <= byte <= 90 or 97 <= byte <= 122 for byte in kind)
                or 97 <= kind[2] <= 122):
            raise EditorialValidationError("asset has an invalid PNG chunk type")
        if not saw_ihdr:
            if kind != b"IHDR" or length != 13:
                raise EditorialValidationError("asset is not a PNG")
            width, height, saw_ihdr = int.from_bytes(payload[:4], "big"), int.from_bytes(payload[4:8], "big"), True
            bit_depth, color_type, compression, filtering, interlace = payload[8:]
            permitted_depths = {0: {1, 2, 4, 8, 16}, 2: {8, 16}, 3: {1, 2, 4, 8},
                                4: {8, 16}, 6: {8, 16}}
            if (color_type not in permitted_depths or bit_depth not in permitted_depths[color_type]
                    or compression != 0 or filtering != 0 or interlace not in {0, 1}):
                raise EditorialValidationError("asset has invalid PNG header fields")
        elif kind == b"IHDR":
            raise EditorialValidationError("asset has duplicate PNG header")
        elif kind == b"IDAT":
            if saw_iend or idat_closed:
                raise EditorialValidationError("asset has non-contiguous PNG image data")
            saw_idat = True
            idat.append(payload)
        elif kind == b"PLTE":
            if (saw_idat or palette_entries is not None or not payload or len(payload) % 3
                    or len(payload) // 3 > 256 or color_type in {0, 4}):
                raise EditorialValidationError("asset has an invalid PNG palette")
            palette_entries = len(payload) // 3
        elif kind == b"IEND":
            if length != 0 or end != len(data):
                raise EditorialValidationError("asset has an invalid PNG ending")
            saw_iend = True
        elif 65 <= kind[0] <= 90:
            raise EditorialValidationError("asset has an unknown critical PNG chunk")
        if saw_idat and kind != b"IDAT":
            idat_closed = True
        offset = end
    if not saw_iend or not saw_idat:
        raise EditorialValidationError("asset has incomplete PNG image data")
    if not width or not height or width * height > 16_000_000: raise EditorialValidationError("PNG dimensions exceed limit")
    if color_type == 3 and (palette_entries is None or palette_entries > 2 ** bit_depth):
        raise EditorialValidationError("indexed PNG asset has no palette")
    samples = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color_type]
    passes = ((0, 0, 1, 1),) if interlace == 0 else (
        (0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4),
        (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2),
    )
    passes_with_rows = []
    for x, y, step_x, step_y in passes:
        pass_width = (width - x + step_x - 1) // step_x if width > x else 0
        pass_height = (height - y + step_y - 1) // step_y if height > y else 0
        if pass_width and pass_height:
            row_bytes = (pass_width * samples * bit_depth + 7) // 8
            passes_with_rows.append((row_bytes, pass_height))
    expected = sum((row_bytes + 1) * pass_height for row_bytes, pass_height in passes_with_rows)
    try:
        inflater = zlib.decompressobj()
        pixels = inflater.decompress(b"".join(idat), expected + 1)
    except zlib.error as exc:
        raise EditorialValidationError(f"asset has invalid PNG image data: {exc}") from None
    if (not inflater.eof or inflater.unused_data or inflater.unconsumed_tail
            or len(pixels) != expected):
        raise EditorialValidationError("asset has invalid PNG image data")
    offset = 0
    bytes_per_pixel = max(1, (samples * bit_depth + 7) // 8)
    for row_bytes, pass_height in passes_with_rows:
        previous = bytearray(row_bytes)
        for _ in range(pass_height):
            filter_type = pixels[offset]
            if filter_type > 4:
                raise EditorialValidationError("asset has an invalid PNG filter")
            current = bytearray(pixels[offset + 1:offset + row_bytes + 1])
            for index in range(row_bytes):
                left = current[index - bytes_per_pixel] if index >= bytes_per_pixel else 0
                up = previous[index]
                up_left = previous[index - bytes_per_pixel] if index >= bytes_per_pixel else 0
                if filter_type == 1:
                    current[index] = (current[index] + left) & 0xff
                elif filter_type == 2:
                    current[index] = (current[index] + up) & 0xff
                elif filter_type == 3:
                    current[index] = (current[index] + ((left + up) // 2)) & 0xff
                elif filter_type == 4:
                    p, pa, pb, pc = left + up - up_left, 0, 0, 0
                    pa, pb, pc = abs(p - left), abs(p - up), abs(p - up_left)
                    predictor = left if pa <= pb and pa <= pc else up if pb <= pc else up_left
                    current[index] = (current[index] + predictor) & 0xff
            if color_type == 3:
                for byte in current:
                    for shift in range(8 - bit_depth, -1, -bit_depth):
                        if (byte >> shift) & ((1 << bit_depth) - 1) >= palette_entries:
                            raise EditorialValidationError("indexed PNG asset has an out-of-range palette index")
            previous = current
            offset += row_bytes + 1
    return width, height


def read_retained_png(newsroom: Path, story_id: str, asset: Any, where: str) -> bytes:
    """Read one canonical PNG descriptor through the same validation as retention."""
    value = _fields(asset, where, {"ref", "sha256", "media_type"})
    digest = value.get("sha256")
    expected = f"stories/{story_id}/assets/{digest}.png"
    if (value.get("media_type") != "image/png" or value.get("ref") != expected
            or not re.fullmatch(r"[0-9a-f]{64}", str(digest))):
        raise EditorialValidationError(where + " is not a derived PNG descriptor")
    path = _asset_path(newsroom, story_id, digest, where)
    if not path.is_file():
        raise EditorialValidationError(where + " is not a retained regular PNG")
    data = path.read_bytes()
    if _sha256_bytes(data) != digest:
        raise EditorialValidationError(where + " bytes do not match retained PNG")
    _validate_png(data)
    return data


def _additional_assets(newsroom: Path, story_id: str, supplied: Any) -> list[dict]:
    result=[]
    for index,item in enumerate(_list(supplied, "assets")):
        value=_fields(item, f"assets[{index}]", {"id","body_base64"}); _id(value["id"], f"assets[{index}].id")
        try: data=base64.b64decode(_text(value["body_base64"], f"assets[{index}].body_base64"), validate=True)
        except ValueError as exc: raise EditorialValidationError(f"assets[{index}].body_base64 is not base64: {exc}") from None
        _validate_png(data); digest=_sha256_bytes(data); ref=f"stories/{story_id}/assets/{digest}.png"; path=_asset_path(newsroom, story_id, digest, "PNG asset path")
        path.parent.mkdir(parents=True,exist_ok=True)
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise EditorialValidationError("PNG asset path must be a regular file")
        if path.exists() and path.read_bytes()!=data: raise EditorialValidationError("PNG asset collision")
        if not path.exists(): path.write_bytes(data)
        result.append({"ref":ref,"sha256":digest,"media_type":"image/png"})
    if len({item["sha256"] for item in result}) != len(result):
        raise EditorialValidationError("assets contains duplicate PNG bytes")
    return result


def _additional_sources(newsroom: Path, story_id: str, supplied: Any) -> list[str]:
    """Retain newly collected public source bytes and their immutable provenance."""
    sources = []
    for index, item in enumerate(_list(supplied, "sources")):
        value = _fields(item, f"sources[{index}]", {
            "id", "origin", "public_url", "captured_at", "retrieval_outcome", "source_object",
            "revision", "content_type", "body_base64",
        })
        source_id = _id(value.get("id"), f"sources[{index}].id")
        try:
            body = base64.b64decode(_text(value.get("body_base64"), f"sources[{index}].body_base64"),
                                    validate=True)
        except ValueError as exc:
            raise EditorialValidationError(f"sources[{index}].body_base64 is not base64: {exc}") from None
        digest = _sha256_bytes(body)
        evidence = newsroom / "evidence" / digest
        if evidence.exists():
            if evidence.read_bytes() != body:
                raise EditorialValidationError("source evidence digest collision")
        else:
            with evidence.open("xb") as handle:
                handle.write(body)
                handle.flush()
                os.fsync(handle.fileno())
        document = {
            "schema_version": 1, "id": source_id,
            "origin": _text(value.get("origin"), f"sources[{index}].origin"),
            "public_url": _public_url(value.get("public_url"), f"sources[{index}].public_url"),
            "captured_at": _text(value.get("captured_at"), f"sources[{index}].captured_at"),
            "retrieval_outcome": _text(value.get("retrieval_outcome"), f"sources[{index}].retrieval_outcome"),
            "source_object": _text(value.get("source_object"), f"sources[{index}].source_object"),
            "revision": _text(value.get("revision"), f"sources[{index}].revision"),
            "content_type": _text(value.get("content_type"), f"sources[{index}].content_type"),
            "evidence_ref": f"evidence/{digest}", "sha256": digest,
        }
        sources.append(_immutable(newsroom, f"stories/{story_id}/sources", f"{source_id}.json", document))
    if len(set(sources)) != len(sources):
        raise EditorialValidationError("sources contains duplicate IDs")
    return sources


def _experiments(newsroom: Path, supplied: Any) -> list[dict]:
    """Validate optional direct-experiment records without judging their conclusion."""
    experiments = []
    for index, item in enumerate(_list(supplied, "experiments")):
        value = _fields(item, f"experiments[{index}]", {
            "id", "question", "method", "commands", "versions", "conditions", "environment",
            "inputs", "observations", "outputs", "result", "limits", "artifact_refs",
        })
        versions = _object(value.get("versions"), f"experiments[{index}].versions")
        if not all(isinstance(key, str) and key and isinstance(version, str) and version
                   for key, version in versions.items()):
            raise EditorialValidationError(f"experiments[{index}].versions must map names to text")
        environment = _object(value.get("environment"), f"experiments[{index}].environment")
        if not all(isinstance(key, str) and key and isinstance(entry, str) and entry.strip()
                   for key, entry in environment.items()):
            raise EditorialValidationError(f"experiments[{index}].environment must map names to text")
        experiments.append({
            "id": _id(value.get("id"), f"experiments[{index}].id"),
            "question": _text(value.get("question"), f"experiments[{index}].question"),
            "method": _text(value.get("method"), f"experiments[{index}].method"),
            "commands": [_text(entry, f"experiments[{index}].commands")
                         for entry in _list(value.get("commands"), f"experiments[{index}].commands")],
            "versions": dict(versions),
            "conditions": [_text(entry, f"experiments[{index}].conditions")
                           for entry in _list(value.get("conditions"), f"experiments[{index}].conditions")],
            "environment": dict(environment),
            "inputs": [_text(entry, f"experiments[{index}].inputs")
                       for entry in _list(value.get("inputs"), f"experiments[{index}].inputs")],
            "observations": [_text(entry, f"experiments[{index}].observations")
                             for entry in _list(value.get("observations"), f"experiments[{index}].observations")],
            "outputs": [_text(entry, f"experiments[{index}].outputs")
                        for entry in _list(value.get("outputs"), f"experiments[{index}].outputs")],
            "result": _text(value.get("result"), f"experiments[{index}].result"),
            "limits": _text(value.get("limits"), f"experiments[{index}].limits"),
            "artifact_refs": _validate_refs(newsroom, value.get("artifact_refs"), f"experiments[{index}].artifact_refs"),
        })
    if len({item["id"] for item in experiments}) != len(experiments):
        raise EditorialValidationError("experiments contains duplicate IDs")
    return experiments


def _dossier(newsroom: Path, record: dict, *, story_id: str, commission: dict,
             source_findings: list[dict], article_ref: str | None, challenge: dict | None,
             dispositions: list[dict], decision: dict | None, revisit_condition: str | None,
             reporting_gaps: list[str] | None = None, additional_sources: list[str] | None = None,
             experiments: list[dict] | None = None) -> str:
    prior_ref = record.get("dossier_ref")
    revision, predecessor = _next_revision(newsroom, prior_ref, "dossier predecessor")
    if predecessor:
        prior = _read_json(newsroom, predecessor, "dossier predecessor")
        if prior.get("story_id") != story_id:
            raise EditorialValidationError("dossier story ID changed within a commission")
    document = {"schema_version": 1, "story_id": story_id, "revision": revision,
                "predecessor": predecessor, "cycle_id": record.get("active_cycle"),
                "baseline_ref": record.get("baseline_ref"), "brief_ref": record.get("brief_ref"),
                "commission": commission, "source_findings": source_findings,
                "article_ref": article_ref, "challenge": challenge,
                "dispositions": dispositions, "decision": decision,
                "revisit_condition": revisit_condition,
                "reporting_gaps": list(reporting_gaps or []),
                "additional_sources": list(additional_sources or []),
                "experiments": list(experiments or [])}
    return _immutable(newsroom, f"stories/{story_id}/revisions", f"{revision}.json", document)


def preview_manifest(newsroom: Path, reference: Any) -> dict:
    """Read one immutable preview manifest and verify every retained input it names."""
    ref = _regular_ref(newsroom, reference, "preview manifest")
    value = _fields(_read_json(newsroom, ref, "preview manifest"), "preview manifest", {
        "schema_version", "article", "dossier", "renderer", "base_url", "files",
    })
    if value["schema_version"] != 1:
        raise EditorialValidationError("preview manifest.schema_version must be 1")
    for name in ("article", "dossier"):
        pair = _fields(value[name], f"preview manifest.{name}", {"ref", "sha256"})
        if pair != _digest_ref(newsroom, pair["ref"]):
            raise EditorialValidationError(f"preview manifest {name} digest mismatch")
    if value["renderer"] != "gazette.publish/1":
        raise EditorialValidationError("preview manifest has an unknown renderer")
    _public_url(value["base_url"], "preview manifest.base_url")
    files = _object(value["files"], "preview manifest.files")
    if not files:
        raise EditorialValidationError("preview manifest.files must not be empty")
    for path, digest in files.items():
        if not isinstance(path, str) or not re.fullmatch(r"(?:site-[0-9a-f]{64}\.css|stories/[A-Za-z0-9][A-Za-z0-9._-]{0,127}/(?:index\.html|assets/[0-9a-f]{64}\.png))", path):
            raise EditorialValidationError("preview manifest has an invalid visible-file path")
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise EditorialValidationError("preview manifest has an invalid visible-file digest")
        if _sha256_bytes((newsroom / _regular_ref(newsroom, f"previews/{Path(ref).stem}/{path}", "preview file")).read_bytes()) != digest:
            raise EditorialValidationError("preview manifest visible-file digest mismatch")
    article = _read_json(newsroom, value["article"]["ref"], "preview article")
    story = Path(value["article"]["ref"]).parts[1]
    expected = {f"stories/{story}/index.html"}
    expected.update(element["asset"]["ref"] for element in article.get("body", [])
                    if isinstance(element, dict) and element.get("type") == "figure")
    stylesheets = {path for path in files if re.fullmatch(r"site-[0-9a-f]{64}\.css", path)}
    if len(stylesheets) != 1 or set(files) != expected | stylesheets:
        raise EditorialValidationError("preview manifest does not cover exactly the rendered presentation files")
    return {"ref": ref, "sha256": _sha256_bytes((newsroom / ref).read_bytes()), **value}


def associate_preview(newsroom: Path, record: dict, reference: str) -> dict:
    """Attach a validated draft preview to the challenging record without publishing it."""
    manifest = preview_manifest(newsroom, reference)
    if record.get("stage") != "challenging":
        raise EditorialValidationError("a preview may be prepared only for a challenging draft")
    if manifest["article"] != _digest_ref(newsroom, record.get("article_ref")):
        raise EditorialValidationError("preview manifest does not name the current draft article")
    if manifest["dossier"] != _digest_ref(newsroom, record.get("dossier_ref")):
        raise EditorialValidationError("preview manifest does not name the current reporting dossier")
    updated = _cycle_update(record, preview_ref=manifest["ref"], editorial_contract=3)
    return _write_record(newsroom, record, updated)


def _previous_dossier(newsroom: Path, record: dict) -> dict:
    reference = record.get("dossier_ref")
    if not isinstance(reference, str):
        raise EditorialValidationError("the commission has no saved story dossier")
    return _read_json(newsroom, reference, "saved dossier")


def expected_inputs(newsroom: Path, record: dict, stage: str) -> dict:
    """Return the exact durable input digests a stage must echo on return."""
    if stage not in _STAGE_BEFORE:
        raise EditorialValidationError(f"unknown editorial stage {stage}")
    record_path = newsroom / "record.json"
    if not record_path.is_file():
        raise EditorialValidationError("record.json is missing")
    values = {"record": {"ref": "record.json", "sha256": _sha256_bytes(record_path.read_bytes())}}
    baseline = record.get("baseline_ref")
    if isinstance(baseline, str):
        values["baseline"] = _digest_ref(newsroom, baseline)
    for name, key in (("brief", "brief_ref"), ("dossier", "dossier_ref"), ("article", "article_ref"),
                      ("selection_context", "selection_context_ref"), ("preview", "preview_ref")):
        reference = record.get(key)
        if isinstance(reference, str):
            values[name] = _digest_ref(newsroom, reference)
    return values


def _validate_expected(newsroom: Path, record: dict, stage: str, outcome: dict) -> None:
    supplied = _object(outcome.get("expected_inputs"), "outcome.expected_inputs")
    expected = expected_inputs(newsroom, record, stage)
    if supplied != expected:
        raise EditorialValidationError("outcome.expected_inputs is stale or does not match saved inputs")


def _decision(value: Any, allowed: set[str]) -> dict:
    source = _fields(value, "decision", {"kind", "reason", "revisit_condition"}, {"article_ref"})
    kind = _text(source.get("kind"), "decision.kind")
    if kind not in allowed:
        raise EditorialValidationError("decision.kind is not valid for this editorial stage")
    result = {"kind": kind, "reason": _text(source.get("reason"), "decision.reason"),
              "revisit_condition": _text(source.get("revisit_condition"), "decision.revisit_condition")}
    if "article_ref" in source:
        result["article_ref"] = source["article_ref"]
    return result


def _cycle_update(record: dict, **values: Any) -> dict:
    result = dict(record)
    result.update(values)
    cycles = dict(record.get("cycles") or {})
    cycle_id = result.get("active_cycle")
    if isinstance(cycle_id, str):
        previous = dict(cycles.get(cycle_id) or {})
        previous.update({key: result.get(key) for key in ("stage", "baseline_ref", "brief_ref", "dossier_ref",
                                                            "article_ref", "preview_ref", "editorial_outcome", "return_ref")})
        return_ref = result.get("return_ref")
        if isinstance(return_ref, str):
            returns = list(previous.get("return_refs") or [])
            if return_ref not in returns:
                returns.append(return_ref)
            previous["return_refs"] = returns
        cycles[cycle_id] = previous
    result["cycles"] = cycles
    return result


def _write_record(newsroom: Path, current: dict, next_record: dict) -> dict:
    replace_record(newsroom, next_record, current["revision"])
    return json.loads((newsroom / "record.json").read_text(encoding="utf-8"))


def _select(newsroom: Path, record: dict, outcome: dict) -> dict:
    if record.get("editorial_contract") in {2, 3}:
        coverage = _coverage_context(newsroom, outcome.get("brief", {}).get("coverage_context"))
        if coverage["observation_context"] != _digest_ref(newsroom, record["selection_context_ref"]):
            raise EditorialValidationError("selection must assess the assigned observation context")
    brief_ref = _brief(newsroom, record.get("brief_ref"), outcome.get("brief"), updated_by="selection")
    decision = _decision(outcome.get("decision"), {"commission", "hold", "decline"})
    _validate_refs(newsroom, outcome.get("evidence"), "outcome.evidence")
    if decision["kind"] == "commission":
        supplied = _fields(outcome.get("dossier"), "outcome.dossier", {
            "story_id", "commission", "source_findings", "challenge", "dispositions",
        })
        if supplied["source_findings"] != [] or supplied["challenge"] is not None or supplied["dispositions"] != []:
            raise EditorialValidationError("selection dossier must not predeclare reporting or challenge artifacts")
        story_id = _id(supplied.get("story_id"), "outcome.dossier.story_id")
        prior_story = newsroom / "stories" / story_id / "revisions" / "1.json"
        if prior_story.exists():
            saved_story = _read_json(newsroom, prior_story.relative_to(newsroom).as_posix(), "prior story")
            if saved_story.get("cycle_id") != record.get("active_cycle"):
                raise EditorialValidationError("a historical story identifier cannot be recommissioned")
        selection_sources = _additional_sources(newsroom, story_id, outcome.get("sources", []))
        commission = _commission(newsroom, supplied.get("commission"))
        if record.get("editorial_contract") in {2, 3}:
            if not {"kind", "intended_reader", "selection_rationale", "coverage_context"} <= commission.keys():
                raise EditorialValidationError("commission needs kind, intended reader, coverage context and selection rationale")
            if commission["coverage_context"] != coverage:
                raise EditorialValidationError("commission and brief must preserve the same coverage assessment")
        dossier_ref = _dossier(newsroom, _cycle_update(record, brief_ref=brief_ref), story_id=story_id,
                               commission=commission, source_findings=[], article_ref=None,
                               challenge=None, dispositions=[], decision=decision,
                               revisit_condition=decision["revisit_condition"], additional_sources=selection_sources)
        return _cycle_update(record, active_story=story_id, stage="reporting", brief_ref=brief_ref,
                             dossier_ref=dossier_ref, article_ref=None, editorial_outcome=None)
    if outcome.get("dossier") is not None:
        raise EditorialValidationError("selection hold or decline cannot create a commission dossier")
    return _cycle_update(record, stage="settled", brief_ref=brief_ref,
                         editorial_outcome={"kind": decision["kind"], **decision}, article_ref=None)


def _report(newsroom: Path, record: dict, outcome: dict) -> dict:
    prior = _previous_dossier(newsroom, record)
    sources = list(prior.get("additional_sources", [])) + _additional_sources(newsroom, prior["story_id"], outcome.get("sources", []))
    findings = _report_findings(newsroom, outcome.get("findings"))
    _validate_refs(newsroom, outcome.get("evidence"), "outcome.evidence")
    gaps = [_text(item, "gaps") for item in _list(outcome.get("gaps"), "gaps")]
    _additional_assets(newsroom, prior["story_id"], outcome.get("assets", []))
    experiments = _experiments(newsroom, outcome.get("experiments", []))
    article_ref = None
    if outcome.get("article") is not None:
        if record.get("editorial_contract") == 2:
            for field in ("kind", "intended_reader"):
                if outcome["article"].get(field) != prior["commission"].get(field):
                    raise EditorialValidationError(f"article.{field} must match its commission")
        article_ref = write_article(newsroom, outcome["article"], story_id=prior["story_id"])
        _validate_article_findings(newsroom, article_ref, findings)
    revisit = _text(outcome.get("revisit_condition"), "revisit_condition")
    dossier_ref = _dossier(newsroom, record, story_id=prior["story_id"], commission=prior["commission"],
                           source_findings=findings, article_ref=article_ref, challenge=None,
                           dispositions=[], decision=None, revisit_condition=revisit,
                           reporting_gaps=gaps, additional_sources=sources, experiments=experiments)
    return _cycle_update(record, stage="challenging" if article_ref else "disposing",
                         dossier_ref=dossier_ref, article_ref=article_ref)


def _challenge(newsroom: Path, record: dict, outcome: dict) -> dict:
    prior = _previous_dossier(newsroom, record)
    article_ref = record.get("article_ref")
    if not isinstance(article_ref, str):
        raise EditorialValidationError("challenge requires the reporter's exact article")
    findings = []
    article = _read_json(newsroom, article_ref, "challenged article")
    preview_ref = record.get("preview_ref")
    if record.get("editorial_contract") == 3 and not isinstance(preview_ref, str):
        raise EditorialValidationError("challenge requires a complete rendered preview")
    manifest = preview_manifest(newsroom, preview_ref) if isinstance(preview_ref, str) else None
    if manifest is not None:
        if manifest["article"] != _digest_ref(newsroom, article_ref) or manifest["dossier"] != _digest_ref(newsroom, record["dossier_ref"]):
            raise EditorialValidationError("preview manifest does not match the challenged article and dossier")
    claim_ids = {claim["id"] for claim in article.get("claims", [])}
    for index, finding in enumerate(_list(outcome.get("findings"), "challenge.findings")):
        source = _fields(finding, f"challenge.findings[{index}]", {
            "id", "affected_claim_ids", "article_ref", "dossier_ref", "material", "evidence_refs",
            "finding", "resolution_condition",
        })
        affected = [_id(item, f"challenge.findings[{index}].affected_claim_ids")
                    for item in _list(source.get("affected_claim_ids"), f"challenge.findings[{index}].affected_claim_ids")]
        if not set(affected) <= claim_ids:
            raise EditorialValidationError("challenge finding names an unknown article claim")
        material = source.get("material")
        if not isinstance(material, bool):
            raise EditorialValidationError(f"challenge.findings[{index}].material must be boolean")
        checked_article = _regular_ref(newsroom, source.get("article_ref"), f"challenge.findings[{index}].article_ref")
        checked_dossier = _regular_ref(newsroom, source.get("dossier_ref"), f"challenge.findings[{index}].dossier_ref")
        if checked_article != article_ref or checked_dossier != record.get("dossier_ref"):
            raise EditorialValidationError("challenge must identify the exact saved article and dossier")
        findings.append({"id": _id(source.get("id"), f"challenge.findings[{index}].id"),
                         "affected_claim_ids": affected, "article_ref": checked_article,
                         "dossier_ref": checked_dossier, "material": material,
                         "evidence_refs": _validate_refs(newsroom, source.get("evidence_refs"), f"challenge.findings[{index}].evidence_refs"),
                         "finding": _text(source.get("finding"), f"challenge.findings[{index}].finding"),
                         "resolution_condition": _text(source.get("resolution_condition"), f"challenge.findings[{index}].resolution_condition")})
    if len({item["id"] for item in findings}) != len(findings):
        raise EditorialValidationError("challenge.findings contains duplicate IDs")
    limits = [_text(item, "challenge.examination_limits")
              for item in _list(outcome.get("examination_limits"), "challenge.examination_limits")]
    _validate_refs(newsroom, outcome.get("evidence"), "outcome.evidence")
    challenge = {"article_ref": article_ref, "dossier_ref": record["dossier_ref"],
                 "findings": findings, "examination_limits": limits}
    if manifest is not None:
        challenge["preview"] = {"ref": preview_ref, "sha256": manifest["sha256"]}
    if record.get("editorial_contract") in {2, 3} or "reader_assessment_ref" in outcome:
        reference = _regular_ref(newsroom, outcome.get("reader_assessment_ref"), "reader_assessment_ref")
        required_assessment = {"schema_version", "article", "intended_reader", *_READER_FIELDS}
        if isinstance(preview_ref, str):
            required_assessment.add("preview")
        assessment = _fields(_read_json(newsroom, reference, "reader assessment"), "reader_assessment",
                             required_assessment)
        if assessment["schema_version"] != 1:
            raise EditorialValidationError("reader_assessment.schema_version must be 1")
        for field in _READER_FIELDS:
            _text(assessment[field], f"reader_assessment.{field}")
        if (assessment.get("article") != _digest_ref(newsroom, article_ref)
                or assessment.get("intended_reader") != article.get("intended_reader")
                or reference != _reader_assessment_path(record)):
            raise EditorialValidationError("reader assessment does not match the exact challenged article")
        if isinstance(preview_ref, str) and assessment.get("preview") != _digest_ref(newsroom, preview_ref):
            raise EditorialValidationError("reader assessment does not match the exact challenged preview")
        challenge["reader_assessment"] = _digest_ref(newsroom, reference)
    dossier_ref = _dossier(newsroom, record, story_id=prior["story_id"], commission=prior["commission"],
                           source_findings=prior["source_findings"], article_ref=article_ref,
                           challenge=challenge, dispositions=[], decision=None,
                           revisit_condition=prior.get("revisit_condition"),
                           reporting_gaps=prior.get("reporting_gaps", []),
                           additional_sources=prior.get("additional_sources", []),
                           experiments=prior.get("experiments", []))
    return _cycle_update(record, stage="disposing", dossier_ref=dossier_ref)


def _dispositions(newsroom: Path, supplied: Any, challenge: dict) -> list[dict]:
    values = []
    for index, item in enumerate(_list(supplied, "dispositions")):
        source = _fields(item, f"dispositions[{index}]", {"finding_id", "status", "evidence_refs", "reason"})
        status = _text(source.get("status"), f"dispositions[{index}].status")
        if status not in {"resolved", "unresolved", "not-material"}:
            raise EditorialValidationError(f"dispositions[{index}].status is not valid")
        values.append({"finding_id": _id(source.get("finding_id"), f"dispositions[{index}].finding_id"),
                       "status": status,
                       "evidence_refs": _validate_refs(newsroom, source.get("evidence_refs"), f"dispositions[{index}].evidence_refs"),
                       "reason": _text(source.get("reason"), f"dispositions[{index}].reason")})
    if len({item["finding_id"] for item in values}) != len(values):
        raise EditorialValidationError("dispositions contains duplicate finding IDs")
    finding_ids = {item["id"] for item in challenge.get("findings", [])}
    unknown = {item["finding_id"] for item in values} - finding_ids
    if unknown:
        raise EditorialValidationError("disposition names an unknown challenge finding")
    material = {item["id"] for item in challenge.get("findings", []) if item["material"]}
    covered = {item["finding_id"] for item in values}
    if not material <= covered:
        raise EditorialValidationError("every material challenge finding needs an editorial disposition")
    return values


def _edit(newsroom: Path, record: dict, outcome: dict) -> dict:
    prior = _previous_dossier(newsroom, record)
    decision = _decision(outcome.get("decision"), {"approve", "hold", "decline"})
    _validate_refs(newsroom, outcome.get("evidence"), "outcome.evidence")
    article_ref = record.get("article_ref")
    challenge = prior.get("challenge")
    if article_ref is None:
        if decision["kind"] == "approve":
            raise EditorialValidationError("an editor cannot approve when reporting returned no supported draft")
        if outcome.get("dispositions") not in (None, []):
            raise EditorialValidationError("there is no challenge finding to dispose of without an article")
        dispositions = []
    else:
        if not isinstance(challenge, dict):
            raise EditorialValidationError("an article needs a separate saved challenge before disposition")
        if record.get("editorial_contract") == 3:
            preview_ref = record.get("preview_ref")
            if not isinstance(preview_ref, str):
                raise EditorialValidationError("approval requires the challenged preview")
            manifest = preview_manifest(newsroom, preview_ref)
            if challenge.get("preview") != {"ref": preview_ref, "sha256": manifest["sha256"]}:
                raise EditorialValidationError("approval may select only the exact preview the challenger examined")
            if manifest["article"] != _digest_ref(newsroom, article_ref) or manifest["dossier"] != _digest_ref(newsroom, challenge.get("dossier_ref")):
                raise EditorialValidationError("approval preview does not match the challenged inputs")
        if decision["kind"] == "approve":
            selected = decision.get("article_ref")
            if selected != challenge.get("article_ref") or selected != article_ref:
                raise EditorialValidationError("approval may select only the exact article the challenger examined")
        elif "article_ref" in decision:
            raise EditorialValidationError("only an approval may select an article")
        dispositions = _dispositions(newsroom, outcome.get("dispositions"), challenge)
        if decision["kind"] == "approve":
            unresolved = [item["finding_id"] for item in dispositions
                          if item["finding_id"] in {f["id"] for f in challenge["findings"] if f["material"]}
                          and item["status"] != "resolved"]
            if unresolved:
                raise EditorialValidationError("an unresolved material challenge finding blocks approval")
    brief_ref = _brief(newsroom, record.get("brief_ref"), outcome.get("brief"), updated_by="disposition")
    dossier_record = _cycle_update(record, brief_ref=brief_ref)
    dossier_ref = _dossier(newsroom, dossier_record, story_id=prior["story_id"], commission=prior["commission"],
                           source_findings=prior["source_findings"], article_ref=article_ref,
                           challenge=challenge, dispositions=dispositions, decision=decision,
                           revisit_condition=decision["revisit_condition"],
                           reporting_gaps=prior.get("reporting_gaps", []),
                           additional_sources=prior.get("additional_sources", []),
                           experiments=prior.get("experiments", []))
    result_kind = "approved" if decision["kind"] == "approve" else decision["kind"]
    return _cycle_update(record, stage="settled", brief_ref=brief_ref, dossier_ref=dossier_ref,
                         editorial_outcome={**decision, "kind": result_kind,
                                            "dossier": _digest_ref(newsroom, dossier_ref)})


def _blocked_return(newsroom: Path, record: dict, stage: str, outcome: dict) -> dict:
    """Record a detectable prerequisite failure without manufacturing an editorial verdict."""
    _validate_expected(newsroom, record, stage, outcome)
    blocked = _fields(outcome.get("blocked"), "outcome.blocked", {"reason", "evidence_refs"})
    evidence = _validate_refs(newsroom, blocked.get("evidence_refs"), "outcome.blocked.evidence_refs")
    return _cycle_update(record, stage="blocked", blocker={
        "kind": "stage_prerequisite", "stage": stage,
        "reason": _text(blocked.get("reason"), "outcome.blocked.reason"),
        "evidence_refs": evidence, "expected_inputs": outcome["expected_inputs"],
    }, editorial_outcome=None)


def _return_artifact(newsroom: Path, stage: str, outcome: dict) -> str:
    """Keep the full accepted vocabulary of a stage return, not only its normalized projections."""
    document = {"schema_version": 1, "stage": stage, "outcome": outcome}
    digest = _sha256_bytes(_json_bytes(document))
    return _immutable(newsroom, "returns", f"{digest}.json", document)


def _with_return_artifact(newsroom: Path, next_record: dict, stage: str, outcome: dict) -> dict:
    return _cycle_update(next_record, return_ref=_return_artifact(newsroom, stage, outcome))


def prepare_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any) -> dict:
    """Validate one return and save its immutable artifacts without activating its root transition."""
    newsroom = Path(newsroom)
    if stage not in _STAGE_BEFORE:
        raise EditorialValidationError(f"unknown editorial stage {stage}")
    if record.get("stage") != _STAGE_BEFORE[stage]:
        raise EditorialValidationError(f"stage {stage} cannot run from record stage {record.get('stage')!r}")
    returned = _object(outcome, "outcome")
    if returned.get("schema_version") != 1:
        raise EditorialValidationError("outcome.schema_version must be 1")
    if "blocked" in returned:
        _fields(returned, "outcome", {"schema_version", "expected_inputs", "blocked"})
        return _with_return_artifact(newsroom, _blocked_return(newsroom, record, stage, returned),
                                     stage, returned)
    _fields(returned, "outcome", _OUTCOME_REQUIRED[stage],
            _OUTCOME_FIELDS[stage] - _OUTCOME_REQUIRED[stage])
    _validate_expected(newsroom, record, stage, returned)
    transitions = {"select": _select, "report": _report, "challenge": _challenge, "edit": _edit}
    return _with_return_artifact(newsroom, transitions[stage](newsroom, record, returned),
                                 stage, returned)


def apply_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any) -> dict:
    """Validate one returned stage, save immutable artifacts, then replace the root record."""
    newsroom = Path(newsroom)
    next_record = prepare_stage_outcome(newsroom, record, stage, outcome)
    return _write_record(newsroom, record, next_record)


_READER_FIELDS = {"opening_understanding", "whole_story_understanding",
                  "unanswered_questions", "detail_and_context"}


def _reader_assessment_path(record: dict) -> str:
    article_ref = record.get("article_ref")
    if not isinstance(article_ref, str):
        raise EditorialValidationError("reader assessment requires an article")
    return f"stories/{_id(record.get('active_story'), 'story')}/reader-assessments/{Path(article_ref).name}"


def save_reader_assessment(newsroom: Path, record: dict, supplied: Any) -> str:
    """Retain the first reading before dossier/source examination in this challenge.

    This binds the recorded judgment to immutable article bytes; reading order is
    an editorial practice, not a claim that file access can prove comprehension.
    """
    if record.get("stage") != "challenging":
        raise EditorialValidationError("reader assessment belongs to the challenge stage")
    value = _fields(supplied, "reader_assessment", _READER_FIELDS)
    article = _read_json(newsroom, record["article_ref"], "article")
    document = {"schema_version": 1, "article": _digest_ref(newsroom, record["article_ref"]),
                "intended_reader": _text(article.get("intended_reader"), "article.intended_reader"),
                **{key: _text(value[key], f"reader_assessment.{key}") for key in value}}
    preview_ref = record.get("preview_ref")
    if record.get("editorial_contract") == 3:
        if not isinstance(preview_ref, str):
            raise EditorialValidationError("reader assessment requires a complete rendered preview")
        manifest = preview_manifest(newsroom, preview_ref)
        if manifest["article"] != document["article"] or manifest["dossier"] != _digest_ref(newsroom, record.get("dossier_ref")):
            raise EditorialValidationError("reader assessment preview does not match the challenge inputs")
        document["preview"] = {"ref": preview_ref, "sha256": manifest["sha256"]}
    path = Path(_reader_assessment_path(record))
    return _immutable(newsroom, path.parent.as_posix(), path.name, document)
