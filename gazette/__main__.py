"""Task 1 command surface: observation and read-only inspection."""

from __future__ import annotations

import argparse
import json
import sys

from .config import ConfigError, load_config, verify_operational_config
from .observe import ObservationError
from .records import LockBusy, RecordConflict, read_record
from .cycle import CycleError, run_editorial_cycle
from .publish import PublicationError
from .run import RunError


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="gazette")
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("cycle", "inspect"):
        command = commands.add_parser(name)
        command.add_argument("--config", required=True)
        command.add_argument("--cycle")
    return parser


def _inspect(config, cycle: str | None) -> int:
    record = read_record(config.newsroom)
    if cycle and cycle != record.get("active_cycle"):
        raise ValueError(f"no saved state for cycle {cycle}")
    summary = {key: record.get(key) for key in ("active_cycle", "active_story", "stage", "baseline_ref",
                                                  "brief_ref", "dossier_ref", "article_ref", "editorial_outcome",
                                                  "delivery_ref", "publication", "blocker", "run")}
    if record.get("baseline_ref"):
        manifest = json.loads((config.newsroom / record["baseline_ref"]).read_text(encoding="utf-8"))
        summary["coverage"] = {"repositories": len(manifest["repositories"]), "gaps": len(manifest["coverage_gaps"])}
    summary["settlement"] = "settled" if record.get("stage") == "settled" else "unfinished"
    print(json.dumps(summary, sort_keys=True))
    return 0


def _cycle(config, cycle: str | None) -> int:
    if not cycle:
        raise ValueError("cycle requires --cycle ID")
    verify_operational_config(config)
    status = run_editorial_cycle(config, cycle)
    record = read_record(config.newsroom)
    print(json.dumps({"cycle": cycle, "stage": record.get("stage"),
                      "editorial_outcome": record.get("editorial_outcome")}, sort_keys=True))
    return status


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        config = load_config(args.config)
        if args.command == "inspect":
            return _inspect(config, args.cycle)
        return _cycle(config, args.cycle)
    except (ConfigError, ObservationError, LockBusy, RecordConflict, CycleError, PublicationError, RunError, ValueError) as exc:
        print(f"gazette: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
