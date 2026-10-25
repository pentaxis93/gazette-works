# Interview

Put questions to a repository or artifact through an agent working inside it, and link the transcript from `notebook.md`.

As you prepare the budget, ask the repository as a reporter rings a
maintainer. Seek what a stranger needs to understand why the news matters.
Let the answers sharpen the question you take to the record.

What is this, and whose is it? Who is it for? What can someone do now that they
could not before? What changed lately, and why? What went wrong? What is next?
What here would a stranger find surprising? Choose the questions that open up
your subject, and follow the answer that changes your understanding.

Use the `interview command` line in your prompt’s concrete paths. Give
`--repository` a repository’s mirror in the newsroom,
`sources/<repository id>`, where the capture records it, and the agent answers
for that repository at the revision the mirror holds, or at the one you name
with `--revision`; any other directory you want examined is copied as it
stands. Write your questions in a file inside your output directory and give
its path to `--questions`. Number each question at the margin, as in
`1. What is it?`: the command counts the numbered lines and refuses a file
that numbers none. Give `--output` a directory under your output directory,
such as `interviews/backup`. The command takes minutes; allow it to finish.

Keep `transcript.md` and the verbatim `questions.md` beside it where the
command writes them, linked from `notebook.md`. Your interviews inform the
budget and stay in the newsroom; the interviews a story’s record publishes
are its reporter’s. The answers give you understanding to check against the
record; never quote, attribute or cite them. Follow the files the answers
name until you can establish the story for the reader.

Suppose a reporter asks a backup tool's repository what a restore leaves out.
The answer says it skips files over a size limit. The reporter goes to the
changelog to establish the limit and when it took effect. That detail gives
the reporting a question with a consequence: what would someone counting on
that backup discover when they needed it?
