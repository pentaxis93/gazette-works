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
    source = newsroom / "sources" / rid
    source.parent.mkdir(exist_ok=True)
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
                                 "--format=%aI%x00%cI", head["commit"]],
                                text=True, capture_output=True)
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
                path = f"/api/v1/repos/{quote(rid, safe=':')}/{kind}?state=all&perPage=100&page={page}"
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
            # ignores the requested state filter). Capture timing may also differ.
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
    baseline_id = hashlib.sha256(_canonical(manifest)).hexdigest()
    manifest["baseline_id"] = baseline_id
    relative = f"baselines/{baseline_id}.json"
    target = newsroom / relative
    if not target.exists():
        target.write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    return relative, manifest


def selection_context(newsroom: Path, current_ref: str) -> dict:
    """Supply comparable observations and verified delivery history, not news judgment.

    Earlier successful observations may still contain gaps. Matching a seed does
    not make missing activity endpoints comparable or establish general inactivity.
    """
    from .records import read_record, sha256_bytes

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

    current = load(current_ref)
    source = identity(current)
    earlier = []
    for path in (newsroom / "baselines").glob("*.json"):
        ref = path.relative_to(newsroom).as_posix()
        prior = load(ref)
        if (ref != current_ref and source and identity(prior) == source
                and prior.get("usable", True)
                and prior.get("collection_ended_at", "")
                and prior["collection_ended_at"] <= current.get("collection_started_at", "")):
            earlier.append((prior["collection_ended_at"], ref, prior))
    previous_ref, previous = (None, None)
    if earlier:
        _, previous_ref, previous = max(earlier, key=lambda value: (value[0], value[1]))
    old = previous.get("repositories", {}) if previous else {}
    new = current.get("repositories", {})
    changes = []
    for rid in sorted(set(old) | set(new)):
        before, after = old.get(rid), new.get(rid)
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
    # Delivery receipts, rather than drafts or observed repositories, establish
    # which explanations have actually reached readers.
    published = []
    for path in sorted((newsroom / "publications").glob("*/receipt.json")):
        receipt_ref = path.relative_to(newsroom).as_posix()
        receipt = load(receipt_ref)
        intent_ref = path.with_name("intent.json").relative_to(newsroom).as_posix()
        if not (newsroom / intent_ref).is_file():
            continue
        intent = load(intent_ref)
        article = intent.get("article", {})
        if (receipt.get("release_id") != intent.get("release_id") or
                receipt.get("manifest_sha256") != intent.get("manifest_sha256") or
                receipt.get("public", {}).get("article_sha256") !=
                intent.get("files", {}).get(intent.get("article_path"))):
            continue
        if descriptor(article["ref"])["sha256"] != article["sha256"]:
            raise ObservationError("delivered article no longer matches retained receipt")
        published.append({"article": article, "receipt": descriptor(receipt_ref),
                          "intent": descriptor(intent_ref)})
    record = read_record(newsroom)
    return {"schema_version": 1, "mode": "comparison" if previous else "initial_survey",
            "current": descriptor(current_ref),
            "previous": descriptor(previous_ref) if previous_ref else None,
            "changes": changes, "published_coverage": published,
            "coverage_brief": descriptor(record["brief_ref"]) if record.get("brief_ref") else None,
            "gaps": {"previous": previous.get("coverage_gaps", []) if previous else
                     ["No comparable earlier usable observation; earlier territory is unknown."],
                     "current": current.get("coverage_gaps", [])},
            "limits": "Observation differences are not event dates. Stable refs or listings do not establish absence of other activity. Read published articles separately to judge unexplained context."}
