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
or request a public correction.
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

Every invocation receives, in this exact order, the charter compiled into the
`gazette` binary from `gazette/charter.md`, the role's current committed craft
from the newsroom, one short note under `gazette/handover/`, and concrete
input/output paths. A repaired hand-over also receives `repair.md` and the
mechanical error. There are no other stage prompts.

| Role task | Hand-over note | Machine decision |
| --- | --- | --- |
| Reporter pitches | `reporter-pitch.md` | None; `pitches/*.md` and `recommendation.md` are prose. |
| Story meeting | `editor-meeting.md` | `decision.json`: `assign` plus a pitch filename, `send_back`, or `hold`. |
| Reporter reporting | `reporter-report.md` | None; reporting and beat memory are prose; source descriptors name retained captures. |
| Writer | `writer.md` | `article.json`, using the one public article shape, and optional readable `note.md` for the finishing editor. |
| Standards | `standards.md` | None; `findings.md` is prose. |
| Editor finish | `editor-finish.md` | Revises the writer's declared `article.json`; returns that complete article and `decision.json`: `approve`, `send_back` plus `reporter` or `writer`, or `spike`. |
| Editor correction | `editor-correction.md` | A complete corrected article and public prose notice; no reporting send-back. |
| Reader's editor | `readers-editor.md` | `learning.json`: role-to-replacement paths and correction items containing `story_id` and notice path. |

The second story meeting receives the first `meeting.md`, and the second finish
receives the first `finish.md`. The finishing editor receives the exact current
writer `article.json`, the precise held source-descriptor paths and the writer's
optional note; roles do not search the newsroom to reconstruct these inputs.

The article has exactly `title`, `standfirst`, `body`, `uncertainty`, and
`disclosure`. Body elements are paragraphs, headings, lists, comparisons or PNG
figures. Citations name held JSON source descriptors; Gazette checks that each
descriptor and its captured bytes exist. Standards decides what the evidence
supports. A valid reporter capture with a `.png` suffix is retained at a
content-addressed `.png` evidence path; articles can use that durable path as a
figure, and Gazette carries it into the release. Gazette supplies the byline.

Render an article locally with the same renderer the cycle uses:

```sh
gazette render \
  --newsroom /srv/gazette/newsroom \
  --article /path/to/article.json \
  --story story-id \
  --output /path/to/page \
  --base-url https://gazette.example.invalid
```

## Development

Gazette develops with Superpowers through WeForge Method's Superpowers
integration, which `.weforge/method.toml` selects. Where WeForge Method is
installed, the WeForge Method section of `AGENTS.md` tells each Claude Code and
Codex session to use the `weforge:method` skill before acting on a request. The
skill names the integration's files for the session to read: its working rules
at once, and a stage's file as the session starts that stage, such as
brainstorming or shipping. `AGENTS.md` takes precedence over them.

The runtime is a Rust workspace: `crates/gazette` is the `gazette` binary,
`crates/agent-launch` launches and recovers agent processes, and
`crates/gazette-fakes` holds the test doubles for every edge the binary
reaches. Run the tests and checks with:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
