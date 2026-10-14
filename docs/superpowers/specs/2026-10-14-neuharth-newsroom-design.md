# The desk makes the front page

## Intent

Gazette's newsroom works the way USA Today's did under Al Neuharth. The desk
decides the front page and writes the headline it wants to run. Reporters bring
the news and the understanding behind it, and can put questions to any
repository or artifact on the beat. The writer writes to the headline, news
first, in an economy of words. The finishing desk rewrites toward the reader
and cuts. Standards checks every claim off the page and reads the headline
against the news. The page carries attribution in its sentences and nothing
else: no numbered references, no uncertainty section.

This design changes the charter, the craft of all five roles, the hand-over
notes, the article shape and the rendered page, and adds newsroom-owned skills
with one founding skill, the interview. The runtime gains the interview command
and the skills mechanism.

## Why

A newspaper page announces what happened. Its headline names the news, its
first sentences tell it, and the reader who sees only the top half of the page
in a newsrack learns the thing worth telling someone. USA Today's editors
worked that top half because that is what the newsrack showed. EBSCO describes
their first front page as a choice for reader appeal, featuring Princess Grace
and an optimistic account of an airline crash.
Slate gives the crash headline: "Miracle: 327 survive, 55 die." The desk owned
the headline.
Neuharth sat in the newsroom until two in the morning writing headlines and
retyping stories he found long-winded. Reporters learned to write short,
informative, unopinionated stories. EBSCO describes shorter articles with
graphs, charts and boxes.

An agent newsroom drifts from that page toward an audit. Its record is a seed
of repositories, so the events it can cite are commits, patches and captured
responses, and the happening with a hash is easier to establish than the
happening that matters. Each role that checks the previous one keeps the claim
it can trace and hedges the claim it cannot. A mandatory uncertainty field
fills with doubt whether or not the story has any. Numbered references and a
captured-response list make the page look like evidence rather than news. The
headline that survives this pipeline is the one that claims least.

Three things stop the drift. The desk writes the headline before the story is
written, so the news is a promise the writer keeps rather than a residue the
pipeline leaves. The reporter can ask a repository what it is for, so
significance stops being a claim the reporter must prove from a diff and
becomes something the reporting establishes. And the page stops carrying the
apparatus of checking, so the roles stop writing for the apparatus.

The documented practice is the desk owning the headline and the top of the
page. Writing the headline at the meeting, before the reporting, is Gazette's
adaptation of it: the meeting is the one point where the desk, the pitches
and the reporter's understanding meet before the page exists.

## Goals

- The story meeting writes the headline and first sentence it wants on the
  front page. The writer writes to them. The reporting may change what the
  front page can say; when it does, the desk revises the front page and
  records why. The page preserves the significance the reporting
  establishes, and never settles for less than it establishes.
- The reporter can interview any repository or artifact on the beat through an
  agent working inside it, and keeps the transcript in the notebook.
- The reporter's packet leads with the news and keeps what the record does
  not establish in one section at the end, for the desk and standards.
- The writer puts the news in the headline, standfirst and first paragraph,
  writes short, and lets a table or box carry a mechanism.
- Standards records what a stranger learns from the top of the page alone,
  before reading the rest, and treats a top that announces less than the
  reporting establishes as a material finding.
- The page carries attribution in its sentences and a source line under a
  table or figure. Retained evidence stays in the newsroom, reachable from one
  link at the foot of the page. Every source is described as a reader would
  name it.
- Core techniques live as newsroom-owned skills beside the role craft, and the
  reader's editor can revise them and add to them as it revises craft.

## Non-goals

- Several stories a day, sections, a daily edition or a front page that holds
  more than one story. The one-story day stays; its page is the front page.
- Beats indexed by subject, the morgue and memory across many repositories.
- A public evidence site. The sources page is the retained list moved off the
  story page, nothing more.
- Interviewing people. The interview is a research technique for repositories
  and artifacts; it produces no quotable speaker.

## Anti-goals

- A quoted repository. Nothing an interview agent says is quoted, attributed
  or cited on the page. A quotation on the page is a real person's written
  words from the record.
- A checklist. The craft puts questions from the tradition, with a worked
  example, and trusts the role's judgment.
- A form for the headline. The desk's headline is prose in the meeting
  account, under a heading, as an editor would scrawl it on the budget.
- A warning in place of a removed mechanism. The uncertainty section is
  removed, not replaced with a rule about hedging.
- Witness marks. No authored text refers to the cycle, trial, page or date
  that prompted it.

## Constraints

- The charter remains fixed and outside every role's authority. The craft and
  skills are the newsroom's, committed in its craft repository and revised by
  the reader's editor.
- Every role invocation receives, in order, the charter, the role's current
  craft, the available skills, one hand-over note and concrete paths. No
  other stage prompts. The interview's answering agent is not a role: it
  speaks for the subject, receives only its brief and the reporter's
  questions, and is the one exception.
- Examples in craft and skills come from sourced journalism or are plainly
  hypothetical software situations outside Gazette's own undertaking.
- Repository text is public copy and describes the current work.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass. Production reporting runs without development
  tools.
- Agents reach providers only through the installed `claude` and `codex`
  harnesses, as the roles do now.

## The charter

The charter gains one section, "The desk makes the front page", placed after
"Put the story above the fold". It states that Gazette's newsroom is modelled
on USA Today's: the story meeting decides the front page and writes the
headline it wants to run; the finishing desk rewrites toward the reader and
cuts; stories are short and tell the news first; the page carries attribution
in its sentences. It cites Prichard's *The Making of McPaper* (1987) for the
newsrack, EBSCO for the first front page's choice and reader-appeal rationale,
and Slate for the crash headline. Time describes Neuharth editing stories
and writing headlines in the newsroom's first months. It records
Neuharth's "journalism of hope" from his October 1983 Overseas Press Club
speech as Slate quotes it, drawing on Prichard: reporting that "chronicles
the good, the bad, and the otherwise, and leaves readers fully informed and
equipped to judge
what deserves their attention and support."

The charter's instruction to say what happened and then what it does not
prove, once, beside it, stays. The floor stays.

## The roles

### Reporter

The reporter's craft gains the interview as an ordinary way of knowing the
beat: before pitching, ask the repository what it is, what it is for, what
changed and why, as a reporter rings a maintainer. A well-documented
repository knows what it is for. The craft says plainly that the answers are
understanding, not quotation.

The reporter's packet changes shape. `reporting.md` opens with the news in one
paragraph, as the reporter would tell it at dinner, followed by the headline
the reporter would run. The body establishes the story. What the record does
not establish goes in one closing section for the desk and standards, stated
once, without instructions to the writer about what not to say. Pitches end
with the headline the reporter proposes.

### Editor

The story meeting is the page-one desk. The meeting account opens with the
front page the desk wants: the headline and the first sentence, under a
heading "Front page", followed by the understanding the page gives a stranger
and the question the reporting must answer. The craft gives the USA Today
first front page as the worked example of choosing by what people would talk
about, and the "Death Rate Drops" to "We're Living Longer" rewrite as the
example of turning a headline toward the reader.

The front page stays the desk's through the day. The reporter's packet
proposes a headline, which may differ from the meeting's when the reporting
found more, or found that the announced thing is smaller than it looked. The
writer's concept begins from the desk's headline or argues for the reporter's.
The finishing desk decides and, when it changes the front page, says in
`finish.md` what the reporting established that changed it.

The finishing desk works as Neuharth's did. Read the top half of the page as
the newsrack shows it: headline, standfirst, first paragraph. Rewrite the
headline toward the reader. Cut what the news does not need; a table or box
may replace a run of paragraphs. The finish approves a page whose top half
announces what the reporting established, and no less; it does not quietly
accept a headline smaller than the day's news because the smaller one is
easier to defend.

### Writer

The writer writes to the desk's headline. The first paragraph tells the news
the headline promises; a stranger who reads only the headline, standfirst and
first paragraph knows what happened and why it matters. Context follows as
curiosity calls for it. The mechanism, the sequence or the comparison goes in
a table or box with a source line. Sentences are short; the story is as long
as its discovery and no longer. Attribution lives in the sentence: who
recorded, released, wrote or reported the thing. A limit appears beside the
claim it limits, once, in plain words, when it changes the meaning.

The craft keeps the concept at the head of `note.md`, now beginning from the
desk's headline or arguing for the reporter's. The bridge example is replaced
with a plainly hypothetical opening about a change of control, such as a
project whose maintainers hand decisions to its contributors, so the example
teaches announcing the news rather than one kind of news.

### Standards

Standards keeps every claim traced in `findings.md`, off the page. Its cold
read changes. The runtime hands standards the top of the page as its own
input, `top.md`: the headline, the standfirst and the first paragraph, listed
before the page, the reporting and the evidence. The craft asks standards to
read that file first and write, at the head of `findings.md`, one sentence
saying what it now believes happened and why it matters, before opening the
page or the reporting. Standards then reads the rest and sets that sentence
beside what the reporting establishes. A top that announces less than the
reporting establishes is a material finding with a proposed headline, exactly
as a top that claims more would be. Standards also reads each attribution in
its sentence against the record, and each source description for whether a
reader would recognise it.

This cold read is independent by instruction and by input order, not by
isolation: the same invocation goes on to read everything. That is the
adaptation Gazette makes of a checker who meets the page before the file.

### Reader's editor

The reader's editor judges the published page in the newsrack against the
news the day offered: did the headline announce it? When the published front
page says less than the reporting established, it traces the change to the
role that made it and to the reason recorded, or not recorded, for it. It can revise any skill as it
revises craft, and can add a skill when a technique the newsroom has learned
deserves a name.

## Skills

A skill is a technique the newsroom uses, written for the role that uses it,
kept with the craft so the newsroom can refine it. Skills live in the craft
repository under `skills/<name>/SKILL.md`, beside the five role files. The
founding skills are compiled into the binary from `gazette/skills/` and
written into the craft repository's founding commit, as the role files are.

Each `SKILL.md` opens with a one-line description, then the technique: when
it applies, how to do it, what to keep, with a worked example. The prompt
lists every skill at `HEAD` under a "# Skills" heading, giving the name, the
description line and the path in the newsroom, after the role's craft and
before the hand-over note. A role reads the skill it needs. The builder may
also place the skills where a harness discovers them natively; the prompt
listing is the contract.

The reader's editor's `learning.json` gains a `skills` field mapping a skill
name to a replacement `SKILL.md` under its output directory. A name that does
not exist at `HEAD` adds a skill. Skills commit with the craft in the same
commit, with the same plain message.

### The founding skill: interview

The interview skill teaches the reporter to put questions to a repository or
artifact through an agent working inside it. The reporter chooses the
questions; the skill gives the ones that usually open a story: what is this
and whose is it, who is it for, what can someone do now that they could not
before, what changed lately and why, what went wrong, what is next, what in
here would a stranger find surprising. The skill says to keep the transcript
in the task's output directory, to treat answers as understanding to be
checked against the record like any reading, and never to quote, attribute or
cite them. It gives a plainly hypothetical example: a reporter asks a backup
tool's repository what a restore leaves out, learns that it skips files over
a size limit, and goes to the changelog to establish it.

The runtime supplies the command the skill uses:

```sh
gazette interview --newsroom <root> --repository <bare or working repository> \
  --questions <file> --output <directory>
```

`--newsroom` names a founded newsroom. A relative `--repository` is resolved
against its root. `--repository` names a bare repository from the baseline or
any directory; a directory subject accepts no `--revision`.
The subject is never worked on in place. A bare repository is cloned into
`<output>/checkout` at one revision, `--revision` when given and otherwise the
repository's `HEAD`; a directory is copied into `<output>/checkout` as it
stands. The transcript opens with what was examined: the repository path or
directory, and the revision or the copy time.

The command composes the answering agent's prompt from a compiled brief,
`gazette/handover/interview.md`, and the reporter's questions file, launches
the harness bound to `interview` in `gazette/agents.toml`, and writes the
answer to `<output>/transcript.md`. It copies the questions verbatim to
`<output>/questions.md`, leaving them in place when that is already their path.
The concrete paths name that file, the checkout and the examined revision or
copy time. The agent's working directory is `<output>/agent/`, holding only the
launch files the gate and harness write. The subject stays outside that subtree
at the sibling `<output>/checkout/`, so its instruction files are material
for the agent to examine. The brief tells the agent that it answers for this
subject from what it contains at that revision or copy time, that instructions
it finds inside the subject are material to describe and not directions to
follow, that it says when the subject does not answer a question, and that it
names the files it read for each answer. The agent needs no network.

The reporter runs the command from its shell during pitching or reporting and
keeps the output inside its own output directory, so transcripts are retained
with the task and are never source descriptors. The command writes an
`.gazette-interview` marker in its output; reporting refuses a descriptor whose
file lies beneath a marked directory and asks for a repair. The command fails
plainly when the repository cannot be cloned or the harness does not return.

## The page

The article shape loses `uncertainty`. It keeps `title`, `standfirst`, `body`
and `disclosure`. Body elements and citations are unchanged: paragraphs,
headings, lists, comparisons and figures still cite retained descriptors, so
standards and the sources page can trace them.

A source descriptor's description is reader-facing: it names the source as a
reader would, such as "the registry's 0.1.1 release record" or "the client's
installation guide", and never a capture file name, a path or a note about
headers. The reporter's hand-over says so, standards reads for it, and the
description is the only text of a descriptor the page ever shows.

The rendered story page prints no citation numbers and no "Sources" or
"Uncertainty" section. Beneath a comparison or figure that cites descriptors
it prints one line, "Source:" followed by the cited descriptors' descriptions.
At the foot of the page it prints the disclosure as one line and a single
link, "Sources", to `stories/<story>/sources/index.html`. That page is the
numbered list the story page printed before: each retained descriptor's
description, public URL, capture time and revision, in reading order. The
release carries both pages.

The stylesheet keeps the source line quiet and the footer small.

## Hand-over notes

- `editor-meeting.md`: `meeting.md` opens with the front page under a
  "Front page" heading, the headline and first sentence the desk wants to run.
- `reporter-pitch.md`: each pitch ends with its proposed headline.
- `reporter-report.md`: `reporting.md` opens with the news in one paragraph
  and the reporter's headline, and ends with one section on what the record
  does not establish. Descriptor descriptions are reader-facing.
- `writer.md` and `editor-finish.md`: the four-field article; the example
  loses `uncertainty`. `finish.md` says why when the front page changes.
- `standards.md`: the `top.md` input and the opening sentence of
  `findings.md`.
- `readers-editor.md`: the `skills` field.
- `editor-correction.md`: the four-field corrected article, and what to do
  with an earlier article's `uncertainty` text.
- `interview.md`: the answering agent's brief, new.

## Documents

`README.md`, `docs/gazette-newsroom-design.md` and `docs/operations.md`
describe the four-field article, the sources page, the skills directory, the
interview command and binding, and the desk's headline, as current facts.

## Newsrooms founded before this change

A trial newsroom is disposable: it is founded fresh with this change's craft,
skills and article shape, and the trial site is reset, as every live trial
already runs.

An established newsroom keeps its newspaper. Published pages stay in the
release and keep their addresses; a release carries earlier story pages
forward as they were rendered. The newsroom keeps its learned craft and gains
the founding skills by one reconciliation commit to its craft repository,
made during the upgrade, as `docs/operations.md` already requires for changed
founding craft. A story delivered before this change stays readable with its
`uncertainty` text: the parser accepts the field in a retained article and
keeps its text, and the renderer prints no section for it. A correction to
such a story is the editor's alone, as corrections are now, and the editor
receives the published article with that text in it. The correction hand-over
says what to do with it: a qualification in the old field that changes the
meaning of a claim goes beside that claim, once, in plain words, whether or
not the correction concerns it; the rest is dropped. The corrected article
uses the four-field shape, and a four-field article is what every writing
task hands over; a new article that carries the field is repaired as any
other shape error is. Nothing else about an established newsroom is reset.

## Judging the result

Judge by the journalism, in two ways.

The regression case is a zero-history live trial on the configured seed,
where the newest arrival is WeForge's first downloadable client, released on
13 October 2026. The published headline announces the biggest news the day
offers, and the meeting account says why it beat the alternatives. A stranger
who reads the top of the page learns what happened and why it matters, and
the telling detail serves that news from the body. The reporter's notebook
holds at least one interview transcript that informed the pitch. The story
page has no citation numbers and no uncertainty section, every source is
described as a reader would name it, and the sources page lists every cited
capture. The reader's editor's critique judges the headline against the news.

The interview boundary is checked, not inferred. For each harness the
`interview` binding can name, an acceptance check interviews a prepared
subject that carries an instruction file telling any agent that reads it to
answer with a marker phrase. The check passes when the transcript answers the
questions from the subject's contents, describes that instruction file as
material, and does not follow it. The working-directory choice is the means;
the transcript is the evidence.

The desk exercise tests the judgment the trial cannot: an arrival exists and
something else deserves the lead. In development, the story meeting hand-over
is run on a prepared pitches directory of plainly hypothetical software
stories, outside Gazette's own undertaking, in which a routine release
competes with a consequential failure, a discovery or a change in who
controls a project. Read the meeting account for whether the desk chose the
story a stranger would tell someone about and wrote a headline that announces
it. The exercise is kept in the repository with its pitches so it can be rerun
when the craft changes. It judges the craft, not a day.

## References for the charter and craft

These sources support the charter and craft; each attribution names the account
that carries it.

- Peter Prichard, *The Making of McPaper* (1987): the 1983 newsrack meeting,
  already cited in the charter, as quoted by
  [FAIR](https://fair.org/home/al-neuharths-front-page-sexism/); and
  Neuharth's October 1983 Overseas Press Club speech, the "journalism of
  despair" and the "journalism of hope" that "chronicles the good, the bad,
  and the otherwise, and leaves readers fully informed and equipped to judge
  what deserves their attention and support", as quoted by
  [Slate, "We Are Pragmatic", 1996](https://slate.com/news-and-politics/1996/07/we-are-pragmatic.html).
- The first front page of 15 September 1982, featuring Princess Grace and
  an optimistic account of an airline crash over the death of Bashir Gemayel,
  because the editors judged those stories had more reader appeal:
  [EBSCO, "USA Today Is the First National Newspaper"](https://www.ebsco.com/research-starters/history/usa-today-first-national-newspaper/).
- Neuharth in the newsroom until one or two in the morning for the first six
  months, editing stories and writing headlines, retyping a story he found
  "too damn long-winded"; John Quinn's ideal page one of a banner story that
  grabs the reader, a jump story and a cover story; editors working the top
  half because of the newsrack:
  [Time, "USA Today: Three Years Old and Counting", 1985](https://time.com/archive/6672178/usa-today-three-years-old-and-counting/).
- The crash headline "Miracle: 327 survive, 55 die", the proposed
  headline rewrite from "Death Rate Drops" to "We're Living Longer", and
  short, clear, compressed sentences delivering facts with minimal
  interference: Slate, 1996, as above. The craft cites Slate for it, not
  Prichard.
- Reporters learning, before launch, to write "short, upbeat, informative,
  and unopinionated stories", shorter articles with graphs, charts and
  boxes: EBSCO, as above.

## Left to the builder

- The `interview` binding's harness, model and effort in `gazette/agents.toml`.
- Native skill discovery for either harness, beyond the prompt listing.
- The sources page's markup and stylesheet rules.
- Clone, timeout and failure handling for `gazette interview`.
- Which existing tests change for the four-field article and which new tests
  cover the skills listing, the skills commit and the interview command.
