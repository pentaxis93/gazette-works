"""Safe, one-way continuation of a settled Gazette newsroom.

Continuation is deliberately a filesystem import rather than a clone.  A new
newsroom owns its own Git repositories and editorial authority; the old
newsroom is retained as evidence and can never be resumed through this path.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
from typing import Iterator
from dataclasses import replace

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


def _archive_runtime(source: Path, destination: Path, archive_id: str, source_record: bytes) -> str:
    archive_root = destination / "history" / archive_id
    archive_root.mkdir(parents=True, exist_ok=True)
    (archive_root / "record.json").write_bytes(source_record)
    # Preserve a complete inert historical image.  In particular, Run's journal,
    # practices and source object database remain inspectable but are not active
    # under the destination's .git or runtime paths.
    for entry in sorted(source.iterdir(), key=lambda path: path.name):
        if entry.name in {"record.json", ".gazette.lock"}:
            continue
        if entry.is_symlink():
            raise ContinuationError(f"legacy history artifact is a symlink: {entry.name}")
        if entry.is_dir():
            _copy_tree(entry, archive_root / entry.name)
        elif entry.is_file():
            target = archive_root / entry.name
            shutil.copy2(entry, target, follow_symlinks=False)
            if entry.stat().st_ino == target.stat().st_ino or _sha256(entry) != _sha256(target):
                raise ContinuationError(f"could not independently verify archived artifact {entry.name}")
    return f"history/{archive_id}/record.json"


def _source_discovery(config, source: Path, record: dict) -> dict | None:
    """Use the configured Run inspector when the source has Run associations."""
    association = record.get("run") or {}
    routing = getattr(config, "routing_config", None)
    if not association and not (routing and Path(routing).is_file()):
        return None
    if not (routing and Path(routing).is_file()):
        raise ContinuationError("cannot inspect source Run ownership without configured routing")
    from . import run
    try:
        source_config = replace(config, newsroom=source)
        discovered = run.discover(source_config, source)
        body = discovered.get("body") or association.get("body")
        run_id = discovered.get("run_id") or association.get("id")
        if isinstance(body, str) and isinstance(run_id, str):
            inspection = run.inspect(source_config, source, body, run_id)
            # Discovery fields drive admission; the saved inspection is evidence
            # that an extant Run was not silently ignored.
            discovered = dict(discovered) | {"inspection": inspection}
            for field in ("stop_requested", "unsettled_attempts", "barriers", "execution_status"):
                if field in inspection:
                    discovered[field] = inspection[field]
        return discovered
    except run.RunError as exc:
        raise ContinuationError(f"cannot inspect source Run ownership: {exc}") from exc


def source_settlement_reason(record: dict, discovered: dict | None = None) -> str | None:
    """Return a reason an imported newsroom cannot yet be treated as history."""
    if record.get("stage") != "settled":
        return "source newsroom is not settled"
    probe = "continuation-probe"
    reason = admission_reason(record, probe, discovered=discovered)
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
        article = intent["article"]
        article_path = source / _relative(article["ref"], "delivered article")
        if (intent.get("release_id") != delivery["release_id"]
                or intent.get("manifest_sha256") != delivery["receipt"]["manifest_sha256"]
                or intent.get("files") != delivery["manifest"]["files"]
                or article_path.is_symlink() or _sha256(article_path) != article["sha256"]):
            raise ContinuationError("latest delivery intent and retained bytes disagree")
        if outcome.get("kind") == "approved" and (
                outcome.get("article_ref") != article["ref"] or record.get("article_ref") != article["ref"]):
            raise ContinuationError("approved source article is not its verified delivery")
    except (PublicationError, OSError, ValueError, KeyError, TypeError) as exc:
        raise ContinuationError(f"cannot verify source delivery: {exc}") from exc


def _reject_git_alternates(source: Path) -> None:
    for alternate in source.glob("**/objects/info/alternates"):
        if alternate.is_file() or alternate.is_symlink():
            raise ContinuationError("source newsroom uses Git alternates and cannot be independently copied")


def _existing_repeat(destination: Path, source: Path, cycle_id: str) -> dict | None:
    if not destination.exists():
        return None
    try:
        record = read_record(destination)
        continuation = record.get("continuation") or {}
        if continuation.get("source") != str(source) or record.get("active_cycle") != cycle_id:
            raise ContinuationError("configured destination belongs to a different import")
        from .publish import _relative
        manifest_path = destination / _relative(continuation["archive_ref"], "continuation manifest")
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        if (manifest.get("source_record_sha256") != continuation.get("source_record_sha256")
                or manifest.get("source") != str(source) or not manifest.get("archive_files")):
            raise ContinuationError("continuation completion manifest disagrees with its record")
        archive = manifest_path.parent
        expected = manifest["archive_files"]
        actual = {p.relative_to(archive).as_posix(): _sha256(p)
                  for p in _regular_files(archive) if p != manifest_path}
        if actual != expected or actual.get("record.json") != continuation["source_record_sha256"]:
            raise ContinuationError("continuation archive does not match its completion manifest")
        # Earlier file-only manifests remain inspectable. New imports also bind
        # empty directories, which Git needs even when all refs are packed.
        if "archive_directories" in manifest:
            directories = sorted(p.relative_to(archive).as_posix() for p in archive.rglob("*") if p.is_dir())
            if directories != manifest["archive_directories"]:
                raise ContinuationError("continuation archive directories do not match its manifest")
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
    # Recognition is based on the completed independent archive, never on the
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
        reason = source_settlement_reason(source_record, _source_discovery(config, source, source_record))
        if reason:
            raise ContinuationError(f"cannot continue source newsroom: {reason}")
        _verify_delivery_receipt(source, source_record)
        _reject_git_alternates(source)
        destination.parent.mkdir(parents=True, exist_ok=True)
        temporary = Path(tempfile.mkdtemp(prefix=".gazette-continuation-", dir=destination.parent))
        try:
            create_newsroom(temporary)
            copied = _copy_retained_artifacts(source, temporary)
            archive_id = source_digest[:24]
            archive_ref = _archive_runtime(source, temporary, archive_id, source_record_bytes)
            # Preserve the root revision counter so a continuation is visibly the
            # next record transition, not a recreated historical record.
            (temporary / "record.json").write_bytes(source_record_bytes)
            fresh = transition_to_cycle(source_record, cycle_id)
            manifest_ref = f"history/{archive_id}/continuation.json"
            manifest = {"schema_version": 1, "source": str(source),
                        "source_record_sha256": source_digest, "archive_record_ref": archive_ref,
                        "retained_artifacts": copied,
                        "archive_directories": sorted(p.relative_to(temporary / "history" / archive_id).as_posix()
                                                      for p in (temporary / "history" / archive_id).rglob("*") if p.is_dir()),
                        "archive_files": {p.relative_to(temporary / "history" / archive_id).as_posix(): _sha256(p)
                                          for p in _regular_files(temporary / "history" / archive_id)}}
            write_immutable_json(temporary, manifest_ref, manifest)
            fresh["continuation"] = {"source": str(source), "source_record_sha256": source_digest,
                                      "archive_ref": manifest_ref}
            fresh["editorial_contract"] = 2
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
