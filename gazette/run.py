"""Small Gazette adapter for the pinned WeForge Run command.

Run remains the owner of processes, stage bases and receipts.  This module only
selects Gazette's next saved assignment and requires the accepted post-exit
receipt before the coordinator treats the returned newsroom record as usable.
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from typing import Any

from .cycle import prepare_stage
from .records import read_record, replace_record


class RunError(RuntimeError):
    pass


@dataclass(frozen=True)
class RunReceipt:
    run_id: str
    body: str
    invocation_id: str
    disposition: str
    receipt: dict
    result_path: str
    invocation_path: str


_ROUTE_REASONS = {
    "select": "Editorial selection retains open judgment about reader value and a bounded question; high effort reconciles baseline coverage, continuing attention and alternative explanations.",
    "report": "Reporting retains open judgment about what the retained evidence supports; high effort reconciles findings, limits and an exact article without inventing significance.",
    "challenge": "Internal challenge retains open judgment about consequential claims and framing; high effort independently compares the exact article, dossier and evidence.",
    "edit": "Disposition retains open editorial judgment about support, material findings and reader value; high effort reconciles the exact challenged article with every recorded disposition.",
}


def _environment(config, supplied: dict[str, str] | None = None) -> dict[str, str]:
    environment = os.environ.copy()
    if supplied:
        environment.update(supplied)
    # The configured path is authoritative; no ambient routing configuration participates.
    environment["WEFORGE_ROUTING_CONFIG"] = str(config.routing_config)
    return environment


def _parse_json(output: str, command: str) -> dict:
    try:
        result = json.loads(output)
    except json.JSONDecodeError as exc:
        raise RunError(f"configured Run {command} did not emit JSON: {exc}; output: {output[-500:]}") from None
    if not isinstance(result, dict):
        raise RunError(f"configured Run {command} emitted a non-object response")
    return result


def _command(config, arguments: list[str], *, env: dict[str, str] | None = None) -> dict:
    executable = Path(config.run_distribution)
    if not executable.is_absolute() or not executable.is_file() or not os.access(executable, os.X_OK):
        raise RunError("configured pinned Run distribution is not an executable absolute file")
    completed = subprocess.run([str(executable), *arguments], text=True, capture_output=True,
                               cwd=config.newsroom, env=_environment(config, env))
    document = _parse_json(completed.stdout, arguments[0])
    if completed.returncode != 0:
        reason = document.get("reason", completed.stderr.strip() or "no reported reason")
        raise RunError(f"configured Run {arguments[0]} exited {completed.returncode}: {reason}")
    return document


def menu(config, *, env: dict[str, str] | None = None) -> dict:
    document = _command(config, ["menu", "--json"], env=env)
    if document.get("schema_version") != 3 or not isinstance(document.get("config_sha256"), str):
        raise RunError("configured Run menu is not a schema-3 routing menu")
    return document


def discover(config, newsroom: Path, *, env: dict[str, str] | None = None) -> dict:
    return _command(config, ["discover", "--workspace", str(Path(newsroom)), "--record", "record.json", "--json"],
                    env=env)


def inspect(config, newsroom: Path, body: str, run_id: str | None, *, env: dict[str, str] | None = None) -> dict:
    arguments = ["inspect", "--workspace", str(Path(newsroom)), "--body", body]
    if run_id:
        arguments += ["--run", run_id]
    arguments.append("--json")
    return _command(config, arguments, env=env)


def _route(config, stage: str, *, env: dict[str, str] | None) -> dict:
    selected = menu(config, env=env)
    return {"schema_version": 2, "tier": "open", "effort": "high",
            "reason": _ROUTE_REASONS[stage], "config_sha256": selected["config_sha256"]}


def _authority() -> dict:
    return {
        "request": "Run Gazette's finite editorial commission from saved newsroom artifacts.",
        "endpoint": "Gazette records an approved exact article, hold, or decline; publication is outside this Run endpoint.",
        "constraints": ["One owning newsroom record", "At most four editorial stages", "No publication by a stage"],
        "decisions": [], "references": [],
    }


def _write_request(newsroom: Path, document: dict) -> Path:
    fd, path = tempfile.mkstemp(prefix=".gazette-run-", suffix=".json", dir=newsroom)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        json.dump(document, handle, sort_keys=True)
        handle.write("\n")
        handle.flush()
        os.fsync(handle.fileno())
    return Path(path)


def _receipt_from_inspection(report: dict) -> RunReceipt:
    receipt = report.get("receipt")
    if not isinstance(receipt, dict) or receipt.get("outcome") != "returned":
        raise RunError("Run did not retain an accepted post-exit returned receipt; Gazette will not use stage output")
    run_id, body, invocation_id = report.get("run_id"), report.get("body"), receipt.get("invocation_id")
    operational = report.get("operational_dir")
    if not all(isinstance(value, str) and value for value in (run_id, body, invocation_id, operational)):
        raise RunError("Run receipt lacks an inspectable run, body, invocation, or operational directory")
    disposition = receipt.get("disposition")
    if disposition not in {"continue", "await-decision", "blocked", "fulfilled"}:
        raise RunError("Run receipt has no valid editorial disposition")
    invocation_dir = Path(operational) / run_id / "invocations" / invocation_id
    result_path = invocation_dir / "result.json"
    invocation_path = invocation_dir / "invocation.json"
    if not result_path.is_file() or not invocation_path.is_file():
        raise RunError("Run receipt's invocation artifacts are not retained")
    return RunReceipt(run_id=run_id, body=body, invocation_id=invocation_id,
                      disposition=disposition, receipt=receipt, result_path=str(result_path),
                      invocation_path=str(invocation_path))


def _returning_association(record: dict) -> tuple[dict, dict]:
    association = record.get("run")
    returning = record.get("returning")
    if not isinstance(association, dict) or association.get("ownership") != "returning":
        raise RunError("the newsroom has no provisional Run return to reconcile")
    if not isinstance(returning, dict) or returning.get("schema_version") != 1:
        raise RunError("the provisional Run return has no inspectable saved transition")
    for field in ("id", "body", "invocation", "stage"):
        if not isinstance(association.get(field), str) or not association[field]:
            raise RunError(f"the provisional Run return has no usable {field} association")
    if returning.get("stage") != association["stage"] or not isinstance(returning.get("next_record"), dict):
        raise RunError("the provisional Run return does not preserve its exact saved transition")
    return association, returning


def _receipt_matches_returning(newsroom: Path, record: dict, receipt: RunReceipt) -> tuple[dict, dict]:
    association, returning = _returning_association(record)
    if (receipt.run_id, receipt.body, receipt.invocation_id) != (
            association["id"], association["body"], association["invocation"]):
        raise RunError("Run receipt does not match the provisional return association")
    raw = receipt.receipt
    if raw.get("outcome") != "returned" or raw.get("disposition") != receipt.disposition:
        raise RunError("Run receipt is not an accepted returned result for the provisional return")
    checkpoint = raw.get("checkpoint")
    if not isinstance(checkpoint, dict):
        raise RunError("Run receipt has no checkpoint for the provisional return")
    if checkpoint.get("record") != "record.json":
        raise RunError("Run receipt checkpoint does not name Gazette's owning record")
    digest = hashlib.sha256((Path(newsroom) / "record.json").read_bytes()).hexdigest()
    if checkpoint.get("sha256") != digest:
        raise RunError("Run receipt checkpoint digest does not match the current provisional return")
    result = raw.get("result")
    if not isinstance(result, dict) or result.get("checkpoint") != checkpoint:
        raise RunError("Run receipt result does not match its provisional checkpoint")
    return association, returning


def record_return_failure(newsroom: Path, record: dict, receipt: dict, reason: str) -> dict:
    """Turn a settled failed Run receipt into a Gazette-visible unaccepted blocker."""
    newsroom = Path(newsroom)
    current = read_record(newsroom)
    if current.get("revision") != record.get("revision"):
        record = current
    association, returning = _returning_association(record)
    if receipt.get("invocation_id") != association["invocation"] or receipt.get("outcome") != "failed":
        raise RunError("failed Run receipt does not match the provisional return association")
    proposed = returning["next_record"]
    unaccepted = {key: proposed.get(key) for key in (
        "baseline_ref", "brief_ref", "dossier_ref", "article_ref", "return_ref", "editorial_outcome",
    )}
    unaccepted["stage"] = association["stage"]
    blocked = dict(record)
    blocked.update({
        "stage": "blocked",
        "blocker": {"kind": "return_failure", "reason": reason, "run_id": association["id"],
                    "invocation_id": association["invocation"], "receipt": receipt.get("seq"),
                    "unaccepted": unaccepted},
        "run": {"id": association["id"], "body": association["body"],
                "invocation": association["invocation"], "ownership": "unresolved",
                "stage": association["stage"], "latest_receipt": receipt.get("seq")},
    })
    blocked.pop("returning", None)
    replace_record(newsroom, blocked, record["revision"])
    return read_record(newsroom)


def reconcile_return(config, newsroom: Path, record: dict, *,
                     env: dict[str, str] | None = None) -> bool:
    """Reinspect a provisional bridge return before Gazette admits any dependent work."""
    newsroom = Path(newsroom)
    association, _ = _returning_association(record)
    report = inspect(config, newsroom, association["body"], association["id"], env=env)
    receipt = report.get("receipt")
    if not isinstance(receipt, dict):
        return False
    if receipt.get("invocation_id") != association["invocation"]:
        raise RunError("latest Run receipt does not match the provisional return association")
    if receipt.get("outcome") == "failed":
        record_return_failure(newsroom, record, receipt,
                              receipt.get("reason") if isinstance(receipt.get("reason"), str)
                              else "Run rejected or lost the Gazette return")
        return True
    if receipt.get("outcome") != "returned":
        raise RunError("Run receipt has an unknown outcome for the provisional return")
    record_receipt(newsroom, record, _receipt_from_inspection(report))
    return True


def execute_stage(config, newsroom: Path, record: dict, stage: str, *,
                  env: dict[str, str] | None = None) -> RunReceipt:
    """Select and execute exactly one stage through the configured pinned Run command."""
    newsroom = Path(newsroom)
    discovered = discover(config, newsroom, env=env)
    basis = discovered.get("stage_basis")
    if not isinstance(basis, dict):
        raise RunError("Run discovery did not provide the current stage basis")
    template = prepare_stage(newsroom, record, stage, route=_route(config, stage, env=env), basis=basis)
    wire_stage = {name: template[name] for name in ("entry", "assignment", "context", "route", "basis")}
    current_run = discovered.get("run_id")
    request_path = None
    try:
        if current_run is None:
            request = {"schema_version": 2, "workspace": str(newsroom), "record": "record.json",
                       "unit": "gazette-1", "authority": _authority(), "stage": wire_stage}
            request_path = _write_request(newsroom, request)
            response = _command(config, ["start", "--request", str(request_path)], env=env)
            run_id = response.get("run_id")
            refreshed = discover(config, newsroom, env=env)
            body = refreshed.get("body")
            run_id = run_id or refreshed.get("run_id")
        else:
            body, run_id = discovered.get("body"), current_run
            stage_path = _write_request(newsroom, wire_stage)
            request_path = stage_path
            _command(config, ["resume", "--workspace", str(newsroom), "--body", str(body),
                              "--run", str(run_id), "--stage", str(stage_path)], env=env)
        if not isinstance(body, str) or not isinstance(run_id, str):
            raise RunError("Run did not identify the owning body and run after stage execution")
        report = inspect(config, newsroom, body, run_id, env=env)
        return _receipt_from_inspection(report)
    finally:
        if request_path is not None:
            try:
                request_path.unlink()
            except FileNotFoundError:
                pass


def record_receipt(newsroom: Path, record: dict, receipt: RunReceipt) -> dict:
    """Record only the accepted receipt association after Run's post-exit check."""
    newsroom = Path(newsroom)
    current = read_record(newsroom)
    if current.get("revision") != record.get("revision"):
        # The bridge is expected to be the only writer during a stage.  A changed record is
        # nevertheless re-read here because its own return is the authoritative next state.
        record = current
    association, returning = _receipt_matches_returning(newsroom, record, receipt)
    updated = dict(returning["next_record"])
    updated.pop("returning", None)
    updated["run"] = {"id": receipt.run_id, "body": receipt.body, "invocation": receipt.invocation_id,
                      "ownership": "settled", "latest_receipt": receipt.receipt.get("seq"),
                      "disposition": receipt.disposition}
    replace_record(newsroom, updated, record["revision"])
    return read_record(newsroom)
