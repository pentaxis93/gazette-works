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
from .records import (RecordConflict, sha256_bytes, write_immutable_artifact,
                      write_immutable_json)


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
    digest = sha256_bytes(body)
    try:
        write_immutable_artifact(newsroom, f"evidence/{digest}", body)
    except RecordConflict as exc:
        raise ObservationError("evidence digest collision") from exc
    return digest


_BASE58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def _base58_bytes(value: str) -> bytes | None:
    if not value or any(character not in _BASE58 for character in value):
        return None
    number = 0
    for character in value:
        number = number * 58 + _BASE58.index(character)
    decoded = number.to_bytes((number.bit_length() + 7) // 8, "big") if number else b""
    return b"\0" * (len(value) - len(value.lstrip("1"))) + decoded


def _base58(value: bytes) -> str:
    leading = len(value) - len(value.lstrip(b"\0"))
    number = int.from_bytes(value, "big")
    encoded = ""
    while number:
        number, remainder = divmod(number, 58)
        encoded = _BASE58[remainder] + encoded
    return "1" * leading + encoded


def _repository_id(value: object) -> str | None:
    if not isinstance(value, str) or not value.startswith("rad:z"):
        return None
    encoded = value[5:]
    decoded = _base58_bytes(encoded)
    if decoded is None or len(decoded) != 20 or _base58(decoded) != encoded:
        return None
    return value


def _write_baseline(newsroom: Path, manifest: dict) -> tuple[str, dict]:
    baseline_id = hashlib.sha256(_canonical(manifest)).hexdigest()
    manifest = dict(manifest) | {"baseline_id": baseline_id}
    reference = f"baselines/{baseline_id}.json"
    write_immutable_json(newsroom, reference, manifest)
    return reference, manifest


def read_baseline(newsroom: Path, reference: str) -> dict:
    stem = Path(reference).stem if isinstance(reference, str) else ""
    path = Path(newsroom) / reference if isinstance(reference, str) else Path(newsroom)
    if (not isinstance(reference, str) or reference != f"baselines/{stem}.json"
            or len(stem) != 64 or any(character not in "0123456789abcdef" for character in stem)
            or path.is_symlink() or not path.is_file()):
        raise ObservationError("saved observation baseline reference is invalid")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ObservationError("saved observation baseline is unreadable") from exc
    if not isinstance(value, dict) or value.get("baseline_id") != Path(reference).stem:
        raise ObservationError("saved observation baseline identity is invalid")
    unsigned = dict(value)
    baseline_id = unsigned.pop("baseline_id")
    if hashlib.sha256(_canonical(unsigned)).hexdigest() != baseline_id:
        raise ObservationError("saved observation baseline content is invalid")
    responses = value.get("responses")
    if not isinstance(responses, list):
        raise ObservationError("saved observation baseline responses are invalid")
    for response in responses:
        if not isinstance(response, dict):
            raise ObservationError("saved observation response is invalid")
        digest = response.get("evidence_digest")
        evidence_ref = response.get("evidence_ref")
        evidence = Path(newsroom) / str(evidence_ref)
        if (not isinstance(digest, str) or len(digest) != 64
                or response.get("sha256") != digest
                or evidence_ref != f"evidence/{digest}" or evidence.is_symlink()
                or not evidence.is_file() or sha256_bytes(evidence.read_bytes()) != digest):
            raise ObservationError("saved observation evidence is invalid")
    return value


def _get(config: Config, newsroom: Path, path: str) -> tuple[dict, Any]:
    requested = _now()
    url = config.seed_url + path
    try:
        with urlopen(Request(url, method="GET"), timeout=20) as response:
            status, body = response.status, response.read()
    except HTTPError as exc:
        status, body = exc.code, exc.read()
        exc.close()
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
    """Verify the configured seed before creating a newsroom."""
    try:
        with urlopen(Request(config.seed_url + "/api/v1/node", method="GET"), timeout=20) as response:
            node = json.loads(response.read())
    except (URLError, HTTPError, json.JSONDecodeError) as exc:
        raise ObservationError("could not verify configured seed node") from exc
    if not isinstance(node, dict) or node.get("id") != config.node_id:
        raise ObservationError("configured seed node ID does not match seed response")


def _listing_heads(item: dict) -> tuple[dict[str, str], list[dict]]:
    outer = item.get("refs")
    refs = outer.get("refs") if isinstance(outer, dict) else None
    if not isinstance(refs, dict):
        return {}, []
    heads = {}
    gaps = []
    for name, commit in refs.items():
        if not _head_ref(name) or not _object_id(commit):
            gaps.append({"kind": "invalid_observed_head", "ref": name, "commit": commit})
            continue
        heads[name] = commit
    return heads, gaps


def _object_id(value: object) -> bool:
    return (isinstance(value, str) and len(value) == 40
            and all(character in "0123456789abcdef" for character in value))


def _head_ref(value: object) -> bool:
    if not isinstance(value, str) or not value.startswith("refs/heads/"):
        return False
    components = value.split("/")
    if (any(not component or component.startswith(".") or component.endswith(".lock")
            for component in components) or value.endswith(".")
            or ".." in value or "@{" in value):
        return False
    forbidden = set(" ~^:?*[\\")
    return all(character not in forbidden and ord(character) >= 32
               and ord(character) != 127 for character in value)


def _listed_activity_counts(item: dict, kind: str) -> list[int]:
    candidates = [item.get(kind)]
    payloads = item.get("payloads")
    project = payloads.get("xyz.radicle.project") if isinstance(payloads, dict) else None
    meta = project.get("meta") if isinstance(project, dict) else None
    candidates.append(meta.get(kind) if isinstance(meta, dict) else None)
    return [sum(counts.values()) for counts in candidates
            if (isinstance(counts, dict) and counts
                and all(type(count) is int and count >= 0 for count in counts.values()))]


def _fetch(config: Config, newsroom: Path, rid: str, heads: list[dict]) -> dict:
    sources = Path(newsroom) / "sources"
    if sources.is_symlink() or not sources.is_dir():
        return {"outcome": "failed", "error": "newsroom source storage is invalid"}
    source = sources / rid
    if source.is_symlink() or (source.exists() and not source.is_dir()):
        return {"outcome": "failed", "error": f"intended source {source} is invalid"}
    url = config.seed_url + "/" + quote(rid, safe=":") + ".git"
    initialized = not source.exists()
    try:
        if initialized:
            subprocess.run(["git", "init", "--bare", str(source)], check=True, capture_output=True)
        validation = subprocess.run(
            ["git", "--git-dir", str(source), "rev-parse", "--is-bare-repository"],
            check=True, text=True, capture_output=True,
        )
        if validation.stdout.strip() != "true":
            return {"outcome": "failed", "error":
                    f"bare repository validation failed for intended source {source}"}
        if initialized:
            subprocess.run(["git", "--git-dir", str(source), "remote", "add", "origin", url],
                           check=True, capture_output=True)
        # A named remote applies its tracking refmap in addition to this mirror
        # refspec, causing prune/update conflicts on subsequent observations.
        subprocess.run(["git", "--git-dir", str(source), "fetch", "--prune", url,
                        "+refs/*:refs/*"], check=True, text=True, capture_output=True)
    except subprocess.CalledProcessError as exc:
        detail = (exc.stderr or exc.stdout or "git command failed").strip()
        return {"outcome": "failed", "error":
                f"bare repository validation failed for intended source {source}: {detail}"
                if "rev-parse" in exc.cmd else detail}
    try:
        delivered = subprocess.run(
            ["git", "--git-dir", str(source), "for-each-ref",
             "--format=%(refname) %(objectname)", "refs/heads"],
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
        result = subprocess.run(["git", "--git-dir", str(source), "show", "-s",
                                 "--format=%aI%x00%cI", "--end-of-options",
                                 f"{head['commit']}^{{commit}}"],
                                text=True, capture_output=True)
        timestamps = result.stdout.strip().split("\x00", 1)
        if result.returncode == 0 and len(timestamps) == 2 and all(timestamps):
            authored, committed = timestamps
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
        if not isinstance(node, dict):
            raise ObservationError("seed node response was not an object", path="/api/v1/node", response=node_response)
        if node.get("id") != config.node_id:
            raise ObservationError("configured seed node ID does not match seed response", path="/api/v1/node", response=node_response)
        inventory_response, inventory = _get(config, newsroom, f"/api/v1/nodes/{config.node_id}/inventory")
        responses.append(inventory_response)
        if not isinstance(inventory, list):
            raise ObservationError("repository inventory was not an array", path=inventory_response["url"], response=inventory_response)
        policy_response, policies = _get(config, newsroom, "/api/v1/node/policies/repos")
        responses.append(policy_response)
        if not isinstance(policies, list):
            raise ObservationError("repository policies were not an array", path=policy_response["url"], response=policy_response)
        listing_values: list[tuple[object, dict]] = []
        page = 0
        while True:
            response, items = _get(config, newsroom, f"/api/v1/repos?show=all&perPage=100&page={page}")
            responses.append(response)
            if not isinstance(items, list):
                raise ObservationError("repository listing was not an array", path=response["url"], response=response)
            listing_values.extend((item, response) for item in items)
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
        return _write_baseline(newsroom, manifest)
    gaps: list[dict] = []

    def collect(values, source, *, objects=False):
        accepted = set()
        for value in values:
            if objects and not isinstance(value, dict):
                gaps.append({"kind": "invalid_repository_entry", "source": source,
                             "value": value})
                continue
            candidate = value.get("rid") if objects else value
            rid = _repository_id(candidate)
            if rid is None:
                gaps.append({"kind": "invalid_repository_id", "source": source, "value": candidate})
            else:
                accepted.add(rid)
        return accepted

    inventory_rids = collect(inventory, "inventory")
    policy_rids = collect(policies, "policy", objects=True)
    listed_rids = collect([item for item, _response in listing_values], "listing", objects=True)
    listings = [(item, response) for item, response in listing_values
                if isinstance(item, dict) and _repository_id(item.get("rid")) is not None]
    repositories: dict[str, dict] = {}
    for rid in sorted(inventory_rids | policy_rids | listed_rids):
        observations = []
        for item, response in listings:
            if item.get("rid") == rid:
                heads, invalid_heads = _listing_heads(item)
                gaps.extend({"rid": rid, "evidence_ref": response["evidence_ref"], **gap}
                            for gap in invalid_heads)
                for ref, commit in heads.items():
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
    # Git refs do not cover issues, patches or repository metadata. Retain the
    # responses and explicit gaps even when these public endpoints are unavailable.
    for rid, repository in repositories.items():
        activity = {}
        for kind in ("issues", "patches"):
            pages = []
            page = 0
            complete = False
            returned_count = 0
            while True:
                path = f"/api/v1/repos/{quote(rid, safe=':')}/{kind}?status=all&perPage=100&page={page}"
                try:
                    response, items = _get(config, newsroom, path)
                    responses.append(response)
                    pages.append(response)
                    if not isinstance(items, list):
                        raise ObservationError("activity listing was not an array", path=path)
                    returned_count += len(items)
                    if len(items) < 100:
                        complete = True
                        break
                    page += 1
                except ObservationError as exc:
                    if exc.response and exc.response not in responses:
                        responses.append(exc.response)
                    gaps.append({"kind": "public_activity_unavailable", "rid": rid,
                                 "activity": kind, "path": path, "error": str(exc)})
                    break
            # A short final page proves only pagination ended. A contradictory
            # repository count leaves coverage uncertain (including when a seed
            # ignores the requested status filter). Capture timing may also differ.
            for item, listing_response in listings:
                if item.get("rid") == rid:
                    for listed_count in _listed_activity_counts(item, kind):
                        if listed_count == returned_count:
                            continue
                        complete = False
                        gaps.append({"kind": "public_activity_count_mismatch", "rid": rid,
                                     "activity": kind, "listed_count": listed_count,
                                     "returned_count": returned_count,
                                     "listing_evidence_ref": listing_response["evidence_ref"]})
            activity[kind] = {"complete": complete, "responses": pages, "returned_count": returned_count}
        repository["public_activity"] = activity
    ended = _now()
    manifest = {"schema_version": 1, "usable": True, "collection_started_at": started, "collection_ended_at": ended,
                "responses": responses, "repositories": repositories, "coverage_gaps": gaps}
    return _write_baseline(newsroom, manifest)


def change_context(newsroom: Path, current_ref: str) -> dict:
    """Supply comparable observations, not news judgment.

    Prior successful observations may still contain gaps. Matching a seed does
    not make missing activity endpoints comparable or establish general inactivity.
    """
    from .records import sha256_bytes

    def load(ref):
        return json.loads((newsroom / ref).read_text(encoding="utf-8"))

    def descriptor(ref):
        return {"ref": ref, "sha256": sha256_bytes((newsroom / ref).read_bytes())}

    def identity(baseline):
        urls = [item.get("url", "") for item in baseline.get("responses", [])
                if item.get("url", "").endswith("/api/v1/node") and item.get("status") == 200]
        nodes = [load(item["evidence_ref"]).get("id") for item in baseline.get("responses", [])
                 if item.get("url", "").endswith("/api/v1/node") and item.get("status") == 200]
        return (urls[0], nodes[0]) if urls and nodes and nodes[0] else None

    current = read_baseline(newsroom, current_ref)
    source = identity(current)
    candidates = []
    for path in (newsroom / "baselines").glob("*.json"):
        ref = path.relative_to(newsroom).as_posix()
        try:
            prior = read_baseline(newsroom, ref)
        except ObservationError:
            continue
        if (ref != current_ref and source and identity(prior) == source
                and prior.get("usable", True)
                and prior.get("collection_ended_at", "")
                and prior["collection_ended_at"] <= current.get("collection_started_at", "")):
            candidates.append((prior["collection_ended_at"], ref, prior))
    previous_ref, previous = (None, None)
    if candidates:
        _, previous_ref, previous = max(candidates, key=lambda value: (value[0], value[1]))
    prior_repositories = previous.get("repositories", {}) if previous else {}
    new = current.get("repositories", {})
    changes = []
    for rid in sorted(set(prior_repositories) | set(new)):
        before, after = prior_repositories.get(rid), new.get(rid)
        item = {"rid": rid, "membership": "initially_observed" if previous is None else
                "newly_observed" if before is None else "no_longer_observed" if after is None else
                "unchanged" if before["seeded_membership"] == after["seeded_membership"] else "changed"}
        def heads(repo):
            return sorted((head["ref"], head["commit"]) for head in (repo or {}).get("head_observations", []))
        item["heads"] = {"previous": heads(before) if previous else None, "current": heads(after),
                         "comparison": "unavailable" if not before or not after else
                         "unchanged" if heads(before) == heads(after) else "changed"}
        activity = {}
        for kind in ("issues", "patches"):
            a = (before or {}).get("public_activity", {}).get(kind, {})
            b = (after or {}).get("public_activity", {}).get(kind, {})
            activity[kind] = {"previous": a.get("responses", []), "current": b.get("responses", []),
                              "comparison": "unavailable"}
            if a.get("complete") and b.get("complete"):
                activity[kind]["comparison"] = (
                    "unchanged" if [x["sha256"] for x in a["responses"]] ==
                    [x["sha256"] for x in b["responses"]] else "changed")
        item["public_activity"] = activity
        changes.append(item)
    return {"schema_version": 1, "mode": "comparison" if previous else "initial_survey",
            "current": descriptor(current_ref),
            "previous": descriptor(previous_ref) if previous_ref else None,
            "changes": changes,
            "gaps": {"previous": previous.get("coverage_gaps", []) if previous else
                     ["No comparable prior usable observation; prior territory is unknown."],
                     "current": current.get("coverage_gaps", [])},
            "limits": "Observation differences are not event dates. Stable refs or listings do not establish absence of other activity."}
