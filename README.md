# Gazette

Gazette is an autonomous newspaper. Its first reporting slice captures a
recoverable source baseline, then runs one finite internal commission: selection,
reporting, separate challenge, and editorial disposition. A disposition can
approve one exact challenged article, hold it, or decline it. This slice does
not publish; delivery remains a later, separate decision.

## Setup and source baseline

Copy `config/gazette.example.toml` to an operator-owned path and replace all
placeholders. All configured paths are absolute. Create a dedicated Gazette
Radicle profile/node before running a cycle (for example with Radicle's `rad
auth` workflow), configure its node separately from other nodes, and set its
alias to `Gazette`. Gazette runs `rad self --did` and `rad self --alias` with
the configured `RAD_HOME`; it refuses a missing profile, a different key, or a
different alias. It never reads or records private-key bytes.

The configured Run distribution must be the accepted pinned absolute executable,
not an ambient `weforge-run` on `PATH`. Gazette reads that executable's
operator-owned schema-3 routing menu through the configured `routing_config`;
editorial stages use an `open` route with independently selected `high` effort.
Gazette never hardcodes a model or assigns a route merely because a stage is an
editor, reporter, or challenger.

Run a finite cycle:

```sh
python3 -m gazette cycle --config /absolute/path/gazette.toml --cycle 20260920-1
```

With a readable routing configuration, the command saves a fresh baseline for a
new cycle ID, then drives at most four supplied stages through the same Run and
the same newsroom-root `record.json`. Every assignment reads the saved brief,
dossier and evidence revisions named in its prepared input; the challenger is
given the reporter's exact article revision. The final editor cannot approve a
replacement the challenger did not examine, or an article with an undisposed
material challenge finding.

The newsroom receives Gazette's charter, stage practices, and a small
Gazette-owned JSON return helper. A stage writes its outcome, then calls that
helper. The helper verifies the live invocation over Run's control socket,
checks expected input digests and artifact references, writes immutable
brief/dossier/article artifacts and the next root record, hashes its final bytes,
and submits exactly one protocol-2 result. A socket acknowledgement alone is not
enough: Gazette waits for Run's accepted post-exit receipt before advancing.

Run's endpoint is editorial disposition, not publication. A selection-time hold
or decline, a final hold/decline, or approval of the exact challenged article
fulfills that endpoint. A reporter with no supported draft goes directly to the
final editor; it does not invent a draft or invoke challenge. Infrastructure,
association, or receipt failures leave the commission blocked rather than forcing
an editorial verdict. A live/unresolved Run or an effective stop blocks every
cycle ID from capturing a new baseline or starting another stage.

An operator who has not yet installed the routing configuration can still use
the Task 1 readiness path: Gazette captures or reuses the baseline and exits 4.
That state does not run an editorial stage. Once routing is installed, rerun the
same cycle ID to continue from its saved record.

Inspect saved state without using the network:

```sh
python3 -m gazette inspect --config /absolute/path/gazette.toml --cycle 20260920-1
```

The isolated newsroom is a Git checkout containing exactly one owning
`record.json`. Its revision increases on replacement; writes create immutable
evidence blobs first and atomically replace the record after checking the old
revision. `record.json` holds the active cycle/story, stage, Run/stop and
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
`stories/<id>/articles/<digest>.json` contains the canonical title,
standfirst, paragraphs with finding IDs, material claims, uncertainty, disclosure,
and Gazette byline. These mechanical contracts make a later editorial inspection
possible; they do not assert that a citation proves a claim or a story is worth
publishing.
