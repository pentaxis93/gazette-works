# GAZ-2 implementation recovery checkpoint

Historical recovery checkpoint captured at the publisher's context-window warning.
**Superseded by the current checkpoint in docs/roadmap.md:** all workers settled;
107 tests pass; independent whole-result and B1-repair reviews accept implementation;
the single trial is next. The active-worker and failure descriptions below retain
recovery history only, and must not trigger repeated work.

Originally updated 2026-09-20. This is subordinate
to `docs/roadmap.md`, not a new plan or authority. **The work remains active. No
live GAZ-2 cycle, continuation import, public delivery, commit or source push has
occurred.** Do not restart implementation or automatically run a second trial.

## Scope and authority

Implement the supplied GAZ-2 plan, independently review the coherent result before
the live trial, then run exactly one autonomous continued newsroom cycle. Publish
only its approved exact revision; retain a supported hold with no automatic retry.
Review the result first as readers, then process evidence; save feedback before
selecting another round. Edition composition, scheduling, broad design and separate
publication repository remain deferred. GAZ-1 historical acceptance stays intact.

The publisher supplied the complete editorial brief during implementation. Its
exact eight reading questions and architectural notes are in GAZ-2-reading-notes.md.
Default: every story may start a continuing beat; readers are unfamiliar with the
subject and future coverage should build on this explanation. Complete-story
functions are flexible, not headings or a word-count gate. The earlier two-sentence
criticism is the publisher's feedback; do not rewrite historical trial evidence.

## Workspace and workflow

Existing isolated worktree `/var/home/core/src/.orca-worktrees/weforge-gazette/gazette2`,
branch `gazette-dev`, clean starting HEAD `7552b01c954bc3855dbd6c49731688027c7759f4`.
All current working-tree edits belong to this task. No commit yet. The original
suite passed 73 tests. Changes now span observation, editorial contracts/practices,
continuation/state/CLI, publication/CSS, tests and README/operations/work record.

Read WeForge Superpowers policy before methodology. Already read: policy,
orchestrate, routing and assessment references, using-superpowers, executing-plans,
using-git-worktrees, documentation, debugging, verification-before-completion,
requesting-code-review, and converge (review coverage only; current endpoint does
not require pushing/integrating the source repository). Existing supplied plan and
prior assessment satisfy design/planning; do not brainstorm again.

All delegation uses `weforge-run dispatch --request FILE`, never native subagents.
Current operator menu digest:
`2cb43154ee024e37ed3f10bcc1c5f59b093f10a166ff56267d3cc7c5466eadf6`.
Schema 3 config `/var/lib/orca/.config/weforge/routing.json`; permissions for Codex
are `{sandbox: danger-full-access, approval: never}`. Re-read menu before a new
review request. Dispatch schema 2 uses tier/effort/reason/config_sha256/brief,
workspace/output_dir, optional context_files/required_skills/restrictions.
Requests are in `/tmp/gaz2-{publish,continuation,scenarios}-request.json`.

## Active and completed workers — inspect before acting

Workers are external configured dispatches, not collaboration-tool agents. Logs and
results live under `/var/lib/orca/.local/state/gazette-dispatch/`.

- **gaz2-continuation STILL ACTIVE at checkpoint.** Session 58047 runs its dispatch.
  No result.json or last-message.md yet. Owns `continuation.py`, `records.py`,
  `cycle.py`, `__main__.py`, test_continuation.py and existing cycle/record tests.
  Do not edit its files concurrently. It discovered the parent-added regression
  tests and is repairing them. Latest full suite: 100 tests, four failures in
  continuation safety. Read its stdout JSONL selectively (large); get last
  `agent_message`/`command_execution` without dumping the whole log. When it settles,
  inspect final code and tests; do not trust the completion report alone.
- **gaz2-publication completed**, result/last-message in its directory; session 26627
  can be polled closed if needed. Authored publish.py, site.css, test_publish.py.
  Parent subsequently repaired publication verification and repeat recognition.
  Its reported coordinator lock issue is now repaired: parent publication suite
  freshly passes all **22 tests** (log below).
- **gaz2-editorial-scenarios completed**, session 25070. Full independent early
  approach/scenario report at `gaz2-scenarios-evidence/REPORT.md`. Six synthetic
  exercises, 30 contract checks; explicitly one assessor rather than separate live
  actors/blinded humans. It found missing reader fields and a coverage digest bug.
  Parent repaired both with reproduced regressions. It also noted challenge entry
  should explicitly require article-first reading; that integration remains to check.

No final independent whole-implementation reviewer has been dispatched yet.
The scenario assessment is useful coverage but does not replace that required review.

## Parent implementation and verified repairs

- observe.py captures paginated public issues and patches as well as existing
  inventory/policy/listings/Git; unavailable endpoints become explicit gaps.
  `selection_context(newsroom, current_ref)` returns current and preceding usable
  same-source refs/digests, membership/ref/activity comparisons, gaps, delivery-backed
  published coverage, prior brief. No previous observation means initial survey.
  Live read-only API preflight returned issues 200 (one), patches 200 (zero).
- Published coverage originally confused canonical article JSON SHA with served
  HTML SHA. Reproduced/fixed: compare receipt public HTML SHA to intent files entry,
  plus receipt/intent manifest association, separately verify canonical article SHA.
- editorial.py keeps legacy shapes readable; new cycles use editorial_contract=2.
  Brief/commission coverage_context holds observation_context descriptor plus
  sourced developments/published_coverage/missing_context and saved_leads. Commission
  requires kind, intended_reader, selection_rationale (why_now/why_this_scope/sources).
  Article kind/reader match commission. No rigid article length or headings.
- New immutable reader assessment is saved via return_bridge reader-assessment
  subcommand before dossier/source reading; binds exact article digest and reader.
  Four required fields: opening_understanding, whole_story_understanding,
  unanswered_questions, detail_and_context. Challenge consumes its ref, validates
  complete shape/schema/nonempty fields and binds its digest in retained challenge.
  Parent regression proved a hand-written partial note was accepted, then fixed it.
  Six editorial/context tests pass (`tests.test_editorial_context`).
- All five runtime practices now require fresh choice, complete explanation,
  first-reading-before-sources, selection/completeness challenge and justified hold.
  Four stages/exact challenged-revision rule remains; no editor rewrite.
- publish.py uses numbered citations/backlinks/expandable provenance, full-descriptor
  dedup, news/explainer label, explicit homepage Summary/Read full story, versioned
  CSS, retained earlier page/asset bytes and predecessor-bound activation.
  Parent simplified prior-release lookup to canonical receipt location, verifies
  manifest and HTML digests against receipt, and removed speculative release scans.
  Parent repaired repeat delivery to reuse retained exact release instead of
  rerendering after stylesheet/runtime changes, and perform HTTPS readback again.
  Readback now checks every declared file, including carried pages/assets.
  Synthetic legacy receipt fixture now includes real verification hashes.
- Parent fixed 320px body overflow from long revision IDs using body overflow-wrap.
  Actual Playwright checks pass at 1280/390/320 with provenance closed/open and
  keyboard Enter on disclosure, citation, backlink and Read full story.

## Tests, browser and evidence locations

Parent safety tests `tests/test_continuation_safety.py` exposed import gaps. The
active continuation worker has read them and is repairing its own files. Latest
remaining issues to recheck (some may have changed after this checkpoint):

1. Source inspection must use config with newsroom=source, because run._command
   uses config.newsroom as subprocess cwd and destination does not exist yet.
2. A receipt JSON object/label alone is insufficient: verify actual receipt,
   manifest, release and approved article association. Reuse publish._receipt_delivery
   rather than duplicate weak verification; retained earlier delivery after a hold
   still needs verification.
3. Complete inert snapshot must include arbitrary editorial/evidence files, not
   only root/runtime/practices/.git/sources. Active copies can change in later work.
4. Reject source/destination ancestor/descendant relationships before copying.
5. Same approved cycle must reconcile pending/uncertain delivery after stop/Run
   guards; a different cycle must not discard approved-but-undelivered work.
   Parent added tests for both; check whether worker's latest changes cover them.

Other parent-added tests now exercised: source lock refusal; completed import
without old source; archived Run journal and independent source objects; reject
blocked source, missing receipt and Git alternates; stop prevents approval replay.

Check untested or incomplete details when worker finishes: full snapshot manifest
hashes and atomic/repeat completion (including corrupt/missing completion manifest),
fsync durability, source discovery/recheck under lock, no inherited active registry,
archive paths nonescaping, historical cycle active_story/selection_context association,
and last-delivery fallback if legacy record stores only publication.receipt_ref.
Do not build a new migration framework: verified file-tree copies suffice.

Also simplify cycle._selection_context_ref's temporary getattr compatibility branch
once worker is done: provider now always exists. Make challenge entry/assignment
explicitly read exact article + intended_reader, save reader assessment, THEN read
dossier/sources; generic current entry still says read all inputs. Retain all inputs
for subsequent evidence challenge without forcing the first read to start there.

Focused publication result:
`/var/lib/orca/.local/state/gazette-trials/gaz2-checks/publication-tests.log`
(22 tests, OK). Last process session 36761; no need to rerun unless code changes.

Browser artifacts:
`/var/lib/orca/.local/state/gazette-trials/gaz2-checks/`
contains render_preview.py, check_browser.py, browser-checks.json, preview-*.png,
preview files and hashes. Browser environment `/tmp/gaz2-browser-env/bin/python`
(Playwright 1.63.0, existing Chromium cache). Run render_preview.py with
PYTHONPATH=. from repository; it reads the old retained article into a LOCAL
preview, never mutates the old newsroom or public site. Browser navigation test
was repaired to wait_for_url after Enter; actual keyboard navigation passes.
The mobile expanded-provenance screenshot was visually inspected.

Prior planning assessment evidence recovered in `/tmp/gazette-editorial-plan-resolution-eb48e90d15/`
and `/tmp/gazette-selection-plan-review-8de1f8e086/`; read last-message and request
for prior resolved mechanisms, not restart planning. Prior exemplar notes are in
`/tmp/gazette-exemplar-reading-76a58da526/` and agree with current reading notes.

## Exact next actions

1. Inspect active continuation dispatch; allow it to settle and then inspect its
   files. Repair remaining actual defects locally, including challenge entry and
   the integration points above. Run full `python3 -m unittest discover -q` and
   `git diff --check`; preserve logs. Current suite is NOT all green yet.
2. Commission independent whole implementation review via configured route,
   likely established/open + high based on actual remaining judgment. Provide
   original HEAD 7552b01 and complete working diff, roadmap, early assessment,
   parent regression/browser evidence, shared assessment reference. Reviewer must
   inspect source, simplicity and interactions, especially continuation/authority,
   same-cycle uncertain effects, legacy releases, exact citations and first-reader
   ordering. No live effects. Fix supported blockers, recheck, cover substantive
   repairs through independent assessment as required. Only then live trial.
3. Commit coherent authorized local implementation and retain a source bundle/
   snapshot plus practices outside Git. No source push is required by current task.
4. Create trial root e.g. `/var/lib/orca/.local/state/gazette-trials/20260920-2/`
   (not yet created), copy operational config with newsroom set to fresh child.
   Run exactly one `python3 -m gazette cycle --config ... --cycle 20260920-2
   --continue-from /var/lib/orca/.local/state/gazette-trials/20260920-1/newsroom`.
   Inspect source settlement and target first. Preserve source baseline/differences.
   Pin the trial code/practices before launching; do not mutate them mid-cycle.
5. Observe select/report/challenge/edit once. Source topic remains autonomous.
   Do not inject a preferred project introduction/headline or retry a hold. If
   approved, cycle delivers exact revision. Verify exact public files, source links,
   prior story availability and repeat-run recognition; repeated same-cycle
   recognition is not a new reporting trial. Inspect any uncertain effects first.
6. Retain all source/practices/code/Run/editorial/delivery artifacts independently
   of Git. Review first as readers: good choice? why now? right big picture? earned
   detail? Then inspect rationale/process, record feedback in work record/evidence.
   Return outcome to publisher; do not select another development/reporting round.

## Existing live configuration and baseline

Old trial root `/var/lib/orca/.local/state/gazette-trials/20260920-1/` has
`gazette.toml`, verified newsroom and extensive public delivery/source evidence.
The old newsroom is settled approved and delivered; active cycle `20260920-1`,
revision 12, brief `briefs/2.json`, story `20260920-1-commons-selection`.
Old article SHA `3b97932dbe58725eb5785595181285eb9b7f7a341eba046010c9380aa9a6c4d1`.
A read-only pinned Run discover returned fulfilled/returned, no stop/barriers/
unsettled attempts. Recheck before actual import.

Config values:
- Seed https://seed.weforge.build, node z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2
- Gazette public profile `/var/home/core/src/.gazette-radicle-public`
- DID did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9, alias Gazette
- Pinned Run `/var/lib/orca/.local/share/weforge-method/4b71b59730ef5451b621a25569d9f4ba2e90c749/bin/weforge-run`
- routing `/var/lib/orca/.config/weforge/routing.json`
- public https://gazette.weforge.build, SSH alias gazette-publication
- release root /var/www/gazette, operation /usr/local/libexec/weforge-seed/gazette-publish

Read-only target inspection:
`ssh gazette-publication /usr/local/libexec/weforge-seed/gazette-publish inspect --root /var/www/gazette`.
Private identity material must stay in its existing dedicated node; no provisioning
or permission question is needed. The user has authorized the one trial/delivery.
