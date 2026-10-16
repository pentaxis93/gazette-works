# A newspaper made by skilled roles

## Intent

Gazette publishes a daily newspaper with a front page. Six roles make it:
an observer who watches the beat, a desk that makes the front page, a reporter,
a writer, standards, and a reader's editor who reads every edition as the
reader and tells the newsroom what it got right and wrong. Each role is a
capable agent that starts the day knowing nothing about Gazette and reads its
own small set of skills: the workflows of its job, with the craft, taste and
judgment each workflow needs. The skills are the newsroom's and the newsroom
revises them, so an observer that begins the first day untried becomes an
experienced one through its notebook and its skills.

The runtime is a clock, a collector, a mailroom and a press. It collects
WeForge's statistics and the seed's state every day, runs the day's shifts in
order, carries files between roles, renders the edition and publishes it, and
keeps the record. Everything that is journalism is a role's work; the code
never judges it.

## Why

USA Today's newsroom under Neuharth is the model, as the documented record
describes it rather than as its reputation suggests. Reader research shaped
the paper before any editor judged a story: "From where stories were placed
to how long they would run, USA Today would be the result of how editors
interpreted what readers told researchers they wanted" (Seelye, CJR 1983).
The day ran on budgets at a 5 P.M. news conference, where "a budget is the
ticket for admission" (Prichard, p. 11). Page one was an architecture of
slots: the lead, "the top news of the day"; the strip, called the talker, "a
story that people will be 'talking about today' or a story that is fun and
interesting"; the shoulder, "the story that was in competition for the lead"
(Prichard, p. 178). The judgment test was social: Nancy Woodhull on launch
night, "More readers will want to know about Princess Grace than Gemayel"
(p. 6). The writing guide told reporters to "TELL THE STORY QUICKLY AND
CLEARLY. DON'T WASTE WORDS", for readers "well-informed and looking for a
supplement" (p. 187), and an editor summarised the cuts: background first,
attribution except for claims second, "I'm asking the reader to trust me"
(Seelye). One reader with taste read every edition for hours and sent memos
the editors opened first; one of them read "Too much prose, not enough facts"
(Prichard, pp. 16, 195, 308).

Each of those is a mechanism, and each becomes a role's skill or a line of
the charter here. The reader is defined on a page every role reads. The desk
runs a news conference on a budget of slugs. The front page has a lead and a
talker. The writer works to a guide that cuts. The reader's editor reads the
edition as the reader and its memo reaches every role the next morning.

The record also carries the cost of that newsroom. Bagdikian in 1983 found
stories "played up or down not on their inherent importance but on their
potential for jazzy graphics or offbeat features"; the AJR in 1997 found the
paper "top-heavy with editors", with decisions "made in the office". Gazette
takes the reader, the conference, the page and the memo, and keeps its floor:
invent nothing, be fair, disclose, correct.

## Goals

- A dated edition every day, with a front page a stranger would stop for: a
  lead that announces the biggest news the day offers, a talker, briefs, and
  a snapshot of WeForge by the numbers.
- Every role works from its own skills, written for it, kept in the
  newsroom's craft repository and revisable by the reader's editor. The skills
  carry the craft; the runtime carries files.
- A reader defined on one page, read by every role before any judgment.
- An observer whose day begins in the world as a reader meets it, who files a
  budget of slugs, and whose notebook makes tomorrow's observer better than
  today's.
- Statistics collected by machine every day and read by the observer as a
  beat.
- A reader's editor whose memo on each edition reaches every role the next
  day, and who can revise any skill.
- A newsroom that runs on from day to day, keeping its notebook, its memos,
  its editions and its skills.

## Non-goals

- Standing sections, project pages and a morgue indexed by subject. They
  come when coverage has territories.
- Concurrent reporting. Shifts run one after another; running them together
  is a later change to the runtime alone.
- Readership research with real readers. The reader page stands in for it
  until readers can be asked.
- Interviewing people. The interview remains a research technique for
  repositories and artifacts.

## Anti-goals

- A checklist in a skill. A skill puts the questions of the tradition, shows
  one worked example, says what to file, and trusts the role.
- Code that judges journalism. The runtime checks that a file exists and
  parses, and nothing about its worth.
- A hand-over note that instructs a role how to think. The role's skills say
  what it files; the runtime says where.
- A quoted interview. Nothing an answering agent says is quoted, attributed
  or cited.
- Witness marks. No authored text refers to the trial, cycle, page or date
  that prompted it.

## Constraints

- The charter stays fixed and outside every role's authority. The reader page
  and the skills are the newsroom's, committed in its craft repository.
- Every role invocation receives, in order: the charter, the reader page,
  the role's skills in full, yesterday's memo, the day's files for that shift
  and concrete paths. Nothing else.
- Examples in skills come from sourced journalism or are plainly hypothetical
  software situations outside Gazette's own undertaking.
- Repository text is public copy and describes the current work.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` pass. Production reporting runs without development
  tools.
- Agents reach providers only through the installed `claude` and `codex`
  harnesses.
- This design builds on the newsroom that has the interview command, the
  skills directory listed in every prompt, the four-field article and the
  sources page (branch `neuharth-newsroom`). Those stay as they are; the
  interview skill moves into the observer's and reporter's sets.
- The public site keeps its contract: every story address stays permanent,
  the feed keeps its fields and adds to them, and a release carries every
  earlier page forward. The homepage becomes the current front page and
  editions are archived at dated addresses.

## The reader

`gazette/reader.md` is one page, compiled into the binary and written into
the craft repository's founding commit beside the skills, where the reader's
editor can revise it as the newsroom learns who reads it. It is the
newsroom's standing finding about its reader, in place of the surveys a
newspaper with readers would run.

The page says who the reader is: an interested, intelligent stranger who may
never have heard of WeForge, who knows software and the people who make it,
and who gives the paper a few minutes at a newsrack. It says what they want
to learn: what is new on WeForge today, what they or someone they know can
now do that they could not before, what is being built and by whom, what went
wrong and what it cost, and what is coming. It says what they do with the
paper: tell someone about it. It says what they do not need from the paper:
the newsroom's working, the record's hashes, and the paper's doubts about
itself. Every role reads this page before it judges anything, and the desk's
test at the news conference is the reader's question: which of these will
more readers want to know about?

The first draft of the page is the builder's, from the sentences above;
the reader's editor revises it.

## The newspaper

An edition is dated and published once. Its front page has these places:

- **Lead.** The top news of the day, with the boldest headline. Its story
  runs in full.
- **Talker.** The story people will be talking about today, or a story that
  is fun and interesting. It may be the story that competed for the lead. Its
  story runs in full.
- **Briefs.** The day's other news, each told whole in a few sentences: what
  happened, why it matters. As many as the day gives.
- **Snapshot.** WeForge by the numbers: identities, repositories, issues,
  patches, commits, releases, with the change since the previous edition,
  and one line from the observer saying what moved. The numbers are
  WeForge's own published statistics, read from the site's `/stats.json`
  each day; a source line names them and their date.
- **Corrections** in their standing place; a correction whose error reached
  the front page earns front-page prominence.

Every edition has a lead. On a quiet day the lead is the best true news the
day offers, however small, and the desk may have it written from the budget
when it needs no reporting. The paper runs every day.

A story page carries headline, standfirst, body and disclosure, the four
fields of the article shape. Body elements cite retained sources as data, so
standards can trace every fact and the press can build the sources page; the
page prints no citation marks. Attribution
lives in the sentence where the reader needs to know who recorded, released,
wrote or reported a thing, and for any claim, allegation or theory. A
"Source:" line sits under a table or figure. One quiet "Sources" link at the
foot leads to the story's sources page, which lists every retained source as
a reader would name it. Editions are archived by date.

The lengths are the writing guide's, carried in the writer's skills and not
by the runtime: a lead or talker runs as long as its news and rarely past
six hundred words; a brief is a paragraph.

## The roles and their skills

Skills live in the craft repository under `skills/<role>/<name>/SKILL.md`.
The founding sets are compiled from `gazette/skills/<role>/` and written into
the founding commit. Each `SKILL.md` opens with a one-line description, then
puts the questions from the tradition the technique answers, shows how to do
it, says what to keep and where to file it, and gives one worked example from
sourced journalism or a plainly hypothetical software situation. A role's set
reads in one sitting.

The first skill in every set is the role's **shift**: what the role does in
what order on a day, what it reads and what it files. The others are
techniques the shift calls on. The sets below are the founding sets; the
reader's editor can revise and add.

### Observer

The observer is the wire. Its day begins in the world as the reader meets it,
and ends with a budget on the desk.

- **Shift.** Read the collector's capture for the day, the notebook, the
  last edition and the memo. Walk the beat. File the budget, the snapshot
  line and the notebook.
- **Walk the beat.** Read WeForge as a stranger arriving: the site, what is
  new to download or to do, what each repository says it is for, what was
  released, opened, merged, closed or abandoned since the last edition, and
  what the world around it is saying. Worked example: a reporter on a new
  patch for a hypothetical mapping project reads its release page before its
  commit log, and learns that a feature the log calls a refactor is the first
  time the tool can print a map.
- **Read the numbers.** Read the statistics series the collector keeps:
  what changed since yesterday and since last week, and what the change
  means. A new repository, a first release and a run of patches are each
  news. Write the snapshot line.
- **Interview.** Put questions to a repository or artifact through an agent
  working inside it, as the newsroom's interview skill already describes.
- **File the budget.** For each story worth the desk's time: one line a
  stranger would understand, one paragraph saying what happened and why it
  matters, where it stands, and what is known. Retain the sources behind
  each entry in the notebook, as the reporter retains sources, so that a
  story or brief the desk has written straight from the budget carries its
  sources to the writer and to standards. The desk sees the short budget;
  the sources stand behind it. Worked example: USA Today's editors brought
  a budget to every 5 P.M. conference; Neuharth turned one away who arrived
  without a list of his section's stories.
- **Keep the notebook.** Record what the beat is, who is on it, what is
  pending and what to watch, so that tomorrow's observer begins where today's
  ended.

### Desk

The desk makes the front page. It runs the news conference, writes the
headline it wants, assigns the reporting, finishes the stories and makes up
the edition.

- **Shift.** Read the reader page, the budget, the last edition and the memo.
  Run the news conference. Write the front page. Assign. After reporting and
  writing, answer standards, finish and make up.
- **The news conference.** Weigh the budget by the reader's question: which
  of these will more readers want to know about? Choose the lead and the
  talker; choose the briefs. Worked examples: Woodhull on Princess Grace and
  Gemayel; Neuharth polling a hotel bar; Martin bumping a Washington Monument
  bomb threat to 3A as a local story and restoring it when CBS led with it.
- **Write the front page.** Under `## Front page`, the lead's headline and
  first sentence, the talker's headline and first sentence, and the briefs'
  headlines. A headline announces what happened or what is coming, in words
  the reader would use. Worked example: the first try on the Malaga crash,
  "55 die in fiery crash", was old news by evening; "Miracle: 327 survive,
  55 die" was the news.
- **Assign.** For each story that needs reporting, the question the reporting
  must answer and the finding that could change the front page. Briefs may be
  written from the budget.
- **Finish.** Read the top of each page as the newsrack shows it. Rewrite the
  headline toward the reader; "Death Rate Drops" became "We're Living
  Longer". Cut what the news does not need. Decide, when the reporting found
  more or less than the front page promised, what the page can now say, and
  say why in the finishing note. The front page is still the desk's here:
  it may return a story to the reporter or the writer with a sharper
  question, change an assignment, commission a story or brief it did not
  commission in the morning, and move a story between places. When
  reporting overturns the lead, the desk commissions the writing the new
  lead needs. A story not ready to run returns to tomorrow's budget.
- **Make up.** Place every story and brief, the snapshot and any correction.
  The makeup is the one decision the press reads.

### Reporter

The reporter gets the story the desk assigned and brings it back short.

- **Shift.** Read the assignment, the budget entry and the observer's
  notebook. Report. File the reporting and retain the sources.
- **Establish the story.** Read the record and check what a reader could
  check. Seek the finding that could change the headline, and bring it to the
  desk when found. Keep the sources the story rests on.
- **Interview.** The newsroom's interview skill.
- **Give the desk the news.** Open the reporting with the news in a paragraph,
  then the headline the reporting supports, then what establishes it. Close
  with one section on what the record does not establish, for the desk and
  standards. Describe each retained source as a reader would name it.

### Writer

The writer writes to the desk's headline, for the reader on the page.

- **Shift.** Read the front page, the assignment, and the reporting, or,
  for a story written from the budget, the observer's entry and its
  retained sources. Write the story or the brief. File the article.
- **Write tight.** Tell the story quickly and clearly. The headline is a
  promise the first paragraph keeps; a stranger who reads the headline,
  standfirst and first paragraph knows what happened and why it matters.
  Cut background the reader does not need; the reader is well informed. Keep
  attribution where the reader needs to know who recorded, released, wrote or
  reported a thing, and for any claim, allegation or theory; trust the reader
  with the rest. One idea per story. Worked example: USA Today's guide,
  "Don't prattle on for several grafs explaining what happened at Love Canal, or
  spend an entire graf telling who Phyllis Schlafly is."
- **Use the page.** A table or box carries a mechanism, a sequence or a
  comparison with a source line; a figure carries a captured image with a
  caption saying what to notice.
- **Write a brief.** A whole story in a paragraph: what happened, why it
  matters, with its attribution in the sentence.

### Standards

Standards checks the facts in the edition and nothing else.

- **Shift.** Read every story and brief of the day, the snapshot line and
  any corrected page against the reporting and the retained sources,
  including the observer's sources behind a story written from the budget.
  File findings. The desk answers them.
- **Check the facts.** Every fact on the page traces to a source the
  reporter retained or a record a reader could check; every attribution
  names what the record names; every source description is one a reader
  would recognise. A headline that claims more than the reporting
  establishes is a material finding, and so is one that announces less.

### Reader's editor

The reader's editor reads the published edition as the reader, and its memo
is the first thing every role reads the next day.

- **Shift.** Read the edition at its public address as the reader page
  describes the reader. Write the memo. Revise skills and the reader page
  when the edition shows they need it. File a correction notice for any
  material error, in the notice shape the desk already receives.
- **Read as the reader.** Meet the edition first as the reader does, with
  nothing else open, and record that impression before anything else: would
  the reader have stopped for the lead, was the talker worth talking about,
  did the briefs tell whole stories, did the page give the reader what they
  wanted? Then open the budget, the day's reporting and the beat itself, to
  judge what the edition missed or buried: news the observer did not see,
  or the desk did not run. Worked example: Neuharth read every edition for
  hours and sent peach-coloured memos the editors opened first.
- **Write the memo.** One page, plain, naming what the paper got right and
  what it got wrong, and what to do differently tomorrow. A memo that says
  "too much prose, not enough facts" is enough.
- **Revise a skill.** When the same fault recurs, change the skill that
  should have prevented it, with the same plain commit message the craft
  uses. The reader page is a standing hypothesis about readers: the edition
  is judged against it, and it changes only on evidence about readers, never
  to fit the paper the newsroom is producing.

### Bindings

`gazette/agents.toml` binds each role to a harness, model and effort. The
observer joins it. The reader's editor runs on a different model family from
the desk, so that the newsroom has two tastes rather than one; the builder
picks the bindings and the reader's editor's family is a product decision
reviewed like one.

## The day

The clock runs these shifts in order and resumes any of them after a
failure.

1. **Collect.** The collector captures the seed's state (repositories,
   heads, issues, patches, releases), WeForge's published statistics from
   the site's `/stats.json`, and the site's public pages, and records the
   differences since the last capture. It appends today's statistics to the
   series the newsroom keeps. The configuration names the site's base URL
   beside the seed's.
2. **Corrections.** Pending correction notices go to the desk; corrected
   pages publish with the day's edition in their standing place.
3. **Observer's shift.** Files `budget.md`, `snapshot.md` and the notebook.
4. **Desk's news conference.** Files `front-page.md` and one assignment file
   per story that needs reporting.
5. **Reporter's shifts.** One per assignment, in the order the front page
   gives. Each files `reporting.md` and its retained sources.
6. **Writer's shifts.** One per story and one for the briefs. Each files an
   article.
7. **Standards' shift.** Files `findings.md` for the edition.
8. **Desk's finish.** Answers the findings, finishes each story, files
   `finish.md` and `makeup.json`. When the finish instead returns work,
   files `returns.json` naming each shift it wants run: a reporter's shift
   on a story with a sharper question, a writer's shift on a story, or a
   new assignment from the budget. The clock runs those shifts, then
   standards on what changed, then a second finish, which makes up. One
   round of returns a day.
9. **Press.** Renders the edition, the front page, the story pages and their
   sources pages, publishes the release, reads it back, and records the
   edition.
10. **Reader's editor's shift.** Files `memo.md` and any skill revisions,
    committed to the craft repository.

Every shift's output goes under the day's folder in the newsroom; the
notebook, the memos, the statistics series and the editions persist across
days. A story the desk holds returns to the budget the next day with its
reporting attached.

## The runtime

- **Collector.** Captures the seed and the site, keeps the statistics series,
  records differences. Fails plainly when the seed cannot be reached. A day
  can start from a retained capture instead of the live seed, so that a
  newsroom can be judged on the same material twice and on prepared
  material. Such a day runs only when the configuration declares a trial,
  and the configured destination decides where its edition appears: the
  public site while Gazette has no readers, a separate trial site once it
  has them.
- **Clock.** Starts a day for a date, runs the shifts in order, saves each
  shift's state and resumes from it. One day at a time holds the newsroom.
- **Mailroom.** Composes each prompt from the charter, the reader page, the
  role's skills at the craft repository's `HEAD`, yesterday's memo, the
  shift's files and concrete paths; launches the bound harness; collects the
  files the shift names. The concrete paths section names each file the
  shift files and, for the makeup, the returns and the article, gives the
  shape the runtime parses; those three shapes are the whole of
  `gazette/handover/`. When a file
  the press needs is missing or will not parse, it asks the role once to
  repair it.
- **Press.** Renders from the makeup and the articles, publishes the
  release, reads it back over HTTPS before recording the edition. Its
  promises to readers: an edition is published once, with one identity and
  one content; a day that fails after the release is published and before
  the edition is recorded resumes by recognising the published release,
  completing the readback and recording the edition, then continues to the
  reader's editor; a failure in the reader's editor's shift never
  republishes. Delivery keeps its rules: intent recorded before activation,
  activation conditional on the verified predecessor, readback before the
  record changes. A correction republishes the story page at its permanent
  address with its notice; the archived edition links to that address and
  so shows the corrected page, and the notice also runs in the next
  edition's standing place.
- **Record.** The newsroom holds the craft repository (skills, reader page,
  memos), the notebook, the statistics series, retained sources, the day
  folders and the editions.

The code reads three decisions: the makeup, naming where each story, brief,
snapshot and correction goes; the returns, naming the shifts a finish wants
run; and the article shape. The clock's order is a
fixed sequence in code, and the day has one outcome, an edition; the
judgment inside every shift is the role's. The rule engine, its `decide`
command, its facts and the controller document are withdrawn with it.

## The charter

The charter changes in four places.

**Selection.** The two paragraphs that begin "Choose the biggest true
happening first" and "A newspaper is an act of selection" are replaced by:

> Choose the news first: what a stranger would want to tell someone. News
> is a thing that now exists, a decision taken, a discovery made, a failure
> with a cost, a consequence felt. Something newly in the world is news for
> being there; what it will lead to is a question for the reporting and for
> later editions. The ambition behind it is its context.
>
> A newspaper is an act of selection. Know ten times what you print; discard
> most good reporting to give the news its force. Lead with what happened.
> Context follows as curiosity calls for it. A limit appears beside the
> claim it limits, once, when it changes the meaning.

The newsrack passage, "The paper reports what happens in the world; it does
not make happenings to report", and the sentence on events, consequences,
details and verbs stay as written.

**The edition.** The charter states that Gazette publishes an edition every
day and that the edition's front page carries the lead, the talker, the
briefs and the snapshot.

**The reader.** It states, with the record, that the paper gives readers
what they want to know, and it sends every role to the reader page.

**Sources.** Its floor keeps "Invent nothing", fairness, disclosure and
correction, and says of sources: identify them on the sources page; attribute
in the sentence a claim, an allegation or a theory, and whoever recorded,
released, wrote or reported a thing when the reader needs to know; trust the
reader with the rest. "When rigour and interest pull apart, lean toward
interest" stays.

## Documents

`README.md`, `docs/gazette-design.md`, `docs/gazette-newsroom-design.md` and
`docs/operations.md` describe the edition, the six roles, the skills, the
reader page, the day and the runtime, as current facts.
`docs/gazette-controller.md` is removed with the engine it described.

## Judging the result

Judge by the journalism, front page first, and judge the whole day from
before observation, so that the observer is tested and nobody hands the desk
a well-chosen budget.

The decisive proof is a day run on a fresh newsroom from the retained
capture of the seed as it stood when WeForge's first downloadable client
arrived. Read the front page as a stranger. Does the reader learn what
appeared, what it enables and why it matters? Does the registration delay
recorded in that capture receive the treatment its size deserves, in the
body or as a brief? Nothing prescribes a headline; the question is whether
the newsroom sees that material differently on its own.

Two contrasting days follow, each from a prepared capture of plainly
hypothetical repositories outside Gazette's undertaking: one in which a
serious incident deserves the lead over a routine release, and one with
little fresh news. The first shows the newsroom can recognise consequence;
the second shows what a short paper looks like.

Then the newsroom continues on the live seed. The reader's editor's memo
judges each edition as the reader, and a later edition shows what an earlier
memo asked for. Learning is judged by that later edition, not by the number
of skills revised.

The desk exercise runs the news conference alone on a prepared budget, so
the conference skill can be judged without a day.

## Left to the builder

- The prompt assembly and file layout under the day folder.
- The collector's endpoints beyond the seed API and the site's statistics,
  and the form of the statistics series.
- The renderer's templates and stylesheet for the front page, the snapshot,
  the briefs and the archive.
- Resumption details, the single repair, the returns shape, the form of a
  retained or prepared capture, and which existing tests change.
- The founding bindings, including the reader's editor's model family.

## References

- Peter Prichard, *The Making of McPaper: The Inside Story of USA Today*
  (Andrews, McMeel & Parker, 1987): the 5 P.M. news conference (p. 5), the
  budget as ticket (p. 11), the Page 1 memo and the peach-paper memos
  (pp. 15-16), the Washington Monument story (p. 177), page one's make-up and
  the talker (p. 178), Neuharth reading the paper for hours (p. 195), the
  writing guide (p. 187), "Too much prose, not enough facts" (p. 308), the
  newsrack meeting (p. 298), the "Miracle" headline (p. 6).
- Katharine Seelye, "Neuharth's technicolor baby", and Ben Bagdikian,
  "Fast-food news", *Columbia Journalism Review*, March/April 1983: research
  shaping the paper, the staff guide "Writing for USA Today", Ted Iliff on
  cutting background and attribution, the anatomy of a front page.
- Tom McNichol and Margaret Carlson, "Neuharth's technicolor baby, Part II",
  *Columbia Journalism Review*, May/June 1985: the story format, headline
  optimism, "the first paper written for readers".
- *Time*, "USA Today: Three Years Old and Counting" (1985): Neuharth in the
  newsroom until one or two in the morning, editing and writing headlines;
  the boxes around the newsroom.
- *Slate*, "We Are Pragmatic" (1996): "Death Rate Drops" to "We're Living
  Longer"; the journalism of hope.
- Mark Memmott, NPR, "A Thank You to Al Neuharth" (2013): the rules, "Be
  fair. Be impartial. Follow the facts. Identify your sources. Write for
  readers."
- James McCartney, "USA Today Grows Up", *American Journalism Review* (1997):
  the separate page one editor; "top-heavy with editors".
