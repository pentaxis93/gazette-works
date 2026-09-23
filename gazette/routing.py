"""Resolve Gazette's five newsroom roles through the shared agent catalog."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import re
import shutil
import tomllib
from typing import Mapping


class RoutingError(ValueError):
    pass


AGENT_HARNESSES = ("codex", "claude")
AGENT_EFFORTS = ("low", "medium", "high", "xhigh")
AGENT_ROLES = ("reporter", "editor", "writer", "standards", "readers-editor")
CATALOG_FORMAT = 1
_TYPE_NAME = re.compile(r"[a-z][a-z0-9_]*\Z")


@dataclass(frozen=True)
class Tier:
    name: str
    description: str
    harness: str
    model: str
    effort: str | None


@dataclass(frozen=True)
class Resolution:
    role: str
    semantic_type: str
    harness: str
    model: str
    effort: str
    effort_source: str


@dataclass(frozen=True)
class Snapshot:
    configured_path: str
    resolutions: Mapping[str, Resolution]

    def for_role(self, role: str) -> Resolution:
        return self.resolutions[role]


def valid_model(value: object) -> bool:
    return (isinstance(value, str) and bool(value.strip()) and not value.startswith("-")
            and not any(character.isspace() or ord(character) < 32 or ord(character) == 127
                        for character in value))


def _text(value: object, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise RoutingError(f"{where} must be nonblank text")
    return value


def parse_catalog(data: bytes) -> dict[str, Tier]:
    try:
        raw = tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise RoutingError(f"agent catalog is not valid TOML: {exc}") from None
    unknown = set(raw) - {"format_version", "tiers"}
    if unknown:
        raise RoutingError(f"agent catalog has unknown key {sorted(unknown)[0]}")
    if raw.get("format_version") != CATALOG_FORMAT:
        raise RoutingError(f"agent catalog format_version {raw.get('format_version')} is not supported "
                           f"(expected {CATALOG_FORMAT})")
    values = raw.get("tiers")
    if not isinstance(values, dict) or not values:
        raise RoutingError("agent catalog must define a nonempty [tiers] table")
    result = {}
    for name, value in values.items():
        where = f"agent catalog tiers.{name}"
        if not _TYPE_NAME.fullmatch(name) or not isinstance(value, dict):
            raise RoutingError(f"{where} is not a valid catalog type")
        extra = set(value) - {"description", "harness", "model", "effort"}
        missing = {"description", "harness", "model"} - set(value)
        if extra or missing:
            key = sorted(extra or missing)[0]
            raise RoutingError(f"{where} has unknown key {key}" if extra else f"{where} is missing {key}")
        if not valid_model(value["model"]):
            raise RoutingError(f"{where}.model must be a single safe model name")
        effort = value.get("effort")
        result[name] = Tier(name, _text(value["description"], f"{where}.description"),
                            _text(value["harness"], f"{where}.harness"), value["model"],
                            None if effort is None else _text(effort, f"{where}.effort"))
    return result


def resolve_roles(tiers: Mapping[str, Tier], agents) -> dict[str, Resolution]:
    result = {}
    for role in AGENT_ROLES:
        name = agents.roles[role]
        tier = tiers.get(name)
        if tier is None:
            raise RoutingError(f"agents.roles.{role} names {name!r}, which the agent catalog does not define")
        if tier.harness not in AGENT_HARNESSES:
            raise RoutingError(f"agent type {name!r} (agents.roles.{role}) uses harness {tier.harness!r}; "
                               f"Gazette launches only {', '.join(AGENT_HARNESSES)}")
        effort, source = (tier.effort, "catalog") if tier.effort else (agents.effort, "agents-default")
        if effort not in AGENT_EFFORTS:
            raise RoutingError(f"agent type {name!r} fixes unsupported effort {effort!r}")
        result[role] = Resolution(role, name, tier.harness, tier.model, effort, source)
    return result


def load_snapshot(agents) -> Snapshot:
    path = Path(agents.catalog)
    try:
        tiers = parse_catalog(path.read_bytes())
    except OSError as exc:
        raise RoutingError(f"agent catalog {path} cannot be read: {exc.strerror or exc}") from None
    return Snapshot(str(path), resolve_roles(tiers, agents))


def verify_executables(snapshot: Snapshot, path: str | None) -> None:
    for resolution in snapshot.resolutions.values():
        if shutil.which(resolution.harness, path=path) is None:
            raise RoutingError(f"agent harness {resolution.harness} (agents.roles.{resolution.role}) "
                               "is not an executable on PATH")


def launch_facts(snapshot: Snapshot, role: str, task: str) -> dict:
    resolution = snapshot.for_role(role)
    return {"role": role, "task": task, "semantic_type": resolution.semantic_type,
            "effort_source": resolution.effort_source, "catalog": snapshot.configured_path}
