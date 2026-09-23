"""Derived reader coverage from the verified publication receipt chain."""

from __future__ import annotations

import json
from pathlib import Path, PurePosixPath
from typing import Any

from .publish import PublicationError, _receipt_delivery
from .records import canonical_json_bytes, sha256_bytes, write_immutable_json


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
) -> dict | None:
    receipt = delivery["receipt"]
    article = intent.get("article")
    dossier = intent.get("dossier")
    public = receipt.get("public")
    files = intent.get("files")
    article_path = intent.get("article_path")
    receipt_ref = delivery["receipt_ref"]
    action_id = PurePosixPath(receipt_ref).parts[1]
    if (delivery["release_id"] != intent.get("release_id")
            or receipt.get("manifest_sha256") != intent.get("manifest_sha256")
            or intent.get("action_id") != action_id
            or not isinstance(public, dict)
            or not isinstance(files, dict)
            or not isinstance(article_path, str)
            or public.get("article_sha256") != files.get(article_path)
            or not isinstance(article, dict)
            or not isinstance(dossier, dict)):
        return None
    recorded_intent = receipt.get("intent")
    if recorded_intent is not None and recorded_intent != {
        "ref": intent_ref, "sha256": sha256_bytes(intent_bytes),
    }:
        return None
    loaded_article = _read_json(newsroom, article.get("ref"))
    if loaded_article is None or sha256_bytes(loaded_article[1]) != article.get("sha256"):
        return None
    loaded_dossier = _read_json(newsroom, dossier.get("ref"))
    if loaded_dossier is None or sha256_bytes(loaded_dossier[1]) != dossier.get("sha256"):
        return None
    article_document = loaded_article[0]
    dossier_document = loaded_dossier[0]
    article_ref = PurePosixPath(article["ref"])
    if (len(article_ref.parts) < 3 or article_ref.parts[0] != "stories"
            or article_ref.parts[2] != "articles"):
        return None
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
    newsroom = Path(newsroom)
    head = _receipt_delivery(newsroom, record)
    if head is None:
        return {"schema_version": 1, "entries": []}
    entries: list[dict] = []
    seen: set[str] = set()
    delivery: dict | None = head
    while delivery is not None:
        receipt_ref = delivery["receipt_ref"]
        if receipt_ref in seen:
            raise PublicationError("verified delivery receipt chain contains a cycle")
        seen.add(receipt_ref)
        found = _intent_for(newsroom, receipt_ref)
        if found is None:
            break
        intent, intent_ref, intent_bytes = found
        entry = _verified_entry(newsroom, delivery, intent, intent_ref, intent_bytes)
        if entry is not None:
            entries.append(entry)
        predecessor = intent.get("predecessor_receipt_ref")
        if predecessor is None:
            break
        delivery = _receipt_delivery(newsroom, {"delivery_ref": predecessor})
    entries.reverse()
    for sequence, entry in enumerate(entries, 1):
        entry["sequence"] = sequence
    return {"schema_version": 1, "entries": entries}


def write_coverage_index(newsroom: Path, record: dict) -> str:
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
