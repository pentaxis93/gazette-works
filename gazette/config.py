"""Strict, operational-only configuration for Gazette."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import os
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


@dataclass(frozen=True)
class Config:
    seed_url: str
    node_id: str
    rad_home: Path
    public_key: str
    alias: str
    newsroom: Path
    run_distribution: Path
    routing_config: Path
    publication: PublicationConfig | None = None


_SHAPE = {
    "seed": {"base_url", "node_id"},
    "identity": {"rad_home", "public_key", "alias"},
    "newsroom": {"path"},
    "run": {"distribution", "routing_config"},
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


def load_config(path: str | Path) -> Config:
    with Path(path).open("rb") as handle:
        raw = tomllib.load(handle)
    unknown_sections = set(raw) - set(_SHAPE)
    if unknown_sections:
        raise ConfigError(f"unknown configuration key {sorted(unknown_sections)[0]}")
    for section, keys in _SHAPE.items():
        value = raw.get(section)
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
    run = raw["run"]
    publication = raw["publication"]
    for key, value in (("seed.base_url", seed["base_url"]), ("seed.node_id", seed["node_id"]),
                       ("identity.public_key", identity["public_key"]), ("identity.alias", identity["alias"])):
        if not isinstance(value, str) or not value:
            raise ConfigError(f"{key} must be a non-empty string")
    return Config(
        seed_url=seed["base_url"].rstrip("/"), node_id=seed["node_id"],
        rad_home=_absolute(identity["rad_home"], "identity.rad_home"), public_key=identity["public_key"],
        alias=identity["alias"], newsroom=_absolute(newsroom["path"], "newsroom.path"),
        run_distribution=_absolute(run["distribution"], "run.distribution"),
        routing_config=_absolute(run["routing_config"], "run.routing_config"),
        publication=PublicationConfig(
            public_base_url=_public_https(publication["public_base_url"], "publication.public_base_url"),
            ssh_destination=_ssh_destination(publication["ssh_destination"]),
            release_root=_absolute(publication["release_root"], "publication.release_root"),
            publish_operation=_absolute(publication["publish_operation"], "publication.publish_operation"),
        ),
    )


def verify_operational_config(config: Config) -> None:
    """Verify only public identity facts; no profile material is copied or printed."""
    if not config.rad_home.is_dir():
        raise ConfigError("configured RAD_HOME does not exist")
    if not (config.run_distribution.is_file() and os.access(config.run_distribution, os.X_OK)):
        raise ConfigError("configured Run distribution is not executable")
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
