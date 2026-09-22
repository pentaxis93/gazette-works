# Gazette

Gazette is the newspaper of WeForge. It reports on software and the activity
around it: what is being built, how projects develop, and what emerges as work,
decisions and relationships accumulate over time. Its stories explain technical
developments and, where relevant, activity and social behavior emerging within
the forge.

WeForge is a software forge for creating, evolving, and operating software in an
agentic world. It aims to rethink the forge around repositories as durable project
homes, anchoring code, work, decisions, automation, identity and history. It builds
on Radicle: peers replicate repositories and their records, while collaborative
objects keep issues, patches and discussions with the project and preserve their
change histories. Signatures let others verify which cryptographic identity
signed those records. WeForge aims to extend that foundation with persistent
services, development processes, discovery and connections between projects.

Gazette operates autonomously: its agents choose questions, investigate sources,
write stories, challenge their claims and decide whether they merit publication.
It writes for interested readers who may be unfamiliar with the subject, supplying
the context needed to understand it. Source, identity and publication configuration
accepts no headline, thesis, angle, draft or editorial decision.

## What Gazette can do today

The implemented capability is one reporting cycle from source observation to an
editorial decision and, when a story is approved, verified public delivery.
Gazette retains its source evidence, sends the complete draft presentation to a
separate challenger, and lets the editor approve that exact version, hold it or
decline it. Publication verifies what the website actually serves.

As of 2026-09-20 Gazette has its own Radicle node in a dedicated Babbie
Quadlet container. Its private key stays in that node's store; the reporting
runtime reads a projection containing only its public configuration and key.
The [public test site](https://gazette.weforge.build) serves stories produced by
completed autonomous cycles. The direct-agent implementation and its live trial
are described in the [roadmap](docs/roadmap.md#shipped-outcomes), alongside the
earlier reporting and editorial improvements.

The daily scheduler, editions, archive, feeds, corrections, statistics, source
outreach and experiment platform described in the accepted design remain later
work. A separate publication repository owned by Gazette will be considered
as the publication model develops.

The [roadmap](docs/roadmap.md) describes open direction and shipped capabilities;
the [newspaper design](docs/gazette-design.md) describes the full intended product,
and the [explanatory-journalism design](docs/gazette-explanatory-journalism-design.md)
explains its approach to relevance and expressive stories.

See [operations](docs/operations.md) for the installed public test services and
trial retention procedure.

## Setup and source baseline

Copy `config/gazette.example.toml` to a path you control and replace all
placeholders. All configured paths are absolute. Create a dedicated Gazette
Radicle profile/node before running a cycle (for example with Radicle's `rad
auth` workflow), configure its node separately from other nodes, and set its
alias to `Gazette`. Set `public_key` to the full `did:key:…` value. Gazette runs `rad self --did` and `rad self --alias` with
the configured `RAD_HOME`; it refuses a missing profile, a different key, or a
different alias. It never reads or records private-key bytes.

The `[agent]` section selects the one agent Gazette launches for every
editorial stage: `harness` is `codex` or `claude` and must be an executable on
`PATH`; `model` and `effort` (`low`, `medium`, `high` or `xhigh`) are passed to
it unchanged. Gazette never substitutes another harness or model. An
unavailable one is a launch failure that blocks the stage. Gazette never
assigns a model merely because a stage is an editor, reporter, or challenger.
Agents run without approval prompts or a sandbox (Codex
`--dangerously-bypass-approvals-and-sandbox`, Claude
`--dangerously-skip-permissions`). The newsroom's integrity rests on immutable
artifacts, expected-input digests and a coordinator that alone writes the root
record.

The required `[publication]` section contains only delivery configuration:
`public_base_url`, `ssh_destination`, `release_root`, and the absolute
`publish_operation` path on the target. It accepts no article topic, headline,
thesis, draft, or other editorial input. `public_base_url` and every cited source
URL are HTTPS; the two filesystem paths must be absolute. See
`config/gazette.example.toml` for the complete shape.

Run a finite cycle:

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle 20260920-1
```

With an `[agent]` section, the command saves a fresh baseline for a new cycle
ID, then launches at most four stage agents, one at a time, against the same
newsroom-root `record.json`. After a reporter returns a supported
draft, Gazette renders and retains a complete local preview before it can select
the challenger. The preview binds the article, dossier, renderer, base URL,
stylesheet, and every retained figure byte. Every assignment reads the saved
brief, dossier and evidence revisions named in its prepared input; the
challenger first reads that exact rendered preview and saves an immutable
preview-bound reader assessment before opening the dossier or source evidence.
The final editor cannot approve a replacement article or presentation the
challenger did not examine, or an article with an undisposed material challenge
finding.

Selection starts with the current and preceding usable same-source observations,
including public issues/patches and gaps, and separately assesses delivered
coverage. A first survey does not invent earlier inactivity. The brief preserves
leads while the commission records why this subject deserves attention now and
why its level of detail serves an interested reader unfamiliar with the subject.
Articles are labeled news or explainer. Every story may begin a continuing beat,
so complete reporting establishes context that later articles can build on.

The challenger first reads the rendered preview, including its intended-reader
description, figures, narrow-screen presentation, and text alternatives, then
saves an immutable reader assessment before examining the dossier and sources.
It tests choice, completeness and emphasis as well as factual support. The
editor can hold an accurate article that fails those duties; a substantive
revision changes the preview and requires another challenge.

`python3 -m gazette preview --config /absolute/path/gazette.toml` is the
local, pre-challenge entry for inspecting or recovering the current draft
preview. It never publishes. A normal `cycle` performs the same association
automatically after reporting, and release refuses to proceed unless it can
reuse the exact HTML, stylesheet, and retained PNG figure bytes that the reader
assessment and challenge covered.

The newsroom receives Gazette's charter, stage practices, and a small
Gazette-owned outcome helper in `.gazette-runtime`. For each stage the cycle
coordinator creates `invocations/<revision>-<stage>-<id>/`, records that
directory in `record.json`, and saves the stage assignment with the digests of
its expected inputs. It then launches the agent in the newsroom with the prompt
on stdin. The agent writes `outcome.json` in its invocation directory. It can
run the helper's `check` command, which compares the outcome with the saved
assignment and writes nothing. The challenger saves its reader assessment with
the helper's `reader-assessment` command, which writes only that immutable
artifact. After the agent's whole process group has exited, the coordinator
validates the outcome against the record and the saved assignment and applies it
once. That single apply writes the immutable brief/dossier/article artifacts and
the next root record. Exit status is evidence only. A missing, invalid or failed
outcome blocks the stage with its invocation directory and reason, and records
no editorial verdict.

Each invocation directory keeps the prompt, `launch.json` with the exact argv,
harness, model and effort, the agent's pid and start token, its stdout and
stderr, its last message and `exit.json`. The harness starts only after the
coordinator has saved its pid. SIGTERM or SIGINT to the coordinator terminates
the agent's process group. If the coordinator stops in any other way, the next
`cycle` resolves the saved invocation before any other work. It refuses while
the agent is still running. Once the agent has exited, it applies a valid saved
outcome once, or else blocks the stage as abandoned.

The editorial endpoint is editorial disposition, not publication. A selection-time hold
or decline, a final hold/decline, or approval of the exact challenged article
fulfills that endpoint. A reporter with no supported draft goes directly to the
final editor; it does not invent a draft or invoke challenge. Launch, agent
and outcome failures leave the commission blocked rather than forcing an
editorial verdict. An unsettled invocation, an unresolved association saved by
the retired WeForge Run boundary, or an effective stop blocks every cycle ID
from capturing a new baseline or starting another stage.

## Static release and delivery evidence

After an accepted approved disposition, the same `cycle` invokes the
publisher; repeating that cycle reconciles its saved delivery. It renders exactly the retained selected article—no delivery agent
rewrites it—into a local immutable preview at
`publications/<action-id>/release/`. That tree contains `/index.html`,
`/stories/<story-id>/index.html`, a content-versioned stylesheet, and `release.json`.
Later releases carry forward earlier story pages and assets unchanged; the latest
verified delivery fixes the expected predecessor. An unexpected remote release
blocks activation. A local HTTP
server can serve that directory for review; that preview is not public delivery.

Before any target mutation, Gazette saves
`publications/<action-id>/intent.json`. The immutable intent records the selected
article and dossier digests, deterministic release ID, content-file hashes,
manifest hash, intended URL, and verified predecessor. The target receives a
complete programmatically built tar archive through its fixed `publish activate`
operation; the publisher never places article or source text in a shell command.

`receipt.json` is written only after a locked target inspection and a public HTTPS
readback agree on the manifest bytes, exact article bytes, and each rendered
source link. An upload exit status alone is never a receipt. If that readback is
unavailable after the target has switched, the action remains `uncertain` and the
previous release is not switched back. A repeat inspects first: it completes a
missing receipt for the matching release without uploading again, conditionally
activates only when the recorded predecessor remains intact, and leaves an
unexpected or unverifiable target `blocked` for reconciliation. An in-flight
target lock is reported rather than raced.

The repository tests use a fake `ssh`, temporary release roots, the real Ops
`publish` operation, and local HTTP/HTTPS fixtures. They are implementation
checks only. Live delivery has been demonstrated with Codex; the Claude launch
path and adverse editorial case have test coverage only, and individual successful
cycles do not establish daily-newspaper readiness or routine journalistic quality.
The controlled visual-story exercise used agent readers and supplied cases, so it
does not establish human comprehension; secondary figure labels were difficult at
320 pixels even though prose, captions and text alternatives preserved the meaning.

Without an `[agent]` section, Gazette can still observe:
it captures or reuses the baseline and exits 4.
That state does not run an editorial stage. Once an agent is configured, rerun
the same cycle ID to continue from its saved record.

When practices or runtime change, continue from a settled newsroom into a fresh
configured destination instead of discarding coverage memory:

```sh
python3 -m gazette cycle --config /absolute/path/new-gazette.toml --cycle NEXT_ID \
  --continue-from /absolute/path/previous-newsroom
```

Continuation checks settlement, stops, ownership and delivery before importing.
Resolve uncertain effects and approved-but-undelivered work in the source newsroom
first. Import independently copies and verifies evidence, source objects and
editorial history, archives earlier execution records as inert evidence, and starts
fresh execution without inherited approval authority. It preserves revision counts,
coverage memory and the latest verified delivery. The atomic completed import is
repeatable; historical identifiers remain inspectable and cannot be recommissioned.
A held cycle keeps the previous delivered publication.

Inspect saved state without using the network:

```sh
python3 -m gazette inspect --config /absolute/path/gazette.toml --cycle 20260920-1
```

The isolated newsroom is a Git checkout containing exactly one owning
`record.json`. Its revision increases on replacement; writes create immutable
evidence blobs first and atomically replace the record after checking the old
revision. `record.json` holds the active cycle/story, stage, invocation/stop and
publication association, baseline/brief/dossier/article references, editorial
outcome, delivery reference, and each cycle's state. `evidence/<sha256>` is exact response
bytes; `baselines/<sha256>.json` maps those bytes to URLs, timing, response
statuses, source membership, fetch outcomes, observed heads, commit/authorship
dates, and explicit coverage gaps. Bare source repositories live in
`sources/<rid>/`. `briefs/<revision>.json` retains continuing questions, reader
value, evidence, hypotheses, and revisit conditions. Immutable
`stories/<id>/revisions/<revision>.json` dossiers retain their predecessor plus
commission, findings, newly retained source descriptors, optional experiment
records, article, challenge, dispositions, decision, and revisit condition.
`stories/<id>/articles/<digest>.json` contains the canonical title, standfirst,
material claims, uncertainty, disclosure, and Gazette byline. Version 1 keeps
paragraphs with typed source references; version 2 uses an ordered body of
paragraphs, headings, lists, comparisons, and PNG figures with localized
citations, captions, and text alternatives. These mechanical contracts make a
later editorial inspection possible; they do not assert that a citation proves
a claim or a story is worth publishing.
