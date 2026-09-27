# Gazette's Rust runtime

## Purpose

Gazette's journalism lives in its charter, its craft and the hand-over notes
that brief each role. The runtime is the machinery underneath: it observes the
forge, launches the five roles, routes their few decisions, renders the article,
delivers it to readers and applies what the reader's editor learns. This design
builds that runtime in Rust, as one binary, and removes the Python runtime and
its tests.

Rust gives WeForge one stack across its repositories and gives Gazette what its
machinery needs most: records and hand-overs as types the compiler checks,
explicit control of processes and signals, and a single static binary that runs
a cycle without an interpreter or a checkout.

The design starts from what Gazette guarantees, as the
[newsroom design](../../gazette-newsroom-design.md) and
[operations](../../operations.md) state it, and from what the journalism needs.
The Python runtime is a record of what the newsroom does today, not a model for
how Rust does it. The newsroom's storage is new, and newsrooms begin fresh under
this runtime.

## Decisions

- The charter, craft, role bindings and stylesheet are unchanged in content
  and path. The hand-over notes keep their paths and change only to run the
  render command as it is given. All of them are compiled into the binary.
- The newspaper day is the one Gazette runs today: one story per cycle, with the
  same roles, hand-overs, decisions, send-backs, holds, spikes, corrections and
  learning. The daily edition follows this design and replaces the day's stage
  machine.
- A newsroom has a new, typed storage format and a marker naming it. Gazette
  founds a newsroom in a missing or empty directory and refuses any other
  directory without the marker.
- The agent launcher is its own crate with no Gazette concepts in it, ready to
  serve other autonomous systems.
- The host publication protocol keeps its commands and reports. Gazette's
  configuration drops the release root and program path, which the host's
  restricted shell fixes itself.
- Each release carries `feed.json` as the story index that the next release
  builds on.
- Tests state the documented guarantees at Gazette's edges, and each is seen to
  fail before the code that satisfies it exists.

## Repository shape

```text
Cargo.toml               workspace
rust-toolchain.toml      pinned toolchain, with rustfmt and clippy
gazette/                 charter.md, craft/, handover/, agents.toml, site.css
crates/gazette/          the runtime: library and the gazette binary
crates/agent-launch/     launching and recovering agent processes
crates/gazette-fakes/    test doubles: agent harness, ssh with host, rad
config/                  gazette.example.toml
docs/
```

`gazette/` holds the newsroom's doctrine and nothing else, so the product and
the machinery sit apart. The workspace follows `weforge-seed-tools`: edition
2024, resolver 3, a pinned `rust-toolchain.toml`, and shared dependency
versions declared once in `[workspace.dependencies]`.

The runtime uses the crates `weforge-cli` already uses where they fit: `clap`,
`serde` and `serde_json`, `thiserror`, `sha2`, `tar`, `tempfile`,
`signal-hook`, `libc`, `time` and `reqwest` (blocking, rustls with native
roots). It adds `toml`, `bs58`, `png` and `maud`. Tests add `rcgen` and a small HTTP server. Git work calls the `git`
command line, which source mirroring already requires.

## Configuration and commands

The configuration is TOML, and unknown tables or keys are refused:

```toml
[seed]
base_url = "https://seed.example.invalid"
node_id = "z6MkReplaceWithExpectedSeedNode"

[identity]
rad_home = "/srv/gazette/radicle"
public_key = "did:key:z6MkReplaceWithGazettePublicKey"
alias = "Gazette"

[newsroom]
path = "/srv/gazette/newsroom"

[publication]
public_base_url = "https://gazette.example.invalid"
ssh_destination = "gazette-delivery@example.invalid"
```

Paths are absolute. `public_base_url` is an HTTPS origin with no path, query,
fragment or credentials. `ssh_destination` is non-empty, has no whitespace or
control characters and does not begin with `-`.

The `gazette` binary has four commands:

- `gazette cycle --config PATH --cycle ID` runs or resumes a newspaper day.
- `gazette inspect --config PATH [--cycle ID]` prints the newsroom record, or a
  finished cycle's result.
- `gazette abandon --config PATH --cycle ID --reason TEXT` ends an active cycle
  that has no live role and no unresolved delivery.
- `gazette render --newsroom DIR --article FILE --story ID --output DIR
  --base-url URL` renders one article into a preview directory and prints its
  file hashes.

A cycle ID and a story ID match `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`. Before a
cycle claims its ID, Gazette validates the configuration, confirms through
`rad self --did` and `rad self --alias` that `RAD_HOME` holds the Gazette
identity with the alias `Gazette`, parses the role bindings and finds every
bound harness on `PATH`.

`gazette cycle` exits 0 when the cycle completes or was already complete, and 1
when delivery is pending, uncertain, blocked or in flight; running the same
cycle again resumes it. Any refused input or failed step prints `gazette:`
followed by the reason on standard error and exits 2.

## The newsroom

### Layout

```text
newsroom.json      format marker: {"format": "gazette-newsroom/1"}
record.json        the newsroom record
.gazette.lock      the newsroom lock
craft/             Git repository of the five role files
beats/beat.md      the reporter's beat memory
sources/<rid>/     bare mirrors of observed repositories
baselines/         observation manifests, named by content hash
evidence/          captured bytes, held sources and figure assets
publications/      candidates, releases, intents and receipts
corrections/       notices, pending corrections and resolutions
cycles/            finished cycle results and review diagnostics
work/<cycle>/      the active cycle's working material
coverage.json      every delivered story and its versions
```

Gazette founds a newsroom only at a path that does not exist or is an empty
directory. It builds the newsroom in a staging directory beside the target,
seeds the craft repository with one founding commit of the five role files,
writes the marker, record and empty coverage, syncs the tree and renames it into
place. A founding lock beside the target keeps two commands from founding at
once. Before the first founding, Gazette checks that the seed's
`/api/v1/node` reports the configured node ID.

A directory without `newsroom.json`, or with another format, is refused with the
instruction to configure a new newsroom path.

### The record

`record.json` is the serialized form of these types, and a record that does not
parse is refused as a whole:

```rust
struct Record {
    cycle: Option<ActiveCycle>,
    publication: Option<Delivery>,   // the unresolved or last delivery action
    last_receipt: Option<Ref>,       // receipt of the latest verified delivery
}

struct ActiveCycle {
    id: CycleId,
    stage: Stage,
    invocation: Option<Invocation>,
    tasks: BTreeMap<TaskId, TaskResult>,  // accepted output or failure
}
```

`Stage` is an enum, and each variant holds everything the day has established
that the stage needs, as a struct that grows as the day advances:

```rust
enum Stage {
    Corrections,
    CorrectionDelivery { correction: CorrectionId, selection: Ref },
    Observing,
    Pitching { observed: Observed, round: Round, challenge: Option<Ref> },
    Meeting { observed: Observed, round: Round, pitches: Pitches, first_note: Option<Ref> },
    Reporting { assigned: Assigned, round: Round, send_back: Option<SendBack> },
    Writing { reported: Reported, round: Round, send_back: Option<SendBack> },
    Standards { written: Written, round: Round },
    Finishing { checked: Checked, round: Round, first_note: Option<Ref> },
    Delivering { checked: Checked, finish: Ref, selection: Ref },
    Review { outcome: Outcome, observed: Option<Observed>, failure: Option<String> },
}
```

`Observed` holds the baseline and comparison; `Assigned` adds the meeting
account, the assigned pitch, the story ID and the held sources; `Reported` adds
the reporting output; `Written` adds the writer's article, page and optional
note; `Checked` adds the standards output. `SendBack` holds the finishing note
and the article and page it sent back. `Outcome` is `approved`, `hold`, `spike`
or `abandoned`. A stage can only be constructed with the facts it needs, so a
stage never finds a fact missing.

A command that changes the newsroom takes an exclusive, non-blocking `flock` on
`.gazette.lock`; a second command fails at once with "an in-flight Gazette
command holds the newsroom lock". It then holds a `Newsroom` handle, the only
code that writes the record. Every record write goes to a temporary file in the
newsroom, is synced, renamed over `record.json`, and the directory is synced.

### The immutable store

Evidence, baselines, sources, candidates, releases, intents, receipts,
corrections and cycle results are write-once. Writing an artifact creates it
through a synced temporary file and a hard link, so the name appears only with
its complete bytes. Writing identical bytes to an existing name succeeds;
different bytes are refused as a collision. Paths are canonical relative paths,
and a symlink anywhere on the way is refused.

Stored JSON has one form: pretty-printed with two-space indentation and a
trailing newline, struct fields in declaration order and maps sorted by key.
Every content hash is SHA-256 over those bytes, so a hash names exactly one
file.

## The newspaper day

`gazette cycle` takes the lock, settles a cycle whose result already exists, and
refuses to start while another cycle is active or a publication is unresolved.
A new cycle starts at `Corrections`. The runtime then loops: the current stage
runs and returns `Next(stage)`, which is saved before the loop continues, or
`Stop(exit)`. Each stage is one function in `crates/gazette/src/day/` that owns
its hand-over paths, its acceptance and its successor.

| Stage | Work | Next |
| --- | --- | --- |
| Corrections | For the oldest pending notice, the editor corrects the published story | CorrectionDelivery; with none pending, Observing |
| CorrectionDelivery | Deliver the corrected page and resolve the notice | Corrections |
| Observing | Capture a baseline and compare it with the latest comparable one | Pitching, round 1 |
| Pitching | The reporter writes pitches and a recommendation | Meeting |
| Meeting | The editor assigns a pitch, sends back once, or holds | Reporting; Pitching round 2; Review with hold |
| Reporting | The reporter reports, captures sources and updates the beat | Writing |
| Writing | The writer makes `article.json`, rendered in a preview | Standards |
| Standards | Standards reads the page against the reporting | Finishing |
| Finishing | The editor finishes and approves, sends back once to reporter or writer, or spikes | Delivering; Reporting or Writing round 2; Review with spike |
| Delivering | Deliver the approved page | Review with approved |
| Review | The reader's editor reviews; learning and corrections are applied | the cycle's result |

A second unusable return at any stage holds the cycle and goes to Review with
the failure recorded. The story ID is the cycle ID.

**Observation** checkpoints its progress in `work/<cycle>/observation.json`, so
a restart reuses a baseline already written instead of observing twice.

**Reporting** acceptance retains each captured source: its bytes at
`evidence/held/<sha256>`, or at `evidence/assets/<sha256>.png` for a valid PNG,
and its descriptor, rewritten to name that durable file, at
`evidence/sources/<sha256>.json`. The reporter's `beat.md` then replaces
`beats/beat.md` atomically.

**Finishing** approval records an immutable candidate at
`publications/candidates/story-<first 20 hex of sha256(cycle)>/`: the approved
`article.json`, the story ID and the held sources it cites. A correction's
candidate, at `publications/candidates/correction-<id>/`, adds the public
notice. Delivery renders the candidate with the same renderer the editor's
preview used, so readers see the page the editor approved, dated.

`coverage.json` lists each delivered story with its versions, each version
naming its kind (article or correction), candidate article, cited sources,
receipt, release and page path, and marks the current version.

**Review** writes `work/<cycle>/review-outcome.json` before launching the
reader's editor and hands over the completed working folder, outcome, coverage,
releases, craft repository, beat notes and the observation. Accepted learning
commits the proposed role files to the craft repository as one commit on `main`,
built with a private index, `commit-tree` and a compare-and-swap `update-ref`;
a restart that finds the proposal already at `HEAD` rematerializes the files
without a second commit. Each correction notice is stored at
`corrections/notices/<id>.md` with its pending record at
`corrections/<id>.json`, where the ID is the first 24 hex of the SHA-256 of the
cycle, story ID and notice. A failed review is retained at
`cycles/<cycle>-review-failure.txt` and the cycle's outcome stands.

The cycle ends by writing `cycles/<cycle>.json` (cycle, outcome, baseline,
delivery receipt, whether it was reviewed, any review failure or abandonment
reason), removing `work/<cycle>/` and clearing the active cycle.

**Abandonment** is refused once the reader's editor has started, while a
launched role is live, and while a publication is unresolved. It records the
outcome `abandoned` with its reason, unreviewed, and removes the working folder.

## Launching agents

`crates/agent-launch` launches one agent process and recovers knowledge of it
after a crash. It knows argv, a working directory, an environment, a stdin file
and an invocation directory, and nothing about newsrooms or roles:

```rust
pub fn launch(spec: &LaunchSpec, interrupt: &Interrupt) -> Result<ExitFacts, LaunchError>;
pub fn liveness(dir: &Path) -> Option<String>;   // describes a live process, or None
pub fn gate_main(args: &[OsString]) -> !;         // the pre-exec gate
```

**The guarantee:** a harness runs only after its process ID, process group and
OS start token are saved in the invocation directory.

1. The launcher creates a pipe and keeps the write end, close-on-exec.
2. It starts the current executable as `gazette __agent-gate <fd> -- <argv…>`
   in a new process group, with the read end inherited, stdin from the prompt
   file, stdout to `stdout.jsonl` and stderr to `stderr.log`.
3. It reads the child's start token, `boot_id:starttime` from
   `/proc/sys/kernel/random/boot_id` and field 22 of `/proc/<pid>/stat`, and
   saves `process.json` with the pid, the pgid (the same pid) and the token.
4. It writes `release\n` to the pipe. The gate reads it and `execvp`s the
   harness.

If the launcher dies before step 4, its write end closes and the gate reads end
of file and exits 111 without running the harness. A gate that cannot execute
the harness exits 127. `launch.json`, saved before release, records the argv,
working directory and the caller's facts.

**Liveness.** An invocation is live while its saved pid has the saved start
token, so a reused pid never counts, or while its process group still has
members after the leader exits. Anything else has settled.

**Waiting and signals.** The launcher registers SIGTERM and SIGINT through
`signal-hook` for the duration of a launch. While it waits, it polls the child
and the signal flag; a signal sends SIGTERM to the agent's process group. After
the leader exits, the group has a grace period to empty (10 seconds, or 5 after
a signal), then receives SIGTERM, then SIGKILL, each with 5 seconds to settle. A
group that survives is an error. `exit.json` records the exit code or signal,
whether the group was killed, and the interrupting signal. An interrupted launch
returns an error after writing its exit facts, and the coordinator exits 2.

Gazette builds the argv from the role bindings in `gazette/agents.toml`:

```text
codex exec --dangerously-bypass-approvals-and-sandbox --model M
  -c model_reasoning_effort="E" --json --output-last-message DIR/last-message.txt
claude --print --dangerously-skip-permissions --model M --effort E
  --output-format stream-json --verbose
```

For `claude`, the last `result` event in `stdout.jsonl` is copied to
`last-message.txt`, so every invocation leaves the role's closing message for
anyone assessing the cycle. The bindings bind exactly the five roles, each with
exactly `harness` (`codex` or `claude`), `model` (one safe token) and `effort`
(`low`, `medium`, `high` or `xhigh`).

## Hand-overs and recovery

Each role task runs in `work/<cycle>/tasks/<task>/attempt-<n>/`, with its
output in `output/`. The prompt is, in this order: `# Charter` with the
compiled charter; `# Current <role> craft` with the role's file at the craft
repository's `HEAD`; `# Hand-over` with the task's note from
`gazette/handover/`, followed on a repair by `repair.md` and `Problem: <reason>`;
and `# Concrete paths` with one `- <label>: <path>` line per input and the
output directory. The render command in the paths names the absolute path of the
running `gazette` binary, so roles render with the build that delivers, and the
task's own article and preview paths, quoted, so a role runs it as it is given.

The task's inputs are saved to `inputs.json` before the first attempt; a later
run whose inputs differ is refused.

| Task | Accepted when |
| --- | --- |
| `reporter-pitch-N` | `recommendation.md` and at least one `pitches/*.md` are nonblank UTF-8 |
| `editor-meeting-N` | `meeting.md` is prose; `decision.json` is exactly `{"decision":"assign","pitch":<known pitch>}`, `{"decision":"send_back"}` in round 1, or `{"decision":"hold"}` |
| `reporter-report-N` | `reporting.md` and `beat.md` are prose; each `sources/*.json` is a source descriptor whose file exists, and a `.png` file passes the PNG check |
| `writer-N` | `article.json` renders; an optional `note.md` is prose |
| `standards-N` | `findings.md` is prose |
| `editor-finish-N` | `finish.md` is prose; `article.json` renders; `decision.json` is `approve`, `spike`, or in round 1 `send_back` with `target` `reporter` or `writer` |
| `editor-correction-<id>` | `notice.md` is prose; `article.json` renders with the notice |
| `readers-editor` | `critique.md` is prose; `learning.json` is exactly `craft` (role to replacement path, each prose) and `corrections` (each exactly `story_id` of a delivered story and a prose `notice` path) |

A source descriptor has exactly `public_url` (HTTPS with a host and no
credentials), `captured_at`, `description`, `file` (a safe relative path) and an
optional nonblank `revision`. Decisions and learning are serde types that refuse
unknown fields, so parsing and checking are one step.

Recovery follows [operations](../../operations.md#interruption-and-recovery):

- a live saved invocation refuses a duplicate launch;
- a settled invocation that exited 0 with a usable return is accepted once, and
  its output path is recorded under the task;
- an invocation that died without exit facts, or that the coordinator's own
  signal interrupted, is rerun from the same inputs in the next attempt
  directory without using its repair;
- an unusable return, or a nonzero exit, receives one repair attempt carrying
  the problem;
- a second unusable return is recorded as the task's failure and holds the
  cycle.

## Observation

A baseline records what the seed showed and what it could not show:

- `GET /api/v1/node`, `/api/v1/nodes/<nid>/inventory`,
  `/api/v1/node/policies/repos` and `/api/v1/repos?show=all&perPage=100&page=N`
  until a short page;
- for each repository ID that the inventory, policies or listing names, a mirror
  fetch of `<seed>/<rid>.git` with `+refs/*:refs/*` and `--prune` into
  `sources/<rid>`, and the author and committer dates of each listed head;
- for each repository, its issues and patches with `status=all`, page by page.

Every response body is retained at `evidence/<sha256>` and listed with its URL,
status, request and capture times. Repository IDs are checked as `rad:z`
followed by base58 of 20 bytes that round-trips. Gaps are explicit entries:
invalid IDs and entries, membership disagreements between inventory, policies
and listing, heads that changed during collection, invalid head refs, failed
retrievals, heads not retrieved, unavailable activity and activity counts that
disagree with the listing. A failure of the node, inventory, policy or listing
requests produces a baseline marked unusable with the blocker.

The baseline is stored at `baselines/<sha256>.json`, named by the hash of its
content without the ID, and reading it back checks that name, the content hash
and every evidence file's hash. The comparison, stored under
`work/<cycle>/changes/`, pairs the baseline with the latest earlier usable
baseline from the same seed identity, and reports for each repository its
membership, heads and activity as initially observed, newly observed, no longer
observed, unchanged, changed or unavailable. It carries both baselines' gaps
and states its limits: observation differences are not event dates, and stable
refs or listings do not establish that nothing else happened.

## Rendering

The article is a serde type with exactly `title`, `standfirst`, `body`,
`uncertainty` and `disclosure`, each text nonblank and the body nonempty. Body
elements are:

- `paragraph` with `text` and optional `citations`;
- `heading` with `text`, `level` 2, 3 or 4, and optional `citations`;
- `list` with `style` `ordered` or `unordered`, nonempty `items` (each `text`
  with optional `citations`) and optional `citations`;
- `comparison` with nonempty `headers` and `rows`, every row as long as the
  headers, cells as list items, and optional `citations`;
- `figure` with `asset`, `alt`, `caption` and optional `citations`.

Citations name held source descriptors under `evidence/` ending `.json`, whose
retained file under `evidence/` exists. They are numbered in reading order and
each resolves exactly once.

A figure's asset is a PNG under `evidence/` that passes the PNG check: at most
64 MiB, the PNG signature, `IHDR` first and no bytes after `IEND` (a walk over
the chunk lengths), width and height from 1 to 10,000, a decompressed size of at
most 64 MiB computed from `IHDR` before decoding, complete decoding with the
`png` crate, which verifies every chunk's CRC, and every palette index defined
by the palette.

`maud` builds the page, so every text is escaped by construction. The page
carries the title, standfirst, the byline `By Gazette`, an optional correction
notice, the body with citation markers, the numbered sources with their capture
time and revision, the uncertainty and the disclosure, and links the stylesheet
at `/site-<sha256>.css`. The renderer takes an optional publication date; given
one, the byline reads `By Gazette · <time datetime="YYYY-MM-DD">D Month
YYYY</time>`. Previews have no date.

`gazette render` writes the page at `stories/<story>/index.html`, the
stylesheet, every figure, a copy of `article.json` and a `.gazette-render`
marker into a staging directory, then renames it over the output directory.
An existing output directory is replaced only when it carries the marker.

## Delivery

**Release.** A release is the previous release's pages and figures, the
candidate rendered with its date (story page, stylesheet and figures), a home
page, `feed.json` and `release.json`.
`feed.json` is `{"stories": [{"title", "standfirst", "url", "published"}]}`,
newest first, and is the story index: the next release reads the previous
`feed.json` to carry each story's title, standfirst and first-publication date.
The delivered story's entry comes from its approved article. A new story is
dated today in UTC at delivery; a corrected story keeps its first date. The
delivered page is rendered from the approved article with that date. The home
page lists every story's title, standfirst and link. A new page that would
overwrite a different preserved file is refused, except the story being
corrected.

`release.json` is the manifest the host validates:
`{"release_id", "article", "files": {path: sha256}, "previous_release"?}`. The
release ID is `release-` and the SHA-256 of the selection's hash with the file
hashes; the action ID is `action-` and the SHA-256 of the selection's hash, the
target (`public_base_url`, `ssh_destination`) and the predecessor release. The
release is written once under `publications/<action>/release/`.

**Host protocol.** Gazette runs `ssh <destination> gazette-publish …` with a
30-second limit and reads one JSON object from standard output:

- `inspect` reports `initialized`, `current` (a release ID or null) and
  `releases`; `{"in_flight": true}` means another action holds the target.
- `activate --release-id ID --expect-none` or `--expect-current ID` reads a tar
  archive on standard input and switches `current` only when the current release
  matches the expectation. The archive holds the release's files sorted by
  path, each mode 0644 with zero owner and time.

**Sequence.** Gazette inspects the target. A first delivery requires an
initialized, empty target; a later one requires `current` to be the last
verified release. It writes `publications/<action>/intent.json` and records the
action as pending, then activates and inspects again. When `current` is the new
release, it reads back every manifest file and `release.json` over HTTPS,
compares each hash and the manifest bytes, and checks that the page's source
links are the ones rendered. Only then does it write
`publications/<action>/receipt.json` with the verification time and record the
delivery, which updates `coverage.json`.

**Statuses.** `pending` (activation's outcome unknown), `uncertain` (the target
selects the release but readback could not be completed), `blocked` (the target
diverged or readback found different bytes), `in-flight` and `delivered`. Rerunning
the cycle resolves each by inspecting the target: a release already current is
read back without another upload, a second unverifiable readback blocks, and a
blocked delivery whose public bytes have been repaired is read back and
delivered. A blocked or unresolved delivery prevents abandonment and new cycles.

## Tests

`cargo test` from the repository root runs every test; `cargo clippy
--all-targets -- -D warnings` and `cargo fmt --check` are checks alongside it.
Each guarantee test is written first and seen to fail for the reason it names.

**Unit tests** cover the pure parts: configuration and bindings parsing, prompt
assembly and order, article and decision parsing, citation resolution, the PNG
check (with a fixture for each refusal), baseline construction and gaps from
canned responses, comparison, release and feed construction, archive
determinism, the immutable store and the launcher's liveness rules.

**The guarantee suite** in `crates/gazette/tests/` runs the `gazette` binary
against fakes at every edge, each test in its own temporary directory with a
private `PATH`:

- `gazette-fakes` installed as `codex` and `claude` follows a per-task plan
  (default, crash, missing output, send back, hold, spike, each malformed
  article, PNG figure, and waiting on a file for process tests) and journals
  every launch with its task and prompt;
- `gazette-fakes` installed as `rad` answers `self --did` and `self --alias`;
- `gazette-fakes` installed as `ssh` serves `gazette-publish inspect` and
  `activate` against a local release root, with switchable faults: lost reply
  after activation, in flight and refusal;
- an in-process HTTP server plays the seed, with canned API responses and a
  bare repository served over Git's static HTTP protocol;
- an in-process HTTPS server with a test certificate from `rcgen`, trusted
  through `SSL_CERT_FILE`, serves the fake target's current release and can
  serve different bytes or 404.

The suite covers:

- **the newspaper day:** approval, meeting send-back with its note in round 2,
  hold, finishing send-back to reporter and to writer, spike, and each routed to
  the right successor;
- **hand-overs:** prompt order and content, repair carrying its problem, a
  second failure holding the cycle, and an interruption keeping the repair;
- **recovery:** SIGTERM to the coordinator terminates the agent's group; after
  SIGKILL to the coordinator, a live agent refuses a duplicate launch and a dead
  one is rerun from the same inputs; an accepted return is accepted once;
- **learning:** a craft revision commits once across a restart, and a failed
  review is retained with the outcome standing;
- **corrections:** a pending correction is delivered before observation, and an
  unresolved one blocks new reporting;
- **delivery:** first delivery to an empty target, a lost activation reply
  reconciled without a second upload, readback mismatch blocking, blocked
  delivery preventing abandonment, and a repaired target delivered on rerun;
- **the newsroom:** atomic founding, refusal of an unmarked directory, the lock,
  and the abandonment rules;
- **configuration:** unknown keys refused, and a missing harness failing before
  the cycle ID is claimed.

## Documents

The patch that carries this runtime also:

- removes the Python runtime, its tests and `pyproject.toml`, and sets
  `.gitignore` to `/target`;
- removes the role-bindings spec and plan under `docs/superpowers/`, which
  describe the Python modules; this design carries their substance;
- sets `AGENTS.md` to run `cargo test` from the repository root;
- updates `README.md`'s render example and test command;
- updates `docs/operations.md`: installing with
  `cargo install --locked --path crates/gazette`, running `gazette cycle`,
  `inspect` and `abandon`, the newsroom marker, founding a fresh newsroom, and
  emptying the publication target before a newsroom's first delivery;
- updates `config/gazette.example.toml` to the configuration above;
- updates `docs/gazette-newsroom-design.md` wherever it names a mechanism this
  design changes.

The host program and restricted shell in WeForge Ops accept `gazette-publish
inspect` and `gazette-publish activate --release-id ID --expect-none|
--expect-current ID` as Gazette now sends them. Babbie's `gazette-node`
container runs only the Radicle node. Neither changes.

## Order of work and acceptance

The accepted feed patch (`46671ab`, dated stories and `feed.json`) merges
first. This runtime follows as one Radicle patch to `main`, carrying this spec,
its plan, the workspace and the documents above. The daily edition is built on
it.

The work is done when:

1. `cargo test`, `cargo clippy --all-targets -- -D warnings` and
   `cargo fmt --check` pass, and every guarantee test was seen to fail first;
2. no Python remains in the repository;
3. a live trial from zero history (the publication target emptied and a fresh
   newsroom) runs one full cycle with the real harnesses, delivers a story that
   reads back over HTTPS, and completes the reader's editor's review. The
   reader's editor's critique judges the journalism, as in every cycle.

## Later designs

- **Incremental upload:** sending only the files the target lacks, with the
  host assembling a release from its predecessor, belongs to the site-machinery
  design with the release shape.
- **Agent run deadlines** belong to the daily clock.
- **Sharing `agent-launch`** with other autonomous systems moves the crate to
  its own repository when a second system needs it.

## Design research

Sam Newman, *Building Microservices*, 2nd edition (O'Reilly, 2021), ISBN
9781492034025, `buildingmicroservices2ndedition.epub`, SHA-256 `b5de62e5`.
`OEBPS/ch03.html#idm45699546012240`, "Incremental Migration", read in full;
`OEBPS/ch03.html#idm45699546282608` and `#idm45699546273776`, "Strangler Fig
Pattern" and "Parallel Run", read in full; `OEBPS/ch08.html#parallel-run`,
"Parallel Run", read in full.

Newman advises against the big-bang rewrite ("the only thing you're guaranteed
of is a big bang," quoting Fowler) and for steps that are each "carried out and
learned from." This design takes that into the build order: the runtime arrives
module by module behind a guarantee suite written first. His parallel run
compares a new implementation against the one "you currently trust"; Gazette's
roles and design documents, not the Python runtime, are what Gazette trusts, so
the guarantees are the comparison. His warning that a parallel run must not
repeat side effects ("pay an invoice twice") is met by delivering only to fakes
in tests.

James Gough, Daniel Bryant and Matthew Auburn, *Mastering API Architecture*
(O'Reilly, 2022), `masteringapiarchitecture.epub`, SHA-256 `20dde501`.
`OEBPS/ch08.html#masteringapi-CHP-9-strangler-fig`, "Strangler Fig", read in
full. The strangler fig suits consumers that reach a service out of process
through a stable facade. Gazette's modules share one process and one record, so
a gradual swap would need throwaway Python-to-Rust bindings; the runtime is
replaced whole, in one patch.
