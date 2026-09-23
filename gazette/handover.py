"""Prompt assembly and the few machine-readable newsroom hand-overs."""

from __future__ import annotations

import json
from pathlib import Path, PurePosixPath
from urllib.parse import urlsplit

from .craft import craft_text


class HandoverError(ValueError):
    pass


_ROOT = Path(__file__).parent
_TASK_ROLES = {
    "reporter-pitch": "reporter", "reporter-report": "reporter",
    "editor-meeting": "editor", "editor-finish": "editor", "editor-correction": "editor",
    "writer": "writer", "standards": "standards", "readers-editor": "readers-editor",
}


def _package_text(name: str) -> str:
    return (_ROOT / name).read_text(encoding="utf-8").strip()


def assemble_prompt(newsroom: Path, task: str, paths: dict[str, str], *, repair: str | None = None) -> str:
    role = _TASK_ROLES.get(task)
    if role is None:
        raise HandoverError(f"unknown role task {task!r}")
    handover = _package_text(f"handover/{task}.md")
    if repair is not None:
        handover += "\n\n" + _package_text("handover/repair.md") + f"\n\nProblem: {repair}"
    concrete = "\n".join(f"- {name}: {path}" for name, path in paths.items())
    return (f"# Charter\n\n{_package_text('charter.md')}\n\n# Current {role} craft\n\n"
            f"{craft_text(newsroom, role).strip()}\n\n# Hand-over\n\n{handover}\n\n"
            f"# Concrete paths\n\n{concrete}\n")


def _object(path: Path, where: str) -> dict:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise HandoverError(f"{where} is not readable JSON") from exc
    if not isinstance(value, dict):
        raise HandoverError(f"{where} must be a JSON object")
    try:
        json.dumps(value, ensure_ascii=False).encode("utf-8")
    except UnicodeEncodeError as exc:
        raise HandoverError(f"{where} contains text that is not valid Unicode") from exc
    return value


def meeting_decision(path: Path, pitches: set[str], *, send_back_used: bool) -> dict:
    value = _object(path, "meeting decision")
    decision = value.get("decision")
    allowed = {"assign", "hold"} | (set() if send_back_used else {"send_back"})
    expected = {"decision", "pitch"} if decision == "assign" else {"decision"}
    if not isinstance(decision, str) or decision not in allowed or set(value) != expected:
        raise HandoverError("meeting decision must assign a known pitch, send_back once, or hold")
    if decision == "assign" and (not isinstance(value.get("pitch"), str)
                                  or value["pitch"] not in pitches):
        raise HandoverError("meeting decision names an unknown pitch")
    return value


def finish_decision(path: Path, *, send_back_used: bool) -> dict:
    value = _object(path, "finishing decision")
    decision = value.get("decision")
    allowed = {"approve", "spike"} | (set() if send_back_used else {"send_back"})
    expected = {"decision", "target"} if decision == "send_back" else {"decision"}
    if not isinstance(decision, str) or decision not in allowed or set(value) != expected:
        raise HandoverError("finishing decision must approve, send_back once, or spike")
    if decision == "send_back" and (not isinstance(value.get("target"), str)
                                     or value["target"] not in {"reporter", "writer"}):
        raise HandoverError("finishing send-back target must be reporter or writer")
    return value


def safe_relative(value: object, where: str) -> str:
    if not isinstance(value, str) or not value:
        raise HandoverError(f"{where} must be a relative path")
    path = PurePosixPath(value)
    if path.is_absolute() or any(part in {"", ".", ".."} for part in path.parts):
        raise HandoverError(f"{where} must be a safe relative path")
    return path.as_posix()


def article(path: Path) -> dict:
    value = _object(path, "article")
    if set(value) != {"title", "standfirst", "body", "uncertainty", "disclosure"}:
        raise HandoverError("article must contain title, standfirst, body, uncertainty and disclosure")
    for key in ("title", "standfirst", "uncertainty", "disclosure"):
        if not isinstance(value[key], str) or not value[key].strip():
            raise HandoverError(f"article {key} must be nonblank text")
    if not isinstance(value["body"], list) or not value["body"]:
        raise HandoverError("article body must be a nonempty list")
    for index, element in enumerate(value["body"]):
        _article_kind(element, index)
        _article_element(element, index)
    return value


def _nonblank(value: object, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise HandoverError(f"{where} must be nonblank text")
    return value


def _article_citations(item: dict, where: str) -> list[str]:
    citations = item.get("citations", [])
    if not isinstance(citations, list):
        raise HandoverError(f"{where} citations must be a list")
    return [safe_relative(reference, "citation reference") for reference in citations]


def _article_kind(element: object, index: int) -> str:
    if not isinstance(element, dict):
        raise HandoverError(f"article body element {index} has an unknown type")
    kind = element.get("type")
    if not isinstance(kind, str) or kind not in {
            "paragraph", "heading", "list", "comparison", "figure"}:
        raise HandoverError(f"article body element {index} has an unknown type")
    return kind


def _article_cell(item: object, where: str) -> dict:
    if not isinstance(item, dict):
        raise HandoverError(f"{where} must be an object")
    _nonblank(item.get("text"), f"{where} text")
    _article_citations(item, where)
    return item


def _article_element(element: dict, index: int) -> None:
    kind = element["type"]
    where = f"article body element {index}"
    if kind == "paragraph":
        _article_cell(element, where)
    elif kind == "heading":
        _article_cell(element, where)
        if type(element.get("level")) is not int or element["level"] not in {2, 3, 4}:
            raise HandoverError(f"{where} heading level must be 2, 3 or 4")
    elif kind == "list":
        items = element.get("items")
        style = element.get("style")
        if (not isinstance(style, str) or style not in {"ordered", "unordered"}
                or not isinstance(items, list) or not items):
            raise HandoverError(f"{where} list is invalid")
        for item_index, item in enumerate(items):
            _article_cell(item, f"{where} list item {item_index}")
        _article_citations(element, where)
    elif kind == "comparison":
        headers, rows = element.get("headers"), element.get("rows")
        if not isinstance(headers, list) or not headers or not isinstance(rows, list) or not rows:
            raise HandoverError(f"{where} comparison is invalid")
        for cell_index, cell in enumerate(headers):
            _article_cell(cell, f"{where} header {cell_index}")
        for row_index, row in enumerate(rows):
            if not isinstance(row, list) or len(row) != len(headers):
                raise HandoverError(f"{where} row {row_index} must match its headers")
            for cell_index, cell in enumerate(row):
                _article_cell(cell, f"{where} row {row_index} cell {cell_index}")
        _article_citations(element, where)
    else:
        safe_relative(element.get("asset"), "figure asset")
        _nonblank(element.get("alt"), "figure alternative")
        _nonblank(element.get("caption"), "figure caption")
        _article_citations(element, where)


def citation_refs(value: dict) -> list[str]:
    if not isinstance(value, dict) or not isinstance(value.get("body"), list):
        raise HandoverError("article body must be a list")
    refs = []
    def take(item: dict) -> None:
        refs.extend(_article_citations(item, "article item"))
    for index, element in enumerate(value["body"]):
        kind = _article_kind(element, index)
        _article_element(element, index)
        take(element)
        if kind == "list":
            for item in element["items"]:
                take(item)
        elif kind == "comparison":
            for row in [element["headers"], *element["rows"]]:
                for cell in row:
                    take(cell)
    return refs


def source_descriptor(path: Path) -> dict:
    value = _object(path, "source descriptor")
    required = {"public_url", "captured_at", "description", "file"}
    if set(value) - (required | {"revision"}) or not required <= set(value):
        raise HandoverError("source descriptor has an invalid shape")
    for key in required - {"file"}:
        if not isinstance(value[key], str) or not value[key].strip():
            raise HandoverError(f"source descriptor {key} must be nonblank text")
    public_url = value["public_url"]
    if any(ord(character) <= 32 or ord(character) == 127 for character in public_url):
        raise HandoverError("source descriptor public_url must be HTTPS")
    try:
        parsed = urlsplit(public_url)
        hostname = parsed.hostname
        parsed.port
    except (UnicodeError, ValueError) as exc:
        raise HandoverError("source descriptor public_url must be HTTPS") from exc
    if (parsed.scheme != "https" or not parsed.netloc or not hostname
            or parsed.username is not None or parsed.password is not None):
        raise HandoverError("source descriptor public_url must be HTTPS")
    safe_relative(value["file"], "source descriptor file")
    if "revision" in value and (not isinstance(value["revision"], str) or not value["revision"]):
        raise HandoverError("source descriptor revision must be nonblank text")
    return value


def learning(path: Path) -> dict:
    value = _object(path, "reader's-editor learning")
    if set(value) != {"craft", "corrections"} or not isinstance(value["craft"], dict) \
            or not isinstance(value["corrections"], list):
        raise HandoverError("learning must contain craft replacements and correction notices")
    for role, reference in value["craft"].items():
        if not isinstance(role, str) or not role:
            raise HandoverError("craft replacement role must be nonblank text")
        safe_relative(reference, "craft replacement")
    for item in value["corrections"]:
        if not isinstance(item, dict) or set(item) != {"story_id", "notice"}:
            raise HandoverError("correction must name story_id and notice")
        _nonblank(item["story_id"], "correction story_id")
        safe_relative(item["notice"], "correction notice")
    return value
