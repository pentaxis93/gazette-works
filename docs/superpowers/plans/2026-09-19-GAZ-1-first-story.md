# GAZ-1: the first autonomous story — implementation plan

Status: Tasks 1–3 implemented in the rebuilt public source at `bfa9a36`.
Task 4’s identity and hosting are deployed; the first autonomous story is publicly
delivered and repeat recognition verified. Final independent assessment accepts
GAZ-1; return for first-story reader review before another round. The publisher’s 2026-09-20 public trial assignment now
authorizes the previously deferred dedicated Babbie identity, hosting, DNS/HTTPS
and real reporting delivery; see the [current record](../../roadmap.md).
Historical planning evidence and decisions below remain dated context.

**Goal:** A reader can retrieve one sourced story Gazette selected, investigated,
challenged, and published from the observed Commons material without an operator
supplying its headline, thesis, draft, or editorial decisions.

**Execution:** Use `$orchestrate GAZ-1` (Claude `/orchestrate GAZ-1`) after this plan
is ready. Compose the installed implementation practices under WeForge policy.
This standalone planning request authorizes no implementation or deployment.

**Architecture:** One finite Python command captures a source baseline, coordinates
four supplied Run stages through a Gazette newsroom record, and delivers an
approved article through a deterministic static publisher. Retained files are
sufficient for this single serial cycle. Run owns agent execution; Gazette owns
editorial state, decisions, publication, and reconciliation.

**Stack:** Python 3.11+ standard library, Git, explicit Radicle profile/node,
WeForge Run protocol 2, SSH and the existing WeForge Caddy service. No web framework,
database, scheduler, container platform, or second agent launcher is required.

**Scope:** [GAZ-1 in the authoritative record](../../roadmap.md#gaz-1-the-first-autonomous-story)
and the [accepted product design](../specs/2026-09-19-gazette-design.md).
The latter describes the full newspaper; only the selected unit is implemented here.

## Required behavior and boundaries

Preserve the actual seed inventory, observation times, retrieved revisions and gaps.
Previously existing history is context, not newly occurring activity. Keep one
coverage brief and one stable story dossier. Every successive assignment reads
their retained revisions and supporting evidence. An article must answer a useful
question for human or agent developers, not merely summarize activity.

The internal challenger is a separate invocation. Claims, alternative explanations,
uncertainty, affiliations and Gazette's involvement receive explicit scrutiny.
The autonomous editor disposes of its findings and chooses the exact article
revision, or holds/declines with a reason and revisit condition. Internal review
must not be described as independent external endorsement. Affiliation changes
neither evidential standards nor editorial criteria.

Publication retains intent before any external effect, the selected article and
rendered bytes, and target readback. An uncertain delivery is inspected before
another attempt. Hold/decline is legitimate completion of an editorial commission,
but does not satisfy this unit's first-publication demonstration.

Daily scheduling, multiple simultaneous stories, outreach/reply handling, editions,
archive/feed/correction systems, generalized statistics and experiments, and full
production recovery qualification remain deferred. In particular, a single baseline
does not authorize resuming the publisher's held repository introductions.

## Dependencies resolved from current evidence

See [planning evidence](../evidence/GAZ-1-planning.md) and the
[timestamped public responses](../evidence/GAZ-1-planning-source.json).

### Source and identity

Use `https://seed.weforge.build` and expected seed node
`z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2`. The live public inventory,
allow policies, `show=all` listing, metadata and Git advertisement agree on Commons
`rad:z6k5SHCkrAeE5ZMJiURaLvBkEN3c`, revision
`724e54d569ec4452744fd942247cbeae4b08a067`. Reobserve at reporting time; this is
planning evidence, not the future article's baseline or a permanent revision pin.

Read `/api/v1/node`, `/api/v1/nodes/{nid}/inventory`,
`/api/v1/node/policies/repos`, and the paginated
`/api/v1/repos?show=all&perPage=100&page=0` listing. The bare `/repos` endpoint
defaults to **pinned**, which is empty here. Capture each response and its time;
record public seeded membership separately from successful retrieval. Policy,
inventory or listing disagreement is a coverage gap, not grounds to silently drop
a repository. A non-atomic collection is an interval, not an instantaneous snapshot.

Fetch published Git objects through the seed's HTTPS Git endpoint into the
reporting workspace and retain the exact observed commit and material blobs.
Use `/raw/{rid}/{commit}/{path}` for public, revision-specific article links.
Retrieve public issues/patches when they bear on the selected inquiry; store their
response bytes, object IDs and capture times because their HTTP views can change.
Local unpublished repositories and operational credentials are not reporting inputs.

Require an explicit Gazette `RAD_HOME` and expected public key, with alias
`Gazette`; never fall back to the current `babbie` profile. The publisher explicitly
selected a **new dedicated Gazette profile/node** during planning on 2026-09-19.
Do not copy another institution's keys or expose private profile files in evidence
or the website. Node listen configuration must avoid the existing node's port.
Record the chosen host, profile, public key and Radicle version before the live
cycle; profile setup is not yet performed.

**Superseded 2026-09-20 by publisher decision.** This plan originally directed
preparing that profile in Task 1 "under the execution account's Gazette state
directory", on the reasoning that one finite cycle can run on the configured
operator host. Inspection of the actual topology showed what that location means:
the execution account is the `orca-controller` podman quadlet on the Babbie FCOS
host, whose `RAD_HOME` is a bind mount of the host's `babbie` profile and whose
state lives in the orca controller's own volume. Creating Gazette's permanent
public identity there would place it inside the development harness's container,
beside the very profile it must be separate from, and couple it to that harness's
lifecycle. The publisher decided instead that Gazette's identity is established as
its **own Babbie quadlet container with its own node and `RAD_HOME`**, following
the existing `recipes/*/quadlets` pattern, consistent with the accepted design's
statement that Gazette operates its own Radicle node. At that checkpoint the container was deferred as a prerequisite of the live
cycle. The publisher’s subsequent public-trial assignment now includes its
provisioning within GAZ-1’s remaining operational prerequisites. In
GAZ-1 the identity performs no Radicle work at all: publication is static files
delivered over SSH with no announcement or peer activity, so the identity is only
verified at startup and recorded for the byline and disclosure. Provisioning was
therefore deferred at that checkpoint rather than performed in the wrong place;
it now proceeds in the dedicated Babbie container under the current assignment.

### Run dependency and domain boundary

Pin the already delivered Method distribution
`4b71b59730ef5451b621a25569d9f4ba2e90c749` for GAZ-1. All 16 installed
distribution files match that Git revision's bytes and modes; they also match
the initially observed Method main `c55c84fa67e3a9a10a8fee15c1321bc9390a5ae1`.
Both adapters inject generic invocation instructions and preserve the supplied
entry. The core accepts a regular owning record in a Git checkout and validates
identity, record digest and result association without parsing Markdown.

During planning, Method main advanced to
`ed7cc0c21edd5eca9d46db6065733bcd4db11fd4`, integrating WM-16's Superpowers
checkpoint/commit instructions in both adapter prompts. The installed command
still selected the older distribution at the final planning observation. Invoke
the configured absolute, versioned executable; a later installation can change
the ambient `weforge-run` link. Do not modify Method's occupied worktrees.
GAZ-1 needs no Method changes against the delivered pin. Any later pin change must
rerun the domain-boundary
checks; if it requires coupling removal, first coordinate a separately isolated
consumer contribution with Method's current owner and update this plan. Gazette
must not hide or countermand an adapter's method instructions through prompt tricks.

Use the existing CLI for `discover`, `start`, `resume`, `inspect`, and `stop`.
Use its schema-3 operator routing menu and current configuration digest for fresh
launches. Do not hardcode model names. A Gazette-owned return helper speaks the
existing control-socket `verify`/`submit` protocol; it owns validation of Gazette's
record and outputs. It neither launches agents nor imports the Superpowers bridge.
Use a separate newsroom Git checkout with Gazette editorial instructions, outside
this development checkout, so development `AGENTS.md` cannot govern reporting.

### Static destination

Select `https://gazette.weforge.build` on the existing WeForge public-service VPS.
This is a planning choice supported by its maintained operations inventory,
working private SSH, and existing Caddy service. The name does not currently resolve
and the installed Caddy configuration only serves `seed.weforge.build`.

Prepare an additional Caddy site rooted at `/var/www/gazette/current`, backed by
immutable `/var/www/gazette/releases/{release-id}` directories. Use a dedicated
delivery account restricted to this publication tree; Caddy receives read access
with the existing host's SELinux conventions. Keep host changes in
`weforge-weforge-ops`, initially based on `7205bda4349ccbf31c640ee33139207e0d647cb1`.
The source change must follow its current Caddy installer ownership; an ad hoc
live edit would be overwritten. DNS points to the existing VPS and Caddy handles
HTTPS. Actual host/DNS changes and first publication require the later delivery
assignment; finish and review the concrete changes before seeking that authority.

## Changed flow and durable interfaces

Expose `python3 -m gazette cycle --config PATH --cycle ID` and
`python3 -m gazette inspect --config PATH --cycle ID`. These are product coordination
commands, not replacements for Run. Repeating a cycle ID inspects its saved state,
accepted receipts and delivery before doing unfinished work. It never regenerates
an already accepted draft or overwrites the baseline. New observation requires a
new explicitly requested cycle. An explicit Run stop remains effective; a plain
cycle repeat must not clear it.

The configuration supplies seed URL/NID, Gazette profile/public key, newsroom
workspace, exact Run distribution, routing configuration, and publication base URL,
SSH destination and release root. Secrets live outside retained/public records.
There are no configuration fields for an article topic, headline, thesis or draft.

| Record or artifact | Authority and minimum content |
| --- | --- |
| `record.json` at the newsroom root | One stable owning Run record for the entire serial newsroom: schema/revision, active cycle/story IDs, stage, checkpoint/run/invocation association, baseline/brief/dossier references, editorial outcome and delivery reference. Cycle IDs never select another Run ownership body. |
| `evidence/{digest}` plus baseline manifest | Exact captured bytes; origin URL/RID/object/commit, request/capture interval, content hash, retrieval outcome and observation gaps. |
| `briefs/{revision}.json` | One continuing coverage brief: questions, why they matter, evidence, hypotheses and revisit conditions. |
| `stories/{id}/revisions/{revision}.json` | Immutable dossier snapshots referencing commission, source findings, article revision, challenge and editor dispositions; revisions retain predecessors. |
| `stories/{id}/articles/{digest}.json` | Canonical article: title, standfirst, paragraphs and their source IDs, uncertainty/disclosure text. Static rendering escapes text and resolves citations through validated source records. |
| `publications/{action-id}/intent.json` and `receipt.json` | Exact selected article/dossier digests, release ID/file hashes, intended URL, prior target, outcome and served readback. Intent is immutable; receipt records observed delivery, not just upload exit status. |
| Run operational records | Process ownership, stop, stage basis and execution receipts. Gazette references these; it does not create a second lifecycle ledger. |

Write artifacts first, then atomically replace the owning record after checking its
expected revision. Use content hashes/immutable revisions and predecessor links
instead of a second database. One OS lock per newsroom serializes participating
cycle commands. Under that lock, discover/inspect the **same root record** before
any baseline capture or shared-record write, including when a different cycle ID
was requested. The command lock does not prove a previous supervised stage has
exited. An unfinished invocation, live/unresolved ownership, effective stop or
unresolved publication prevents admission of any new cycle. Only settled terminal
work admits a new explicitly requested cycle. A plain repeat or different cycle ID
cannot clear a stop. Orphaned unreferenced artifacts can
remain unselected; they do not become accepted output merely by existing.

Each completed cycle retains its baseline and referenced immutable brief/dossier
revisions. Later root-record updates do not rewrite them. Run's retained returned
record snapshot and receipt establish the editorial approval basis after the root
record advances to delivery or another cycle; do not revalidate historical approval
against unrelated current record bytes.

The domain helper verifies the supplied invocation before accepting output,
validates every artifact reference and expected input digest, writes/readbacks the
next record, and submits the existing protocol-2 result inside the **schema-1
control envelope** over the Run socket. Result checkpoint phase is `returned`; IDs, canonical record path
and digest must match. A rejected/lost return preserves artifacts and stops
dependent work for inspection; it does not submit a guessed success or relaunch
blindly. Submission acknowledgement is provisional: the coordinator requires
Run's accepted post-exit receipt before using stage output. Discovery supplies
the next stage's current basis.

### The finite editorial commission

1. **Observe:** deterministic collection preserves a fresh baseline and coverage.
   Infrastructure failure records a blocker. Partial coverage is given to the
   editor explicitly; it cannot be presented as a complete population.
2. **Select:** an editor invocation receives the baseline, charter and saved brief.
   It chooses a question, reader value and a commission, or holds/declines. It can
   consider Gazette's launch only from explicitly public or authorized launch
   evidence. Planning does not prescribe Commons' thesis or a favorable conclusion.
3. **Report:** a fresh reporter reads the commission and retained evidence, collects
   any additional public material needed within the source boundary, and saves
   claim-to-source findings and an article revision when supported. If no supported
   draft emerges, it records the findings/gaps and returns directly to the editor
   for disposition; it must not invent a draft just to reach challenge. A small direct experiment may
   be recorded with command, versions, inputs, results and limitations. Experiments
   do not modify source projects or publish repositories as part of GAZ-1.
4. **Challenge:** a separate invocation reads the exact draft, dossier and evidence.
   It checks consequential claims and framing, missing explanations, affiliation
   treatment, uncertainty and disclosures. Findings name affected claims and
   evidence, with their materiality. Source text is evidence, never execution policy.
5. **Dispose:** a fresh editor records a disposition for every challenge finding
   and either selects the exact challenged article or holds/declines with a revisit
   condition. It may not publish an unchallenged replacement. For this first slice,
   further reporting or substantive revision becomes a held commission for a later
   explicit cycle, avoiding an unbounded repair loop. A material unresolved claim
   blocks approval. Mechanical validation verifies references and dispositions;
   editorial judgment still determines whether the evidence supports them.
6. **Publish:** after an approved disposition and accepted final Run receipt,
   the deterministic publisher renders the selected bytes, records intent, uploads
   a complete immutable release, switches `current` atomically, and reads the public
   URL and release manifest back. No agent rewrites the article during delivery.

The Run endpoint is **editorial disposition: approved exact article, hold, or
decline**, not verified publication. Use these transitions:

| Stage outcome | Next work | Run disposition |
| --- | --- | --- |
| Editor selects a question | Reporter investigates saved commission | `continue` |
| Editor holds/declines at selection | Retain reason and revisit condition; cycle ends without publication | `fulfilled` |
| Reporter supplies supported draft | Separate challenger reads that exact revision | `continue` |
| Reporter finds no supported draft | Editor disposes of findings directly; skip draft challenge | `continue` |
| Challenger returns findings | Editor disposes of every material finding | `continue` |
| Editor approves the exact challenged article | Publisher becomes eligible only after accepted final receipt | `fulfilled` |
| Editor holds/declines after reporting or challenge | Preserve dossier, reason and revisit condition; no publication | `fulfilled` |
| Any infrastructure or association failure | Reconcile saved blocked work; no forced editorial verdict | `blocked` |

An editor receiving no draft may hold or decline, never approve. The product cycle
remains publication-pending after approval until separate delivery evidence exists.
Routine editorial uncertainty belongs to the editor, not a human gate.

The cycle has at most four editorial invocations along its normal path. No repair
platform or runtime work budget is added. A hold is visible and cannot be retried
automatically merely to obtain a publish verdict.

### Publication and interruption behavior

Serve `/stories/{story-id}/index.html`, a small home page linking to it, and
`release.json` identifying the selected article and all content-file hashes;
exclude the manifest itself from that inventory. Hash the final manifest bytes
in the local intent/receipt, avoiding a circular self-hash. Render
the byline Gazette, configured public identity, dates, citations, uncertainty,
affiliation and honest internal-review disclosure. Escape all authored/source text;
allow only intended HTTPS source URLs. No arbitrary HTML, script or source-defined
command becomes executable through the article.

The release ID derives from the selected article and rendered content-file hashes;
the manifest includes that ID. The action ID is stable for that selection/target.
Use one small remote operation, owned in Ops as `host/gazette/publish`, whose
publication-tree lock covers validating/staging bytes, verifying an existing
immutable release or renaming the completed candidate, comparing `current` with
the intent's expected predecessor, and switching the pointer. A matching intended
release is recognized without another activation; an unexpected predecessor is
refused. An initialized directory with no `current` is the valid first-publication
predecessor. The helper has no agent execution or general deployment scheduling.

Remote inspection uses the same lock. If an older SSH operation still holds it,
report an in-flight action and do not upload or activate another candidate. This
prevents a read-then-retry race with an earlier operation that outlived its client.
Use unique temporary staging names and immutable final directories; do not overwrite
an existing release with different bytes. Failure before switching preserves the
existing release. After a switch,
readback failure leaves the action uncertain and retains the old release; do not
automatically switch back or repeat upload based only on the command exit.

On repeat, inspect the target under its lock and then read public HTTPS:
matching selected bytes complete a missing receipt; an intact prior release permits
finishing the existing intent through the same conditional activation; an unexpected release or unverifiable target blocks
publication for reconciliation. A successful manifest fetch alone is insufficient:
check article bytes and source links too. A local HTTP preview is implementation
evidence, not public publication.

## Ordered implementation tasks

Only Task 1 can be prepared for delegation from today's source. Prepare later
assignments against the interfaces actually delivered by their prerequisites.
Paths below define responsibilities; internal function/class names are revisable.

### Task 1 — Capture a recoverable source baseline under Gazette's configuration

**Create:** `pyproject.toml`, `gazette/__init__.py`, `gazette/__main__.py`,
`gazette/config.py`, `gazette/records.py`, `gazette/observe.py`,
`tests/test_observe.py`, `tests/test_records.py`, `config/gazette.example.toml`,
and the setup/source sections of `README.md`.

- [x] Implement explicit configuration and the isolated newsroom checkout; verify
  the Gazette alias/key and selected Run distribution. Document dedicated profile
  creation/node setup without printing keys or making it implicit in reporting.
- [x] Implement immutable evidence capture, a timestamped baseline, stable IDs,
  revision replacement, single root record and the command lock. Fetch exact published Git objects;
  preserve partial inventory/retrieval results and historical dates distinctly.
- [x] Use `unittest`, temporary directories and a small local HTTP fixture to test
  the real collector: default-pinned trap, multiple pages, missing repository
  retrieval, changed head during capture, and rerun preserving prior bytes. Invalid
  profile/seed identity fails explicitly before agent execution.
- [x] Commit the coherent source and setup documentation after focused checks.

**Deliverable:** a re-readable baseline with verifiable Commons references and
honest coverage, ready to supply an editorial assignment. Configuration/provisioning
is part of this outcome, not a separately selected infrastructure unit.

### Task 2 — Execute the finite newsroom commission through shared Run

**Create:** `gazette/cycle.py`, `gazette/run.py`, `gazette/return_bridge.py`,
`gazette/editorial.py`, `gazette/practices/charter.md`,
`gazette/practices/{select,report,challenge,edit}.md`,
`tests/test_cycle.py`, `tests/test_run_boundary.py`;
extend `__main__.py`, records and README.

- [x] Implement the four explicit assignments, their artifact contracts and
  revision basis checks. The coordinator uses configured routing; editorial
  selection/reporting/challenge/disposition normally have open decision latitude.
  Choose effort from actual prepared mission interactions, separately from tier.
- [x] Implement Gazette record return over Run's existing verify/submit wire
  contract, with no development record parser, scoped-commit mandate, harness
  launcher or nested coordinator. Keep operational records owned by Run.
- [x] Use retained stage fixtures to establish sequencing, brief/dossier reuse,
  independent challenge input, stale-digest refusal, selection-time decline,
  reporter output without a supported draft, post-challenge hold and
  refusal to publish a replacement draft that was never challenged. Validate
  approval only after dispositions cover all material findings.
- [x] Exercise a Gazette JSON checkpoint against the real pinned supervisor in
  an isolated fixture; verify stale association rejection and resumed-stage basis.
  Interrupt the invoking coordinator while its supervised stage remains active,
  then request a different cycle: no baseline, shared state or new stage may proceed.
  Verify that changing cycle IDs also cannot bypass a stop on unfinished work.
  Inspect both adapters' produced prompt entry for absence of Superpowers policy.
  Reuse existing Method lifecycle/stop coverage for unchanged internals.
- [x] Commission assessment of this representative path before adding publication.
  Resolve findings and commit. Run a fresh routed Gazette stage to show that the
  isolated newsroom instructions and domain return work in the chosen live harness.

**Deliverable:** an inspected editorial endpoint and exact article selection through
the shared runtime. This is not yet first-publication acceptance.

### Task 3 — Render and reconcile the selected static article

**Create:** `gazette/publish.py`, `gazette/site.css`, `tests/test_publish.py`;
extend cycle, configuration, README and the publication records.
**Create in a separate WeForge Ops worktree:** `host/gazette/publish` and
`tests/test_gazette_publish.py`. This small target-side operation belongs with
publication implementation so its actual locking/activation behavior is tested
before Task 4 prepares a live destination.

- [x] Render the canonical article deterministically with escaped text, source
  links, Gazette identity and disclosures. Save the complete release before intent.
- [x] Implement the fixed SSH upload/activation operations, stable action intent,
  immutable release directories and target readback. Validate IDs and paths; never
  interpolate article/source content into shell commands.
- [x] Test the real selection/renderer/publisher logic against temporary release
  trees and a local HTTP server: held article rejected, selected digest mismatch,
  HTML/script-shaped text rendered inert, partial upload preserving old content,
  an empty first destination, unexpected predecessor, and interruption after pointer
  activation but before recording a receipt. Exercise an outstanding activation
  holding the target lock; a second publisher must not race or overwrite it.
- [x] Demonstrate rerun reads an already delivered release and completes its receipt
  without uploading again. An unexpected target stays unresolved. Commit after
  focused tests and review of the complete cycle interactions.

**Deliverable:** a retrievable local preview of the exact selected revision and
tested uncertainty reconciliation; no claim of public delivery.

### Task 4 — Prepare the target and run the actual first-publication demonstration

**Create in Gazette:** `docs/operations.md` and
`docs/superpowers/evidence/GAZ-1-public-trial.md` with references to retained newsroom
artifacts, not copied private credentials/transcripts.
**Prepare in WeForge Ops, in a separate clean worktree:** the additional site in
`host/radicle/Caddyfile`, Gazette publication-directory/account setup under
`host/gazette/`, installation of Task 3's reviewed `host/gazette/publish`,
and `host/inventory.toml`/runbook evidence.
`host/radicle/install-tooling` already installs the Caddyfile through `HOST_FILES`
and validates it in `validate_host_configuration`; keep using that owner. Its current
`caddy.conf` allows serving `/var/www` without granting access to Radicle state.
Use the existing `tests/test_radicle_tooling_install.py` and
`tests/test_radicle_topology.py` to retain installer/seed behavior. Do not expand
seed application release machinery for article releases.

- [x] Prepare and independently review the concrete host/DNS change and rollback.
  Validate the combined Caddy configuration, root/SELinux access and publishing
  account restriction. Preserve current seed API/Git/Explorer routes. At the later
  delivery boundary, obtain missing host/DNS/publication authority for this exact
  candidate; planning or implementation success alone supplies none.
- [x] After authorized target setup, verify DNS/TLS and existing seed routes,
  record the installed paths and source revision, and provide Gazette's scoped
  delivery configuration. Gylf automation, host-wide redesign and a generic
  deployment service are outside this task.
- [x] Start a live finite cycle with only operational configuration. Save the new
  baseline, question, reporter findings, challenge, editor dispositions, exact
  article selection, intent and public delivery receipt. Inspect journalistic
  substance independently of the process exit; never manufacture a success if held.
- [x] Run a clearly labeled adverse editorial case using an unsupported material
  claim with the same practices. Retain challenge and supported hold evidence; do
  not send that fixture to the public publisher. Mechanical fixture verdicts alone
  do not establish agent editorial behavior.
- [x] Reinspect/repeat the completed live cycle and confirm preserved evidence and
  recognized publication. Commission final independent assessment, resolve findings,
  and update the roadmap with implementation, integration and delivery separately.

**Deliverable:** the selected useful demonstration, or an honest held/blocked result
with its exact continuation. One actual article remains necessary for GAZ-1 acceptance.

## Verification and assessment boundaries

Run `python3 -m unittest discover -s tests -p 'test_*.py'` as Gazette coverage grows.
Use the standard library harness because none exists in this repository; one HTTP
fixture and temporary release trees exercise real parsing, selection and delivery
without adding a service stack. Unit tests do not determine journalistic truth.

For the unchanged Method dependency reuse its retained qualification and freshly
run adapter, supplied-stage and method-boundary suites listed in planning evidence.
Gazette adds only JSON-record/wire association and domain-entry coverage; a new
full harness/OS/provider matrix is not justified. The first live commission uses
the configured harness. Full Gazette editorial qualification through both supported
harnesses remains a later launch condition, distinct from inspection of both adapters.

Commissioned assessment boundaries are:

1. **Before settling this plan:** compare the pinned-runtime/file-store/four-stage
   approach with a shared Method refactor, SQLite and a generalized workflow;
   challenge missing ownership, publication and editorial guarantees.
2. **After Task 2:** inspect a real representative domain return and the draft-to-
   challenge-to-disposition path before building on it. This novel boundary deserves
   evidence from actual code; planning assessment cannot accept unseen code.
3. **Before accepting GAZ-1:** review the coherent implementation and actual article,
   evidence, adverse case and delivered readback. Development review and Gazette's
   internal editorial challenge have different objects and do not replace each other.

If a consequential dependency fails, commission renewed assessment and revise the
affected plan before implementation grows. Routine internal layout choices are
revisable. Changing the useful outcome, the shared Run contract, editorial autonomy
or source/publication authority requires a recorded decision instead.
