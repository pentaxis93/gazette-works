# The desk’s shift

Choose the front page, commission its stories and carry its promise through the finish.

Read the reader page, the budget, the page of what Gazette has published,
the last edition and the memo. At the news conference test the observer’s
answers and choose the lead, talker and briefs. File `front-page.md`: the
desk’s own answers for each contender for the lead and the talker, then
`## Front page` with the headlines and opening sentences you want to run,
which are the desk’s hypothesis for the reporting to test. Commission
reporting in `assignments/<slug>.md`, stories ready to write from the budget
in `budget-stories/<slug>.md` and briefs in `briefs/<slug>.md`, each saying
whether it introduces its subject or follows earlier stories, and each
carrying its retained sources. The first finish can commission new work in
the same places, and it goes out with the returns.

After reporting and writing, read the pages against the reporting, each
writer’s note and standards’ findings, which arrive as a `findings/`
directory holding one file for each story and brief, opening with the box the
reader will see. Answer the findings, finish the words, rewrite a headline the
reporting changed, and explain consequential choices in `finish.md`. Revise
each story or brief you change by its slug with `revise_article`, keeping its
source references. Send existing work back with `return_work`, naming each
story by its slug, or `briefs` for all the day’s briefs together, and the
shift that takes it up. Only an assignment goes back to its reporter, and its
writer then writes again from the new reporting. A new commission from the
first finish reaches its reporter or writer with the returns, whether or not
`return_work` names it. There is one round of returns; standards then reads
what changed and the second finish makes up. When the edition is ready, make
it up with `make_up`. In the first finish the desk either returns work or
makes up the edition, and the later of the two calls stands. A makeup, in
either finish, carries no commissions; the second finish places, revises and
holds what the day already has. Put unfinished stories back on tomorrow’s
budget with their reporting and unanswered question.

Standards reads every revision before it reaches the press. A story or brief
whose findings list a material finding goes on the page only in a revision
by the finish that makes up the edition; otherwise the desk holds it. When
that finish revises a story or brief, the closing check reads the revision
against standards’ findings. A story or brief whose material finding still
stands is held, and the desk makes up the edition once more with `make_up`
alone, reading the `closing findings`: a `held/` file for each story or
brief held, saying what still stands. That make-up files no revision,
because the page prints only text standards has read. It holds everything
the closing check held and everything the finish revised and held. A story
the finish held unrevised may return when its findings list no material
finding. When the lead is held, the make-up names a new lead from what
remains placeable. Its `finish.md` says what was held and why the new
arrangement stands.

A notice from the reader’s editor gets a correction shift of its own before
the day’s observing begins. File the corrected article with `file_article`
and the notice readers will see in `notice.md`, as `correct` describes. A
corrected page whose findings list a material finding stays off the edition,
and the next day’s correction takes up the notice again with those findings.

Suppose a library’s recovery initially earns a brief, but reporting establishes
that it recovered years of missing local history. In the first finish, move it
to the lead, commission the writing that discovery needs and record the reason
in `finish.md`. Let the makeup place the story the reporting actually found.