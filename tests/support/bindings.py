"""Fixture role bindings.  Tests never read the packaged bindings unless they say so."""

from __future__ import annotations

from pathlib import Path
from unittest.mock import patch

# role: (harness, model, effort)
BINDINGS = {
    "reporter": ("codex", "fixture-astra", "high"),
    "editor": ("codex", "fixture-astra", "high"),
    "writer": ("codex", "fixture-astra", "high"),
    "standards": ("codex", "fixture-sol", "high"),
    "readers-editor": ("codex", "fixture-astra", "high"),
}


def bindings_text(bindings: dict = BINDINGS) -> str:
    lines = []
    for role, (harness, model, effort) in bindings.items():
        lines += [f"[{role}]", f'harness = "{harness}"', f'model = "{model}"',
                  f'effort = "{effort}"', ""]
    return "\n".join(lines)


def write_bindings(path: Path, bindings: dict = BINDINGS) -> Path:
    path.write_text(bindings_text(bindings), encoding="utf-8")
    return path


def use_bindings(path: Path):
    return patch("gazette.routing.BINDINGS", Path(path))
