# Running the public test newspaper

Gazette runs one commission at a time. Configuration supplies its territory,
identity and delivery destination; its agents find a story, commission reporting,
investigate, write, challenge and finish the story for publication or decline it.
The current site is <https://gazette.weforge.build>. Writing and editing can request
specific investigation within the commission, without a round cap or promise of
publication. The editor can repair and improve the challenged draft, then render
and read the final page before approval. Its revisions require no second challenge.
Unavailable essential evidence calls for useful narrowing or decline; edit has no
hold decision.

## Installed services

Gazette's Radicle identity lives in its own rootless `gazette-node.service` Quadlet
on Babbie. Babbie Ops owns `recipes/gazette/`; use that recipe and its README for
preparation, startup and public-profile export. The node's only persistent mount
is `/var/mnt/stores/gazette/radicle`. Its alias is `Gazette`, and its DID is
`did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`.

The reporting runtime can verify that identity using
`/var/home/core/src/.gazette-radicle-public`, which contains only `config.json`
and `keys/radicle.pub`. It has no signing key or node-control authority.
Future publication-repository authorship must use Gazette's own node; that capability
remains future work.

WeForge Ops owns the public VPS account, Caddy declaration, SELinux rules and
`/usr/local/libexec/weforge-seed/gazette-publish`. Follow its `host/gazette/`
runbook and `host/radicle/install-tooling`; do not edit the generated live
configuration. DNS points `gazette.weforge.build` to `162.19.220.109`.
The reporting runtime's `gazette-publication` SSH alias uses a dedicated restricted key.
It can inspect or conditionally activate releases under `/var/www/gazette`.
It cannot run arbitrary commands or forward connections.

Inspect without changing the target:

```sh
ssh gazette-publication /usr/local/libexec/weforge-seed/gazette-publish inspect --root /var/www/gazette
```

Caddy serves the atomically selected `current` release. No story is served before
that pointer exists. Keep the fixed-root wrapper and immutable releases intact;
a failed or uncertain client readback requires inspection of saved intent and
target state before another activation.

## Run a trial

Copy [the example configuration](../config/gazette.example.toml) to an absolute
configuration path. Supply the full `did:key:…` value. Under `[agents]`, set
`catalog` to `/var/lib/orca/.config/weforge/agent-types.toml` inside the Orca
controller. Babbie installs it from Method's `config/agent-types.toml`; its
host-side placement is
`/var/mnt/stores/orca/controller-profile/.config/weforge/agent-types.toml`.
Gazette requires an absolute path visible to its runtime; TOML paths do not expand
`~`.
Assign all six `[agents.stages]` keys: `find`, `commission`, `investigate`, `write`,
`challenge` and `edit`. The keys match the internal stages and practice filenames.
The example uses `advanced` for finding and writing, `general` for the rest.
`effort` defaults to `high`; a catalog type's fixed effort takes precedence.

All six assignments must resolve, and their Codex or Claude executables must be
on `PATH`, before new work is admitted or a newsroom created or imported.
Gazette refuses invalid assigned settings without substituting models or harnesses.
It snapshots the catalog once per command that may launch stages and retains the
bytes under `catalogs/<sha256>.toml`. Each invocation's `launch.json` records that
snapshot, semantic type, effective settings, effort source, exact argv and assignment
digest. These working records support interruption recovery and are removed when
the commission ends. They record requested settings, not proof of the model served. Pending
invocations recover from saved facts before the current catalog is loaded; later
commands use catalog changes for new launches. See the
[routing design](gazette-agent-routing-design.md) for the catalog boundary.

The old `[agent]` table is a migration error, including alongside `[agents]`.
Replace it with the catalog path, effort choice and all six stage types; one old
concrete model is not automatically mapped to them. The retired `[run]` table is
also unsupported. Omitting `[agents]` enables observation-only operation.

New cycles use editorial contract 8. Use a fresh newsroom when installed
runtime or practice files change: the coordinator refuses incompatible files.
Unfinished earlier-contract work, including an observed record, pending invocation
or approved-but-undelivered article, must finish with the release that started it.
`743f8c6` is the last contract-7 release; `84ec22f` the last contract-6 release;
`f170fcd` the last contract-5 release; `a6ff453` the last contract-4 release; and
`19b8cd8` the last four-stage release. In-flight contract-7 work is refused naming
`743f8c6`; complete any pending cleanup with that release too. Settled contract-7
history cannot continue in place. Existing published pages remain independently
usable.

`gazette cycle --continue-from /absolute/path/previous-newsroom` accepts only a
settled, cleaned contract-7 or contract-8 source and a fresh, disjoint configured
destination. This is the only path from contract 7 into a contract-8 newsroom.
Finish delivery and cleanup in the source first. The command independently copies
retained publication packages, observation and beat memory and source objects, verifies
delivery, then immediately proceeds into the requested new cycle. It imports no
old runtime or practices and creates no `history/` archive of execution or drafts.
A completion manifest under `continuations/` verifies the copied files on a repeat;
it does not depend on the source remaining available. Import refuses unresolved
ownership, effective stops and pending, uncertain or approved-but-undelivered
publication. A usable new baseline rebuilds coverage from verified receipts.

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle TRIAL_ID
python3 -m gazette inspect --config /absolute/path/gazette.toml --cycle TRIAL_ID
```

Contract 8 carries the [Above-the-Fold doctrine](gazette-above-the-fold-design.md)
through a current dossier `framing`, initialized by find's `story.framing`.
Its exact fields are `attraction`, `above_the_fold` (nonempty text), `limits`
(a list of nonempty text, possibly empty) and nonempty `evidence_refs`. Commission
and investigation carry it unchanged; each writer article return requires a
replacement, and editing may replace it only with a returned article on approval
or an investigation request. Writer and editor references must be in the dossier's
retained inventory. The proposition remains in `story.proposition` and reader
value in `commission.reader_value`. These are working judgments; validation
cannot establish that an opening earns attention or tells the truth.

The writer renders any article or narrowed article with the Invocation block's
`render_command`, reads the resulting page and returns a required `reader_pass`.
The command writes HTML, the stylesheet and figure PNGs only inside the invocation's
`render` directory, replacing an earlier render without changing newsroom artifacts
or the record. The pass includes the printed base URL and visible-file digests,
four understanding responses, and the rendered location and public path (or explicit
absence) for every material observation claim and limitation. Each `public_paths`
entry includes `claim_ids`, listing covered IDs from `article.claims` without
duplicates, or `[]` for a material limitation. Acceptance requires every claim with
`material: true` whose `finding_ids` name at least one dossier finding of kind
`observation` to appear in some entry's `claim_ids`. Limitations have no claim IDs;
recording their entries remains the writer's editorial duty, which the validator
cannot check. Revisions require another render and reading. Acceptance checks the
pass against the returned article at the configured public base URL and retains it at
`stories/<story>/reader-passes/<sha256>.json`; the dossier names it in
`writing_result.reader_pass`. Investigation requests and unresolved returns omit it.

The coordinator then prepares the preview and refuses to launch challenge unless
its visible files exactly match the writer's recorded render. A mismatch sets the
commission to `blocked` with `blocker: {kind: render_mismatch, stage: challenge,
preview_ref, reason}`. It names no invocation directory. Compare the preview named
by `blocker.preview_ref` (its manifest and files under `previews/`) with the writer's
reader pass, referenced by `writing_result.reader_pass` in the dossier: check its
`render.files` and `render.base_url`. Trace the rendering inputs too: article bytes,
cited source descriptors, stylesheet and configured base URL. A mismatch is a defect
in that chain, not an expected difference; neither rendering substitutes for the
other. Like other blocked commissions, it refuses every later cycle command,
whether the cycle ID is the same or different.

One renderer, `gazette/render.py`, serves both paths and joins `site.css` in
`.gazette-runtime`; `gazette/publish.py` keeps release construction and delivery.
Challenge still saves its own immutable first-reader assessment before opening other
reporting inputs, including the writer's pass. Only then may it read that pass, which
never substitutes for its own reading or satisfies its assessment requirement.

The editor reads the complete draft as a story, improves its writing and accuracy,
and accounts for every challenge and editor finding. It uses its own Invocation
block's `render_command`, reads the final page and returns the printed
`{base_url, files}` as `final_render`. Approval binds the finished article, preview
and supporting dossier. Publication verifies those bindings and reuses the approved
page and assets without reopening the challenged draft or its reader assessment.
Changes after the final reading require another render and reading; changed inputs
after approval prevent publication. An edit investigation request keeps the working
article and notes and returns to edit after reporting. Without a draft, the
response goes to writing and any resulting article receives its initial challenge.

An approved article proceeds to delivery in the same cycle. Approval is not
delivery; coverage counts it only after a verified receipt. An early find or
commission hold, or a decline, ends editorial work without publication. Repeating
a delivered, cleaned cycle does not republish or commission another article; an
unfinished delivery is reconciled from its saved state. For agent or stage failures,
the blocker names its invocation directory and reason. Inspect the prompt, launch
argv, logs and outcome retained there before changing state. For `render_mismatch`,
use the preview and reader-pass comparison above. A cycle refuses to start while
a saved invocation's agent is still running.

## What the newsroom retains

Each publication has a self-contained package under `publications/<action-id>/`.
`article.json` contains the final article bytes; `publication.json` records story,
cycle and beat identity, the commission, findings, contradictions, gaps and
experiments, and a support manifest mapping original references to package-relative
paths and digests. `support/` contains a copy of every artifact the approved
dossier admitted as evidence, each checked against its admitted digest. `release/` contains the approved page, assets and release manifest;
intent and receipt record delivery. Those files remain usable without the working
dossier or newsroom that produced them. Framing is not copied into publication
packages; it leaves with the working dossier at cleanup. The coverage index's
`article` and `publication` descriptors point into this package.

After verified delivery, decline, an early hold or explicit abandonment, the
coordinator removes the commission's working material under the newsroom lock:
drafts, dossiers, previews, reader passes, assessments, selection records, requests,
returns, assignments, invocations, catalog snapshots and obsolete beat revisions.
It keeps the owning record, installed practices and runtime, source repository
mirrors, publications, current beat states and their durable references, the current
and latest usable baseline with response bytes, current change context and current
coverage index. Beat references may retain source descriptors and their evidence
bytes, baselines, contexts and publication files, but not dossiers or drafts.

Cleanup first compacts the cycle to its result and delivery reference, records a
cleanup marker, removes obsolete files, then clears the marker. A later cycle
command completes an interrupted cleanup before admitting work. It does not clean
an unsettled invocation or pending, uncertain or blocked publication; those still
need their working state for recovery. A blocked commission is not automatically
abandoned.

To deliberately end an active unfinished commission, use:

```sh
gazette abandon --config PATH --cycle ID --reason TEXT
```

Use the configured newsroom's active cycle and a substantive reason. Abandonment
records `abandoned` and removes working material. It refuses live or unsettled
invocations, approved-but-undelivered work and unresolved publication. Run the
cycle command to settle an exited invocation or finish an already-settled cycle
first. Abandonment does not undo publication.

Trial comparison artifacts may be kept while evaluating a run and removed when
that work ends. Record the release used and relevant source-head differences when
needed to interpret a comparison. A trial creates no permanent archive obligation;
deprecated newsrooms are disposable once their publications and useful memory are
retained where needed.

This site is a public test newspaper. A single successful cycle does not establish
continuous observation, scheduling, edition composition or daily-newspaper readiness.
