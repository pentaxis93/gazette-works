# Private trials

**Slug:** `private-trials`

## Intent

A trial newsroom proves the works on a copy of the newsroom before a live day
depends on it. Its record already stays on the trial identity's node, private
and never announced. Its craft does not: today a trial's memo shift signs the
reader's editor's revisions with the trial identity's key, pushes `main` and
any `unmerged/<date>` branch to that identity's namespace of gazette-craft,
deletes the previous `unmerged/` branch on the node, and runs
`rad sync --announce`. A trial therefore puts trial-signed revisions of the
public craft on the network. After this change a trial keeps its craft as
private as its record, while still running the code a live day runs.

## Goals

- With `publication.trial = true`, the memo shift makes every craft commit and
  merge a live day makes, in the trial's checkout, and writes nothing to the
  network: no push of `main`, no push or network deletion of an `unmerged/`
  branch, no `rad sync --announce`.
- The trial's merge of the developers' heads is the live day's merge, with the
  same code: fetch, choose the developers' tip, fast-forward or sign the merge
  with the trial key, and on a conflict keep Gazette's head on a local
  `unmerged/<date>` branch while the developers' side wins.
- A trial day's result says plainly that the craft stayed in the checkout.

## Non-goals

- The day start is unchanged in a trial. It fetches from the network and
  fast-forwards to the developers' heads, which only reads.
- Live days behave exactly as they do now, outcome for outcome.
- Nothing changes in the configuration, and no configuration key is added.

## Anti-goals

- A trial merge path that differs from the live one. A trial that skips the
  merge, or merges through code a live day never runs, proves nothing about
  the live day.
- A trial push redirected to a stand-in remote. It still writes to Radicle
  storage and exercises a push path the live day never takes.

## Approaches

- **A. One switch inside `craft::reconcile_and_push`.** It takes whether the
  run is a trial and skips each network step. Smallest diff, but the trial
  rule lives in four places inside one long function, and each future network
  step must remember it.
- **B. Split reconciling from publishing (chosen).** `reconcile` fetches and
  merges and returns where `main` stands; `publish` pushes and announces. The
  memo shift always reconciles and publishes only outside a trial. The trial
  runs exactly the live merge code, and the trial rule sits at one call site.
  It is a larger refactor of a function the guest runs daily, which the
  checkout tests cover.
- **C. A stand-in remote for trials.** Rejected for the reasons in the
  anti-goals.

B follows Percival and Gregory's separation of a "core" that decides from the
steps that gather inputs and apply outputs, so the deciding part can be run
and tested without the outside world (*Architecture Patterns with Python*,
978-1-492-05220-3, `architecturepatternswithpython.epub` sha256 `619a2f68`,
`OEBPS/ch03.html#idm45846313647096` "Implementing Our Chosen Abstractions",
read in full). Here the deciding part is not free of effects, since it commits
and merges in the checkout; what it leaves out is the network, which is what a
trial must not touch.

## Design

- `craft::reconcile` takes the checkout, the paper, the configuration, the
  date and the memo shift's revision, and does everything
  `reconcile_and_push` does today up to the first push: the healing reset, the
  check that `main` descends from the shift's revision, the fetch, the choice
  of the developers' tip, and the fast-forward or signed merge, with the
  conflict branch. It returns where `main` stands: its revision, the
  `unmerged/<date>` branch when one holds a revision the merge did not keep,
  and whether the developers' heads diverged. Problems it meets, a failed
  fetch or a merge Git could not make, go to the day's `craft_note` as now.
- `craft::publish` takes that result and does the network half as now: push
  the `unmerged/` branch when there is one, push `main`, announce, and return
  `pushed`, `unmerged`, `diverged` or `refused` exactly as today.
- Deleting the previous shift's `unmerged/` branch splits the same way: the
  checkout's branch is always deleted once the shift's filing is accepted and
  its memo delivered; the node's copy is deleted only by a live day.
- The memo shift reconciles, then publishes unless `publication.trial` is set.
  A trial records the new outcome `kept`: `{"kept": {"revision": "<commit>"}}`,
  with `"branch": "unmerged/<date>"` when a conflict kept one. A rerun after an
  interruption resumes from the saved commit as now.
- `CraftPush` gains `Kept`. Records written before still parse, and a live day
  never records it.
- `docs/operations.md`: the trial section says a trial's memo shift commits
  and merges in the trial's checkout and writes nothing to the network, and
  the table of `craft` outcomes gains `kept`. The paragraphs describing a
  trial's push and its possible adoption go, since no trial revision reaches
  the network.

## Tests

- A trial day whose developers moved: the trial's checkout `main` holds the
  signed merge, the result's `craft` is `kept` at that revision, and the fake
  `rad` and the fake node record no push, no branch deletion and no announce.
- A trial day whose merge conflicts: `kept` carries `unmerged/<date>`, the
  branch exists in the checkout only, and the next trial day's memo shift
  receives it as the unmerged revision and deletes it from the checkout.
- Every existing checkout test of a live day passes unchanged.

## Left to the builder

- The names and exact shape of the value `reconcile` returns.
- Whether a diverged trial day's `kept` says the heads diverged. My call: it
  does not; `kept` records where `main` stands, and divergence is the
  publishing outcome a live day reports.
