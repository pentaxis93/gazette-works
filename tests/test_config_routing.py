from __future__ import annotations

import tempfile
from pathlib import Path
import unittest

from gazette.config import ConfigError, load_config
from gazette.routing import RoutingError, load_snapshot, parse_catalog, resolve_roles
from tests.support.catalog import ROLES, agents_config, catalog_text, write_catalog


class ConfigRoutingTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(); self.root = Path(self.temporary.name)
        for name in ("rad", "newsroom", "release"): (self.root / name).mkdir()

    def tearDown(self): self.temporary.cleanup()

    def text(self, agents: str) -> str:
        return f'''[seed]
base_url="https://seed.invalid"
node_id="node"
[identity]
rad_home="{self.root / 'rad'}"
public_key="key"
alias="Gazette"
[newsroom]
path="{self.root / 'newsroom'}"
{agents}
[publication]
public_base_url="https://gazette.invalid"
ssh_destination="host"
release_root="{self.root / 'release'}"
publish_operation="/op"
'''

    def write(self, text):
        path = self.root / "gazette.toml"; path.write_text(text); return path

    def test_loads_exact_five_roles(self):
        catalog = write_catalog(self.root / "catalog.toml")
        roles = "\n".join(f'{key}="{value}"' for key, value in ROLES.items())
        config = load_config(self.write(self.text(
            f'[agents]\ncatalog="{catalog}"\neffort="high"\n[agents.roles]\n{roles}')))
        self.assertEqual(set(config.agents.roles), set(ROLES))

    def test_unknown_agent_tables_are_rejected(self):
        for table, config in (
            ("agent", '[agent]\ncatalog="/x"'),
            ("agents.stages", '[agents]\ncatalog="/x"\n[agents.stages]\nfind="advanced"'),
        ):
            table_pattern = table.replace(".", "[.]")
            with self.subTest(table=table), self.assertRaisesRegex(
                    ConfigError, rf"unknown configuration table \[{table_pattern}]"):
                load_config(self.write(self.text(config)))

    def test_missing_role_is_rejected(self):
        catalog = write_catalog(self.root / "catalog.toml")
        roles = "\n".join(f'{key}="{value}"' for key, value in ROLES.items() if key != "standards")
        with self.assertRaisesRegex(ConfigError, "standards"):
            load_config(self.write(self.text(f'[agents]\ncatalog="{catalog}"\n[agents.roles]\n{roles}')))

    def test_unknown_role_is_rejected(self):
        catalog = write_catalog(self.root / "catalog.toml")
        roles = "\n".join(f'{key}="{value}"' for key, value in ROLES.items()) + '\ncopydesk="general"'
        with self.assertRaisesRegex(ConfigError, "copydesk"):
            load_config(self.write(self.text(f'[agents]\ncatalog="{catalog}"\n[agents.roles]\n{roles}')))

    def test_catalog_fixed_effort_wins(self):
        catalog = write_catalog(self.root / "catalog.toml")
        agents = agents_config(catalog, roles={**ROLES, "standards": "long_running"}, effort="low")
        resolution = load_snapshot(agents).for_role("standards")
        self.assertEqual((resolution.effort, resolution.effort_source), ("high", "catalog"))

    def test_configured_effort_fills_unfixed_tier(self):
        catalog = write_catalog(self.root / "catalog.toml")
        resolution = load_snapshot(agents_config(catalog, effort="xhigh")).for_role("reporter")
        self.assertEqual((resolution.effort, resolution.effort_source), ("xhigh", "agents-default"))

    def test_unknown_catalog_type_never_substitutes(self):
        catalog = write_catalog(self.root / "catalog.toml")
        agents = agents_config(catalog, roles={**ROLES, "writer": "absent"})
        with self.assertRaisesRegex(RoutingError, "absent"):
            load_snapshot(agents)

    def test_catalog_rejects_unsafe_model(self):
        value = catalog_text().replace('model = "fixture-sol"', 'model = "--bad value"')
        with self.assertRaisesRegex(RoutingError, "safe model"):
            parse_catalog(value.encode())

    def test_catalog_requires_supported_version(self):
        with self.assertRaisesRegex(RoutingError, "not supported"):
            parse_catalog(catalog_text(version=2).encode())

    def test_publication_url_accepts_only_origin_root(self):
        root = load_config(self.write(self.text("").replace(
            'public_base_url="https://gazette.invalid"',
            'public_base_url="https://gazette.invalid/"',
        )))
        self.assertEqual(root.publication.public_base_url, "https://gazette.invalid")
        nested = self.text("").replace(
            'public_base_url="https://gazette.invalid"',
            'public_base_url="https://gazette.invalid/gazette"',
        )
        with self.assertRaisesRegex(ConfigError, "root"):
            load_config(self.write(nested))


if __name__ == "__main__": unittest.main()
