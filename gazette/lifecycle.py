"""Removing a finished commission's working material.

Gazette's durable record is its publications, its observation memory and its
beat knowledge.  A commission's drafts, previews, assessments, dossiers,
assignments, invocations and returns exist to complete that commission and
recover from an interruption; once it is delivered, declined, held or
abandoned, they are obsolete.  Cleanup removes them under the newsroom lock and
leaves a newsroom that still answers every question a later cycle asks.

The record is replaced before anything is deleted, so a stopped cleanup leaves
a marker rather than a record naming files that are gone.  A later command
completes it; deleting an already-absent file succeeds.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Iterator

from .editorial import EDITORIAL_CONTRACT
from .records import RecordConflict, read_record, replace_record
from .retention import is_durable


class LifecycleError(RuntimeError):
    """Working material cannot safely be removed yet."""


# Gazette owns these directories entirely: everything in them belongs to some
# commission.  Anything outside them -- the record, the lock, installed
# practices and runtime, the observation repository mirrors under ``sources``,
# publication packages and continuation manifests -- is never touched.
WORKING_DIRECTORIES = ("assignments", "invocations", "returns", "previews", "stories", "selections",
                       "catalogs", "contexts", "coverage", "baselines", "briefs", "evidence", "beats")

# Per-cycle pointers to working material.  Observation and beat memory, the
# delivery receipt and the settled outcome are not among them.
WORKING_REFS = ("dossier_ref", "article_ref", "preview_ref", "selection_ref", "commission_ref",
                "investigation_request_ref", "brief_ref", "return_ref")

_TERMINAL = {"approved", "decline", "hold", "abandoned"}


def pending_cleanup(record: dict) -> str | None:
    """Return the cycle whose cleanup a previous command began but did not finish."""
    marker = record.get("cleanup")
    if isinstance(marker, dict) and isinstance(marker.get("cycle_id"), str):
        return marker["cycle_id"]
    return None


def cleanup_reason(record: dict) -> str | None:
    """Return the settled outcome whose working material may now be removed, or None.

    Cleanup never runs while a stage invocation is unresolved, while delivery is
    pending, uncertain or blocked, or before an approval has actually been
    delivered: an uncertain delivery still needs the information that would
    finish or verify it.
    """
    if record.get("stage") != "settled" or not isinstance(record.get("active_cycle"), str):
        return None
    invocation = record.get("invocation")
    if isinstance(invocation, dict) and invocation.get("revision") == record.get("revision"):
        return None
    publication = record.get("publication") or {}
    status = publication.get("status")
    if status not in (None, "delivered"):
        return None
    outcome = record.get("editorial_outcome") or {}
    kind = outcome.get("kind")
    if kind not in _TERMINAL:
        return None
    if kind == "approved" and status != "delivered":
        return None
    if not any(isinstance(record.get(key), str) for key in WORKING_REFS):
        return None
    return kind


def _observation_references(newsroom: Path, reference: str) -> Iterator[str]:
    """The baselines and response bytes an observation baseline or change context reads through."""
    try:
        document = json.loads((newsroom / reference).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return
    pending = [document]
    while pending:
        value = pending.pop()
        if isinstance(value, dict):
            for key, item in value.items():
                if key in {"ref", "evidence_ref"} and isinstance(item, str) and (
                        item.startswith("evidence/") or item.startswith("baselines/")):
                    yield item
                else:
                    pending.append(item)
        elif isinstance(value, list):
            pending.extend(value)


def _latest_usable_baseline(newsroom: Path) -> str | None:
    """The most recent usable observation, which the next change context compares against."""
    best: tuple[str, str] | None = None
    directory = newsroom / "baselines"
    if not directory.is_dir():
        return None
    for path in sorted(directory.glob("*.json")):
        reference = path.relative_to(newsroom).as_posix()
        try:
            baseline = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if not isinstance(baseline, dict) or not baseline.get("usable", True):
            continue
        ended = baseline.get("collection_ended_at") or ""
        if best is None or (ended, reference) > best:
            best = (ended, reference)
    return best[1] if best is not None else None


def _beat_references(newsroom: Path, reference: str) -> Iterator[str]:
    """Every durable file one beat revision keeps, and the bytes a source descriptor names."""
    try:
        beat = json.loads((newsroom / reference).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return
    if not isinstance(beat, dict):
        return
    for section in ("orientation", "baselines", "trajectories", "threads", "leads"):
        for item in beat.get(section) or []:
            for value in (item.get("refs") or []) if isinstance(item, dict) else []:
                if not isinstance(value, str) or not is_durable(value):
                    continue
                yield value
                try:
                    descriptor = json.loads((newsroom / value).read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    continue
                if isinstance(descriptor, dict) and isinstance(descriptor.get("evidence_ref"), str):
                    yield descriptor["evidence_ref"]


def keep_set(newsroom: Path, record: dict) -> set[str]:
    """Everything inside Gazette's working directories that outlives the commission."""
    newsroom = Path(newsroom)
    keep: set[str] = set()
    for key in ("baseline_ref", "change_context_ref", "coverage_index_ref"):
        value = record.get(key)
        if isinstance(value, str):
            keep.add(value)
    latest = _latest_usable_baseline(newsroom)
    if latest is not None:
        keep.add(latest)
    for reference in (record.get("beat_refs") or {}).values():
        if isinstance(reference, str):
            keep.add(reference)
            keep.update(_beat_references(newsroom, reference))
    # A kept baseline or change context, whether current or cited by a beat,
    # keeps the baselines and response bytes it is read through.
    unread = [reference for reference in keep if reference.startswith(("baselines/", "contexts/"))]
    while unread:
        for found in _observation_references(newsroom, unread.pop()):
            if found not in keep:
                keep.add(found)
                if found.startswith("baselines/"):
                    unread.append(found)
    return keep


def _remove_working_material(newsroom: Path, keep: set[str]) -> list[str]:
    """Delete every file in Gazette's working directories that the keep set does not name."""
    removed = []
    for name in WORKING_DIRECTORIES:
        root = newsroom / name
        if root.is_symlink():
            raise LifecycleError(f"newsroom working directory {name} is a symlink")
        if not root.is_dir():
            continue
        for path in sorted(root.rglob("*"), key=lambda item: len(item.parts), reverse=True):
            relative = path.relative_to(newsroom).as_posix()
            if path.is_symlink():
                raise LifecycleError(f"working material {relative} is a symlink")
            if path.is_file():
                if relative in keep:
                    continue
                path.unlink(missing_ok=True)
                removed.append(relative)
            elif path.is_dir() and not any(path.iterdir()):
                path.rmdir()
    return removed


def _compacted(record: dict, cycle_id: str) -> dict:
    """The record a finished commission leaves: its result, its memory, nothing working."""
    updated = dict(record)
    updated.update({key: None for key in WORKING_REFS})
    outcome = record.get("editorial_outcome") or {}
    if outcome:
        updated["editorial_outcome"] = {"kind": outcome.get("kind"), "reason": outcome.get("reason")}
    updated["cleanup"] = {"cycle_id": cycle_id}
    cycles = dict(record.get("cycles") or {})
    cycles[cycle_id] = {"stage": record.get("stage"), "story_id": record.get("active_story"),
                        "outcome": updated["editorial_outcome"],
                        "delivery_ref": record.get("delivery_ref")}
    updated["cycles"] = cycles
    return updated


def clean_commission(newsroom: Path, record: dict) -> dict:
    """Remove one settled commission's working material; the caller holds the newsroom lock.

    The record is replaced first, so the newsroom never names a file this
    deletion is about to remove.  The marker is cleared last, which makes an
    interrupted cleanup resumable and a completed one idempotent.
    """
    newsroom = Path(newsroom)
    cycle_id = record.get("active_cycle")
    if not isinstance(cycle_id, str):
        raise LifecycleError("cleanup needs an active cycle")
    if pending_cleanup(record) != cycle_id:
        if cleanup_reason(record) is None:
            raise LifecycleError("this commission's working material cannot be removed yet")
        try:
            replace_record(newsroom, _compacted(record, cycle_id), record["revision"])
        except RecordConflict as exc:
            raise LifecycleError(str(exc)) from exc
        record = read_record(newsroom)
    _remove_working_material(newsroom, keep_set(newsroom, record))
    finished = dict(record)
    finished["cleanup"] = None
    try:
        replace_record(newsroom, finished, record["revision"])
    except RecordConflict as exc:
        raise LifecycleError(str(exc)) from exc
    return read_record(newsroom)


def settle_working_material(newsroom: Path, record: dict) -> dict:
    """Finish a pending cleanup, or remove a settled commission's material, if either applies."""
    # Earlier contracts' delivered history depends on their working material.
    if record.get("editorial_contract") != EDITORIAL_CONTRACT:
        return record
    if pending_cleanup(record) is not None or cleanup_reason(record) is not None:
        return clean_commission(newsroom, record)
    return record


def _earlier_contract_reason(record: dict) -> str | None:
    """Abandonment applies this release's settlement and cleanup; an earlier
    contract's commission is finished or discarded with its own release."""
    contract = record.get("editorial_contract")
    if contract == EDITORIAL_CONTRACT:
        return None
    from .cycle import _FOUR_STAGE, _LEGACY_RELEASES

    _description, release = _LEGACY_RELEASES.get(contract, _FOUR_STAGE)
    return (f"the commission uses editorial contract {contract if contract is not None else '(unversioned)'}; "
            f"abandon or finish it with the Gazette release that started it ({release} or earlier)")


def abandon_reason(record: dict, cycle_id: str) -> str | None:
    """Return why this commission cannot be abandoned, or None.

    Abandonment discards work the newsroom has not published.  It is refused
    while anything could still be running or in flight, and while an approval
    has been made but not delivered: that selection is finished editorial work,
    and only delivery or a deliberate later decision settles it.
    """
    contract_refusal = _earlier_contract_reason(record)
    if contract_refusal:
        return contract_refusal
    if record.get("active_cycle") != cycle_id:
        return f"cycle {cycle_id} is not this newsroom's active cycle"
    if record.get("stage") == "settled":
        return "the active cycle is already settled; run the cycle command to finish it"
    invocation = record.get("invocation")
    if isinstance(invocation, dict) and invocation.get("revision") == record.get("revision"):
        return ("an unsettled stage invocation is outstanding; run the cycle command to settle it "
                "before abandoning")
    publication = record.get("publication") or {}
    if publication.get("status") in {"pending", "uncertain", "blocked", "unresolved"}:
        return "a publication action is unresolved"
    outcome = record.get("editorial_outcome") or {}
    if outcome.get("kind") == "approved" and publication.get("status") != "delivered":
        return "an approved article has not been delivered"
    return None


def abandon_commission(config, cycle_id: str, reason: str) -> dict:
    """Record one deliberate abandonment of the active commission and remove its material."""
    from . import agents
    from .records import newsroom_lock, validate_cycle_id

    if not isinstance(reason, str) or not reason.strip():
        raise LifecycleError("abandonment needs a substantive reason")
    cycle_id = validate_cycle_id(cycle_id)
    newsroom = Path(config.newsroom)
    with newsroom_lock(newsroom):
        record = read_record(newsroom)
        # An earlier contract's record is refused before any current-release check.
        legacy = _earlier_contract_reason(record)
        if legacy:
            raise LifecycleError(f"cannot abandon cycle {cycle_id}: {legacy}")
        invocation = record.get("invocation")
        if isinstance(invocation, dict) and invocation.get("revision") == record.get("revision"):
            live = agents.invocation_liveness(newsroom / invocation["dir"])
            if live:
                raise LifecycleError(f"invocation {invocation['dir']} is still live ({live})")
        refusal = abandon_reason(record, cycle_id)
        if refusal:
            raise LifecycleError(f"cannot abandon cycle {cycle_id}: {refusal}")
        abandoned = dict(record)
        abandoned.update({"stage": "settled", "blocker": None, "invocation": None,
                          "editorial_outcome": {"kind": "abandoned", "reason": reason,
                                                "revisit_condition": None}})
        try:
            replace_record(newsroom, abandoned, record["revision"])
        except RecordConflict as exc:
            raise LifecycleError(str(exc)) from exc
        return clean_commission(newsroom, read_record(newsroom))
