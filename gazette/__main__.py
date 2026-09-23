"""Task 1 command surface: observation and read-only inspection."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

from .config import ConfigError, load_config, verify_operational_config
from .observe import ObservationError
from .records import LockBusy, RecordConflict, read_record, validate_cycle_id
from .cycle import CycleError, load_launch_snapshot, run_editorial_cycle
from .continuation import ContinuationError, continue_newsroom
from .lifecycle import LifecycleError, abandon_commission
from .publish import PublicationError, prepare_preview


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="gazette")
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("cycle", "inspect", "preview", "abandon"):
        command = commands.add_parser(name)
        command.add_argument("--config", required=True)
        command.add_argument("--cycle")
        if name == "cycle":
            command.add_argument("--continue-from", dest="continue_from")
        if name == "abandon":
            command.add_argument("--reason", required=True)
    return parser


def _inspect(config, cycle: str | None) -> int:
    record = read_record(config.newsroom)
    selected = record
    if cycle:
        validate_cycle_id(cycle)
        if cycle != record.get("active_cycle"):
            historical = (record.get("cycles") or {}).get(cycle)
            if not isinstance(historical, dict):
                raise ValueError(f"no saved state for cycle {cycle}")
            selected = historical | {"active_cycle": cycle}
    summary = {key: selected.get(key) for key in ("active_cycle", "active_story", "stage", "editorial_contract",
                                                  "baseline_ref", "brief_ref", "commission_ref", "dossier_ref",
                                                  "beat_refs", "coverage_index_ref", "selection_ref", "change_context_ref",
                                                  "investigation_request_ref", "article_ref", "preview_ref",
                                                  "editorial_outcome", "delivery_ref", "publication", "blocker",
                                                  "run", "invocation")}
    if selected.get("baseline_ref"):
        manifest = json.loads((config.newsroom / selected["baseline_ref"]).read_text(encoding="utf-8"))
        summary["coverage"] = {"repositories": len(manifest["repositories"]), "gaps": len(manifest["coverage_gaps"])}
    summary["settlement"] = "settled" if selected.get("stage") == "settled" else "unfinished"
    print(json.dumps(summary, sort_keys=True))
    return 0


def _cycle(config, cycle: str | None, continue_from: str | None = None) -> int:
    if not cycle:
        raise ValueError("cycle requires --cycle ID")
    validate_cycle_id(cycle)
    verify_operational_config(config)
    snapshot = None
    if continue_from:
        if config.agents is not None and not Path(config.newsroom).exists():
            # A fresh import has nothing to recover: refuse a configuration that
            # cannot launch before importing, and launch from this same snapshot.
            # An existing destination recovers first, before any catalog read.
            snapshot = load_launch_snapshot(config)
        continue_newsroom(config, Path(continue_from), cycle)
    status = run_editorial_cycle(config, cycle, snapshot=snapshot)
    record = read_record(config.newsroom)
    print(json.dumps({"cycle": cycle, "stage": record.get("stage"),
                      "editorial_outcome": record.get("editorial_outcome")}, sort_keys=True))
    return status


def _abandon(config, cycle: str | None, reason: str) -> int:
    """Discard the active commission deliberately and remove its working material."""
    if not cycle:
        raise ValueError("abandon requires --cycle ID")
    record = abandon_commission(config, cycle, reason)
    print(json.dumps({"cycle": cycle, "stage": record.get("stage"),
                      "editorial_outcome": record.get("editorial_outcome")}, sort_keys=True))
    return 0


def _preview(config) -> int:
    result = prepare_preview(config)
    print(json.dumps(result, sort_keys=True))
    return 0


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        config = load_config(args.config)
        if args.command == "inspect":
            return _inspect(config, args.cycle)
        if args.command == "preview":
            return _preview(config)
        if args.command == "abandon":
            return _abandon(config, args.cycle, args.reason)
        return _cycle(config, args.cycle, args.continue_from)
    except (ConfigError, ObservationError, LockBusy, RecordConflict, CycleError, ContinuationError,
            LifecycleError, PublicationError, ValueError) as exc:
        print(f"gazette: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
