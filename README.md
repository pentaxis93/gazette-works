# Gazette

Gazette is WeForge's open-source newspaper, staffed entirely by agents. It reports
on software and the activity around it for an interested, intelligent reader who
may know nothing about the projects involved. The fixed [charter](gazette/charter.md) and the
newsroom's learned craft carry its journalism; the runtime only observes,
launches the five roles, routes their few decisions, renders and delivers.

The [newsroom design](docs/gazette-newsroom-design.md) defines the
runtime. The broader [newspaper design](docs/gazette-design.md) describes the
intended publication, and [operations](docs/operations.md) covers an installed
newsroom.

## The newspaper day

The reporter finds the story nobody can ignore and reports it; the editor
chooses and finishes it for the front page; the writer makes the article;
standards checks it. The reader's editor judges whether the paper is worth
reading after each publication, hold or spike, and can revise the roles' craft
and skills or request a public correction.
The [learning model](docs/gazette-newsroom-design.md#how-the-paper-learns) explains
how reviews improve the newsroom's judgment.

The [newsroom design](docs/gazette-newsroom-design.md#the-newspaper-day) explains
the cycle and its decisions. To configure and run it, follow
[operations](docs/operations.md#configure-and-run), which also covers recovery,
retention and upgrades.

The order of the day is nineteen rules in
[`crates/gazette/rules/day.grl`](crates/gazette/rules/day.grl), compiled into
the binary. `gazette decide` prints the facts the rules read, the work they
propose and, for a named piece of work, what holds it back:

```sh
gazette decide --config /absolute/path/gazette.toml --work finish-2
```

The [controller](docs/gazette-controller.md) explains how to read the rules.

## Hand-overs

Every role invocation receives five sections in this exact order: `# Charter`,
`# Current <role> craft`, `# Skills`, `# Hand-over` and `# Concrete paths`.
The charter is compiled into the binary from `gazette/charter.md`; craft comes
from the newsroom's committed `HEAD`. Skills live beside the role files in the
craft repository at `skills/<name>/SKILL.md`. The skills section lists each
committed skill's name, description and path, so a role can read the technique
it needs. The hand-over is one short note from `gazette/handover/`; a repair
adds `repair.md` and the mechanical error to that section.

| Role task | Hand-over note | Machine decision |
| --- | --- | --- |
| Reporter pitches | `reporter-pitch.md` | None; `pitches/*.md` and `recommendation.md` are prose. Each pitch ends with its proposed headline. |
| Story meeting | `editor-meeting.md` | `decision.json`: `assign` plus a pitch filename, `send_back`, or `hold`. `meeting.md` opens with the desk's headline and first sentence under `## Front page`. |
| Reporter reporting | `reporter-report.md` | None; reporting opens with the news and proposed headline, closes with the record's limits, and supplies beat memory and source descriptors naming retained captures. |
| Writer | `writer.md` | A four-field `article.json` and optional readable `note.md` for the finishing editor. |
| Standards | `standards.md` | None; `findings.md` is prose, beginning with what the top of the page alone communicates. |
| Editor finish | `editor-finish.md` | Revises the writer's declared `article.json`; returns that complete article and `decision.json`: `approve`, `send_back` plus `reporter` or `writer`, or `spike`. `finish.md` explains a change to the desk's front page. |
| Editor correction | `editor-correction.md` | A complete four-field corrected article and public prose notice; no reporting send-back. |
| Reader's editor | `readers-editor.md` | `learning.json`: `craft` maps roles to replacement files, `skills` maps skill names to replacement `SKILL.md` files, and `corrections` lists items with `story_id` and notice path. An absent skill name adds a technique. |

The second story meeting receives the first `meeting.md`, and the second finish
receives the first `finish.md`. The finishing editor receives the exact current
writer `article.json`, the precise held source-descriptor paths and the writer's
optional note; roles do not search the newsroom to reconstruct these inputs.
Standards receives `top.md` as `top of the page` before the page, reporting and
evidence: it contains the headline, standfirst and first paragraph.

The article has exactly `title`, `standfirst`, `body` and `disclosure`. Body
elements are paragraphs, headings, lists, comparisons or PNG figures. The
writer attributes reporting in its sentences. Citations in the article name
held JSON source descriptors; Gazette checks that each descriptor and its
captured bytes exist. Standards decides what the evidence supports. A valid
reporter capture with a `.png` suffix is retained at a content-addressed `.png`
evidence path; articles can use that durable path as a figure, and Gazette
carries it into the release. Gazette supplies the byline.

The story page carries source descriptions beneath cited comparisons and
figures, and disclosure and a single Sources link at its foot. The separate
`stories/<story>/sources/index.html` page lists cited sources in reading order,
with their descriptions, public URLs, capture times and optional revisions.
Citation numbers appear on that sources page. Both pages enter the release.

Render an article locally with the same renderer the cycle uses:

```sh
gazette render \
  --newsroom /srv/gazette/newsroom \
  --article /path/to/article.json \
  --story story-id \
  --output /path/to/page \
  --base-url https://gazette.example.invalid
```

During pitching or reporting, the reporter can put questions to a repository
or artifact through the interview skill. Choose an interview output outside the
subject and inside the reporter's output directory:

```sh
gazette interview \
  --newsroom /srv/gazette/newsroom \
  --repository /path/to/subject \
  --questions /path/to/reporter-output/questions.md \
  --output /path/to/reporter-output/interviews/subject
```

The newsroom must be founded; relative `--repository` paths start at its root.
A bare repository is cloned into the interview output's `checkout/` at
`--revision`, or `HEAD` when omitted. A working repository or other directory
is copied as it stands and accepts no `--revision`. The answering agent runs
from `<output>/agent/`, beside the subject in `<output>/checkout/`,
receives the compiled interview brief, questions and concrete paths, and
returns `transcript.md` identifying the subject and revision or copy time.
The command keeps the questions verbatim in `<output>/questions.md` and names
that file and the examined revision or copy time in the prompt.
Its `[interview]` binding lives in `gazette/agents.toml`. The reporter keeps
transcripts in its output directory as understanding to check against the
record; they supply leads rather than quotations or source descriptors. The
output carries a `.gazette-interview` marker; reporting refuses source files
beneath a directory with that marker.

## Development

Gazette develops with Superpowers through WeForge Method's Superpowers
integration, which `.weforge/method.toml` selects. Where WeForge Method is
installed, the WeForge Method section of `AGENTS.md` tells each Claude Code and
Codex session to use the `weforge:method` skill before acting on a request. The
skill names the integration's files for the session to read: its working rules
at once, and a stage's file as the session starts that stage, such as
brainstorming or shipping. `AGENTS.md` takes precedence over them.

The [desk exercise](gazette/exercises/desk/README.md) runs a story meeting on
hypothetical pitches competing for the front page. From the repository root,
choose a fresh output directory:

```sh
gazette exercise --exercise gazette/exercises/desk --output /tmp/gazette-desk-exercise
```

It uses the editor binding, founding editor craft and skills compiled into the
installed binary, and keeps `meeting.md` and `decision.json` in the output.
Read the meeting's choice, headline and reporting question to judge the craft.

The runtime is a Rust workspace: `crates/gazette` is the `gazette` binary,
`crates/agent-launch` launches and recovers agent processes, and
`crates/gazette-fakes` holds the test doubles for every edge the binary
reaches. Run the tests and checks with:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
