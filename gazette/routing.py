"""Resolve Gazette's five newsroom roles from the role bindings in agents.toml."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import shutil
import tomllib
from typing import Mapping


class RoutingError(ValueError):
    pass


AGENT_HARNESSES = ("codex", "claude")
AGENT_EFFORTS = ("low", "medium", "high", "xhigh")
AGENT_ROLES = ("reporter", "editor", "writer", "standards", "readers-editor")
BINDING_KEYS = ("harness", "model", "effort")
BINDINGS = Path(__file__).with_name("agents.toml")


@dataclass(frozen=True)
class Resolution:
    role: str
    harness: str
    model: str
    effort: str


@dataclass(frozen=True)
class Snapshot:
    path: str
    resolutions: Mapping[str, Resolution]

    def for_role(self, role: str) -> Resolution:
        return self.resolutions[role]


def valid_model(value: object) -> bool:
    return (isinstance(value, str) and bool(value.strip()) and not value.startswith("-")
            and not any(character.isspace() or ord(character) < 32 or ord(character) == 127
                        for character in value))


def parse_bindings(data: bytes) -> dict[str, Resolution]:
    try:
        raw = tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise RoutingError(f"agent bindings are not valid TOML: {exc}") from None
    unknown = sorted(set(raw) - set(AGENT_ROLES))
    if unknown:
        raise RoutingError(f"agent bindings name unknown role {unknown[0]}")
    result = {}
    for role in AGENT_ROLES:
        value = raw.get(role)
        if not isinstance(value, dict):
            raise RoutingError(f"agent bindings must bind [{role}] as a table")
        extra = sorted(set(value) - set(BINDING_KEYS))
        if extra:
            raise RoutingError(f"agent binding {role} has unknown key {extra[0]}")
        missing = [key for key in BINDING_KEYS if key not in value]
        if missing:
            raise RoutingError(f"agent binding {role} is missing {missing[0]}")
        harness, model, effort = (value[key] for key in BINDING_KEYS)
        if harness not in AGENT_HARNESSES:
            raise RoutingError(f"agent binding {role} uses harness {harness!r}; "
                               f"Gazette launches only {', '.join(AGENT_HARNESSES)}")
        if not valid_model(model):
            raise RoutingError(f"agent binding {role}.model must be a single safe model name")
        if effort not in AGENT_EFFORTS:
            raise RoutingError(f"agent binding {role} uses unsupported effort {effort!r}")
        result[role] = Resolution(role, harness, model, effort)
    return result


def load_snapshot(path: Path | None = None) -> Snapshot:
    path = Path(path or BINDINGS)
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise RoutingError(f"agent bindings {path} cannot be read: {exc.strerror or exc}") from None
    return Snapshot(str(path), parse_bindings(data))


def verify_executables(snapshot: Snapshot, path: str | None) -> None:
    for resolution in snapshot.resolutions.values():
        if shutil.which(resolution.harness, path=path) is None:
            raise RoutingError(f"agent harness {resolution.harness} (role {resolution.role}) "
                               "is not an executable on PATH")


def launch_facts(role: str, task: str) -> dict:
    return {"role": role, "task": task}
