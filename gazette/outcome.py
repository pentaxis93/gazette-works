"""Socket-free checks a stage agent runs against its saved Gazette assignment.

``check`` is a pure preflight of a stage outcome: it writes nothing.  For
investigation and writing it performs the complete editorial validation in
memory, so an agent can correct a return before exiting.  The coordinator
applies the same check before its single artifact-producing apply, which
remains the only acceptance.  ``reader-assessment`` saves only the
immutable reader assessment of the challenge stage, never the root record.
``render`` writes the writer's candidate article page into its own invocation
directory; nothing else in the newsroom, and no record, changes.

Exit codes: 0 valid, 2 not strict JSON, 3 validation failure, 4 stale stage
(the newsroom record no longer selects this assignment).
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import sys
from typing import Any

from .cycle import STAGES, assignment_ref
from .editorial import (EditorialValidationError, _regular_ref, expected_inputs, preflight_stage_outcome,
                        render_candidate, save_reader_assessment)
from .render import digests
from .records import RecordConflict, read_record


EXIT_OK, EXIT_INVALID_JSON, EXIT_INVALID, EXIT_STALE = 0, 2, 3, 4


class OutcomeError(RuntimeError):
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


def _reject_constant(value: str):
    raise ValueError(f"non-standard JSON constant {value}")


def load_strict(path: str | Path, what: str) -> dict:
    """Load one strict UTF-8 JSON object: no duplicate keys, NaN or Infinity."""
    try:
        result = json.loads(Path(path).read_bytes().decode("utf-8"), object_pairs_hook=_unique,
                            parse_constant=_reject_constant)
    except (OSError, UnicodeDecodeError, ValueError) as exc:
        raise OutcomeError(EXIT_INVALID_JSON, f"{what} is not strict UTF-8 JSON: {exc}") from None
    if not isinstance(result, dict):
        raise OutcomeError(EXIT_INVALID_JSON, f"{what} must be a JSON object")
    return result


def load_assignment(path: str | Path) -> tuple[Path, dict, dict]:
    """Return ``(newsroom, assignment, record)`` for a saved assignment that is still current."""
    resolved = Path(path).resolve()
    newsroom = resolved.parent.parent
    assignment = load_strict(resolved, "assignment")
    stage, revision = assignment.get("stage"), assignment.get("record_revision")
    if stage not in STAGES.values() or not isinstance(revision, int):
        raise OutcomeError(EXIT_INVALID, "assignment has no Gazette stage and record revision")
    if resolved != newsroom / assignment_ref(revision, stage):
        raise OutcomeError(EXIT_INVALID, "assignment is not at its saved newsroom path")
    try:
        record = read_record(newsroom)
    except RecordConflict as exc:
        raise OutcomeError(EXIT_INVALID, str(exc)) from None
    if record.get("revision") != revision or STAGES.get(record.get("stage")) != stage:
        raise OutcomeError(EXIT_STALE, f"the newsroom record no longer selects this {stage} assignment")
    try:
        current = expected_inputs(newsroom, record, stage)
    except EditorialValidationError as exc:
        raise OutcomeError(EXIT_INVALID, str(exc)) from None
    if assignment.get("expected_inputs") != current:
        raise OutcomeError(EXIT_STALE, "the saved assignment's expected inputs no longer match the newsroom")
    return newsroom, assignment, record


def _collection(outcome: dict, key: str, where: str) -> list:
    """Return an optional outcome collection, rejecting malformed supplied shapes."""
    value = outcome.get(key)
    if value is None and key not in outcome:
        return []
    if not isinstance(value, list):
        raise OutcomeError(EXIT_INVALID, f"{where} must be a list")
    return value


def _existing_refs(stage: str, outcome: dict) -> list[tuple[str, Any]]:
    """References that must already exist when a stage returns (not ones its apply will write)."""
    refs = [(f"evidence[{i}]", value)
            for i, value in enumerate(_collection(outcome, "evidence", "outcome.evidence"))]
    blocked = outcome.get("blocked")
    if isinstance(blocked, dict):
        refs += [(f"blocked.evidence_refs[{i}]", v)
                 for i, v in enumerate(_collection(blocked, "evidence_refs", "outcome.blocked.evidence_refs"))]
    if "reader_assessment_ref" in outcome:
        refs.append(("reader_assessment_ref", outcome["reader_assessment_ref"]))
    decision = outcome.get("decision")
    if isinstance(decision, dict) and "article_ref" in decision:
        refs.append(("decision.article_ref", decision["article_ref"]))
    if stage == "find":
        for collection in ("developments", "candidates"):
            for i, item in enumerate(_collection(outcome, collection, f"outcome.{collection}")):
                if isinstance(item, dict):
                    refs += [(f"{collection}[{i}].evidence_refs[{j}]", value)
                             for j, value in enumerate(_collection(
                                 item, "evidence_refs", f"outcome.{collection}[{i}].evidence_refs"))]
    if stage == "commission" and isinstance(outcome.get("commission"), dict):
        commission = outcome["commission"]
        for collection in ("source_boundary", "initial_evidence"):
            refs += [(f"commission.{collection}[{i}]", value)
                     for i, value in enumerate(_collection(
                         commission, collection, f"outcome.commission.{collection}"))]
    if stage == "challenge":
        for i, finding in enumerate(_collection(outcome, "findings", "outcome.findings")):
            if isinstance(finding, dict):
                refs += [(f"findings[{i}].{key}", finding.get(key)) for key in ("article_ref", "dossier_ref")]
                refs += [(f"findings[{i}].evidence_refs[{j}]", v)
                         for j, v in enumerate(_collection(
                             finding, "evidence_refs", f"outcome.findings[{i}].evidence_refs"))]
    if stage == "edit":
        for i, item in enumerate(_collection(outcome, "dispositions", "outcome.dispositions")):
            if isinstance(item, dict):
                refs += [(f"dispositions[{i}].evidence_refs[{j}]", v)
                         for j, v in enumerate(_collection(
                             item, "evidence_refs", f"outcome.dispositions[{i}].evidence_refs"))]
    return refs


def check_outcome(assignment_path: str | Path, outcome: dict) -> dict:
    """Preflight a loaded outcome against its saved assignment; returns the assignment."""
    newsroom, assignment, record = load_assignment(assignment_path)
    stage = assignment["stage"]
    if outcome.get("schema_version") != 1:
        raise OutcomeError(EXIT_INVALID, "outcome.schema_version must be 1")
    if outcome.get("expected_inputs") != assignment["expected_inputs"]:
        raise OutcomeError(EXIT_INVALID, "outcome.expected_inputs does not echo the saved assignment")
    if stage in {"find", "commission", "investigate", "write"}:
        try:
            preflight_stage_outcome(newsroom, record, stage, outcome)
        except EditorialValidationError as exc:
            raise OutcomeError(EXIT_INVALID, str(exc)) from None
        if stage == "write" and outcome.get("kind") in {"article", "narrowed_article"}:
            if outcome["reader_pass"]["render"]["base_url"] != _render_base_url(assignment):
                raise OutcomeError(EXIT_INVALID, "reader_pass.render must use the assignment's render base URL")
        return assignment
    for where, value in _existing_refs(stage, outcome):
        try:
            _regular_ref(newsroom, value, where)
        except EditorialValidationError as exc:
            raise OutcomeError(EXIT_INVALID, str(exc)) from None
    return assignment


def _render_base_url(assignment: dict) -> str:
    render = assignment.get("render")
    if not isinstance(render, dict) or not isinstance(render.get("base_url"), str):
        raise OutcomeError(EXIT_INVALID, "the write assignment names no render base URL")
    return render["base_url"]


def render_outcome(assignment_path: str | Path, outcome: dict, output: str | Path) -> dict:
    """Render a candidate writing return's article into its invocation's render directory.

    That directory is replaced on every render, so the files present are always
    the latest page.  No other output is accepted, and no path component inside
    the newsroom may be a symlink, so the replacement cannot reach other files.
    """
    newsroom, assignment, record = load_assignment(assignment_path)
    if assignment["stage"] != "write":
        raise OutcomeError(EXIT_STALE, "only the write assignment renders a candidate article")
    base_url = _render_base_url(assignment)
    invocation = record.get("invocation")
    if not isinstance(invocation, dict) or invocation.get("revision") != record["revision"]:
        raise OutcomeError(EXIT_STALE, "the newsroom record has no pending write invocation")
    target = newsroom / invocation["dir"] / "render"
    if Path(output).resolve() != target.resolve():
        raise OutcomeError(EXIT_INVALID, f"the render output must be the write invocation's {target.relative_to(newsroom)}")
    current = newsroom
    for part in target.relative_to(newsroom).parts:
        current /= part
        if current.is_symlink():
            raise OutcomeError(EXIT_INVALID, f"the render output path {current.relative_to(newsroom)} is a symlink")
    if target.exists() and not target.is_dir():
        raise OutcomeError(EXIT_INVALID, "the render output is not a directory")
    try:
        files = render_candidate(newsroom, record, outcome, base_url)
    except EditorialValidationError as exc:
        raise OutcomeError(EXIT_INVALID, str(exc)) from None
    if target.exists():
        shutil.rmtree(target)
    for name, data in files.items():
        path = target / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return {"output": os.path.relpath(target, newsroom), "render": {"base_url": base_url, "files": digests(files)}}


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="gazette-outcome")
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check")
    check.add_argument("--assignment", required=True)
    check.add_argument("--outcome", required=True)
    reader = commands.add_parser("reader-assessment")
    reader.add_argument("--assignment", required=True)
    reader.add_argument("--assessment", required=True)
    render = commands.add_parser("render")
    render.add_argument("--assignment", required=True)
    render.add_argument("--outcome", required=True)
    render.add_argument("--output", required=True)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        if args.command == "check":
            assignment = check_outcome(args.assignment, load_strict(args.outcome, "outcome"))
            print(json.dumps({"checked": assignment["stage"], "outcome": args.outcome}, sort_keys=True))
        elif args.command == "render":
            print(json.dumps(render_outcome(args.assignment, load_strict(args.outcome, "outcome"), args.output),
                             sort_keys=True))
        else:
            assessment = load_strict(args.assessment, "reader assessment")
            newsroom, assignment, record = load_assignment(args.assignment)
            if assignment["stage"] != "challenge":
                raise OutcomeError(EXIT_STALE, "reader assessment belongs to the challenge assignment")
            try:
                reference = save_reader_assessment(newsroom, record, assessment)
            except (EditorialValidationError, RecordConflict) as exc:
                raise OutcomeError(EXIT_INVALID, str(exc)) from None
            print(json.dumps({"reader_assessment_ref": reference}, sort_keys=True))
        return EXIT_OK
    except OutcomeError as exc:
        print(f"gazette-outcome: {exc}", file=sys.stderr)
        return exc.code


if __name__ == "__main__":
    raise SystemExit(main())
