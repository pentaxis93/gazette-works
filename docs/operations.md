# Running the public test newspaper

Gazette runs one finite commission at a time. The operator supplies its territory,
identity and delivery destination; Gazette chooses the question and decides whether
to publish. The current site is <https://gazette.weforge.build>. Read
[the work record](roadmap.md) before starting another trial: reader review separates
reporting rounds, and a held story is not permission to keep trying until one passes.

## Installed services

Gazette's Radicle identity lives in its own rootless `gazette-node.service` Quadlet
on Babbie. Babbie Ops owns `recipes/gazette/`; use that recipe and its README for
preparation, startup and public-profile export. The node's only persistent mount
is `/var/mnt/stores/gazette/radicle`. Its alias is `Gazette`, and its DID is
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`.

The reporting operator can verify that identity using
`/var/home/core/src/.gazette-radicle-public`, which contains only `config.json`
and `keys/radicle.pub`. It has no signing key or node-control authority.
Future publication-repository authorship must use Gazette's own node; that design
is deferred until the first-story review.

WeForge Ops owns the public VPS account, Caddy declaration, SELinux rules and
`/usr/local/libexec/weforge-seed/gazette-publish`. Follow its `host/gazette/`
runbook and `host/radicle/install-tooling`; do not edit the generated live
configuration. DNS points `gazette.weforge.build` to `162.19.220.109`.
The operator's `gazette-publication` SSH alias uses a dedicated restricted key.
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

Copy [the example configuration](../config/gazette.example.toml) to an
operator-owned absolute path. Supply the full `did:key:…` value and the
`[agent]` harness, model and effort; the harness must be an executable on the
operator's `PATH`. Gazette rejects earlier configurations with a `[run]`
section; replace it with `[agent]`. Use a fresh newsroom when runtime or
practice files change: the coordinator deliberately refuses incompatible files
in an existing newsroom. Continue a settled source newsroom into the new configured
destination with `cycle --continue-from /absolute/path/previous-newsroom`. The
import preserves reporting history and verified delivery, archives old execution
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

The first live trial's configuration and evidence are under
`/var/lib/orca/.local/state/gazette-trials/20260920-1/`; its newsroom is the
`newsroom/` child. Preserve the baseline, source objects, installed practices and
runtime, all article/dossier revisions, challenge, decisions, intent, release,
receipt, invocation directories (Run records for trials before GAZ-6) and
software bundle. Record source-head differences between
trials separately from software changes. The
[trial evidence index](superpowers/evidence/GAZ-1-public-trial.md) links the
operational checks and editorial outcome. These retained artifacts are independent
of the software repository's rewritten history.

This site is a public test newspaper. A single successful cycle does not establish
continuous observation, scheduling, edition composition or daily-newspaper readiness.
