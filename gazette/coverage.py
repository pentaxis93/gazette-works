"""Derived reader coverage from the verified publication receipt chain."""

from __future__ import annotations

import json
from pathlib import Path, PurePosixPath
from typing import Any

from .records import canonical_json_bytes, sha256_bytes, write_immutable_json


class CoverageError(RuntimeError):
    """A retained delivery chain cannot be trusted as reader memory."""


def _read_json(newsroom: Path, reference: object) -> tuple[dict, bytes] | None:
    if not isinstance(reference, str) or not reference:
        return None
    relative = PurePosixPath(reference)
    if relative.is_absolute() or any(part in ("", ".", "..") for part in relative.parts):
        return None
    path = newsroom.joinpath(*relative.parts)
    if path.is_symlink() or not path.is_file():
        return None
    try:
        payload = path.read_bytes()
        value = json.loads(payload)
    except (OSError, UnicodeDecodeError, json.JSONDecodeError):
        return None
    return (value, payload) if isinstance(value, dict) else None


def _intent_for(newsroom: Path, receipt_ref: str) -> tuple[dict, str, bytes] | None:
    receipt_path = PurePosixPath(receipt_ref)
    intent_ref = (receipt_path.parent / "intent.json").as_posix()
    loaded = _read_json(newsroom, intent_ref)
    if loaded is None:
        return None
    return loaded[0], intent_ref, loaded[1]


def _verified_entry(
    newsroom: Path,
    delivery: dict,
    intent: dict,
    intent_ref: str,
    intent_bytes: bytes,
) -> dict:
    receipt = delivery["receipt"]
    article = intent.get("article")
    dossier = intent.get("dossier")
    public = receipt.get("public")
    files = intent.get("files")
    article_path = intent.get("article_path")
    receipt_ref = delivery["receipt_ref"]
    action_id = PurePosixPath(receipt_ref).parts[1]
    def refuse(reason: str) -> None:
        raise CoverageError(f"coverage receipt {receipt_ref} has an unverified intent: {reason}")

    recorded_intent = receipt.get("intent")
    if receipt.get("verified_at") is not None and recorded_intent is None:
        refuse("receipt-bound intent descriptor is missing")
    if recorded_intent is not None and recorded_intent != {
        "ref": intent_ref, "sha256": sha256_bytes(intent_bytes),
    }:
        refuse("receipt-bound intent descriptor mismatch")
    if delivery["release_id"] != intent.get("release_id"):
        refuse("release id mismatch")
    if receipt.get("manifest_sha256") != intent.get("manifest_sha256"):
        refuse("manifest digest mismatch")
    if intent.get("action_id") != action_id:
        refuse("action id mismatch")
    if not isinstance(public, dict) or not isinstance(files, dict) or not isinstance(article_path, str):
        refuse("article delivery descriptor is invalid")
    if article_path != delivery["manifest"].get("article") or files != delivery["manifest"].get("files"):
        refuse("article delivery descriptor mismatch with the retained manifest")
    if public.get("article_sha256") != files.get(article_path):
        refuse("article digest mismatch")
    if not isinstance(article, dict):
        refuse("retained article descriptor is invalid")
    if not isinstance(dossier, dict):
        refuse("retained dossier descriptor is invalid")
    loaded_article = _read_json(newsroom, article.get("ref"))
    if loaded_article is None or sha256_bytes(loaded_article[1]) != article.get("sha256"):
        refuse("retained article digest mismatch")
    loaded_dossier = _read_json(newsroom, dossier.get("ref"))
    if loaded_dossier is None or sha256_bytes(loaded_dossier[1]) != dossier.get("sha256"):
        refuse("retained dossier digest mismatch")
    article_document = loaded_article[0]
    dossier_document = loaded_dossier[0]
    article_ref = PurePosixPath(article["ref"])
    if (len(article_ref.parts) < 3 or article_ref.parts[0] != "stories"
            or article_ref.parts[2] != "articles"):
        refuse("retained article reference is not a story article")
    story = dossier_document.get("story")
    beat = story.get("beat") if isinstance(story, dict) else None
    receipt_bytes = (newsroom / receipt_ref).read_bytes()
    return {
        "story_id": article_ref.parts[1],
        "cycle_id": dossier_document.get("cycle_id"),
        "beat": beat,
        "verified_at": receipt.get("verified_at"),
        "title": article_document.get("title"),
        "standfirst": article_document.get("standfirst"),
        "kind": article_document.get("kind"),
        "public_path": article_path,
        "article": dict(article),
        "dossier": dict(dossier),
        "receipt": {"ref": receipt_ref, "sha256": sha256_bytes(receipt_bytes)},
        "establishes": article_document.get("establishes", []),
    }


def build_coverage_index(newsroom: Path, record: dict) -> dict:
    """Build ordered reader memory from the record's verified receipt chain."""
    # Keep this import off the module path used by the newsroom's outcome
    # checker.  That runtime needs ``delivered_story_ids`` but never publishes.
    from .publish import PublicationError, _receipt_delivery

    newsroom = Path(newsroom)
    try:
        head = _receipt_delivery(newsroom, record)
    except PublicationError as exc:
        publication = record.get("publication")
        reference = record.get("delivery_ref")
        if reference is None and isinstance(publication, dict):
            reference = publication.get("receipt_ref")
        raise CoverageError(f"coverage receipt {reference!r} is invalid: {exc}") from exc
    if head is None:
        return {"schema_version": 1, "entries": []}
    entries: list[dict] = []
    seen: set[str] = set()
    delivery: dict | None = head
    while delivery is not None:
        receipt_ref = delivery["receipt_ref"]
        if receipt_ref in seen:
            raise CoverageError(f"coverage receipt chain returns to {receipt_ref}")
        seen.add(receipt_ref)
        found = _intent_for(newsroom, receipt_ref)
        if found is None:
            raise CoverageError(f"coverage receipt {receipt_ref} has no readable co-located intent")
        intent, intent_ref, intent_bytes = found
        entry = _verified_entry(newsroom, delivery, intent, intent_ref, intent_bytes)
        entries.append(entry)
        predecessor = intent.get("predecessor_receipt_ref")
        if predecessor is None:
            break
        try:
            delivery = _receipt_delivery(newsroom, {"delivery_ref": predecessor})
        except PublicationError as exc:
            raise CoverageError(f"coverage receipt {predecessor!r} is invalid: {exc}") from exc
    entries.reverse()
    for sequence, entry in enumerate(entries, 1):
        entry["sequence"] = sequence
    return {"schema_version": 1, "entries": entries}


def write_coverage_index(newsroom: Path, record: dict, index: dict | None = None) -> str:
    """Retain the index for ``record``, or an ``index`` already built from it."""
    if index is None:
        index = build_coverage_index(newsroom, record)
    digest = sha256_bytes(canonical_json_bytes(index))
    return write_immutable_json(Path(newsroom), f"coverage/{digest}.json", index)


def delivered_story_ids(index: dict) -> set[str]:
    entries: Any = index.get("entries", [])
    if not isinstance(entries, list):
        return set()
    return {
        entry["story_id"] for entry in entries
        if isinstance(entry, dict) and isinstance(entry.get("story_id"), str)
    }
