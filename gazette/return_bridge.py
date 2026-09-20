"""Gazette's JSON-record return over a live WeForge Run control socket.

This is deliberately a domain bridge, not an import of Method's Markdown
bridge.  Gazette validates and writes its own newsroom artifacts, then gives
Run only the protocol-2 result whose checkpoint hashes the resulting root
record bytes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import socket
import stat
import sys
import uuid

from .cycle import stage_for_record
from .editorial import EditorialValidationError, prepare_stage_outcome, save_reader_assessment
from .records import RecordConflict, read_record, replace_record


EXIT_OK, EXIT_INVALID, EXIT_CHECKPOINT, EXIT_ASSOCIATION, EXIT_CONTROL = 0, 2, 3, 4, 5
MAX_MESSAGE = 16 * 1024 * 1024


class BridgeError(RuntimeError):
    def __init__(self, code: int, message: str):
        super().__init__(message)
        self.code = code


def _unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def _load(path: str, what: str) -> dict:
    try:
        data = Path(path).read_bytes()
        result = json.loads(data.decode("utf-8"), object_pairs_hook=_unique,
                            parse_constant=lambda value: (_ for _ in ()).throw(ValueError(value)))
    except (OSError, UnicodeDecodeError, ValueError) as exc:
        raise BridgeError(EXIT_INVALID, f"{what} is not strict UTF-8 JSON: {exc}") from None
    if not isinstance(result, dict):
        raise BridgeError(EXIT_INVALID, f"{what} must be a JSON object")
    return result


def read_invocation(path: str) -> dict:
    invocation = _load(path, f"prepared invocation {path}")
    required = ("protocol_version", "run_id", "invocation_id", "workspace", "body", "record",
                "control_socket")
    missing = [name for name in required if name not in invocation]
    if missing:
        raise BridgeError(EXIT_INVALID, "prepared invocation is missing " + ", ".join(missing))
    if invocation["protocol_version"] != 2:
        raise BridgeError(EXIT_INVALID, "Gazette return requires a protocol-2 invocation")
    for name in ("run_id", "invocation_id"):
        try:
            if str(uuid.UUID(invocation[name])) != invocation[name]:
                raise ValueError
        except (TypeError, ValueError):
            raise BridgeError(EXIT_INVALID, f"prepared invocation {name} is not a canonical UUID") from None
    for name in ("workspace", "body", "record", "control_socket"):
        if not isinstance(invocation[name], str) or not invocation[name]:
            raise BridgeError(EXIT_INVALID, f"prepared invocation has no usable {name}")
    if not os.path.isabs(invocation["workspace"]):
        raise BridgeError(EXIT_INVALID, "prepared invocation workspace is not absolute")
    return invocation


def _exchange(path: str, message: dict) -> dict:
    directory, name = os.path.dirname(path), os.path.basename(path)
    try:
        directory_fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    except OSError as exc:
        raise BridgeError(EXIT_CONTROL, f"control socket directory is unreachable: {exc}") from None
    connection = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM | socket.SOCK_CLOEXEC)
    connection.settimeout(30)
    try:
        try:
            connection.connect(f"/proc/self/fd/{directory_fd}/{name}")
        finally:
            os.close(directory_fd)
        connection.sendall(json.dumps(message, sort_keys=True, allow_nan=False).encode("utf-8"))
        connection.shutdown(socket.SHUT_WR)
        chunks, size = [], 0
        while True:
            block = connection.recv(65536)
            if not block:
                break
            size += len(block)
            if size > MAX_MESSAGE:
                raise BridgeError(EXIT_CONTROL, "control response exceeded the message limit")
            chunks.append(block)
    except TimeoutError:
        raise BridgeError(EXIT_CONTROL, "control supervisor did not respond within 30 seconds") from None
    except OSError as exc:
        raise BridgeError(EXIT_CONTROL, f"control exchange failed: {exc}") from None
    finally:
        connection.close()
    try:
        response = json.loads(b"".join(chunks).decode("utf-8"), object_pairs_hook=_unique)
    except (UnicodeDecodeError, ValueError) as exc:
        raise BridgeError(EXIT_CONTROL, f"control response is not strict JSON: {exc}") from None
    if not isinstance(response, dict):
        raise BridgeError(EXIT_CONTROL, "control response is not an object")
    if not response.get("ok"):
        kind = response.get("error")
        code = EXIT_ASSOCIATION if kind in {"association", "inactive"} else (
            EXIT_INVALID if kind in {"invalid", "rejected"} else EXIT_CONTROL)
        raise BridgeError(code, f"supervisor refused {message['op']} ({kind}): {response.get('reason')}")
    return response


def verify(invocation: dict) -> dict:
    response = _exchange(invocation["control_socket"], {
        "schema_version": 1, "op": "verify", "invocation_id": invocation["invocation_id"],
    })
    for key in ("run_id", "invocation_id", "workspace", "body", "record"):
        if response.get(key) != invocation[key]:
            raise BridgeError(EXIT_ASSOCIATION, f"verify response {key} does not match the prepared invocation")
    return response


def _canonical_record(invocation: dict) -> None:
    path = os.path.join(invocation["workspace"], invocation["record"])
    if os.path.realpath(path) != path:
        raise BridgeError(EXIT_CHECKPOINT, "the owning newsroom record path is not canonical")
    try:
        info = os.stat(path, follow_symlinks=False)
    except OSError as exc:
        raise BridgeError(EXIT_CHECKPOINT, f"the owning newsroom record is unavailable: {exc}") from None
    if not stat.S_ISREG(info.st_mode):
        raise BridgeError(EXIT_CHECKPOINT, "the owning newsroom record is not a regular file")


def _result_for(invocation: dict, record: dict, stage: str, outcome: dict) -> dict:
    decision = record.get("editorial_outcome") or {}
    blocked = outcome.get("blocked")
    if isinstance(blocked, dict):
        disposition = "blocked"
    elif stage == "select" and decision.get("kind") in {"hold", "decline"}:
        disposition = "fulfilled"
    elif stage == "edit":
        disposition = "fulfilled"
    else:
        disposition = "continue"
    evidence = [item for item in (record.get("baseline_ref"), record.get("brief_ref"),
                                   record.get("dossier_ref"), record.get("article_ref"))
                if isinstance(item, str)]
    evidence.extend(item for item in outcome.get("evidence", []) if isinstance(item, str) and item not in evidence)
    if isinstance(blocked, dict):
        evidence.extend(item for item in blocked.get("evidence_refs", [])
                        if isinstance(item, str) and item not in evidence)
    path = Path(invocation["workspace"], invocation["record"])
    checkpoint = {"id": f"gazette-{stage}-{invocation['invocation_id']}", "phase": "returned",
                  "record": invocation["record"], "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
    return {"schema_version": 2, "run_id": invocation["run_id"],
            "invocation_id": invocation["invocation_id"], "workspace": invocation["workspace"],
            "body": invocation["body"], "checkpoint": checkpoint, "disposition": disposition,
            "reason": (blocked.get("reason") if isinstance(blocked, dict)
                       else decision.get("reason", f"Gazette recorded the {stage} return")),
            "next_action": ("Gazette will select the next saved editorial stage" if disposition == "continue"
                            else ("Inspect the saved Gazette blocker before selecting dependent work"
                                  if disposition == "blocked"
                                  else "Gazette's editorial-disposition endpoint is recorded")),
            "evidence": evidence, "questions": []}


def submit(invocation_path: str, outcome_path: str) -> dict:
    invocation = read_invocation(invocation_path)
    outcome = _load(outcome_path, f"editorial outcome {outcome_path}")
    verify(invocation)  # Do not write a new root record for a stale stage.
    _canonical_record(invocation)
    newsroom = Path(invocation["workspace"])
    try:
        current = read_record(newsroom)
        stage = stage_for_record(current)
        if stage is None:
            raise EditorialValidationError("the editorial endpoint is already settled")
        proposed = prepare_stage_outcome(newsroom, current, stage, outcome)
        associated = dict(current)
        associated["run"] = {"id": invocation["run_id"], "invocation": invocation["invocation_id"],
                             "body": invocation["body"], "ownership": "returning", "stage": stage}
        associated["returning"] = {"schema_version": 1, "stage": stage, "next_record": proposed}
        replace_record(newsroom, associated, current["revision"])
        final = read_record(newsroom)
    except (EditorialValidationError, RecordConflict, ValueError) as exc:
        raise BridgeError(EXIT_CHECKPOINT, str(exc)) from None
    # The saved root is provisional until Run accepts the receipt, so hash its
    # exact bytes for the checkpoint.  The semantic result must describe the
    # proposed transition that this stage actually produced.
    result = _result_for(invocation, proposed, stage, outcome)
    response = _exchange(invocation["control_socket"], {
        "schema_version": 1, "op": "submit", "invocation_id": invocation["invocation_id"],
        "result": result,
    })
    return {"bridge": "gazette", "run_id": invocation["run_id"],
            "invocation_id": invocation["invocation_id"], "stage": stage,
            "disposition": response.get("disposition"), "result_path": response.get("result_path")}


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="gazette-return")
    commands = parser.add_subparsers(dest="command", required=True)
    verify_command = commands.add_parser("verify")
    verify_command.add_argument("--invocation", required=True)
    reader_command = commands.add_parser("reader-assessment")
    reader_command.add_argument("--invocation", required=True)
    reader_command.add_argument("--assessment", required=True)
    submit_command = commands.add_parser("submit")
    submit_command.add_argument("--invocation", required=True)
    submit_command.add_argument("--outcome", required=True)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        if args.command == "reader-assessment":
            invocation = read_invocation(args.invocation)
            verify(invocation)
            _canonical_record(invocation)
            newsroom = Path(invocation["workspace"])
            try:
                reference = save_reader_assessment(newsroom, read_record(newsroom),
                                                   _load(args.assessment, "reader assessment"))
            except (EditorialValidationError, RecordConflict) as exc:
                raise BridgeError(EXIT_CHECKPOINT, str(exc)) from None
            print(json.dumps({"reader_assessment_ref": reference}, sort_keys=True))
        elif args.command == "verify":
            invocation = read_invocation(args.invocation)
            response = verify(invocation)
            print(json.dumps({"bridge": "gazette", "verified": response.get("invocation_id")}, sort_keys=True))
        else:
            print(json.dumps(submit(args.invocation, args.outcome), sort_keys=True))
        return EXIT_OK
    except BridgeError as exc:
        print(f"gazette-return: {exc}", file=sys.stderr)
        return exc.code


if __name__ == "__main__":
    raise SystemExit(main())
