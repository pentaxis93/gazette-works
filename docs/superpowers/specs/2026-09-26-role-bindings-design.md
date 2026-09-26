# Gazette's role bindings

## Purpose

Gazette's five newsroom roles run on models that Gazette itself chooses. At the
moment each role names a tier in WeForge Method's shared catalog
(`~/.config/weforge/agent-types.toml`). That catalog is being replaced, and
Babbie's next Method delivery deletes it. Gazette needs its own record of which
harness, model and effort each role runs on, so that cycles keep running after
the deletion.

Gazette's only selection policy is its roles. A tier vocabulary that nothing
but Gazette's own role map selects would just be a second name for each
role. So the binding is keyed by role and sits in the repository, with the
charter and craft: the model a reporter writes with is a product decision, and
it is reviewed like one.

This change also adopts WeForge Method's upstream conformance (issue d41b75d).

## Design

### Bindings file

`gazette/agents.toml` ships as package data, next to `charter.md` and the craft.
It has one table per role, and each table has exactly `harness`, `model` and
`effort`:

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

These are the bindings the newsroom runs on today: `advanced` resolves to
`gpt-6-astra` on Codex, `general` to `claude-opus-5-5` on Claude, and every role
runs at the configured effort, `high`. The file carries no format version,
because it always ships with the parser that reads it.
`pyproject.toml` adds `agents.toml` to the package data.

### Routing

`gazette/routing.py` parses the bindings strictly:
- the file is valid UTF-8 TOML;
- it has exactly the five roles in `AGENT_ROLES`;
- each role has exactly `harness`, `model` and `effort`;
- `harness` is in `AGENT_HARNESSES`, `effort` is in `AGENT_EFFORTS`, and the
  model passes `valid_model`.

Any violation raises `RoutingError` and names the offending key.

`load_snapshot` reads the packaged file by default and accepts a path, which the
tests use. `Resolution` keeps the role, harness, model and effort.
`semantic_type` and `effort_source` no longer exist. `Snapshot` records the path
it was read from. `launch_facts` records the role and the task. The harness,
model and effort are already in the argv saved in `launch.json`. The docstring
of `agents.launch` describes those facts.

`verify_executables` is unchanged.

### Configuration

`gazette/config.py` drops the `[agents]` section, `AgentsConfig` and
`Config.agents`. The configuration is strict, so a file that still has
`[agents]` is refused as an unknown table. `gazette cycle` needs no agent
configuration: `run_editorial_cycle` loads the packaged snapshot when the caller
passes none. A missing or invalid bindings file, or a harness that isn't on
PATH, still fails before a cycle ID is claimed.

### Documentation

- `config/gazette.example.toml` loses its `[agents]` tables.
- In `docs/operations.md`, the paragraphs about configuring `[agents.roles]` and
  catalog resolution become a short statement:
  - `gazette/agents.toml` binds each role to a harness, model and effort;
  - a model change is a patch to that file;
  - before a cycle claims its ID, Gazette checks that each bound harness is on
    PATH.
- The newsroom and newspaper designs don't mention the catalog. Any other
  mention found in maintained text is updated to match.

### Upstream conformance (d41b75d)

- `AGENTS.md` replaces the paragraph that selects `weforge-superpowers` with
  WeForge Method's standing answers, taken verbatim from Method's `AGENTS.md` on
  `main` when this change is finished. It keeps the unit-test command and
  "Deliver Radicle patches to `main`", which is Gazette's delivery procedure.
- `docs/gazette-design.md` and `docs/gazette-newsroom-design.md` stay where they
  are. They describe the current product, and the README and roadmap link to
  them as such. Only a document that records a piece of work would move to
  `docs/superpowers/specs/`.

## Testing

- The routing tests cover:
  - the shipped `gazette/agents.toml` resolves to the five bindings above;
  - a missing role, an extra role, a missing or unknown key, an unsupported
    harness or effort, an unsafe model name and invalid TOML each raise
    `RoutingError`;
  - launch facts carry the role and task.
- The configuration tests cover:
  - a configuration without `[agents]` loads;
  - a configuration with `[agents]` is refused as an unknown table.
- The cycle tests and fixtures (`tests/support/catalog.py` and its users) write
  a bindings file and pass its path in place of the catalog they write today.
- `python3 -m unittest` passes from the repository root.

## Delivery

Delivery is merging to `main`. Once Gazette's `main` no longer reads
`~/.config/weforge/agent-types.toml`, Babbie's `host method` may delete that
file (WeForge Method `docs/delivery.md`).
