# Gazette's controller

Nineteen rules in one file decide what Gazette's newsroom does next. Open
[`crates/gazette/rules/day.grl`](../crates/gazette/rules/day.grl) and the whole
order of the newspaper day is there to read: corrections before observation,
one send-back at the story meeting, one at the finish, the reader's editor at
every ending. Ask `gazette decide` and it shows which rule fired and what each
comparison in it read.

> Triggers wake the controller. Observed state determines eligible work. Rules
> propose actions. Processors perform the work.

Editorial judgment stays with the five roles. A rule says when a judgment is
needed and what its recorded result makes eligible. The
[newsroom design](gazette-newsroom-design.md) describes the day the rules
order, and [operations](operations.md) describes running it.

## A pass

`gazette cycle --cycle <id>` names a cycle and holds the newsroom lock while
the controller runs passes:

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

| Layer | Where | Owns |
| --- | --- | --- |
| Trigger | `gazette cycle --cycle <id>` | Naming the cycle and asking the controller to reconsider it. |
| Observation | `day/facts.rs` | Reading the record, the pending corrections and the files the outcomes name, and projecting the snapshot. |
| Rules | `rules/day.grl`, `day/rules.rs` | Evaluating the snapshot and returning work requests, or failing as a whole. |
| Controller | `day/mod.rs` | The pass: observe, evaluate, dispatch, repeat until the day settles. |
| Dispatcher | `day/mod.rs` | Accepting one request and calling its processor. |
| Processors | `day/corrections.rs` … `day/review.rs` | The bounded work, its effects and its recorded outcome. |

A pass settles in one of these ways:

| The pass finds | The command |
| --- | --- |
| one request | dispatches it and observes again |
| no active cycle | exits 0: the review closed the day |
| a processor waiting on the publication target | exits 1 with the processor's reason |
| two different requests | exits 2, naming both and the rules that proposed them |
| an active cycle and no request | exits 2: no rule proposes work for this state |
| the same snapshot after a completed dispatch | exits 2, naming the work that changed nothing |
| a failed observation or evaluation | exits 2; nothing is dispatched |
| SIGTERM or SIGINT received before dispatch | exits 2; nothing is dispatched |

A processor's return wakes nothing by itself. It goes back to the controller,
which observes and evaluates again, and a restarted `gazette cycle` enters at
the same place. After observing and evaluating, the controller checks for a
signal immediately before dispatch; a signalled pass dispatches nothing.

## Outcomes

The record stores what each completed piece of work produced, under the work's
name, in the active cycle's `done`:

| Work | Outcome recorded |
| --- | --- |
| `correct-<notice>` | the delivery candidate for the corrected article, with the SHA-256 of its `candidate.json` |
| `observe` | the baseline and its comparison |
| `pitch-1`, `pitch-2` | the pitch output and its pitch files |
| `meet-1`, `meet-2` | the meeting account and the decision: assign with its pitch, send back, or hold |
| `report-1`, `report-2` | the reporting and the held source descriptors, accumulated |
| `write-1`, `write-2` | the article, its page and the optional note |
| `check-1`, `check-2` | the findings |
| `finish-1`, `finish-2` | the finishing note and the decision: approve with its sealed candidate; send back to reporter or writer with the article and page sent back; or spike |
| `deliver` | the receipt |

A corrected page's delivery is recorded in `corrections/resolved/<notice>.json`,
and the review's completion is the cycle's result under `cycles/`.

A processor writes its outcome after its hand-over was accepted and its effects
were applied, in one atomic replacement of `record.json`. Work without an
outcome is not done, whatever files its attempt left behind: the next pass
proposes it again, the accepted hand-over is returned without a launch, and the
effects are applied again. Each effect is a write-once file or a whole-file
replacement.

## Facts

Observation projects one snapshot per pass. Every fact is always present and
typed.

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

Facts are states, decisions, a count and an identifier. A path, a role's prose
and a reporter's captured bytes stay in the newsroom; `gazette decide` prints
none of them. The rules read no clock: the adapter evaluates at a fixed
timestamp.

The snapshot also carries the saved role with whether its process is live, and
the status of the recorded delivery. `gazette decide` shows them; the rules do
not read them.

Observation refuses the newsroom, and nothing is dispatched, when:

- the record does not parse;
- an outcome is recorded under a name that is not its work's, such as a
  meeting's decision under `finish-1`, or under work whose completion `done`
  does not hold: a correction's delivery or a review;
- a file an outcome names is missing, including a recorded candidate's
  `candidate.json`: `<work> names <ref>, which is missing`;
- an outcome exists without the outcome it was made from: a finish without its
  standards reading, a reading without its draft, a draft without its
  reporting, a second round without the send-back that calls for it;
- a recorded candidate's `candidate.json` no longer has the SHA-256 its outcome
  recorded, or its sealed article no longer has the SHA-256 the candidate
  records;
- a pending correction names a story with no delivered version.

## Reading `day.grl`

A rule has a name, one `when` and one action:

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

Read it aloud: when no hand-over has failed, either meeting assigned a story
and the first reporting is not done, propose the first reporting. Each rule
states all of its own prerequisites, so the order of the rules in the file
carries no meaning.

`Propose` names a kind of work and, where the kind has one, its round, its
correction or its review outcome:

| `Propose` | Work |
| --- | --- |
| `Propose("correct", Correction.id)` | the editor corrects the oldest pending notice's story |
| `Propose("deliver-correction", Correction.id)` | the corrected page is delivered and the notice resolved |
| `Propose("observe")` | the seed is observed |
| `Propose("pitch", 1)`, `Propose("pitch", 2)` | the reporter pitches |
| `Propose("meet", 1)`, `Propose("meet", 2)` | the story meeting |
| `Propose("report", 1)`, `Propose("report", 2)` | the reporter reports |
| `Propose("write", 1)`, `Propose("write", 2)` | the writer writes |
| `Propose("check", 1)`, `Propose("check", 2)` | standards reads the page |
| `Propose("finish", 1)`, `Propose("finish", 2)` | the editor finishes |
| `Propose("deliver")` | the approved story is delivered |
| `Propose("review", "approved")`, `"hold"`, `"spike"` | the reader's editor reviews the ending and closes the cycle |

The one-send-back limits are visible as absences: the file holds no rule for a
third meeting or a third finish.

The file's layout is fixed. Rules are separated by blank lines, a comment is a
whole line beginning `//`, comparisons use `==` (and `>` for the count), and a
group is parenthesized where its operator differs from the one around it.

## The adapter's guards

`day/rules.rs` is the only module that names `rust_rule_engine`, pinned at
exactly 1.21.7. It offers `Rules::compiled()`, `evaluate` and `explain`, and
it answers behaviour measured against that version:

| The engine | The adapter |
| --- | --- |
| parses text that is not GRL into zero rules, and skips text between and around rules | accounts for the whole source |
| accepts a comparison between a fact and a literal of another type, which then never holds | checks every comparison against the fact's declared type, and a string literal against the fact's declared values |
| hands any arguments to an action handler | builds each `Propose` into a piece of Gazette work at load |
| fires a rule without `no-loop` on every cycle up to its bound and reports success | refuses a rule without `no-loop`, and fails an evaluation that reaches the bound |
| remembers `no-loop` firings across evaluations | builds a fresh engine for each evaluation |
| reads a missing or mistyped fact as false | builds facts from the typed snapshot, and refuses a rule naming a fact outside it |
| keeps the proposals collected before an action fails | returns either a whole decision or an error |
| lets a rule assign to facts, log to stdout or call a method | refuses any action other than `Propose`, and evaluates a copy of the facts |
| passes duplicates through in priority order | returns a sorted set |

The file a reader opens is the policy the engine evaluates. The adapter gives
each rule to the engine's parser, writes the parsed rule back out in the fixed
layout and requires that text to equal the file's, whitespace aside. A
character the parser skipped is missing from what it parsed, so the comparison
fails and the file is refused.

Before parsing, the adapter also refuses quoted text containing whitespace
that this normalization would alter: leading or trailing spaces, a run of
spaces, a tab, a line break or other whitespace besides a single ASCII space
between characters. It reports
`day.grl: quoted text contains whitespace the adapter would alter`.

`gazette cycle` validates the rules before it claims a cycle.

## Inspecting a decision

```sh
gazette decide --config /absolute/path/gazette.toml
gazette decide --config /absolute/path/gazette.toml --work deliver
```

`decide` reads the newsroom without taking its lock and changes nothing. It
prints the cycle, the facts, the SHA-256 of `day.grl` with the engine's
version, the proposed work, the rules that fired, the saved role and the
recorded delivery. With `--work` it adds each rule that proposes that work
and, for every comparison in it, the value read and whether it held:

```json
{
  "cycle": "2026-10-01",
  "facts": {
    "Cycle.failed": false,
    "Finish1.decision": "approve",
    "Finish2.decision": "none",
    "Story.delivered": false
  },
  "rules": {
    "sha256": "<SHA-256 of day.grl>",
    "engine": "rust-rule-engine 1.21.7"
  },
  "proposed": ["deliver"],
  "fired": ["DeliverTheApprovedStory"],
  "role": null,
  "delivery": null,
  "explanation": [
    {
      "rule": "DeliverTheApprovedStory",
      "when": {
        "all": [
          {"comparison": {"fact": "Cycle.failed", "operator": "==", "literal": false, "value": false, "held": true}},
          {"any": [
            {"comparison": {"fact": "Finish1.decision", "operator": "==", "literal": "approve", "value": "approve", "held": true}},
            {"comparison": {"fact": "Finish2.decision", "operator": "==", "literal": "approve", "value": "none", "held": false}}
          ]},
          {"comparison": {"fact": "Story.delivered", "operator": "==", "literal": false, "value": false, "held": true}}
        ]
      }
    }
  ]
}
```

The hypothetical example shows four of the eighteen facts and is laid out
compactly; the command prints every fact, one value to a line. Work is named as
it is recorded: `observe`, `pitch-1`, `finish-2`, `deliver`, `review-hold`,
`correct-<notice>`. On an idle newsroom `cycle` is `null`, the facts carry the
pending corrections, and `delivery` is the recorded delivery.

For `--work correct-<notice>` or `--work deliver-correction-<notice>`, the
explanation also compares `Correction.id` with the named notice, showing the
value read and whether it matched. A notice other than the oldest pending one
does not satisfy the explanation, even when the rule's other comparisons hold.

## Three decisions in Rust

- The one repair a hand-over receives belongs to executing a hand-over.
- The decisions a role may return in each round belong to accepting its
  return: the second meeting may only assign or hold, and the second finish
  may only approve or spike.
- The guards on `gazette abandon` read the recorded outcomes directly, so a
  cycle that observation refuses can still be abandoned unless abandonment's
  own guards refuse it: a delivery recorded or waiting to be recorded, or a
  reader's editor who has started. Then the cycle goes forward once what
  observation names is restored.

## Where another engine would fit

Three seams bound the rule engine. Another engine, or plain Rust, replaces
`day/rules.rs` by meeting them:

- **The adapter's guards.** The table above is the contract: a whole source,
  typed comparisons, `Propose` as the only action, and a whole decision or an
  error.
- **The pass and its settling conditions.** The controller needs a set of work
  requests with the rules that proposed them. One request is dispatched; none,
  or two, stops the command.
- **The shape of `decide`.** The facts, the proposals, the rules that fired
  and, per rule, its comparisons with the value read and whether each held.
