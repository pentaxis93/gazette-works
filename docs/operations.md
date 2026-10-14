# Running the Gazette newsroom

Gazette runs one newspaper day at a time. The `gazette` binary observes its
configured Radicle seed, launches five newsroom roles and conditionally
delivers static releases to the public site. Editorial choices belong entirely
to those roles.

## Installed services

Gazette's Radicle identity lives in the rootless `gazette-node.service` Quadlet
on Babbie. Babbie Ops owns `recipes/gazette/`; use that recipe and its README for
preparation, startup and public-profile export. The node's persistent mount is
`/var/mnt/stores/gazette/radicle`, its alias is `Gazette`, and the reporting
runtime reads the public projection at
`/var/home/core/src/.gazette-radicle-public`. That projection contains no signing
key or node-control authority.

WeForge Ops owns the public VPS account, Caddy declaration, SELinux rules and
target-side publication command. The reporting runtime's restricted SSH alias
can inspect or conditionally activate releases in the one publication root its
shell fixes; it cannot choose another root, run arbitrary commands or forward
connections.

Inspect the target without changing it:

```sh
ssh gazette-publication gazette-publish inspect
```

Caddy serves the atomically selected `current` release. Keep the immutable
release directories intact.

## Install

Build and install the binary from a checkout:

```sh
cargo install --locked --path crates/gazette
```

The binary carries the charter, founding craft and skills, hand-over notes,
role and interview bindings, and stylesheet. Founding copies role craft and
skills into the newsroom's craft repository; a cycle uses its committed files
and needs no development checkout. It needs `git`, `rad`, `ssh` and each bound
harness on `PATH`.

## Configure and run

Copy [the example configuration](../config/gazette.example.toml) to an absolute
path. Supply the seed's URL and node ID, the full Gazette DID, absolute
`RAD_HOME` and newsroom paths, the public HTTPS origin and the SSH destination.
TOML paths do not expand `~`, and unknown tables or keys are refused. Gazette
verifies the configured DID and the alias `Gazette` through `rad self --did`
and `rad self --alias`, without reading private-key bytes.

[`gazette/agents.toml`](../gazette/agents.toml) binds each newsroom role and the
interview's answering agent to a harness, model and effort, and is compiled into
the binary. Its `[interview]` binding selects `codex`, `gpt-6-astra` and `high`.
Model choice belongs to that file, not to the configuration; changing a binding
requires a build. The order of the day is compiled in the same way, from
[`crates/gazette/rules/day.grl`](../crates/gazette/rules/day.grl). Before starting
a cycle, Gazette validates those rules and checks the identity and that every
bound harness, including the interview's, is on `PATH`. A failed check prevents
a cycle from starting.

Run a cycle:

```sh
gazette cycle --config /absolute/path/gazette.toml --cycle 2026-10-01
```

A cycle ID uses letters, digits, `.`, `_` and `-`, and begins with a letter or
digit. `gazette cycle` exits 0 when the cycle completes or was already
complete, and 1 when its delivery is pending, uncertain, blocked or in flight.
A refused input or failed step prints `gazette:` and the reason, and exits 2.
Running the same cycle again resumes it. When a step fails after activation was
sent, such as when the target cannot be inspected, delivery stays recorded as
pending and the cycle exits 2; running it again reconciles the delivery.

Inspect current or completed state:

```sh
gazette inspect --config /absolute/path/gazette.toml
gazette inspect --config /absolute/path/gazette.toml --cycle 2026-10-01
```

The record's active cycle lists, under `done`, what each completed piece of
work produced.

See why the day is where it is:

```sh
gazette decide --config /absolute/path/gazette.toml
gazette decide --config /absolute/path/gazette.toml --work finish-2
```

`gazette decide` prints the facts Gazette observes, the work the rules propose
from them, the rules that fired, the saved role and the recorded delivery. With
`--work` it adds each rule that proposes that work and what every comparison
in it read. It takes no lock and changes nothing, so it can run beside a
cycle. The [controller](gazette-controller.md#inspecting-a-decision) describes
its output.

## Exercises

`gazette exercise` runs a story meeting on a directory containing `pitches/*.md`
and `recommendation.md`. The [desk exercise](../gazette/exercises/desk/README.md)
offers three hypothetical stories: a library release, missing builds and a
transfer of control. From a development checkout's root, choose a fresh output
directory:

```sh
gazette exercise --exercise gazette/exercises/desk --output /tmp/gazette-desk-exercise
```

The command uses the editor binding, founding editor craft and skills compiled
into the installed binary. Rebuild it to assess changes to that guidance. The
bound harness must be installed and ready to run. The output keeps `meeting.md`
and `decision.json` beside the invocation files. Command success establishes a
usable hand-over; read the meeting's front page and reasoning to judge the
journalism. Exercises run in development, outside production reporting.

## The newsroom

A newsroom is a directory marked by `newsroom.json`, which names its format,
`gazette-newsroom/1`. The first `gazette cycle` founds a newsroom at a
configured path that does not exist or is an empty directory, after checking
that the seed reports the configured node ID. Founding builds the newsroom
beside its path and renames it into place, so a newsroom is complete or absent.
Any other directory without the marker, or with another format, is refused;
configure a new newsroom path instead.

A newsroom's first delivery requires an empty publication target. Before a
fresh newsroom's first cycle, empty the target's `current` link and its
releases with the account that owns the target.

Every command that changes the newsroom holds `.gazette.lock`. A second command
fails at once while the lock is held.

## Corrections and the next day

Notices issued by the reader's editor are pending under `corrections/`. At the
start of the next cycle, before observation, the editor receives each notice,
the current published article and that article's held sources. The editor returns
a corrected article and public notice. There is no reporter send-back in a
correction. If the story cannot stand, the page says so.

Gazette renders and conditionally delivers the correction at the existing story
URL in a new immutable release. It records the notice resolved only after HTTPS
readback. Any unresolved correction prevents new reporting. The original release,
article and source captures remain available in the newsroom.

## Interruption and recovery

`record.json` is replaced atomically under the newsroom lock. It stores what
each completed piece of work produced. Running a cycle again observes those
outcomes and proposes the work that is eligible from them, so a restart enters
the day where every other pass does. Work whose outcome was not recorded is
proposed again: an accepted hand-over is returned without another launch, and
its effects are applied again.

Before launch, Gazette saves a role's concrete inputs, prompt, invocation
directory and argv; the harness runs only after its process ID, process group
and start token are saved. A restart behaves as follows:

- a live saved process prevents a duplicate launch;
- a settled, successful process with a usable hand-over is accepted once;
- an invocation that died without exit facts, or that Gazette itself stopped,
  is rerun from the same saved inputs in a fresh attempt directory, and an
  attempt that was a repair stays the repair;
- a mechanically unusable return receives one repair attempt;
- a second unusable return, including a render failure, holds the cycle for
  reader's-editor review;
- a correction that reaches that hold remains pending and is retried before the
  next observation;
- a reader's-editor failure is retained as a diagnostic, while the cycle outcome
  stands and craft remains at its earlier committed `HEAD`.

SIGTERM or SIGINT to `gazette cycle` terminates the running role's process
group, records its exit facts and exits 2. The controller also checks for a
signal after observing and evaluating, immediately before dispatch; a
signalled pass dispatches nothing. Run the cycle again to resume it.

A cycle also exits 2, and launches nothing, when a recorded outcome no longer
holds together: a file it names is missing, an outcome lacks the outcome it
was made from, or an approved candidate's bytes changed after its approval.
The message names the outcome. Restore the file and run the cycle again, or
abandon the cycle. Once the cycle's delivery is recorded, or waiting to be
recorded, or the reader's editor has started, abandonment is refused and
restoring the file is the way forward.

Delivery recovery is separate from agent recovery. A local candidate, release
and intent all exist before activation. If activation's reply is lost, rerun the
same cycle. Gazette inspects the target and, if the intended release is current,
performs HTTPS readback and writes the receipt without uploading again. Do not
delete an unresolved candidate, release, intent or working folder.

An unexpected target `current`, a readback mismatch or a second unverifiable
readback blocks delivery. The cycle cannot be abandoned while that status is
recorded. After the public bytes are repaired, rerunning the same cycle
re-inspects and reads back the selected release without another activation.
Examine the retained intent, local release, target inspection and public bytes
before changing external state.

## Abandonment

Abandon an active cycle only when it has no live role, no unresolved delivery
and no delivery still waiting to be recorded in the cycle. Run the cycle again
to finish recording a verified delivery before trying to abandon it:

```sh
gazette abandon \
  --config /absolute/path/gazette.toml \
  --cycle 2026-10-01 \
  --reason "The observation is incomplete."
```

Gazette records the abandoned cycle with its reason under `cycles/`, removes the
working folder and leaves the newsroom idle. No role runs: nothing reached a
reader, and there is no page or decision for the reader's editor to review.
Abandonment is refused once the reader's editor has started.

## Retention

Retain:

- `newsroom.json`, the format marker;
- `craft/`, the Git repository containing the five role files and `skills/<name>/SKILL.md`;
- current beat prose in `beats/`;
- bare repositories in `sources/`, observation manifests in `baselines/`, and
  captured source bytes in `evidence/`;
- `coverage.json`, and notices and resolutions in `corrections/`;
- every publication candidate, immutable release, delivery intent and receipt
  under `publications/`;
- completed `cycles/<id>.json` results.

The active `work/<cycle>/` directory contains pitches, reporting, drafts,
findings, notes, interview transcripts, role logs, previews and the reader's
editor's `critique.md`.
The folder is removed after learning and corrections have been applied, or a
review failure diagnostic has been retained, and the completed cycle record is
durable. A restart may remove a leftover working folder for an already completed
cycle.

The [learning model](gazette-newsroom-design.md#how-the-paper-learns) explains
how the reader's editor revises craft and skills.

Source growth is not garbage-collected. Measure it before introducing an index
or retention policy.

## Upgrades

The charter, hand-over notes and role and interview bindings come from the
installed binary; the charter is supplied on every role launch and stays in
the binary. Founding copies the five craft files and founding skills into the
newsroom's craft repository. Upgrading Gazette preserves that repository and
its learned guidance. Reconcile changes to founding guidance deliberately in
a commit to the craft repository. Assess founding craft on a fresh newsroom.

For a newsroom founded without skills, copy the founding `gazette/skills/`
directory from the checkout used to build the installed binary into the
newsroom's `craft/skills/`. Commit those skill files in one reconciliation
commit, preserving the learned role files. Role prompts list skills from the
craft repository's committed `HEAD`; upgrading the binary alone leaves a
repository without skills with an empty listing.

Delivered story pages keep their addresses and rendered bytes as releases carry
them forward. Retained article JSON accepts an `uncertainty` string and keeps
its text for corrections. The correction editor receives the published article
and that text as `earlier uncertainty`. The hand-over directs it to put a
qualification that changes a claim's meaning beside the claim, once, in plain
words, whether or not the notice concerns it, and drop the rest. The corrected
article uses exactly `title`, `standfirst`, `body` and `disclosure`, as do
writer and finishing hand-overs. A writing return with an `uncertainty` field
receives mechanical repair.

Finish or abandon active work before upgrading or rolling back. An idle
newsroom's record is the same bytes under either version. A record that holds
an active cycle belongs to the version that saved it: a version that orders the
day by rules refuses an active cycle that carries a `stage`, and a version that
keeps a `stage` refuses one that carries `done`.

## Delivery invariants

The target must be initialized. The first activation expects no current release
and an empty release inventory; later activation names the last verified
predecessor. Release directories are immutable, activation is conditional, and
a successful command exit is never a substitute for HTTPS readback of the
manifest, article, story and sources pages, homepage, feed, stylesheet and
assets. Each story page carries its publication date, set in UTC when the
story's release is first prepared and kept through corrections. The homepage
and `feed.json` list stories newest first, with URL order breaking same-day ties. `feed.json` gives
each story's title, standfirst, absolute URL and `published` date; later fields
are added, never renamed or removed. Each release carries the previous release's
`feed.json` forward as its story index. Corrections carry forward every
unrelated page and replace only their named story.
