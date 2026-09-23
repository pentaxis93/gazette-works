"""Strict operational configuration for Gazette."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import os
import subprocess
import tomllib
from types import MappingProxyType
from typing import Mapping
from urllib.parse import urlsplit

from .routing import AGENT_EFFORTS, AGENT_ROLES


class ConfigError(ValueError):
    pass


@dataclass(frozen=True)
class PublicationConfig:
    public_base_url: str
    ssh_destination: str
    release_root: Path
    publish_operation: Path


@dataclass(frozen=True)
class AgentsConfig:
    catalog: Path
    effort: str
    roles: Mapping[str, str]


@dataclass(frozen=True)
class Config:
    seed_url: str
    node_id: str
    rad_home: Path
    public_key: str
    alias: str
    newsroom: Path
    publication: PublicationConfig | None = None
    agents: AgentsConfig | None = None


_SHAPE = {
    "seed": {"base_url", "node_id"},
    "identity": {"rad_home", "public_key", "alias"},
    "newsroom": {"path"},
    "agents": {"catalog", "effort", "roles"},
    "publication": {"public_base_url", "ssh_destination", "release_root", "publish_operation"},
}
_OPTIONAL = {"agents"}
_OPTIONAL_KEYS = {"agents": {"effort"}}
DEFAULT_EFFORT = "high"


def _reject_unknown(values: dict, accepted: set[str], prefix: str = "") -> None:
    unknown = sorted(set(values) - accepted)
    if not unknown:
        return
    name = unknown[0]
    qualified = f"{prefix}.{name}" if prefix else name
    if isinstance(values[name], dict):
        raise ConfigError(f"unknown configuration table [{qualified}]")
    raise ConfigError(f"unknown configuration key {qualified}")


def _absolute(value: object, key: str) -> Path:
    if not isinstance(value, str) or not Path(value).is_absolute():
        raise ConfigError(f"{key} must be an absolute path")
    return Path(value)


def _public_https(value: object, key: str) -> str:
    if not isinstance(value, str) or not value:
        raise ConfigError(f"{key} must be a non-empty public HTTPS URL")
    parsed = urlsplit(value)
    if (parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password
            or parsed.path not in {"", "/"} or parsed.query or parsed.fragment):
        if parsed.path not in {"", "/"}:
            raise ConfigError(f"{key} must use the origin root")
        raise ConfigError(f"{key} must be a public HTTPS URL")
    return value.rstrip("/")


def _ssh_destination(value: object) -> str:
    if (not isinstance(value, str) or not value or value.startswith("-")
            or any(character.isspace() or ord(character) < 32 for character in value)):
        raise ConfigError("publication.ssh_destination must be a non-empty SSH destination")
    return value


def _agents(value: dict) -> AgentsConfig:
    catalog = _absolute(value["catalog"], "agents.catalog")
    effort = value.get("effort", DEFAULT_EFFORT)
    if effort not in AGENT_EFFORTS:
        raise ConfigError(f"agents.effort must be one of {', '.join(AGENT_EFFORTS)}")
    roles = value["roles"]
    if not isinstance(roles, dict):
        raise ConfigError("agents.roles must be a table")
    _reject_unknown(roles, set(AGENT_ROLES), "agents.roles")
    missing = [key for key in AGENT_ROLES if key not in roles]
    if missing:
        raise ConfigError(f"missing configuration key agents.roles.{missing[0]}: assign all of "
                          f"{', '.join(AGENT_ROLES)}")
    for key in AGENT_ROLES:
        if not isinstance(roles[key], str) or not roles[key].strip():
            raise ConfigError(f"agents.roles.{key} must name an agent type")
    return AgentsConfig(catalog=catalog, effort=effort, roles=MappingProxyType(dict(roles)))


def load_config(path: str | Path) -> Config:
    with Path(path).open("rb") as handle:
        raw = tomllib.load(handle)
    _reject_unknown(raw, set(_SHAPE))
    for section, keys in _SHAPE.items():
        value = raw.get(section)
        if value is None and section in _OPTIONAL:
            continue
        if not isinstance(value, dict):
            raise ConfigError(f"missing [{section}] section")
        _reject_unknown(value, keys, section)
        missing = keys - set(value) - _OPTIONAL_KEYS.get(section, set())
        if missing:
            raise ConfigError(f"missing configuration key {section}.{sorted(missing)[0]}")
    seed, identity, newsroom, publication = (raw[name] for name in
                                              ("seed", "identity", "newsroom", "publication"))
    for key, value in (("seed.base_url", seed["base_url"]), ("seed.node_id", seed["node_id"]),
                       ("identity.public_key", identity["public_key"]),
                       ("identity.alias", identity["alias"])):
        if not isinstance(value, str) or not value:
            raise ConfigError(f"{key} must be a non-empty string")
    return Config(
        seed_url=seed["base_url"].rstrip("/"), node_id=seed["node_id"],
        rad_home=_absolute(identity["rad_home"], "identity.rad_home"),
        public_key=identity["public_key"], alias=identity["alias"],
        newsroom=_absolute(newsroom["path"], "newsroom.path"),
        publication=PublicationConfig(
            public_base_url=_public_https(publication["public_base_url"], "publication.public_base_url"),
            ssh_destination=_ssh_destination(publication["ssh_destination"]),
            release_root=_absolute(publication["release_root"], "publication.release_root"),
            publish_operation=_absolute(publication["publish_operation"], "publication.publish_operation")),
        agents=_agents(raw["agents"]) if "agents" in raw else None)


def verify_operational_config(config: Config) -> None:
    if not config.rad_home.is_dir():
        raise ConfigError("configured RAD_HOME does not exist")
    env = os.environ | {"RAD_HOME": str(config.rad_home)}
    try:
        did = subprocess.run(["rad", "self", "--did"], env=env, text=True,
                             capture_output=True, check=True).stdout.strip()
        alias = subprocess.run(["rad", "self", "--alias"], env=env, text=True,
                               capture_output=True, check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError) as exc:
        raise ConfigError("configured Gazette profile could not be verified") from exc
    if did != config.public_key:
        raise ConfigError("configured Gazette public key does not match RAD_HOME")
    if alias != config.alias or alias != "Gazette":
        raise ConfigError("configured Gazette alias does not match RAD_HOME")
