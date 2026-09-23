"""Safe, one-way continuation of a settled Gazette newsroom.

Continuation is deliberately a filesystem import rather than a clone.  A new
newsroom owns its own Git repositories and editorial authority; the old
newsroom remains where it is and can never be resumed through this path.

A settled newsroom has already removed its commission's working material, so
what an import carries forward is exactly what outlives a commission: its
publications, its observation and beat memory and the source bytes they name.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from typing import Iterator

from .editorial import EDITORIAL_CONTRACT
from .records import (RecordConflict, admission_reason, create_newsroom, read_record, replace_record,
                      newsroom_lock, transition_to_cycle, validate_cycle_id,
                      write_immutable_json)


class ContinuationError(RuntimeError):
    pass


_TRANSIENT = {"record.json", ".git", ".gazette.lock", ".gazette-runtime", "practices"}
def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _regular_files(root: Path) -> Iterator[Path]:
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise ContinuationError(f"retained newsroom artifact is a symlink: {path.relative_to(root)}")
        if path.is_file():
            yield path


def _copy_tree(source: Path, destination: Path) -> list[dict[str, str]]:
    """Copy bytes independently and return a manifest suitable for verification."""
    destination.mkdir(parents=True, exist_ok=True)
    for directory in source.rglob("*"):
        if directory.is_symlink():
            raise ContinuationError(f"retained newsroom artifact is a symlink: {directory}")
        if directory.is_dir():
            (destination / directory.relative_to(source)).mkdir(parents=True, exist_ok=True)
    manifest = []
    for path in _regular_files(source):
        relative = path.relative_to(source)
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        # copy2, rather than copytree's link-dest or Git alternates, gives the
        # next newsroom independent evidence and object storage.
        shutil.copy2(path, target, follow_symlinks=False)
        source_stat, target_stat = path.stat(), target.stat()
        if source_stat.st_ino == target_stat.st_ino or _sha256(path) != _sha256(target):
            raise ContinuationError(f"could not independently verify copied artifact {relative}")
        manifest.append({"ref": relative.as_posix(), "sha256": _sha256(target)})
    return manifest


def _copy_retained_artifacts(source: Path, destination: Path) -> list[dict[str, str]]:
    manifest: list[dict[str, str]] = []
    for entry in sorted(source.iterdir(), key=lambda path: path.name):
        if entry.name in _TRANSIENT:
            continue
        if entry.is_symlink():
            raise ContinuationError(f"retained newsroom artifact is a symlink: {entry.name}")
        if entry.is_dir():
            copied = _copy_tree(entry, destination / entry.name)
            manifest.extend({"ref": f"{entry.name}/{item['ref']}", "sha256": item["sha256"]}
                            for item in copied)
            continue
        for path in (entry,):
            relative = path.relative_to(source)
            target = destination / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target, follow_symlinks=False)
            source_stat, target_stat = path.stat(), target.stat()
            if source_stat.st_ino == target_stat.st_ino or _sha256(path) != _sha256(target):
                raise ContinuationError(f"could not independently verify copied artifact {relative}")
            manifest.append({"ref": relative.as_posix(), "sha256": _sha256(target)})
    return manifest


def source_settlement_reason(record: dict) -> str | None:
    """Return a reason an imported newsroom cannot yet be treated as history."""
    if record.get("stage") != "settled":
        return "source newsroom is not settled"
    contract = record.get("editorial_contract")
    if contract not in {7, EDITORIAL_CONTRACT}:
        return (f"source newsroom uses editorial contract {contract if contract is not None else '(unversioned)'}; "
                f"this Gazette continues only contract-7 or contract-{EDITORIAL_CONTRACT} newsrooms. Finish and "
                "continue that commission with the Gazette release that started it (the last contract-6 release, "
                "84ec22f, or earlier)")
    from .lifecycle import cleanup_reason, pending_cleanup

    if pending_cleanup(record) is not None or cleanup_reason(record) is not None:
        return ("source newsroom still holds its settled commission's working material; run its cycle "
                "command to finish cleanup before continuing")
    probe = "continuation-probe"
    reason = admission_reason(record, probe)
    if reason:
        return reason
    outcome = record.get("editorial_outcome") or {}
    publication = record.get("publication") or {}
    if outcome.get("kind") == "approved" and publication.get("status") != "delivered":
        return "approved work has not been delivered"
    receipt_ref = publication.get("receipt_ref") or record.get("delivery_ref")
    if publication.get("status") == "delivered" or outcome.get("kind") == "approved":
        if not isinstance(receipt_ref, str):
            return "latest delivery has no verified receipt"
    return None


def _verify_delivery_receipt(source: Path, record: dict) -> None:
    """Verify retained delivery bytes, even when a later cycle held its story."""
    from .publish import PublicationError, _receipt_delivery, _relative
    try:
        delivery = _receipt_delivery(source, record)
        outcome = record.get("editorial_outcome") or {}
        if delivery is None:
            if outcome.get("kind") == "approved":
                raise ContinuationError("approved source has no verified delivery")
            return
        # The receipt's canonical action directory owns its intent, including
        # when a later hold has cleared the root publication association.
        intent_path = delivery["release_path"].parent / "intent.json"
        intent = json.loads(intent_path.read_text(encoding="utf-8"))
        if (intent.get("release_id") != delivery["release_id"]
                or intent.get("manifest_sha256") != delivery["receipt"]["manifest_sha256"]
                or intent.get("files") != delivery["manifest"]["files"]):
            raise ContinuationError("latest delivery intent and retained bytes disagree")
        # The delivered intent names its own publication package, which is what
        # a settled newsroom still holds after its commission was cleaned up.
        for name in ("article", "publication"):
            descriptor = intent[name]
            path = source / _relative(descriptor["ref"], f"delivered {name}")
            if path.is_symlink() or not path.is_file() or _sha256(path) != descriptor["sha256"]:
                raise ContinuationError(f"delivered publication package {name} is missing or changed")
    except (PublicationError, OSError, ValueError, KeyError, TypeError) as exc:
        raise ContinuationError(f"cannot verify source delivery: {exc}") from exc


def _reject_git_alternates(source: Path) -> None:
    for alternate in source.glob("**/objects/info/alternates"):
        if alternate.is_file() or alternate.is_symlink():
            raise ContinuationError("source newsroom uses Git alternates and cannot be independently copied")


def _existing_repeat(destination: Path, source: Path, cycle_id: str) -> dict | None:
    """Recognize an import this command already completed, from the destination alone.

    A completed import is proved by its own retention manifest: every artifact
    it copied is present with the digest recorded at copy time.  The source
    newsroom may since have changed or disappeared.
    """
    if not destination.exists():
        return None
    try:
        record = read_record(destination)
        continuation = record.get("continuation") or {}
        if continuation.get("source") != str(source) or record.get("active_cycle") != cycle_id:
            raise ContinuationError("configured destination belongs to a different import")
        from .publish import _relative
        manifest_path = destination / _relative(continuation["manifest_ref"], "continuation manifest")
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        if (manifest.get("source_record_sha256") != continuation.get("source_record_sha256")
                or manifest.get("source") != str(source)):
            raise ContinuationError("continuation completion manifest disagrees with its record")
        for item in manifest["retained_artifacts"]:
            copied = destination / _relative(item["ref"], "retained artifact")
            if copied.is_symlink() or not copied.is_file() or _sha256(copied) != item["sha256"]:
                raise ContinuationError(f"imported artifact {item['ref']} is missing or changed")
        return record
    except (RecordConflict, OSError, ValueError, KeyError, TypeError) as exc:
        raise ContinuationError(f"cannot verify completed continuation: {exc}") from exc


def _sync_tree(root: Path) -> None:
    # Rename makes completion visible atomically; syncing files and directories
    # first makes that completion durable as well.
    for path in _regular_files(root):
        with path.open("rb") as handle:
            os.fsync(handle.fileno())
    directories = [p for p in root.rglob("*") if p.is_dir()] + [root]
    for path in reversed(directories):
        fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)


def continue_newsroom(config, source_newsroom: Path, cycle_id: str) -> dict:
    """Atomically import one settled newsroom and commission one fresh cycle.

    It deliberately does not capture a baseline or execute a stage.  The normal
    cycle controller performs that work after this import is fully durable.
    """
    cycle_id = validate_cycle_id(cycle_id)
    requested_source = Path(source_newsroom)
    if not requested_source.is_absolute():
        raise ContinuationError("--continue-from must be an absolute newsroom path")
    destination = Path(config.newsroom)
    if not destination.is_absolute():
        raise ContinuationError("configured continuation destination must be an absolute path")
    source = requested_source.resolve()
    destination = destination.resolve()
    if source == destination or source in destination.parents or destination in source.parents:
        raise ContinuationError("source and continuation destination must be disjoint")
    # Recognition is based on the completed independent copy, never on the
    # continued availability or subsequent evolution of the source newsroom.
    if destination.exists():
        with newsroom_lock(destination):
            return _existing_repeat(destination, source, cycle_id)
    if not source.is_dir():
        raise ContinuationError("source newsroom cannot be resolved")
    with newsroom_lock(source):
        try:
            source_record_bytes = (source / "record.json").read_bytes()
            source_record = json.loads(source_record_bytes)
        except (OSError, json.JSONDecodeError) as exc:
            raise ContinuationError("source newsroom has no readable record.json") from exc
        if not isinstance(source_record, dict):
            raise ContinuationError("source newsroom record.json is not an object")
        if not isinstance(source_record.get("revision"), int):
            raise ContinuationError("source newsroom record has no usable revision")
        if cycle_id == source_record.get("active_cycle") or cycle_id in (source_record.get("cycles") or {}):
            raise ContinuationError("initial continuation requires a new cycle ID")
        source_digest = hashlib.sha256(source_record_bytes).hexdigest()
        if destination.exists():
            raise ContinuationError("configured continuation destination is not fresh")
        reason = source_settlement_reason(source_record)
        if reason:
            raise ContinuationError(f"cannot continue source newsroom: {reason}")
        _verify_delivery_receipt(source, source_record)
        _reject_git_alternates(source)
        destination.parent.mkdir(parents=True, exist_ok=True)
        temporary = Path(tempfile.mkdtemp(prefix=".gazette-continuation-", dir=destination.parent))
        try:
            create_newsroom(temporary)
            copied = _copy_retained_artifacts(source, temporary)
            # Preserve the root revision counter so a continuation is visibly the
            # next record transition, not a recreated historical record.
            (temporary / "record.json").write_bytes(source_record_bytes)
            fresh = transition_to_cycle(source_record, cycle_id)
            manifest_ref = f"continuations/{source_digest}.json"
            manifest = {"schema_version": 1, "source": str(source),
                        "source_record_sha256": source_digest, "retained_artifacts": copied}
            write_immutable_json(temporary, manifest_ref, manifest)
            fresh["continuation"] = {"source": str(source), "source_record_sha256": source_digest,
                                     "manifest_ref": manifest_ref}
            fresh["editorial_contract"] = EDITORIAL_CONTRACT
            replace_record(temporary, fresh, source_record.get("revision"))
            _sync_tree(temporary)
            os.rename(temporary, destination)
            fd = os.open(destination.parent, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
        except Exception:
            shutil.rmtree(temporary, ignore_errors=True)
            raise
    return read_record(destination)
