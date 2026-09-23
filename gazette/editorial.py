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

from .records import RecordConflict, replace_record, write_immutable_artifact
from .render import RENDERER, RenderError, digests, render_files


class EditorialValidationError(ValueError):
    """A returned editorial artifact cannot advance the saved commission."""


_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")
# Editorial contract 8 carries one explicit working story framing from
# selection through writing and final editing.  The framing is supported by
# retained evidence; its editorial quality remains editorial judgment, not validation.
EDITORIAL_CONTRACT = 8
_STAGE_BEFORE = {"find": "observed", "commission": "found", "investigate": "investigating", "write": "writing",
                 "challenge": "challenging", "edit": "disposing"}
_OUTCOME_FIELDS = {
    "find": {"schema_version", "expected_inputs", "developments", "observation_limits", "candidates",
             "decision", "story", "beats", "evidence", "sources"},
    "commission": {"schema_version", "expected_inputs", "decision", "commission", "beats", "evidence", "sources"},
    "challenge": {"schema_version", "expected_inputs", "findings", "examination_limits", "evidence", "reader_assessment_ref"},
}
_OUTCOME_REQUIRED = {
    "find": {"schema_version", "expected_inputs", "developments", "observation_limits", "candidates",
             "decision", "beats", "evidence"},
    "commission": {"schema_version", "expected_inputs", "decision", "evidence"},
    "challenge": {"schema_version", "expected_inputs", "findings", "examination_limits", "evidence", "reader_assessment_ref"},
}
# Editing returns exactly one closed variant.  Every variant accounts for every
# finding; only an approval selects a final article and its rendered page.
_EDIT_COMMON = {"schema_version", "expected_inputs", "decision", "beats", "evidence",
                "editor_findings", "dispositions"}
_EDIT_VARIANTS = {
    "approve": ({"article", "final_render"}, {"assets", "framing"}),
    "investigation_request": ({"request"}, {"article", "assets", "framing"}),
    "decline": (set(), set()),
}
# Investigation returns a complete evidence basis; empty collections are explicit.
_INVESTIGATE_FIELDS = {
    "schema_version", "expected_inputs", "findings", "finding_changes", "contradictions", "gaps",
    "open_questions", "sources", "experiments", "evidence", "revisit_condition", "request_response",
}
# Writing returns exactly one closed variant.  None of them accepts new evidence.
_WRITE_COMMON = {"schema_version", "expected_inputs", "kind", "evidence"}
_WRITE_VARIANTS = {
    "article": ({"article", "reader_pass", "framing"}, {"assets"}),
    "narrowed_article": ({"article", "narrowing", "reader_pass", "framing"}, {"assets"}),
    "investigation_request": ({"request"}, set()),
    "unresolved": ({"reason", "gap_ids", "revisit_condition"}, set()),
}


def _json_bytes(value: Any) -> bytes:
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)
            + "\n").encode("utf-8")


def _json_compact(value: Any) -> bytes:
    """The compact form that names a content-addressed preview."""
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                       allow_nan=False) + "\n").encode("utf-8")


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


def _framing(supplied: Any, where: str, validate_refs) -> dict:
    """Validate the one working account of what belongs above the fold.

    Mechanical validation covers only its exact shape, nonempty text and
    evidence association.  Whether the proposed attraction is interesting,
    honest or reflected in an article remains editorial judgment.
    """
    value = _fields(supplied, where, {"attraction", "above_the_fold", "limits", "evidence_refs"})
    limits = [_text(item, f"{where}.limits[{index}]")
              for index, item in enumerate(_list(value["limits"], where + ".limits"))]
    evidence_refs = validate_refs(value["evidence_refs"], where + ".evidence_refs")
    if not evidence_refs:
        raise EditorialValidationError(f"{where}.evidence_refs must not be empty")
    return {"attraction": _text(value["attraction"], where + ".attraction"),
            "above_the_fold": _text(value["above_the_fold"], where + ".above_the_fold"),
            "limits": limits, "evidence_refs": evidence_refs}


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


def _write_artifact(newsroom: Path, reference: str, payload: bytes) -> str:
    try:
        return write_immutable_artifact(newsroom, reference, payload)
    except RecordConflict as exc:
        raise EditorialValidationError(str(exc)) from None


def _immutable(newsroom: Path, directory: str, name: str, value: dict) -> str:
    return _write_artifact(newsroom, f"{directory}/{name}", _json_bytes(value))


class _Pending:
    """Immutable artifacts an outcome would write, validated before any is written.

    Every acceptance validates completely while collecting its artifacts here,
    and a preflight discards them.  Acceptance then commits them through the
    one immutable writer before the root record names any of them.
    Re-deriving the same outcome yields identical bytes, so a repeat after
    interruption completes once; different bytes are a collision.
    """

    def __init__(self, newsroom: Path):
        self.newsroom = newsroom
        self.files: dict[str, bytes] = {}

    def add(self, reference: str, payload: bytes) -> str:
        if self.files.get(reference, payload) != payload:
            raise EditorialValidationError(f"immutable artifact collision at {reference}")
        target = self.newsroom / reference
        if target.is_symlink() or (target.exists() and (not target.is_file() or target.read_bytes() != payload)):
            raise EditorialValidationError(f"immutable artifact collision at {reference}")
        self.files[reference] = payload
        return reference

    def json(self, reference: str, value: Any) -> str:
        return self.add(reference, _json_bytes(value))

    def ref(self, value: Any, where: str) -> str:
        """Validate a reference to an existing artifact or to one this outcome writes."""
        if isinstance(value, str) and value in self.files:
            return value
        reference = _regular_ref(self.newsroom, value, where)
        if reference == "record.json":
            raise EditorialValidationError(f"{where} cannot name the mutable root record")
        return reference

    def refs(self, values: Any, where: str) -> list[str]:
        return [self.ref(value, f"{where}[{index}]") for index, value in enumerate(_list(values, where))]

    def digest(self, reference: str) -> str:
        if reference in self.files:
            return _sha256_bytes(self.files[reference])
        return _sha256_bytes((self.newsroom / reference).read_bytes())

    def commit(self) -> None:
        for reference, payload in self.files.items():
            _write_artifact(self.newsroom, reference, payload)


def _commission_document(pending: _Pending, value: Any) -> dict:
    source = _fields(value, "dossier.commission", {
        "question", "reader_value", "return_condition", "source_boundary", "initial_evidence", "constraints",
        "kind", "intended_reader", "narrowing",
    })
    fields = ("question", "reader_value", "return_condition")
    result = {field: _text(source.get(field), f"dossier.commission.{field}") for field in fields}
    result["source_boundary"] = pending.refs(source.get("source_boundary"), "dossier.commission.source_boundary")
    result["initial_evidence"] = pending.refs(source.get("initial_evidence"), "dossier.commission.initial_evidence")
    result["constraints"] = [_text(item, "dossier.commission.constraints")
                             for item in _list(source.get("constraints"), "dossier.commission.constraints")]
    for field in ("kind", "intended_reader"):
        result[field] = _text(source[field], f"dossier.commission.{field}")
    if result["kind"] not in {"news", "explainer"}:
        raise EditorialValidationError("commission.kind must be news or explainer")
    narrowing = source["narrowing"]
    result["narrowing"] = None if narrowing is None else _text(narrowing, "dossier.commission.narrowing")
    return result


def _findings(pending: _Pending, supplied: Any) -> list[dict]:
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
                       "source_refs": pending.refs(value.get("source_refs"), f"findings[{index}].source_refs"),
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


class _ArticleRules:
    """Cite only admitted source descriptors; show only assets this return can prove.

    Writing shows exactly the PNGs it supplies.  Editing may also keep a figure
    the story already retains: its descriptor is loaded and verified against the
    retained bytes rather than uploaded again, and the loaded bytes join
    ``assets`` so the same article renders identically.
    """

    def __init__(self, admitted_sources: set[str], assets: dict[str, bytes], *,
                 retained_story: str | None = None):
        self.admitted_sources = admitted_sources
        self.assets = assets
        self.retained_story = retained_story


def _citation_refs(newsroom: Path, value: Any, where: str, *, required: bool = True,
                   rules: _ArticleRules | None = None) -> list[str]:
    refs = [_source_provenance(newsroom, item, f"{where}[{index}]")[0]
            for index, item in enumerate(_list(value, where))]
    if rules is not None:
        for index, reference in enumerate(refs):
            if reference not in rules.admitted_sources:
                raise EditorialValidationError(
                    f"{where}[{index}] cites a source descriptor the assigned dossier has not admitted")
    if required and not refs:
        raise EditorialValidationError(f"{where} must not be empty")
    return refs


_NAVIGATIONAL_LABEL = re.compile(
    r"how (?:this|the) (?:guide|story|article|report) works|overview|context|background|details|"
    r"sources|limits|comparison|evidence|before|after\Z", re.IGNORECASE,
)


def _label_citations(newsroom: Path, value: Any, where: str, rules: _ArticleRules | None = None) -> list[str]:
    """Permit a deliberately small set of non-factual navigation labels uncited."""
    text = _text(value["text"], where + ".text")
    refs = _citation_refs(newsroom, value["citation_refs"], where + ".citation_refs", required=False, rules=rules)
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


def _body(newsroom: Path, body: Any, story_id: str, rules: _ArticleRules | None = None) -> list[dict]:
    result = []
    for index, element in enumerate(_list(body, "article.body")):
        item = _object(element, f"article.body[{index}]")
        kind = item.get("type")
        where = f"article.body[{index}]"
        if kind == "paragraph":
            value = _fields(item, where, {"type", "text", "citation_refs"})
            result.append({"type": kind, "text": _text(value["text"], where + ".text"),
                           "citation_refs": _citation_refs(newsroom, value["citation_refs"], where + ".citation_refs", rules=rules)})
        elif kind == "heading":
            value = _fields(item, where, {"type", "level", "text", "citation_refs"})
            if value["level"] not in (2, 3, 4): raise EditorialValidationError(where + ".level must be 2 through 4")
            result.append({"type": kind, "level": value["level"], "text": _text(value["text"], where + ".text"),
                           "citation_refs": _label_citations(newsroom, value, where, rules)})
        elif kind == "list":
            value = _fields(item, where, {"type", "style", "items"})
            if value["style"] not in ("ordered", "unordered"): raise EditorialValidationError(where + ".style is invalid")
            items=[]
            for pos, entry in enumerate(_list(value["items"], where + ".items")):
                entry=_fields(entry, where + f".items[{pos}]", {"text", "citation_refs"})
                items.append({"text": _text(entry["text"], where + ".items.text"), "citation_refs": _citation_refs(newsroom, entry["citation_refs"], where + ".items.citation_refs", rules=rules)})
            if not items: raise EditorialValidationError(where + ".items must not be empty")
            result.append({"type": kind, "style": value["style"], "items": items})
        elif kind == "comparison":
            value = _fields(item, where, {"type", "headers", "rows"})
            def cells(raw, label, allow_empty=False):
                out=[]
                for pos, cell in enumerate(_list(raw, label)):
                    cell=_fields(cell, label + f"[{pos}]", {"text", "citation_refs"})
                    out.append({"text": _text(cell["text"], label + ".text"), "citation_refs": _citation_refs(newsroom, cell["citation_refs"], label + ".citation_refs", required=not allow_empty, rules=rules)})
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
            if rules is None:
                read_retained_png(newsroom, story_id, asset, where + ".asset")
            elif asset.get("ref") in rules.assets:
                if (asset.get("media_type") != "image/png"
                        or asset.get("sha256") != _sha256_bytes(rules.assets[asset["ref"]])):
                    raise EditorialValidationError(where + ".asset must be a PNG supplied in this return")
            elif rules.retained_story is not None:
                rules.assets[asset["ref"]] = read_retained_png(newsroom, rules.retained_story, asset,
                                                               where + ".asset")
            else:
                raise EditorialValidationError(where + ".asset must be a PNG supplied in this writing return")
            result.append({"type":kind,"asset":dict(asset),"alt":_text(value["alt"],where+".alt"),"caption":_text(value["caption"],where+".caption"),"citation_refs":_citation_refs(newsroom,value["citation_refs"],where+".citation_refs",rules=rules)})
        else: raise EditorialValidationError(where + ".type is not supported")
    if not result: raise EditorialValidationError("article.body must not be empty")
    return result


def write_article(newsroom: Path, supplied: Any, *, story_id: str = "unassigned") -> str:
    """Write a canonical immutable article and return its newsroom-relative reference."""
    document = _article_document(newsroom, supplied, story_id)
    return _immutable(newsroom, f"stories/{story_id}/articles", f"{_sha256_bytes(_json_bytes(document))}.json", document)


def _article_document(newsroom: Path, supplied: Any, story_id: str, rules: _ArticleRules | None = None) -> dict:
    """Validate an article without writing it; its digest names the canonical article."""
    _id(story_id, "article.story_id")
    source = _object(supplied, "article")
    version = source.get("schema_version", 1)
    if version not in (1, 2):
        raise EditorialValidationError("article.schema_version must be 1 or 2")
    v2 = version == 2
    # A saved article is itself a valid input, so an editor that keeps the
    # article unchanged returns the same document and the same canonical ref.
    source = _fields(source, "article",
                     {"title", "standfirst", "claims", "uncertainty", "disclosures", "byline", "establishes"}
                     | ({"body"} if v2 else {"paragraphs"}),
                     {"kind", "intended_reader", "schema_version"})
    paragraphs = []
    if not v2:
        for index, paragraph in enumerate(_list(source.get("paragraphs"), "article.paragraphs")):
            value = _fields(paragraph, f"article.paragraphs[{index}]", {"text", "citation_refs"})
            citations = _citation_refs(newsroom, value.get("citation_refs"), f"article.paragraphs[{index}].citation_refs",
                                       rules=rules)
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
    document["establishes"] = [_text(item, "article.establishes")
                                for item in _list(source.get("establishes"), "article.establishes")]
    if not document["establishes"]:
        raise EditorialValidationError("article.establishes must not be empty")
    document["body" if v2 else "paragraphs"] = _body(newsroom, source["body"], story_id, rules) if v2 else paragraphs
    if document["byline"] != "Gazette":
        raise EditorialValidationError("article.byline must be Gazette")
    for field in ("kind", "intended_reader"):
        if field in source:
            document[field] = _text(source[field], f"article.{field}")
    if "kind" in document and document["kind"] not in {"news", "explainer"}:
        raise EditorialValidationError("article.kind must be news or explainer")
    return document


def resolve_article_citations(newsroom: Path, article_ref: str) -> list[dict]:
    """Resolve an article's typed citations to immutable public-source provenance."""
    return article_citations(newsroom, _read_json(Path(newsroom), article_ref, "article"))


def article_citations(newsroom: Path, article: dict) -> list[dict]:
    """Resolve the typed citations of an article document, saved or not, in rendering order."""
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


def _retain_assets(newsroom: Path, story_id: str, supplied: Any, pending: _Pending) -> tuple[list[dict], dict[str, bytes]]:
    """Validate supplied PNG presentation assets and add them to the pending artifacts."""
    result, data_by_ref = [], {}
    for index, item in enumerate(_list(supplied, "assets")):
        value = _fields(item, f"assets[{index}]", {"id", "body_base64"})
        _id(value["id"], f"assets[{index}].id")
        try:
            data = base64.b64decode(_text(value["body_base64"], f"assets[{index}].body_base64"), validate=True)
        except ValueError as exc:
            raise EditorialValidationError(f"assets[{index}].body_base64 is not base64: {exc}") from None
        _validate_png(data)
        digest = _sha256_bytes(data)
        _asset_path(newsroom, story_id, digest, "PNG asset path")
        reference = pending.add(f"stories/{story_id}/assets/{digest}.png", data)
        if reference in data_by_ref:
            raise EditorialValidationError("assets contains duplicate PNG bytes")
        data_by_ref[reference] = data
        result.append({"ref": reference, "sha256": digest, "media_type": "image/png"})
    return result, data_by_ref


def _retain_sources(newsroom: Path, story_id: str, supplied: Any, pending: _Pending,
                    *, directory: str | None = None) -> list[str]:
    """Validate newly collected public source bytes and their immutable provenance as pending artifacts."""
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
        pending.add(f"evidence/{digest}", body)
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
        reference = f"{directory or f'stories/{story_id}/sources'}/{source_id}.json"
        if reference in sources:
            raise EditorialValidationError("sources contains duplicate IDs")
        sources.append(pending.json(reference, document))
    return sources


def _experiments(pending: _Pending, supplied: Any) -> list[dict]:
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
            "artifact_refs": pending.refs(value.get("artifact_refs"), f"experiments[{index}].artifact_refs"),
        })
    if len({item["id"] for item in experiments}) != len(experiments):
        raise EditorialValidationError("experiments contains duplicate IDs")
    return experiments


# Cumulative dossier content carries forward to every later revision.  The
# per-revision fields (finding_changes, the request/response association,
# dispositions and decision) describe only the transition that wrote them.
_DOSSIER_CARRIED = ("story", "selection", "beat_ref", "framing", "commission", "source_findings", "contradictions", "gaps", "open_questions",
                    "additional_sources", "experiments", "retained_evidence", "writing_result",
                    "article_ref", "challenge", "edit_notes", "revisit_condition")


def _dossier_ref(story_id: str, revision: int) -> str:
    return f"stories/{story_id}/revisions/{revision}.json"


def _inventory(pending: _Pending, references: Iterable[str], prior: list[dict] | None = None) -> list[dict]:
    """The dossier's cumulative retained-evidence inventory, sorted by reference.

    Only named references are admitted, never every file in the newsroom.  An
    admitted artifact keeps its recorded digest; changed bytes are an error.
    """
    entries = {entry["ref"]: entry["sha256"] for entry in (prior or [])}
    for reference in references:
        digest = pending.digest(pending.ref(reference, "retained evidence"))
        if entries.get(reference, digest) != digest:
            raise EditorialValidationError(f"retained evidence {reference} changed after it was admitted")
        entries[reference] = digest
    return [{"ref": reference, "sha256": entries[reference]} for reference in sorted(entries)]


def _verified_inventory(newsroom: Path, dossier: dict) -> list[dict]:
    """Return a dossier's retained-evidence inventory after checking every retained byte."""
    inventory = _list(dossier.get("retained_evidence"), "dossier.retained_evidence")
    for entry in inventory:
        entry = _fields(entry, "dossier.retained_evidence entry", {"ref", "sha256"})
        try:
            current = _digest_ref(newsroom, entry["ref"])
        except EditorialValidationError:
            raise EditorialValidationError(f"retained evidence {entry['ref']} is missing") from None
        if current != entry:
            raise EditorialValidationError(f"retained evidence {entry['ref']} does not match its admitted digest")
    return inventory


def verified_reader_assessment(newsroom: Path, challenge: Any) -> dict:
    """Return a challenge's saved reader assessment pair after re-checking its bytes and binding.

    Edit and publication rely on this first reading, so it must still be the
    exact saved assessment of the challenged article and preview.
    """
    challenge = _object(challenge, "challenge")
    saved = _fields(challenge.get("reader_assessment"), "challenge.reader_assessment", {"ref", "sha256"})
    try:
        current = _digest_ref(newsroom, saved["ref"])
    except EditorialValidationError:
        raise EditorialValidationError("the challenger's reader assessment is missing") from None
    if current != saved:
        raise EditorialValidationError("the challenger's reader assessment changed after challenge")
    assessment = _read_json(newsroom, saved["ref"], "reader assessment")
    if (assessment.get("article") != _digest_ref(newsroom, challenge.get("article_ref"))
            or assessment.get("preview") != challenge.get("preview")):
        raise EditorialValidationError("the reader assessment does not bind the challenged article and preview")
    return saved


def _next_dossier(pending: _Pending, record: dict, prior: dict, **changes: Any) -> str:
    """Write the next dossier revision, preserving its commission and evidence."""
    document = {key: prior[key] for key in _DOSSIER_CARRIED}
    document.update({
        "schema_version": 4, "story_id": prior["story_id"], "revision": prior["revision"] + 1,
        "predecessor": record.get("dossier_ref"), "cycle_id": record.get("active_cycle"),
        "baseline_ref": record.get("baseline_ref"),
        "finding_changes": [], "investigation_request": None, "investigation_response": None,
        "editor_findings": [], "dispositions": [], "decision": None,
    })
    story = prior.get("story") or {}
    beat = story.get("beat")
    if isinstance(beat, str):
        document["beat_ref"] = (record.get("beat_refs") or {}).get(beat, prior.get("beat_ref"))
    unknown = set(changes) - set(document)
    if unknown:
        raise AssertionError(f"undefined dossier fields {sorted(unknown)}")
    document.update(changes)
    return pending.json(_dossier_ref(prior["story_id"], document["revision"]), document)


def preview_manifest(newsroom: Path, reference: Any) -> dict:
    """Read one immutable preview manifest and verify every retained input it names.

    A preview binds the exact article, renderer, base URL and visible bytes of
    one rendered page.  It deliberately does not bind a dossier revision: the
    challenge records the dossier it read, and an approval is the editor's
    reading of this page.
    """
    ref = _regular_ref(newsroom, reference, "preview manifest")
    value = _fields(_read_json(newsroom, ref, "preview manifest"), "preview manifest", {
        "schema_version", "article", "renderer", "base_url", "files",
    })
    if value["schema_version"] != 1:
        raise EditorialValidationError("preview manifest.schema_version must be 1")
    pair = _fields(value["article"], "preview manifest.article", {"ref", "sha256"})
    if pair != _digest_ref(newsroom, pair["ref"]):
        raise EditorialValidationError("preview manifest article digest mismatch")
    if value["renderer"] != RENDERER:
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
    if record.get("editorial_contract") != EDITORIAL_CONTRACT:
        raise EditorialValidationError(f"a preview may be associated only with a contract-{EDITORIAL_CONTRACT} "
                                       "commission")
    if manifest["article"] != _digest_ref(newsroom, record.get("article_ref")):
        raise EditorialValidationError("preview manifest does not name the current draft article")
    updated = _cycle_update(record, preview_ref=manifest["ref"])
    return _write_record(newsroom, record, updated)


def _previous_dossier(newsroom: Path, record: dict) -> dict:
    reference = record.get("dossier_ref")
    if not isinstance(reference, str):
        raise EditorialValidationError("the commission has no saved story dossier")
    dossier = _read_json(newsroom, reference, "saved dossier")
    if dossier.get("schema_version") != 4:
        raise EditorialValidationError("the saved dossier is not a current story dossier")
    return dossier


def expected_inputs(newsroom: Path, record: dict, stage: str) -> dict:
    """Return the exact durable input digests a stage must echo on return.

    Besides the root record and its named artifacts, a current-contract stage binds
    its original commission, any pending investigation request and a digest of
    the dossier's retained-evidence inventory.  Computing it verifies every
    retained evidence byte, so altered evidence cannot advance a stage.
    """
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
                      ("change_context", "change_context_ref"), ("coverage_index", "coverage_index_ref"),
                      ("selection", "selection_ref"), ("preview", "preview_ref"),
                      ("commission", "commission_ref"), ("investigation_request", "investigation_request_ref")):
        reference = record.get(key)
        if isinstance(reference, str):
            values[name] = _digest_ref(newsroom, reference)
    beats = record.get("beat_refs") or {}
    if not isinstance(beats, dict):
        raise EditorialValidationError("record.beat_refs must be an object")
    values["beats"] = {beat: _digest_ref(newsroom, reference)
                       for beat, reference in sorted(beats.items())}
    dossier_ref = record.get("dossier_ref")
    if record.get("editorial_contract") == EDITORIAL_CONTRACT and isinstance(dossier_ref, str):
        dossier = _read_json(newsroom, dossier_ref, "saved dossier")
        if dossier.get("schema_version") == 4:
            inventory = _verified_inventory(newsroom, dossier)
            values["retained_evidence"] = {"entries": len(inventory), "sha256": _sha256_bytes(_json_bytes(inventory))}
            if isinstance(dossier.get("challenge"), dict):
                values["reader_assessment"] = verified_reader_assessment(newsroom, dossier["challenge"])
    return values


def _validate_expected(newsroom: Path, record: dict, stage: str, outcome: dict) -> None:
    supplied = _object(outcome.get("expected_inputs"), "outcome.expected_inputs")
    expected = expected_inputs(newsroom, record, stage)
    if supplied != expected:
        raise EditorialValidationError("outcome.expected_inputs is stale or does not match saved inputs")


def _decision(value: Any, allowed: set[str], optional: Iterable[str] = (), *,
              revisit_optional: bool = False) -> dict:
    """Normalize one stage decision; ``revisit_optional`` admits an explicit null condition.

    A finished story has nothing to revisit, so editing states a condition only
    when new evidence could make the same work worth selecting again.
    """
    source = _fields(value, "decision", {"kind", "reason", "revisit_condition"}, optional)
    kind = _text(source.get("kind"), "decision.kind")
    if kind not in allowed:
        raise EditorialValidationError("decision.kind is not valid for this editorial stage")
    revisit = source.get("revisit_condition")
    if revisit is not None or not revisit_optional:
        revisit = _text(revisit, "decision.revisit_condition")
    result = {"kind": kind, "reason": _text(source.get("reason"), "decision.reason"),
              "revisit_condition": revisit}
    for field in optional:
        if field in source:
            result[field] = source[field]
    return result


# Cycle history records what outlives the commission: which story it was, what
# it decided and which observation and beat memory it left.  Working pointers --
# dossier, article, preview, selection, request and return artifacts -- are
# removed when the commission ends, so history never names them.
_CYCLE_HISTORY = ("stage", "active_story", "baseline_ref", "change_context_ref", "coverage_index_ref",
                  "beat_refs", "editorial_outcome", "editorial_contract")


def _cycle_update(record: dict, **values: Any) -> dict:
    result = dict(record)
    result.update(values)
    cycles = dict(record.get("cycles") or {})
    cycle_id = result.get("active_cycle")
    if isinstance(cycle_id, str):
        previous = dict(cycles.get(cycle_id) or {})
        previous.update({key: result.get(key) for key in _CYCLE_HISTORY})
        cycles[cycle_id] = previous
    result["cycles"] = cycles
    return result


def _write_record(newsroom: Path, current: dict, next_record: dict) -> dict:
    replace_record(newsroom, next_record, current["revision"])
    return json.loads((newsroom / "record.json").read_text(encoding="utf-8"))


def _source_evidence(newsroom: Path, pending: _Pending, reference: str) -> str | None:
    """Return the evidence blob a retained source descriptor names, if readable."""
    try:
        payload = pending.files.get(reference) or (newsroom / reference).read_bytes()
        value = json.loads(payload)
    except (OSError, ValueError):
        return None
    return value.get("evidence_ref") if isinstance(value, dict) else None


def _delivered_stories(newsroom: Path, record: dict) -> set[str]:
    from .coverage import delivered_story_ids

    reference = record.get("coverage_index_ref")
    if not isinstance(reference, str):
        return set()
    return delivered_story_ids(_read_json(newsroom, reference, "coverage index"))


def _assumptions(supplied: Any, where: str, delivered: set[str]) -> list[dict]:
    result = []
    for index, item in enumerate(_list(supplied, where)):
        item_where = f"{where}[{index}]"
        value = _fields(item, item_where, {"concept", "established_by"})
        established = []
        for position, story in enumerate(_list(value["established_by"], item_where + ".established_by")):
            story_id = _id(story, f"{item_where}.established_by[{position}]")
            if story_id not in delivered:
                raise EditorialValidationError(
                    f"{item_where}.established_by[{position}] names undelivered story {story_id}")
            established.append(story_id)
        result.append({"concept": _text(value["concept"], item_where + ".concept"),
                       "established_by": established})
    return result


def _known_story_ids(record: dict, delivered: set[str]) -> set[str]:
    """Story identities this newsroom has committed to: delivered, active or historical.

    Beat state and cycle history name stories long after their working material
    is removed, so identity comes from the record and the coverage index rather
    than from a surviving dossier file.
    """
    known = set(delivered)
    for key in ("active_story", "story_id"):
        value = record.get(key)
        if isinstance(value, str):
            known.add(value)
    for entry in (record.get("cycles") or {}).values():
        if not isinstance(entry, dict):
            continue
        for key in ("active_story", "story_id"):
            value = entry.get(key)
            if isinstance(value, str):
                known.add(value)
    return known


def _beat_revisions(pending: _Pending, record: dict, supplied: Any, *, delivered: set[str],
                    updated_by: str) -> dict[str, str]:
    from .beats import validate_beat_state

    states = _object(supplied, "beats")
    refs = dict(record.get("beat_refs") or {})
    known = _known_story_ids(record, delivered)
    for beat_id, state in states.items():
        beat = _id(beat_id, "beats key")
        refs[beat] = validate_beat_state(
            pending, beat, state, delivered=delivered, known_stories=known, updated_by=updated_by,
            cycle_id=record.get("active_cycle"), predecessor_ref=refs.get(beat),
        )
    return refs


def _find(newsroom: Path, record: dict, outcome: dict, pending: _Pending, _return_ref: str,
          _base_url: str | None = None) -> dict:
    decision = _decision(outcome.get("decision"), {"select", "hold", "decline"}, {"candidate_id"})
    if decision["kind"] == "select":
        story_value = _fields(outcome.get("story"), "story", {"story_id", "beat", "framing"})
        story_id = _id(story_value["story_id"], "story.story_id")
        story_beat = _id(story_value["beat"], "story.beat")
        framing_value = story_value["framing"]
    else:
        if "candidate_id" in decision:
            raise EditorialValidationError("only a select decision may name candidate_id")
        if "story" in outcome:
            raise EditorialValidationError("only a select decision may return story")
        story_id = None
        story_beat = None
        framing_value = None

    source_owner = story_id or record.get("active_cycle")
    source_dir = None if story_id else f"selections/{record.get('active_cycle')}/sources"
    sources = _retain_sources(newsroom, source_owner, outcome.get("sources", []), pending, directory=source_dir)
    framing = (_framing(framing_value, "story.framing", pending.refs)
               if framing_value is not None else None)
    delivered = _delivered_stories(newsroom, record)
    developments = []
    for index, item in enumerate(_list(outcome.get("developments"), "developments")):
        where = f"developments[{index}]"
        value = _fields(item, where, {"id", "statement", "new_to", "evidence_refs"})
        new_to = [_text(entry, where + ".new_to") for entry in _list(value["new_to"], where + ".new_to")]
        if not new_to or not set(new_to) <= {"world", "gazette", "readers"}:
            raise EditorialValidationError(f"{where}.new_to must be a nonempty subset of world, gazette and readers")
        refs = pending.refs(value["evidence_refs"], where + ".evidence_refs")
        if not refs:
            raise EditorialValidationError(f"{where}.evidence_refs must not be empty")
        developments.append({"id": _id(value["id"], where + ".id"),
                             "statement": _text(value["statement"], where + ".statement"),
                             "new_to": new_to, "evidence_refs": refs})
    _unique(developments, "developments")

    candidates = []
    for index, item in enumerate(_list(outcome.get("candidates"), "candidates")):
        where = f"candidates[{index}]"
        value = _fields(item, where, {"id", "proposition", "kind", "evidence_refs", "contained_by",
                                      "assumes", "why_now", "what_follows", "disposition"})
        kind = _text(value["kind"], where + ".kind")
        if kind not in {"news", "explainer"}:
            raise EditorialValidationError(f"{where}.kind must be news or explainer")
        refs = pending.refs(value["evidence_refs"], where + ".evidence_refs")
        if not refs:
            raise EditorialValidationError(f"{where}.evidence_refs must not be empty")
        contained = value["contained_by"]
        if contained is not None:
            contained = _id(contained, where + ".contained_by")
        disposition = _fields(value["disposition"], where + ".disposition", {"kind", "reason"})
        disposition_kind = _text(disposition["kind"], where + ".disposition.kind")
        if disposition_kind not in {"selected", "folded", "lead", "dropped"}:
            raise EditorialValidationError(f"{where}.disposition.kind is not valid")
        candidates.append({"id": _id(value["id"], where + ".id"),
                           "proposition": _text(value["proposition"], where + ".proposition"),
                           "kind": kind, "evidence_refs": refs, "contained_by": contained,
                           "assumes": _assumptions(value["assumes"], where + ".assumes", delivered),
                           "why_now": _text(value["why_now"], where + ".why_now"),
                           "what_follows": _text(value["what_follows"], where + ".what_follows"),
                           "disposition": {"kind": disposition_kind,
                                           "reason": _text(disposition["reason"], where + ".disposition.reason")}})
    _unique(candidates, "candidates")
    by_id = {candidate["id"]: candidate for candidate in candidates}
    for candidate in candidates:
        parent = candidate["contained_by"]
        if parent is not None and (parent == candidate["id"] or parent not in by_id):
            raise EditorialValidationError(
                f"candidate {candidate['id']} contained_by must name another candidate")
        seen = {candidate["id"]}
        while parent is not None:
            if parent in seen:
                raise EditorialValidationError("candidate contained_by relationships must not be circular")
            seen.add(parent)
            parent = by_id[parent]["contained_by"]

    selected = [item for item in candidates if item["disposition"]["kind"] == "selected"]
    if decision["kind"] == "select":
        if len(selected) != 1:
            raise EditorialValidationError("a select decision requires exactly one selected candidate")
        candidate_id = _id(decision.get("candidate_id"), "decision.candidate_id")
        if selected[0]["id"] != candidate_id:
            raise EditorialValidationError("decision.candidate_id must name the selected candidate")
        if story_beat not in _object(outcome.get("beats"), "beats"):
            raise EditorialValidationError(f"selected story beat {story_beat} must be present in beats")
        # Story identity is newsroom memory, not a surviving dossier file: a
        # finished commission's working material is removed, but its identifier
        # stays committed through coverage and cycle history.
        committed = _known_story_ids(record, delivered) - {record.get("active_story")}
        if story_id in committed:
            raise EditorialValidationError("a historical story identifier cannot be recommissioned")
    else:
        if selected or any(item["disposition"]["kind"] == "folded" for item in candidates):
            raise EditorialValidationError("hold and decline decisions cannot select or fold candidates")

    returned_beats = _object(outcome.get("beats"), "beats")
    if not returned_beats:
        raise EditorialValidationError("find beats must not be empty")
    beat_refs = _beat_revisions(pending, record if story_id is None else {**record, "active_story": story_id},
                                outcome.get("beats"), delivered=delivered, updated_by="find")
    for candidate in candidates:
        if candidate["disposition"]["kind"] != "lead":
            continue
        beats = [returned_beats[story_beat]] if story_beat is not None else returned_beats.values()
        if not any(candidate["id"] in {lead.get("id") for lead in state.get("leads", [])}
                   for state in beats):
            raise EditorialValidationError(f"lead candidate {candidate['id']} is missing from returned beat leads")

    evidence = pending.refs(outcome.get("evidence"), "outcome.evidence")
    # Framing is working material kept only in the dossier.  The selection
    # record is admitted support that publication packages retain, so it never
    # carries the framing.
    selection_story = None
    if story_id is not None:
        chosen = selected[0]
        selection_story = {"story_id": story_id, "beat": story_beat,
                           **{key: chosen[key] for key in ("proposition", "kind", "assumes", "contained_by",
                                                          "why_now", "what_follows")},
                           "folded": [item["id"] for item in candidates
                                      if item["disposition"]["kind"] == "folded"]}
    selection = {"schema_version": 1, "cycle_id": record.get("active_cycle"),
                 "developments": developments,
                 "observation_limits": _text(outcome.get("observation_limits"), "observation_limits"),
                 "candidates": candidates, "decision": decision, "evidence": evidence,
                 "beats": {beat: beat_refs[beat] for beat in returned_beats}}
    if selection_story is not None:
        selection["story"] = selection_story
    selection_ref = pending.json(f"selections/{record.get('active_cycle')}.json", selection)
    if story_id is None:
        return _cycle_update(record, stage="settled", beat_refs=beat_refs, selection_ref=selection_ref,
                             dossier_ref=None, commission_ref=None, article_ref=None,
                             editorial_outcome=dict(decision))

    admitted = [record.get("baseline_ref"), record.get("change_context_ref"), record.get("coverage_index_ref"),
                selection_ref, *evidence, *sources,
                *(_source_evidence(newsroom, pending, reference) for reference in sources)]
    admitted += [ref for item in developments for ref in item["evidence_refs"]]
    admitted += [ref for item in candidates for ref in item["evidence_refs"]]
    admitted += framing["evidence_refs"]
    document = {
        "schema_version": 4, "story_id": story_id, "revision": 1, "predecessor": None,
        "cycle_id": record.get("active_cycle"), "baseline_ref": record.get("baseline_ref"),
        "story": selection_story, "selection": {"ref": selection_ref, "sha256": pending.digest(selection_ref)},
        "beat_ref": beat_refs[story_beat], "framing": framing, "commission": None,
        "source_findings": [], "finding_changes": [], "contradictions": [], "gaps": [], "open_questions": [],
        "additional_sources": sources, "experiments": [],
        "retained_evidence": _inventory(pending, [ref for ref in admitted if isinstance(ref, str)]),
        "investigation_request": None, "investigation_response": None, "writing_result": None,
        "article_ref": None, "challenge": None, "edit_notes": None, "editor_findings": [],
        "dispositions": [], "decision": decision,
        "revisit_condition": decision["revisit_condition"],
    }
    dossier_ref = pending.json(_dossier_ref(story_id, 1), document)
    return _cycle_update(record, active_story=story_id, stage="found", beat_refs=beat_refs,
                         selection_ref=selection_ref, dossier_ref=dossier_ref, commission_ref=None,
                         investigation_request_ref=None, article_ref=None, editorial_outcome=None)


def _commission(newsroom: Path, record: dict, outcome: dict, pending: _Pending, _return_ref: str,
                _base_url: str | None = None) -> dict:
    prior = _previous_dossier(newsroom, record)
    decision = _decision(outcome.get("decision"), {"commission", "hold"}, ())
    delivered = _delivered_stories(newsroom, record)
    sources = _retain_sources(newsroom, prior["story_id"], outcome.get("sources", []), pending)
    evidence = pending.refs(outcome.get("evidence"), "outcome.evidence")
    if decision["kind"] == "commission":
        if "beats" in outcome:
            raise EditorialValidationError("a commission decision must not return beats")
        commission = _commission_document(pending, outcome.get("commission"))
        if commission["kind"] != prior["story"]["kind"]:
            raise EditorialValidationError("commission.kind must match story.kind")
        admitted = [*commission["source_boundary"], *commission["initial_evidence"], *evidence, *sources,
                    *(_source_evidence(newsroom, pending, reference) for reference in sources)]
        dossier_ref = _next_dossier(
            pending, record, prior, commission=commission, decision=decision,
            additional_sources=prior["additional_sources"] + sources,
            retained_evidence=_inventory(pending, [ref for ref in admitted if isinstance(ref, str)],
                                         prior["retained_evidence"]),
            revisit_condition=decision["revisit_condition"],
        )
        return _cycle_update(record, stage="investigating", dossier_ref=dossier_ref,
                             commission_ref=dossier_ref, editorial_outcome=None)
    if "commission" in outcome:
        raise EditorialValidationError("a hold decision must not return commission")
    beats = _object(outcome.get("beats"), "beats")
    story_beat = prior["story"]["beat"]
    if not beats or story_beat not in beats:
        raise EditorialValidationError(f"commission hold beats must include story beat {story_beat}")
    beat_refs = _beat_revisions(pending, record, beats, delivered=delivered, updated_by="commission")
    updated = _cycle_update(record, beat_refs=beat_refs)
    admitted = [*evidence, *sources, *(_source_evidence(newsroom, pending, reference) for reference in sources)]
    dossier_ref = _next_dossier(
        pending, updated, prior, decision=decision,
        additional_sources=prior["additional_sources"] + sources,
        retained_evidence=_inventory(pending, [ref for ref in admitted if isinstance(ref, str)],
                                     prior["retained_evidence"]),
        revisit_condition=decision["revisit_condition"],
    )
    return _cycle_update(updated, stage="settled", dossier_ref=dossier_ref, commission_ref=None,
                         editorial_outcome=dict(decision))


def _ids(values: Any, where: str, known: Iterable[str] | None = None) -> list[str]:
    result = [_id(value, f"{where}[{index}]") for index, value in enumerate(_list(values, where))]
    if len(set(result)) != len(result):
        raise EditorialValidationError(f"{where} contains duplicate IDs")
    if known is not None:
        unknown = sorted(set(result) - set(known))
        if unknown:
            raise EditorialValidationError(f"{where} names unknown ID(s): {', '.join(unknown)}")
    return result


def _unique(items: list[dict], where: str, key: str = "id") -> list[dict]:
    if len({item[key] for item in items}) != len(items):
        raise EditorialValidationError(f"{where} contains duplicate IDs")
    return items


def _finding_changes(pending: _Pending, prior: list[dict], current: list[dict], supplied: Any) -> list[dict]:
    """Every prior finding that is withdrawn or altered needs a reasoned change record."""
    before = {finding["id"]: finding for finding in prior}
    after = {finding["id"]: finding for finding in current}
    changed = {identifier for identifier, finding in before.items() if after.get(identifier) != finding}
    result = []
    for index, item in enumerate(_list(supplied, "finding_changes")):
        where = f"finding_changes[{index}]"
        value = _fields(item, where, {"prior_id", "replacement_ids", "reason", "evidence_refs"})
        prior_id = _id(value["prior_id"], where + ".prior_id")
        if prior_id not in before:
            raise EditorialValidationError(f"{where}.prior_id is not a finding of the assigned dossier")
        if prior_id not in changed:
            raise EditorialValidationError(f"{where} records a change to finding {prior_id}, which is unchanged")
        result.append({"prior_id": prior_id,
                       "replacement_ids": _ids(value["replacement_ids"], where + ".replacement_ids", after),
                       "reason": _text(value["reason"], where + ".reason"),
                       "evidence_refs": pending.refs(value["evidence_refs"], where + ".evidence_refs")})
    _unique(result, "finding_changes", "prior_id")
    missing = sorted(changed - {item["prior_id"] for item in result})
    if missing:
        raise EditorialValidationError("finding(s) changed or withdrawn without a finding_changes entry: "
                                       + ", ".join(missing))
    return result


def _contradictions(pending: _Pending, supplied: Any, finding_ids: set[str]) -> list[dict]:
    result = []
    for index, item in enumerate(_list(supplied, "contradictions")):
        where = f"contradictions[{index}]"
        value = _fields(item, where, {"id", "finding_ids", "description", "evidence_refs", "resolution"})
        result.append({"id": _id(value["id"], where + ".id"),
                       "finding_ids": _ids(value["finding_ids"], where + ".finding_ids", finding_ids),
                       "description": _text(value["description"], where + ".description"),
                       "evidence_refs": pending.refs(value["evidence_refs"], where + ".evidence_refs"),
                       "resolution": _text(value["resolution"], where + ".resolution")})
    return _unique(result, "contradictions")


def _gaps(pending: _Pending, supplied: Any) -> list[dict]:
    result = []
    for index, item in enumerate(_list(supplied, "gaps")):
        where = f"gaps[{index}]"
        value = _fields(item, where, {"id", "question", "limitation", "evidence_refs", "essential", "status"})
        if not isinstance(value["essential"], bool):
            raise EditorialValidationError(f"{where}.essential must be boolean")
        if value["status"] not in {"open", "unavailable"}:
            raise EditorialValidationError(f"{where}.status must be open or unavailable")
        result.append({"id": _id(value["id"], where + ".id"),
                       "question": _text(value["question"], where + ".question"),
                       "limitation": _text(value["limitation"], where + ".limitation"),
                       "evidence_refs": pending.refs(value["evidence_refs"], where + ".evidence_refs"),
                       "essential": value["essential"], "status": value["status"]})
    return _unique(result, "gaps")


def _open_questions(supplied: Any) -> list[dict]:
    result = []
    for index, item in enumerate(_list(supplied, "open_questions")):
        where = f"open_questions[{index}]"
        value = _fields(item, where, {"id", "question", "why_it_matters"})
        result.append({"id": _id(value["id"], where + ".id"),
                       "question": _text(value["question"], where + ".question"),
                       "why_it_matters": _text(value["why_it_matters"], where + ".why_it_matters")})
    return _unique(result, "open_questions")


def _request_response(newsroom: Path, record: dict, pending: _Pending, supplied: Any, finding_ids: set[str],
                      gap_ids: set[str], return_ref: str) -> dict | None:
    """Associate an investigation with the exact pending request, answering every item once."""
    request_ref = record.get("investigation_request_ref")
    if request_ref is None:
        if supplied is not None:
            raise EditorialValidationError("request_response must be null when no investigation request is pending")
        return None
    value = _fields(supplied, "request_response", {"request", "items"})
    pair = _fields(value["request"], "request_response.request", {"ref", "sha256"})
    if pair != _digest_ref(newsroom, request_ref):
        raise EditorialValidationError("request_response must answer the current investigation request")
    requested = [item["id"] for item in _read_json(newsroom, request_ref, "investigation request")["items"]]
    items = []
    for index, item in enumerate(_list(value["items"], "request_response.items")):
        where = f"request_response.items[{index}]"
        source = _fields(item, where, {"item_id", "status", "finding_ids", "gap_ids", "explanation", "evidence_refs"})
        item_id = _id(source["item_id"], where + ".item_id")
        if item_id not in requested:
            raise EditorialValidationError(f"{where}.item_id {item_id} was not requested")
        if source["status"] not in {"addressed", "partial", "unavailable"}:
            raise EditorialValidationError(f"{where}.status must be addressed, partial or unavailable")
        named_gaps = _ids(source["gap_ids"], where + ".gap_ids", gap_ids)
        if source["status"] != "addressed" and not named_gaps:
            raise EditorialValidationError(f"{where} is {source['status']} and must name the gaps that remain")
        items.append({"item_id": item_id, "status": source["status"],
                      "finding_ids": _ids(source["finding_ids"], where + ".finding_ids", finding_ids),
                      "gap_ids": named_gaps, "explanation": _text(source["explanation"], where + ".explanation"),
                      "evidence_refs": pending.refs(source["evidence_refs"], where + ".evidence_refs")})
    _unique(items, "request_response.items", "item_id")
    missing = [identifier for identifier in requested if identifier not in {item["item_id"] for item in items}]
    if missing:
        raise EditorialValidationError("request_response omits requested item(s): " + ", ".join(missing))
    return {"request": pair, "return_ref": return_ref, "items": items}


def _request_origin(newsroom: Path, record: dict) -> str:
    """Return the stage that asked for the pending investigation."""
    reference = record.get("investigation_request_ref")
    if not isinstance(reference, str):
        return "write"
    origin = _read_json(newsroom, reference, "investigation request").get("origin_stage")
    if origin not in {"write", "edit"}:
        raise EditorialValidationError("the pending investigation request names no editorial origin stage")
    return origin


def _investigation_request(newsroom: Path, record: dict, prior: dict, pending: _Pending, supplied: Any,
                           retained: set[str], *, origin_stage: str, return_ref: str) -> tuple[str, str]:
    """Save one stage's request for further reporting inside the same commission.

    Writing and editing ask for the same thing -- named missing evidence, why the
    article needs it and what it would establish -- so both use this validator.
    The saved document remembers which stage asked, because investigation
    returns to that stage rather than restarting the pipeline.
    """
    request = _fields(supplied, "request", {"reason", "items"})
    items = []
    for index, item in enumerate(_list(request["items"], "request.items")):
        where = f"request.items[{index}]"
        value = _fields(item, where, {"id", "missing", "why_it_matters", "establish", "evidence_refs"})
        items.append({"id": _id(value["id"], where + ".id"), "missing": _text(value["missing"], where + ".missing"),
                      "why_it_matters": _text(value["why_it_matters"], where + ".why_it_matters"),
                      "establish": _text(value["establish"], where + ".establish"),
                      "evidence_refs": _retained_refs(value["evidence_refs"], where + ".evidence_refs", retained)})
    if not items:
        raise EditorialValidationError("request.items must not be empty")
    reason = _text(request["reason"], "request.reason")
    document = {"schema_version": 1, "editorial_contract": EDITORIAL_CONTRACT,
                "cycle_id": record.get("active_cycle"), "story_id": prior["story_id"],
                "record_revision": record.get("revision"),
                "base_dossier": _digest_ref(newsroom, record["dossier_ref"]),
                "origin_stage": origin_stage, "return_ref": return_ref,
                "reason": reason, "items": _unique(items, "request.items")}
    reference = pending.json(f"stories/{prior['story_id']}/investigation-requests/"
                             f"{_sha256_bytes(_json_bytes(document))}.json", document)
    return reference, reason


def _investigate(newsroom: Path, record: dict, outcome: dict, pending: _Pending, return_ref: str,
                 _base_url: str | None = None) -> dict:
    prior = _previous_dossier(newsroom, record)
    story_id = prior["story_id"]
    _fields(outcome, "outcome", _INVESTIGATE_FIELDS)
    sources = _retain_sources(newsroom, story_id, outcome["sources"], pending)
    repeated = sorted(set(sources) & set(prior["additional_sources"]))
    if repeated:
        raise EditorialValidationError("sources repeat an admitted source ID; a different capture needs a new ID: "
                                       + ", ".join(repeated))
    findings = _findings(pending, outcome["findings"])
    finding_ids = {finding["id"] for finding in findings}
    changes = _finding_changes(pending, prior["source_findings"], findings, outcome["finding_changes"])
    contradictions = _contradictions(pending, outcome["contradictions"], finding_ids)
    gaps = _gaps(pending, outcome["gaps"])
    experiments = _experiments(pending, outcome["experiments"])
    if {item["id"] for item in experiments} & {item["id"] for item in prior["experiments"]}:
        raise EditorialValidationError("experiments repeat an admitted experiment ID")
    evidence = pending.refs(outcome["evidence"], "outcome.evidence")
    response = _request_response(newsroom, record, pending, outcome["request_response"], finding_ids,
                                 {gap["id"] for gap in gaps}, return_ref)
    admitted = [*sources, *(_source_evidence(newsroom, pending, reference) for reference in sources), *evidence]
    admitted += [ref for finding in findings for ref in finding["source_refs"]]
    admitted += [ref for experiment in experiments for ref in experiment["artifact_refs"]]
    admitted += [ref for group in (changes, contradictions, gaps, (response or {}).get("items", []))
                 for item in group for ref in item["evidence_refs"]]
    # Reporting returns to the stage that asked for it.  An editor's request
    # keeps the working article, the challenge and the editor's own notes
    # available, rather than manufacturing a fresh draft and challenge.  The
    # working article may cite a finding this investigation withdrew; it is
    # revalidated when the editor next returns it.
    working_ref = record.get("article_ref")
    resuming_edit = _request_origin(newsroom, record) == "edit" and isinstance(working_ref, str)
    carried: dict[str, Any] = ({} if resuming_edit
                               else {"article_ref": None, "challenge": None, "edit_notes": None,
                                     "writing_result": None})
    dossier_ref = _next_dossier(
        pending, record, prior, source_findings=findings, finding_changes=changes, contradictions=contradictions,
        gaps=gaps, open_questions=_open_questions(outcome["open_questions"]),
        additional_sources=prior["additional_sources"] + sources, experiments=prior["experiments"] + experiments,
        retained_evidence=_inventory(pending, [ref for ref in admitted if isinstance(ref, str)],
                                     prior["retained_evidence"]),
        investigation_response=response,
        revisit_condition=_text(outcome["revisit_condition"], "revisit_condition"), **carried)
    if resuming_edit:
        return _cycle_update(record, stage="disposing", dossier_ref=dossier_ref,
                             investigation_request_ref=None)
    return _cycle_update(record, stage="writing", dossier_ref=dossier_ref, investigation_request_ref=None,
                         article_ref=None, preview_ref=None)


def _retained_refs(values: Any, where: str, retained: set[str]) -> list[str]:
    """Writing may name only evidence its assigned dossier already retains."""
    references = _list(values, where)
    for index, reference in enumerate(references):
        if not isinstance(reference, str) or reference not in retained:
            raise EditorialValidationError(f"{where}[{index}] is not retained evidence in the assigned dossier")
    return references


def _gap_ids(values: Any, where: str, gaps: dict[str, dict]) -> list[str]:
    result = _ids(values, where, gaps)
    if not result:
        raise EditorialValidationError(f"{where} must name at least one dossier gap")
    return result


def _written_article(newsroom: Path, prior: dict, outcome: dict, pending: _Pending,
                     retained: set[str], *, reuse_figures: bool = False,
                     ) -> tuple[str, dict, list[dict], dict[str, bytes]]:
    """Validate one article against its commission and the dossier's admitted evidence.

    Writing and editing produce the same canonical, content-addressed article
    under the same rules: the commission's kind and intended reader, citations
    only to admitted source descriptors, and claims naming dossier findings with
    retained support.  Editing may additionally keep a figure the story already
    retains (``reuse_figures``); neither stage admits new sources or findings.
    """
    commission, story_id = prior["commission"], prior["story_id"]
    article = _object(outcome["article"], "article")
    for field in ("kind", "intended_reader"):
        if article.get(field) != commission.get(field):
            raise EditorialValidationError(f"article.{field} must match its commission")
    assets, data = _retain_assets(newsroom, story_id, outcome.get("assets", []), pending)
    admitted = {reference for reference in prior["additional_sources"] if reference in retained
                and _source_evidence(newsroom, pending, reference) in retained}
    rules = _ArticleRules(admitted, dict(data), retained_story=story_id if reuse_figures else None)
    document = _article_document(newsroom, article, story_id, rules)
    data = rules.assets
    findings = {finding["id"]: finding for finding in prior["source_findings"]}
    for claim in document["claims"]:
        unknown = sorted(set(claim["finding_ids"]) - set(findings))
        if unknown:
            raise EditorialValidationError("article claims cite unknown finding IDs: " + ", ".join(unknown))
        if claim["material"] and any(not findings[item]["source_refs"] for item in claim["finding_ids"]):
            raise EditorialValidationError(f"material claim {claim['id']} names a finding without retained support")
    reference = f"stories/{story_id}/articles/{_sha256_bytes(_json_bytes(document))}.json"
    return pending.json(reference, document), document, assets, data


def _rendered(newsroom: Path, story_id: str, document: dict, figures: dict[str, bytes],
              base_url: str) -> dict[str, bytes]:
    try:
        return render_files(document, story_id, article_citations(newsroom, document), figures, base_url)[0]
    except RenderError as exc:
        raise EditorialValidationError(f"the article cannot be rendered: {exc}") from None


_PUBLIC_PATH_FIELDS = ({"claim", "claim_ids", "location", "public_path"},
                       {"claim", "claim_ids", "location", "no_public_path"})


def _reader_pass(newsroom: Path, pending: _Pending, story_id: str, article_ref: str, document: dict,
                 figures: dict[str, bytes], findings: dict[str, dict], supplied: Any) -> str:
    """Retain the writer's reading of its own rendered page, bound to that page's exact files.

    The pass records judgment the validator cannot check.  What it can check is
    that the recorded files are a render of this article, so the writer's
    reading concerns the page readers receive rather than the article JSON, and
    that every material observation claim has a public-path entry.  Material
    limitations have no identifiers in the article, so their entries (with empty
    claim_ids) remain the writer's editorial duty.
    """
    value = _fields(supplied, "reader_pass", _READER_FIELDS | {"public_paths", "render"})
    render = _fields(value["render"], "reader_pass.render", {"base_url", "files"})
    base_url = _public_url(render["base_url"], "reader_pass.render.base_url")
    if render["files"] != digests(_rendered(newsroom, story_id, document, figures, base_url)):
        raise EditorialValidationError(
            "reader_pass.render does not match a render of the returned article; render the final "
            "article, read that page and record its printed render")
    claim_ids = {claim["id"] for claim in document["claims"]}
    paths = []
    for index, entry in enumerate(_list(value["public_paths"], "reader_pass.public_paths")):
        where = f"reader_pass.public_paths[{index}]"
        source = _object(entry, where)
        shape = next((fields for fields in _PUBLIC_PATH_FIELDS if set(source) == fields), None)
        if shape is None:
            raise EditorialValidationError(
                f"{where} must have claim, claim_ids, location and exactly one of public_path or no_public_path")
        paths.append({key: _text(source[key], f"{where}.{key}") for key in sorted(shape - {"claim_ids"})})
        paths[-1]["claim_ids"] = _ids(source["claim_ids"], f"{where}.claim_ids", claim_ids)
    observed = [claim["id"] for claim in document["claims"] if claim["material"]
                and any(findings[item]["kind"] == "observation" for item in claim["finding_ids"])]
    uncovered = [item for item in observed if not any(item in entry["claim_ids"] for entry in paths)]
    if uncovered:
        raise EditorialValidationError("reader_pass.public_paths has no entry for material observation claim(s): "
                                       + ", ".join(uncovered))
    result = {"schema_version": 1, "article": {"ref": article_ref, "sha256": pending.digest(article_ref)},
              "render": {"base_url": base_url, "files": render["files"]},
              **{key: _text(value[key], f"reader_pass.{key}") for key in sorted(_READER_FIELDS)},
              "public_paths": paths}
    return pending.json(f"stories/{story_id}/reader-passes/{_sha256_bytes(_json_bytes(result))}.json", result)


def _retained_figures(newsroom: Path, story_id: str, document: dict) -> dict[str, bytes]:
    """Load the already-retained PNG bytes an existing article's figures show."""
    figures: dict[str, bytes] = {}
    for index, element in enumerate(document.get("body") or []):
        if isinstance(element, dict) and element.get("type") == "figure":
            asset = element.get("asset") or {}
            figures[asset.get("ref")] = read_retained_png(newsroom, story_id, asset,
                                                          f"article.body[{index}].asset")
    return figures


def _candidate_article(newsroom: Path, record: dict, prior: dict, returned: dict,
                       pending: _Pending) -> tuple[str, dict, list[dict], dict[str, bytes]]:
    """Validate the article an editing return carries, or load the current working one."""
    retained = {entry["ref"] for entry in prior["retained_evidence"]}
    if "article" in returned:
        _object(returned.get("article"), "outcome.article")
        return _written_article(newsroom, prior, returned, pending, retained, reuse_figures=True)
    working_ref = record.get("article_ref")
    if not isinstance(working_ref, str):
        raise EditorialValidationError("this commission has no working article to render")
    document = _read_json(newsroom, working_ref, "working article")
    return working_ref, document, [], _retained_figures(newsroom, prior["story_id"], document)


def render_candidate(newsroom: Path, record: dict, outcome: Any, base_url: str) -> dict[str, bytes]:
    """Render a candidate writing or editing return exactly as its preview will be, writing nothing.

    The article receives the same validation as acceptance; the writer's reader
    pass and the editor's ``final_render`` are not required, since both are
    recorded after reading this render.  An editing return without its own
    article renders the current working article unchanged.
    """
    newsroom = Path(newsroom)
    stage = record.get("stage")
    if record.get("editorial_contract") != EDITORIAL_CONTRACT or stage not in {"writing", "disposing"}:
        raise EditorialValidationError("only a current writing or editing stage can render a candidate article")
    returned = _object(outcome, "outcome")
    prior = _previous_dossier(newsroom, record)
    if stage == "disposing":
        _reference, document, _assets, figures = _candidate_article(newsroom, record, prior, returned,
                                                                    _Pending(newsroom))
        return _rendered(newsroom, prior["story_id"], document, figures,
                         _public_url(base_url, "render base URL"))
    if returned.get("kind") not in {"article", "narrowed_article"}:
        raise EditorialValidationError("only an article or narrowed_article return has a page to render")
    _object(returned.get("article"), "outcome.article")
    retained = {entry["ref"] for entry in prior["retained_evidence"]}
    _reference, document, _assets, figures = _written_article(newsroom, prior, returned, _Pending(newsroom),
                                                              retained)
    return _rendered(newsroom, prior["story_id"], document, figures, _public_url(base_url, "render base URL"))


def writer_render_problem(newsroom: Path, record: dict) -> str | None:
    """Explain why the challenging preview is not the page the writer read, or None.

    Rendering depends only on the article bytes, its cited source descriptors,
    the stylesheet and the base URL, so any difference is a defect in that chain
    rather than an expected variation.
    """
    newsroom = Path(newsroom)
    try:
        dossier = _previous_dossier(newsroom, record)
        saved = (dossier.get("writing_result") or {}).get("reader_pass")
        if not isinstance(saved, dict):
            return "the writing return has no reader pass for this article"
        if _digest_ref(newsroom, saved.get("ref")) != saved:
            return "the writer's reader pass changed after writing was accepted"
        reader_pass = _read_json(newsroom, saved["ref"], "reader pass")
        if reader_pass.get("article") != _digest_ref(newsroom, record.get("article_ref")):
            return "the writer's reader pass concerns a different article"
        manifest = preview_manifest(newsroom, record.get("preview_ref"))
    except EditorialValidationError as exc:
        return str(exc)
    render = reader_pass.get("render") or {}
    if manifest["base_url"] != render.get("base_url"):
        return (f"the preview was rendered for {manifest['base_url']}, but the writer read a render "
                f"for {render.get('base_url')}")
    if manifest["files"] != render.get("files"):
        written = render.get("files") if isinstance(render.get("files"), dict) else {}
        differing = sorted(name for name in set(manifest["files"]) | set(written)
                           if manifest["files"].get(name) != written.get(name))
        return "the preview's visible files differ from the page the writer read: " + ", ".join(differing)
    return None


def _write(newsroom: Path, record: dict, outcome: dict, pending: _Pending, return_ref: str,
           _base_url: str | None = None) -> dict:
    prior = _previous_dossier(newsroom, record)
    kind = outcome.get("kind")
    if kind not in _WRITE_VARIANTS:
        raise EditorialValidationError("outcome.kind must be one of " + ", ".join(_WRITE_VARIANTS))
    required, optional = _WRITE_VARIANTS[kind]
    _fields(outcome, "outcome", _WRITE_COMMON | required, optional)
    retained = {entry["ref"] for entry in prior["retained_evidence"]}
    _retained_refs(outcome["evidence"], "outcome.evidence", retained)
    gaps = {gap["id"]: gap for gap in prior["gaps"]}
    result = {"kind": kind, "return_ref": return_ref, "reason": None, "narrowing": None, "gap_ids": [],
              "assets": [], "reader_pass": None}
    if kind in {"article", "narrowed_article"}:
        framing = _framing(outcome["framing"], "outcome.framing",
                           lambda values, where: _retained_refs(values, where, retained))
        article_ref, document, result["assets"], figures = _written_article(newsroom, prior, outcome, pending,
                                                                            retained)
        pass_ref = _reader_pass(newsroom, pending, prior["story_id"], article_ref, document, figures,
                                {finding["id"]: finding for finding in prior["source_findings"]},
                                outcome["reader_pass"])
        result["reader_pass"] = {"ref": pass_ref, "sha256": pending.digest(pass_ref)}
        if kind == "narrowed_article":
            narrowing = _fields(outcome["narrowing"], "narrowing", {"scope", "reason", "gap_ids"})
            result["gap_ids"] = _gap_ids(narrowing["gap_ids"], "narrowing.gap_ids", gaps)
            result["narrowing"] = {"scope": _text(narrowing["scope"], "narrowing.scope"),
                                   "reason": _text(narrowing["reason"], "narrowing.reason"),
                                   "gap_ids": result["gap_ids"]}
        dossier_ref = _next_dossier(pending, record, prior, article_ref=article_ref, writing_result=result,
                                    framing=framing, challenge=None)
        return _cycle_update(record, stage="challenging", dossier_ref=dossier_ref, article_ref=article_ref,
                             preview_ref=None)
    if kind == "investigation_request":
        request_ref, result["reason"] = _investigation_request(
            newsroom, record, prior, pending, outcome["request"], retained,
            origin_stage="write", return_ref=return_ref)
        dossier_ref = _next_dossier(pending, record, prior, writing_result=result,
                                    investigation_request={"ref": request_ref, "sha256": pending.digest(request_ref)})
        return _cycle_update(record, stage="investigating", dossier_ref=dossier_ref,
                             investigation_request_ref=request_ref)
    result["reason"] = _text(outcome["reason"], "reason")
    result["gap_ids"] = _gap_ids(outcome["gap_ids"], "gap_ids", gaps)
    usable = [item for item in result["gap_ids"] if not (gaps[item]["essential"] and gaps[item]["status"] == "unavailable")]
    if usable:
        raise EditorialValidationError("unresolved writing must name essential gaps investigation found unavailable: "
                                       + ", ".join(usable))
    dossier_ref = _next_dossier(pending, record, prior, writing_result=result,
                                revisit_condition=_text(outcome["revisit_condition"], "revisit_condition"))
    return _cycle_update(record, stage="disposing", dossier_ref=dossier_ref)


def _challenge(newsroom: Path, record: dict, outcome: dict, pending: _Pending, _return_ref: str,
               _base_url: str | None = None) -> dict:
    prior = _previous_dossier(newsroom, record)
    article_ref = record.get("article_ref")
    if not isinstance(article_ref, str):
        raise EditorialValidationError("challenge requires the writer's exact article")
    findings = []
    article = _read_json(newsroom, article_ref, "challenged article")
    preview_ref = record.get("preview_ref")
    if not isinstance(preview_ref, str):
        raise EditorialValidationError("challenge requires a complete rendered preview")
    manifest = preview_manifest(newsroom, preview_ref)
    if manifest["article"] != _digest_ref(newsroom, article_ref):
        raise EditorialValidationError("preview manifest does not match the challenged article")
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
                 "findings": findings, "examination_limits": limits,
                 "preview": {"ref": preview_ref, "sha256": manifest["sha256"]}}
    reference = _regular_ref(newsroom, outcome.get("reader_assessment_ref"), "reader_assessment_ref")
    assessment = _fields(_read_json(newsroom, reference, "reader assessment"), "reader_assessment",
                         {"schema_version", "article", "intended_reader", "preview", *_READER_FIELDS})
    if assessment["schema_version"] != 1:
        raise EditorialValidationError("reader_assessment.schema_version must be 1")
    for field in _READER_FIELDS:
        _text(assessment[field], f"reader_assessment.{field}")
    if (assessment.get("article") != _digest_ref(newsroom, article_ref)
            or assessment.get("intended_reader") != article.get("intended_reader")
            or reference != _reader_assessment_path(record)):
        raise EditorialValidationError("reader assessment does not match the exact challenged article")
    if assessment.get("preview") != _digest_ref(newsroom, preview_ref):
        raise EditorialValidationError("reader assessment does not match the exact challenged preview")
    challenge["reader_assessment"] = _digest_ref(newsroom, reference)
    dossier_ref = _next_dossier(pending, record, prior, challenge=challenge)
    return _cycle_update(record, stage="disposing", dossier_ref=dossier_ref)


def _editor_findings(newsroom: Path, supplied: Any, *, claim_ids: set[str], taken: set[str],
                     article_ref: str | None) -> list[dict]:
    """Record the concerns the editor raised itself against the article it was assigned.

    A finding about framing or structure need name no claim, so an empty
    affected list is admitted; a finding that does name claims must name claims
    of the article it was raised against, which is also the article a later
    ``corrected`` disposition must differ from.
    """
    values = []
    for index, item in enumerate(_list(supplied, "editor_findings")):
        where = f"editor_findings[{index}]"
        source = _fields(item, where, {"id", "affected_claim_ids", "material", "finding", "evidence_refs"})
        material = source.get("material")
        if not isinstance(material, bool):
            raise EditorialValidationError(f"{where}.material must be boolean")
        affected = _ids(source.get("affected_claim_ids"), where + ".affected_claim_ids", claim_ids)
        if affected and article_ref is None:
            raise EditorialValidationError(f"{where} names article claims, but there is no working article")
        values.append({"id": _id(source.get("id"), where + ".id"), "affected_claim_ids": affected,
                       "material": material, "finding": _text(source.get("finding"), where + ".finding"),
                       "evidence_refs": _validate_refs(newsroom, source.get("evidence_refs"),
                                                       where + ".evidence_refs"),
                       "article_ref": article_ref})
    _unique(values, "editor_findings")
    repeated = sorted({item["id"] for item in values} & taken)
    if repeated:
        raise EditorialValidationError("editor_findings repeats an existing finding ID: " + ", ".join(repeated))
    return values


_DISPOSITION_STATUS = {"corrected", "removed", "disagreed", "not-material", "unresolved"}


def _dispositions(newsroom: Path, supplied: Any, findings: dict[str, dict], *,
                  final_ref: str | None, final_claims: set[str], terminal: bool) -> list[dict]:
    """Account for every finding exactly once against the article this return leaves.

    What the software can check is whether the account is possible: a correction
    requires an article that differs from the one the concern was raised
    against, a removal requires the affected claims to be gone, a disagreement
    requires evidence, and an unresolved finding requires that this return is
    not an approval.  Whether a correction actually repairs the reader's
    understanding remains the editor's judgment.
    """
    values = []
    for index, item in enumerate(_list(supplied, "dispositions")):
        where = f"dispositions[{index}]"
        source = _fields(item, where, {"finding_id", "status", "evidence_refs", "reason"})
        status = _text(source.get("status"), where + ".status")
        if status not in _DISPOSITION_STATUS:
            raise EditorialValidationError(f"{where}.status is not valid")
        finding_id = _id(source.get("finding_id"), where + ".finding_id")
        finding = findings.get(finding_id)
        if finding is None:
            raise EditorialValidationError(f"{where} names an unknown finding {finding_id}")
        refs = _validate_refs(newsroom, source.get("evidence_refs"), where + ".evidence_refs")
        if status == "corrected" and (final_ref is None or final_ref == finding.get("article_ref")):
            raise EditorialValidationError(
                f"{where} reports a correction, but the final article is unchanged from the one "
                f"finding {finding_id} was raised against")
        if status == "removed":
            affected = finding.get("affected_claim_ids") or []
            if not affected or final_ref is None or set(affected) & final_claims:
                raise EditorialValidationError(
                    f"{where} reports removal, but finding {finding_id} still affects claims of the "
                    "final article")
        if status == "disagreed" and not refs:
            raise EditorialValidationError(f"{where} records a disagreement and must cite its evidence")
        if status == "unresolved" and terminal:
            raise EditorialValidationError(
                f"{where} leaves finding {finding_id} unresolved; an approval cannot carry one")
        values.append({"finding_id": finding_id, "status": status, "evidence_refs": refs,
                       "reason": _text(source.get("reason"), where + ".reason")})
    _unique(values, "dispositions", "finding_id")
    missing = sorted(set(findings) - {item["finding_id"] for item in values})
    if missing:
        raise EditorialValidationError("every challenge and editor finding needs a disposition; missing: "
                                       + ", ".join(missing))
    return values


def _preview_identity(article: dict, base_url: str, files: dict[str, str]) -> str:
    return "preview-" + _sha256_bytes(_json_compact(
        {"article": article, "renderer": RENDERER, "base_url": base_url, "files": files}))


def _stage_preview(pending: _Pending, article: dict, base_url: str, rendered: dict[str, bytes]) -> dict:
    """Stage the exact page an approval binds: its visible bytes and its manifest."""
    files = digests(rendered)
    preview_id = _preview_identity(article, base_url, files)
    for name, payload in sorted(rendered.items()):
        pending.add(f"previews/{preview_id}/{name}", payload)
    manifest = {"schema_version": 1, "article": article, "renderer": RENDERER,
                "base_url": base_url, "files": files}
    reference = pending.json(f"previews/{preview_id}.json", manifest)
    return {"ref": reference, "sha256": pending.digest(reference)}


def _edit(newsroom: Path, record: dict, outcome: dict, pending: _Pending, return_ref: str,
          base_url: str | None = None) -> dict:
    """Finish the commission: revise and approve the article, ask for reporting, or decline.

    The editor is the article's last reader and its author of record.  It
    accounts for every challenge finding and every finding of its own, and an
    approval selects the exact article and the exact rendered page it read.
    """
    prior = _previous_dossier(newsroom, record)
    decision = _decision(outcome.get("decision"), set(_EDIT_VARIANTS), revisit_optional=True)
    kind = decision["kind"]
    working_ref = record.get("article_ref")
    challenge = prior.get("challenge")
    if working_ref is None and kind == "approve":
        # Writing returned unresolved work: there is no article to finish, and
        # nothing this stage may invent to satisfy the pipeline.
        raise EditorialValidationError("an editor cannot approve when writing returned no article")
    required, optional = _EDIT_VARIANTS[kind]
    _fields(outcome, "outcome", _EDIT_COMMON | required, optional)
    _validate_refs(newsroom, outcome.get("evidence"), "outcome.evidence")
    if working_ref is None:
        if "article" in outcome or "assets" in outcome:
            raise EditorialValidationError("there is no working article for this commission to revise")
    elif not isinstance(challenge, dict):
        raise EditorialValidationError("an article needs a separate saved challenge before editing")
    if "framing" in outcome and "article" not in outcome:
        raise EditorialValidationError("an editing return may revise framing only when it carries an article")

    retained = {entry["ref"] for entry in prior["retained_evidence"]}
    framing = (prior["framing"] if "framing" not in outcome else
               _framing(outcome["framing"], "outcome.framing",
                        lambda values, where: _retained_refs(values, where, retained)))

    notes = prior.get("edit_notes") or {}
    carried = list(notes.get("editor_findings") or [])
    challenge_findings = list(challenge.get("findings", [])) if isinstance(challenge, dict) else []
    working_claims = ({claim["id"] for claim in _read_json(newsroom, working_ref, "working article")["claims"]}
                      if isinstance(working_ref, str) else set())
    recorded = _editor_findings(
        newsroom, outcome.get("editor_findings"), claim_ids=working_claims,
        taken={item["id"] for item in challenge_findings} | {item["id"] for item in carried},
        article_ref=working_ref)

    final_ref, document, assets, figures = (None, None, [], {})
    if kind == "approve" or "article" in outcome:
        final_ref, document, assets, figures = _candidate_article(newsroom, record, prior, outcome, pending)
    final_claims = {claim["id"] for claim in document["claims"]} if document is not None else set()
    findings = {item["id"]: item for item in [*challenge_findings, *carried, *recorded]}
    dispositions = _dispositions(newsroom, outcome.get("dispositions"), findings,
                                 final_ref=final_ref, final_claims=final_claims,
                                 terminal=kind == "approve")

    preview = None
    if kind == "approve":
        if not isinstance(base_url, str):
            raise EditorialValidationError("an approval needs the assignment's render base URL")
        render = _fields(outcome["final_render"], "final_render", {"base_url", "files"})
        if _public_url(render.get("base_url"), "final_render.base_url") != base_url:
            raise EditorialValidationError("final_render must use the assignment's render base URL")
        rendered = _rendered(newsroom, prior["story_id"], document, figures, base_url)
        if render.get("files") != digests(rendered):
            raise EditorialValidationError(
                "final_render does not match a render of the returned article; render the final "
                "article, read that page and record its printed render")
        preview = _stage_preview(pending, {"ref": final_ref, "sha256": pending.digest(final_ref)},
                                 base_url, rendered)

    beats = _object(outcome.get("beats"), "beats")
    story_beat = prior["story"]["beat"]
    if kind == "investigation_request":
        if beats:
            raise EditorialValidationError("a request for further reporting does not settle beat state")
        beat_refs = dict(record.get("beat_refs") or {})
    else:
        if story_beat not in beats:
            raise EditorialValidationError(f"edit beats must include story beat {story_beat}")
        beat_refs = _beat_revisions(pending, record, beats, delivered=_delivered_stories(newsroom, record),
                                    updated_by="edit")
    updated = _cycle_update(record, beat_refs=beat_refs)

    if kind == "investigation_request":
        request_ref, _reason = _investigation_request(
            newsroom, updated, prior, pending, outcome["request"], retained,
            origin_stage="edit", return_ref=return_ref)
        dossier_ref = _next_dossier(
            pending, updated, prior, article_ref=final_ref or working_ref, framing=framing,
            editor_findings=recorded,
            dispositions=dispositions, decision=decision,
            edit_notes={"editor_findings": [*carried, *recorded], "dispositions": dispositions},
            investigation_request={"ref": request_ref, "sha256": pending.digest(request_ref)})
        article_ref = final_ref or working_ref
        return _cycle_update(updated, stage="investigating", dossier_ref=dossier_ref,
                             investigation_request_ref=request_ref, article_ref=article_ref,
                             preview_ref=record.get("preview_ref") if article_ref == working_ref else None)

    dossier_ref = _next_dossier(pending, updated, prior, article_ref=final_ref or working_ref,
                                framing=framing,
                                editor_findings=recorded, dispositions=dispositions, decision=decision,
                                edit_notes=None, revisit_condition=decision["revisit_condition"])
    if kind == "decline":
        return _cycle_update(updated, stage="settled", dossier_ref=dossier_ref,
                             editorial_outcome={"kind": "decline", "reason": decision["reason"],
                                                "revisit_condition": decision["revisit_condition"]})
    return _cycle_update(updated, stage="settled", dossier_ref=dossier_ref, article_ref=final_ref,
                         preview_ref=preview["ref"],
                         editorial_outcome={"kind": "approved", "reason": decision["reason"],
                                            "revisit_condition": decision["revisit_condition"],
                                            "article_ref": final_ref, "preview": preview,
                                            "dossier": {"ref": dossier_ref,
                                                        "sha256": pending.digest(dossier_ref)}})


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


def _return_artifact(pending: _Pending, stage: str, outcome: dict) -> str:
    """Keep the full accepted vocabulary of a stage return, not only its normalized projections."""
    document = {"schema_version": 1, "stage": stage, "outcome": outcome}
    return pending.json(f"returns/{_sha256_bytes(_json_bytes(document))}.json", document)


_TRANSITIONS = {"find": _find, "commission": _commission, "investigate": _investigate, "write": _write,
                "challenge": _challenge, "edit": _edit}


def _plan_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any,
                        base_url: str | None = None) -> tuple[dict, _Pending]:
    """Validate one return and derive its next record and the artifacts it would retain.

    Every stage but challenge derives its artifacts in memory; challenge saves
    its reader assessment through its own helper before returning.  ``base_url``
    is the assignment's render base URL, which an approval's page is bound to.
    """
    newsroom = Path(newsroom)
    if stage not in _STAGE_BEFORE:
        raise EditorialValidationError(f"unknown editorial stage {stage}")
    if record.get("editorial_contract") != EDITORIAL_CONTRACT:
        raise EditorialValidationError(
            f"the record uses editorial contract {record.get('editorial_contract')!r}; this Gazette "
            f"applies editorial stages only under contract {EDITORIAL_CONTRACT}")
    if record.get("stage") != _STAGE_BEFORE[stage]:
        raise EditorialValidationError(f"stage {stage} cannot run from record stage {record.get('stage')!r}")
    returned = _object(outcome, "outcome")
    if returned.get("schema_version") != 1:
        raise EditorialValidationError("outcome.schema_version must be 1")
    pending = _Pending(newsroom)
    return_ref = _return_artifact(pending, stage, returned)
    if "blocked" in returned:
        _fields(returned, "outcome", {"schema_version", "expected_inputs", "blocked"})
        next_record = _blocked_return(newsroom, record, stage, returned)
    else:
        if stage in _OUTCOME_FIELDS:
            _fields(returned, "outcome", _OUTCOME_REQUIRED[stage], _OUTCOME_FIELDS[stage] - _OUTCOME_REQUIRED[stage])
        _validate_expected(newsroom, record, stage, returned)
        next_record = _TRANSITIONS[stage](newsroom, record, returned, pending, return_ref, base_url)
    return _cycle_update(next_record, return_ref=return_ref), pending


def preflight_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any,
                            base_url: str | None = None) -> dict:
    """Fully validate a stage return without writing anything."""
    if stage not in {"find", "commission", "investigate", "write", "edit"}:
        raise EditorialValidationError(f"stage {stage} has no write-free preflight")
    return _plan_stage_outcome(newsroom, record, stage, outcome, base_url)[0]


def prepare_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any,
                          base_url: str | None = None) -> dict:
    """Validate one return and save its immutable artifacts without activating its root transition."""
    next_record, pending = _plan_stage_outcome(newsroom, record, stage, outcome, base_url)
    pending.commit()
    return next_record


def apply_stage_outcome(newsroom: Path, record: dict, stage: str, outcome: Any,
                        base_url: str | None = None) -> dict:
    """Validate one returned stage, save immutable artifacts, then replace the root record."""
    newsroom = Path(newsroom)
    next_record = prepare_stage_outcome(newsroom, record, stage, outcome, base_url)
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

    This binds the recorded judgment to immutable article and preview bytes;
    reading order is an editorial practice, not a claim that file access can
    prove comprehension.
    """
    if record.get("stage") != "challenging" or record.get("editorial_contract") != EDITORIAL_CONTRACT:
        raise EditorialValidationError("reader assessment belongs to a current challenge stage")
    value = _fields(supplied, "reader_assessment", _READER_FIELDS)
    article = _read_json(newsroom, record["article_ref"], "article")
    document = {"schema_version": 1, "article": _digest_ref(newsroom, record["article_ref"]),
                "intended_reader": _text(article.get("intended_reader"), "article.intended_reader"),
                **{key: _text(value[key], f"reader_assessment.{key}") for key in value}}
    preview_ref = record.get("preview_ref")
    if not isinstance(preview_ref, str):
        raise EditorialValidationError("reader assessment requires a complete rendered preview")
    manifest = preview_manifest(newsroom, preview_ref)
    if manifest["article"] != document["article"]:
        raise EditorialValidationError("reader assessment preview does not match the challenge inputs")
    document["preview"] = {"ref": preview_ref, "sha256": manifest["sha256"]}
    path = Path(_reader_assessment_path(record))
    return _immutable(newsroom, path.parent.as_posix(), path.name, document)
