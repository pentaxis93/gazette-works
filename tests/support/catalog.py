"""Fixture agent catalogs.  Tests never read an installed catalog."""

from __future__ import annotations

from pathlib import Path

# type: (harness, model, fixed effort or None)
TIERS = {
    "mechanical": ("codex", "fixture-luna", None),
    "focused": ("codex", "fixture-terra", None),
    "general": ("codex", "fixture-sol", None),
    "advanced": ("codex", "fixture-astra", None),
    "long_running": ("claude", "claude-fixture[1m]", "high"),
}
STAGES = {"find": "advanced", "commission": "general", "investigate": "general", "write": "advanced",
          "challenge": "general", "edit": "general"}


def catalog_text(tiers: dict = TIERS, *, version: int = 1) -> str:
    lines = [f"format_version = {version}", ""]
    for name, (harness, model, effort) in tiers.items():
        lines += [f"[tiers.{name}]", f'description = "Fixture capability {name}."',
                  f'harness = "{harness}"', f'model = "{model}"']
        if effort is not None:
            lines.append(f'effort = "{effort}"')
        lines.append("")
    return "\n".join(lines)


def write_catalog(path: Path, tiers: dict = TIERS) -> Path:
    path.write_text(catalog_text(tiers), encoding="utf-8")
    return path


def agents_config(catalog: Path, *, effort: str = "high", stages: dict = STAGES):
    from gazette.config import AgentsConfig

    return AgentsConfig(catalog=Path(catalog), effort=effort, stages=dict(stages))
