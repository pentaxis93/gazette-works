# Running the Gazette newsroom

`gazette day` runs one dated newspaper day. It collects the seed and public
site, launches the six newsroom roles in order and delivers a static edition.
The newsroom keeps its sources, notebook and craft between days.

## Install

Build and install from a checkout:

```sh
cargo install --locked --path crates/gazette
```

The binary carries the charter, founding reader page and skills, the
hand-over tools it serves to each shift, harness bindings, stylesheet and
fonts. An installed newsroom needs `git`, `rad`, `ssh` and every bound harness
on `PATH`. Production reporting runs without a development checkout or
development tools.

[`gazette/agents.toml`](../gazette/agents.toml) binds each role and the interview
agent to a harness, model and effort. A binding change requires rebuilding
the binary. Agents reach providers through the installed `claude` and `codex`
harnesses, launched through the agent gate.

## Configure and run

Copy [the example configuration](../config/gazette.example.toml) and fill in
these values:

| Table | Key | Value |
| --- | --- | --- |
| `seed` | `base_url` | The seed's HTTP or HTTPS base URL. |
| `seed` | `node_id` | The expected seed node ID. |
| `seed` | `site_url` | Required HTTP or HTTPS base URL for public pages and `/stats.json`. |
| `identity` | `rad_home` | Absolute path to Gazette's Radicle home. |
| `identity` | `public_key` | Gazette's full DID. |
| `identity` | `alias` | `Gazette`. |
| `newsroom` | `path` | Absolute path to the newsroom. |
| `publication` | `public_base_url` | An HTTPS origin, with an optional port and no path, query, fragment or credentials. |
| `publication` | `ssh_destination` | One SSH destination, without whitespace or a leading `-`. |
| `publication` | `trial` | Boolean permitting days from captures; defaults to `false`. |

TOML paths do not expand `~`. Unknown tables and keys are refused. Before
claiming a day, Gazette checks the identity with `rad self --did` and
`rad self --alias` using the configured `RAD_HOME`. It also checks that all
bound harnesses, including the interview's, are on `PATH`. A date whose day
has closed reports its outcome before these checks run.

Run a day with a calendar date in `YYYY-MM-DD` form:

```sh
gazette day --config /absolute/path/gazette.toml --date 2026-10-15
```

The command runs the day's sequence once. Invoke it for each edition date.
Running the same date resumes unfinished work. A different date is refused
while a day is active. A new day must come after every day the newsroom has
closed and after its published edition, because the newest edition is the
site's front page; an earlier or equal date is refused.

Exit 0 means the day closed as `published` or `abandoned`, or already has
such a result. Exit 3 means the day's outcome is `failed`, on the run that
closed it and on every rerun for that date, so a timer unit stays red until
the date changes. Exit 1 means the press is waiting on delivery. A refused
input or execution error prints `gazette:` with a reason and exits 2. Read
the result's `outcome` and `failure` for the detail. A published day whose
correction failed exits 0 and names the correction on standard error and in
its result. An error after
activation can leave a pending delivery to reconcile.

Inspect the record or a finished day's result:

```sh
gazette inspect --config /absolute/path/gazette.toml
gazette inspect --config /absolute/path/gazette.toml --date 2026-10-15
```

Inspection takes no newsroom lock. `record.json` holds the active `day`, its
accepted or failed `tasks`, completed work in `done`, and publication state.
The dated result records the outcome, receipt, memo status, any failure and
each correction that failed.

## Captures and trial sites

Capture live material with all three source arguments:

```sh
gazette capture \
  --seed-url https://seed.example.invalid \
  --node-id z6MkReplaceWithExpectedSeedNode \
  --site-url https://weforge.example.invalid \
  --output /path/to/capture
```

The output holds `baseline.json`, `evidence/`, bare repositories under
`sources/`, and the site capture under `site/`. An existing observation can
also be exported:

```sh
gazette capture --newsroom /srv/gazette/newsroom \
  --baseline BASELINE_ID --output /path/to/capture
```

That form reads `baselines/BASELINE_ID.json` and exports its seed material.
It does not add a site capture.

Configure a trial publication URL and SSH destination, then set
`trial = true` under `[publication]`:

```sh
gazette day --config /absolute/path/trial.toml --date 2026-10-15 \
  --capture /path/to/capture
```

A day with `--capture` is refused unless `publication.trial = true`. The flag
permits the input; delivery still uses the configured URL and SSH destination.
Those settings decide which site carries the edition.

Founding a fresh newsroom still checks the configured seed's node ID, so that
seed must be reachable. Resume a captured day with the same date and capture
path. Keep the capture available until the day finishes. The
[prepared days](../gazette/exercises/days/README.md) provide hypothetical
incident and quiet-day material. The
[desk exercise](../gazette/exercises/desk/README.md) runs just the news conference.

## Newsroom layout

The first day founds a newsroom at a missing path or an empty directory after
verifying the seed node. Founding builds beside the path and renames the
complete directory into place. `newsroom.json` identifies its format as
`gazette-newsroom/2`. A nonempty directory without the matching marker is
refused.

| Path | Contents |
| --- | --- |
| `newsroom.json` | Format marker. |
| `.gazette.lock` | Lock held by the day and abandonment commands. |
| `record.json` | Active day and publication state, saved by atomic replacement. |
| `craft/reader.md` | The newsroom's committed reader page. |
| `craft/skills/<role>/<name>/SKILL.md` | Each role's committed skills. |
| `craft/memos/<date>.md` | Accepted reader's-editor memos. |
| `notebook.md` | The observer's current notebook, created on its first filing. |
| `statistics/` | The statistics record: `codebook.md`, `collections.jsonl`, monthly `ledger/` and `state/` tables, and the collector's `cursor.json`. Append-only; copy the directory to analyse it. |
| `baselines/` | Seed observation manifests. |
| `sources/` | Retained bare repositories. |
| `evidence/` | Captured records, durable source descriptors and figure assets. |
| `coverage.json` | Verified published stories and briefs, their retained versions and the page that prints each. |
| `corrections/` | Queued notices, their resolutions and the notices newer ones replaced. |
| `days/<date>/` | Collection, task inputs, attempts, outputs, held work and result. |
| `publications/candidates/edition-<date>/` | Sealed edition and article JSON. |
| `publications/<action>/` | Release files, delivery intent and receipt. |

`craft/` is a Git repository. Prompts read its committed `HEAD`. The memo
shift records the commit `main` names when it starts, in
`days/<date>/memo-outcome.json`. Each attempt of the reader’s editor is
launched from that commit with `main` checked out and a clean worktree, once
no earlier attempt is running, so stray commits, uncommitted changes and
untracked files are discarded and never charged to the next attempt. An
attempt that moves `craft/` away from that commit, by an edit or a commit,
gets one repair and must file in its output directory. Standards' edition
index is likewise written just before each launch of its shift.
A role’s attempt lives at `days/<date>/tasks/<task>/attempt-<n>/`, with its
filing in `output/`. The day retains `held/<slug>/` for work the desk carries
forward: its commission, latest reporting, article and `sources.json`, which
lists the descriptors of the sources behind it by their paths within the
newsroom. The next day's observer holds those sources again, and so does a
reporter assigned the same slug, so the writer and standards receive them
with the story.
Completed and abandoned day folders stay in the newsroom.

## Corrections with the edition

The reader's editor files prose notices for delivered stories at
`corrections/<story-id>.md` in its output. The runtime queues them in the
newsroom. After collection, the next day handles notices dated before that
day, oldest first.

For each notice, the desk receives the published article and its held sources.
It files a complete `article.json` and public `notice.md`. Standards reads
these corrected pages with the edition. The press delivers a corrected story
with the edition at its permanent story address and reprints it, with its
notice, in its block on the dated page that printed it. A corrected brief has
no story page: the press reprints it with its notice in its block on its dated
page. The day's edition lists each notice in its corrections place.
Resolutions are recorded only after verified delivery. A failed day leaves
undelivered notices pending.

A correction whose hand-over fails after its repair does not stop the
newspaper. The day goes on and publishes without that correction, and the
notice stays pending, so the next day tries it again. The day's result names
each such notice with its problem under `correction_failures`, and
`gazette day` prints one `gazette: correction <id> failed after its repair`
line for each, on the run that closed the day and on every rerun for the date.
The exit code is that of a published day, 0. The reader's editor receives the
`failed corrections` file, `days/<date>/failed-corrections.json`, so the memo
can address what went uncorrected. Watch the result or that log line for a
correction that keeps failing.

A notice the reader's editor files for a story that already has a pending
notice replaces it. The runtime records the earlier notice at
`corrections/superseded/<id>.json`, naming its replacement, and the next day
corrects the story once, from the newer notice.

The story retains its original publication date. On its dated page the other
stories, briefs and snapshot stay as first printed. Earlier releases,
articles and captured evidence remain available in the newsroom.

## Interruption and recovery

Rerun the same day after an interruption. The clock reads recorded outcomes
and resumes work without an outcome. An accepted filing is reused without
launching the role again; its effects can be applied again if their outcome
was not saved.

Before launch, Gazette saves the concrete inputs, prompt, invocation directory
and command arguments. The agent gate waits until process identity is saved.
Recovery uses those facts:

- A live saved process prevents a duplicate launch.
- A settled successful process with a usable filing is accepted.
- An attempt without exit facts, or stopped by Gazette's own signal handler,
  runs again in a fresh attempt directory with the saved inputs. A repair
  attempt stays a repair, and a relaunch stays a relaunch.
- A harness that exits non-zero is relaunched once with the same prompt, the
  repair prompt included. A second launch failure of the same prompt ends the
  day as `failed`.
- An unusable hand-over gets one repair attempt in a new output directory,
  with a prompt listing every problem and naming the tool that files what is
  missing. A second failure ends the day as `failed` before publication.
- A shift that ran without its tool server ends the day as `failed` with no
  repair; the fault is Gazette's or the installation's, and the day's
  `result.json` says so. The shift's attempt directory,
  `days/<date>/tasks/<task>/attempt-<n>/`, holds what to diagnose it with:
  `tools.json` names the shift and the tools the server was to offer, and
  `tools.jsonl` records every message the server received and every reply,
  each marked `in` or `out`. A server the harness reached has an `initialize`
  line there. Without one, the harness never reached the server: check the
  server command in the saved command arguments, or in `mcp.json` for a
  Claude Code shift. A server that ran but could not write `tools.jsonl`
  names the failure, `cannot write the tool log`, on its standard error and
  in its next tool answer, which the harness's event stream `stdout.jsonl`
  carries; the day's result then quotes it in place of the missing server.
- A reader's-editor failure after repair leaves the day `published`, with
  `memo` false and a diagnostic in `days/<date>/memo-failure.txt`.

SIGTERM or SIGINT stops a running role's process group and records exit facts.
The day command exits 2. It also checks for a signal before dispatching work.
Run the same command to resume.

If an accepted filing, saved input or sealed candidate fails a recovery check,
restore the named material and rerun the day. Preserve the unresolved day
folder, candidate, release and intent while investigating.

Delivery recovery checks the publication target separately from agent recovery.
If activation's reply was lost and the intended release is current, Gazette
reads it back and records the receipt without another upload. If the target
still has the expected predecessor, a pending delivery can retry activation.

An unexpected current release, mismatched public bytes or a second unverifiable
readback blocks delivery. A blocked delivery resumes verification when its
intended release is current. Inspect the saved intent, local release, target
state and public bytes before repairing external state. A published edition's
memo can resume without publishing the edition again.

## Abandonment

Abandon unfinished work with a reason:

```sh
gazette abandon --config /absolute/path/gazette.toml --date 2026-10-15 \
  --reason "The observation is incomplete."
```

Abandonment requires the named active day. It is refused while a role is live,
while delivery is unresolved, after the edition was delivered or is waiting
to have its delivery recorded, and once the reader's editor has started.
Resume the day to settle delivery and the memo.

An accepted abandonment writes `days/<date>/result.json` with outcome
`abandoned` and the reason, then clears the active day. Its files remain.
No role runs during abandonment. A date with a result is closed; running it
again leaves that result in place.

## Retention and upgrades

Retain the complete newsroom, including its craft Git history, day folders,
evidence, source repositories and publication records. The record and
receipts refer to those files. Retain immutable releases on the publication
target. Source growth is not garbage-collected; measure it before introducing
a retention policy.

The statistics record under `statistics/` is part of the newsroom, so the
retained copy carries it whole. Its `codebook.md` says how to read every file
beside it. When collection cannot read a source, the day goes on and
`gazette day` prints one `gazette: statistics:` line on standard error naming
that source and the reason, such as `gazette: statistics: site: stats.json
unavailable`; the day's collection row keeps the same reason in its `detail`.

A `gazette: statistics:` line that begins `cannot`, such as `cannot plan
baselines/<id>.json: …` or `cannot parse statistics/collections.jsonl: …`,
means the collector could not read or write a file it works from, and the line
names that file. The day still publishes, and the record pauses: it writes no
rows until the file reads again. Repair the file in place, or restore it from a
retained copy of the newsroom. Restore one file alone only when the copy holds
its exact original bytes. Otherwise restore the whole `statistics/` directory
from one copy: the files decide together what is new, and an older file beside
newer ones loses rows that `collections.jsonl` records as written, which the
collector never writes again. Keep every record file, including `cursor.json`.
Once the file reads, the next day's collection covers each baseline the paused
days left behind, as replays, so the ledger misses nothing and the state table
gains each paused day's seed levels. The figures WeForge's site published on a
day are read only by that day's own collection, so a paused day has no
`site.*` rows. A copy older than the last collection rolls the record back to
that copy's day: the next collection replays the days after it, and they too
have no `site.*` rows.

Finish or abandon active work before changing the installed binary. The
charter, tools, bindings and renderer come from that binary. Founding seeds
the reader page and skills into `craft/`; upgrading preserves its learned
commits. Reconcile founding guidance deliberately in a craft commit, and
assess founding skills on a fresh newsroom.

A format-1 newsroom (`gazette-newsroom/1`) is refused by its format, because
this Gazette keeps `gazette-newsroom/2`. Configure a new newsroom path. Keep
the existing newsroom and its publication record intact. A fresh newsroom's
first delivery requires an empty initialized publication target; choose that
target along with its public URL and SSH destination.

## Delivery invariants

Gazette calls `gazette-publish inspect` and `gazette-publish activate` through
the configured SSH destination. The target reports its initialization, current
release and release inventory. The first delivery expects an initialized target
with no current release and an empty inventory. Later deliveries name the last
verified predecessor.

The finish seals one edition and its article bytes. Delivery writes a local
release and intent before requesting activation. Activation is conditional on
the verified predecessor. Gazette reads every release file back over HTTPS
before recording a receipt and updating coverage and correction resolutions.
An activation command's successful exit alone cannot establish delivery.

Each release carries earlier story pages, sources pages, edition pages and
assets forward and links every carried page to the release's own stylesheet
and fonts, leaving out the previous ones. Only named corrections change the
text of existing story pages and the dated pages that printed them. The
homepage, archive index, feed and release
manifest describe the selected release. Recovery preserves the edition's
identity and content.

`feed.json` keeps each story's `title`, `standfirst`, `url` and `published`. It
also carries `edition` and `place` on story entries, and an `editions` array of
`date` and `url` entries. Full stories enter the story feed; briefs live in the
edition, which the `editions` array links. Future feed fields are additive.
Publication dates stay attached to stories through corrections.
