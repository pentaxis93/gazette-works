"""Semantic agent types: the shared catalog and Gazette's per-stage resolution.

Gazette reads one configured catalog file.  It does not import development
practices or read their delegation policy; the catalog only maps semantic type
names to a harness, model and optional fixed effort.  Each cycle command reads
the catalog bytes once and resolves every configured stage from that snapshot,
so a catalog change takes effect on a later command, never mid-command.
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
from pathlib import Path
import re
import shutil
import tomllib
from typing import Mapping


class RoutingError(ValueError):
    """The agent catalog or a stage assignment cannot supply a launch."""


AGENT_HARNESSES = ("codex", "claude")
AGENT_EFFORTS = ("low", "medium", "high", "xhigh")
# Configuration keys in stage order; contract 6 uses the same names internally.
AGENT_STAGES = ("find", "commission", "investigate", "write", "challenge", "edit")
STAGE_KEYS = {"find": "find", "commission": "commission", "investigate": "investigate", "write": "write",
              "challenge": "challenge", "edit": "edit"}
CATALOG_FORMAT = 1
LAUNCH_FACTS_VERSION = 2

_TYPE_NAME = re.compile(r"[a-z][a-z0-9_]*\Z")
_TIER_FIELDS = {"description", "harness", "model"}
_TIER_OPTIONAL = {"effort"}


@dataclass(frozen=True)
class Tier:
    name: str
    description: str
    harness: str
    model: str
    effort: str | None


@dataclass(frozen=True)
class Resolution:
    """The effective launch settings of one configured stage."""

    stage_key: str
    semantic_type: str
    harness: str
    model: str
    effort: str
    effort_source: str  # "catalog" when the type fixes effort, else "agents-default"


@dataclass(frozen=True)
class Snapshot:
    """One command's parsed catalog bytes and the five resolutions made from them."""

    configured_path: str
    data: bytes
    sha256: str
    format_version: int
    resolutions: Mapping[str, Resolution]

    @property
    def snapshot_ref(self) -> str:
        return f"catalogs/{self.sha256}.toml"

    def catalog_facts(self) -> dict:
        return {"configured_path": self.configured_path, "format_version": self.format_version,
                "sha256": self.sha256, "snapshot_ref": self.snapshot_ref}

    def for_stage(self, stage: str) -> Resolution:
        return self.resolutions[STAGE_KEYS[stage]]


def valid_model(value: object) -> bool:
    """A model is an opaque name that is safe as one argv element."""
    return (isinstance(value, str) and bool(value.strip()) and not value.startswith("-")
            and not any(character.isspace() or ord(character) < 32 or ord(character) == 127
                        for character in value))


def _text(value: object, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise RoutingError(f"{where} must be nonblank text")
    return value


def parse_catalog(data: bytes) -> dict[str, Tier]:
    """Parse catalog format 1 strictly; return its types by name."""
    try:
        raw = tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise RoutingError(f"agent catalog is not valid TOML: {exc}") from None
    unknown = sorted(set(raw) - {"format_version", "tiers"})
    if unknown:
        raise RoutingError(f"agent catalog has unknown key {unknown[0]}")
    version = raw.get("format_version")
    if type(version) is not int:
        raise RoutingError("agent catalog format_version must be an integer")
    if version != CATALOG_FORMAT:
        raise RoutingError(f"agent catalog format_version {version} is not supported (expected {CATALOG_FORMAT})")
    tiers = raw.get("tiers")
    if not isinstance(tiers, dict) or not tiers:
        raise RoutingError("agent catalog must define a nonempty [tiers] table")
    result = {}
    for name, value in tiers.items():
        where = f"agent catalog tiers.{name}"
        if not _TYPE_NAME.fullmatch(name):
            raise RoutingError(f"{where}: type names use lowercase letters, digits and underscores")
        if not isinstance(value, dict):
            raise RoutingError(f"{where} must be a table")
        extra = sorted(set(value) - _TIER_FIELDS - _TIER_OPTIONAL)
        if extra:
            raise RoutingError(f"{where} has unknown key {extra[0]}")
        missing = sorted(_TIER_FIELDS - set(value))
        if missing:
            raise RoutingError(f"{where} is missing {missing[0]}")
        if not valid_model(value["model"]):
            raise RoutingError(f"{where}.model must be a single safe model name")
        effort = value.get("effort")
        result[name] = Tier(name=name, description=_text(value["description"], f"{where}.description"),
                            harness=_text(value["harness"], f"{where}.harness"), model=value["model"],
                            effort=None if effort is None else _text(effort, f"{where}.effort"))
    return result


def resolve_stages(tiers: Mapping[str, Tier], agents) -> dict[str, Resolution]:
    """Resolve every configured stage; unknown types or unsupported settings fail, never substitute."""
    result = {}
    for key in AGENT_STAGES:
        name = agents.stages[key]
        tier = tiers.get(name)
        if tier is None:
            raise RoutingError(f"agents.stages.{key} names {name!r}, which the agent catalog does not define")
        if tier.harness not in AGENT_HARNESSES:
            raise RoutingError(f"agent type {name!r} (agents.stages.{key}) uses harness {tier.harness!r}; "
                               f"Gazette launches only {', '.join(AGENT_HARNESSES)}")
        effort, source = (tier.effort, "catalog") if tier.effort is not None else (agents.effort, "agents-default")
        if effort not in AGENT_EFFORTS:
            raise RoutingError(f"agent type {name!r} (agents.stages.{key}) fixes effort {effort!r}; "
                               f"Gazette supports {', '.join(AGENT_EFFORTS)}")
        result[key] = Resolution(stage_key=key, semantic_type=name, harness=tier.harness, model=tier.model,
                                 effort=effort, effort_source=source)
    return result


def load_snapshot(agents) -> Snapshot:
    """Read the configured catalog once and resolve all five stages from those exact bytes."""
    path = Path(agents.catalog)
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise RoutingError(f"agent catalog {path} cannot be read: {exc.strerror or exc}") from None
    tiers = parse_catalog(data)
    return Snapshot(configured_path=str(path), data=data, sha256=hashlib.sha256(data).hexdigest(),
                    format_version=CATALOG_FORMAT, resolutions=resolve_stages(tiers, agents))


def verify_executables(snapshot: Snapshot, path: str | None) -> None:
    """Every configured harness must be an executable before new work is admitted."""
    for resolution in snapshot.resolutions.values():
        if shutil.which(resolution.harness, path=path) is None:
            raise RoutingError(f"agent harness {resolution.harness} (agents.stages.{resolution.stage_key}) "
                               "is not an executable on PATH")


def launch_facts(snapshot: Snapshot, stage: str) -> dict:
    """The semantic and catalog facts saved beside a new launch's exact argv."""
    resolution = snapshot.for_stage(stage)
    return {"schema_version": LAUNCH_FACTS_VERSION, "stage": stage, "stage_key": resolution.stage_key,
            "semantic_type": resolution.semantic_type, "effort_source": resolution.effort_source,
            "catalog": snapshot.catalog_facts()}


def launch_provenance_problem(newsroom: Path, invocation: dict, assignment: str, launch: dict | None) -> str | None:
    """Explain why an invocation's saved launch facts are not its own consistent facts, or None.

    Recovery uses only these saved facts, the saved assignment and the retained
    catalog snapshot; it never reads the configured catalog or configuration.
    This is an integrity check of Gazette's own records, not a security boundary
    against an unrestricted agent.
    """
    from .agents import PROMPT, build_argv

    newsroom = Path(newsroom)
    stage = invocation.get("stage")
    if launch is None:
        return "the invocation has no saved launch facts"
    if launch.get("stage_key") == "select":
        return "the invocation's saved stage_key select belongs to the retired selection stage"
    if launch.get("schema_version") != LAUNCH_FACTS_VERSION or launch.get("stage") != stage:
        return "the invocation's launch facts are not current launch facts for this stage"
    if stage not in STAGE_KEYS or launch.get("stage_key") != STAGE_KEYS[stage]:
        return "the invocation's saved stage_key does not match its stage"
    if launch.get("invocation_dir") != invocation.get("dir"):
        return "the invocation's launch facts name a different invocation directory"
    from .editorial import EDITORIAL_CONTRACT

    if launch.get("editorial_contract") != EDITORIAL_CONTRACT:
        return "the invocation's launch facts name a different editorial contract"
    try:
        assignment_bytes = (newsroom / assignment).read_bytes()
    except OSError:
        return f"the invocation's assignment {assignment} is missing"
    if launch.get("assignment") != {"ref": assignment, "sha256": hashlib.sha256(assignment_bytes).hexdigest()}:
        return "the invocation's launch facts do not match its saved assignment"
    if launch.get("cwd") != str(newsroom) or launch.get("stdin") != PROMPT:
        return "the invocation's saved working directory or stdin is not its newsroom prompt"
    catalog = launch.get("catalog")
    if not isinstance(catalog, dict) or set(catalog) != {"configured_path", "format_version", "sha256", "snapshot_ref"}:
        return "the invocation's launch facts do not describe a catalog snapshot"
    digest = catalog["sha256"]
    if (not isinstance(catalog["configured_path"], str) or not Path(catalog["configured_path"]).is_absolute()
            or catalog["format_version"] != CATALOG_FORMAT or not isinstance(digest, str)
            or catalog["snapshot_ref"] != f"catalogs/{digest}.toml"):
        return "the invocation's catalog snapshot facts are malformed"
    snapshot = newsroom / catalog["snapshot_ref"]
    try:
        data = snapshot.read_bytes()
    except OSError:
        return f"the retained catalog snapshot {catalog['snapshot_ref']} is missing"
    if snapshot.is_symlink() or hashlib.sha256(data).hexdigest() != digest:
        return f"the retained catalog snapshot {catalog['snapshot_ref']} does not match its digest"
    try:
        tier = parse_catalog(data).get(launch.get("semantic_type"))
    except RoutingError as exc:
        return f"the retained catalog snapshot is invalid: {exc}"
    if tier is None or tier.harness != launch.get("harness") or tier.model != launch.get("model"):
        return "the invocation's saved harness or model does not match its catalog snapshot"
    fixed = tier.effort is not None
    if (launch.get("effort_source") != ("catalog" if fixed else "agents-default")
            or (fixed and launch.get("effort") != tier.effort) or launch.get("effort") not in AGENT_EFFORTS):
        return "the invocation's saved effort does not match its catalog snapshot"
    argv = launch.get("argv")
    settings = Resolution(STAGE_KEYS[stage], tier.name, tier.harness, tier.model, launch["effort"],
                          launch["effort_source"])
    expected = build_argv(settings, newsroom / invocation["dir"])
    if (not isinstance(argv, list) or not argv or not isinstance(argv[0], str)
            or Path(argv[0]).name != expected[0] or argv[1:] != expected[1:]):
        return "the invocation's saved argv does not match its saved harness, model and effort"
    return None
