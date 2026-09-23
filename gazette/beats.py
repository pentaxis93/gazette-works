"""Validation and immutable staging for authored beat state."""

from __future__ import annotations

from typing import Any, Callable

import re

from .editorial import (
    EditorialValidationError,
    _Pending,
    _fields,
    _id,
    _list,
    _object,
    _text,
)
from .records import canonical_json_bytes
from .retention import is_durable


BEAT_STATE_LIMIT = 65536


_REVISION_REF = re.compile(r"beats/(?P<beat>[A-Za-z0-9][A-Za-z0-9._-]{0,127})/revisions/(?P<revision>[1-9][0-9]*)\.json\Z")


def beat_revision_ref(beat_id: str, revision: int) -> str:
    beat = _id(beat_id, "beat")
    if isinstance(revision, bool) or not isinstance(revision, int) or revision < 1:
        raise EditorialValidationError("beat revision must be a positive integer")
    return f"beats/{beat}/revisions/{revision}.json"


def _next_revision(beat: str, predecessor_ref: str | None) -> tuple[int, str | None]:
    """Derive the next revision number from the current one's own reference.

    Beat state is a small, self-describing chain: the current revision names its
    number, so the successor needs no access to the predecessor's bytes.  The
    predecessor reference is retained for inspection and is never read.
    """
    if predecessor_ref is None:
        return 1, None
    match = _REVISION_REF.fullmatch(predecessor_ref)
    if match is None or match.group("beat") != beat:
        raise EditorialValidationError(f"beat {beat} has an invalid current revision reference")
    return int(match.group("revision")) + 1, predecessor_ref


def _durable_refs(pending: _Pending, values: object, where: str) -> list[str]:
    """Beat state may keep only references that outlive the commission that made them."""
    refs = pending.refs(values, where)
    for index, reference in enumerate(refs):
        if not is_durable(reference):
            raise EditorialValidationError(
                f"{where}[{index}] is working material, not durable beat evidence: {reference}")
    return refs


def _established_by(values: Any, where: str, delivered: set[str]) -> list[str]:
    result = []
    for index, value in enumerate(_list(values, where)):
        story_id = _id(value, f"{where}[{index}]")
        if story_id not in delivered:
            raise EditorialValidationError(f"{where}[{index}] names undelivered story {story_id}")
        result.append(story_id)
    return result


def _stories(values: Any, where: str, known: set[str]) -> list[str]:
    """Name stories this newsroom has committed to, by identity rather than by file."""
    result = []
    for index, value in enumerate(_list(values, where)):
        story_id = _id(value, f"{where}[{index}]")
        if story_id not in known:
            raise EditorialValidationError(f"{where}[{index}] names unknown story {story_id}")
        result.append(story_id)
    return result


def _section(
    supplied: Any,
    where: str,
    normalize: Callable[[dict, str], dict],
) -> list[dict]:
    result = []
    for index, item in enumerate(_list(supplied, where)):
        item_where = f"{where}[{index}]"
        result.append(normalize(_object(item, item_where), item_where))
    if len({item["id"] for item in result}) != len(result):
        raise EditorialValidationError(f"{where} contains duplicate IDs")
    return result


def validate_beat_state(
    pending: _Pending,
    beat_id: str,
    supplied: Any,
    *,
    delivered: set[str],
    known_stories: set[str],
    updated_by: str,
    cycle_id: str,
    predecessor_ref: str | None,
) -> str:
    """Validate one complete authored state and stage its next immutable revision."""
    beat = _id(beat_id, "beat")
    source = _fields(supplied, f"beats.{beat}", {
        "scope", "status", "revision_note", "orientation", "baselines", "trajectories",
        "threads", "leads",
    })
    status = _text(source["status"], f"beats.{beat}.status")
    if status not in {"active", "retired"}:
        raise EditorialValidationError(f"beats.{beat}.status must be active or retired")
    updater = _text(updated_by, "beat updated_by")
    if updater not in {"find", "commission", "edit"}:
        raise EditorialValidationError("beat updated_by must be find, commission or edit")
    cycle = _id(cycle_id, "beat cycle_id")

    def orientation(item: dict, where: str) -> dict:
        value = _fields(item, where, {"id", "statement", "refs", "established_by"})
        refs = _durable_refs(pending, value["refs"], where + ".refs")
        established = _established_by(value["established_by"], where + ".established_by", delivered)
        if not refs and not established:
            raise EditorialValidationError(f"{where} needs refs or established_by")
        return {"id": _id(value["id"], where + ".id"),
                "statement": _text(value["statement"], where + ".statement"),
                "refs": refs, "established_by": established}

    def baseline(item: dict, where: str) -> dict:
        value = _fields(item, where, {"id", "statement", "as_of", "refs"})
        refs = _durable_refs(pending, value["refs"], where + ".refs")
        if not refs:
            raise EditorialValidationError(f"{where}.refs must not be empty")
        return {"id": _id(value["id"], where + ".id"),
                "statement": _text(value["statement"], where + ".statement"),
                "as_of": _text(value["as_of"], where + ".as_of"), "refs": refs}

    def trajectory(item: dict, where: str) -> dict:
        value = _fields(item, where, {"id", "statement", "stories", "refs"})
        stories = _stories(value["stories"], where + ".stories", known_stories)
        refs = _durable_refs(pending, value["refs"], where + ".refs")
        if not refs and not stories:
            raise EditorialValidationError(f"{where} needs refs or stories")
        return {"id": _id(value["id"], where + ".id"),
                "statement": _text(value["statement"], where + ".statement"),
                "stories": stories, "refs": refs}

    def thread(item: dict, where: str) -> dict:
        value = _fields(item, where, {
            "id", "statement", "why_it_matters", "condition", "refs", "stories",
        })
        refs = _durable_refs(pending, value["refs"], where + ".refs")
        stories = _stories(value["stories"], where + ".stories", known_stories)
        if not refs and not stories:
            raise EditorialValidationError(f"{where} needs refs or stories")
        return {"id": _id(value["id"], where + ".id"),
                "statement": _text(value["statement"], where + ".statement"),
                "why_it_matters": _text(value["why_it_matters"], where + ".why_it_matters"),
                "condition": _text(value["condition"], where + ".condition"),
                "refs": refs, "stories": stories}

    def lead(item: dict, where: str) -> dict:
        value = _fields(item, where, {
            "id", "proposition", "kind", "contained_by", "assumes", "why_not_now", "refs",
        })
        kind = _text(value["kind"], where + ".kind")
        if kind not in {"news", "explainer"}:
            raise EditorialValidationError(f"{where}.kind must be news or explainer")
        contained_by = value["contained_by"]
        if contained_by is not None:
            contained_by = _text(contained_by, where + ".contained_by")
        assumes = []
        for index, assumption in enumerate(_list(value["assumes"], where + ".assumes")):
            assumption_where = f"{where}.assumes[{index}]"
            assumption = _fields(assumption, assumption_where, {"concept", "established_by"})
            assumes.append({
                "concept": _text(assumption["concept"], assumption_where + ".concept"),
                "established_by": _established_by(
                    assumption["established_by"], assumption_where + ".established_by", delivered,
                ),
            })
        refs = _durable_refs(pending, value["refs"], where + ".refs")
        if not refs:
            raise EditorialValidationError(f"{where}.refs must not be empty")
        return {"id": _id(value["id"], where + ".id"),
                "proposition": _text(value["proposition"], where + ".proposition"),
                "kind": kind, "contained_by": contained_by, "assumes": assumes,
                "why_not_now": _text(value["why_not_now"], where + ".why_not_now"),
                "refs": refs}

    authored = {
        "scope": _text(source["scope"], f"beats.{beat}.scope"),
        "status": status,
        "revision_note": _text(source["revision_note"], f"beats.{beat}.revision_note"),
        "orientation": _section(source["orientation"], f"beats.{beat}.orientation", orientation),
        "baselines": _section(source["baselines"], f"beats.{beat}.baselines", baseline),
        "trajectories": _section(source["trajectories"], f"beats.{beat}.trajectories", trajectory),
        "threads": _section(source["threads"], f"beats.{beat}.threads", thread),
        "leads": _section(source["leads"], f"beats.{beat}.leads", lead),
    }
    revision, predecessor = _next_revision(beat, predecessor_ref)
    document = {
        "schema_version": 1,
        "beat": beat,
        "revision": revision,
        "predecessor": predecessor,
        "updated_by": updater,
        "cycle_id": cycle,
        **authored,
    }
    if len(canonical_json_bytes(document)) > BEAT_STATE_LIMIT:
        raise EditorialValidationError(
            f"beat state exceeds the {BEAT_STATE_LIMIT}-byte canonical document limit"
        )
    return pending.json(beat_revision_ref(beat, revision), document)
