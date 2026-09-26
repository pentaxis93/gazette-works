# Gazette Role Bindings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Gazette resolves each newsroom role from its own packaged `gazette/agents.toml` instead of a shared capability catalog and an operator role map.

**Architecture:** `gazette/agents.toml` binds each of the five roles to a harness, model and effort. `gazette/routing.py` parses it strictly into the per-role resolutions that the launcher already consumes. `gazette/config.py` no longer has an `[agents]` section. `run_editorial_cycle` loads the packaged bindings, and tests point `gazette.routing.BINDINGS` at a fixture file.

**Tech Stack:** Python 3.11+ standard library (`tomllib`, `dataclasses`, `unittest`).

**Spec:** `docs/superpowers/specs/2026-09-26-role-bindings-design.md`

## Global Constraints

- The roles are exactly `reporter`, `editor`, `writer`, `standards` and `readers-editor`, and each binding has exactly `harness`, `model` and `effort`.
- Shipped bindings: reporter, editor, writer and readers-editor use `codex`, `gpt-6-astra` and `high`; standards uses `claude`, `claude-opus-5-5` and `high`.
- The bindings file has no format version and no descriptions.
- Harnesses are `codex` or `claude`, and efforts are `low`, `medium`, `high` or `xhigh`.
- A missing or invalid bindings file, or a harness that isn't on PATH, fails before a cycle ID is claimed.
- Everything in the repository is public copy. Text describes the current work for a reader who knows nothing of its history.
- Run tests with `python3 -m unittest` from the repository root.

## Review Focus

- Installing the package would drop `agents.toml` if it were missing from package data. A test checks that `pyproject.toml` lists it.
- A role written as a value instead of a table (`reporter = "codex"`) must raise `RoutingError` naming the role, not crash.
- A non-string effort or harness (`effort = 3`) must raise `RoutingError`, not `TypeError`.
- An empty role table (`[writer]` with no keys) must name the first missing key.
- A cycle whose bindings file can't be read must fail before claiming the cycle ID, leaving the record unchanged.

---

### Task 1: Packaged role bindings replace the catalog and `[agents]` configuration

**Files:**
- Create: `gazette/agents.toml`
- Modify: `pyproject.toml` (package data)
- Modify: `gazette/routing.py` (whole module)
- Modify: `gazette/config.py:14,29-35,45,48-57,96-112,122-128,146`
- Modify: `gazette/cycle.py:280-281,989-997`
- Modify: `gazette/agents.py:233-236` (docstring of `launch`)
- Delete: `tests/support/catalog.py`
- Create: `tests/support/bindings.py`
- Modify: `tests/support/newsroom.py:13-21,36-48`
- Modify: `tests/test_config_routing.py` (whole file)
- Modify: `tests/test_agent_boundary.py:56`
- Modify: `tests/test_cycle.py:480-487`

**Interfaces:**
- Produces:
  - `gazette.routing.BINDINGS: Path`, the packaged `agents.toml`;
  - `Resolution(role: str, harness: str, model: str, effort: str)`;
  - `Snapshot(path: str, resolutions: Mapping[str, Resolution])` with `for_role(role) -> Resolution`;
  - `parse_bindings(data: bytes) -> dict[str, Resolution]`;
  - `load_snapshot(path: Path | None = None) -> Snapshot`, which reads `BINDINGS` when `path` is None, looked up at call time;
  - `verify_executables(snapshot, path)`, unchanged;
  - `launch_facts(role: str, task: str) -> dict`.
  - `tests.support.bindings`:
    - `BINDINGS: dict[str, tuple[str, str, str]]`;
    - `bindings_text(bindings=BINDINGS) -> str`;
    - `write_bindings(path, bindings=BINDINGS) -> Path`;
    - `use_bindings(path)`, a `unittest.mock.patch` of `gazette.routing.BINDINGS`.

- [ ] **Step 1: Write the fixture support**

Delete `tests/support/catalog.py` and create `tests/support/bindings.py`:

```python
"""Fixture role bindings.  Tests never read the packaged bindings unless they say so."""

from __future__ import annotations

from pathlib import Path
from unittest.mock import patch

# role: (harness, model, effort)
BINDINGS = {
    "reporter": ("codex", "fixture-astra", "high"),
    "editor": ("codex", "fixture-astra", "high"),
    "writer": ("codex", "fixture-astra", "high"),
    "standards": ("codex", "fixture-sol", "high"),
    "readers-editor": ("codex", "fixture-astra", "high"),
}


def bindings_text(bindings: dict = BINDINGS) -> str:
    lines = []
    for role, (harness, model, effort) in bindings.items():
        lines += [f"[{role}]", f'harness = "{harness}"', f'model = "{model}"',
                  f'effort = "{effort}"', ""]
    return "\n".join(lines)


def write_bindings(path: Path, bindings: dict = BINDINGS) -> Path:
    path.write_text(bindings_text(bindings), encoding="utf-8")
    return path


def use_bindings(path: Path):
    return patch("gazette.routing.BINDINGS", Path(path))
```

In `tests/support/newsroom.py`, remove the catalog import. `configured` then builds `Config` without an agents argument:

```python
from tests.support.bindings import use_bindings, write_bindings


def configured(root: Path) -> Config:
    newsroom = root / "newsroom"; create_newsroom(newsroom)
    return Config("http://seed.invalid", "node", root, "key", "Gazette", newsroom,
                  PublicationConfig("https://gazette.invalid", "host", Path("/srv/gazette"), Path("/op")))
```

In `fake_harness`, bind every role to the fake codex for the context's duration. Add the following after `target.chmod(0o755)`, and exit it in the `finally`:

```python
    bindings = use_bindings(write_bindings(root / "agents.toml"))
    bindings.start()
```

```python
    finally:
        bindings.stop()
        os.environ.clear(); os.environ.update(environment)
```

- [ ] **Step 2: Write the failing routing and configuration tests**

Replace `tests/test_config_routing.py` with:

```python
from __future__ import annotations

import tempfile
import tomllib
from pathlib import Path
import unittest

from gazette.config import ConfigError, load_config
from gazette.routing import (BINDINGS, Resolution, RoutingError, launch_facts, load_snapshot,
                             parse_bindings)
from tests.support.bindings import BINDINGS as FIXTURE, bindings_text, write_bindings

ROOT = Path(__file__).parents[1]


class ConfigTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        for name in ("rad", "newsroom", "release"): (self.root / name).mkdir()

    def tearDown(self): self.temporary.cleanup()

    def text(self, extra: str = "") -> str:
        return f'''[seed]
base_url="https://seed.invalid"
node_id="node"
[identity]
rad_home="{self.root / 'rad'}"
public_key="key"
alias="Gazette"
[newsroom]
path="{self.root / 'newsroom'}"
{extra}
[publication]
public_base_url="https://gazette.invalid"
ssh_destination="host"
release_root="{self.root / 'release'}"
publish_operation="/op"
'''

    def write(self, text):
        path = self.root / "gazette.toml"; path.write_text(text); return path

    def test_configuration_needs_no_agent_section(self):
        config = load_config(self.write(self.text()))
        self.assertFalse(hasattr(config, "agents"))

    def test_agent_section_is_rejected(self):
        for extra in ('[agents]\ncatalog="/x"', '[agents.roles]\nreporter="advanced"'):
            with self.subTest(extra=extra), self.assertRaisesRegex(
                    ConfigError, r"unknown configuration table \[agents]"):
                load_config(self.write(self.text(extra)))

    def test_publication_url_accepts_only_origin_root(self):
        root = load_config(self.write(self.text().replace(
            'public_base_url="https://gazette.invalid"',
            'public_base_url="https://gazette.invalid/"',
        )))
        self.assertEqual(root.publication.public_base_url, "https://gazette.invalid")
        nested = self.text().replace(
            'public_base_url="https://gazette.invalid"',
            'public_base_url="https://gazette.invalid/gazette"',
        )
        with self.assertRaisesRegex(ConfigError, "root"):
            load_config(self.write(nested))


class BindingTests(unittest.TestCase):
    def test_shipped_bindings(self):
        snapshot = load_snapshot()
        self.assertEqual(snapshot.path, str(BINDINGS))
        astra = ("codex", "gpt-6-astra", "high")
        expected = {"reporter": astra, "editor": astra, "writer": astra,
                    "standards": ("claude", "claude-opus-5-5", "high"), "readers-editor": astra}
        self.assertEqual({role: (value.harness, value.model, value.effort)
                          for role, value in snapshot.resolutions.items()}, expected)

    def test_bindings_ship_as_package_data(self):
        pyproject = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
        self.assertIn("agents.toml", pyproject["tool"]["setuptools"]["package-data"]["gazette"])

    def test_fixture_bindings_resolve(self):
        resolutions = parse_bindings(bindings_text().encode())
        self.assertEqual(resolutions["standards"], Resolution("standards", "codex", "fixture-sol", "high"))

    def test_load_snapshot_reads_given_path(self):
        with tempfile.TemporaryDirectory() as directory:
            path = write_bindings(Path(directory) / "agents.toml")
            self.assertEqual(load_snapshot(path).path, str(path))

    def test_unreadable_bindings_are_reported(self):
        with self.assertRaisesRegex(RoutingError, "cannot be read"):
            load_snapshot(Path("/nonexistent/agents.toml"))

    def test_invalid_bindings_are_rejected(self):
        without_standards = {k: v for k, v in FIXTURE.items() if k != "standards"}
        cases = {
            "not valid TOML": b"[reporter",
            "standards": bindings_text(without_standards).encode(),
            "copydesk": (bindings_text() + '[copydesk]\nharness = "codex"\n').encode(),
            "reporter": bindings_text().replace('[reporter]\nharness = "codex"\nmodel = "fixture-astra"\neffort = "high"',
                                                'reporter = "codex"').encode(),
            "writer is missing harness": bindings_text().replace(
                '[writer]\nharness = "codex"\nmodel = "fixture-astra"\neffort = "high"', "[writer]").encode(),
            "unknown key description": bindings_text().replace(
                '[editor]\n', '[editor]\ndescription = "x"\n').encode(),
            "harness 'gemini'": bindings_text().replace(
                '[editor]\nharness = "codex"', '[editor]\nharness = "gemini"').encode(),
            "unsupported effort": bindings_text().replace(
                '[editor]\nharness = "codex"\nmodel = "fixture-astra"\neffort = "high"',
                '[editor]\nharness = "codex"\nmodel = "fixture-astra"\neffort = 3').encode(),
            "safe model": bindings_text().replace('model = "fixture-sol"', 'model = "--bad value"').encode(),
        }
        for message, data in cases.items():
            with self.subTest(message=message), self.assertRaisesRegex(RoutingError, message):
                parse_bindings(data)

    def test_launch_facts_carry_role_and_task(self):
        self.assertEqual(launch_facts("writer", "writer-1"), {"role": "writer", "task": "writer-1"})


if __name__ == "__main__": unittest.main()
```

In `tests/test_agent_boundary.py:56`, a `Resolution` has four fields:

```python
        resolution = Resolution("writer", "codex", "gpt-fixture", "high")
```

In `tests/test_cycle.py`, replace `test_cycle_without_role_assignments_fails_before_claiming_id` (lines 480-487) with:

```python
    def test_unreadable_bindings_fail_before_claiming_id(self):
        before = read_record(self.config.newsroom)
        with use_bindings(self.root / "missing.toml"), self.assertRaisesRegex(
                CycleError, "agent bindings .* cannot be read"):
            run_editorial_cycle(self.config, "unbound")
        self.assertEqual(read_record(self.config.newsroom), before)
        self.assertFalse((self.config.newsroom / "cycles/unbound.json").exists())
        self.assertFalse((self.config.newsroom / "work/unbound").exists())
```

Also add `from tests.support.bindings import use_bindings` to its imports. If `dataclasses.replace` becomes unused, drop that import too.

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `python3 -m unittest tests.test_config_routing`
Expected: an ImportError for `parse_bindings`, `BINDINGS` or `launch_facts`.

- [ ] **Step 4: Create the bindings file and package data**

Create `gazette/agents.toml`:

```toml
[reporter]
harness = "codex"
model = "gpt-6-astra"
effort = "high"

[editor]
harness = "codex"
model = "gpt-6-astra"
effort = "high"

[writer]
harness = "codex"
model = "gpt-6-astra"
effort = "high"

[standards]
harness = "claude"
model = "claude-opus-5-5"
effort = "high"

[readers-editor]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
```

In `pyproject.toml`, set:

```toml
gazette = ["agents.toml", "charter.md", "craft/*.md", "handover/*.md", "site.css"]
```

- [ ] **Step 5: Rewrite routing**

Replace `gazette/routing.py` through the end of `load_snapshot` with the code below. Keep `verify_executables`, changing only its message, and replace `launch_facts`:

```python
"""Resolve Gazette's five newsroom roles from the role bindings in agents.toml."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import shutil
import tomllib
from typing import Mapping


class RoutingError(ValueError):
    pass


AGENT_HARNESSES = ("codex", "claude")
AGENT_EFFORTS = ("low", "medium", "high", "xhigh")
AGENT_ROLES = ("reporter", "editor", "writer", "standards", "readers-editor")
BINDING_KEYS = ("harness", "model", "effort")
BINDINGS = Path(__file__).with_name("agents.toml")


@dataclass(frozen=True)
class Resolution:
    role: str
    harness: str
    model: str
    effort: str


@dataclass(frozen=True)
class Snapshot:
    path: str
    resolutions: Mapping[str, Resolution]

    def for_role(self, role: str) -> Resolution:
        return self.resolutions[role]


def valid_model(value: object) -> bool:
    return (isinstance(value, str) and bool(value.strip()) and not value.startswith("-")
            and not any(character.isspace() or ord(character) < 32 or ord(character) == 127
                        for character in value))


def parse_bindings(data: bytes) -> dict[str, Resolution]:
    try:
        raw = tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise RoutingError(f"agent bindings are not valid TOML: {exc}") from None
    unknown = sorted(set(raw) - set(AGENT_ROLES))
    if unknown:
        raise RoutingError(f"agent bindings name unknown role {unknown[0]}")
    result = {}
    for role in AGENT_ROLES:
        value = raw.get(role)
        if not isinstance(value, dict):
            raise RoutingError(f"agent bindings must bind [{role}] as a table")
        extra = sorted(set(value) - set(BINDING_KEYS))
        if extra:
            raise RoutingError(f"agent binding {role} has unknown key {extra[0]}")
        missing = [key for key in BINDING_KEYS if key not in value]
        if missing:
            raise RoutingError(f"agent binding {role} is missing {missing[0]}")
        harness, model, effort = (value[key] for key in BINDING_KEYS)
        if harness not in AGENT_HARNESSES:
            raise RoutingError(f"agent binding {role} uses harness {harness!r}; "
                               f"Gazette launches only {', '.join(AGENT_HARNESSES)}")
        if not valid_model(model):
            raise RoutingError(f"agent binding {role}.model must be a single safe model name")
        if effort not in AGENT_EFFORTS:
            raise RoutingError(f"agent binding {role} uses unsupported effort {effort!r}")
        result[role] = Resolution(role, harness, model, effort)
    return result


def load_snapshot(path: Path | None = None) -> Snapshot:
    path = Path(path or BINDINGS)
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise RoutingError(f"agent bindings {path} cannot be read: {exc.strerror or exc}") from None
    return Snapshot(str(path), parse_bindings(data))


def verify_executables(snapshot: Snapshot, path: str | None) -> None:
    for resolution in snapshot.resolutions.values():
        if shutil.which(resolution.harness, path=path) is None:
            raise RoutingError(f"agent harness {resolution.harness} (role {resolution.role}) "
                               "is not an executable on PATH")


def launch_facts(role: str, task: str) -> dict:
    return {"role": role, "task": task}
```

Make sure no other module imports `Tier`, `parse_catalog` or `resolve_roles`. Check with `grep -rn "Tier\b\|parse_catalog\|resolve_roles" gazette tests`, which should find nothing.

- [ ] **Step 6: Remove `[agents]` from configuration**

In `gazette/config.py`:
- delete the `from .routing import AGENT_EFFORTS, AGENT_ROLES` import, the `AgentsConfig` dataclass, `Config.agents`, the `"agents"` entry in `_SHAPE`, `_OPTIONAL`, `_OPTIONAL_KEYS`, `DEFAULT_EFFORT` and `_agents`;
- delete the trailing `agents=...` argument in `load_config`'s `Config(...)`.

The section loop becomes:

```python
    for section, keys in _SHAPE.items():
        value = raw.get(section)
        if not isinstance(value, dict):
            raise ConfigError(f"missing [{section}] section")
        _reject_unknown(value, keys, section)
        missing = keys - set(value)
        if missing:
            raise ConfigError(f"missing configuration key {section}.{sorted(missing)[0]}")
```

Also remove `MappingProxyType` and `Mapping` if they become unused.

- [ ] **Step 7: Load the packaged bindings in the cycle**

In `gazette/cycle.py`, delete the `config.agents is None` check from `run_editorial_cycle`, and load with:

```python
        snapshot = snapshot or load_snapshot()
```

Change the launch call to:

```python
            agents.launch(snapshot.for_role(role), newsroom, directory, prompt,
                          facts=launch_facts(role, note), env=env)
```

In `gazette/agents.py`, the `launch` docstring's second paragraph describes the facts:

```python
    ``agent`` supplies the effective harness, model and effort.  ``facts`` (the
    stage's role and task) are saved with the exact argv in launch.json before
    the harness is released; they are requested settings, not evidence of the
    model a provider served.
```

- [ ] **Step 8: Run the full suite**

Run: `python3 -m unittest`
Expected: all tests pass. If a cycle test runs `run_editorial_cycle` outside `fake_harness` and fails on bindings, wrap that run with `use_bindings(write_bindings(self.root / "agents.toml"))`. Don't loosen any assertion.

- [ ] **Step 9: Commit**

```bash
git add -A gazette pyproject.toml tests
git commit -m "Bind each newsroom role to its model in Gazette's own agents.toml"
```

### Task 2: Operator documentation describes the role bindings

**Files:**
- Modify: `config/gazette.example.toml:14-24`
- Modify: `docs/operations.md:33-54`

- [ ] **Step 1: Example configuration**

Delete the comment line `# Required for \`gazette cycle\`: assign all five newsroom roles.`, the `[agents]` table and the `[agents.roles]` table, together with their blank separator, from `config/gazette.example.toml`. `[newsroom]` is followed directly by `[publication]`.

- [ ] **Step 2: Operations guide**

In `docs/operations.md`, make the path list read "absolute newsroom, profile, release-root and publication-command paths", without "catalog". Then replace the text from "Configure exactly these `[agents.roles]` keys:" through "Invalid roles, types, harnesses or effort fail explicitly." with:

```markdown
[`gazette/agents.toml`](../gazette/agents.toml) binds each newsroom role to a
harness, model and effort, and ships with the package. A model change is a
patch to that file. Before starting a cycle, Gazette reads the bindings and
checks that each bound harness is on PATH. An unreadable or invalid binding, or
a missing harness, fails before the cycle ID is claimed and leaves no newly
active cycle.
```

- [ ] **Step 3: Check for leftovers**

Run: `grep -rn "agents.roles\|\[agents\]\|catalog\|semantic tier" --include=*.md --include=*.toml --include=*.py . | grep -v docs/superpowers`
Expected: only the librarian "catalogue" example in `gazette/craft/editor.md`.

Run: `python3 -m unittest`
Expected: all tests pass.

- [ ] **Step 4: Commit**

```bash
git add config/gazette.example.toml docs/operations.md
git commit -m "Describe the role bindings to operators"
```

### Task 3: Project instructions carry WeForge Method's standing answers

This task runs once WeForge Method's final standing-answers text is available.

**Files:**
- Modify: `AGENTS.md` (the paragraph beginning "This project selects the WeForge Superpowers integration.")

- [ ] **Step 1: Replace the integration paragraph**

Replace that paragraph with the standing-answers block from WeForge Method's `AGENTS.md` on `main`, verbatim, starting at "This project develops with Superpowers" and ending with the last standing answer. Follow it with this paragraph:

```markdown
Run `python3 -m unittest` from the repository root. Deliver Radicle patches to
`main`.
```

Keep "Production reporting runs without development tools." as the file's final line.

- [ ] **Step 2: Verify and commit**

Run: `python3 -m unittest`
Expected: all tests pass.

```bash
git add AGENTS.md
git commit -m "Develop Gazette with WeForge Method's standing answers"
```
