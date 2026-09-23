"""Seed and revise the newsroom-owned craft repository."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile


ROLES = ("reporter", "editor", "writer", "standards", "readers-editor")
_PACKAGE_CRAFT = Path(__file__).with_name("craft")
_IDENTITY = ("-c", "user.name=Gazette", "-c", "user.email=gazette@weforge.build")


class CraftError(RuntimeError):
    pass


def _git(craft: Path, *arguments: str, env: dict | None = None,
         input: bytes | None = None) -> subprocess.CompletedProcess:
    try:
        return subprocess.run(["git", "-C", str(craft), *arguments], env=env, input=input,
                              capture_output=True, check=True)
    except subprocess.CalledProcessError as exc:
        detail = exc.stderr.decode(errors="replace").strip() or "git command failed"
        raise CraftError(detail) from exc


def seed_craft(newsroom: Path) -> None:
    craft = Path(newsroom) / "craft"
    if (craft / ".git").exists():
        return
    if any(craft.iterdir()):
        raise CraftError("new newsroom craft directory is not empty")
    _git(craft, "init", "-b", "main")
    for role in ROLES:
        (craft / f"{role}.md").write_bytes((_PACKAGE_CRAFT / f"{role}.md").read_bytes())
    _git(craft, "add", *[f"{role}.md" for role in ROLES])
    _git(craft, *_IDENTITY, "commit", "--allow-empty", "-m", "Founding craft")


def validate_craft(craft: Path, *, founding: bool = False) -> None:
    craft = Path(craft)
    expected = {f"{role}.md" for role in ROLES}
    queries = ["HEAD^{commit}", *[f"HEAD:{reference}" for reference in sorted(expected)]]
    facts = _git(craft, "cat-file", "--batch-check", input=("\n".join(queries) + "\n").encode())
    lines = facts.stdout.decode().splitlines()
    if (len(lines) != len(queries) or lines[0].split()[1:2] != ["commit"]
            or any(line.split()[1:2] != ["blob"] for line in lines[1:])):
        raise CraftError("craft HEAD must contain the five role files")
    if founding:
        commits = _git(craft, "rev-list", "--count", "HEAD").stdout.decode().strip()
        files = set(_git(craft, "ls-tree", "-r", "--name-only", "HEAD").stdout.decode().splitlines())
        if commits != "1" or files != expected:
            raise CraftError("new craft must point at its founding commit")
    for reference in expected:
        path = craft / reference
        if path.is_symlink() or not path.is_file():
            raise CraftError("craft worktree is missing a role file")


def craft_text(newsroom: Path, role: str) -> str:
    if role not in ROLES:
        raise CraftError(f"unknown newsroom role {role!r}")
    result = _git(Path(newsroom) / "craft", "show", f"HEAD:{role}.md")
    return result.stdout.decode("utf-8")


def _atomic_materialize(craft: Path, reference: str) -> None:
    payload = _git(craft, "show", f"HEAD:{reference}").stdout
    target = craft / reference
    target.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(prefix=f".{target.name}.", dir=target.parent)
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(payload); handle.flush(); os.fsync(handle.fileno())
        os.replace(temporary, target)
    finally:
        if os.path.exists(temporary): os.unlink(temporary)


def apply_learning(newsroom: Path, replacements: dict[str, Path]) -> bool:
    """Commit changed role files atomically at ``HEAD``.

    Git's ref update is the authority boundary. A restart that finds every
    proposed replacement in ``HEAD`` rematerializes those roles without
    creating another commit.
    """
    craft = Path(newsroom) / "craft"
    unknown = set(replacements) - set(ROLES)
    if unknown:
        raise CraftError(f"reader's editor proposed unknown craft {sorted(unknown)[0]}")
    proposed = {role: Path(path) for role, path in replacements.items()}
    for label, path in proposed.items():
        if path.is_symlink() or not path.is_file():
            raise CraftError(f"reader's editor {label} is not a regular file")
        try:
            path.read_text(encoding="utf-8")
        except UnicodeDecodeError as exc:
            raise CraftError(f"reader's editor {label} is not UTF-8") from exc
    if proposed and all(_git(craft, "show", f"HEAD:{role}.md").stdout == path.read_bytes()
                        for role, path in proposed.items()):
        for role in proposed:
            _atomic_materialize(craft, f"{role}.md")
        _git(craft, "read-tree", "HEAD")
        if _git(craft, "status", "--porcelain").stdout.strip():
            raise CraftError("craft worktree has uncommitted changes; committed HEAD remains authoritative")
        return False
    if _git(craft, "status", "--porcelain").stdout.strip():
        raise CraftError("craft worktree has uncommitted changes; committed HEAD remains authoritative")
    if not proposed:
        return False
    parent = _git(craft, "rev-parse", "HEAD").stdout.decode().strip()
    descriptor, index_name = tempfile.mkstemp(prefix="gazette-index-")
    os.close(descriptor)
    os.unlink(index_name)
    try:
        env = os.environ | {"GIT_INDEX_FILE": index_name}
        _git(craft, "read-tree", "HEAD", env=env)
        updates = {f"{role}.md": path for role, path in proposed.items()}
        for reference, path in updates.items():
            blob = _git(craft, "hash-object", "-w", str(path)).stdout.decode().strip()
            _git(craft, "update-index", "--add", "--cacheinfo", f"100644,{blob},{reference}", env=env)
        tree = _git(craft, "write-tree", env=env).stdout.decode().strip()
    finally:
        if os.path.exists(index_name): os.unlink(index_name)
    if len(proposed) == 1:
        role = next(iter(proposed)).replace("readers-editor", "reader's editor")
        message = f"Revise the {role}'s craft"
    else:
        message = "Revise newsroom craft"
    commit = _git(craft, *_IDENTITY, "commit-tree", tree, "-p", parent,
                  input=f"{message}\n".encode()).stdout.decode().strip()
    _git(craft, "update-ref", "refs/heads/main", commit, parent)
    for reference in updates:
        _atomic_materialize(craft, reference)
    _git(craft, "read-tree", "HEAD")
    return True
