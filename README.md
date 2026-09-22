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

The `[agents]` section names an absolute `catalog` path and an optional `effort`
(`low`, `medium`, `high` or `xhigh`, default `high`). Its `[agents.stages]` table
must assign all five keys: `commission`, `investigate`, `write`, `challenge` and
`edit`. Each value names a semantic type in the catalog. The example assigns
`advanced` to commissioning and writing, and `general` to the other three stages.
The stage and practice file for commissioning remain named `select`; `commission`
is its configuration key.

Babbie installs the shared catalog from Method's `config/agent-types.toml`. Inside
the Orca controller, set `agents.catalog` to
`/var/lib/orca/.config/weforge/agent-types.toml`, as in the example configuration.
Its host-side placement is
`/var/mnt/stores/orca/controller-profile/.config/weforge/agent-types.toml`.
Gazette requires an absolute path visible to its runtime; TOML paths do not expand
`~`. Catalog format 1 has
`tiers` entries mapping type names to a description, harness, model and optional
fixed effort. A type's fixed effort overrides `[agents].effort`. Gazette validates
all five assignments and their harness executables before admitting new work;
missing types, unsupported assigned settings and unavailable executables fail
explicitly, without substitution. Gazette supports `codex` and `claude` harnesses.
Unassigned catalog types need not use a harness or effort Gazette can launch.

A command that may launch stages reads the catalog once and uses that snapshot
for every new launch in the command. Changes take effect on a later command.
Pending invocation recovery uses saved launch facts before loading the current
catalog; reconciling a settled approval does not require it. Gazette reads only
the shared catalog, owns its editorial assignments and launch adapters, and does
not read Orchestrate policy or command templates or invoke development skills.
This supersedes the historical GAZ-6 prohibition on reading Method routing while
preserving the separation of production reporting from development practices.

The old `[agent]` table is rejected with a migration diagnostic, including when
`[agents]` is also present. Replace it with a catalog path, effort choice and all
five explicit stage types; Gazette does not spread the old concrete model across
stages. The retired `[run]` table is also unsupported.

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

Run one editorial cycle:

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle 20260920-1
```

With an `[agents]` section, the command saves a fresh baseline for a new cycle
ID, then launches selection, investigation and writing, one stage at a time,
against the same newsroom-root `record.json`. Investigation gathers and retains
evidence and returns a dossier without drafting. Writing reads that evidence and
returns a complete article, a supported narrowing, an explicit request for more
investigation, or unresolved work for edit. It cannot gather new evidence or amend
investigative findings through its return.

A writing request returns the commission and current dossier to investigation.
Every requested item must receive an answer or an explanation of what remains
partial or unavailable. Findings can be corrected or withdrawn with reasons;
evidence, prior dossier revisions and request-response links remain retained.
There is no round cap or automatic pause in this pre-challenge loop. It serves
one commission, not continuous commissioning, and does not promise eventual
publication. When investigation establishes essential evidence as unavailable,
the writer can narrow to a useful supported account within the commission or,
if that cannot fulfill it, send unresolved work to edit for hold or decline.

Before returning an article or supported narrowing, the writer renders its final
candidate with the Invocation block's `render_command` and reads that page. Its
required `reader_pass` records what the opening and whole story convey, unanswered
questions, and whether detail and context serve the reader. It also records each
material observation claim and limitation's rendered location and public path to
support, or explicitly states that no public path exists there. Each `public_paths`
entry includes `claim_ids`, listing the covered IDs from `article.claims` without
duplicates, or `[]` for a material limitation. Acceptance requires coverage of every
claim with `material: true` whose `finding_ids` name at least one dossier finding of
kind `observation`. Limitations have no claim IDs, so their entries remain the
writer's editorial duty rather than a validator check. Revising the article requires
rendering and reading it again; acceptance checks the recorded visible-file digests
against a fresh render of the returned article at the configured base URL.

After accepting the article and pass, Gazette retains the pass at
`stories/<story>/reader-passes/<sha256>.json`, named by the dossier's
`writing_result.reader_pass`, and prepares the complete local preview. The preview
binds the article, dossier, renderer, base URL, stylesheet and every retained figure
byte. Before launching challenge, the coordinator checks that its visible files
exactly match the writer's recorded render. A mismatch blocks the commission with
`blocker.kind: render_mismatch` and its reason; neither rendering substitutes for
the other. Investigation requests and unresolved returns carry no reader pass.
Every assignment uses the saved brief, dossier and evidence revisions named in its
prepared input. The final editor cannot approve a replacement article or presentation
the challenger did not examine, or an article with an undisposed material challenge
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
Only then may it read the writer’s retained pass, which never satisfies challenge’s
assessment requirement or substitutes for reading the page. It tests choice,
completeness and emphasis as well as factual support. The editor can hold an
accurate article that fails those duties; a substantive revision changes the
preview and requires another challenge.

`python3 -m gazette preview --config /absolute/path/gazette.toml` is the
local, pre-challenge entry for inspecting or recovering the current draft
preview. It never publishes. A normal `cycle` performs the same association
automatically after writing returns an article. Release refuses to proceed unless
it can reuse the exact HTML, stylesheet, and retained PNG figure bytes that the reader
assessment and challenge covered.

The newsroom receives Gazette's charter, stage practices, and a small
Gazette-owned outcome helper in `.gazette-runtime`. The runtime also includes
`gazette/render.py` and `site.css`: one renderer serves the writer’s command and
the coordinator’s preview, while `gazette/publish.py` keeps release construction
and delivery. The writer’s render writes only files inside its invocation directory,
replacing an earlier render without changing newsroom artifacts or the record.
For each stage the cycle coordinator creates
`invocations/<revision>-<stage>-<id>/`, records that directory in `record.json`, and saves the stage assignment with the digests of
its expected inputs. It then launches the agent in the newsroom with the prompt
on stdin. The agent writes `outcome.json` in its invocation directory. It can
run the helper's `check` command, which compares the outcome with the saved
assignment and writes nothing. Investigation and writing receive full shape and
reference validation there, including retained-evidence byte checks; the older
stages retain their narrower preflight checks. All stage outcomes use
`schema_version: 1` and copy `expected_inputs` exactly. The
[investigation](gazette/practices/investigate.md#return-contract) and
[writing](gazette/practices/write.md#return-contract) practices give their exact
return fields and variants. The challenger saves its reader assessment with
the helper's `reader-assessment` command, which writes only that immutable
artifact. After the agent's whole process group has exited, the coordinator
validates the outcome against the record and the saved assignment and applies it
once. That single apply writes the immutable brief/dossier/article artifacts and
the next root record. Exit status is evidence only. A missing, invalid or failed
outcome blocks the stage with its invocation directory and reason, and records
no editorial verdict.

Each invocation directory keeps the prompt, `launch.json`, the agent's pid and
start token, stdout and stderr, last message and `exit.json`. `launch.json` records
the exact argv, stage and configuration key, semantic type, effective harness,
model and effort, effort source, editorial contract and assignment reference/digest.
It also records the configured catalog path, format version, digest and retained
snapshot reference at `catalogs/<sha256>.toml`. Recovery checks that these facts
are consistent with each other: with the retained snapshot, the stage, the saved
assignment bytes and the argv rebuilt from the saved settings. It reads neither the
current catalog nor the configuration. The configured catalog path, the resolved
executable path and an effort taken from `[agents]` are recorded as they were at
launch; nothing independent remains to check them against. Like the root record,
launch facts are not protected from an unrestricted agent that rewrites them. They establish requested settings, not which model a
provider actually served. The harness starts only after the coordinator has saved
its pid. SIGTERM or SIGINT to the coordinator terminates
the agent's process group. If the coordinator stops in any other way, the next
`cycle` resolves the saved invocation before any other work. It refuses while
the agent is still running. Once the agent has exited, it applies a valid saved
outcome once, or else blocks the stage as abandoned.

The editorial endpoint is editorial disposition, not publication. A selection-time hold
or decline, a final hold/decline, or approval of the exact challenged article
fulfills that endpoint. An `unresolved` writing return names essential dossier
gaps marked `unavailable` and goes directly to the final editor, without a draft
or challenge. After challenge, any needed substantive rewriting or investigation
requires a hold and a later explicit cycle; the editor can approve only the exact
reviewed article. Launch, agent and outcome failures leave the commission blocked
rather than forcing an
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
checks only. An earlier four-stage release demonstrated live delivery with Codex;
the new routing and investigation/writing loop have fixture coverage. The Claude launch
path and adverse editorial case have test coverage only, and individual successful
cycles do not establish daily-newspaper readiness or routine journalistic quality.
The controlled visual-story exercise used agent readers and supplied cases, so it
does not establish human comprehension; secondary figure labels were difficult at
320 pixels even though prose, captions and text alternatives preserved the meaning.

Without an `[agents]` section, Gazette can still observe: it captures or reuses
the baseline and exits 4, without running an editorial stage. A current-contract
observation can continue under the same cycle ID after configuring agents. Earlier
releases' observation-only records are subject to the legacy refusal below.

New commissions use editorial contract 5. Unfinished contract-4, contract-2/3 or
unversioned records cannot launch stages with this release; an older observation-only
record at `observed` is refused too. Finish that work with the Gazette release that
started it (`a6ff453` is the last contract-4 release; `19b8cd8` is the last four-stage
release), then use `--continue-from` into a fresh contract-5 newsroom. An old `report`
outcome is never interpreted as investigation or writing. Settled contract-4 history,
including trial `20260922-2`, remains readable, continuable and publishable; earlier
settled history remains usable for continuation and publication chaining.

When installed practices or helper files differ from this release, the coordinator
refuses new work in that newsroom. Finish active work with its original release,
then continue from the settled newsroom into a fresh configured destination. This
preserves coverage memory without replacing historical runtime or practice bytes:

```sh
python3 -m gazette cycle --config /absolute/path/new-gazette.toml --cycle NEXT_ID \
  --continue-from /absolute/path/previous-newsroom
```

This command imports and immediately continues the requested cycle; it is not a
configuration-only operation. Continuation checks settlement, stops, ownership and
delivery before importing. With agents configured, it checks the catalog and
harness executables before creating or importing the destination. When the
destination already exists, pending work is recovered first and the catalog is
checked afterwards.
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
commission, current findings and reasoned changes, contradictions, open or
unavailable gaps, open questions, cumulative source descriptors, experiments and
retained-evidence inventory. They also retain writing results, request/response
associations, article, challenge, dispositions, decision and revisit condition.
Requests live in `stories/<id>/investigation-requests/<digest>.json`, bound to the
base dossier and writer return. The response in its successor dossier names the
request digest and investigation return. Earlier revisions preserve the full
exchange even after the current request has been answered.
`stories/<id>/articles/<digest>.json` contains the canonical title, standfirst,
material claims, uncertainty, disclosure, and Gazette byline. Version 1 keeps
paragraphs with typed source references; version 2 uses an ordered body of
paragraphs, headings, lists, comparisons, and PNG figures with localized
citations, captions, and text alternatives. These mechanical contracts make a
later editorial inspection possible; they do not assert that a citation proves
a claim or a story is worth publishing.
