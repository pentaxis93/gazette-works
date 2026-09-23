"""Atomic newsroom records, immutable artifacts and the single-newsroom lock."""

from __future__ import annotations

from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tempfile
from typing import Iterator


class RecordConflict(RuntimeError):
    pass


class LockBusy(RuntimeError):
    pass


_CYCLE_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")
_LAYOUT_DIRS = ("craft", "beats", "sources", "baselines", "evidence", "publications",
                "corrections", "cycles", "work")


def validate_cycle_id(cycle_id: object) -> str:
    if not isinstance(cycle_id, str) or not _CYCLE_ID.fullmatch(cycle_id):
        raise RecordConflict("cycle ID must contain only letters, digits, '.', '_' or '-'")
    return cycle_id


def canonical_json_bytes(value: object) -> bytes:
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False)
            + "\n").encode("utf-8")


def sha256_bytes(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def _relative_artifact(reference: str) -> Path:
    if not isinstance(reference, str) or not reference:
        raise RecordConflict("artifact reference must be a canonical relative path")
    path = Path(reference)
    if path.is_absolute() or ".." in path.parts or path.as_posix() != reference:
        raise RecordConflict("artifact reference must be a canonical relative path")
    return path


def _fsync_directory(path: Path) -> None:
    descriptor = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def _fsync_file(path: Path) -> None:
    descriptor = os.open(path, os.O_RDONLY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def _fsync_tree(root: Path) -> None:
    directories = [root]
    for path in root.rglob("*"):
        if path.is_symlink():
            raise RecordConflict("new newsroom staging contains a symlink")
        if path.is_dir():
            directories.append(path)
            continue
        descriptor = os.open(path, os.O_RDONLY)
        try:
            os.fsync(descriptor)
        finally:
            os.close(descriptor)
    for directory in sorted(directories, key=lambda path: len(path.parts), reverse=True):
        _fsync_directory(directory)


def write_immutable_artifact(newsroom: Path, reference: str, payload: bytes) -> str:
    newsroom = Path(newsroom)
    target = newsroom / _relative_artifact(reference)
    current = newsroom
    for part in target.relative_to(newsroom).parts[:-1]:
        current /= part
        if current.is_symlink():
            raise RecordConflict(f"immutable artifact path {reference} traverses a symlink")
        current.mkdir(exist_ok=True)
    if target.exists() or target.is_symlink():
        if target.is_symlink() or not target.is_file() or target.read_bytes() != payload:
            raise RecordConflict(f"immutable artifact collision at {reference}")
        _fsync_file(target)
        _fsync_directory(target.parent)
        return reference
    descriptor, temporary = tempfile.mkstemp(prefix=f".{target.name}.", suffix=".tmp", dir=target.parent)
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        try:
            os.link(temporary, target)
        except FileExistsError:
            if target.is_symlink() or target.read_bytes() != payload:
                raise RecordConflict(f"immutable artifact collision at {reference}") from None
    finally:
        os.unlink(temporary)
    _fsync_directory(target.parent)
    return reference


def write_immutable_json(newsroom: Path, reference: str, value: object) -> str:
    return write_immutable_artifact(newsroom, reference, canonical_json_bytes(value))


def initial_record() -> dict:
    return {"revision": 0, "active_cycle": None, "stage": "idle", "task": None,
            "invocation": None, "outcome": None, "publication": None, "delivery_ref": None}


_RECORD_KEYS = set(initial_record()) | {"progress", "selection_ref"}


def _not_newsroom(newsroom: Path) -> RecordConflict:
    return RecordConflict(f"{newsroom} is not a Gazette newsroom")


def _write_new(path: Path, value: object) -> None:
    with path.open("xb") as handle:
        handle.write(canonical_json_bytes(value))
        handle.flush()
        os.fsync(handle.fileno())


def create_newsroom(newsroom: Path) -> None:
    newsroom = Path(newsroom)
    newsroom.parent.mkdir(parents=True, exist_ok=True)
    founding_lock = newsroom.parent / f".{newsroom.name}.gazette-founding.lock"
    with founding_lock.open("a+") as handle:
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise LockBusy("another Gazette command is founding the newsroom") from exc
        if newsroom.exists() and any(newsroom.iterdir()):
            raise _not_newsroom(newsroom)
        staging = newsroom.parent / f".{newsroom.name}.gazette-initializing"
        if staging.exists() or staging.is_symlink():
            if staging.is_symlink() or not staging.is_dir():
                raise RecordConflict("newsroom initialization path is not a directory")
            shutil.rmtree(staging)
        staging.mkdir()
        try:
            for directory in _LAYOUT_DIRS:
                (staging / directory).mkdir()
            from .craft import seed_craft, validate_craft
            seed_craft(staging)
            validate_craft(staging / "craft", founding=True)
            _write_new(staging / "coverage.json", {"stories": []})
            _write_new(staging / "record.json", initial_record())
            _fsync_tree(staging)
            os.replace(staging, newsroom)
            _fsync_directory(newsroom.parent)
        except BaseException:
            if staging.exists():
                shutil.rmtree(staging)
            raise
    require_current_layout(newsroom)


def require_current_layout(newsroom: Path) -> None:
    newsroom = Path(newsroom)
    if (not (newsroom / "record.json").is_file() or any(not (newsroom / name).is_dir()
            for name in _LAYOUT_DIRS) or not (newsroom / "craft" / ".git").is_dir()):
        raise _not_newsroom(newsroom)
    try:
        record = json.loads((newsroom / "record.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise RecordConflict("newsroom record.json is unreadable") from exc
    if not isinstance(record, dict) or set(record) - _RECORD_KEYS:
        raise _not_newsroom(newsroom)
    try:
        from .craft import CraftError, validate_craft
        validate_craft(newsroom / "craft")
    except CraftError as exc:
        raise _not_newsroom(newsroom) from exc


def read_record(newsroom: Path) -> dict:
    require_current_layout(newsroom)
    try:
        value = json.loads((Path(newsroom) / "record.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise RecordConflict("newsroom record.json is unreadable") from exc
    if not isinstance(value, dict) or type(value.get("revision")) is not int:
        raise RecordConflict("newsroom record.json has an invalid shape")
    return value


def replace_record(newsroom: Path, record: dict, expected_revision: int) -> int:
    newsroom = Path(newsroom)
    current = read_record(newsroom)
    if current.get("revision") != expected_revision:
        raise RecordConflict(f"record revision conflict: expected {expected_revision}, found {current.get('revision')}")
    replacement = dict(record) | {"revision": expected_revision + 1}
    descriptor, temporary = tempfile.mkstemp(prefix=".record-", suffix=".tmp", dir=newsroom)
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(canonical_json_bytes(replacement))
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary, newsroom / "record.json")
        _fsync_directory(newsroom)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    return replacement["revision"]


def write_cycle(newsroom: Path, cycle_id: str, value: dict) -> str:
    validate_cycle_id(cycle_id)
    return write_immutable_json(newsroom, f"cycles/{cycle_id}.json", value)


@contextmanager
def newsroom_lock(newsroom: Path) -> Iterator[None]:
    newsroom = Path(newsroom)
    require_current_layout(newsroom)
    handle = (newsroom / ".gazette.lock").open("a+")
    try:
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise LockBusy("an in-flight Gazette command holds the newsroom lock") from exc
        yield
    finally:
        handle.close()
