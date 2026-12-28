# Gazette's newsroom

Seven roles make Gazette's daily edition. The observer brings in the news; the
desk makes a front page from it. Reporting, writing and standards carry that
promise into a finished paper, and the copy desk links each thing a story
names that a reader would want to go to. The reader's editor reads what
reached the public and gives the next day's newsroom a memo it can use.

The [newspaper design](gazette-design.md) describes the edition and its reader.
The fixed [charter](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a) governs every role's judgment.

## Roles and their skills

Skills live in gazette-craft, the craft's public repository, and the newsroom
reads them from a checkout of it. A role's `shift` skill is at
`skills/<role>/SKILL.md` and each of its techniques at
`skills/<role>-<technique>/SKILL.md`, each opening with frontmatter that
names and describes it. The `shift` skill sets out the role's work, and the
techniques are the small set it calls on.

| Role | Work | Skills |
| --- | --- | --- |
| Observer | Walk the beat, read the world's news, weigh the numbers, file a budget and keep the notebook. | `shift`, `walk-the-beat`, `read-the-world`, `read-the-numbers`, `interview`, `file-the-budget`, `keep-the-notebook` |
| Desk | Choose and write the front page, assign reporting, commission the writing, finish stories, make up the edition and correct published stories. | `shift`, `news-conference`, `write-the-front-page`, `assign`, `commission-the-writing`, `finish`, `make-up`, `correct` |
| Reporter | Establish the assigned story and bring the desk the news with its sources. | `shift`, `establish-the-story`, `interview`, `give-the-desk-the-news` |
| Writer | Tell the story quickly and clearly in the reader's words, using the page to make it understood. | `shift`, `write-tight`, `say-what-it-is`, `use-the-page`, `write-a-brief` |
| Standards | Check the edition's facts against reporting and retained sources. | `shift`, `check-the-facts` |
| Copy desk | Link what a reader would go to, and report what it could not. | `shift`, `link` |
| Reader's editor | Read the published edition as the reader, write the memo and revise craft. | `shift`, `read-as-the-reader`, `write-the-memo`, `revise-a-skill` |

The reader's editor's directory is `readers-editor`, and the copy desk's
`copy-desk`. Each skill puts the
questions of its craft, shows how to do the work, says what to file and gives
a worked example. The role supplies the judgment. The shape of a file the
works reads, its labels, sections, order and counts, is the works' to state,
so no skill states it.

Every invocation receives `# Charter`, `# The reader`, `# Skills`,
`# Yesterday's memo`, `# Concrete paths` and `# Filing`, in that order. Skills
arrive in full, with `shift` first and the others sorted by name, from the
checkout of gazette-craft at the revision the day recorded when it began. The
memo is the latest one dated before the day, read from the record. Concrete
paths name inputs, each
structured file or address introduced in a sentence beneath it, and the output
directory. Filing names the files to write and the tools the shift files its
structured hand-overs through, and gives each file the works reads as a
skeleton with the rules the works checks across it, rendered from the
definition the shift's acceptance parses with. A repair restates the rule each
problem broke.

[`gazette/agents.toml`](../gazette/agents.toml) binds roles to installed
`claude` or `codex` harnesses, models and effort. The reader's editor uses a
different model family from the desk, so that the newsroom has two tastes and
not one. The copy desk is bound to Claude Haiku
5.5 in Claude Code at medium effort, in a table read apart from the others:
a file whose copy desk table is missing or refused still binds every other
role, and the day publishes unlinked. The bindings are compiled into the
binary.

## The day's eleven steps

`gazette day --config /absolute/path/gazette.toml --date YYYY-MM-DD` starts or
resumes a dated day. Shifts run one after another. Each role writes beneath
`days/<date>/tasks/<task>/attempt-<n>/output/`; file names below are relative
to that output unless a newsroom path is given.

1. **Collect.** The collector retains the seed's repositories, heads, issues
   and patches, plus the site's public pages and published statistics.
   `days/<date>/collect.json` checkpoints collection. `changes.json` in that
   directory records differences. `site/site.json` describes the site capture;
   `site/stats.json` holds the fetched statistics and `site/pages/` holds pages.
   The statistics record under `statistics/` gains a collection for the
   baseline: first observations in the ledger, levels in the state table, and
   the day's published counts beside them.
   From the coverage record and the articles it names, the collector writes
   `days/<date>/published.md`, what Gazette has published: every story and
   brief in order of publication with its id, the place it ran in on the
   front page of its date, its headline and standfirst, and the notice of a
   corrected one, which keeps its first place, or a single sentence while
   nothing is published. The place is read from the sealed edition its first
   delivery's receipt and intent name, or, where the newsroom holds no such
   edition, from that delivery's release feed. The observer, the desk at the
   conference and both finishes, each reporter and writer, standards in each
   of its shifts and the reader's editor receive it as `published stories`.
   The collector then writes `days/<date>/world.md`, what Gazette has read of
   the world: the world items of each earlier date's accepted budget, which
   the day folder's `observed.json` names, in the sixty days before the
   edition, gathered by source address so
   each report appears once, newest first, with the dates it was read, the
   development each budget recorded and what it bore on. A source on
   Gazette's own hosts is left out. The observer, the desk at the
   conference, each reporter and writer, standards in each of its shifts and
   the reader's editor receive it as `world reading`. Last, it writes
   `days/<date>/counts.md` from the statistics record: each level on the
   collection day and seven and thirty days before, and the first
   observations of each kind by day over the thirty days to the collection
   day, with their totals. A file of the record that cannot be read is named
   there and the rest is counted; the page never stops the day. The
   observer, each reporter and standards in each of its shifts receive the
   page as `statistics counts` and the record's directory, read-only, as
   `statistics record`.
2. **Corrections.** The desk reads pending notices from earlier days. For
   each it files the corrected article through `file_article`, which writes
   `article.json`, and writes `notice.md`, the notice readers see. Corrected
   pages wait for the edition's press run. A correction whose hand-over fails
   after its repair leaves the day running: its notice stays pending for the
   next day, and the day's result names it under `correction_failures`.
3. **Observer.** The observer reads the capture, what Gazette has published,
   the notebook, last edition and memo, then walks the beat and reads the
   week's reporting on the world its reader follows. It records each source
   through `record_source`, which keeps the copy and writes its descriptor in
   `sources/`, and files the budget through `file_budget`. Each entry answers
   in turn what happened; what Gazette has told readers, as an introduction, a
   follow-up or a development that overturns earlier stories; why it matters
   to a reader following the agentic internet; and what would establish that.
   It ends with a line a stranger would repeat. The budget also offers at
   least one candidate for the long view, each answering in order what the piece
   would show, the span of record it rests on with the earlier Gazette
   stories it follows, its measure against the forge's record and against the
   world, naming the world items it rests on or the search that found none,
   what would establish and what would defeat it, and a line a stranger would
   repeat. The world items say what the
   wider reporting found and, where it bears on the day, how. Each entry rests
   on at least one source on the forge: the seed, the site or the publication;
   a report from outside the forge is a world item, never an entry, so the
   desk never meets one as a story. A day run from a capture reports material
   served locally, and the tool does not ask that of it. The tool answers at
   once with the filing or every problem, such as a story with no source on
   the forge, a follow-up naming a story Gazette never published or a budget
   with no long-view candidate. On a clean
   filing the runtime writes `budget.json` and renders `budget.md`, the prose
   the desk, reporters, writers and reader's editor read: each entry's line
   first, then its significance and what would establish it, then what
   happened and what readers were told, then its sources, with the long-view
   candidates after the entries and the world last.
   The observer writes `snapshot.md` and `notebook.md` as prose. The runtime
   copies the notebook to the newsroom's `notebook.md`, retains the sources
   and records the accepted output in `days/<date>/observed.json`.
4. **News conference.** The desk reads the budget, the snapshot, the day's
   changes, what Gazette has published, the last edition and any held
   stories. It files `front-page.md`, opening with the desk's answers for
   each contender, then the headlines and first sentences under
   `## Front page`. It commissions reporting in
   `assignments/<slug>.md`, full stories that can be written from the budget
   in `budget-stories/<slug>.md`, and briefs in `briefs/<slug>.md`. It
   commissions one long view in `long-view/<slug>.md`, which is reported and
   then written. A conference with no story to lead, or with no long view, is
   refused; a long view alone does not give the edition a story to lead.
5. **Reporting.** Each assignment gets a reporter's shift, in slug order,
   and the long view one after them; its reporter receives the commission as
   `long view commission`.
   The reporter writes `reporting.md` and records its sources through
   `record_source`. The reporting opens with the news and the headline it
   supports.
6. **Writing.** Each assigned story gets a writer's shift, followed by the
   long view, which its writer receives as `long view commission`, and then
   each budget story. Each group runs in slug order. A writer files its article
   through `file_article`, which writes `article.json` and renders it into
   `preview/`, and writes `writing.md` beside it: its note to the desk saying
   where the piece departs from its commission and why, left empty when the
   piece follows the commission. Each finish receives every story's note as
   `writer's note (<slug>)`. One further shift files the commissioned briefs
   through `file_brief`, each as `briefs/<slug>/article.json`. A returned
   briefs shift writes every brief of the day, including those the first
   finish commissioned. Each arrives as `brief (<slug>)` with its commission
   and, when available, `current brief (<slug>)` with the desk’s revision or
   the first writer’s version.
7. **Standards.** Standards files `findings.md` on the edition. Its input index
   is `days/<date>/tasks/standards-<n>/edition.json`. The index names stories,
   briefs, sources, snapshot and corrections. The runtime also writes each
   full story's `top.md` beside that index under `stories/<slug>/`.
8. **Finish.** The desk answers the findings in `finish.md` and can revise
   articles through `revise_article`, which writes
   `articles/<slug>/article.json`. It files the makeup through `make_up`, or
   uses its one round of returns through `return_work`, as described below.
   The first finish can commission new work in `assignments/<slug>.md`,
   `budget-stories/<slug>.md` or `briefs/<slug>.md` beside `returns.json`. On
   makeup, the runtime seals
   `publications/candidates/edition-<date>/edition.json` and its articles.
   Where the finish revised a story or brief, standards reads it again in a
   closing check, and a story the check holds sends the edition back to the
   desk for a make-up that seals it anew.
9. **Copy desk.** With the edition sealed, the copy desk reads every article
   the press will print that day: the lead, the long view, the stories under
   “Also today”, the briefs, and each corrected story or brief, since a
   corrected page is that day's printing. The works compiles its pages under
   `days/<date>/copy-desk/`. Each article has `articles/<key>.md`, headed by
   the article's key and holding its running text in reading order,
   character for character, with the addresses the article may link to among
   its sources beneath. `own-pages.md` lists Gazette's own pages: the day's
   edition, then the stories, briefs and editions of the ninety days before
   it, each with its headline, its place in the edition that first printed
   it (the lead, the talker, the long view, a story under “Also today” or a
   brief), its date and its path on the site, so that a story named by its
   place, such as "Gazette's November 27 lead", can be linked.
   An article's running text is its paragraphs, list items, table row cells
   and figure captions, each a text of its own; a headline, a standfirst, a
   heading, a column header and a disclosure take no link. The copy desk
   files each article's marks through `file_marks`: the words to link,
   exactly as they stand, the address, and, where the words occur more than
   once, which occurrence. A mark lies within one text, and its words match
   exactly and whole at both ends. Its address must be one the article may
   link to: the public address of a source it cites, the page of a story
   Gazette has published or publishes that day, a brief's place on its dated
   page, or an edition's page, never the article's own. The tool refuses,
   one sentence for each problem, words with no whole match, words that run
   across the end of a sentence, an occurrence the article does not have,
   two marks that overlap, an address two marks of one article share, and an
   address outside that set. It answers at once with each link as a reader
   would name it and the articles still unfiled. The copy desk writes
   `note.md`, in prose, on what it could not link and why. The filing is
   complete when every article has marks filed that can be read, an empty
   filing included, and the note is written.
   When the step settles, the works reads the latest readable filing of each
   article itself, outside the confinement, and puts every mark through
   every check again; a mark that fails is dropped and named in the report.
   The opening check then asks each distinct outside address the day's pages
   would link whether it opens, and the works seals the marks that passed,
   less those on an address found dead, in `marks.json` beside the edition's
   candidate, with its hash in the day's record. `settled.json` and
   `opening.json` under `days/<date>/copy-desk/` keep the works' reading and
   the check's answers. The copy desk never stops the press: whatever ends
   its step, the step settles with the marks that pass, down to none, and the
   day's result names what was left undone.
10. **Press.** Before its delivery begins, the press settles once what it
    prints of the copy desk's work. It reads the sealed marks through the
    hash the day's record holds and leaves out any mark that no longer
    matches the sealed article it names, saying so in the day's result. It
    compiles the copy desk report from the copy desk's note, the works' saved
    results and the marks it will print: the note, each link printed with
    where it leads, the marks dropped with the check each failed, the links
    the opening check dropped, the addresses it could not settle and
    whatever the copy desk left undone. The delivery's intent keeps the
    marks and the report, so a resumed delivery prints what it began with.
    The press then lays each mark over its words, commits the sealed edition
    to the `gazette` repository's `main` with each article's `marks.json`
    and the report as `copy-desk.md`, commits its rendered release to
    `pages`, pushes both to Gazette's node and reads the release back over
    HTTPS. It records its receipt under `publications/<action>/receipt.json`.
11. **Reader's editor.** The reader's editor opens the public edition and
    files `memo.md`. Optional `reader.md` and `skills/<role>/<name>/SKILL.md`
    propose craft revisions. Notices at `corrections/<story-id>.md` request
    corrections on later days. Beside what Gazette has published, the
    reader's editor receives `delivered coverage`, the coverage record as
    JSON, and each notice names a story or brief that record holds. It also
    receives the report the press compiled, `days/<date>/copy-desk-report.md`,
    as `copy desk report`, so the memo can answer what the copy desk did and
    a revised skill can reach it. When a
    correction failed today, the shift receives `failed corrections`,
    `days/<date>/failed-corrections.json`; a new notice for that story
    replaces its pending one. The runtime commits accepted revisions to the
    checkout of gazette-craft, delivers the memo to the record and retains
    `days/<date>/result.json`.

The budget, the article, the makeup, the returns and the copy desk's marks are
filed through the shift's tools, whose signatures are generated from the types
the runtime parses, so the types are the only description of each shape. The
makeup places every story and brief written today exactly once among `lead`,
`long_view`, `stories`, `briefs`, `held` and `folded`. The desk may place any
of the day's full stories as the long view; the commissioned piece then takes
whatever place the desk gives it. An article whose news runs inside another
story of the edition goes in `folded`; it is not published and does not return
to the budget, and `finish.md` says where its news went. The `folded` list
defaults to empty when omitted. A brief in a story place gets a permanent story
page; a story in `briefs` runs as a brief on the front page, with no story
page. The lead is required. The snapshot and corrections take their standing
places.

The long view's place is filled every day unless its piece is held or leads.
At each finish that makes up the edition, `long_view` may be empty only when
the conference's long view is among the held or is the lead. At the make-up
after the closing check, it may be empty only when the piece the earlier
makeup placed there is now held or now leads, or when the earlier makeup had
left it empty. A makeup that leaves the place empty otherwise is refused with
the slug and what the place needs. A makeup that names a `talker` is refused;
one that carries `talker` as `null` is read as having none. Makeups filed
before the long view, which name a talker, are still read as they were made,
and a correction to an earlier edition reprints a corrected talker as the
talker it was.

## One round of returns

The first finish can file `returns.json` through `return_work` instead of
makeup. Each entry names `shift` (`report` or `write`) and `story` (a slug,
or `briefs` for a writing return). The sharper question belongs in
`finish.md`.

A reporting return can name an existing assignment, the long view or a new
`assignments/<slug>.md` filed by the finish; the finish commissions no new
long view. A writing return can name a
commissioned full story, a new `budget-stories/<slug>.md`, or `briefs`. This
last return sends all the day’s briefs together, including new commissions
in `briefs/<slug>.md` beside `returns.json`. A brief returns only through
`briefs`. Each new commission gets its return without being named: a new
assignment a reporting return, a new budget story a writing return and any
new brief a `briefs` writing return. New commission slugs must be unused
today and unique across the three folders.

The clock runs returned reporting first, then writing for every returned
story; a reporting return needs no separate writing return. Standards reads
the edition again with the changed work identified and its first findings
available. The second finish receives the first
finishing note and must file makeup. The desk can move any article between
places, briefs included, and hold work that is not ready.

Held commissions, reporting and articles are retained under
`days/<date>/held/<slug>/`, a held long view's commission as `long-view.md`, with `sources.json` listing the descriptors of the
sources behind each. The observer and desk receive the held folder of
the latest earlier day that held work. When an intervening day has no held
folder, a failed or abandoned day passes the work on; a day that published
without holding anything ends the carry.

## Craft and learning

The newsroom reads its charter, reader page and skills from a checkout of
gazette-craft, the craft's public repository, at the day's recorded revision.
Founding a newsroom requires that checkout and writes no craft. The charter
lies outside every role's authority. The reader's editor files its proposed
revisions to the reader page and skills in its output; the runtime commits
accepted files to the checkout, signs the revision with Gazette's key, merges
the developers' changes and pushes it, as
[The craft](operations.md#the-craft) describes. Memos live in the record, at
`editions/<date>/memo.md`, and each day reads yesterday's from there.

The reader's editor records its first impression of the published edition
before opening the budget, reporting and beat, with each word where the reader
stopped, and then traces each such word to the role that put it on the page.
Its memo names what the paper got right, what it missed or buried, and what to
do differently tomorrow.
A recurring fault can call for a revised skill. Evidence about readers can
call for a revised reader page.

The notebook preserves relationships, pending developments and sources across
days. Statistics make changes on the beat visible. Held reporting supplies
unfinished questions. The memo gives every role a shared judgment on the
paper they made. Judge learning by what a later edition gives the reader.
Counting revised skills cannot establish that the paper improved.

## What the code does

The **collector** retains the seed and public site and records differences.
It captures the site's root page and up to fifty distinct same-origin pages
that the root links with `<a href>` or that a sitemap served as XML at
`/sitemap.xml` lists. It keeps pages served as HTML and data served as JSON;
stylesheets, scripts, images and downloads stay behind. When the captured
pages carry no readable text, as on a site whose scripts build every page in
the reader's browser, `site/site.json` says so in its `note`. An unusable seed
observation stops collection. Site problems are retained in `site/site.json`;
unavailable statistics leave the snapshot absent.
The day's changes list each moved branch's commits since the previous
capture, up to 200, or a newly observed branch's latest 50; when a branch
holds more, `changes.json` says so in its `notes`. When a previous capture’s
commit is missing from a mirror, the day’s changes read that head as newly
observed. The comparison names tags new since the previous capture and tags
that moved under the same name. A new mirror’s `HEAD` names the seed’s
default branch when the repository listing reports one. A day can import
a retained capture when the configuration enables trial publication. The
import brings each mirror’s objects, refs, packed-refs and HEAD, and initializes
the mirror’s own config. Hooks, config and other files stay behind.

The **clock** runs the fixed sequence in `day/clock.rs`. One active day owns
the locked newsroom. Recorded outcomes determine the next shift after an
interruption. The copy desk's step alone has time limits: thirty minutes for
the step, counted from its first launch and kept in the day's record, and ten
minutes for each attempt inside them. The works stops an attempt at its
limit, as it stops a harness on a signal, and settles the step with what
stands when the thirty minutes run out, on the run that reached them or on a
rerun. No failure of the step, of its harness or of the opening check stops
the press: each settles the step with the marks that pass and records why,
and the press is next.

The **opening check** asks each distinct outside address once a day, a light
HEAD request first and an ordinary GET where that brings anything but a
success, within ten seconds a request and five minutes for the run. Only a
404, a 410 or a host the resolver says does not exist drops a link; any other
answer, or none in time, keeps it, and the works lists each address it could
not settle. Gazette's own pages need no request. A day run from a capture
asks nothing, a resumed day reads the saved answers, and a check that fails
as a whole drops nothing.

The **mailroom** saves concrete inputs, composes the six prompt sections and
launches the bound harness through the agent gate, with the shift's tool
server started by the harness. It accepts complete, parseable files, gives an
unusable hand-over one repair that lists every problem, and relaunches once
a harness that never finished, on the first prompt or the repair's. It
retains process facts so recovery can recognise a live or completed
invocation.

The **press** reads the sealed edition and articles. It renders the dated
edition, permanent story pages and their notebook pages, the archive and the
feed. It lays each sealed mark over its words wherever an article's running
text is printed: on the story's page, on the front page and the dated page
where the lead and the long view run in full and each brief is told whole,
and in the block of a corrected story or brief. A teaser prints a headline
and a standfirst, which take no link. By itself, the press links each source a
source line names under a table or a figure, unless the opening check found
its address dead, and the snapshot's source line to the address the
statistics were read from, where the day captured the site. It records
its intent before the first commit and each step as it completes, and
verifies public bytes before recording delivery. A resumed delivery reuses
the commits and pushes its intent records. A reader's-editor failure cannot
publish the edition a second time.

The **newsroom** keeps the notebook, statistics, sources, day folders,
candidates, releases and receipts, beside the checkout of the craft. It
preserves the material needed to explain both a published choice and an
unfinished day.
[Operations](operations.md) gives the recovery and retention rules.

## Judging the journalism

Begin at the front page as a stranger would. Read for the discovery that
makes the lead worth stopping for, then for what the long view shows that no
single day does, and what the other stories and briefs add.
Trace the strongest and weakest choices back through the budget, assignments,
reporting, standards findings, finish and memo.

The decisive proof is a whole day on a fresh newsroom founded from the live
seed, with no history. Start before observation. Judge whether the edition
reveals what appeared on the beat, what it enables and why it matters, whether
a stranger reads each sentence through once in words they already have, and
whether each story receives the prominence its size deserves. The newsroom
must find the news without a prescribed headline or a selected budget handed
to the desk.

The [two prepared days](../gazette/exercises/days/README.md) use plainly
hypothetical repositories. The incident day puts a serious loss beside a
routine release. The quiet day offers little fresh news. Read them for the
newsroom's sense of consequence and its ability to make a short paper.

Continue the same newsroom on the live seed. Compare each memo's judgment
with a later edition's choices. Read the actual articles for what a stranger
learns and what makes them worth telling someone about.

The [desk exercise](https://weforge.build/nodes/seed.weforge.build/rad:zHJVYL5q3WW7umfLXAab65pLEB5a)
runs the news conference alone on one of the prepared, hypothetical
budgets in the form the observer's filing renders, with their long-view
candidates and world section, beside a snapshot line, an initial-survey
changes file and a published-stories page: the exercise's own
`published.md` where it holds one, and otherwise a page with nothing yet on
it. Each
conference commissions one long view. In `contenders`, an arrival
whose significance to a reader following the agentic internet is
established competes with a vivid incident. In `silent-forge`, nothing
moved on the forge: three introductions of what exists there sit beside a
strong world report on the same question as one of them, and the page
shows whether the desk introduces the forge, with the report as its
measure, or reaches for the world. In `one-example`, a tempting trend that
rests on one example sits beside a modest update with a measured result, and
the page shows which the desk commissions as the long view. In
`second-look`, whose published page holds an earlier long view, one update
candidate restates that piece's comparison and another counts what has moved
since. Each keeps
`front-page.md` and the commissions for a focused reading of the desk's
selection, its questions
and whether the lead's headline announces the story's significance through
what happened, or through what the thing does when the lead introduces it.
Exercises and development assessment use development tools. Production
reporting runs without them; editorial judgment belongs to the seven roles.
