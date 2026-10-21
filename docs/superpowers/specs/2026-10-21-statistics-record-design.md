# The statistics record

## Intent

Gazette keeps a dated, machine-readable record of what it observes of WeForge
each day, so that WeForge's early history survives in a form a later analyst
can trust. The record is written by the newspaper day's collection step into
the newsroom, in plain text with a codebook beside it, and it only grows.

The analyst it is written for is a language model with a shell, months or
years from now, asked an ad hoc question about how WeForge grew. That reader
opens the directory, reads the codebook, and queries the files with DuckDB
or pandas in one statement. Nothing in the record needs Gazette's binary, a
database engine or a schema registry to be understood.

## Why

Some of what Gazette sees today cannot be seen again. A repository that
leaves the seed takes its history with it. The number of nodes seeding a
repository, who its delegates were, which repositories existed on a given
day: none of these are written anywhere durable. WeForge's own published
counts change in place. Gazette already fetches all of this every day and
keeps the raw responses as evidence, but evidence is a pile of hashed
captures, not a series anyone can analyse.

The record settles two things at the start, because they are the things a
sloppy first version would get wrong and could not be fixed later: the shape
of a row, and the meaning of every name in it.

## Goals

- A collection writes an interpretable historical record: every row carries
  its day, its collection time, its source and a name whose definition the
  codebook gives with unit and population.
- Later collections preserve earlier rows. Files are appended, never
  rewritten.
- A missing or failed observation is a row that says so. A zero is a zero.
- A changed definition is a new name. Rows under different names are never
  combined by accident.
- Collection failures are visible and never stop the newspaper.
- The record lives in the newsroom, which the gazette guest backs up nightly.
- The record is retrievable for analysis by copying one directory.

## Non-goals

- The WeForge observatory, a dashboard, a general analytics platform, or any
  export interface beyond the directory itself.
- Shared runtime extraction or completion of the infrastructure migration.
- Publishing the record on Radicle. The directory is shaped so that a later
  design can publish it unchanged, and that design decides whether to.
- Observations from sources Gazette does not already read.

## Anti-goals

- A second copy of the record in another format. There is one record, in
  text. An analysis engine builds whatever working form it wants in memory
  and discards it. A derived database kept on disk would be the copy people
  trusted by mistake.
- Daily counts in place of items. A row per repository per day with "new
  commits: 12" cannot answer when the work was done, who did it, whether a
  fork repeated it, or whether a repository arrived carrying history. The
  per-item rows can, and daily counts are one query over them.
- Deltas in the state table. A gauge is recorded as its level. Changes are
  derived at analysis time.
- Recounting WeForge each day. The work of a collection is proportional to
  that day's listing and that day's new activity, never to the size of the
  record.

## Constraints

- The collector runs inside the newspaper day, after the seed observation
  and site capture, on the gazette guest, once a day at 00:00 UTC.
- Its inputs are what the day already has: the usable baseline, the latest
  earlier usable baseline, the retained mirrors under `sources/`, the
  evidence pages the baseline cites, and the site capture with WeForge's
  `stats.json`.
- The newsroom is kept whole and never garbage-collected; the Borg job backs
  up `/var/lib/gazette` nightly and after each published day. A backup
  carries the whole record because the record is append-only.
- Types are the description of each JSON shape, as the typed hand-overs
  design set out. The codebook is prose for the analyst; the Rust types are
  what the collector writes.

## The two kinds of observation

Every observation is one of two kinds, and the choice is made per metric.

**A first observation** is an item WeForge is seen to hold that it was not
seen to hold before: a commit, a patch, an issue, a tag, a repository, a
delegate identity. First observations go in the ledger, one row per item,
dated by the day Gazette first saw the item. Totals over the ledger never
fall when a repository leaves, which is how WeForge's history is told: a
commit counts on the day WeForge first served it, the way a hamburger counts
when it is sold.

**A level** is a value that can only be known by looking, because no event
records its change: how many nodes seed a repository, how many repositories
the seed lists, what WeForge's site publishes as its counts. Levels go in
the state table, one row per metric per scope per day.

Each ledger row carries two times, following Bellemare's distinction between
event time and ingestion time: `observed` is the collection day, and
`occurred` is the item's own timestamp when its source gives one, such as a
commit's author date or an issue's creation time. The headline history is
told by `observed`; `occurred` lets an analyst tell a repository that
arrived with ten years of commits from one that was busy.

## What is collected first, and why

The initial set is what today's sources give reliably and what a later
analyst could not recover. Every name below is a permanent name in the
codebook.

### Ledger kinds

| Kind | Item | `occurred` | Attributes |
| --- | --- | --- | --- |
| `repository.observed` | a repository ID first listed by the seed | none | name, default branch, visibility, delegates |
| `repository.withdrawn` | a repository no longer listed, after being listed | none | |
| `repository.returned` | a withdrawn repository listed again | none | |
| `commit.observed` | a commit first reachable from a repository's heads | author date | author name, author email, the head it was first reached from |
| `patch.observed` | a patch ID first listed for a repository | the patch's own timestamp | state |
| `patch.changed` | a listed patch whose state differs from the last observation | none | from, to |
| `issue.observed` | an issue ID first listed for a repository | the issue's own timestamp | state |
| `issue.changed` | a listed issue whose state differs from the last observation | none | from, to |
| `tag.observed` | a tag first listed for a repository | none | target |
| `identity.observed` | a DID first seen as a delegate of any listed repository | none | alias, the repository it was first seen delegating |

The subject of a commit, patch, issue or tag row is the repository ID. A
commit present in two repositories gets two rows, one per repository; the
codebook says so, and de-duplication across forks is a query.

Why these cannot wait: the seed is the only place these items are listed,
and a repository that is withdrawn takes its commits, patches, issues and
tags out of every later listing. The delegate list and a patch or issue's
state have no history anywhere.

### State metrics

| Metric | Scope | Unit | Source |
| --- | --- | --- | --- |
| `seed.repositories` | the seed node | repositories listed | seed listing |
| `seed.identities` | the seed node | distinct delegate DIDs across listed repositories | seed listing |
| `seed.issues` | the seed node | issues, summed from each repository's listed counts | seed listing |
| `seed.patches` | the seed node | patches, summed from each repository's listed counts | seed listing |
| `seed.seeders` | one repository ID | nodes seeding it, as the listing reports | seed listing |
| `site.identities`, `site.repositories`, `site.issues`, `site.commits`, `site.patches`, `site.releases` | the WeForge site | as WeForge publishes them in `stats.json` | site capture |

Why these cannot wait: seeder counts and the seed's own listing are a
moment's view of the network and are replaced by the next moment. WeForge's
published counts are overwritten in place; the site's definitions are
WeForge's, not Gazette's, and the codebook says only what the site says
about them, with the site's `generatedAt` kept as an attribute of each row.

### Derivable later, so not collected

- Totals over the ledger: commits, patches, issues, tags and repositories
  ever observed; contributors; activity per repository per period. One
  query each.
- Commits reachable in the mirrors today. The mirrors are kept, and a
  reducer over the ledger gives the arrival-day count; a `rev-list` over the
  mirrors gives the reachable count for any day someone wants it.
- Anything about the content of commits, patches or issues. The mirrors and
  the evidence hold it.

### Limitations stated up front

- The population is what the configured seed lists. "WeForge" in this record
  means that seed's view, under the node ID the collections table names.
- `observed` is a collection day, never an event date. A commit first
  observed on a Tuesday may have been pushed any time since the previous
  collection, and a collection that fails leaves a longer interval. The
  comparison module's standing limit applies: observation differences are
  not event dates.
- `patch.changed` and `issue.changed` record a transition between two
  observations, not every transition. Two changes within one interval
  appear as one.
- First observations of a repository already on the seed when the record
  starts fall on the record's first day. That is the arrival-day rule
  applied to the record's own arrival, and the codebook says so.
- Author name and email are recorded as git holds them, because they are the
  only contributor identity in a commit and the repositories are public.
  Khononov's forgettable-payload pattern is the answer if a request to
  forget ever comes: the record would be rewritten once, deliberately, under
  a new collector version, and the collections table would say so.

## The record

### Where it lives

`statistics/` in the newsroom, beside `baselines/` and `sources/`. The
directory is self-contained: copy it anywhere and it is still the record.
The newsroom's existing `statistics.jsonl` is retired; its lines become
`site.*` rows in the state table on the record's first run, and the front
page's snapshot reads the state table instead. There is one home for
WeForge's published figures.

### Layout

```
statistics/
  codebook.md            what every name means, written by the collector
  collections.jsonl      one row per covered baseline
  ledger/2026-10.jsonl   first observations, one file per month of `observed`
  state/2026-10.jsonl    levels, one file per month of `day`
  cursor.json            the collector's bookmark; not part of the record
```

JSON Lines, UTF-8, one object per line, keys in a fixed order. Monthly files
keep any one file bounded and let a query over a period open only its
months. DuckDB reads `ledger/*.jsonl` as one table.

`cursor.json` is the one file the collector rewrites. It holds, per
repository, the heads whose commits the ledger has been written up to and
the baseline whose patch and issue pages the ledger last covered. It is
derivable from the ledger and the baselines, so losing it costs a rebuild,
never history. The codebook says it is a bookmark and an analyst ignores it.

### Rows

A collection row:

```json
{"day":"2026-10-22","collected_at":"2026-10-22T00:04:11Z","node":"z6Mk…",
 "collector":"gazette 0.1.0","codebook":"sha256:…",
 "baseline":"baselines/…json","previous":"baselines/…json",
 "sources":{"seed":"ok","mirrors":"incomplete","site":"failed"},
 "detail":["site: stats.json unavailable: 503"]}
```

A ledger row:

```json
{"observed":"2026-10-22","kind":"commit.observed",
 "subject":"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW","id":"b160ed9…",
 "occurred":"2026-10-21T18:02:40+00:00",
 "attributes":{"author_name":"…","author_email":"…","head":"refs/heads/main"}}
```

A state row:

```json
{"day":"2026-10-22","collected_at":"2026-10-22T00:04:11Z",
 "metric":"seed.seeders","scope":"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW",
 "value":12,"status":"ok","source":"seed listing","attributes":{}}
```

`status` is one of `ok`, `incomplete` or `failed`. `ok` has a value.
`incomplete` has a value and a recorded gap behind it, such as a listing the
seed cut off. `failed` has `"value":null` and the reason in the collection
row's detail. Every metric the codebook defines gets a row every day, so an
absent row for a day means the collection itself did not run, and the
collections table shows that too.

`codebook` in the collection row is the SHA-256 of the codebook text the
collector carries, so every row is tied to the exact definitions in force
when it was written.

### The codebook

`codebook.md` is written by the collector from text embedded in the binary,
whenever the text differs from the file present, so the record always
carries the definitions that produced its newest rows. Its source lives in
the repository with the code that writes the rows. It says:

- what the record is and how to read it, with one DuckDB example;
- each table's fields, in order, with types;
- each ledger kind and state metric: definition, unit, population or scope,
  source, the day it was introduced, and if retired, the day and the name
  that replaced it;
- the limitations above;
- the arrival-day rule and the fork rule.

A name, once in the codebook, is never redefined. Changing what a metric
means, or how it is measured, introduces a new name and retires the old one
with a pointer to its successor. Rows written under the old name stay as
they are.

### Rules the collector keeps

- Append only. The collector never rewrites a line in `collections.jsonl`,
  `ledger/` or `state/`. The one exception is the deliberate, versioned
  rewrite described under limitations, which is not something the day does.
- One collection per baseline. A collection covers one usable baseline and
  names it; a baseline whose row is already in `collections.jsonl` is not
  covered again. The day's checkpointing already makes the collect step
  resume safely; this rule keeps a resumed day from writing twice, and it
  lets a baseline that a failed or abandoned day left behind be covered by
  the next collection, which simply catches up.
- The cursor is the memory. What counts as "first" is decided against the
  cursor: commits by `git rev-list` from today's heads excluding the heads
  the cursor holds for that repository, patches and issues against the
  pages of the baseline the cursor names for it. Never by reading the
  ledger, and never by what the comparison module picked as "previous",
  which can be a baseline the record did not cover. That is what keeps a
  collection proportional to the day's activity.
- The cursor moves only past what was written. If a repository's mirror
  could not be fetched today, its commit rows are not written, its heads in
  the cursor stay where they were, and the collection row names it under
  `incomplete`; when the mirror next fetches, the commits since the cursor's
  heads are written once. The same holds per repository for patch and issue
  pages the seed cut off. A repository the cursor has never seen is read
  from the beginning of its history, which is the arrival-day rule.
- If the seed baseline is unusable the day already stops before this step.
  If `stats.json` is missing or unparseable, six `site.*` rows are written
  as `failed`.
- Validate before writing. Rows are built from the typed structures the
  collector already has; a row that cannot be built is a `failed` status,
  never a malformed line.

### First run

On the first collection with the record present, the collector replays
every usable baseline the newsroom holds, in order of each baseline's
`captured_at`, so the ledger and state tables start at the newsroom's
founding rather than at the record's. A replayed baseline's rows carry the
UTC day of its `captured_at` as `observed` and `day`, the time of the replay
as `collected_at`, and a `replayed` detail line in the collection row.
Whether a day named the baseline does not matter: a baseline an abandoned
day left behind is covered like any other, and when two usable baselines
share a day the first covers what it shows and the second adds only what is
new, under the one-collection-per-baseline rule. The retired
`statistics.jsonl` lines are imported in the same run as `site.*` rows
under their own dates, before any baseline is replayed, so that the
previous figure for the day's own `site.*` rows is already there.

### What read the old series

Four things read `statistics.jsonl` today: the day's `changes.json`, which
carries the previous figures to the observer and desk; the observer's
statistics-series input and its introduction; the standards shift's edition
index; and the front-page snapshot. All four keep the shape they have and
read it from the `site.*` rows of the state table through one function,
the way the series was read through one function before. Nothing is kept
on disk for them. The statistics step therefore runs after the site capture
and before `changes.json` is computed, and `Done::Collect.statistics` keeps
carrying the day's current figures as it does now.

## Cadence

Once a day, at the newspaper day's own collection, which the timer starts at
00:00 UTC. Levels on this network move over days, not hours, so a daily
sample is a faithful series. First observations are not sampled at all: the
heads-and-listing comparison catches every item that arrived since the last
usable observation, however long ago it was. So a missed day loses nothing
from the ledger and one sample from each level, and the collections table
shows the gap.

## Failure

The statistics step never fails the day. It runs after the site capture and
before the day's changes are computed, writes what it can, records
what it could not in the collection row, and prints one line per failed
source to standard error so a timer log shows it. A day with a `failed`
source still publishes. The retired snapshot path kept this behaviour
already: a missing `stats.json` dropped the front-page table and nothing
else, and that stays true, with the front page reading `site.*` rows whose
status is `ok`.

## Retrieval

The record is the directory. For analysis, copy `statistics/` off the guest
with the operator's existing SSH access, or restore it from a Borg backup,
and point an engine at it:

```sql
SELECT observed, count(*) FROM 'ledger/*.jsonl'
WHERE kind = 'commit.observed' GROUP BY 1 ORDER BY 1;
```

A later design may seed the directory as a Radicle repository; nothing in
the layout would change.

## What the reference library says

Two books in the reference library cover this ground and were read for it.

- Vlad Khononov, *Learning Domain-Driven Design* (978-1-098-10013-1,
  `learningdomain-drivendesign.epub`, sha256 acad9f41…), chapter 7,
  `OEBPS/ch07.html#event_sourcing`: sections Source of Truth, Event Store,
  Advantages, Disadvantages, Performance and Why Can't I Just…? read in
  full. The event store "should not allow modifying or deleting the events
  since it's append-only storage"; the pattern "is nothing new. The
  financial industry uses events to represent changes in a ledger"; its hard
  part is evolving the model, since "events are immutable" and changing an
  event's schema "is not as simple as changing a table's schema". Snapshots
  of reduced state are "an optimization that has to be justified", at
  "10,000+ events per aggregate". This design's immutable names and codebook
  are its answer to the evolution problem, and it keeps no reduced state.
- Adam Bellemare, *Building Event-Driven Microservices*, second edition
  (979-8-341-62219-7, `buildingevent-drivenmicroservices2ndedition.epub`,
  sha256 278be29e…). Chapter 9, `OEBPS/ch09.html`, sections Timestamps and
  Processing Based on Event Time, Processing Time, and Ingestion Time, read
  in full: event time is "the local timestamp assigned to the event by the
  producer at the time the event occurred", ingestion time is when the
  system took it in, and "for the most accurate depiction of events in the
  real world, it is best to use the locally assigned event time provided you
  can rely on its accuracy". The ledger carries both as `occurred` and
  `observed`. Chapter 5, `OEBPS/ch05.html`, sections Introduction to Event
  Types, Delta Events, Delta Events for Event Sourcing, Inability to
  maintain historical data and Where Do I Use Delta and State Events?, read
  in full: state events are "level, noun, or fact type events", deltas are
  "edge, verb, or action type events" whose interpreting logic must travel
  with them. The state table holds levels for that reason, and the
  codebook travels with the ledger.

Neither book addresses codebook conventions for a text record or the
distinction between missing and zero; those parts of the design are the
author's own, drawn from the briefing's requirements.

## Left to the builder

- The Rust types for the three rows and the cursor.
- How `git rev-list` is driven to list commits reachable from today's heads
  and not from the cursor's heads, including new branches and force-pushed
  heads, and how the author fields are read.
- Reading patch and issue IDs, states and timestamps from the baseline's
  evidence pages, and matching the cursor baseline's pages for `*.changed`
  rows.
- Extending the fake seed the tests use, which serves none of the listing
  fields the attributes come from.
- The exact wording and order of the codebook, within what this design says
  it must contain.
- The replay of existing baselines on first run, and the import of
  `statistics.jsonl`.
- Which tests change: the collect step, the snapshot's source, the newsroom
  layout in `docs/operations.md`.

## Acceptance

- A day on a newsroom produces `statistics/` with a codebook, a collection
  row, ledger rows for everything the seed listed, and a state row for every
  defined metric.
- A second day appends and changes no earlier line.
- A day with `stats.json` unavailable publishes, writes six `site.*` rows
  with `status` `failed`, and names the failure in the collection row and on
  standard error.
- A repository withdrawn between two days yields a `repository.withdrawn`
  row, and its earlier commit rows are untouched.
- A repository whose mirror fails one day and fetches the next yields each
  commit since the last written heads exactly once.
- A usable baseline that no day completed is covered by the next collection,
  and nothing it showed is missed or written twice.
- DuckDB, pointed at a copy of the directory, answers the example query.
