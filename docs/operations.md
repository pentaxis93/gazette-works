# Running the public test newspaper

Gazette runs one commission at a time. Configuration supplies its territory,
identity and delivery destination; its agents choose the question, investigate,
write, challenge and decide whether the story merits publication. The current
site is <https://gazette.weforge.build>. Investigation and writing may repeat
through explicit requests before challenge, without a round cap or promise of
publication. After challenge, needed substantive repair leads to a hold for a
later explicit cycle; a held story is not automatically retried.

## Installed services

Gazette's Radicle identity lives in its own rootless `gazette-node.service` Quadlet
on Babbie. Babbie Ops owns `recipes/gazette/`; use that recipe and its README for
preparation, startup and public-profile export. The node's only persistent mount
is `/var/mnt/stores/gazette/radicle`. Its alias is `Gazette`, and its DID is
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`.

The reporting runtime can verify that identity using
`/var/home/core/src/.gazette-radicle-public`, which contains only `config.json`
and `keys/radicle.pub`. It has no signing key or node-control authority.
Future publication-repository authorship must use Gazette's own node; that capability
remains future work.

WeForge Ops owns the public VPS account, Caddy declaration, SELinux rules and
`/usr/local/libexec/weforge-seed/gazette-publish`. Follow its `host/gazette/`
runbook and `host/radicle/install-tooling`; do not edit the generated live
configuration. DNS points `gazette.weforge.build` to `162.19.220.109`.
The reporting runtime's `gazette-publication` SSH alias uses a dedicated restricted key.
It can inspect or conditionally activate releases under `/var/www/gazette`.
It cannot run arbitrary commands or forward connections.

Inspect without changing the target:

```sh
ssh gazette-publication /usr/local/libexec/weforge-seed/gazette-publish inspect --root /var/www/gazette
```

Caddy serves the atomically selected `current` release. No story is served before
that pointer exists. Keep the fixed-root wrapper and immutable releases intact;
a failed or uncertain client readback requires inspection of saved intent and
target state before another activation.

## Run and retain a trial

Copy [the example configuration](../config/gazette.example.toml) to an absolute
configuration path. Supply the full `did:key:…` value. Under `[agents]`, set
`catalog` to `/var/lib/orca/.config/weforge/agent-types.toml` inside the Orca
controller. Babbie installs it from Method's `config/agent-types.toml`; its
host-side placement is
`/var/mnt/stores/orca/controller-profile/.config/weforge/agent-types.toml`.
Gazette requires an absolute path visible to its runtime; TOML paths do not expand
`~`.
Assign every `[agents.stages]` key: `commission`, `investigate`, `write`,
`challenge` and `edit`. Commissioning keeps the internal stage/file name `select`.
The example uses `advanced` for commissioning and writing, `general` for the rest.
`effort` defaults to `high`; a catalog type's fixed effort takes precedence.

All five assignments must resolve, and their Codex or Claude executables must be
on `PATH`, before new work is admitted or a newsroom created or imported.
Gazette refuses invalid assigned settings without substituting models or harnesses.
It snapshots the catalog once per command that may launch stages and retains the
bytes under `catalogs/<sha256>.toml`. Each invocation's `launch.json` records that
snapshot, semantic type, effective settings, effort source, exact argv and assignment
digest. These are requested settings, not proof of the model served. Pending
invocations recover from saved facts before the current catalog is loaded; later
commands use catalog changes for new launches. See the
[routing design](gazette-agent-routing-design.md) for the catalog boundary.

The old `[agent]` table is a migration error, including alongside `[agents]`.
Replace it with the catalog path, effort choice and all five stage types; one old
concrete model is not automatically mapped to them. The retired `[run]` table is
also unsupported. Omitting `[agents]` enables observation-only operation.

Use a fresh newsroom when installed runtime or practice files change: the
coordinator refuses incompatible files. Unfinished contract-2/3 or unversioned
work, including a legacy `observed` record, must finish with the release that
started it (`19b8cd8` or earlier for the last four-stage release). The new release
never treats an old `report` return as investigation or writing. Continue the
settled source into a fresh configured destination with
`cycle --continue-from /absolute/path/previous-newsroom`. This command imports and
immediately proceeds into the requested cycle. The import preserves reporting history and verified delivery, archives old execution
state, and gives the new newsroom fresh authority. It refuses unresolved ownership,
stops and pending, uncertain or approved-but-undelivered publication. Resolve those
conditions in the source first. Keep earlier newsrooms and their Git/source objects.

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle TRIAL_ID
python3 -m gazette inspect --config /absolute/path/gazette.toml --cycle TRIAL_ID
```

An approved exact article proceeds to delivery in the same cycle. A hold or decline
ends editorial work without publication. Repeating a completed cycle checks its
saved delivery; it does not commission a new article. A blocked stage names its
invocation directory and reason. Inspect the prompt, launch argv, logs and
outcome retained there before changing state. A cycle refuses to start while a
saved invocation's agent is still running.

Preserve each trial's baseline, source objects, installed practices and runtime,
all article/dossier revisions, challenge, decisions, intent, release, receipt,
invocation directories, catalog snapshots and the Gazette release used. Preserve
writing requests, investigation responses and the retained-evidence inventory too.
Earlier newsrooms may also contain legacy Run records. Record source-head differences between trials separately from
software changes. Keep these operational artifacts independently of the software
repository so a later investigation can recover the reporting basis.

This site is a public test newspaper. A single successful cycle does not establish
continuous observation, scheduling, edition composition or daily-newspaper readiness.
