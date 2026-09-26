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
