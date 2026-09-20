"""Task 1 command surface: observation and read-only inspection."""

from __future__ import annotations

import argparse
import json
import sys

from .config import ConfigError, load_config, verify_operational_config
from .observe import ObservationError, capture_baseline, verify_seed
from .records import LockBusy, RecordConflict, admission_reason, create_newsroom, read_record, replace_record, newsroom_lock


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
    summary = {key: record.get(key) for key in ("active_cycle", "active_story", "stage", "baseline_ref", "editorial_outcome", "delivery_ref", "blocker")}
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
    if not config.newsroom.exists():
        verify_seed(config)
        create_newsroom(config.newsroom)
    with newsroom_lock(config.newsroom):
        record = read_record(config.newsroom)
        reason = admission_reason(record, cycle)
        if reason == "reuse":
            print(f"reused baseline {record['baseline_ref']} for cycle {cycle}")
            print("editorial stages are not yet implemented")
            return 4
        if reason:
            raise ValueError(f"cannot admit cycle {cycle}: {reason}")
        relative, manifest = capture_baseline(config, config.newsroom)
        updated = dict(record)
        stage = "observed" if manifest.get("usable", True) else "blocked"
        updated.update({"active_cycle": cycle, "active_story": None, "stage": stage, "baseline_ref": relative})
        cycles = dict(record.get("cycles", {}))
        cycles[cycle] = {"baseline_ref": relative, "stage": stage}
        updated["cycles"] = cycles
        if not manifest.get("usable", True):
            updated["blocker"] = manifest["blocker"]
        else:
            updated.pop("blocker", None)
        replace_record(config.newsroom, updated, record["revision"])
    if not manifest.get("usable", True):
        print(f"observation blocked; partial baseline {relative} recorded", file=sys.stderr)
        return 2
    print(f"captured baseline {relative} for cycle {cycle}; {len(manifest['coverage_gaps'])} coverage gaps")
    print("editorial stages are not yet implemented")
    return 4


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        config = load_config(args.config)
        if args.command == "inspect":
            return _inspect(config, args.cycle)
        return _cycle(config, args.cycle)
    except (ConfigError, ObservationError, LockBusy, RecordConflict, ValueError) as exc:
        print(f"gazette: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
