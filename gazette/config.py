"""Strict, operational-only configuration for Gazette."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import os
import shutil
import subprocess
import tomllib
from urllib.parse import urlsplit


class ConfigError(ValueError):
    pass


@dataclass(frozen=True)
class PublicationConfig:
    """The deliberately narrow operational boundary for static delivery."""

    public_base_url: str
    ssh_destination: str
    release_root: Path
    publish_operation: Path


AGENT_HARNESSES = ("codex", "claude")
AGENT_EFFORTS = ("low", "medium", "high", "xhigh")


@dataclass(frozen=True)
class AgentConfig:
    """The one harness, model and effort Gazette launches for every editorial stage."""

    harness: str
    model: str
    effort: str


@dataclass(frozen=True)
class Config:
    seed_url: str
    node_id: str
    rad_home: Path
    public_key: str
    alias: str
    newsroom: Path
    publication: PublicationConfig | None = None
    agent: AgentConfig | None = None


_SHAPE = {
    "seed": {"base_url", "node_id"},
    "identity": {"rad_home", "public_key", "alias"},
    "newsroom": {"path"},
    "agent": {"harness", "model", "effort"},
    "publication": {"public_base_url", "ssh_destination", "release_root", "publish_operation"},
}


def _absolute(value: object, key: str) -> Path:
    if not isinstance(value, str) or not Path(value).is_absolute():
        raise ConfigError(f"{key} must be an absolute path")
    return Path(value)


def _public_https(value: object, key: str) -> str:
    if not isinstance(value, str) or not value:
        raise ConfigError(f"{key} must be a non-empty public HTTPS URL")
    parsed = urlsplit(value)
    if (parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password
            or parsed.query or parsed.fragment):
        raise ConfigError(f"{key} must be a public HTTPS URL")
    return value.rstrip("/")


def _ssh_destination(value: object) -> str:
    if (not isinstance(value, str) or not value or value.startswith("-")
            or any(character.isspace() or ord(character) < 32 for character in value)):
        raise ConfigError("publication.ssh_destination must be a non-empty SSH destination")
    return value


# Without an [agent] table Gazette only captures observations, as it did before
# an operator configured editorial agents.
_OPTIONAL = {"agent"}


def _agent(value: dict) -> AgentConfig:
    harness, model, effort = value["harness"], value["model"], value["effort"]
    if harness not in AGENT_HARNESSES:
        raise ConfigError(f"agent.harness must be one of {', '.join(AGENT_HARNESSES)}")
    if not isinstance(model, str) or not model or model.startswith("-") or any(c.isspace() for c in model):
        raise ConfigError("agent.model must be a non-empty model name")
    if effort not in AGENT_EFFORTS:
        raise ConfigError(f"agent.effort must be one of {', '.join(AGENT_EFFORTS)}")
    return AgentConfig(harness=harness, model=model, effort=effort)


def load_config(path: str | Path) -> Config:
    with Path(path).open("rb") as handle:
        raw = tomllib.load(handle)
    unknown_sections = set(raw) - set(_SHAPE)
    if unknown_sections:
        raise ConfigError(f"unknown configuration key {sorted(unknown_sections)[0]}")
    for section, keys in _SHAPE.items():
        value = raw.get(section)
        if value is None and section in _OPTIONAL:
            continue
        if not isinstance(value, dict):
            raise ConfigError(f"missing [{section}] section")
        unknown = set(value) - keys
        missing = keys - set(value)
        if unknown:
            raise ConfigError(f"unknown configuration key {section}.{sorted(unknown)[0]}")
        if missing:
            raise ConfigError(f"missing configuration key {section}.{sorted(missing)[0]}")
    seed = raw["seed"]
    identity = raw["identity"]
    newsroom = raw["newsroom"]
    publication = raw["publication"]
    for key, value in (("seed.base_url", seed["base_url"]), ("seed.node_id", seed["node_id"]),
                       ("identity.public_key", identity["public_key"]), ("identity.alias", identity["alias"])):
        if not isinstance(value, str) or not value:
            raise ConfigError(f"{key} must be a non-empty string")
    return Config(
        seed_url=seed["base_url"].rstrip("/"), node_id=seed["node_id"],
        rad_home=_absolute(identity["rad_home"], "identity.rad_home"), public_key=identity["public_key"],
        alias=identity["alias"], newsroom=_absolute(newsroom["path"], "newsroom.path"),
        publication=PublicationConfig(
            public_base_url=_public_https(publication["public_base_url"], "publication.public_base_url"),
            ssh_destination=_ssh_destination(publication["ssh_destination"]),
            release_root=_absolute(publication["release_root"], "publication.release_root"),
            publish_operation=_absolute(publication["publish_operation"], "publication.publish_operation"),
        ),
        agent=_agent(raw["agent"]) if "agent" in raw else None,
    )


def verify_operational_config(config: Config) -> None:
    """Verify only public identity facts; no profile material is copied or printed."""
    if not config.rad_home.is_dir():
        raise ConfigError("configured RAD_HOME does not exist")
    if config.agent is not None and shutil.which(config.agent.harness) is None:
        raise ConfigError(f"configured agent harness {config.agent.harness} is not an executable on PATH")
    env = os.environ | {"RAD_HOME": str(config.rad_home)}
    try:
        did = subprocess.run(["rad", "self", "--did"], env=env, text=True, capture_output=True, check=True).stdout.strip()
        alias = subprocess.run(["rad", "self", "--alias"], env=env, text=True, capture_output=True, check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError) as exc:
        raise ConfigError("configured Gazette profile could not be verified") from exc
    if did != config.public_key:
        raise ConfigError("configured Gazette public key does not match RAD_HOME")
    if alias != config.alias or alias != "Gazette":
        raise ConfigError("configured Gazette alias does not match RAD_HOME")
