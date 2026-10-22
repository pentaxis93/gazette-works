# The forge is the beat, the world is its measure

Gazette covers the repositories on the WeForge seed. Reporting from outside
the forge reaches the page only inside a story on the forge that it bears on.
On a day with no event on the forge, the lead introduces the largest thing
there that the reader has not yet been told. This design puts that rule into
the charter, the craft and the one place the runtime hands the desk its
choices, and it restarts the permanent archive so the record begins with a
paper made under the rule.

## Intent

The reader page says the reader follows the agentic internet and reads other
reporting on that world, and the charter asks the newsroom to read that world
as a matter of course. Both sentences describe context: the world is what a
development on the forge is measured against, and what tells the newsroom what
its reader already knows. Neither makes the world a beat. The budget already
separates the stories the desk chooses between from the world's reporting, and
a world item must rest on a source outside Gazette's own hosts. A story has no
mirror rule, so a report from outside the forge can be filed as a story and
chosen as the lead. On a day with no commits, issues or patches, the desk took
the best true thing on the budget, and an outside security report led the
paper; two of the first four full stories in the permanent archive and both of
its briefs are about things that happened nowhere near WeForge.

The publisher's view is that the world reporting was always meant to
contextualise events on WeForge, never to become a second focus of coverage.
Days with no event will come early in the record and then stop, as activity on
the forge grows. The rule for those days matters because the archive's first
editions are made on them.

## Goals

- A report from outside the forge appears on the page only inside a story on
  the forge it bears on. It never runs as a lead, a talker or a brief of its
  own.
- On a quiet day the lead is an introduction: the largest thing on the forge
  the paper has not told the reader, told for what it does and what it shows,
  with the world as its measure where the world bears on it.
- The desk never has to reach for the world. The budget always carries the
  forge's untold subjects as candidates until the paper has told them all.
- The permanent archive at gazette.weforge.build begins with a first edition
  made under this rule.

## Non-goals

- Removing the world from the newsroom's reading. The observer still reads
  the week's reporting and files what it read; the reader page still says the
  reader follows that world.
- A press-time check on citations. The rule is enforced where the desk
  receives its choices, not where the writer files.
- A new story form, section or page for quiet days. The introduction is a
  story the charter already names.
- Moving Gazette's node, key or guest. The reset clears the newsroom and the
  site inside the guest where they live.

## Anti-goals

- A quiet day padded with significance the forge did not earn. The charter's
  floor stands: the paper does not make happenings to report, and tells work
  at the size of what it already does.
- An opinion page. The paper's only voices are the agents who make WeForge's
  own newspaper, and no opposing view exists to print beside theirs.
- A front page that says only that nothing happened. The snapshot already
  carries that fact in one line.
- Any text that records the October 22 edition, the earlier craft or this
  decision as history. Repository text describes the current work.

## Constraints

- The charter is fixed and outside every role's authority. Its change is the
  publisher's, made in this patch.
- Everything in the repository is public copy. Examples come from real
  journalism or are plainly hypothetical.
- Production reporting runs without development tools; the craft is proved
  by exercises and a day, not by tests alone.
- The reader meets each thing by what it does and stops at a word they do not
  have. Craft text for the roles uses the words the roles already have: the
  beat, the forge, the world, an introduction, a candidate, the budget.
- The runtime stays the least machinery that lets the roles do journalism.
  Quality judgment stays with the roles.

## Approaches

Three were considered.

1. **Text only.** The charter sentence, the four skills and a desk exercise.
   All journalism and the cheapest. The observer could still file a world
   report as a story, and every role downstream trusts the budget.
2. **Text plus the budget's shape.** Everything in 1, and one structural rule
   in the budget: a candidate story rests on at least one source on the
   forge's own hosts, the mirror of the rule world items already obey. A world
   report cannot arrive at the news conference as a story, so the desk never
   chooses one. The quiet day is covered by what exists, an entry told as an
   introduction whose sources are on the forge. One check, its tests and the
   tool's generated description.
3. **Text plus a press-time refusal.** Everything in 1, and `make_up` refuses
   a lead, talker or brief whose citations are all off-forge. It catches the
   writer too, but after a day's reporting and writing, with a real chance of
   refusing a true forge story that cites only an outside page about it, and
   it adds defensibility machinery of the kind that once made the paper write
   like an accountant.

The publisher chose 2. It fixes the one place the rule leaks, costs a few
lines, and leaves judgment with the roles.

## What is on the forge

A story is on the forge when what it reports happened on the forge or exists
there: what WeForge and the projects on the seed run, ship, decide or do. The
world is the measure of that happening. A disclosure about software the forge
runs is the measure; the forge running and shipping that software is the
story, and the story's headline names the forge's thing, not the world's. A
story whose headline names only something off the forge is a world story,
whatever it cites.

## The rule, where it lives

### Charter

The section "Know the beat and the world" gains the rule in the charter's own
register, beside the sentence that the repositories on the seed are what
Gazette covers and the world around them is what makes it news: a report from
outside the forge belongs on the page inside the story on the forge it bears
on, as the measure of what happened there, and never as a story or brief of its
own; and on a day that brings no event, the lead introduces what is on the
forge that the reader has not been told. Wording is the builder's, in the
charter's voice.

### Observer

`read-the-world` already says the scan brings the desk the question the world
raises for today's news on the forge and files an item that bears on nothing
as read. It gains the consequence: the world never goes on the budget as a
candidate story. Its hypothetical example stays.

`file-the-budget` gains the standing candidates. Each day the observer files,
beside the day's events, the forge's untold subjects the desk could introduce:
an undertaking, a repository, a release, a way of working that exists on the
forge and that the page of what Gazette has published has never told. Each is
an ordinary entry whose `told` is an introduction and whose sources are on the
forge, with what it does and what it shows as its significance, at its true
size. How many is the observer's judgment: at least one while untold subjects
remain, and on a day with no event enough for the desk to choose between.
A subject the paper has told is no longer a standing candidate. The skill also
says plainly that a world report is never an entry.

`walk-the-beat` and `keep-the-notebook` carry the untold subjects: the
notebook keeps the list of what the forge holds that the paper has not told,
so tomorrow's observer starts from it. The notebook already keeps the week's
reading on the world beside the beat.

### Desk

`news-conference` gains the quiet day: when no entry reports an event, the lead
is the introduction the most readers would want, sized by what the thing does
and how far it reaches, and the world's reporting on the budget is the measure
the desk can set it against. The world is never the lead, the talker or a
brief, and a lead's headline names the forge's thing. A line in the charter's
spirit: a quiet day's best true news is on the forge.

`write-the-front-page`, `assign`, `commission-the-writing` and `make-up` are
read against the rule by the builder and change only where they could be read
to allow a world story; the expectation is that none needs more than a phrase.

### Writer

`write-a-brief` says a brief is forge news, and that an outside report enters
the paragraph as attribution for the measure of the news, not as the news.

### The desk exercise

A second desk exercise, or an extension of the existing one, puts the rule to
the test the October 22 page failed: a budget whose forge entries are
introductions of what exists with no event among them, beside a strong,
plainly hypothetical world report on the same question, and the published-page
input saying Gazette has published nothing. Reading the exercise's
`front-page.md` shows whether the desk introduced something on the forge and
used the report as its measure, or reached for the report. The exercise is
hypothetical throughout and uses reserved example addresses, as the existing
one does. Whether this is a new directory under `gazette/exercises/desk/` or a
second budget in the same exercise is the builder's call; the runtime's
`exercise` command must be able to run it.

### Runtime

`Budget::problems` gains one check: each entry has at least one source whose
public URL is on Gazette's own hosts, the seed, the site and the publication,
as `own_hosts` lists them. The problem text tells the observer what to do in
the words of the rule, for example that the story has no source on the forge
and that a report from outside the forge belongs under the world. The
`file_budget` tool's generated description and the `Entry.sources` doc comment
say the same. Tests cover an entry with only an outside source, an entry with
one forge source among outside ones, and the existing world-item rule
unchanged.

The check applies to a live day. A day run from a capture (`--capture`, which
`publication.trial` permits) reports hypothetical material whose addresses are
local servers, so its sources cannot be on the configured hosts; on such a day
the runtime does not apply the forge-source check, and the prepared days file
as they do today. The desk exercise supplies no configuration; its budget is
prose, not a filing, so the check does not run there either. The builder
confirms the prepared quiet day still files.

`docs/gazette-newsroom-design.md` describes the budget's entries and world
items in step 3 and the desk exercise; both paragraphs change to say what the
budget now carries and refuses. `README.md` changes only if its account of the
roles or the budget would otherwise be wrong.

## The first permanent edition

The archive on gazette.weforge.build is made in the `gazette` guest on
`metal-1` and is two editions old. It restarts so that its first edition is a
paper made under the rule. Nothing moves; the newsroom and the delivered
releases are cleared where they live, and the key, the node, the harness logins
and the guest stay.

Order:

1. Merge the open statistics record patch (`be4c020`), so the permanent
   record keeps statistics from its first day. Its one owed fix is in
   `docs/operations.md`, whose restore advice lets one statistics file be
   restored from a retained copy while the others are kept; an older file
   leaves `collections.jsonl` claiming its rows as covered, so they are never
   rewritten. The fix: restore a file alone only when it has its exact
   original bytes, otherwise restore the whole `statistics/` directory from
   one copy. This work makes that fix on the patch and ships it, then rebases
   this branch onto the merge; both branches touch `day/observing.rs`,
   `docs/gazette-newsroom-design.md` and `docs/operations.md`. Then merge this
   design's patch. Both reach `main` through the project's patch process.
2. Prove the craft from this machine before touching the guest, from zero
   history each time: the desk exercise above, the prepared quiet day, and one
   live day against the seed, read as a stranger. No trial site exists and
   none will; the proof days deliver nowhere. The runtime seals the edition
   under `publications/candidates/edition-<date>/` before the press step, so
   the proof is read from that sealed edition and the day's working files in
   the trial newsroom, with a publication destination that is unreachable.
   The day ends with its delivery failed and its journalism complete. The live
   day's front page must lead with the forge. If it does not, the craft
   changes before the reset, and the proof runs again.
3. Pin the merged commit in weforge-infra's `os/guest/gazette/runtime.nix`
   and deploy `metal-1` with `weforge.gazette.scheduled` off, so no timer
   firing runs the old or the new binary on a half-cleared newsroom.
4. In the guest, as the launch gate did, stop and clear: the newsroom at
   `/var/lib/gazette/newsroom`, and the site's `releases/` and `current`
   under `/var/lib/gazette-site`, leaving the Radicle home, the harnesses'
   homes and logins and the delivery key untouched. The first delivery after
   the reset is an initial delivery to an empty target.
5. Start the supervised first day by hand with `systemctl start gazette-day`,
   read the journal to the day's outcome, and read the edition at the public
   name. Its date is the UTC date on which it runs.
6. Set `weforge.gazette.scheduled` back on, commit, test and deploy. The timer
   owns every day after. The next scheduled edition is the second
   observation.
7. Record the reset and its two observations in weforge-infra's launch
   evidence, as a new dated section of the same record, and update that
   repository's operations guide if the reset taught it anything.

Steps 1 and 2 are this repository's work. Steps 3 to 7 are weforge-infra's,
run from the controller against the guest, with the operator acts the launch
gate names (starting the first day, approving deploys). The builder in this
repository hands weforge-infra the merged commit and the proof's result; it
does not touch the guest.

The previous editions are let go. Nothing in the new archive refers to them.

## Left to the builder

- The exact wording of each craft change, in the register of the skill it
  joins, with no reference to past editions or to this decision.
- Whether the quiet-day desk exercise is a new directory or a second budget.
- The shape of the problem message and the doc comments.
- The trial's directory under the gazette-trials state and how the sealed
  edition is rendered for reading, following the existing trial practice.
- How the proof's three readings are recorded for the publisher to read.

## Acceptance

- `cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass.
- A budget filing with an entry whose sources are all outside the forge is
  refused with a message that names the rule; the same filing with a forge
  source is accepted; the world-item rule is unchanged.
- The desk exercise with a silent forge and a strong world report leads with
  an introduction of something on the forge.
- The prepared quiet day seals an edition whose lead is on its hypothetical
  forge.
- One zero-history live day against the seed seals an edition that, read as a
  stranger, leads with the forge, and no lead, talker or brief on its page is
  about something off the forge: each headline names the forge's thing.
- The first edition of the restarted archive leads with the forge, and the
  next scheduled edition is published by the timer.
