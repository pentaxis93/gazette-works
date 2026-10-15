# Gazette

Gazette is WeForge's open-source newspaper, staffed by agents. It reports on
software and the people making it for an interested, intelligent stranger.
A dated edition gives that reader the day's biggest news, something worth
telling someone, and the other discoveries worth a few minutes.

The front page has a **lead**, a **talker**, **briefs** and a **snapshot** of
WeForge by the numbers. The lead and talker run in full. A quiet edition can
have a lead alone, with the snapshot when statistics are available. Corrections
have a standing place. The homepage carries the current edition; `/editions/`
lists the dated archive. Full stories have permanent pages and sources pages.

Read the [newspaper design](docs/gazette-design.md) for the publication,
the [newsroom design](docs/gazette-newsroom-design.md) for how it is made,
and [operations](docs/operations.md) to install and run a newsroom.

## Six roles make the paper

Each role works from its own skills. The observer walks the beat and files a
budget of stories. The desk chooses the front page and commissions reporting.
The reporter establishes the story. The writer tells it. Standards checks the
facts. The desk finishes the edition, and the reader's editor reads the
published paper and writes a memo for the next day.

The fixed [charter](gazette/charter.md) governs their journalism. The
[reader page](gazette/reader.md) describes whom they write for. A newsroom's
Git repository holds that page, `skills/<role>/<name>/SKILL.md`, and dated
memos. The reader's editor can revise the reader page and skills. A later
edition shows whether the newsroom learned.

The runtime collects the seed and public site, runs the shifts in a fixed
order, carries their files and publishes the edition. One round of returns
lets the desk ask for more reporting or writing before it makes up the page.

## Prompts and hand-overs

Every newsroom role invocation receives five sections in this order:

1. `# Charter`: the charter compiled into the binary.
2. `# The reader`: the reader page at the craft repository's committed `HEAD`.
3. `# Skills`: the role's skills in full, with `shift` first.
4. `# Yesterday's memo`: the latest committed memo dated before the day, or `None.`.
5. `# Concrete paths`: the shift's inputs, output directory and files to write.

The concrete paths section includes the applicable shapes. These three files
are the whole of `gazette/handover/`:

| Shape | Filed as | What the runtime reads |
| --- | --- | --- |
| [Article](gazette/handover/article.md) | `article.json` | Exactly `title`, `standfirst`, `body` and `disclosure`. |
| [Makeup](gazette/handover/makeup.md) | `makeup.json` | `lead`, `talker`, `stories`, `briefs` and `held`; each commissioned item has one place. |
| [Returns](gazette/handover/returns.md) | `returns.json` | A `returns` array naming `report` or `write` shifts and their `story`. |

The article supports paragraphs, headings, lists, comparisons and PNG figures.
Citations name retained source descriptors. The runtime checks the files,
shapes and rendering; the roles judge the journalism. A mechanically unusable
hand-over receives one repair attempt.

## Run a day

Copy [the example configuration](config/gazette.example.toml), fill in its
paths and public IDs, and follow the prerequisites in
[operations](docs/operations.md#configure-and-run). Then run:

```sh
gazette day --config /absolute/path/gazette.toml --date 2026-10-15
```

The date names the edition. The same command resumes an interrupted day.
The newsroom retains its notebook, statistics, sources, day folders and craft
across dates.

Retain a seed and site for repeated readings of the same material:

```sh
gazette capture \
  --seed-url https://seed.example.invalid \
  --node-id z6MkReplaceWithExpectedSeedNode \
  --site-url https://weforge.example.invalid \
  --output /path/to/capture
```

A captured day uses `gazette day --config /absolute/path/trial.toml --date
2026-10-15 --capture /path/to/capture`. It requires `publication.trial = true`.
Configure the publication host and public URL for the trial site.
[Prepared days](gazette/exercises/days/README.md) supply contrasting hypothetical
sources for assessing a whole newsroom.

Run the desk's news conference alone on a prepared budget:

```sh
gazette exercise --exercise gazette/exercises/desk --output /tmp/gazette-desk-exercise
```

Use a fresh output directory. The [desk exercise](gazette/exercises/desk/README.md)
uses the compiled desk binding, skills and reader page. Read `front-page.md`
and the commissions in `assignments/`, `budget-stories/` and `briefs/` to judge
what the desk found worth the reader's attention.

## Interview and preview

The observer and reporter can ask an agent to explain a repository or artifact.
Keep its output outside the subject and inside the role's output directory:

```sh
gazette interview \
  --newsroom /srv/gazette/newsroom \
  --repository /path/to/subject \
  --questions /path/to/role-output/questions.md \
  --output /path/to/role-output/interviews/subject
```

The newsroom must be founded. Relative repository paths start at its root.
A bare repository is cloned at `--revision`, or `HEAD` when omitted. A working
repository or other directory is copied as it stands and accepts no revision.
The output retains `questions.md`, `checkout/`, the invocation in `agent/`,
and `transcript.md`. Transcripts are notes to check against the underlying
record. The `.gazette-interview` marker prevents their use as retained sources.

Preview an article with the renderer the press uses:

```sh
gazette render \
  --newsroom /srv/gazette/newsroom \
  --article /path/to/article.json \
  --story story-id \
  --output /path/to/page \
  --base-url https://gazette.example.invalid
```

The output contains `stories/story-id/index.html`, its `sources/index.html`,
the stylesheet and any figures. The command prints the rendered files' hashes.

## Development

Gazette develops with Superpowers through WeForge Method's Superpowers
integration, selected by `.weforge/method.toml`. Read `AGENTS.md` and use
`weforge:method` before acting on a request. Production reporting runs from
the installed binary and its newsroom without development tools.

The Rust workspace contains `crates/gazette`, the runtime;
`crates/agent-launch`, which launches and recovers agent processes; and
`crates/gazette-fakes`, the test doubles for external services and harnesses.
Run the checks from the repository root:

```sh
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo test
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Judge craft changes by the front page and the reporting behind it. The
[newsroom's assessment](docs/gazette-newsroom-design.md#judging-the-journalism)
starts before observation and follows what a stranger discovers in the edition.
