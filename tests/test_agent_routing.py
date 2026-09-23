"""Semantic agent catalog parsing, stage resolution and the strict [agents] configuration."""

from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

from gazette.config import ConfigError, load_config
from gazette.routing import RoutingError, load_snapshot, parse_catalog, resolve_stages
from tests.support.catalog import STAGES, TIERS, agents_config, catalog_text, write_catalog


BASE = '''[seed]
base_url = "https://seed.example.invalid"
node_id = "z6fixture"
[identity]
rad_home = "/srv/rad"
public_key = "z6fixture"
alias = "Gazette"
[newsroom]
path = "/srv/newsroom"
[publication]
public_base_url = "https://gazette.example.invalid"
ssh_destination = "fixture-target"
release_root = "/srv/release"
publish_operation = "/srv/publish"
'''

AGENTS = '''[agents]
catalog = "/srv/agent-types.toml"
effort = "medium"
[agents.stages]
find = "advanced"
commission = "general"
investigate = "general"
write = "advanced"
challenge = "general"
edit = "general"
'''


class CatalogTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_catalog_preserves_literal_models_and_fixed_effort(self):
        tiers = parse_catalog(catalog_text().encode())
        self.assertEqual(set(tiers), set(TIERS))
        self.assertEqual(tiers["long_running"].model, "claude-fixture[1m]")
        self.assertEqual(tiers["long_running"].effort, "high")
        self.assertIsNone(tiers["general"].effort)

    def test_invalid_catalogs_are_refused(self):
        valid = catalog_text()
        cases = {
            "not valid TOML": b"format_version = 1\n[tiers",
            "not valid TOML ": b"\xff\xfe",
            "format_version must be an integer": valid.replace("format_version = 1", "format_version = true").encode(),
            "format_version 2 is not supported": valid.replace("format_version = 1", "format_version = 2").encode(),
            "unknown key default_tier": (valid + '\ndefault_tier = "general"\n').encode(),
            "nonempty \\[tiers\\]": b"format_version = 1\n",
            "type names": valid.replace("[tiers.general]", "[tiers.General]").encode(),
            "unknown key launch": valid.replace('model = "fixture-sol"', 'model = "fixture-sol"\nlaunch = "x"').encode(),
            "missing model": valid.replace('model = "fixture-sol"\n', "").encode(),
            "description must be nonblank": valid.replace('description = "Fixture capability general."',
                                                          'description = " "').encode(),
            "single safe model": valid.replace('model = "fixture-sol"', 'model = "--danger"').encode(),
            "single safe model ": valid.replace('model = "fixture-sol"', 'model = "two words"').encode(),
            "must be a table": b"format_version = 1\ntiers = { general = 1 }\n",
        }
        for message, data in cases.items():
            with self.subTest(case=message), self.assertRaisesRegex(RoutingError, message.strip()):
                parse_catalog(data)

    def test_resolution_uses_catalog_effort_first_and_fails_without_substitution(self):
        tiers = parse_catalog(catalog_text().encode())
        resolved = resolve_stages(tiers, agents_config(self.root / "c", effort="low",
                                                       stages=dict(STAGES, write="long_running")))
        self.assertEqual((resolved["write"].harness, resolved["write"].model, resolved["write"].effort,
                          resolved["write"].effort_source), ("claude", "claude-fixture[1m]", "high", "catalog"))
        self.assertEqual((resolved["commission"].semantic_type, resolved["commission"].effort,
                          resolved["commission"].effort_source), ("general", "low", "agents-default"))
        with self.assertRaisesRegex(RoutingError, "agents.stages.edit names 'expert'"):
            resolve_stages(tiers, agents_config(self.root / "c", stages=dict(STAGES, edit="expert")))
        unusual = parse_catalog(catalog_text(dict(TIERS, general=("gemini", "g-1", None),
                                                  advanced=("codex", "a-1", "maximal"))).encode())
        with self.assertRaisesRegex(RoutingError, "harness 'gemini'"):
            resolve_stages(unusual, agents_config(self.root / "c", stages={key: "general" for key in STAGES}))
        with self.assertRaisesRegex(RoutingError, "fixes effort 'maximal'"):
            resolve_stages(unusual, agents_config(self.root / "c", stages={key: "advanced" for key in STAGES}))
        # Types Gazette does not assign may use settings only other consumers launch.
        resolve_stages(unusual, agents_config(self.root / "c", stages={key: "focused" for key in STAGES}))

    def test_snapshot_hashes_exactly_the_bytes_it_parsed(self):
        path = write_catalog(self.root / "agent-types.toml")
        snapshot = load_snapshot(agents_config(path))
        self.assertEqual(snapshot.sha256, hashlib.sha256(path.read_bytes()).hexdigest())
        self.assertEqual(snapshot.data, path.read_bytes())
        self.assertEqual(snapshot.snapshot_ref, f"catalogs/{snapshot.sha256}.toml")
        self.assertEqual(snapshot.for_stage("find").stage_key, "find")
        self.assertEqual(snapshot.for_stage("commission").stage_key, "commission")
        path.unlink()
        with self.assertRaisesRegex(RoutingError, "cannot be read"):
            load_snapshot(agents_config(path))


class AgentsConfigurationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = Path(self.temp.name) / "gazette.toml"

    def tearDown(self):
        self.temp.cleanup()

    def load(self, extra: str):
        self.path.write_text(BASE + extra, encoding="utf-8")
        return load_config(self.path)

    def test_agents_section_is_strict_and_complete(self):
        config = self.load(AGENTS)
        self.assertEqual(config.agents.catalog, Path("/srv/agent-types.toml"))
        self.assertEqual(config.agents.effort, "medium")
        self.assertEqual(dict(config.agents.stages), STAGES)
        self.assertEqual(self.load(AGENTS.replace('effort = "medium"\n', "")).agents.effort, "high")
        self.assertIsNone(self.load("").agents)

    def test_invalid_agents_sections_are_refused(self):
        cases = {
            "agents.catalog must be an absolute path": AGENTS.replace("/srv/agent-types.toml", "agent-types.toml"),
            "agents.effort must be one of": AGENTS.replace('"medium"', '"maximal"'),
            "missing configuration key agents.stages.edit": AGENTS.replace('edit = "general"\n', ""),
            "unknown configuration key agents.stages.report": AGENTS + 'report = "general"\n',
            "unknown configuration key agents.stages.select": AGENTS.replace("commission =", "select ="),
            "agents.stages.write must name an agent type": AGENTS.replace('write = "advanced"', 'write = " "'),
            "missing configuration key agents.stages": AGENTS.split("[agents.stages]")[0],
            "unknown configuration key agents.model": AGENTS.replace("[agents.stages]", 'model = "m"\n[agents.stages]'),
        }
        for message, text in cases.items():
            with self.subTest(case=message), self.assertRaisesRegex(ConfigError, message):
                self.load(text)

    def test_legacy_agent_table_is_refused_with_a_migration_diagnostic(self):
        legacy = '[agent]\nharness = "codex"\nmodel = "gpt-6-astra"\neffort = "high"\n'
        for text in (legacy, legacy + AGENTS):
            with self.subTest(both="[agents]" in text), self.assertRaises(ConfigError) as caught:
                self.load(text)
            message = str(caught.exception)
            self.assertIn("[agent] is no longer supported", message)
            for word in ("catalog", "find, commission, investigate, write, challenge and edit"):
                self.assertIn(word, message)
        with self.assertRaisesRegex(ConfigError, "may not be combined"):
            self.load(legacy + AGENTS)


if __name__ == "__main__":
    unittest.main()
