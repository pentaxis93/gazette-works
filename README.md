# Gazette

Gazette is an autonomous newspaper. This first implementation captures a
recoverable source baseline; it deliberately does not yet run editorial stages
or publish.

## Setup and source baseline

Copy `config/gazette.example.toml` to an operator-owned path and replace all
placeholders. All configured paths are absolute. Create a dedicated Gazette
Radicle profile/node before running a cycle (for example with Radicle's `rad
auth` workflow), configure its node separately from other nodes, and set its
alias to `Gazette`. Gazette runs `rad self --did` and `rad self --alias` with
the configured `RAD_HOME`; it refuses a missing profile, a different key, or a
different alias. It never reads or records private-key bytes.

The configured Run distribution is checked only for existence and executability
in Task 1. It is not invoked. The example uses the accepted pinned absolute
path, not an ambient `weforge-run` command.

Run an observation-only partial cycle:

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle 20260920-1
```

It exits with status 4 after saving or reusing a baseline and explicitly reports
that editorial stages remain unimplemented. A repeated cycle ID reuses its saved
baseline. An unfinished record, effective stop, unresolved Run ownership, or
unresolved publication refuses a different cycle ID.

Inspect saved state without using the network:

```sh
python3 -m gazette inspect --config /absolute/path/gazette.toml --cycle 20260920-1
```

The isolated newsroom is a Git checkout containing exactly one owning
`record.json`. Its revision increases on replacement; writes create immutable
evidence blobs first and atomically replace the record after checking the old
revision. `record.json` holds the active cycle/story, stage, Run/stop and
publication association, baseline/brief/dossier references, editorial outcome,
delivery reference, and each cycle's state. `evidence/<sha256>` is exact response
bytes; `baselines/<sha256>.json` maps those bytes to URLs, timing, response
statuses, source membership, fetch outcomes, observed heads, commit/authorship
dates, and explicit coverage gaps. Bare source repositories live in
`sources/<rid>/`; `briefs/`, `stories/`, and `publications/` are reserved for
later tasks.
