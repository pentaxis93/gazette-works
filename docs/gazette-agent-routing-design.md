# Semantic agent routing and separate investigation and writing

Editorial contract 6 splits this design's select stage into `find` and
`commission`; see the [story-finding design](gazette-story-finding-design.md).
Contract 7 makes editing responsible for finishing the story and replaces this
design's frozen-draft and permanent-history assumptions. The configuration examples
and five-stage naming below record the original contract-4 design; the README
gives the current six-stage configuration.

Gazette assigns a semantic agent type to each editorial stage, spending stronger
authoring capability on choosing stories and writing them. A shared catalog maps
those types to harnesses and models, so a model-generation change can take effect
without a Gazette code change. Investigation gathers and tests evidence; writing
develops the complete account from that retained basis and can request further
investigation before the article reaches challenge.

This document records the implemented design under editorial contract 4, including
the configuration, return and compatibility decisions settled during planning.
The [README](../README.md) explains the runtime, and the
[operations guide](operations.md) covers the public test installation. Implementation
and fixture verification do not establish deployment or a live trial of this design.

## Stage assignments

| Stage | Example type | Responsibility |
| --- | --- | --- |
| Select (configured as `commission`) | `advanced` | Choose the story, its reader value and investigation question. |
| Investigate | `general` | Gather sources, test findings and assemble the evidence dossier. |
| Write | `advanced` | Develop a complete sourced article from retained evidence. |
| Challenge | `general` | Examine the exact rendered article, then its supporting evidence. |
| Edit | `general` | Finish the story, dispose of findings, render and read the final page, and approve it, request investigation or decline. |

These assignments are explicit in Gazette configuration, not a stage-to-model
table or dynamic classification in code. The commissioning stage, assignment names
and practice file remain `select`; only its configuration key is `commission`.
Development practices do not determine production editorial review policy.

## Shared catalog and configuration

Method maintains the catalog at `config/agent-types.toml`. Babbie installs it
independently of skill directories at `~/.config/weforge/agent-types.toml`, for
consumers including Gazette and Orchestrate. Gazette reads the configured catalog
file only; it does not import Method code, read Orchestrate selection policy or
command templates, or invoke development skills. Gazette owns its Codex and Claude
launch adapters, process lifecycle and output handling.

This supersedes the historical GAZ-6 prohibition on reading Method routing. Sharing
a capability vocabulary and model mappings preserves the separation between
Gazette's production editorial practices and its development workflow.

Catalog format 1 contains `format_version = 1` and `tiers` entries, each with
`description`, `harness`, `model` and optional fixed `effort`. Development selection
guidance and review restrictions belong to Orchestrate, not to the shared catalog.
Gazette configuration names all five stage types:

```toml
[agents]
catalog = "/absolute/profile/path/.config/weforge/agent-types.toml"
effort = "high"

[agents.stages]
commission = "advanced"
investigate = "general"
write = "advanced"
challenge = "general"
edit = "general"
```

Use the expanded absolute path in the runtime's profile; TOML does not expand
`~`. The path above illustrates the shape. Omitting `[agents]` preserves
observation-only operation. If supplied, it must name a catalog and every stage;
there are no implicit stage assignments. `effort` is optional, defaults to `high`,
and accepts `low`, `medium`, `high` or `xhigh`. A catalog type's fixed effort takes
precedence over this default. Capability and effort remain separate choices.

All five assigned types must resolve to supported harnesses and effective efforts,
and their `codex` or `claude` executables must be on `PATH` before new work is
admitted. Unknown types, invalid catalog shapes, unsupported assigned settings and
unavailable executables fail explicitly without substitution. Catalog entries
unused by Gazette still need valid catalog structure, but may name harnesses or
efforts Gazette cannot launch; a development-only type need not block the newsroom.

### Snapshot timing and launch provenance

A command that may launch stages loads the catalog bytes once, resolves all five
assignments and uses that snapshot for every new launch in the command. It retains
the exact bytes at `catalogs/<sha256>.toml`. Configuration or catalog changes take
effect on a later command, even if it continues the same commission.

Before consulting the current catalog, recovery resolves any pending invocation
using its saved facts and retained snapshot. A live agent prevents new work; a
settled invocation's outcome is validated and applied once or records a blocker.
A command that only reconciles a settled approval needs no current catalog. For a
new newsroom, and before a continuation import, catalog and executable checks
precede destination creation.

Each invocation's `launch.json` records the stage and configuration key, semantic
type, effective harness/model/effort, effort source (`catalog` or `agents-default`),
exact argv, editorial contract and assignment reference/digest. Its catalog facts
include configured path, format version, digest and snapshot reference. Recovery
checks those facts for consistency with the retained snapshot, the stage, the saved
assignment bytes and the argv rebuilt from the saved settings, rather than routing
the invocation anew. The configured catalog path, resolved executable path and an
`[agents]` default effort are recorded as launched, with nothing independent to
check them against; this is an integrity check, not protection against an agent
that rewrites its launch record. These facts establish requested settings; they do not prove
which model a provider served.

## Investigation and writing

Selection saves the commission and initial schema-version-2 dossier. Investigation
returns retained sources, tested findings, contradictions, limitations and open
questions. It returns no article. Writing reads the dossier and actual retained
source bytes, then owns narrative structure, explanation, prose and presentation,
including supported figures. Every material article claim must be associated with
current findings that have retained support. Reading that evidence is part of
writing; gathering more evidence or changing findings belongs to investigation.

When the dossier is incomplete, writing returns an explicit investigation request
explaining what is missing, why it matters and what needs establishing. It cannot
quietly fetch a source or perform an informal evidential check. The coordinator
sends the request, commission and current dossier to investigation. Each request
item receives an answer or an explanation of what remains partial or unavailable.

The updated dossier preserves the evidence and request-response association
needed by the active commission. Findings may be corrected, superseded or withdrawn with reasons;
every earlier finding changed or omitted needs a change entry. Sources and
experiments accumulate, while findings, contradictions, gaps and open questions
are returned as complete current sets. Preserving evidence does not preserve a
disproved conclusion as current. Writing resumes from that updated dossier.

This pre-challenge loop has no launch allowance, round cap or automatic pause.
It remains one commission, not continuous commissioning, and does not promise
eventual publication. Investigation must record when essential evidence is
unavailable. Writing can narrow to a useful supported account within the commission;
if that cannot fulfill it, writing returns unresolved work to edit for a concrete
further investigation route or decline. An open gap alone cannot support that unresolved return. Evidence limits
are editorial inputs; process failures and missing runtime prerequisites are blockers.

Only an article proceeds to rendered preview and challenge. Challenge first saves
an immutable assessment of the exact preview as a reader, then examines the dossier
and sources. Under contract 7, edit reads the draft as a story and uses that
feedback and reporting to improve it. It accounts for every finding and renders
and reads its final page before approval; substantive revisions need no second
challenge. Edit may request specific investigation within the commission. With a
working article, the response returns to edit, preserving the article and notes;
without one it goes to writing and an initial challenge. Useful narrowing or
decline handles unavailable essential evidence. Publication verifies the final
approval and reuses its page and assets without reopening the challenged draft.

### Return contracts and retained associations

Every stage outcome uses `schema_version: 1` and copies `expected_inputs` exactly
from its saved assignment. The envelope binds the root record and available
baseline, brief, dossier, article, selection context, preview, commission and
current request as `{ref, sha256}` pairs; edit also binds the saved reader
assessment as an editorial input. Under contract 7, publication checks the
editor's own final approval rather than that assessment. Its `retained_evidence` binding contains
an entry count and inventory digest; computing it rechecks every admitted artifact's
bytes. The [edit practice](../gazette/practices/edit.md#return-contract) defines
contract 7's revised decision, article, final-render and disposition fields. There is no
universal `kind`/`assignment` wrapper.

- Investigation returns `findings`, `finding_changes`, `contradictions`, `gaps`,
  `open_questions`, new `sources` and `experiments`, `evidence`, `revisit_condition`
  and `request_response`. All are required. The response is `null` without a
  pending request; otherwise it binds the current request's `{ref, sha256}` and
  addresses every item exactly once. Partial or unavailable answers name gaps.
- Writing adds `kind` and `evidence`, then exactly one payload: `article`;
  `narrowed_article` with `article` and `{scope, reason, gap_ids}` narrowing;
  `investigation_request` with `{reason, items}` request; or `unresolved` with
  `reason`, `gap_ids` and `revisit_condition`. Unresolved gaps must all be essential
  and unavailable. Only article variants may add `assets`. Contract 5 also requires
`reader_pass` on both article variants; contract 7 retains that requirement.
- Any stage can instead return exactly `schema_version`, `expected_inputs` and
  `blocked: {reason, evidence_refs}` for a detectable prerequisite failure. It
  records no editorial verdict.

The [investigation practice](../gazette/practices/investigate.md#return-contract)
and [writing practice](../gazette/practices/write.md#return-contract) specify every
nested field and reference rule. Writing rejects new sources, experiments, findings
and fields from another variant. Citations must name admitted source descriptors,
and figures must use PNG bytes supplied in the same writing return. This enforces
the return boundary; unrestricted agents are not prevented by an OS sandbox from
reading other material, so the practice also governs their actions.

Requests are immutable artifacts under `stories/<story>/investigation-requests/`.
They record the root record revision, base dossier `{ref, sha256}` and
`origin_stage` (`write` or `edit`) with `return_ref`. The response in the next investigation dossier records the
request `{ref, sha256}` and its own `return_ref`. These links use saved returns
and record binding rather than a separate assignment pair. Dossier predecessors
and retained returns support the active exchange and interruption recovery.
After delivery, decline or abandonment, temporary editorial and execution material
is removed. Publications carry their final article, account and source support;
current beat knowledge keeps durable references without drafting history.

The coordinator alone writes the root record. In contract 7,
`gazette.outcome check` fully validates find, commission, investigate, write and
edit without writing artifacts; challenge retains narrower preflight checks. The stage
runs its supplied check command before exiting. Acceptance still belongs to the
coordinator after the whole process group exits successfully. An exit status or
valid JSON alone establishes no editorial acceptance.

## Compatibility and continuation

This design introduced contract 4. Current work uses contract 8, which refuses
unfinished legacy stages, pending invocations and undelivered approvals. Finish
legacy work with its own release (`743f8c6` is the last contract-7 release;
`84ec22f` the last contract-6 release; `19b8cd8` the last four-stage release).
There is no legacy migration or reinterpretation of old returns.

Current continuation accepts settled contract-7 or contract-8 sources after
delivery and cleanup; it is the only path from contract-7 history into a
contract-8 newsroom. It carries independently verified publications and current memory into a
fresh newsroom without execution or approval authority or a `history/` archive.
Resolve uncertain effects and approved-but-undelivered work in the source first.
The command imports and immediately continues the requested cycle. Earlier public
pages remain usable independently of their newsroom.

The old `[agent]` table is refused with a migration diagnostic, including when
both `[agent]` and `[agents]` appear. Configure a catalog path, an effort choice
and all six stage types explicitly; Gazette never silently spreads one concrete
model across them. There is no legacy execution lane or content-addressed runtime
bundle mechanism. Installed practices and helpers that differ from this release
cause refusal before new work; retain the original release to finish active work,
then continue retained memory into a fresh newsroom only when the source is a
settled, cleaned contract-7 or contract-8 newsroom.

## Verification and delivery boundary

Repository tests exercise the five resolutions and effective launch settings with
fake harnesses, including fixed effort, catalog changes, invalid configuration and
saved launch provenance. They cover repeated investigation requests beyond the old
invocation limit, retained evidence and corrections, narrowing, unresolved-to-edit,
closed writing returns, stale inputs, interruption and recovery, and exact preview
approval and publication protections. They establish implementation behavior,
not editorial quality or real-provider model service.

Catalog extraction and installation belong to Method and Babbie, with their own
consumer and placement verification. Gazette's delivery target remains integrated
Radicle `main` served by the established seed. This design does not itself authorize
deployment or a live reporting trial. Catalog source and installation paths,
return shapes and legacy continuation are settled decisions, not open planning work.
