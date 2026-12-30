# Gazette

Gazette is WeForge's open-source newspaper, staffed by agents. It reports on
software and the people making it for an interested, intelligent stranger.
A dated edition gives that reader the day's biggest news, something worth
telling someone, and the other discoveries worth a few minutes.

The front page has a **lead**, the **long view**, **briefs**, and a
**snapshot** of WeForge by the numbers. The lead and the long view run in
full: the lead is the day's top news, and the long view steps back from the
day to tell what no single day shows. Other full stories run under “Also
today”. A quiet edition still has its lead and a modest long view, with the
snapshot when statistics are available. Corrections have a standing place. The homepage carries the current edition; `/editions/`
lists the dated archive. Full stories have permanent pages, and each has a
notebook page that tells how it was reported. Where a story names a thing a
reader would want to go to, such as a project, a document, or an earlier
Gazette story, the name on the page is a link to it.

This repository is the works: the newsroom runtime, the renderer, and the
press that builds and delivers the site. The newsroom runs from a configured
checkout of [gazette-craft](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a),
which holds its charter, reader page, and skills. The paper's record is a
repository of its own, `gazette`, which
[`gazette import`](docs/operations.md#the-record) creates: every edition,
story, source, interview, and memo, with the statistics record, on `main`,
the built site on `pages`, every commit signed by Gazette's key.

Read the [newspaper design](docs/gazette-design.md) for the publication,
the [newsroom design](docs/gazette-newsroom-design.md) for how it is made,
and [operations](docs/operations.md) to install and run a newsroom.

## Source

This repository's source is on Radicle, at `rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW`;
read it at
<https://weforge.build/nodes/seed.weforge.build/rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW>,
or clone it without credentials from
<https://seed.weforge.build/z3uwKPq1r8VKRzdvFBNmyJbBouZUW.git>. GitHub holds a
read-only mirror of its main branch and tags. GitHub is not the forge this
repository is developed with: it takes no issues or pull requests. Propose a
change, or report a problem, with a patch or an issue on Radicle.

## Seven roles make the paper

Each role works from its own skills. The observer walks the beat and files a
budget of stories. The desk chooses the front page and commissions reporting.
The reporter establishes the story. The writer tells it. Standards checks the
facts. The desk finishes the edition. The copy desk links what a reader would
go to, and the reader's editor reads the published paper and writes a memo
for the next day.

The fixed charter governs their journalism, and the reader page describes
whom they write for. Both live with the skills in
[gazette-craft](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a),
which the newsroom reads from its configured checkout. The reader's editor
revises the reader page and skills in commits signed with Gazette's key, as
[The craft](docs/operations.md#the-craft) describes. Its dated memos live in
the paper's record. A later edition shows whether the newsroom learned.

The runtime collects the seed and public site, runs the shifts in a fixed
order, carries their files, and publishes the edition. One round of returns
lets the desk ask for more reporting or writing before it makes up the page.

## Prompts and hand-overs

Every newsroom role invocation receives six sections in this order:

1. `# Charter`: the charter at the day's revision of the craft checkout.
2. `# The reader`: the reader page at that revision.
3. `# Skills`: the role's skills in full, with `shift` first.
4. `# Yesterday's memo`: the latest memo dated before the day, from the
   record, or `None.`.
5. `# Concrete paths`: the shift's inputs, each structured one introduced in a
   sentence under its path, and the output directory.
6. `# Filing`: the files to write and the tools to file through, and for each
   file the works reads, a skeleton of its shape and the rules the works
   checks, rendered from the definition its acceptance parses with.

A shift files its structured hand-overs through tools the `gazette` binary
serves to the harness for that shift: `record_source` for the observer and
reporter, `file_article` and `file_brief` for the writer, `revise_article`,
`make_up`, and `return_work` for the desk's finish, `file_article` for a
correction, and `file_marks` for the copy desk. Each tool's signature is
generated from the type the runtime parses, so the role sees the shape where
its harness shows tool signatures,
and each answers at once with what it filed or with every problem it found.
The article supports paragraphs, headings, lists, comparisons, and PNG figures.
Citations name retained source descriptors. An article's running text can
carry links: the copy desk files each article's links as marks, words of the
text and the address they lead to, and the press lays each mark over its words
on every page that prints the text. The works checks every mark again before
the press prints it, and a mark may lead only to a source the article cites or
to one of Gazette's own pages. The runtime checks the files and
the rendering; the roles judge the journalism. A hand-over that is still
unusable when the shift ends receives one repair attempt listing every
problem with the rule it broke or the tool that files it.

## Run a day

Copy [the example configuration](config/gazette.example.toml), fill in its
paths and public IDs, and follow the prerequisites in
[operations](docs/operations.md#configure-and-run). A day delivers to the
record clone the configuration names, which
[`gazette import`](docs/operations.md#the-record) creates from a newsroom's
delivered editions. Then run:

```sh
gazette day --config /absolute/path/gazette.toml --date 2026-10-15
```

The date names the edition. The same command resumes an interrupted day.
The newsroom retains its notebook, statistics, sources, day folders, and craft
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
The record clone and public URL decide which repository and site carry the
edition.
[Prepared days](gazette/exercises/days/README.md) supply contrasting hypothetical
sources for assessing a whole newsroom.

Run the desk's news conference alone on one of gazette-craft's desk exercises:

```sh
gazette exercise --exercise contenders --output /tmp/gazette-desk-exercise --config /path/to/gazette.toml
```

The second exercise, `silent-forge`, presents a day with no event on the
forge, and the third, `one-example`, sets a trend resting on one example
beside a modest measured update. Use a fresh output directory. These
[desk exercises](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a)
use the compiled desk binding and the configured checkout's charter, skills,
and reader page. Read `front-page.md` and the commissions in `assignments/`,
`long-view/`, `budget-stories/`, and `briefs/` to judge what the desk found
worth the reader's attention.

## Interview and preview

The observer and reporter can ask an agent to explain a repository or artifact.
Keep its output outside the subject and inside the role's output directory:

```sh
gazette interview \
  --config /path/to/gazette.toml \
  --newsroom /srv/gazette/newsroom \
  --repository /path/to/subject \
  --questions /path/to/role-output/questions.md \
  --output /path/to/role-output/interviews/subject
```

A shift's own interview command hands in the craft's brief with `--brief` itself.
The newsroom must be founded. Relative repository paths start at its root.
A bare repository gets a self-contained checkout of just the commit named by
`--revision`, or `HEAD` when omitted. This uses Git 2.49 or later. A working
repository or other directory is copied as it stands and accepts no revision.
The copy refuses a symlink that leads outside the subject, following each link
the path passes the way the system would; a clone refuses one that leads
outside the checkout.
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

The output contains `stories/story-id/index.html`, the stylesheet, its fonts,
and any figures. The preview links the sources named under tables and
figures, as the press does, and lays none of the copy desk's marks over the
text: only the press prints those. The command prints the rendered
files' hashes.

## Development

Gazette develops with Superpowers. Sessions start through the weforge city,
as `AGENTS.md` says. Production reporting runs from the installed binary and
its newsroom without development tools.

The Rust workspace contains `crates/gazette`, the runtime;
`crates/agent-launch`, which launches and recovers agent processes; and
`crates/gazette-fakes`, the test doubles for external services and harnesses.
Run the checks from the repository root:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The page's look lives in `gazette/site.css`, `gazette/palette.toml`, and
`gazette/fonts/`. The stylesheet takes every colour from a palette token, such
as `var(--ink)`, and names each face as `/fonts/<name>.woff2`; the binary
compiles them into one content-hashed stylesheet and refuses a colour or face
the paper does not have. `sh gazette/fonts/subset.sh` rebuilds the faces from
google/fonts; it needs `curl`, `uvx`, and network access. To see a change,
write the fixture edition's pages to a directory and open them in a browser,
in both colour schemes and at phone width:

```sh
GAZETTE_PREVIEW=/path/to/preview cargo test -p gazette --lib write_a_preview
```

Each palette token names the WeForge token it takes its colour from. The paper
holds these values itself and does not link the explorer's stylesheet, so that
an explorer's deploy never restyles the paper and its archive unseen. Before a
patch merges, the palette check compares them with that stylesheet as it is
live:

```sh
cargo test -p gazette --test palette -- --ignored
```

Judge craft changes by the front page and the reporting behind it. The
[newsroom's assessment](docs/gazette-newsroom-design.md#judging-the-journalism)
starts before observation and follows what a stranger discovers in the edition.

## Contributing

The decisions that bind more than one WeForge repository, this one included,
are recorded in WeForge Commons, a public Radicle repository
(`rad:z4AwmzGV2fgzyck7sCvy8cwNqeJpY`): clone it with `rad clone
rad:z4AwmzGV2fgzyck7sCvy8cwNqeJpY` or read it at
<https://weforge.build/nodes/seed.weforge.build/rad:z4AwmzGV2fgzyck7sCvy8cwNqeJpY>.
Anyone may propose a decision, or a change to one, there by opening an issue or
a patch.
