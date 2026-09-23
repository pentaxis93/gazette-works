from __future__ import annotations

from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
from unittest.mock import patch

from gazette.config import Config, PublicationConfig
from gazette.observe import _write_baseline
from gazette.records import create_newsroom, read_record, write_immutable_json
from tests.support.catalog import agents_config, write_catalog


def configured(root: Path) -> Config:
    newsroom = root / "newsroom"; create_newsroom(newsroom)
    catalog = write_catalog(root / "catalog.toml")
    return Config("http://seed.invalid", "node", root, "key", "Gazette", newsroom,
                  PublicationConfig("https://gazette.invalid", "host", Path("/srv/gazette"), Path("/op")),
                  agents_config(catalog))


def baseline(config: Config) -> str:
    reference, _manifest = _write_baseline(config.newsroom, {
        "schema_version": 1,
        "usable": True,
        "collection_started_at": "2026-09-23T00:00:00+00:00",
        "collection_ended_at": "2026-09-23T00:00:01+00:00",
        "responses": [],
        "repositories": {},
        "coverage_gaps": [],
    })
    return reference


@contextmanager
def fake_harness(root: Path, plan: dict | None = None):
    binary = root / "bin"; binary.mkdir(exist_ok=True)
    target = binary / "codex"
    shutil.copyfile(Path(__file__).with_name("fake_agent.py"), target); target.chmod(0o755)
    environment = dict(os.environ)
    os.environ["PATH"] = str(binary) + os.pathsep + environment.get("PATH", "")
    os.environ["GAZETTE_FAKE_SOURCE_URL"] = "https://source.invalid/item"
    os.environ["GAZETTE_FAKE_PLAN"] = json.dumps(plan or {})
    try: yield
    finally:
        os.environ.clear(); os.environ.update(environment)


def delivered_side_effect(config: Config):
    count = len(list((config.newsroom / "publications").glob("fake-*")))
    def deliver(_config, _locked=False):
        nonlocal count
        count += 1
        record = read_record(config.newsroom)
        selection = json.loads((config.newsroom / record["selection_ref"]).read_text())
        receipt = write_immutable_json(config.newsroom, f"publications/fake-{count}/receipt.json",
                                       {"delivery": count})
        return {"status": "delivered", "selection": selection, "receipt_ref": receipt,
                "release_id": f"release-fake-{count}", "article_path": selection["article_path"]}
    return deliver


def cycle_patches(config: Config):
    reference = baseline(config)
    return (patch("gazette.cycle.capture_baseline", return_value=(reference, {})),
            patch("gazette.cycle.change_context", return_value={"mode": "initial"}),
            patch("gazette.cycle.publish_selected", side_effect=delivered_side_effect(config)))


def delivery_boundary_patches(config: Config, readbacks: list[object] | None = None):
    state = {
        "current": None,
        "releases": [],
        "activations": 0,
        "readback_files": [],
    }
    planned = list(readbacks or [])

    def remote(_config, arguments, payload=None):
        if arguments[0] == "inspect":
            return 0, {
                "initialized": True,
                "current": state["current"],
                "releases": list(state["releases"]),
            }
        if arguments[0] != "activate":
            raise AssertionError(f"unexpected publication operation {arguments[0]}")
        release_id = arguments[arguments.index("--release-id") + 1]
        state["activations"] += 1
        state["current"] = release_id
        if release_id not in state["releases"]:
            state["releases"].append(release_id)
        return 0, {"activated": True}

    def readback(_config, prepared, target):
        state["readback_files"].append(set(prepared["files_hashes"]))
        if planned:
            effect = planned.pop(0)
            if isinstance(effect, Exception):
                raise effect
        return {
            "action_id": prepared["action_id"],
            "release_id": prepared["release_id"],
            "manifest_sha256": prepared["manifest_sha256"],
            "target": target,
            "verified_at": "2026-09-23T00:00:00Z",
            "public": {},
        }

    return (
        patch("gazette.publish._remote", side_effect=remote),
        patch("gazette.publish._readback", side_effect=readback),
        state,
    )
