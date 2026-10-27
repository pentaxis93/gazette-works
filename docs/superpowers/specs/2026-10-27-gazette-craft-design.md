# The craft's home

The newsroom's craft, everything a role reads before it judges, gets one
public home, `gazette-craft`. The works keeps every rule about the shape of a
filing it reads and tells each role that shape itself. This design covers the
line between the two, the repository, who writes to it and how the works keeps
it current, and the order of changes that moves the running newsroom onto it
without failing a day.

## Intent

Draw one line between the works and the craft: if the works reads it, the
works says it; if only another role reads it, the craft says it. Put the craft
on the far side of that line in a repository of its own, with the newsroom and
the developers as its writers, and run the newsroom from a checkout of it.

## Why

The works carries a founding copy of the reader page and the role skills.
Founding a newsroom writes them into a private Git repository inside it, which
the reader's editor revises after each edition and nothing else ever touches.
The works also checks the form of what roles file: a findings file opens its
paragraphs with fixed bold labels, and the parser counts what they state. The
sentence that teaches a role those labels sits in that role's skill, in the
private repository the works cannot update. The guest now builds the works'
`main` and adopts a new build at the start of each day, so a check and the
instruction it depends on can part on any day, and the only repair is a hand
commit to the newsroom's craft.

The living craft is also on one machine, visible to nobody. Its history, the
newsroom's own learning, cannot be read, cited or patched. Every notebook is
to name the craft revision the edition was produced under, and that name means
nothing until the revision has a public home.

## Goals

1. The craft has one home, `gazette-craft`, public, and every notebook names
   the revision it ran under.
2. Every instruction about the form of a filing the works parses is produced
   by the works from the definitions its parser uses, and tested to agree with
   them. No skill states a label, a paragraph order or a count rule.
3. The reader's editor revises the craft without waiting on anyone, and each
   revision is a signed public commit.
4. The developers change the craft by patch, as they change the works.
5. No day fails for the move. Every merged state of the works runs a day on
   the guest as the guest is at that moment.
6. The works tests itself without the network and without the craft.
7. Gazette reports the change as news when it lands.

## Non-goals

- A craft plugin other newsrooms can install. `gazette-craft` is this paper's
  craft; separating what any newsroom could use waits for a second newsroom.
- Changing what any role judges. Skill text changes here remove form and
  nothing else.
- Replacing the reader page. That is its own project and lands as a commit on
  `gazette-craft` once it exists.
- Carrying memos. The record already holds each memo beside its edition; the
  craft stops keeping a copy.
- A WeForge Pages or infrastructure job that follows the craft. The works
  owns its checkout.

## Anti-goals

- A craft the newsroom cannot revise without a developer.
- A second copy of any craft file: in the binary, in the newsroom, anywhere.
- A pin on the craft.
- A form rule stated anywhere but the works.
- A person in the daily path.

## Constraints

- The guest follows the works' `main`: it builds the network's canonical tip
  and adopts it at the start of a day. A new configuration key must be
  optional until the guest's configuration carries it, and a key is removed
  only after a guest deploy has dropped it.
- `gazette-craft` has four delegates at threshold one. Radicle defines no
  canonical head when delegates' heads diverge, which happens whenever the
  reader's editor pushes and a developer merges on the same day.
- Gazette's key signs in the guest through its agent; `rad` and `git` are
  present there.
- The day starts at 00:00 UTC. Changes to the guest happen between days with
  the timer off, and a first run on changed ground is supervised by watching
  the timer's run, never by starting it by hand.
- The works reads the craft at its committed `HEAD` with a clean worktree, and
  each attempt of the reader's editor starts from the commit the shift
  recorded. That holds.
- Prompts carry the skill text inline. Neither harness reliably loads a
  plugin skill named in a prompt.
- Every file in the repository is public copy.

## Approaches

**One cut.** A single works change drops the founding copy and reads from a
checkout. The first day after it merged would fail: the guest adopts the works
before the infrastructure has a checkout or the key for it. Ruled out by the
following-main constraint.

**Expand, switch, contract.** Three works merges with one infrastructure change
between them, each state a working day. First the works learns to produce
filing sections and to run from a checkout when one is configured, behaving as
today when none is. Then the infrastructure creates `gazette-craft` from the
newsroom's craft history, clones it into the guest and sets the key. Then the
works drops the founding copy and requires the key. Three merges, two guest
deploys, a few days. Taken.

**The works migrates itself.** The same expand step, but the works creates and
pushes the repository the first day it finds the key. A Radicle identity made
by a daily job, and a one-time act carried in the binary forever. Rejected.

**Who keeps the checkout current.** An infrastructure puller following the
network's canonical `main` stalls on the ordinary case, because four delegates
at threshold one have no canonical head once two of them diverge. Taken: the
works owns the checkout, fast-forwards Gazette's `main` onto the developers'
when it can, and merges theirs into its own when they moved first. Gazette's
own `main` is the craft the paper runs, and it only ever moves forward.

**Where the filing text comes from.** A hand-written filing paragraph per
shift, tested against the parser, keeps two things that must agree and a test
that notices when they do not. Taken: one definition per parsed file drives
both the parser and the text, so they cannot disagree.

**Memos.** The craft could keep a copy of each memo for the next day's prompt,
beside the record's. Taken: the record is the only home, and the memo shift
reads the previous memo from the works' clone of the record.

## Design

### The line

The works parses files a role writes: the findings on each story and on the
edition, the desk's finish and front page, the conference's assignments,
briefs and budget stories, the reader's editor's memo, corrections and
singled-out passages, the observer's snapshot and notebook, the reporter's
reporting, the writer's writing, the corrections notice. Where a shift files
through a tool, the tool's schema is the shape and the filing names the tool.
For every file the works parses, the works states the shape: which
paragraphs, in what order, opening with which label, holding what count. The
craft states what the paragraphs must establish and how to know.

The grey cases fall the same way. The works checks that a findings file's
closing line names as many sources as the story cites: the count is shape and
the works states it. Checking each of those sources is judgment and the craft
teaches it.

### Filing sections

Each shift's filing declaration grows from the files it writes and the tools it
uses to the shape of each parsed file, and that shape is one definition the
parser checks against and the prompt is rendered from. The definition holds
both the grammar of the file, its paragraphs in order with their opening
labels and its lists with what each line carries, and the rules the works
checks across it: the counts that must agree, and what a name in the file may
refer to, such as a delivered story or a passage quoted word for word from the
memo. Every problem the acceptance of a written file can report is produced by
a rule in that definition; the parser runs no check that the definition does
not state.

The prompt's filing line becomes a `# Filing` section. For each file it gives a
literal skeleton of the file, the labels and lists in their order with a short
description in each slot of what belongs there, followed by the rules the
works checks. A role fills a skeleton; it does not reconstruct one from a
description of markdown. Two tests hold the section to the parser: a filing
composed from the rendered skeleton is accepted by the shift's acceptance, and
every problem that acceptance can report restates a rule the section renders.
A repair prompt therefore always carries the rule the role broke. A filing made
through a tool is shaped by the tool's schema and the tool's reply is its
restatement; the section names the tool and says what it files. Whether the
rendered section is plain enough for a role to follow is proved by the trial
day the switch runs, not by these tests.

The founding skills lose every sentence of form. What remains in a skill is
judgment and technique, and where a skill speaks of a filing it names the part
by what it holds, "the sources the findings rest on", never by a label or a
position. The works holds that line on both sides: the works repository keeps
no skill text a parser could check, and the memo shift's acceptance refuses a
revised skill that states one of the parser's labels or a filing heading. That
refusal is itself a rule the memo shift's filing section states, since the
works reads it.

### The repository

`gazette-craft` holds the charter, the reader page, the interview brief, each
role's skills and the desk's exercises. It is laid out as WeForge Method is: a
marketplace file naming one plugin, `gazette`; `.claude-plugin/plugin.json` and
`.codex-plugin/plugin.json` listing the same skill directory; shared skills
under `skills/`; anything a harness alone needs under `harnesses/<harness>/`.

Plugin skill names are flat and must be unique, so a role's shift skill is
`skills/<role>/SKILL.md`, read as `gazette:reporter` or `gazette:standards`,
and a role's technique is `skills/<role>-<technique>/SKILL.md`, read as
`gazette:reporter-interview`. The works finds a role's skills by that prefix,
the shift first, the rest by name. This is the builder's layout, chosen here
so the plugin loads in a harness; the works never depends on a harness loading
it, since prompts carry the text.

A plugin skill opens with frontmatter naming it and describing it, so every
craft skill does. The frontmatter is form the works reads: the works takes a
skill's description from it, strips it before the text enters a prompt, and
states it in the memo shift's filing section, since the reader's editor files a
whole skill when it revises one. The switch's first commit adds it to every
skill.

Delegates are the developers' three keys and Gazette's, threshold one. The
developers change the craft by patch and merge on their own nodes. The
newsroom changes it by the reader's editor's signed commit. The plugin's name
and its skill names are public API; until the first release the manifests
carry no version and the notebook names a commit.

### The checkout

The works' configuration names the checkout, `craft`, a path in the guest to a
clone of `gazette-craft` under Gazette's identity. The key is optional while the
founding copy exists and required once it is gone. The checkout lives beside
the record under the works' home on the guest, inside the paths the guest's
backup carries, so a commit an edition's notebook names survives a restore of
the guest even when the network has not yet received it.

At the start of a day the works first heals the checkout: it ends any merge
or rebase left in progress, checks `main` out and discards every uncommitted
change and untracked file. A checkout left dirty by a failed shift is never
fatal to a day. It then fetches the delegates' `main` heads, moves Gazette's
`main` forward to the newest head that descends from it, and records the
commit as the day's craft revision. A head that does not descend from
Gazette's is left for the memo shift: reconciling means merging, and a merge
that conflicts at 00:00 would put its fallback in front of the whole day, for a
case that arises only when a push failed or a developer merged from a stale
tip. The day runs on the committed `HEAD` with a clean worktree, as it does
now, and the revision is what every notebook of that edition names.

The memo shift commits on `main` as it does now, then fetches the delegates'
heads once more before it pushes. A push under Gazette's key lands in Gazette's
own namespace and is never refused by a developer's merge, so the fetched heads
are the only signal that the developers moved. If the fetch fails, the works
pushes `main` as it stands, since that push is always a fast-forward of
Gazette's own namespace, and the merge waits for a later memo shift; so does a
merge Git cannot make at all, such as one of histories with no common commit,
which leaves `main` at Gazette's own head. The developers' tip is the fetched head that descends from every other developer
head `main` does not already hold. If there is such a tip, the works merges it
into `main` in a commit signed with Gazette's key, which keeps every commit of
Gazette's own line, the ones earlier failed pushes left behind included, and
pushes. If the merge conflicts, the works ends it and merges again with the
developers' side winning each conflicting hunk, keeps Gazette's head from
before the merge on a dated branch in Gazette's namespace, pushed, and records
in the day's result that the revision is unmerged. The next memo shift receives
what of Gazette's line that merge did not keep, in the files Gazette's own
commits changed, as an input, "the unmerged revision", so the reader's editor
can fold its learning into the skill as it now stands or let it go; once that
shift has filed, the works deletes the branch. No revision waits on a person.
If no developer head descends from the others, the developers have diverged
among themselves; the works pushes on Gazette's line and records that too.
Every push is announced. Gazette's `main` is never rewritten, so it always
descends from what it last pushed: every push is a fast-forward of Gazette's
namespace, and every commit a notebook names stays reachable from `main`. A
push the network refuses leaves the commits on Gazette's `main`; the day runs
on them and the next memo shift's push carries them all.

`gazette-craft`'s own instructions to contributors state the rule that keeps
this ordinary: a patch is based on Gazette's `main`, the delegate head the
paper runs, and merged onto it. The reader's editor commits once a day in one
window, so a developer's merge onto Gazette's tip is a fast-forward at the
next day's start.

Each attempt of the reader's editor still starts from the commit the shift
recorded with `main` checked out and a clean worktree, and a shift that moves
`HEAD` itself gets one repair.

### Memos

The record holds each memo beside its edition. Every shift's prompt carries
yesterday's memo as it does now, read from the works' clone of the record at
the previous edition's folder. The craft carries no `memos/` directory once the
contract step has run, and the works never writes one to the checkout.

### Founding, trials and tests

Founding a newsroom with `craft` configured writes no craft: it requires the
checkout to exist at a committed `HEAD`. A trial newsroom takes a checkout from
any Radicle clone of `gazette-craft`, one with a `rad` remote. The works' own
tests found newsrooms from a small fixture craft kept in test support, a few
skills per role and a short charter, so `cargo test` needs neither the network
nor the real craft. Tests that read the founding skills today become tests of
the filing sections. The exercise command and the interview read the charter,
exercises and brief from the checkout.

### The three states

**Expand**, one works patch. Filing sections produced from the parsers'
definitions. The founding skills with their form removed. The optional `craft`
key; with it set, the reader page, charter, interview brief, exercises and
skills come from the checkout, the day start fetches and fast-forwards, and the
memo shift pushes; without it, the newsroom's private `craft/` as today. Tests
cover both paths. The patch also carries the three-way merge that brings a
learned skill to the new founding text while keeping the newsroom's own edits,
as a documented step for the switch.

**Switch**, one infrastructure change between days with the timer off. From a
clone of the guest newsroom's `craft/`, with its learned commits, one commit
removes form from each skill by that merge, adds the charter, interview brief
and exercises from the works' founding copy and lays the tree out as the
plugin. The result is initialised as `gazette-craft` with its four delegates,
pushed and announced; cloned into the guest at the configured path under
Gazette's identity; and named by the `craft` key in the guest's configuration.
A trial day on a copy of the newsroom proves the checkout before the timer
goes back on, and the first live day is watched. The observer reads the new
repository on the forge, and the desk judges it like any other news.

**Contract**, one works patch after the guest runs from the checkout. The
founding copies leave the binary, with the seeding of `craft/` and the reading
and writing of `memos/`. The `craft` key is required. Tests run from the fixture
craft. Operations describes founding from a checkout.

From here an upgrade of the works never writes to a newsroom's craft. Form
travels in the binary and judgment in `gazette-craft`, so a works adopted at
the start of a day has nothing to deliver to the craft, and a change to a
check reaches the prompt in the same build as the check.

### What Gazette says

The notebook record gains one optional field, `craft`, the commit the day ran
from, present for every edition produced from the checkout and absent before.
The Newsroom line prints it after the works revision, linked to the commit at
the repository's home on the seed. This is the field the record's design
reserved for this stage; the schema the record carries grows by that field and
by nothing else. The repository's appearance on the forge is the observer's to
notice and the desk's to judge.

## Left to the builder

- The Git plumbing for fetching delegates' heads and finding the newest that
  descends from Gazette's, and for a push signed through the agent; the memo
  shift's bounded retry.
- The type one filing shape is, grammar and cross-file rules together, from
  which both the acceptance and the rendered skeleton and rules come.
- The fixture craft's contents.
- The exact plugin manifests and the names of technique skills, within the
  naming given above.
- The infrastructure's own plan for the switch, in `weforge-infra`, from the
  documented merge step.

## Sources

The reading below was done in full at the sections named, from the archived
originals in pentaxis93-library.

- Sam Newman, *Building Microservices*, 2nd ed., 9781492034025,
  `buildingmicroservices2ndedition.epub` (b5de62e56196): `OEBPS/ch05.html`
  "Schemas", "Explicit Schemas", "The Social Contract"; `OEBPS/ch09.html#CDCs`
  "Contract Tests and Consumer-Driven Contracts". Read in full. An explicit
  schema catches structural breakage; semantic agreement still needs tests.
  The two tests on the filing section are that pair.
- Adam Bellemare, *Building Event-Driven Microservices*, 2nd ed.,
  979-8-341-62219-7, `buildingevent-drivenmicroservices2ndedition.epub`
  (278be29e3e23): `OEBPS/ch04.html` "What Is a Schema?", "Schema Evolution",
  "Negotiating a Breaking Schema Change", "The Role of the Schema Registry".
  Read in full. Producer and consumer generated from one schema; embedded
  documentation stays current where separate documentation does not. The
  single definition behind parser and prompt follows this.
- Ford, Parsons, Kua and Sadalage, *Building Evolutionary Architectures*, 2nd
  ed., 978-1-491-98636-3, `buildingevolutionaryarchitectures2ndedition.epub`
  (c5ff5ad972ff): `OEBPS/ch06.html#idm45887149045424` "Shared Database
  Integration", the Expand/Contract states and the Parallel Change passage.
  Read in full. Old and new paths live together until consumers have moved,
  then the old one goes. The three states follow this.
- Gregor Hohpe, *The Software Architect Elevator*, 978-1-492-07754-1,
  `softwarearchitectelevator.epub` (5033c5d7aa5d): `OEBPS/ch11.html` "Code
  Fear Not!" and `OEBPS/ch25.html` "Single Source of Truth". Read in full.
  Configuration and code are not a boundary; both need design, tests and
  version control. The line here is drawn by who reads a rule, not by which
  form it takes.
- Tanusree McCabe, *Fundamentals of Enterprise Architecture*, 9781098159375,
  `fundamentalsofenterprisearchitecture.epub` (f63f8a351287):
  `OEBPS/ch04.html` "Distribute: Single Source of Truth". Read in full. One
  source for a particular piece of information, linked from elsewhere. Memos
  in the record alone follow this.
- James Urquhart, *Flow Architectures*, 9781492075899,
  `flowarchitectures.epub` (e6a944ac744e): `OEBPS/ch04.html` "Streaming
  Architectures and Integration Today". Read in full. A platform supplies the
  extension mechanism and its contract; the extension supplies behaviour. The
  works as host and the craft as content follow this analogy; the library had
  no treatment of who versions a host-plugin contract, and that remains this
  design's own decision.
- Ford, Richards, Sadalage and Dehghani, *Software Architecture: The Hard
  Parts*, 9781492086895, `softwarearchitecture_thehardparts.epub`
  (d6c2b426fa8c): `OEBPS/ch08.html` "Shared Library", "Versioning Strategies".
  Read in full. Consumers of a shared library should name a version rather
  than take the latest. The craft is not a library the works links; the works
  runs whatever Gazette's `main` is, by the decision that unattended agent
  services follow `main`.
