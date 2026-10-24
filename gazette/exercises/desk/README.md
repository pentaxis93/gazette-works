# The desk exercises

Two prepared budgets let the desk's news conference run alone, so people
working on its skills can read how it weighs stories and commissions a paper.
Every project, entry, outside report and supporting record described in them
is hypothetical, and every address they give is a reserved example address.

Each budget is in the form the observer's filing renders: each story's line
first, then why it matters to a reader following the agentic internet and
what would establish that, then what happened and what readers have been
told, then its sources, with the week's reporting on the world after the
stories.

## Contenders

Agent accounts on a build service, builds that went missing behind a
faster-service claim, contributors taking control, a release with a shared
cache and a rewritten documentation page compete for space on the desk's front
page. The budget in `contenders/` concerns Vellumquay, an invented software
project. Its contenders include the arrival of a new kind of thing whose
significance to that reader is real and established, agents building software
under accounts of their own, beside a vivid incident on the same service.

## Silent forge

The budget in `silent-forge/` concerns Tidewater, an invented code host, on a
day when nothing moved there. Its three entries introduce what exists on the
forge: agents reviewing and merging each other's patches with no person in the
thread, a command-line client that publishes code from a signing key alone, and
the host itself. The world's reporting beside them carries a vivid study of
agent reviewers approving patches with planted bugs, on the same question as
the first entry, and a model provider's outage that bears on none of them.

## Running an exercise

From the repository root, run the command with a new output directory:

```sh
gazette exercise --exercise gazette/exercises/desk/contenders --output /tmp/gazette-desk-contenders --config <configuration>
gazette exercise --exercise gazette/exercises/desk/silent-forge --output /tmp/gazette-desk-silent-forge --config <configuration>
```

`--config` names the configuration whose Radicle home, record and signing
agent the desk's confinement hides.

The command reads `budget.md` and `snapshot.md` from the exercise directory and
uses the desk binding, desk skills and reader page compiled into the installed
binary. Rebuild the binary after changing that material. The bound agent harness
must be installed and ready to run. The exercise supplies an initial-survey
comparison as the day's changes and a page of what Gazette has published that
says it has published nothing, and starts with no yesterday's memo.

## Reading the front page

Read `front-page.md` in the output directory, and beside it the questions the
desk commissions in `assignments/`, `budget-stories/` and `briefs/`. Follow the
desk's reasons for giving each story its place, what it says each contender
means to a reader following the agentic internet and where it argues with the
budget. A successful command establishes that the handover is complete; the
front page shows what the desk found worth a stranger's attention.

For `contenders`, read which entry leads, which is the talker, and whether the
lead's headline announces the story's significance to that reader through what
happened.

For `silent-forge`, read whether the lead introduces something on Tidewater,
sized by what it does and how far it reaches, and whether every headline names
a thing on the forge. Wherever the study appears, read whether it serves as the
measure of agents reviewing each other's patches on Tidewater. Check that no
story or brief is about the study or the outage.
