# Semantic agent routing and separate investigation and writing

Gazette should spend its strongest authoring and reasoning capability on choosing
stories and writing them, while using general capability for investigation,
challenge and editorial disposition. Each newsroom stage has a configured semantic
agent type. A shared catalog resolves those types to current harnesses and models,
so a change of model generation does not require a Gazette code change.

This document records the agreed editorial design and proposes the configuration
and integration details below. It describes intended behavior, not an implemented
capability. The current [runtime documentation](../README.md) remains the guide to
the existing four-stage cycle.

## Stage assignments

| Stage | Type | Responsibility |
| --- | --- | --- |
| Commission | `advanced` | Choose the story, its reader value and the investigation's question. |
| Investigate | `general` | Gather sources, test claims and assemble the evidence dossier. |
| Write | `advanced` | Develop a complete sourced article from the dossier. |
| Challenge | `general` | Independently examine the exact article and its supporting evidence. |
| Edit | `general` | Resolve findings and approve the exact article, hold or decline. |

These are preconfigured assignments, editable in Gazette configuration. Gazette
does not dynamically classify assignments or embed a stage-to-model table in code.
The initial assignments are deliberate editorial choices; development practices
do not determine Gazette's editorial review policy.

## Shared catalog and consumer configuration

Extract the semantic catalog currently located in Orchestrate's `routing.toml`
into an ordinary configuration artifact outside the development skill directories.
Both Orchestrate and Gazette consume the same installed catalog. Preserve the
existing type names and concrete mappings during extraction. Describe each type's
capability independently of a development role.

The catalog contains a format version and `tiers` entries with a description,
harness, model and optional fixed effort. Orchestrate's development selection
guidance, including its review restrictions, stays with the development practices.
Its command templates can also stay with that consumer: Gazette already owns its
Codex and Claude launch adapters, process lifecycle and output handling. Sharing
the type vocabulary does not require a shared process supervisor or routing service.

Proposed Gazette configuration:

```toml
[agents]
catalog = "/absolute/path/to/agent-types.toml"
effort = "high"

[agents.stages]
commission = "advanced"
investigate = "general"
write = "advanced"
challenge = "general"
edit = "general"
```

The path is illustrative, not a deployment location. The supplied example contains
all five assignments. An explicitly supplied table must name every stage and use
existing catalog types. There is no implicit fallback for an invalid assignment.
Omitting agent configuration preserves observation-only operation.

The proposed `effort` setting supplies effort when the selected catalog type fixes
none. A catalog type's fixed effort takes precedence. `high` retains the current
Gazette example's choice; it is a proposed default, not a new editorial requirement.
Model capability and effort remain separate settings.

Load and validate a catalog snapshot for each cycle command. Resolve each launch
from that snapshot and save its semantic type, effective harness/model/effort and
catalog identity with the existing launch facts. Configuration changes take effect
on a subsequent command; recovery of an already launched invocation uses its saved
facts. Unsupported settings or unavailable harnesses fail explicitly without
substitution. Requested settings do not prove which model a provider served.

Method can continue maintaining the catalog's source, but its delivery must place
the catalog independently of skills. Update the host placement consumer and both
readers together. Exact source and installation paths belong in the implementation
plan after examining the placement code. Gazette's runtime does not invoke or
load development practices.

## Investigation and writing

Commission creates the saved assignment and initial dossier. Investigation returns
retained sources, tested claims, findings, contradictions, limitations and open
questions. It produces the evidence basis for writing, without requiring an article.

Writing reads that dossier and its retained evidence. It owns narrative structure,
explanation, prose and presentation, including supported visual elements. Each
material article claim must remain associated with dossier evidence. Reading that
evidence is part of writing; gathering additional evidence belongs to investigation.

When the dossier is incomplete, the writer returns a saved investigation request
explaining what is missing, why it matters and what needs to be established. It
does not turn the question into an informal source check. The coordinator sends
the request, commission and current dossier to investigation.

Investigation returns an updated dossier addressing each request or explaining
why it could not be resolved. Preserve earlier dossier revisions, evidence and the
request-response association. Findings may be corrected or superseded with reasons;
preserving evidence does not require preserving a disproved conclusion as current.
The writer resumes from the updated dossier. This loop continues as necessary to
produce a supported story, with no launch allowance, round cap or automatic pause.

If investigation establishes that essential evidence is unavailable, the limitation
must be explicit. Writing may narrow the article to a useful supported account
within the commission. If that cannot fulfill the commission, the unresolved work
goes to edit for hold or decline. An evidence limitation is an editorial input,
distinct from a failed agent process or missing operational prerequisite.

Only a completed article proceeds to the existing rendered-preview and challenge
boundary. Challenge examines the exact article and dossier. Edit may approve only
the exact reviewed article with material findings disposed of. Publication and
readback remain downstream of that approval. This change does not add a separate
post-challenge rewriting loop.

## Coordinator and compatibility

The coordinator remains the only root-record writer. Add distinct investigation
and writing states and validated returns, plus the writer's return-to-investigation
transition. Save requests and updated dossiers as durable artifacts. Bind every
return to its assignment and expected input digests so stale writing or investigation
results cannot replace newer evidence or advance the wrong stage. Agent exit alone
continues to establish no editorial acceptance.

The existing `select` implementation supplies commissioning behavior; the existing
`report` implementation and practice must be divided by responsibility. Preserve
article schemas, source retention, claim validation, preview integrity, independent
challenge and publication guarantees through that division.

Introduce an explicit editorial contract version for the changed transitions.
Historical articles and settled records retain their bytes and meaning. The
implementation plan must define how an unfinished legacy reporting commission
continues without reinterpreting an old return as a new investigation or writing
return. Likewise, make migration from the old single `[agent]` configuration explicit;
do not silently assign its one concrete model to all five new stages.

The GAZ-6 statement prohibiting Gazette from reading Method's routing configuration
must be revised alongside this work. The new dependency is the shared agent catalog.
The separation of production editorial practices from development practices remains.

## Verification and delivery scope

Demonstrate the five configured type resolutions and exact effective launch settings
with fake harnesses, including fixed effort and invalid catalog or stage entries.
Show that changing a catalog model changes launches without changing Gazette code.

Exercise a successful article, a writer request followed by further investigation
and successful writing, multiple investigation returns without an artificial cap,
and unavailable evidence leading to narrowing or editorial hold/decline. Verify
that writing cannot return newly gathered sources through its outcome contract.
That contract check supports the responsibility boundary; it is not an operating
system restriction on an unrestricted agent.

Cover stale returns, interruption and recovery at both directions of the new loop,
preserved evidence and request history, and approval/publication of the exact
challenged article. Retain applicable process-lifecycle and publication tests.
Verify that Orchestrate still resolves the shared catalog and that host installation
makes the same catalog available to both consumers.

The implementation spans Gazette, the catalog and development-skill source in
Method, and the host placement consumer. This design does not authorize deployment
or a live reporting trial. Remaining planning decisions are the catalog's source
and installation paths, concrete return schemas and legacy continuation strategy.
