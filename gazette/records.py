"""Single-record newsroom storage, replacement and admission rules."""

from __future__ import annotations

from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import subprocess
import tempfile
from typing import Iterator
import re


class RecordConflict(RuntimeError):
    pass


class LockBusy(RuntimeError):
    pass


_CYCLE_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")


def validate_cycle_id(cycle_id: object) -> str:
    """Return a path-safe, durable editorial-cycle identifier.

    Cycle IDs become part of immutable artifact names (for example the saved
    selection context).  Treat them as identifiers, never as path fragments.
    """
    if not isinstance(cycle_id, str) or not _CYCLE_ID.fullmatch(cycle_id):
        raise RecordConflict("cycle ID must contain only letters, digits, '.', '_' or '-'")
    return cycle_id


def canonical_json_bytes(value: object) -> bytes:
    """The stable byte representation used by immutable Gazette records."""
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)
            + "\n").encode("utf-8")


def sha256_bytes(value: bytes) -> str:
    import hashlib

    return hashlib.sha256(value).hexdigest()


def _relative_artifact(reference: str) -> Path:
    if not isinstance(reference, str) or not reference:
        raise RecordConflict("artifact reference must be a canonical relative path")
    path = Path(reference)
    if path.is_absolute() or ".." in path.parts or path.as_posix() != reference:
        raise RecordConflict("artifact reference must be a canonical relative path")
    return path


def _fsync_directory(path: Path) -> None:
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def write_immutable_artifact(newsroom: Path, reference: str, payload: bytes) -> str:
    """Create an artifact once, durably and atomically, or prove a repeat supplies its bytes.

    This is Gazette's one writer of immutable newsroom artifacts.  The bytes are
    written and synced in a temporary sibling, then published under the final
    name with an exclusive hard link, so the final name is either absent or
    complete even if the process stops mid-write.  Every directory from the
    artifact's parent up to the newsroom is synced before returning, including
    when a replay finds identical bytes left by an interrupted earlier attempt,
    so a root record written afterwards never names an entry that is not durable.
    Identical existing bytes are success; different bytes are a collision.
    """
    newsroom = Path(newsroom)
    relative = _relative_artifact(reference)
    target = newsroom / relative
    current = newsroom
    for part in relative.parts[:-1]:
        current = current / part
        if current.is_symlink():
            raise RecordConflict(f"immutable artifact path {reference} traverses a symlink")
        if not current.exists():
            current.mkdir()

    def sync_directories() -> None:
        directory = target.parent
        while True:
            _fsync_directory(directory)
            if directory == newsroom:
                return
            directory = directory.parent

    def existing_matches() -> bool:
        if target.is_symlink() or not target.is_file():
            return False
        return target.read_bytes() == payload

    if target.exists() or target.is_symlink():
        if not existing_matches():
            raise RecordConflict(f"immutable artifact collision at {reference}")
        sync_directories()
        return reference
    fd, temporary = tempfile.mkstemp(prefix=f".{target.name}.", suffix=".tmp", dir=target.parent)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        try:
            os.link(temporary, target)
        except FileExistsError:
            if not existing_matches():
                raise RecordConflict(f"immutable artifact collision at {reference}") from None
    finally:
        os.unlink(temporary)
    sync_directories()
    return reference


def write_immutable_json(newsroom: Path, reference: str, value: object) -> str:
    return write_immutable_artifact(newsroom, reference, canonical_json_bytes(value))


def _record_path(newsroom: Path) -> Path:
    return newsroom / "record.json"


def initial_record() -> dict:
    return {
        "schema_version": 1, "revision": 0, "active_cycle": None, "active_story": None,
        "stage": "idle", "invocation": None, "stop": None, "publication": None,
        "baseline_ref": None, "brief_ref": None, "dossier_ref": None, "article_ref": None,
        "beat_refs": {}, "coverage_index_ref": None, "selection_ref": None, "change_context_ref": None,
        "editorial_outcome": None, "return_ref": None, "delivery_ref": None, "cleanup": None,
        "cycles": {},
    }


def _write_new(path: Path, value: dict) -> None:
    encoded = (json.dumps(value, sort_keys=True, indent=2) + "\n").encode()
    with path.open("wb") as handle:
        handle.write(encoded)
        handle.flush()
        os.fsync(handle.fileno())


def create_newsroom(newsroom: Path) -> None:
    newsroom.mkdir(parents=True, exist_ok=True)
    if not (newsroom / ".git").exists():
        subprocess.run(["git", "init", str(newsroom)], check=True, capture_output=True)
    for directory in (
        "evidence", "baselines", "sources", "briefs", "stories", "returns", "publications",
        "coverage", "beats", "selections",
    ):
        (newsroom / directory).mkdir(exist_ok=True)
    if not _record_path(newsroom).exists():
        _write_new(_record_path(newsroom), initial_record())


def read_record(newsroom: Path) -> dict:
    try:
        return json.loads(_record_path(newsroom).read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise RecordConflict("newsroom record.json is missing") from exc


def replace_record(newsroom: Path, record: dict, expected_revision: int) -> int:
    current = read_record(newsroom)
    if current.get("revision") != expected_revision:
        raise RecordConflict(f"record revision conflict: expected {expected_revision}, found {current.get('revision')}")
    replacement = dict(record)
    replacement["revision"] = expected_revision + 1
    fd, temporary = tempfile.mkstemp(prefix=".record-", suffix=".tmp", dir=newsroom)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write((json.dumps(replacement, sort_keys=True, indent=2) + "\n").encode())
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary, _record_path(newsroom))
        directory_fd = os.open(newsroom, os.O_DIRECTORY)
        try:
            os.fsync(directory_fd)
        finally:
            os.close(directory_fd)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    return replacement["revision"]


@contextmanager
def newsroom_lock(newsroom: Path) -> Iterator[None]:
    newsroom = Path(newsroom)
    handle = (newsroom / ".gazette.lock").open("a+")
    try:
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise LockBusy("an in-flight Gazette command holds the newsroom lock") from exc
        yield
    finally:
        handle.close()


def admission_reason(record: dict, cycle_id: str) -> str | None:
    """Return the durable condition that prevents a new stage or baseline.

    The root record is Gazette's state.  A different cycle ID never creates a
    second owning record to evade an unsettled invocation or an effective stop.
    """
    validate_cycle_id(cycle_id)
    invocation = record.get("invocation")
    if isinstance(invocation, dict) and invocation.get("revision") == record.get("revision"):
        return "unresolved agent invocation"
    # Associations saved by the retired WeForge Run boundary remain binding history.
    run = record.get("run") or {}
    if run.get("ownership") in {"live", "returning", "unresolved"}:
        return "unresolved Run ownership"
    if run.get("invocation") and run.get("ownership") != "settled":
        return "unresolved Run ownership"
    stop = record.get("stop") or {}
    if stop.get("effective"):
        return "effective stop"
    outcome = record.get("editorial_outcome") or {}
    # A settled approval's own cycle may only reconcile its saved delivery.  It
    # still passed the invocation/stop checks above, and a different cycle cannot use
    # this exception to discard the undelivered selection.
    if (record.get("active_cycle") == cycle_id and record.get("stage") == "settled"
            and outcome.get("kind") == "approved"):
        return "reuse"
    publication = record.get("publication") or {}
    if publication.get("status") in {"pending", "uncertain", "blocked", "unresolved"}:
        return "unresolved publication"
    if outcome.get("kind") == "approved" and publication.get("status") != "delivered":
        return "unresolved publication"
    blocker = record.get("blocker") or {}
    if record.get("stage") == "blocked" and blocker.get("kind") in {
            "run_failure", "association_failure", "return_failure", "stage_prerequisite", "agent_failure",
            "render_mismatch"}:
        return "blocked editorial commission"
    if (record.get("active_cycle") == cycle_id and record.get("stage") == "settled"):
        return "reuse"
    if (record.get("active_cycle") == cycle_id and record.get("baseline_ref")
            and record.get("stage") != "blocked"):
        return "reuse"
    if cycle_id in (record.get("cycles") or {}) and record.get("active_cycle") != cycle_id:
        return "historical cycle"
    if record.get("active_cycle") and record.get("stage") not in {"settled", "idle", "blocked"}:
        return "unfinished invocation"
    return None


def cycle_snapshot(record: dict) -> dict:
    """Capture what outlives the current cycle before a fresh one supersedes it.

    Working pointers are deliberately absent: a finished commission's dossier,
    article, preview and returns are removed, so history records its result,
    its observation and beat memory and its delivery instead of naming them.
    """
    return {key: record.get(key) for key in (
        "stage", "active_story", "baseline_ref", "change_context_ref",
        "beat_refs", "coverage_index_ref",
        "editorial_outcome", "delivery_ref", "publication", "editorial_contract",
    )}


def transition_to_cycle(record: dict, cycle_id: str) -> dict:
    """Make one settled newsroom ready for a *new* cycle.

    This is intentionally a record-only transition.  Callers must first apply
    :func:`admission_reason`, including invocation recovery, while holding the
    newsroom lock.  It retains newsroom memory and delivery history but clears
    every per-cycle authority-bearing field.
    """
    cycle_id = validate_cycle_id(cycle_id)
    active = record.get("active_cycle")
    if active == cycle_id:
        return dict(record)
    cycles = dict(record.get("cycles") or {})
    if cycle_id in cycles:
        raise RecordConflict(f"historical cycle {cycle_id} cannot be recommissioned")
    if active is not None:
        validate_cycle_id(active)
        cycles[active] = dict(cycles.get(active) or {}) | cycle_snapshot(record)
    updated = dict(record)
    # A brief and the latest delivered receipt are newsroom memory.  An editor's
    # approval and a publication action are per-cycle authority and must never
    # be inherited by a fresh commission.
    updated.update({
        "active_cycle": cycle_id,
        "active_story": None,
        "stage": "idle",
        "baseline_ref": None,
        "change_context_ref": None,
        "selection_ref": None,
        "delivery_ref": record.get("delivery_ref") or (record.get("publication") or {}).get("receipt_ref"),
        "dossier_ref": None,
        "article_ref": None,
        "preview_ref": None,
        "commission_ref": None,
        "investigation_request_ref": None,
        "editorial_outcome": None,
        "return_ref": None,
        "publication": None,
        "run": None,
        "invocation": None,
        "stop": None,
        "blocker": None,
        "cycles": cycles,
    })
    cycles[cycle_id] = {"stage": "idle", "brief_ref": updated.get("brief_ref"),
                        "beat_refs": updated.get("beat_refs") or {},
                        "coverage_index_ref": updated.get("coverage_index_ref"),
                        "predecessor_cycle": active}
    return updated
