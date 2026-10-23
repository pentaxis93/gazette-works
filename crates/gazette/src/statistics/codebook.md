# The statistics record

This directory, `statistics/` in the `gazette` repository, is Gazette's
daily record of what it observes of WeForge. Gazette is WeForge's newspaper,
and the `gazette` repository is the paper: its editions, its stories and this
record. The record is written by the newsroom, the directory where Gazette
keeps its working files, including the seed observations this record is
built from. Every edition commit carries it as the newsroom left it, so a
clone of the paper holds the figures beside the stories. WeForge is a
software forge on Radicle, a peer-to-peer network for git repositories: a
seed node serves WeForge's repositories, and WeForge's site publishes counts
of them. Once a day Gazette reads the seed's listing of repositories, keeps
a git mirror of each listed repository, and fetches the counts the site
publishes. Each daily reading adds rows here.

The record has two tables. The ledger holds first observations: one row for
each commit, patch, issue, tag, repository and delegate identity, dated by
the day Gazette first saw it. The state table holds levels: values that are
known only by looking, such as how many nodes seed a repository, one row per
metric per scope per collection. A third file, `collections.jsonl`, says when
each collection ran, what it covered and which of its sources it could read.

Every file is UTF-8 text. The directory is self-contained: copy it anywhere
and it is still the record. An analysis engine reads the files directly; for
example, DuckDB, run from inside this directory, counts the commits WeForge
first served on each day:

```sql
SELECT observed, count(*) FROM 'ledger/*.jsonl'
WHERE kind = 'commit.observed' GROUP BY 1 ORDER BY 1;
```

"WeForge" in this record means what one seed node lists, the node whose ID
each collection row names in `node`.

## The files

| File | Contents |
| --- | --- |
| `codebook.md` | This text: what every file, field and name means. |
| `collections.jsonl` | One row per collection. |
| `ledger/YYYY-MM.jsonl` | Ledger rows, one file per calendar month of `observed`. |
| `state/YYYY-MM.jsonl` | State rows, one file per calendar month of `day`. |
| `cursor.json` | The collector's bookmark, kept only in the newsroom and absent from the repository. An analyst ignores the whole file. |

The three tables are JSON Lines: one compact JSON object per line. A row's
fields appear in the order the sections below give, and the keys inside its
`attributes` or `sources` object appear in alphabetical order. Lines are
only ever appended; a line, once written, stays as it is. DuckDB reads
`ledger/*.jsonl` or `state/*.jsonl` as one table, and a query over a period
can open just the months it needs.

`cursor.json` holds what the collector has already written rows for: each
repository's branch heads, tags and last-read issue and patch pages, and the
identities seen so far. Between preparing a collection and writing it, it
also holds that collection as a `pending` plan. The collector rewrites this
file each time it prepares or writes a collection, and a run with nothing new
to cover leaves it as it is. Everything in it is derivable from the ledger
and Gazette's stored seed observations.

Gazette writes `codebook.md` from the text built into its program, and
rewrites it whenever the file differs from that text. Each collection row
carries the SHA-256 of the codebook text in force when it was written, so a
row can be matched to the exact definitions that produced it.

## Collections: `collections.jsonl`

A collection is one run of the collector over one seed observation, which
Gazette calls a baseline. A baseline is usable when Gazette read the seed's
repository listing in full. Each usable baseline is covered by exactly one
collection; an unusable baseline has no collection and adds no rows.

| Field | Type | Meaning |
| --- | --- | --- |
| `day` | date, `YYYY-MM-DD` | The collection day. |
| `collected_at` | RFC 3339 UTC timestamp, whole seconds | When the collection's rows were written. |
| `node` | string | The seed's node ID, such as `z6Mk…`. |
| `collector` | string | The program and version that wrote the rows, such as `gazette 0.1.0`. |
| `codebook` | string | `sha256:` and the 64 hexadecimal digits of the codebook text the collector carried. |
| `baseline` | string | The baseline this collection covered: Gazette's internal observation of the seed, named by its path in the newsroom, `baselines/<id>.json`. Baselines stay in the newsroom and are absent from the repository. |
| `previous` | string or null | The baseline of the collection before this one in this file; null for the first. |
| `sources` | object | The status of each source this collection read, keyed by source. |
| `detail` | array of strings | One line for each gap or failure, naming the source and what it lacked. |

The collection day is the date a collection's rows are filed under. For the
baseline Gazette captured for that day's newspaper, it is the newspaper's
edition date. A baseline can also be covered later: the record's first run
replays every usable baseline Gazette already held, and a later run catches
up a usable baseline that an unfinished day left behind. Such a collection's
day is the UTC date on which the baseline's capture ended, and its `detail`
begins with the line `replayed`. The ledger's `observed` and the state
table's `day` carry the collection day of the collection that wrote them,
with one exception: the imported `site.*` rows described under the state
metrics keep the dates of the series they came from.

`sources` has up to three keys, each holding a status from the section on
status below:

- `seed`: the seed's repository listing and each repository's issue and
  patch pages. It is `incomplete` when a repository's issue or patch pages
  were incomplete or could not be read, when entries without an id or state
  were skipped, when a newly observed issue or patch gives a timestamp that
  is not whole seconds in range, or when any `seed.*` row is `incomplete` or
  `failed`, such as a repository listed without a seeding count; otherwise
  it is `ok`. The `detail` lines say which part. A repository's issues or
  patches whose pages were incomplete or unreadable get their rows from the
  next collection that reads those pages in full.
- `mirrors`: Gazette's git mirrors of the listed repositories, which give
  commits and tags. It is `ok` when every listed repository's commits were
  written from a mirror holding every branch head the listing names,
  `failed` when no repository's commits were written, and `incomplete`
  otherwise. A mirror can lack a head the listing names; its repository
  still gets rows for the commits reachable from the heads the mirror
  holds, and the commits behind the missing head get theirs from the first
  collection whose mirror holds it.
- `site`: the counts WeForge publishes in its site's `stats.json`. It is
  `ok` or `failed`. The day's own collection reads the site; a replayed
  baseline's collection row has no `site` key.

After `replayed`, each `detail` line starts with its source, and most go
on to name the repository. These are the forms the lines take, the `site`
line carrying the site capture's own account of `stats.json` as it
reported it:

```
replayed
site: https://<site>/stats.json returned HTTP 503
seed <repository ID>: no seeding count listed
seed <repository ID>: no issues count listed
seed <repository ID> patches: listing incomplete
seed <repository ID> issues: 2 entries without an id or state were skipped
seed <repository ID> issues: 1 entries have a timestamp that is not whole seconds in range, so occurred is null: <issue ID>
seed <repository ID> patches: <why the pages could not be read>
mirrors <repository ID>: <the error the fetch or git reported>
mirrors <repository ID>: the mirror was not fetched
mirrors <repository ID>: the baseline names no mirror
mirrors <repository ID>: heads not retrieved: refs/heads/main at <commit SHA>
```

## The ledger: `ledger/YYYY-MM.jsonl`

| Field | Type | Meaning |
| --- | --- | --- |
| `observed` | date, `YYYY-MM-DD` | The collection day of the observation the row records. |
| `kind` | string | What the row records; one of the kinds below. |
| `subject` | string | The repository ID (`rad:z…`) for repository, commit, patch, issue and tag rows; the seed's node ID for identity rows. |
| `id` | string | The item: a commit SHA, patch ID, issue ID, tag name, repository ID or DID, as the kind says. |
| `occurred` | RFC 3339 timestamp or null | The item's own time, when its source gives one. |
| `attributes` | object | Facts about the item, named for each kind below. |

Each ledger row carries two times. `observed` is when Gazette saw the item,
and the record's history is told by it: a commit counts on the day WeForge
first served it. `occurred` is the time the item gives for itself, such as a
commit's author date. Together they tell a repository that arrived carrying
ten years of history from one whose work happened this week.

An example row, with hypothetical author fields:

```json
{"observed":"2026-10-22","kind":"commit.observed","subject":"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW","id":"b160ed9…","occurred":"2026-10-21T18:02:40+02:00","attributes":{"author_email":"writer@example.invalid","author_name":"A. Writer","head":"refs/heads/main"}}
```

### Ledger kinds

Every kind below was introduced on 2026-10-21 and is in force.

**`repository.observed`**: a repository ID the seed lists, seen by the
record for the first time. `subject` and `id` are the repository ID.
`occurred` is null. Attributes: `name`, the project name the listing gives;
`default_branch`, its default branch as a ref such as `refs/heads/main`;
`visibility`, as the listing gives it, such as `public`; `delegates`, an
array of the DIDs that the repository names as its delegates, the identities
that sign its canonical state. `name`, `default_branch` and `visibility` are
null when the listing omits them. Source: the seed listing.

**`repository.withdrawn`**: a repository the seed listed at the record's
previous observation of it and lists no longer. `subject` and `id` are the
repository ID, `occurred` is null and `attributes` is empty. The
repository's earlier rows stay in the ledger. Source: the seed listing.

**`repository.returned`**: a withdrawn repository the seed lists again.
`subject` and `id` are the repository ID, `occurred` is null and
`attributes` is empty. Its commits, patches, issues and tags continue from
where the record left them, so only items new since then get rows. Source:
the seed listing.

**`commit.observed`**: a commit newly reachable from one of a listed
repository's branch heads in Gazette's mirror: reachable now, and not from
the heads up to which the record last wrote that repository's commits.
`subject` is the repository ID and `id` the full 40-digit commit SHA.
`occurred` is the author date as git writes it in strict ISO 8601, with the
author's own UTC offset, such as `2026-10-21T18:02:40+02:00`. An offset of
zero appears as `Z` from current git and as `+00:00` from older versions.
Attributes: `author_name` and `author_email`, as git holds them; `head`, the
branch ref the commit was first reached from, such as `refs/heads/main`.
When a commit is reachable from several heads it is attributed to the
default branch first, then to the others in name order. Source: the mirrors.

**`patch.observed`**: a patch ID first listed for a repository. `subject` is
the repository ID and `id` the patch ID. `occurred` is the time of the
patch's earliest revision, in UTC, or null when the page gives none or gives
a timestamp that is not whole seconds in range. Attribute: `state`, the
patch's state as the seed reports it, such as `open`, `draft`, `merged` or
`archived`. Source: the seed's patch pages.

**`patch.changed`**: a listed patch whose state differs from the state the
record last observed for it. `subject` is the repository ID and `id` the
patch ID; `occurred` is null. Attributes: `from`, the state last observed;
`to`, the state observed now. Source: the seed's patch pages.

**`issue.observed`**: an issue ID first listed for a repository. `subject`
is the repository ID and `id` the issue ID. `occurred` is the time of the
issue's earliest comment, its opening, in UTC, or null when the page gives
none or gives a timestamp that is not whole seconds in range. Attribute:
`state`, the issue's state as the seed reports it, such as `open` or
`closed`. Source: the seed's issue pages.

**`issue.changed`**: a listed issue whose state differs from the state the
record last observed for it. `subject` is the repository ID and `id` the
issue ID; `occurred` is null. Attributes: `from`, the state last observed;
`to`, the state observed now. Source: the seed's issue pages.

**`tag.observed`**: a tag first present in a listed repository's mirror.
`subject` is the repository ID and `id` the tag's full ref name, such as
`refs/tags/v1.0`. `occurred` is null. Attribute: `target`, the ID of the
object the tag ref points to, which is the tag object for an annotated tag
and the commit for a lightweight one. Source: the mirrors.

**`identity.observed`**: a DID first seen as a delegate of any listed
repository. `subject` is the seed's node ID and `id` the DID, such as
`did:key:z6Mk…`. `occurred` is null. Attributes: `alias`, the name the
listing gives the delegate, or null; `repository`, the repository ID it was
first seen delegating. Source: the seed listing.

## The state table: `state/YYYY-MM.jsonl`

| Field | Type | Meaning |
| --- | --- | --- |
| `day` | date, `YYYY-MM-DD` | The collection day. |
| `collected_at` | RFC 3339 UTC timestamp, whole seconds | When the row was written. |
| `metric` | string | What was measured; one of the metrics below. |
| `scope` | string | What the value describes: the seed's node ID, a repository ID or the configured site URL, as the metric says. |
| `value` | integer or null | The level observed. |
| `status` | string | `ok`, `incomplete` or `failed`. |
| `source` | string | `seed listing` or `site capture`. |
| `attributes` | object | Facts about the observation, named for each metric below. |

Each row records a level, the value as it stood when Gazette looked. A
change is the difference between two rows of the same metric and scope.
Two collections can share a day. Each writes a row for every metric and
scope it observed, so a metric and scope that both observed has two rows
that day, and the one with the later `collected_at` is the later
observation.

An example row:

```json
{"day":"2026-10-22","collected_at":"2026-10-22T00:04:11Z","metric":"seed.seeders","scope":"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW","value":12,"status":"ok","source":"seed listing","attributes":{}}
```

### Status

- `ok`: `value` holds the level, read in full.
- `incomplete`: `value` holds a level with a known gap behind it, such as a
  sum missing one repository's count. The collection row's `detail` names
  the gap.
- `failed`: `value` is `null`. The collection row's `detail` gives the
  reason.

A zero is a measured zero. A collection writes a row for each metric whose
source it read, in each scope that applies at that moment: `seed.repositories`,
`seed.identities`, `seed.issues` and `seed.patches` in every collection,
`seed.seeders` for each repository the seed lists at that moment, and the
`site.*` metrics in the collection of each day's own baseline. A row is
therefore absent for a repository the seed did not list, for the `site.*`
metrics of a replayed collection, and for a day on which no collection ran.
`collections.jsonl` is the evidence of which collections ran, and each row's
`sources` says which sources that collection read.

### State metrics

Every metric below was introduced on 2026-10-21 and is in force. The `seed.*`
metrics have `source` `seed listing` and empty `attributes`. Every
collection writes them, `seed.seeders` once for each listed repository.
They count what the seed's public repository listing shows.

**`seed.repositories`**: the number of repositories the seed lists. Unit:
repositories. Scope: the seed's node ID.

**`seed.identities`**: the number of distinct delegate DIDs across the listed
repositories. Unit: identities. Scope: the seed's node ID.

**`seed.issues`**: the number of issues in every state, summed over the
listed repositories from the counts the listing gives for each. Unit:
issues. Scope: the seed's node ID. When a repository's listing gives no
issue count, the row is `incomplete` and holds the sum over the rest.

**`seed.patches`**: the number of patches in every state, summed over the
listed repositories from the counts the listing gives for each. Unit:
patches. Scope: the seed's node ID. When a repository's listing gives no
patch count, the row is `incomplete` and holds the sum over the rest.

**`seed.seeders`**: the number of nodes seeding one repository, as the
listing reports it. Unit: nodes. Scope: the repository ID, one row for each
listed repository. When the listing gives no count for a repository, its
row is `failed`.

The `site.*` metrics are the counts WeForge publishes in `stats.json` on its
site, under `stats`. Their definitions are WeForge's: each is the figure the
site published under that field, and WeForge can change how it computes one
while the name here stays the same. They have `source` `site capture` and
scope the configured site URL, and are written by the collection of each
day's own baseline. Unit: the count the field names.

| Metric | Field in `stats.json` |
| --- | --- |
| `site.identities` | `stats.identities` |
| `site.repositories` | `stats.repositories` |
| `site.issues` | `stats.issues` |
| `site.commits` | `stats.commits` |
| `site.patches` | `stats.patches` |
| `site.releases` | `stats.releases` |

Every `ok` `site.*` row carries the attribute `generated_at`, the site's
own `generatedAt` time for the figures. When `stats.json` is missing or
unreadable, all six rows are `failed`, and a `failed` row's `attributes` is
empty. Figures Gazette kept before this record began are `site.*` rows
under their original dates that also carry the attribute `imported_from`,
whose value `statistics.jsonl` names the series they came from; their
`collected_at` is the time of the import.

## Rules the record keeps

**Names are permanent.** A kind or metric means what this codebook first
said it means, for as long as the record exists. A change to what a name
measures, or to how it is measured, introduces a new name, and the old one
stays here marked retired, with the day it was retired and the name that
replaced it. Rows written under the old name keep their meaning. Every name
in this codebook is in force.

**The arrival-day rule.** An item counts on the day Gazette first saw it. A
repository that arrives with a long history puts all of its commits on its
arrival day, with their `occurred` times showing when the work was done. The
record applies the same rule to its own start: everything already on the
seed at the first baseline the record covers falls on that baseline's day.

**The fork rule.** A commit present in two repositories has two rows, one
for each repository. Counting distinct commits across forks is a query over
`id`.

**One collection per usable baseline.** Each usable baseline appears in
`collections.jsonl` once, and its rows are written once.

## Limitations

- The population is what the configured seed lists. Repositories elsewhere
  on the network, and repositories the seed holds without listing them, are
  outside the record.
- `observed` is a collection day, and an item may have arrived at any time
  since the previous collection. A day without a collection widens that
  interval and costs each level that day's row. The next collection records
  everything still present when it looks: every repository the seed then
  lists, every commit reachable from their branch heads, and every issue,
  patch and tag they then hold. What appeared and vanished within the
  interval leaves no row, such as a repository listed and withdrawn between
  two collections, or a commit a force-push made unreachable before the next
  capture.
- `patch.changed` and `issue.changed` record the difference between two
  observations. Two changes within one interval appear as one row, and a
  change undone within one interval leaves no row.
- A commit's `occurred` is the author date its author's git recorded, which
  can be set to any time and survives a rebase.
- A commit that stops being reachable from a repository's branch heads and
  later becomes reachable again, such as one on a branch that is
  force-pushed away and then restored, has a second `commit.observed` row in
  that repository, filed under the collection that saw it return. Counting
  distinct commits in a repository is a query over `subject` and `id`.
- Author names and email addresses are recorded as git holds them. They are
  the only contributor identity a commit carries, and the repositories are
  public. A request to forget one would be met by rewriting the record once,
  under a new collector version that the collections table names.
