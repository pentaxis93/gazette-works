"""Local HTTP and Git fixture used by Gazette integration tests."""

from __future__ import annotations

import json
import subprocess
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse


RID = "rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5"
NODE_ID = "z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2"


def make_bare_repo(root: Path) -> str:
    work = root / "work"
    bare = root / (RID + ".git")
    subprocess.run(["git", "init", str(work)], check=True, capture_output=True)
    subprocess.run(["git", "-C", str(work), "config", "user.email", "test@example.invalid"], check=True)
    subprocess.run(["git", "-C", str(work), "config", "user.name", "Fixture"], check=True)
    (work / "README.md").write_text("fixture\n", encoding="utf-8")
    subprocess.run(["git", "-C", str(work), "add", "README.md"], check=True)
    subprocess.run(["git", "-C", str(work), "commit", "-m", "fixture"], check=True, capture_output=True)
    head = subprocess.run(["git", "-C", str(work), "rev-parse", "HEAD"], check=True, text=True, capture_output=True).stdout.strip()
    subprocess.run(["git", "clone", "--bare", str(work), str(bare)], check=True, capture_output=True)
    subprocess.run(["git", "--git-dir", str(bare), "update-server-info"], check=True)
    return head


class SeedFixture:
    def __init__(self, root: Path, *, pages: list[list[dict]], inventory: object | None = None,
                 policies: object | None = None,
                 node_id: str = NODE_ID, fail_path: str | None = None,
                 activity_pages: dict[str, list[list[dict]]] | None = None):
        self.root = root
        self.pages = pages
        self.inventory = inventory if inventory is not None else [RID]
        self.policies = policies if policies is not None else [
            {"rid": rid, "policy": {"policy": "allow", "scope": "all"}}
            for rid in self.inventory
        ]
        self.node_id = node_id
        self.fail_path = fail_path
        self.activity_pages = activity_pages or {}
        self.requests: list[str] = []
        owner = self

        class Handler(SimpleHTTPRequestHandler):
            def __init__(self, *args, **kwargs):
                super().__init__(*args, directory=str(owner.root), **kwargs)

            def log_message(self, *_args):
                pass

            def do_GET(self):  # noqa: N802
                parsed = urlparse(self.path)
                owner.requests.append(self.path)
                if owner.fail_path and parsed.path == owner.fail_path:
                    body = b"upstream unavailable"
                    self.send_response(503)
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                    return
                if parsed.path == "/api/v1/node":
                    return self.reply({"id": owner.node_id})
                if parsed.path == f"/api/v1/nodes/{NODE_ID}/inventory":
                    return self.reply(owner.inventory)
                if parsed.path == "/api/v1/node/policies/repos":
                    return self.reply(owner.policies)
                if parsed.path == "/api/v1/repos":
                    query = parse_qs(parsed.query)
                    if query.get("show") != ["all"]:
                        return self.reply([])
                    page = int(query.get("page", ["0"])[0])
                    return self.reply(owner.pages[page] if page < len(owner.pages) else [])
                for kind, pages in owner.activity_pages.items():
                    if parsed.path == f"/api/v1/repos/{RID}/{kind}":
                        query = parse_qs(parsed.query)
                        page = int(query.get("page", ["0"])[0])
                        items = pages[page] if page < len(pages) else []
                        # Radicle httpd filters on `status` and lists only open items by default.
                        if query.get("status") != ["all"]:
                            items = [item for item in items
                                     if item.get("state", {}).get("status", "open") == "open"]
                        return self.reply(items)
                return super().do_GET()

            def reply(self, value):
                body = json.dumps(value).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    @property
    def url(self) -> str:
        return f"http://127.0.0.1:{self.server.server_port}"

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.server.shutdown()
        self.thread.join()
        self.server.server_close()


def listing(rid: str, head: str) -> dict:
    return {"rid": rid, "refs": {"refs": {"refs/heads/main": head}}}
