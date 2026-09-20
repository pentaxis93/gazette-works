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


class RecordConflict(RuntimeError):
    pass


class LockBusy(RuntimeError):
    pass


def _record_path(newsroom: Path) -> Path:
    return newsroom / "record.json"


def initial_record() -> dict:
    return {
        "schema_version": 1, "revision": 0, "active_cycle": None, "active_story": None,
        "stage": "idle", "run": None, "stop": None, "publication": None,
        "baseline_ref": None, "brief_ref": None, "dossier_ref": None,
        "editorial_outcome": None, "delivery_ref": None, "cycles": {},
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
    for directory in ("evidence", "baselines", "sources", "briefs", "stories", "publications"):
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
    run = record.get("run") or {}
    if run.get("ownership") in {"live", "unresolved"} or run.get("invocation"):
        return "unresolved Run ownership"
    stop = record.get("stop") or {}
    if stop.get("effective"):
        return "effective stop"
    publication = record.get("publication") or {}
    if publication.get("status") == "unresolved":
        return "unresolved publication"
    if (record.get("active_cycle") == cycle_id and record.get("baseline_ref")
            and record.get("stage") != "blocked"):
        return "reuse"
    if record.get("active_cycle") and record.get("stage") not in {"settled", "idle", "blocked"}:
        return "unfinished invocation"
    return None
