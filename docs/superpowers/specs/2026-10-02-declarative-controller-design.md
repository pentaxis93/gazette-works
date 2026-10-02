# Gazette's declarative controller

## Purpose

Gazette's newspaper day has an order: corrections, observation, pitches, the
story meeting, reporting, writing, standards, the finish, delivery and the
reader's editor's review, with one send-back at the meeting and one at the
finish. This design states that order as rules a reader can open and a test can
evaluate, and gives the newsroom a command that shows why the day is where it
is.

The governing principle:

> Triggers wake the controller. Observed state determines eligible work. Rules
> propose actions. Processors perform the work.

The journalism is untouched. The charter, the craft, the hand-over notes, the
role bindings, the evidence the reporter retains, the corrections and the
verified delivery all behave as the [newsroom design](../../gazette-newsroom-design.md)
and [operations](../../operations.md) describe. Editorial judgment stays with
the five roles; the rules say when a judgment is needed and what its recorded
result makes eligible.

## Decisions

- The newspaper day is the one Gazette runs: one story per cycle, one role at a
  time, started by `gazette cycle`. The daily edition, a clock and concurrent
  stories are later designs that add subjects and rules to this controller.
- The order of the day lives in one GRL file, `crates/gazette/rules/day.grl`,
  compiled into the binary and evaluated by `rust-rule-engine` 1.21.7, pinned
  exactly, through its native engine.
- The newsroom record stores what each piece of work produced. It stores no
  current stage. Eligible work is derived from those outcomes on every pass.
- Rules only propose. One module, `day/rules.rs`, touches the rule engine; it
  takes Gazette's facts and returns Gazette's work requests, and it has no
  handle on the newsroom, the roles or the publication target.
- Each stage function becomes a processor: it gathers its inputs from recorded
  outcomes, runs its hand-over through `run_task`, applies its effects, records
  its outcome and returns. It names no successor.
- `gazette decide` prints the facts, the rules' version, the proposed work and
  the conditions holding a named piece of work back, and changes nothing.
- Three things stay in Rust: the one repair a hand-over receives, which belongs
  to executing a hand-over; the decisions a role may return in each round,
  which belong to accepting its return; and the guards on `gazette abandon`,
  which read the recorded outcomes directly.
- The work arrives as one patch whose commits keep Gazette working throughout:
  the adapter first, outcomes recorded beside the cursor, the rules compared
  with the cursor across the whole test suite, then the cursor removed.

## Layers

| Layer | Where | Owns |
| --- | --- | --- |
| Trigger | `gazette cycle --cycle <id>` | Naming the cycle and asking the controller to reconsider it. Claiming a cycle keeps its guards: another unfinished cycle or an unresolved delivery refuses a new one. |
| Observation | `day/facts.rs` | Reading the record, the pending corrections and the files the outcomes name, and projecting the snapshot. |
| Rules | `rules/day.grl`, `day/rules.rs` | Evaluating the snapshot and returning work requests, or failing as a whole. |
| Controller | `day/mod.rs` | The pass: observe, evaluate, dispatch, repeat until the day settles. |
| Dispatcher | `day/mod.rs` | Accepting one request, refusing duplicates and conflicts, and calling its processor. |
| Processors | `day/corrections.rs` … `day/review.rs` | The bounded work, its effects and its recorded outcome. |

A pass runs as follows:

```text
gazette cycle
     ↓
observe the newsroom  →  project the snapshot
     ↓
evaluate day.grl      →  work requests
     ↓
dispatch one request  →  processor runs, records its outcome
     ↓
observe again
```

The controller holds the newsroom lock for the whole command, as `gazette
cycle` does today, so the record cannot change between observation and
dispatch. What can change outside the lock is rechecked where it is used: a
live saved process refuses a duplicate launch, and activation is conditional
on the verified predecessor.

A processor's completion wakes nothing by itself. It returns to the controller,
which observes and evaluates again; that is the same entry a restarted
`gazette cycle` takes.

## The record

`ActiveCycle` keeps its `id`, its `invocation` and its settled `tasks`, and
gains `done`: the outcome of each completed piece of work, keyed by the work's
name. `Stage` and its nested chain are removed.

| Work | Outcome recorded |
| --- | --- |
| `correct-<id>` | the delivery candidate for the corrected article, with the SHA-256 of its `candidate.json` |
| `observe` | the baseline and its comparison |
| `pitch-1`, `pitch-2` | the pitch output and its pitch files |
| `meet-1`, `meet-2` | the meeting account and the decision: assign with its pitch, send back, or hold |
| `report-1`, `report-2` | the reporting and the held source descriptors, accumulated |
| `write-1`, `write-2` | the article, its page and the optional note |
| `check-1`, `check-2` | the findings |
| `finish-1`, `finish-2` | the finishing note and the decision: approve with its delivery candidate and the SHA-256 of its `candidate.json`; send back to reporter or writer with the article and page sent back; or spike |
| `deliver` | the receipt |

A corrected page's delivery is recorded where it is today, in
`corrections/resolved/<id>.json`, and the review's completion is the cycle's
result under `cycles/`.

An outcome is written only after its hand-over was accepted and its effects
were applied, in one atomic replacement of `record.json`. A piece of work
without an outcome is not done, whatever files its attempt left behind. When a
command stops between acceptance and the outcome, the next pass proposes the
same work, `run_task` returns the accepted hand-over without launching, and the
processor applies its effects again; each effect is a write-once file or a
whole-file replacement, as now.

Task names, attempt directories, saved inputs and every file under `work/` keep
their paths, so the reader's editor reads the same completed cycle.

An idle newsroom's record is the same bytes under both runtimes. A record that
holds an active cycle from the earlier runtime carries a `stage` field, which
this runtime refuses by name, and the reverse holds for a rollback.
[Operations](../../operations.md#upgrades) already asks for active work to be
finished or abandoned before an upgrade.

## Facts

Observation projects one snapshot per pass. Every field is always present and
typed, because the engine reads a missing field as false and its negation as
true.

| Fact | Type | Meaning |
| --- | --- | --- |
| `Cycle.failed` | boolean | A hand-over other than the reader's editor's failed after its repair. |
| `Corrections.pending` | integer | Notices without a resolution. |
| `Correction.id` | string | The oldest pending notice, or empty. |
| `Correction.edited` | boolean | That notice has its recorded candidate in this cycle. |
| `Observation.done` | boolean | |
| `Pitch1.done`, `Pitch2.done` | boolean | |
| `Meeting1.decision`, `Meeting2.decision` | string | `none`, `assign`, `send_back`, `hold` |
| `Report1.done`, `Report2.done` | boolean | |
| `Draft1.done`, `Draft2.done` | boolean | |
| `Check1.done`, `Check2.done` | boolean | |
| `Finish1.decision`, `Finish2.decision` | string | `none`, `approve`, `send_back_reporter`, `send_back_writer`, `spike` |
| `Story.delivered` | boolean | |

The snapshot also carries two pieces of operational state for display and for
the dispatcher: the saved invocation's task with whether its process is live,
and the status of the recorded delivery. The rules do not read them.

Facts are states, decisions, a count and an identifier. They hold no path, no
prose and no captured bytes, so nothing a role wrote or a reporter captured can
reach `gazette decide` through them.

No rule reads the time. The adapter evaluates at a fixed timestamp, so a rule
cannot become time-dependent through the engine's date attributes. Time enters
the snapshot with the daily clock.

### What observation refuses

Observation fails, and nothing is dispatched, when:

- the record does not parse;
- an outcome is recorded under a name that is not its work's, or under work
  whose completion `done` does not hold;
- a file an outcome names is missing;
- an outcome exists without the outcome it was made from: a finish without its
  standards reading, a reading without its draft, a draft without its
  reporting, a second round without the send-back that calls for it;
- a recorded candidate's `candidate.json` no longer has the SHA-256 its outcome
  recorded, or its sealed article no longer has the SHA-256 the candidate
  records;
- a pending correction names a story with no delivered version.

A failure to read is an error. It is never projected as an absent artifact.

### What an approval covers

An approval authorizes the bytes the editor returned, and a later file at the
same path inherits nothing. The mechanism is Gazette's existing candidate:

- The approving finish, and the editor's correction, copy the article in its
  canonical form to `publications/candidates/<name>/article.json` and write
  `candidate.json` beside it with that article's SHA-256. Both are write-once:
  the store refuses different bytes at either path.
- Delivery reads the candidate alone. It never reads the article in the
  attempt's output directory, so changing that file after the approval changes
  nothing a reader receives.
- Loading a candidate recomputes the article's SHA-256 and refuses a
  difference. The delivery intent carries the SHA-256 of `candidate.json`, and
  a resumed delivery refuses an intent that no longer matches.

This design adds one link. The outcome of an approving finish or a correction
records the SHA-256 of `candidate.json` with its reference, and observation and
delivery both check it. Until the intent exists, nothing else ties
`candidate.json` to the approval that wrote it.

A returned article is sealed in the same processor run that accepts it, and
the outcome is recorded after the seal. Between a hand-over's acceptance and
its seal, a restarted command reads the attempt's output directory again, as
it does now.

## Rules

Each rule has one `when`, built from the facts above, and one action,
`Propose`, which names a piece of work and its round, its correction or its
review outcome. Every rule is `no-loop`. Priority is unused: each rule states
its own prerequisites.

```grl
rule "ReportTheAssignment" no-loop true {
    when
        Cycle.failed == false &&
        (Meeting1.decision == "assign" || Meeting2.decision == "assign") &&
        Report1.done == false
    then
        Propose("report", 1);
}
```

The whole day:

| Work proposed | When |
| --- | --- |
| `correct` the oldest notice | nothing is observed, and a notice is pending and not yet edited |
| `deliver-correction` | nothing is observed, and the oldest notice is edited |
| `observe` | no notice is pending and nothing is observed |
| `pitch 1` | observed |
| `meet 1` | pitched |
| `pitch 2` | the first meeting sent the pitches back |
| `meet 2` | pitched again |
| `report 1` | either meeting assigned |
| `write 1` | reported |
| `check 1` | written |
| `finish 1` | checked |
| `report 2` | the first finish sent the story back to the reporter |
| `write 2` | the first finish sent it back to the writer, or the second reporting is done |
| `check 2` | written again |
| `finish 2` | checked again |
| `deliver` | either finish approved |
| `review approved` | the story is delivered |
| `review hold` | either meeting held, or a hand-over failed |
| `review spike` | either finish spiked |

Each row also requires that its own work has no outcome yet and, except the
hold after a failure, that no hand-over has failed.

Corrections belong to the start of a cycle. The cycle corrects every notice
pending before it observes, and a notice that is pending once it has observed
waits for the next cycle. One thing queues notices: the reader's editor's
review, which queues them as its last act before closing the cycle. A command
stopped between the queueing and the close leaves an active cycle with a
finished day and a new pending notice; the correction rules do not match it,
the review is proposed again, its accepted hand-over is applied once more, and
the cycle closes. Gazette has no other way to admit a notice, and none is added.

The one-send-back limits are visible as absences: no rule proposes a third
meeting or a third finish. The hand-over's acceptance still refuses a second
send-back and repairs it, as now.

### The adapter

`day/rules.rs` is the only module that names `rust_rule_engine`. It offers:

- `Rules::compiled()`, which parses `day.grl` and validates it;
- `evaluate(&Snapshot) -> Result<Decision>`, the work requests and the names
  of the rules that fired;
- `explain(&Snapshot, &Work)`, each rule proposing that work with every
  comparison in its `when`, the value read and whether it held.

Its guards answer behaviour measured against version 1.21.7:

| The engine | The adapter |
| --- | --- |
| parses text that is not GRL into zero rules, and skips text between and around rules | accounts for the whole source, as described below |
| accepts a comparison between a fact and a literal of another type, which then never holds | checks every comparison against the fact's declared type, and a string literal against the fact's declared values |
| hands any arguments to an action handler | builds each `Propose` into a piece of Gazette work at load, and refuses an unknown kind, a round other than 1 or 2, an unknown review outcome or a correction argument other than `Correction.id` |
| fires a rule without `no-loop` on every cycle up to its bound and reports success | refuses a rule without `no-loop`, and fails an evaluation that reaches the bound |
| remembers `no-loop` firings across evaluations | builds a fresh engine for each evaluation |
| reads a missing or mistyped fact as false | builds facts from the typed snapshot, and refuses a rule naming a fact outside it |
| keeps the proposals collected before an action fails | returns either a whole decision or an error |
| lets a rule assign to facts, log to stdout or call a method | refuses any action other than `Propose`, and evaluates a copy of the facts |
| passes duplicates through in priority order | returns a sorted set |

**The file a reader opens is the policy the engine evaluates.** `day.grl` is
rules separated by blank lines, with whole-line `//` comments. The
adapter removes the comment lines, splits the rest at blank lines and gives
each block to the engine's own single-rule parser. It then writes the parsed
rule back out from the engine's parsed representation, as its name, its
`no-loop` attribute, its condition tree and its one action, and requires that
text to equal the block, whitespace aside. A character the parser skipped is
missing from what was parsed, so the comparison fails and the file is refused:
text between rules, after a closing brace, in a header, inside a `when` or a
`then`, or at the end of the file. A rule using a construct outside the ones
`day.grl` needs, such as another attribute, operator or action, cannot be
written back and is refused. The adapter also requires at least one rule,
unique names and a rule for every kind of work.

The writing-back prints a tree the engine built. It parses nothing and
evaluates nothing, and it fixes one layout for `day.grl`: a group is
parenthesized where its operator differs from the one around it.

The engine's workflow, agenda-group, streaming, backward-chaining, plugin and
RETE features are unused.

`gazette cycle` validates the rules in its preflight, so a malformed rule file
leaves no newly active cycle.

## Controller and dispatcher

A pass ends in one of these ways:

| The pass finds | The controller |
| --- | --- |
| one request | dispatches it and observes again |
| no active cycle | exits 0: the review closed the day |
| a processor reporting that it is waiting | exits 1 with the processor's reason, as an unresolved delivery does now |
| two different requests | fails, naming both and the rules that proposed them |
| an active cycle and no request | fails: no rule proposes work for this state |
| the same snapshot after a completed dispatch | fails, naming the work that changed nothing |
| a failed observation or evaluation | fails; nothing is dispatched |
| SIGTERM or SIGINT | fails as now; running the cycle again resumes it |

A failure prints `gazette:` and the reason and exits 2.

The dispatcher refuses a request whose work already has an outcome, and it runs
one request at a time, which is the newsroom's existing limit of one role. A
live saved process and a changed set of saved inputs are refused inside
`run_task`, as now.

Each processor resolves its inputs from `done`: the writer's reporting is the
latest recorded reporting, the second finish's first note is the first
finish's, and so on. The inputs each role receives are the ones the
[newsroom design](../../gazette-newsroom-design.md#the-newspaper-day) lists.

A hand-over that fails after its repair is recorded in `tasks`, as now, and the
processor returns. The next pass sees `Cycle.failed` and proposes the hold's
review, which carries the failure into the cycle's result.

`gazette abandon` keeps every refusal it has and reads them from `done` and
the record directly, without observation's checks, so a cycle that observation
refuses can still be abandoned unless abandonment's own guards refuse it: a
delivery recorded or waiting to be recorded, or a reader's editor who has
started. Then the cycle goes forward once what observation names is restored.

## Inspecting a decision

```sh
gazette decide --config /absolute/path/gazette.toml
gazette decide --config /absolute/path/gazette.toml --work finish-2
```

`decide` reads the newsroom without taking its lock, as `inspect` does, and
prints JSON: the cycle, the facts, the SHA-256 of `day.grl` with the engine's
version, the proposed work, the rules that fired, and the live role or
unresolved delivery the day is waiting on. With `--work` it adds each rule that
proposes that work and, for every comparison in it, the fact's value and
whether it held. On an idle newsroom it prints the pending corrections and the
recorded delivery.

`gazette inspect` continues to print the record, which now shows `done`.

## Tests

Decision tests evaluate the compiled `day.grl` through the adapter over
snapshots built in the test. They launch no role and write to no newsroom.

- **The day, branch by branch.** A table walks each path the day supports and
  asserts the one request at every step: the approved story; the meeting
  send-back; the meeting hold; the finishing send-back to the reporter and to
  the writer; the spike; a hand-over failing at each stage; two pending
  corrections ahead of observation.
- **One request per state.** Every snapshot in that table yields at most one
  request, and so does each of them combined with zero, one and two pending
  notices, edited and unedited. A notice pending after observation leaves the
  cycle's own next work as the one request.
- **The adapter's guards.** Each row of the adapter table has a test that
  shows the engine's behaviour and the adapter's refusal.
- **The whole source.** The complete `day.grl` with a line of stray text is
  refused wherever the line goes: between two rules, straight after a closing
  brace, in a header, in a `when`, in a `then` and after the last rule. So are
  a boolean fact compared with the string `"false"`, a decision compared with
  a value its fact never takes, and a `Propose` naming unknown work or a third
  round.
- **The boundary.** `evaluate` compiles with access to the snapshot alone. A
  rule file whose action is anything but `Propose` is refused at load.
- **Explanation agrees with evaluation.** For every rule and every snapshot in
  the table, the comparisons `explain` reports combine to whether the rule
  fired.

Observation tests build a newsroom on disk and assert the snapshot: a populated
newsroom mid-day; an attempt directory with files but no outcome; each refusal
under "What observation refuses"; and evidence carrying a marker string that
appears nowhere in the facts or in `decide`'s output.

The existing integration suite drives the binary against the fakes and asserts
which roles ran in which order, through every branch, restart and recovery. It
is the characterization of the day and passes unchanged, apart from tests that
construct a `stage` by hand, which construct outcomes instead. Additions:

- repeated `gazette cycle` while a role is live launches nothing;
- a processor returns and its successor's rule is absent from a test rule
  file: no role is launched and the command fails as stuck;
- an unresolved delivery exits 1 once per command without a second activation;
- a command stopped after the reader's editor's notices are queued and before
  the cycle closes: running the cycle again launches no role, closes the
  cycle, and the next cycle corrects the notices before it observes;
- an article replaced in the finish's output directory after its approval:
  the published page carries the sealed candidate's bytes;
- a candidate's sealed article replaced, and a `candidate.json` replaced: each
  is refused before anything reaches the publication target;
- an active cycle saved with a `stage` is refused by name;
- `gazette decide` leaves every byte of the newsroom as it was.

## Order of work and acceptance

1. **Qualify.** Pin the crate and land the adapter with its guard tests.
2. **Record outcomes.** Processors write `done` while the cursor still drives
   the day.
3. **Compare.** Add observation, `day.grl` and `gazette decide`. Before the
   cursor runs a stage, the controller evaluates the rules over the same
   record and requires the proposal to name that stage's work. The comparison
   has no side effects, and the whole suite runs under it.
4. **Cut over.** The controller dispatches from proposals. `Stage`, the
   successor each stage returned and the comparison are removed in the same
   commit, so one authority orders the day.
5. **Document.**

Acceptance:

1. `cargo test`, `cargo clippy --all-targets -- -D warnings` and
   `cargo fmt --check` pass.
2. No `Stage` remains, and only `day/rules.rs` names the rule engine.
3. A live cycle on a fresh newsroom runs through the controller to a delivered
   and reviewed story, or to a hold or spike the reader's editor reviewed, and
   `gazette decide` explains each step when asked during it. The journalism is
   assessed as the [roadmap](../../roadmap.md) describes.

No `gazette` binary is installed as a service, so the live cycle is the
production run. Installing one is a deployment decision outside this design.

## Documents

- `docs/gazette-controller.md`, new: the layers, the facts, the `Propose`
  action and the kinds of work, how to read `day.grl`, and where a later
  framework could be cut out: the adapter's guards, the pass and its settling
  conditions, and the shape of `decide`.
- `docs/operations.md`: `gazette decide`; the upgrade and rollback rule for an
  active cycle; recovery in terms of outcomes.
- `docs/gazette-newsroom-design.md`, "What the code does": the rules order the
  day.
- `README.md`: `gazette decide` and the rule file.

## Later designs

- **The daily edition.** Commissions, stories and the edition become subjects
  with their own facts, each evaluated in its own pass; the dispatcher's limit
  becomes a stated policy.
- **The daily clock.** A timer runs the same trigger, and the snapshot gains
  the edition date and its timezone.
- **Observation apart from the day.** The baseline a cycle observed is already
  its recorded input boundary. A `gazette observe` that captures between
  cycles is new collection and its own design.
- **Abandonment and repair as rules**, if their conditions come to vary.

## Design research

Brendan Burns, *Designing Distributed Systems*, 2nd edition (O'Reilly, 2024),
`designingdistributedsystems2ndedition.epub`, SHA-256 `512c3444`.
`OEBPS/ch02.html#id13`, "Idempotency", and `OEBPS/ch02.html#id17`,
"Orchestration and Kubernetes", each read in full. Burns ties idempotency to
recovery, "we can simply repeat it until it succeeds", and describes an
orchestrator as "ensuring that the real state of the system matches the
desired state that has been declared." The pass repeats on that footing: every
processor's effects are safe to apply again, and work is derived from recorded
state each time.

Neal Ford, Mark Richards, Pramod Sadalage and Zhamak Dehghani, *Software
Architecture: The Hard Parts* (O'Reilly, 2021),
`softwarearchitecture_thehardparts.epub`, SHA-256 `d6c2b426`.
`OEBPS/ch11.html#idm45978842569520`, "Workflow State Management", read in
full. The authors warn that when no transient workflow state is kept,
"rebuilding state can be complex and costly" and list as a disadvantage
"Complexity rises swiftly with complex workflows." Their case is state rebuilt by querying services over
a network. Gazette's state is one local record, and this design keeps the
orchestrator: outcomes are stored, and only the next step is derived.

Sam Newman, *Building Microservices*, 2nd edition (O'Reilly, 2021), ISBN
9781492034025, `buildingmicroservices2ndedition.epub`, SHA-256 `b5de62e5`.
`OEBPS/ch03.html#idm45699546273776`, "Parallel Run", the chapter 3 summary
read in full. Newman runs old and new "side by side, serving the same
requests, and comparing the results." Step 3 is that run, with the rules'
side kept to evaluation.

Vlad Khononov, *Learning Domain-Driven Design* (O'Reilly, 2021), ISBN
978-1-098-10013-1, `learningdomain-drivendesign.epub`, SHA-256 `acad9f41`.
`OEBPS/ch09.html#process_manager-id000115`, "Process Manager", read in full up
to its implementation example. The day remains a process manager, "a central
processing unit that maintains the state of the sequence and determines the
next processing steps"; this design moves the determining into rules.

The library holds nothing on production rule systems or level-triggered
control loops. The terms searched were "rule engine", "rules engine",
"reconciliation loop", "level-triggered", "characterization test" and "state
machine", across the cards, the tables of contents and the originals.

The rule engine's behaviour was measured rather than read: a test crate
against `rust-rule-engine` 1.21.7 exercised conditional collection through an
action handler, negation, changed facts across evaluations, the firing bound,
malformed text, unknown actions, missing and mistyped facts, assignment from a
rule, the grouped conditions `day.grl` uses, and writing parsed rules back
against stray text in each position named under "The whole source". The adapter table states each
result, and step 1 lands those cases as Gazette's own tests.
