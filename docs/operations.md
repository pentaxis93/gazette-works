# Running the Gazette newsroom

`gazette day` runs one dated newspaper day. It collects the seed and public
site, launches the seven newsroom roles in order and delivers the edition as
signed commits to [the record](#the-record), the `gazette` repository, whose
`pages` branch is the site. The newsroom keeps its sources and notebook
between days. The roles' craft, the charter, reader page, skills and
exercises they judge by, lives in a checkout of
[gazette-craft](#the-craft) beside the newsroom.

## Install

In production the Gazette guest builds the works itself, as a static
`x86_64-unknown-linux-musl` executable from the canonical `main` of
gazette-works on its own Radicle node, and adopts a new build only between
days, because a day is finished by the works that claimed it (see
[Retention and upgrades](#retention-and-upgrades)). The `ring` crate
compiles C and assembly sources for every target, so the building machine
needs a C compiler for the musl target. For development and trials, install
from a checkout:

```sh
cargo install --locked --path crates/gazette
```

The binary carries the hand-over tools it serves to each shift, harness
bindings, stylesheet and fonts. All craft comes from the configured
checkout of gazette-craft. The binary also carries the works revision it
was built from, `GAZETTE_REVISION` when that is set at build time and
otherwise the checkout's `HEAD`, and names it in every release it commits;
`gazette --version` prints it as `gazette <revision>`. An installed newsroom
needs `git`, `rad`, `git-remote-rad` (every push to the `rad` remote goes
through it), `ssh-add`, `ssh-keygen`, `bwrap` (bubblewrap) and every bound
harness on `PATH`, Gazette's Radicle node running and an SSH agent holding
Gazette's key; the works checks the node and the agent and starts neither.
No directory on `PATH` may be writable by the user the works runs as.

The roles run as that same user with their harnesses' permission checks
bypassed, so the works confines every harness with `bwrap`. A shift sees
the Radicle home, the record clone and the signing agent's directory as
empty, the newsroom read-only except for its own invocation directory, in
which the launcher's `launch.json` and `process.json` are read-only, and a
`/tmp` and `/proc` of its own; it starts without `SSH_AUTH_SOCK` or the
unit's systemd credentials. An interview a role starts runs inside that
role's confinement, and its command hands in the checkout's interview
brief, which the works writes to `days/<date>/interview-brief.md`. Started
by hand, `gazette interview` takes `--config`, or a `--brief` inside a
shift, and `gazette exercise` requires `--config`; each confines its agent
the same way, writing only its own output. The works' own git and `rad` read neither the
system's nor the user's git configuration and run no hooks, so nothing a
role writes in the home decides what the works runs. Before claiming a day
or importing, the works proves that `bwrap` can build the confinement here,
which needs unprivileged user namespaces and `bwrap` 0.11 or later. Production
reporting runs without a development checkout or development tools.

[`gazette/agents.toml`](../gazette/agents.toml) binds each role and the interview
agent to a harness, model and effort. A binding change requires rebuilding
the binary. Agents reach providers through the installed `claude` and `codex`
harnesses, launched through the agent gate. Claude Code runs its agent's
commands only in `bash` or `zsh`; without one its agent has no shell, and
can neither clone a repository nor start an interview. The works names the
shell to it in `CLAUDE_CODE_SHELL`, ahead of any `SHELL`: `bash`, else
`zsh`, on `PATH`, else in `/bin`, `/usr/bin` or `/run/current-system/sw/bin`,
where NixOS keeps its system's `bash` while its `/bin` holds only `sh`. The
copy desk, which preflight does not check, is launched without one where
none is found.

A shift reads strangers' pages with nobody watching, so each harness command
holds its role to the tools the works names. Claude Code is offered its shell,
reading, editing and writing files, the web, sub-agents, and what stops a
background task and loads the shift's tools. It starts with no settings from the
host, no skills or slash commands, nothing synced from the signed-in account,
and no MCP server but the shift's tool server. Codex is offered its shell and code
runner, its patch tool, image viewing, the web, the clock, sub-agents and the
shift's tool server. It starts without the host's `config.toml`, and with connectors,
plugins, skills, hooks and its other optional features off.

Each shift still runs with a full shell as the newsroom's user, and can start a
harness of its own there with none of those arguments. Each confinement
therefore lays settings over `/etc` that no session inside can edit, kept beside
the newsroom in `.<its name>.harness-settings/`: Claude Code is refused the
account's connectors and syncs none of its plugins or skills, and Codex is
refused its apps and plugins. They stand in place of a host's own
`/etc/codex/requirements.toml`, and a shift sees nothing mounted beneath the
host's `/etc`.

Each confinement also mounts over the saved login of every harness but the
shift's own (`.claude/.credentials.json`, `.codex/auth.json`), which then cannot
be opened unless something outside the shift replaces the file while it runs.
The observer's and reporter's shifts keep the interview agent's too, since they
start it from their shells, and an interview started by hand hides every login
but its own harness's. No shift can make a further user namespace, so none can
mount over the settings or uncover a login. A shift reads its own harness's
login, so keep connectors off the accounts the newsroom signs in with.

Claude Code says what it offers in its first event, before its agent reads
anything. The works reads it there and stops a shift offered anything else.
Codex states no list of its tools. Before each launch the works asks it for its
features and its configured servers, under the launch's own overrides, and does
not start a shift where the apps feature is not shown to be off, a plugin
feature is on, or a server other than the shift's own is configured. The
answers stay in the attempt's folder. Those two commands also read the host's
`config.toml`, which a shift starts without, so a server configured there
refuses the shift. Either refusal fails the shift as a
failed harness does, its problem naming what was offered. A Codex feature that
is on and that the works does not know is named in the day's result, as
`unknown_codex_features`, and fails nothing: read what it offers a shift.

The copy desk is bound to Claude Code, `claude`, with the model
`claude-haiku-5-5` at medium effort, and the installed harness, with the
login it runs under, must serve that model. Its binding is read apart from
the others: a bindings file whose copy desk table is missing or refused still
binds every other role. A copy desk with no usable binding, whether the
table is refused, its harness is not on `PATH` or the harness fails at both
its launches, leaves the edition unlinked, and the day publishes and names the
cause in its result.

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
| `publication` | `public_base_url` | The site's HTTPS origin, with an optional port and no path, query, fragment or credentials. |
| `publication` | `trial` | Boolean permitting days from captures; defaults to `false`. |
| `record` | `path` | Absolute path to Gazette's clone of the `gazette` repository, which `gazette import` creates. |
| `record` | `agent` | Absolute path to the socket of the SSH agent holding Gazette's key unlocked, in a directory that holds nothing else. |
| `craft` | `path` | Required absolute path to a checkout of gazette-craft under Gazette's identity, which the works reads the craft from. |

The Radicle home, the record clone and the agent's directory must lie
outside the newsroom: the roles' confinement hides each of them. The roles
read the checkout of the craft and cannot write it, so the checkout
keeps its Git metadata in its own `.git` directory: a linked worktree or a
separate Git directory is refused. The newsroom must lie outside `/tmp`, which
the confinement replaces.

TOML paths do not expand `~`. Unknown tables and keys are refused. Before
claiming a day, Gazette checks the identity with `rad self --did` and
`rad self --alias` using the configured `RAD_HOME`, checks that
`rad node status` reports Gazette's node running, and checks that the socket
at `record.agent` exists and that `ssh-add -L` lists the key
`rad self --ssh-key` names. It also checks that every bound harness but the
copy desk's, the interview's included, is on `PATH`, that a `claude` among
them has a shell to be given, that `bwrap` can confine
them, and opens the clone at
`record.path`, which must be a Git repository root with a `rad` remote. A
date whose day has closed reports its outcome before these checks run.

Gazette reads its configuration strictly: every command that reads it,
`gazette inspect` included, refuses with exit 2 a file that sets a table or
key the table above does not name or lacks a key it requires. In production
the Gazette guest runs the works it builds from `main` against a file that
changes only with a deploy of the guest, so a change to the table moves the
works and the guest's file in turn, and each deploy of the file waits until
the works build that accepts it is the one the guest runs. A new key arrives
in the works as optional, with a default; once that build runs, a deploy of
the guest sets the key, and only then may the works require it. A key the
works requires first becomes optional; once that build runs, a deploy drops
the key from the file, and only then does the works stop accepting it. A
rename adds the new key and removes the old one, each in that order. The
infrastructure's operations guide, under "The works' builds" in
weforge-infra's `docs/operations.md`, carries the deploy side.

Run a day with a calendar date in `YYYY-MM-DD` form:

```sh
gazette day --config /absolute/path/gazette.toml --date 2026-10-15
```

The command runs the day's sequence once. Invoke it for each edition date.
Running the same date resumes unfinished work. A different date is refused
while a day is active. A new day must come after every day the newsroom has
closed and after its published edition, because the newest edition is the
site's front page; an earlier or equal date is refused.

Exit 0 means the day closed as `published` or `abandoned`, or already has such
a result. Exit 3 means the day's outcome is `failed`, on the run that closed it
and on every rerun for that date, so a timer unit stays red until the date
changes. Exit 1 means the edition's or the memo's delivery is pending,
uncertain or blocked, and prints why; the next run of the same date resumes it
from its recorded intent, as [Delivery invariants](#delivery-invariants)
describes. Exit 1 also means a rerun found the copy desk still working inside
its time; run the date again once it has finished. A refused input or execution
error prints `gazette:` with a reason and exits 2. Read the result's `outcome`
and `failure` for the detail. A published day whose correction failed exits 0
and names the correction on standard error and in its result. A published day
whose copy desk did not finish, or whose links the works or the press could not
take whole, exits 0 too: `gazette day` prints one `gazette: the copy desk:
<what was not done>` line on standard error, on the run that closed the day and
on every rerun for the date, and the result holds the same words under
`copy_desk`.

Inspect the newsroom's `record.json` or a finished day's result:

```sh
gazette inspect --config /absolute/path/gazette.toml
gazette inspect --config /absolute/path/gazette.toml --date 2026-10-15
```

Inspection takes no newsroom lock. `record.json` holds the active `day`, with
the `works` revision that claimed it, the day's accepted or failed `tasks` and
its completed work in `done`, and publication state. A newsroom path that does
not exist yet, or is an empty directory, holds no record: `gazette inspect`
without `--date` prints an empty one, whose `day` is null, and founds nothing,
so a step that asks whether a day is active gets its answer before the first
`gazette day` founds the newsroom. With `--date` on such a path it refuses,
since no day has a result there. The dated result records the outcome, receipt,
memo status, any failure, each correction that failed and what the copy desk
left undone. Each day names its craft revision, `craft`, in the active day, and
its result says how the memo shift left the craft checkout's `main`, as [The
craft](#the-craft) describes.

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
It does not add a site capture. It copies the mirrors under `sources/` as they
stand now, and each day's collection fetches into them. So export a past day from
a backup of the newsroom taken after that day's collection and before the
next; its `days/<date>/collect.json` names the baseline. To replay the day
with its site figures, copy the pages under `days/<date>/site/` into the
capture's `site/`, with a `site.json` that names each page's file relative to
`site/`.

A trial delivers to a repository and a site of its own. Its configuration
names, under `[identity]`, a Radicle identity of the trial's own with the
alias `Gazette`, never Gazette's key, so every commit the trial signs is that
identity's. `record.agent` is an agent holding that identity's key,
`record.path` a vacant path for the trial's record clone, and
`public_base_url` the trial's site. The required `[craft] path` names a
Radicle clone of gazette-craft made with `rad clone` under the trial
identity's Radicle home. Set `trial = true` under `[publication]`, found the
trial's record, then run its days:

```sh
gazette import --config /absolute/path/trial.toml
gazette day --config /absolute/path/trial.toml --date 2026-10-15 \
  --capture /path/to/capture
```

On a fresh newsroom the import founds the newsroom and an empty record, as
[The record](#the-record) describes, and registers the record with
`rad init --private`: the trial's record stays on the trial identity's
node, visible to it alone, and is never announced. A trial that starts from a
copy of the live newsroom, taken with no day active and no delivery
unresolved, first moves `publications/import/intent.json` out of
the copy: it names the live record's clone, and the import refuses any other
while it is there.

The trial's craft stays as private as its record, while running the code a
live day runs. Each trial day fetches the craft checkout with
`rad sync --fetch` and `git fetch --all --prune`, as a live day does. Its
memo shift commits the reader's editor's revisions and merges the
developers' heads in the trial's checkout, signed with the trial identity's
key, as [The reader's editor's revision](#the-readers-editors-revision)
describes, and stops there: it pushes nothing, deletes no branch on the node
and announces nothing. A conflict's `unmerged/<date>` branch lives in the
checkout alone, and the next trial day's memo shift receives it and deletes
it there.

A trial notebook names the craft revision each day ran on, and links it to
its page under the seed's `site_url`. That page exists only when the network
holds the revision; a revision the trial made itself stays in the trial's
checkout, so its link leads nowhere.

A day with `--capture` is refused unless `publication.trial = true`. The flag
permits the input; delivery still commits to the configured clone, pushes to
its `rad` remote and reads the release back from the configured URL. Those
settings decide which repository and site carry the edition.

Founding a fresh newsroom checks the configured seed's node ID, so that seed
must be reachable when the import runs. Resume a captured day with the same
date and capture path. Keep the capture available until the day finishes. The
[prepared days](../gazette/exercises/days/README.md) provide hypothetical
incident and quiet-day material. A desk exercise runs just the news
conference: `gazette exercise` requires `--config`, and `--exercise` names
one of the checkout's desk exercises under `exercises/desk/`, such as
`contenders`. The conference reads the checkout's charter, reader page and
desk skills. An exercise that holds `published.md` gives the desk that page
of what Gazette has published, so its budget can follow earlier stories;
otherwise the page says Gazette has published nothing.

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
| `notebook.md` | The observer's current notebook, created on its first filing. |
| `statistics/` | The statistics record: `codebook.md`, `collections.jsonl`, monthly `ledger/` and `state/` tables, and the collector's `cursor.json`. Append-only; copy the directory to analyse it. Every edition commit carries it to the record without `cursor.json`. |
| `baselines/` | Seed observation manifests. |
| `sources/` | Retained bare repositories. |
| `evidence/` | Captured records, durable source descriptors and figure assets. |
| `coverage.json` | Verified published stories and briefs, their retained versions and the page that prints each. |
| `corrections/` | Queued notices, their resolutions and the notices newer ones replaced. |
| `days/<date>/` | Collection, task inputs, attempts, outputs, held work and result, with the pages collection compiles for the roles: `published.md`, `world.md` and `counts.md`, and `observed.json`, which names the observer's accepted output. |
| `days/<date>/copy-desk/` | The copy desk's step: the pages it reads, `articles/<key>.md` for each article and `own-pages.md` for Gazette's own pages; `settled.json`, the works' own reading of each article's filing, with the marks it dropped and why; and `opening.json`, the opening check's answers. The report the reader's editor receives is `days/<date>/copy-desk-report.md`. |
| `publications/candidates/edition-<date>/` | Sealed edition and article JSON, and `marks.json`, the marks the copy desk's step sealed, with the addresses found dead; the day's record holds its hash. |
| `publications/<action>/` | One delivery: the release's files under `release/` for an edition, the delivery intent `intent.json` and, once delivered, `receipt.json`. The folder of the release the import committed to `pages` also holds the `import-intent.json` and `import-receipt.json` that `gazette import` writes. |
| `publications/import/intent.json` | The import's intent, recording each step `gazette import` has completed. |

The craft is the checkout `craft.path` names, outside the newsroom, as [The
craft](#the-craft) describes. Standards' edition index is written just before
each launch of its shift. A role’s attempt lives at
`days/<date>/tasks/<task>/attempt-<n>/`, with its filing in `output/`; the copy
desk's holds `marks/<key>.json` for each article it filed and `note.md`. The
day retains `held/<slug>/` for work the desk carries forward: its commission,
latest reporting, article and `sources.json`, which lists the descriptors of
the sources behind it by their paths within the newsroom. The next day's
observer holds those sources again, and so does a reporter assigned the same
slug, so the writer and standards receive them with the story. Completed and
abandoned day folders stay in the newsroom.

## The craft

The craft is what a role reads before it judges: the charter, the reader
page, the interview brief, each role's skills and the desk's exercises. The
works holds none of its judgment; it holds the form of every filing it reads.
Each prompt's `# Filing` section gives a skeleton of each file the shift
writes, its labels and lists in order, and the rules the works checks across
it, rendered from the same definition the works' acceptance parses with. A
skill states judgment and technique and never the form of a filing.

The works reads the craft from a clone of gazette-craft, the public
repository of Gazette's craft, held under Gazette's identity at the path
`[craft] path` names. Make one with `rad clone` under Gazette's Radicle
home, before the first day:

```sh
RAD_HOME=/srv/gazette/radicle rad clone rad:zHJVYL5q3WW7umfLXAab65pLEB5a /srv/gazette/craft
```

Founding a newsroom requires the checkout and writes no craft. The checkout
must be a Git repository with a committed `main` branch, its metadata in
its own `.git` directory, and the `rad` remote a `rad clone` gives it,
through which the press reads the checkout's repository ID and the memo
shift pushes. The newsroom holds no craft of its own, and a day neither
reads nor writes a `craft/` directory left in it.

The checkout is laid out as a plugin named `gazette`, so a harness can load
it, though prompts carry every skill's text and never depend on one doing
so:

| Path | Contents |
| --- | --- |
| `.claude-plugin/marketplace.json` | The marketplace naming the one plugin, `gazette`. |
| `.claude-plugin/plugin.json`, `.codex-plugin/plugin.json` | The plugin's manifests, each listing `skills/`. |
| `charter.md` | The paper's charter. |
| `reader.md` | The reader page. |
| `interview.md` | The brief an interviewed subject's agent answers from. |
| `skills/<role>/SKILL.md` | A role's shift skill, read in a harness as `gazette:<role>`. |
| `skills/<role>-<technique>/SKILL.md` | One of the role's techniques, read as `gazette:<role>-<technique>`. |
| `exercises/desk/<name>/` | A desk exercise's `budget.md` and `snapshot.md`, and optionally its `published.md`. |

Each skill opens with frontmatter between two `---` lines naming it and
describing it, such as `name: reporter-interview` and a
`description:` line. The works takes the skill's description from it, and the
text after it is what enters the prompt; a skill whose frontmatter lacks a
name or a description stops the shift that reads it, naming the file. A
role's skills reach its prompt with the shift first and the techniques after
it by name. The checkout holds no memos: every shift reads yesterday's memo
from the record clone, at `editions/<date>/memo.md` for the latest edition
dated before the day, and the works writes none to the checkout.

### The start of a day

Claiming a new day prepares the checkout before any role runs:

1. It heals the checkout: it ends a rebase or merge left in progress, checks
   `main` out and discards every uncommitted change and untracked or ignored
   file, so a checkout a failed shift left dirty never stops a day.
2. It fetches: `rad sync --fetch`, then `git fetch --all --prune`, under
   Gazette's Radicle home and agent.
3. It moves Gazette's `main` forward. Every remote but `rad`, Gazette's own,
   is a developer's, and of their fetched `main` heads the works takes the
   one that descends from `main` and from every other such head, and
   fast-forwards `main` to it. A head that does not descend from Gazette's
   `main` waits for the memo shift, which merges it. When either fetch
   failed, `main` stays where it is, since a partial fetch may hold stale
   heads.
4. It records the commit `main` names as the day's craft revision, `craft`,
   in the active day of `record.json`.

Every craft read of the day uses that revision: each prompt, and the
interview brief the works writes for a shift's interviews. A resumed day
keeps the revision it recorded. Each edition's notebook names it on its
Newsroom line, after the works revision, linked to the commit at the
repository's home on the seed.

What the start could not do, a failed heal, sync or fetch, is kept in the
active day's `craft_note`, and the day runs on `main` as it stands. Only a
checkout the works cannot open stops the day: one that is missing, has no
`main`, keeps its Git metadata outside it or has no `rad` remote. Each is
refused when the day opens the checkout, naming its path.

### The reader's editor's revision

The memo shift records the commit `main` names when it starts, in
`days/<date>/memo-outcome.json`. Each attempt of the reader's editor is
launched from that commit with `main` checked out and a clean worktree, once
no earlier attempt is running, so stray commits, uncommitted changes and
untracked files are discarded and never charged to the next attempt. An
attempt that moves the craft away from that commit, by an edit or a commit,
gets one repair and must file in its output directory.

The reader's editor files a revised skill whole, at
`skills/<role>/<name>/SKILL.md` in its output, `shift` naming the shift
skill, and a revised reader page at `reader.md`. A skill opens with its
frontmatter, named as the plugin names it, `<role>` for the shift skill and
`<role>-<name>` for a technique, and holds text after it.
The acceptance refuses a skill that states, anywhere in a line, a label or
heading the works checks: a findings file's three box labels, its two
section titles, or `# Filing`. Once the filing is accepted, the works
commits the revision on `main` as one commit with a plain message, such as
`Revise the reporter's interview skill`, at the plugin's path for each
skill. The commit is signed with Gazette's key through the agent, and the
memo goes to the record alone.

After the memo's delivery, the works saves the commit `main` names in
`memo-outcome.json` as the push's starting point, then reconciles the
checkout with the developers and pushes it:

1. It fetches again, as the day's start does. A push under Gazette's key
   lands in Gazette's own namespace and is never refused for a developer's
   merge, so the fetched heads are the only sign that the developers moved.
   When the fetch fails, `main` is pushed as it stands, as in step 5, and the
   merge waits for a later memo shift; `craft_note` says the fetch failed.
2. It sets aside every fetched developer head `main` already holds, such as
   one the day's start adopted, and finds the developers' tip: the remaining
   head that descends from every other. When no head does, the developers
   have diverged among themselves, and `main` is pushed as it stands, on
   Gazette's line.
3. When no developer head remains, `main` is pushed as it stands. When
   `main` is an ancestor of the tip, `main` moves forward to it. Otherwise
   the works merges the tip into `main` in a commit signed with Gazette's
   key, `Merge the developers' craft`, which keeps every commit of Gazette's
   line, including those a failed push left behind.
4. When that merge conflicts, the works ends it and keeps Gazette's head from
   before it on a branch, `unmerged/<date>`. It merges again with the
   developers' side winning each conflicting hunk; a conflict no hunk
   resolves, such as a file one side deleted, takes the developers' tree
   whole in a merge commit with both parents. The works pushes the branch
   before `main`. A merge Git cannot make at all, such as one of histories
   with no common commit, leaves `main` at Gazette's own head and removes the
   branch. `main` is then pushed as it stands, as in step 5, the merge waits
   for a later memo shift, and `craft_note` names the failure.
5. It pushes `main` through the `rad` remote to Gazette's node, and announces
   the checkout to the network with `rad sync --announce`. "What the day's
   result says" below gives where each failure is reported.

Gazette's `main` is never rewritten, so every push fast-forwards Gazette's
namespace and every commit a notebook names stays reachable from `main`. A
push that does not land leaves its commits on `main`; the next day runs on
them, and the next memo shift's push carries them all. A rerun after an
interruption resumes the push from the saved commit and never applies the
revision again.

The next memo shift receives what of Gazette's line the merge did not keep.
When the checkout holds an `unmerged/` branch, the works writes the diff from
`main` to the newest one, in the files Gazette's own commits on it changed,
to `days/<date>/unmerged-revision.diff` and hands it to the reader's editor
as the `unmerged revision`, to fold into the skill as `main` holds it or to let
go. Once that shift's filing is accepted and its memo delivered, the works
deletes the branch on the node, where the node holds it, and in the
checkout; a deletion the node refuses is tried again after the next shift.

Nothing in the push fails the day.

### What the day's result says

A day writes two fields about the craft to `days/<date>/result.json` when
they apply. `craft_note` says what the day could not do to the checkout,
at its start or in the memo shift, and `gazette day` prints it as a
`gazette:` line on standard error. `craft` says how the memo shift left
`main`. Read the two together: `craft` names the outcome of the
reconciliation, and a failure in the memo shift's push appears in one place:

- A refused push of `main` is the `refused` outcome, its reason in
  `refused.reason`, except after a conflict, where the outcome stays
  `unmerged` and `craft_note` names the refusal.
- A refused push of `unmerged/<date>`, a failed announcement, a failed
  fetch, a merge Git could not make and a failed deletion of the previous
  shift's `unmerged/` branch are named in `craft_note`.
- A reconciliation stopped by an error, such as a `main` that no longer
  descends from the shift's own commit, leaves `craft` absent and is named
  in `craft_note`; the revision waits on `main` for the next memo shift.

On a live day, what the memo shift could not do follows
`the memo shift's push of the craft checkout:` in `craft_note`. A trial's
memo shift pushes nothing, so its part follows
`the memo shift's reconciliation of the craft checkout:` and names only a
failed fetch, a merge Git could not make, a failed deletion of the previous
shift's `unmerged/` branch in the checkout, or an error that stopped the
reconciliation.

| `craft` | Meaning |
| --- | --- |
| `{"pushed": {"revision": "<commit>"}}` | `main` reached Gazette's node at that commit. After a failed fetch or a merge Git could not make, `craft_note` says so, and the developers' craft is merged at a later memo shift. |
| `{"unmerged": {"branch": "unmerged/<date>", "revision": "<commit>"}}` | Gazette's revision conflicted with the developers' tip. `revision` is the checkout's `main` after the merge the developers' side won, and `branch` keeps Gazette's head from before it. This outcome is recorded whether or not the pushes of `branch` and `main` landed; `craft_note` names each that failed. |
| `{"diverged": {"revision": "<commit>"}}` | The developers' heads descend from none of each other; `main` reached Gazette's node at that commit, on Gazette's line. |
| `{"refused": {"revision": "<commit>", "reason": "<text>"}}` | The push of `main` to Gazette's node did not land, for the reason given; the commit stays on `main` for the next push. |
| `{"kept": {"revision": "<commit>"}}` | A trial's `main` at that commit, in the trial's checkout alone; nothing reached the network. `"branch": "unmerged/<date>"` is added when a conflict kept Gazette's head from before the merge. |

`craft` is absent for a day whose memo shift failed or did not reach its
reconciliation, and for one whose reconciliation an error stopped.

`copy_desk` says what the copy desk's step, the opening check and the
press's reading of the marks did not do, and why, one clause for each,
joined by semicolons: a copy desk without its skill or binding, a filing
still incomplete after its repair with the articles left unfiled, a step
past its thirty minutes, an opening check that did not run, sealed marks the
press could not read or a mark it left out. It is absent when all of them
ran whole. The day published either way, and a mark the works dropped as it
settled the step is named in the copy desk report, not here.

## The record

The record is the `gazette` repository on Radicle, registered under
Gazette's key, its only delegate. `record.path` is Gazette's clone of it, a
Git repository whose `rad` remote leads to Gazette's node. The works is the
only writer of the clone. It signs every commit with Gazette's key through
the agent at `record.agent`, verifies the signature against that key, and
pushes to the node, which announces the commits to the seed.

`main` holds the paper: `README.md`; each edition's folder under
`editions/<date>/`, with its `edition.json`, a folder per story holding its
article, the marks printed with it, sources, interviews and corrections, a
folder per brief under `briefs/` holding the brief, its marks, sources and
corrections, the copy desk report as `copy-desk.md`, and the reader's
editor's `memo.md`; and the statistics record under `statistics/`. `pages`
holds the built site and nothing else. `main` begins with the import's
commit: `Import the editions of <first date> to <last date> as published`
for a newsroom that has delivered editions, `Import the edition of <date>
as published` when it has delivered only one, or `Found the record of the
paper` for one that has published nothing. It moves by three kinds of commit
after that, each on the current tip of `main`, so the archive is one line:

- an edition, `Edition of <date>`, carrying the day's public set, the
  statistics record as the collector left it, and `README.md` written from
  the works' current text;
- a correction, `Correct <story-id>`, made just before the edition commit of
  the day that publishes it, carrying the corrected article, the marks the
  press prints with it and the sources it cites into the story's or brief's
  folder, and the notice, the article as first published and the marks first
  published with it under its `corrections/<date>/`;
- a memo, `Memo on the edition of <date>`, made once the reader's editor's
  memo is accepted, adding `memo.md` to that edition's folder.

Each folder's `marks.json` holds the links the press printed with the
article, an empty list where the copy desk linked nothing; it is absent for an
article the copy desk left undone and for every edition published before the
copy desk. A page is rebuilt as the site shows it by laying those links over
the article's running text, and `schemas/marks.schema.json` states the file.
A correction that the press prints no marks for removes the folder's
`marks.json`. A second correction keeps under its date the marks first
published, not the first correction's, and an article first published
unlinked never gains first-published marks. `copy-desk.md` is the copy desk
report the reader's editor received, byte for byte; it names each source a
table or figure prints without a link because its address did not open.

Corrections and memos carry `README.md` as their parent holds it. The README
names the public base URL and, when the record holds imported editions, the
date of the last of them, read from the newest `edition.json` marked
`imported`.

`pages` moves once per edition, by a release commit, `Release the edition
of <date>`, whose message names the edition commit, each correction commit,
the works revision and the release's size in bytes. The guest's puller
watches Gazette's node for a new `pages` commit, checks it out into a
directory of its own and switches the served path to it in one atomic step.
The works never writes the served directory: it pushes, and it reads the
site back.

`gazette import` creates the record. It imports the editions a newsroom has
delivered, or founds an empty record for a newsroom that has published
nothing:

```sh
gazette import --config /absolute/path/gazette.toml
```

It checks the identity, the node, the signing agent and the harnesses as a
day does, and founds the newsroom at a vacant `newsroom.path`. It refuses an
active day, an unresolved delivery and, on its first run, a `record.path`
that exists and is not empty.

For a newsroom that has delivered editions, the import's commit on `main`
holds every delivered edition from the first to the last, each
`edition.json` marked `imported`, with their stories' and briefs' articles,
sources, interviews and corrections, the memos, the statistics record and
the README. Its commit on `pages` holds the last verified release as the
site serves it. The import then registers the repository with `rad init`,
named `gazette`, with `main` as its default branch, which places `main` on
the node; adds the identity rule that lets the delegate's key update
`pages`; pushes `pages`; and records `import-intent.json` and
`import-receipt.json` beside the last release in `publications/<action>/`.
That receipt becomes the newsroom's latest, so the next edition builds on
the imported release. The command prints the `main` and `pages` commits and
the repository's registration.

For a newsroom that has published nothing, the import's one commit on `main`,
`Found the record of the paper`, holds the README and the statistics record
with its codebook. It registers the repository and adds the `pages` rule in
the same way, and makes no `pages` commit and no receipt: the first edition
commit builds on the founding commit, and its release is the first on
`pages`. The command prints the `main` commit and the registration; once the
founding is complete, a rerun reports that the record exists.

`rad init` registers Gazette's record `--public`, and a trial's record
(`trial = true`) `--private`, under the trial's own identity.

The import records each step in `publications/import/intent.json` as it
completes. A step that fails names itself, as in `import step push pages
failed; rerun gazette import to resume`; rerun the command, and it continues
from the recorded intent with the commits already made.

A guest comes onto the record between newspaper days, with the day's timer
off, in this order:

1. With the works still at its earlier revision, confirm with
   `gazette inspect` that the newsroom has no active day and no unresolved
   delivery. The import refuses either, and only the works that began a
   day can finish it.
2. Prove the key's restore: a scratch container restores the guest's
   backup, signs a throwaway commit with the key, and the signature verifies
   against Gazette's DID. A sole delegate's key that is lost freezes the
   record for good, since only the old key can sign the change to a new one.
3. Run `gazette import`.
4. Let the puller check out the import's `pages`, read that site back over
   an internal address and compare it with the live site.
5. Switch the web server to the puller's served path.
6. Read the live site back.
7. Remove every other writer of the served directory, so the puller is its
   only one.

Supervise the first signed edition, then turn the timer back on.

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
- The copy desk's failures never end the day. A second launch failure, a
  filing still incomplete after its repair and a shift without its tool
  server each settle its step with the marks that pass, down to none, and
  the press follows.

The copy desk's step has thirty minutes from its first launch, which the
day's record keeps as `copy_desk_started`, and each attempt ten minutes
inside them. The works stops an attempt at its limit and relaunches it once,
as for a harness that never finished. A rerun that finds a live copy desk
inside both limits exits 1 at once and says to run the day again once it
has finished; one that finds it past either limit stops it first. Once the
thirty minutes have passed, the rerun launches nothing and settles the step
with what stands, so a copy desk that hangs cannot hold the press. The
opening check runs once for a day: a rerun reads its saved answers from
`days/<date>/copy-desk/opening.json` and asks nothing again.

SIGTERM or SIGINT stops a running role's process group and records exit facts.
The day command exits 2. It also checks for a signal before dispatching work.
Run the same command to resume.

If an accepted filing, saved input or sealed candidate fails a recovery check,
restore the named material and rerun the day. Preserve the unresolved day
folder, candidate, release and intent while investigating.

Delivery recovers from its intent, separately from agent recovery. The
edition's delivery and the memo's each keep an intent at
`publications/<action>/intent.json`, naming the branch tips it builds on and
recording each commit and push as it completes. A rerun
prepares the delivery again from those tips, refuses an intent that
disagrees with that preparation, and continues from the first step the
intent lacks, reusing the commits the clone already holds. A tip on the
parent a step expects, with that step's subject, is the step's commit when it
holds the tree the rerun builds or verifies as Gazette's, so a commit the works
made before an upgrade and before its intent recorded it is reused as well.
A later works that words a step's subject differently does not recognise its
commit, so the works that began a delivery or an import finishes it. An
edition's intent also holds what the press settled to print of the copy
desk's work, the marks and the report among it, so a resumed delivery prints
what it began with even when the sealed marks have since been lost, and an
intent written before the copy desk prints none of it.
However often it stops, a day ends with one edition commit, one release and
one receipt.

A blocked delivery names its cause: a branch tip that moved outside the
works, a branch on the node that moved away from the record's, a commit that
does not verify as Gazette's, a site that serves a release other than this
one or the previous one, a missing file or different bytes, or a second
readback that could not complete. Each rerun checks again from the step that
blocked. Inspect the saved intent, the local release under
`publications/<action>/release/`, the clone's `main` and `pages` and the
public bytes before repairing anything outside the newsroom. A published
edition's memo delivery resumes without publishing the edition again.

## Abandonment

Abandon unfinished work with a reason:

```sh
gazette abandon --config /absolute/path/gazette.toml --date 2026-10-15 \
  --reason "The observation is incomplete."
```

Abandonment requires the named active day. It is refused while a role is live,
while the edition's or the memo's delivery is unresolved, after the edition
was delivered or is waiting to have its delivery recorded, and once the
reader's editor has started. Resume the day to settle the edition's
delivery, the memo and the memo's delivery.

An accepted abandonment writes `days/<date>/result.json` with outcome
`abandoned` and the reason, then clears the active day. Its files remain.
No role runs during abandonment. A date with a result is closed; running it
again leaves that result in place.

## Retention and upgrades

Retain the complete newsroom, including its day folders, evidence, source
repositories and publication records, and the checkout of the craft beside
it, with its Git history: an edition's notebook can name a commit of
the checkout that the network has not yet received. `record.json` and the
receipts refer to those files. The `gazette` repository retains every
edition, correction, memo and release in its history, on Gazette's node and
every seed that holds it. The newsroom keeps the clone at `record.path`
beside it: the intents and receipts name its commits, and every delivery
builds on its tips. Source growth is not garbage-collected; measure it
before introducing a retention policy.

The statistics record under `statistics/` is part of the newsroom, so the
retained copy carries it whole, and each edition commit carries it, without
`cursor.json`, to the record. Its `codebook.md` says how to read every file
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
tools, bindings and renderer come from that binary, so a day run by two
binaries would mix two versions of the works in one edition.
`gazette day` for a date whose active day records another works revision
refuses with exit 2 and names both revisions: finish the day with the binary
that claimed it, or end it with `gazette abandon` under any binary that
reads the record. An earlier binary that does not know the `works` field
refuses a record that carries it, so return to one only between days. A day
whose record names no revision resumes under any works. The revision is
`GAZETTE_REVISION` or the checkout's `HEAD`, as [Install](#install)
describes; a build from a tree with neither records `unversioned`, and two
such builds pass for the same works, so give every production build its
revision. A works adopted at the start of a day writes nothing to the craft;
the shapes it checks travel in the binary.

A format-1 newsroom (`gazette-newsroom/1`) is refused by its format, because
this Gazette keeps `gazette-newsroom/2`. Configure a new newsroom path. Keep
the existing newsroom and its publication record intact. A fresh newsroom
delivers to the configured clone on the tips of its `main` and `pages`, so
its first edition must be dated after the edition `pages` carries.

## Delivery invariants

The finish seals one edition and its article bytes. Delivery builds the
release twice from the sealed edition and the release on the tip of `pages`,
refuses one that does not rebuild identically, and writes it to
`publications/<action>/release/`. It then runs these steps in order, each
recorded in the intent before the next begins:

1. The intent names the edition, the corrections it carries, the site's
   origin, the clone's `rad` remote, the tips of `main` and `pages` it
   builds on, and what the press prints of the copy desk's work.
2. Each correction commit, then the edition commit, is made on `main`, each
   with the commit before it as parent, and the edition commit is verified
   as Gazette's.
3. The release commit is made on `pages`, on the tip the intent names.
4. `main` is pushed to Gazette's node, then `pages`.
5. Gazette reads the site's `/release.json` about once a second, for up to
   60 seconds, until it names the new release, then reads every file of the
   release back over HTTPS and compares it byte for byte.
6. The receipt is recorded, and coverage and correction resolutions are
   updated.

A push that fails, the node's own refusal included, leaves the delivery
pending; its commits stay in the clone, named in the intent, and the rerun
pushes them. A push git rejects because the node's branch moved away from
the record's, so the push would not fast-forward it, blocks the delivery. A
site that still serves the previous release after 60 seconds, or cannot be
reached, leaves the delivery pending while the puller catches up, and the
rerun waits again. A readback that cannot complete leaves it uncertain, and
the rerun reads it back again. A `main` or `pages` tip other than the one
the next commit or push expects blocks the delivery, because the record
moved outside the works. A push alone never establishes delivery; the
byte-for-byte readback does.

The memo's delivery commits `memo.md` on the tip of `main`, verifies the
commit as Gazette's and pushes `main`; its receipt is recorded once the push
succeeds. It leaves `pages` as it is.

Each release carries earlier story pages, their notebook pages, the sources
pages of stories published before the notebook, edition pages and assets
forward and links every carried page to the release's own stylesheet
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
