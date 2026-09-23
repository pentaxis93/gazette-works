"""Gazette's command-line interface."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

from .config import ConfigError, load_config, verify_operational_config
from .craft import CraftError
from .cycle import CycleError, abandon_cycle, run_editorial_cycle
from .observe import ObservationError
from .records import LockBusy, RecordConflict, read_record, validate_cycle_id
from .render import RenderError, render_to_directory
from .publish import PublicationError


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="gazette")
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("cycle", "inspect", "abandon"):
        command = commands.add_parser(name); command.add_argument("--config", required=True)
        command.add_argument("--cycle")
        if name == "abandon": command.add_argument("--reason", required=True)
    render = commands.add_parser("render")
    render.add_argument("--newsroom", type=Path, required=True)
    render.add_argument("--article", type=Path, required=True)
    render.add_argument("--story", required=True)
    render.add_argument("--output", type=Path, required=True)
    render.add_argument("--base-url", required=True)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = _parser().parse_args(argv)
    try:
        if args.command == "render":
            result = render_to_directory(args.newsroom, args.article, args.story,
                                         args.output, args.base_url)
            print(json.dumps(result["files"], sort_keys=True)); return 0
        config = load_config(args.config)
        if args.command == "inspect":
            record = read_record(config.newsroom)
            if args.cycle:
                validate_cycle_id(args.cycle)
                path = config.newsroom / "cycles" / f"{args.cycle}.json"
                if not path.exists(): raise ValueError(f"no saved state for cycle {args.cycle}")
                print(path.read_text(), end=""); return 0
            print(json.dumps(record, sort_keys=True)); return 0
        if not args.cycle: raise ValueError(f"{args.command} requires --cycle ID")
        validate_cycle_id(args.cycle); verify_operational_config(config)
        if args.command == "abandon": return abandon_cycle(config, args.cycle, args.reason)
        return run_editorial_cycle(config, args.cycle)
    except (ConfigError, CraftError, ObservationError, LockBusy, RecordConflict, CycleError,
            PublicationError, RenderError, ValueError) as exc:
        print(f"gazette: {exc}", file=sys.stderr); return 2


if __name__ == "__main__":
    raise SystemExit(main())
