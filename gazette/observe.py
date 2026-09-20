"""Recoverable observation of a configured Radicle seed."""

from __future__ import annotations

from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import subprocess
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.parse import quote
from urllib.request import Request, urlopen

from .config import Config


class ObservationError(RuntimeError):
    def __init__(self, message: str, *, path: str | None = None, response: dict | None = None):
        super().__init__(message)
        self.path = path
        self.response = response


def _now() -> str:
    return datetime.now(timezone.utc).isoformat()


def _canonical(value: Any) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def _evidence(newsroom: Path, body: bytes) -> str:
    digest = hashlib.sha256(body).hexdigest()
    target = newsroom / "evidence" / digest
    if target.exists():
        if target.read_bytes() != body:
            raise ObservationError("evidence digest collision")
    else:
        target.write_bytes(body)
    return digest


def _get(config: Config, newsroom: Path, path: str) -> tuple[dict, Any]:
    requested = _now()
    url = config.seed_url + path
    try:
        with urlopen(Request(url, method="GET"), timeout=20) as response:
            status, body = response.status, response.read()
    except HTTPError as exc:
        status, body = exc.code, exc.read()
    except URLError as exc:
        raise ObservationError(f"request to {url} failed: {exc.reason}", path=path) from exc
    captured = _now()
    digest = _evidence(newsroom, body)
    item = {"url": url, "status": status, "requested_at": requested, "captured_at": captured,
            "sha256": digest, "evidence_digest": digest, "evidence_ref": f"evidence/{digest}"}
    if status != 200:
        raise ObservationError(f"request to {url} returned HTTP {status}", path=path, response=item)
    try:
        return item, json.loads(body)
    except json.JSONDecodeError as exc:
        raise ObservationError(f"request to {url} was not JSON", path=path, response=item) from exc


def verify_seed(config: Config) -> None:
    """Network preflight used before creating a previously absent newsroom."""
    try:
        with urlopen(Request(config.seed_url + "/api/v1/node", method="GET"), timeout=20) as response:
            node = json.loads(response.read())
    except (URLError, HTTPError, json.JSONDecodeError) as exc:
        raise ObservationError("could not verify configured seed node") from exc
    if node.get("id") != config.node_id:
        raise ObservationError("configured seed node ID does not match seed response")


def _listing_heads(item: dict) -> dict[str, str]:
    refs = item.get("refs", {}).get("refs", {})
    return {str(name): str(commit) for name, commit in refs.items() if isinstance(commit, str)}


def _fetch(config: Config, newsroom: Path, rid: str, heads: list[dict]) -> dict:
    source = newsroom / "sources" / rid
    source.parent.mkdir(exist_ok=True)
    try:
        if not source.exists():
            subprocess.run(["git", "init", "--bare", str(source)], check=True, capture_output=True)
            subprocess.run(["git", "-C", str(source), "remote", "add", "origin", config.seed_url + "/" + quote(rid, safe=":") + ".git"], check=True, capture_output=True)
        subprocess.run(["git", "-C", str(source), "fetch", "--prune", "origin", "+refs/*:refs/*"], check=True, text=True, capture_output=True)
    except subprocess.CalledProcessError as exc:
        return {"outcome": "failed", "error": (exc.stderr or exc.stdout or "git fetch failed").strip()}
    try:
        delivered = subprocess.run(
            ["git", "-C", str(source), "for-each-ref", "--format=%(refname) %(objectname)", "refs/heads"],
            check=True, text=True, capture_output=True,
        )
    except subprocess.CalledProcessError as exc:
        return {"outcome": "failed", "error": (exc.stderr or exc.stdout or "git ref listing failed").strip()}
    delivered_heads = {}
    for line in delivered.stdout.splitlines():
        ref, commit = line.split(" ", 1)
        delivered_heads[ref] = commit
    observation_gaps = []
    for head in heads:
        result = subprocess.run(["git", "-C", str(source), "show", "-s", "--format=%aI%x00%cI", head["commit"]], text=True, capture_output=True)
        if result.returncode == 0:
            authored, committed = result.stdout.strip().split("\x00", 1)
            head["authored_at"] = authored
            head["committed_at"] = committed
            head["retrieved"] = True
        else:
            head["authored_at"] = None
            head["committed_at"] = None
            head["retrieved"] = False
            observation_gaps.append({"kind": "observed_head_not_retrieved", "ref": head["ref"], "commit": head["commit"]})
    return {"outcome": "fetched_with_gaps" if observation_gaps else "fetched",
            "source_ref": f"sources/{rid}", "delivered_heads": delivered_heads,
            "observation_gaps": observation_gaps}


def capture_baseline(config: Config, newsroom: Path) -> tuple[str, dict]:
    started = _now()
    responses: list[dict] = []
    try:
        node_response, node = _get(config, newsroom, "/api/v1/node")
        responses.append(node_response)
        if node.get("id") != config.node_id:
            raise ObservationError("configured seed node ID does not match seed response", path="/api/v1/node", response=node_response)
        inventory_response, inventory = _get(config, newsroom, f"/api/v1/nodes/{config.node_id}/inventory")
        responses.append(inventory_response)
        policy_response, policies = _get(config, newsroom, "/api/v1/node/policies/repos")
        responses.append(policy_response)
        listings: list[tuple[dict, dict]] = []
        page = 0
        while True:
            response, items = _get(config, newsroom, f"/api/v1/repos?show=all&perPage=100&page={page}")
            responses.append(response)
            if not isinstance(items, list):
                raise ObservationError("repository listing was not an array", path=response["url"], response=response)
            listings.extend((item, response) for item in items if isinstance(item, dict))
            if len(items) < 100:
                break
            page += 1
    except ObservationError as exc:
        if exc.response and exc.response not in responses:
            responses.append(exc.response)
        manifest = {"schema_version": 1, "usable": False, "collection_started_at": started,
                    "collection_ended_at": _now(), "responses": responses, "repositories": {},
                    "coverage_gaps": [], "blocker": {"kind": "observation_failure", "path": exc.path,
                    "error": str(exc), "recorded_at": _now()}}
        baseline_id = hashlib.sha256(_canonical(manifest)).hexdigest()
        manifest["baseline_id"] = baseline_id
        relative = f"baselines/{baseline_id}.json"
        (newsroom / relative).write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        return relative, manifest
    inventory_rids = {str(rid) for rid in inventory if isinstance(rid, str)}
    policy_rids = {str(item.get("rid")) for item in policies if isinstance(item, dict) and item.get("rid")}
    listed_rids = {str(item.get("rid")) for item, _response in listings if item.get("rid")}
    repositories: dict[str, dict] = {}
    gaps: list[dict] = []
    for rid in sorted(inventory_rids | policy_rids | listed_rids):
        observations = []
        for item, response in listings:
            if item.get("rid") == rid:
                for ref, commit in _listing_heads(item).items():
                    observations.append({"ref": ref, "commit": commit, "captured_at": response["captured_at"],
                                         "evidence_ref": response["evidence_ref"]})
        membership = {"inventory": rid in inventory_rids, "listing": rid in listed_rids, "policy": rid in policy_rids}
        if len(set(membership.values())) != 1:
            gaps.append({"kind": "membership_disagreement", "rid": rid, "membership": membership})
        if len({head["commit"] for head in observations}) > 1:
            gaps.append({"kind": "head_changed_during_collection", "rid": rid, "heads": observations})
        retrieval = _fetch(config, newsroom, rid, observations)
        if retrieval["outcome"] == "failed":
            gaps.append({"kind": "retrieval_failed", "rid": rid, "error": retrieval["error"]})
        gaps.extend({"rid": rid, **gap} for gap in retrieval.get("observation_gaps", []))
        repositories[rid] = {"seeded_membership": membership, "head_observations": observations, "retrieval": retrieval}
    ended = _now()
    manifest = {"schema_version": 1, "usable": True, "collection_started_at": started, "collection_ended_at": ended,
                "responses": responses, "repositories": repositories, "coverage_gaps": gaps}
    baseline_id = hashlib.sha256(_canonical(manifest)).hexdigest()
    manifest["baseline_id"] = baseline_id
    relative = f"baselines/{baseline_id}.json"
    target = newsroom / relative
    if not target.exists():
        target.write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    return relative, manifest
