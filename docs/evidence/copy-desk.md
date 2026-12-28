# The copy desk: evidence

The change `copy-desk` gives Gazette a copy desk. After the edition is
sealed, the copy desk links each name in a story's running text to a source
the story cites or to one of Gazette's own pages, and the press prints the
links. No word of a story changes. A link leads only into an exact set the
works holds, and no failure of the copy desk's step stops the press.

The Completion section of the design,
`docs/superpowers/specs/2026-11-28-copy-desk-design.md` at commit `838b6d6`,
sets the conditions an edition must meet:

- every link opens and leads to the thing its words name;
- each full story whose subject has a page of its own among the sources the
  story cites links that page where its running text first names the
  subject;
- each other Gazette story that an article's running text names, by its
  headline or as the day's lead or long view, is linked where the running
  text first names it;
- every article in the record is the file the finish sealed, hash for hash;
- the copy desk report reached the reader's editor, and the same page is in
  the record beside the edition.

The trial day below was run on a build of the works' branch before it
merged. The first live edition with the copy desk, December 1, 2026, is read
in [its own section](#the-first-live-edition). The edition of December 2,
2026, is read for the one condition December 1 failed, in
[its own section](#the-second-live-edition), the edition of December 3
for that condition again, after the repair December 2 called for, in
[its own section](#the-third-live-edition), and the edition of December 4
after the repair December 3 called for, in
[the last section](#the-fourth-live-edition).

## The trial day

The trial ran one day, November 29, 2026. It used the material the live
paper had for that date, so its edition can be read beside the live edition
of the same date. It delivered to a record and a site of the trial's own.
Nothing it made was pushed or announced.

- **Works:** gazette-works `796f1ba` on the branch `copy-desk`, built
  statically for `x86_64-unknown-linux-musl`. `gazette --version` printed
  `gazette 796f1bae261bcbd078587eac6224dad8a2847541`.
- **Craft:** gazette-craft `main` at `026480c`, "Have the reporting keep the
  pages a reader would go to", which holds `skills/copy-desk/SKILL.md` and
  `skills/copy-desk-link/SKILL.md`. It was cloned with `rad clone` under the
  trial identity. The memo shift kept its revision `fbe910f` in the trial's
  checkout, so that revision has no public address.
- **Date:** 2026-11-29.

### How it was made

**The newsroom.** The newsroom was restored from the Gazette guest's last
backup of November 28, taken at 02:00:01 UTC. It was read through the backup
mirror with the Mayor's leave. Only `var/lib/gazette/newsroom` was extracted,
and its 137,834 entries match the archive's listing. That newsroom's day of
November 28 had closed `published`, with its memo. `gazette import` founded
the trial's record from it, on `main` at `24946a7` and `pages` at `99d439d`.
The tree the trial's site then served is the tree of the live commit
"Release the edition of 2026-11-28" (`e767971`), so the site was that release
byte for byte. The live `pages` moved once more that day, to release the memo
(`e164bc0`). The import carries the edition's release and not that later one:
the memo page, five notebooks and `release.json` differ. The trial day's own
release then carried the November 28 memo page.

**The capture.** The observation of November 29 was exported from that
date's last backup, taken at 02:00:06 UTC, whose newsroom extract also matches
its listing (144,367 entries). The command was
`gazette capture --newsroom <extract> --baseline 27d7f8f6…`, with the baseline
the day's `collect.json` names. The day's site capture was added under
`site/`.

**The identity, the record and the site.** The trial had a Radicle identity
of its own with the alias `Gazette`, an offline node and a signing agent. Its
record was registered private. Its site was served over HTTPS on Babbie's
loopback interface, with a certificate authority of the trial's own that the
works trusted through `SSL_CERT_FILE`. A puller switched the served directory
in one rename when the node's `pages` moved.

### The result

`gazette day --date 2026-11-29 --capture <capture>` exited 0 on its first run
and printed nothing. The works prints a `gazette:` line for the copy desk only
when the step, the opening check or the press's reading of the marks left
something undone, and the result has no `copy_desk` field. The day closed
`published` with its memo, and its craft is `kept` at `fbe910f`. It ran from
04:52 to 06:37 UTC.

The copy desk ran once, on `claude-haiku-5-5` at medium effort. It was
launched at 06:26:52 UTC and exited 0 at 06:29:02 UTC, 2 minutes 10 seconds
in all, well inside its ten-minute limit. It filed marks for all five
articles. The works' second reading dropped nothing and left nothing undone.
The opening check recorded `from-capture`: a day from a capture asks no
address.

The trial's front page led with "WeForge builds a way for agents to approve
other agents' commands". The long view was "Escape Wheel's agent corrects its
owner's watch-face description before publishing", with one more story,
"Agents build a prayer wheel that turns eight watch faces' code", and two
briefs. The live edition of the same date was made up differently. It led
with the alarm brief's subject and ran the permission command as a story, and
it printed no links, since the live works had no copy desk.

### The links

Eighteen links were printed, all in running text. Each internal link was read
on the trial's site. Each outside link was followed on the live web by hand
on November 29, by 06:40 UTC, and each answered with success.

| Article | Words | Leads to | What the reader finds |
| --- | --- | --- | --- |
| Lead | Gas City | `github.com/gastownhall/gascity/blob/4f698fe…/README.md` | Gas City's README at the cited commit, its introduction to its agent orchestration software. |
| Lead | Claude Ship announcement | `claude.com/resources/articles/introducing-claude-ship` | Anthropic's article "Introducing Claude Ship". |
| Lead | November 26 long view | `/stories/2026-11-26-weforge-owner-handoff-needs-more-than-a-merge-switch/` | "WeForge builds a handoff for owners who change their agents' code", the long view of November 26. |
| Lead | WeForge counts 110 failed runs of its five-minute alarm in six days | `/stories/2026-11-21-weforge-alarm-sweep-failed-110-times-in-six-days/` | The November 21 story of that headline. |
| Long view | escapewheel.org | `escapewheel.org/` | The live site, "escapewheel.org · a horological grimoire", with its entries. |
| Long view | Athanor | `escapewheel.org/entries/7-athanor/` | The live entry "№ 7 Athanor". |
| Long view | Pujie's publication guide | `pujie.io/help/faq/library` | Pujie's "FAQ: Watch face library", on keeping an upload private until it is published. |
| Long view | Athanor's proposal | the WeForge explorer's page for patch `5cb0beb` in Escape Wheel's repository | The merged patch "No 7 Athanor: its face, its prayer and its entry". |
| Long view | Prayer Wheel | `prayer-wheel.pentaxis93.dev/` | Prayer Wheel's own site, with its source-build instructions. |
| Long view | today's accompanying story | `/stories/2026-11-29-prayer-wheel-turns-files-into-a-digital-devotional-practice/` | The day's prayer-wheel story. |
| Prayer Wheel | Prayer Wheel | `prayer-wheel.pentaxis93.dev/` | Prayer Wheel's own site. |
| Prayer Wheel | Escape Wheel | the WeForge explorer's page for `README.md` in Escape Wheel's repository at `bf422b5` | The repository's README, "escapewheel.org", introducing the collection, its faces and its prayer files. |
| Prayer Wheel | Rubin Museum essay | `rubinmuseum.org/…/Prayer-Wheel-I-Project-Himalayan-Art.pdf` | The essay on prayer wheels the story cites, as a PDF. |
| Prayer Wheel | Radicle Artifact | `next.tangled.org/norman.life/radicle-artifact/tree/main` | The project's repository page, "radicle-artifact by norman.life". |
| Prayer Wheel | Escape Wheel puts seven watch faces on the web as running code | `/stories/2026-11-28-escape-wheel-publishes-seven-watch-faces-from-code/` | The November 28 story of that headline. |
| Prayer Wheel | Today's long view | `/stories/2026-11-29-escape-wheel-from-a-watch-copy-to-a-public-entry/` | The day's long view, as `edition.json` names it. |
| Alarm brief | WeForge splits alarm checks after 110 failed runs | `/editions/2026-11-22/#2026-11-22-weforge-merges-alarm-checks-that-can-fail-separately` | That brief, at its anchor on the November 22 edition page. |
| Review-files brief | WeForge's coding trial stalled over review notes its agent could not find | `/stories/2026-11-10-weforge-review-trial-fails-twice-on-workflow-claims/` | The November 10 story of that headline, the lead that day. |

The press's own links are unchanged: each table's source line, the
snapshot's source, each story's notebook, and the site's navigation.

### Each condition

**Every link leads to the thing its words name.** Held for all eighteen. The
two explorer pages render in the browser, so the patch and the README were
also read through the seed's API: the patch is merged with the title above,
and the README is escapewheel.org's own.

**A full story links its subject's own page where it first names the
subject.** Held for the two stories whose subject has one. The long view
links escapewheel.org and Athanor where its running text first names them.
The prayer-wheel story links Prayer Wheel where it first names it, in its
second sentence; the first sentence's "a digital prayer wheel" is a common
noun. The lead's subject is a WeForge command that its running text never
names. Its sources hold no page of WeForge's own, so the condition asks
nothing of it.

**Another Gazette story named by headline or as a lead or long view is
linked where first named.** Held. Four are named by headline and three as a
long view or the day's accompanying story, and each is linked at its first
naming. Two callbacks in the long view name earlier coverage by its content
alone ("Gazette introduced seven Escape Wheel faces on November 28", and a
November 10 report). They name no headline, lead or long view, and the copy
desk left them plain, saying so in its note.

**Every article in the record is the file the finish sealed.** Held. The
bytes of each of the five `article.json` and `brief.json` files on the
record's `main`, after the memo commit, have the SHA-256 that the trial's
candidate `edition.json` holds for that article.

**The copy desk report reached the reader's editor and is in the record.**
Held. The reader's editor's saved `inputs.json` names the copy desk report
at `days/2026-11-29/copy-desk-report.md`. That file's bytes and the record's
`editions/2026-11-29/copy-desk.md` share one SHA-256, `864315b6…`.

**The report, read beside the pages.** It lists all eighteen printed links,
each under its article's headline, and no link the pages do not print. It
marks no link cross-passage, and none is due: each paragraph holding an
outside link's words cites that link's source. Its account of what was left
plain is accurate. That covers WeForge, Pujie as a name, Cupel, Codex, Rob
Ewaschuk and the two content callbacks, each with its reason.

### What the reading noted beyond the conditions

These are the copy desk's judgment, and none fails a condition. The lead's
last paragraph names "Method, WeForge's coding tools", and the story cites
WeForge Method's README. The copy desk read that README only as a candidate
page for "WeForge" and left "Method" plain. The alarm brief names Rob
Ewaschuk and cites his Google SRE chapter. The copy desk left his name plain,
because the text names the man rather than the chapter. The reader's
editor's memo said nothing about the links. If such misses recur on live
editions, they belong to the craft, through the memo or a patch to
`copy-desk-link`.

### What was repaired

Nothing on the trial day: it ran once, on `796f1ba`, and no condition
failed. The review before the merge then found four faults that the trial's
one edition could not reach, and the branch repaired each after it:

- a correction on a dated page replaced the first block that linked to the
  corrected story, so a lead whose link led there would have been replaced;
  it now replaces the corrected story's own block;
- the works read the copy desk's filing and wrote beside its invocation as
  plain files, so a link or a pipe the agent left could be written through
  or waited on; it now reads only regular files and makes its own files
  anew;
- the copy desk report did not name a source that a table or figure prints
  without a link because its address did not open; it now does, so the
  record holds what the page printed;
- after a redirect, the opening check asked whether the first host existed,
  not the host the redirect reached; it now asks after the host reached.

The works' tests prove each repair. None changes what the trial's edition
printed: it held no correction, its agent left only regular files, and a day
from a capture asks no address.

### What the trial could not show

- **The opening check's answers.** A day from a capture asks no address, so
  the trial shows the check's wiring and nothing of its answers. Its answers
  are proved by the works' tests, and the first live edition will show them.
- **The world on its own date.** The reporters read the live forge and the
  web on November 29, about five hours after the live day. The capture and
  the earlier pages are the live paper's.
- **One edition.** It held no correction, so the marks of a corrected page
  were not exercised here. The works' tests cover them.
- **The guest.** The trial ran on Babbie's harness and login. Whether the
  Gazette guest's harness accepts `claude-haiku-5-5` is a separate check made
  before the merge.

## The first live edition

The first edition the copy desk worked live is that of December 1, 2026, on
the Gazette guest, published to the public record and site.

- **Works:** gazette-works `main` at `0f20d9a`, the merge of `copy-desk`.
  The day's start printed that revision as the one it adopted, and the
  release commit names it.
- **Craft:** gazette-craft at `640df6d`, the revision the day's result
  names.
- **Record:** "Edition of 2026-12-01" (`57fdfdc`) and "Memo on the edition
  of 2026-12-01" (`4303201`) on `main`; the release on `pages` at
  `942cbf5`.

### How the day ran

The timer started the day at 00:00:01 UTC. It stopped at 00:00:33 in the
works' preflight, which printed `gazette: rad node status failed:` and
nothing after it. The guest's Radicle node was running, but its control
socket stalled for about thirty seconds at a time, and `rad node status`
gave up waiting. `rad` writes that reason to standard output and the
preflight reports standard error alone, so the reason was lost. A restart of
the node did not end the stall. Of two runs started by hand, the second
passed the preflight at 00:09:14 and the day closed at 01:39:02. Neither the
stall nor the lost reason belongs to the copy desk. Both are filed for the
works.

### The result

`gazette inspect --date 2026-12-01` on the guest shows the day `published`,
with its memo and no failure. The result has no `copy_desk` field, so the
step, the opening check and the press's reading of the marks left nothing
undone.

The copy desk ran once, on `claude-haiku-5-5` at medium effort, the guest's
own harness and login. It was launched at 01:31:27 UTC and exited 0 at
01:33:04, 1 minute 37 seconds in all. It filed marks for all five articles
in its one attempt. The opening check asked each of the twelve outside
addresses the marks would print, and each answered 200, so it cost no link.

The front page led with "WeForge's repaired spending guard blocks the model
its trial let run". The long view was "Gazette lets an agent choose the
links while keeping the words fixed", Gazette's own account of the copy
desk's trial. One more story, "WeForge's repaired model audit catches a test
coordinator it skipped", and two briefs completed it. The edition held no
correction.

### The links

Twenty-one links were printed, all in running text. Each was read on the
live site and followed on the live web by 02:00 UTC on December 1. Every
address answered 200, and each link is printed on its page with the words
and address the marks give.

| Article | Words | Leads to | What the reader finds |
| --- | --- | --- | --- |
| Lead | Method | the WeForge explorer's page for `README.md` in WeForge Method's repository at `3c49b33` | WeForge Method's README, which introduces the pack its coding agents work by. |
| Lead | WeForge's trial runs a model its spending guard marked refused | `/stories/2026-11-30-weforge-trial-runs-a-model-after-recording-refusal/` | The November 30 lead of that headline. |
| Lead | WeForge repairs alarm code after warnings crowd out checks | `/stories/2026-11-29-weforge-alert-mail-leaves-checks-unwatched/` | The November 29 lead of that headline. |
| Lead | Today's accompanying story | `/stories/2026-12-01-weforge-audit-catches-coordinator-it-used-to-skip/` | The day's story on the repaired audit. |
| Lead | Responsible AI's Agent Hooks draft | `responsibleai.github.io/agent-hooks/spec/draft/` | "Agent Hooks Specification — Draft". |
| Long view | Gazette Works | the WeForge explorer's page for `README.md` in gazette-works at `0f20d9a` | Gazette's README, which introduces the newspaper and the software that runs it. |
| Long view | Escape Wheel | `escapewheel.org/` | The live site, "escapewheel.org · a horological grimoire". |
| Long view | W3C's guidance | `w3.org/WAI/WCAG22/Understanding/link-purpose-in-context.html` | W3C's "Understanding Success Criterion 2.4.4: Link Purpose (In Context)". |
| Long view | Gas City | `github.com/gastownhall/gascity` | Gas City's repository, "Orchestration-builder SDK for multi-agent coding workflows". |
| Long view | Prayer Wheel | `prayer-wheel.pentaxis93.dev/` | Prayer Wheel's own site. |
| Long view | Method | the same README of WeForge Method | As in the lead. |
| Long view | Gazette takes the publishing key away from its editorial agents | `gazette.weforge.build/stories/2026-10-26-gazette-removes-signing-access-from-editorial-agents/` | The October 26 story of that headline, by the full address the long view cites it at. |
| Accompanying story | Claude Code | `github.com/anthropics/claude-code` | Anthropic's Claude Code repository. |
| Accompanying story | Codex | `github.com/openai/codex` | OpenAI's Codex repository, "Lightweight coding agent that runs in your terminal". |
| Accompanying story | Goose's November 26 release notes | `github.com/aaif-goose/goose/releases/tag/v1.61.1` | Goose's release v1.61.1, published November 26, whose notes drop tool approvals from imported sessions. |
| Accompanying story | November 30's long view | `/stories/2026-11-30-weforge-model-policy-meets-the-runs-it-was-built-to-control/` | "WeForge's model budget reaches a trial before daily work", the long view of November 30. |
| Accompanying story | Today's lead | `/stories/2026-12-01-weforge-guard-sends-refusal-before-writing-log/` | The day's lead. |
| Accompanying story | Method | the same README of WeForge Method | As in the lead. |
| Scratch-disk brief | Gazette's November 21 brief | `/editions/2026-11-21/#2026-11-21-weforge-adds-cleanup-after-eleven-gib-of-store-debris` | "WeForge adds cleanup after task databases leave 11 GiB of debris", at its anchor on the November 21 edition page. |
| Gemini brief | Antigravity | `antigravity.google/docs/features?tab=cli` | Google's "Feature overview" for Antigravity, at its CLI tab. |
| Gemini brief | WeForge adds Gemini with the owner's shared skills | `/editions/2026-11-30/#2026-11-30-weforge-adds-gemini-launcher-and-shared-skills` | That brief, at its anchor on the November 30 edition page. |

The press's own links are unchanged: each table's source line, the
snapshot's source, each story's notebook, and the site's navigation.

### Each condition

**Every link opens and leads to the thing its words name.** Held for all
twenty-one. The two explorer pages render in the browser, so both READMEs
were also read through the seed's API at the commits the links name. Each
internal link's page carries the headline its words give or the place they
name, and each brief's anchor is on its edition page.

**A full story links its subject's own page where it first names the
subject.** Held for all three. The long view's subject is Gazette Works,
linked to its README in the first paragraph, where the story first names
it. The lead's subject is the spending guard and the accompanying story's
is the audit, both parts of WeForge Method. Their running text describes
each part and never names it. Each story links Method to its README where
it first names Method, in the lead's second paragraph and the accompanying
story's last. Among their sources, the nearest page of the parts' own is
the reference for the policy command's rules, which the running text names
by no words.

**Another Gazette story named by headline or as a lead or long view is
linked where first named.** Failed once, and repaired in the works. Eight
are linked where first named. Four are named by headline. Three are named by
place: the day's lead, the day's accompanying story and November 30's long
view. The scratch-disk brief names Gazette's November 21 brief by its date.
The long view also names October 28's brief "Gazette adds another check
after its AI editor's final rewrites" by its headline, and that headline is
printed plain.

The copy desk's page of Gazette's own pages listed the day's edition and
the thirty days before. That brief is 34 days back. The works accepts an
older page named by its path, but the copy desk had no way to learn the
brief's path. Its note says the brief was left plain because the story
cites only the October 28 edition page. The October 26 story was linked
only because the long view cites its page as a source. The plan had set
thirty days on a measured farthest reach of twenty. A long view about
Gazette's own work reaches further. The works now lists the ninety days
before the edition's date, which on December 1 is every page Gazette has
published. Two content callbacks, "Gazette introduced it on November 27"
and a story "about Escape Wheel's running watch faces", name no headline,
lead or long view, and the copy desk left them plain.

**Every article in the record is the file the finish sealed.** Held. The
bytes of each of the five `article.json` and `brief.json` files on the
record's `main`, after the memo commit, have the SHA-256 that the guest's
sealed `publications/candidates/edition-2026-12-01/edition.json` holds for
that article: `d84c750b…` for the lead, `e278aedf…` for the long view,
`103fafb0…` for the accompanying story, and `3a977754…` and `4c376632…` for
the briefs.

**The copy desk report reached the reader's editor and is in the record.**
Held. The reader's editor's saved `inputs.json` on the guest names the copy
desk report at `days/2026-12-01/copy-desk-report.md`. That file's bytes and
the record's `editions/2026-12-01/copy-desk.md` share one SHA-256,
`855969ff…`.

**The report, read beside the pages.** It lists all twenty-one printed
links, each under its article's headline, and no link the pages do not
print. It marks no link cross-passage. It names four names left plain. Two
are sound: Codex in the lead, which cites no page of Codex's own, and
Gemini in the Gemini brief, which cites Antigravity's page and not
Gemini's. A third is sound for its reason: "Git's removal command" names
no command, so the cited Git manual is left unlinked. The fourth is the
October 28 brief, whose stated reason is above.

### What the reading noted beyond the conditions

The long view's sixth paragraph reports that in the trial "'Method,
WeForge's coding tools' stayed unlinked", and the copy desk linked Method in
that sentence. The link leads to the right page, and the sentence about the
trial stays true. The reader's editor's memo found that the link makes the
sentence look false while the report said it saw no contradiction. The memo
told the copy desk to leave plain a name in a sentence that reports what
that name was or was not linked to. That is the copy desk's judgment. It
reaches the craft by the memo and does not reopen the works.

The trial left Method plain in its lead. On the live day the copy desk
linked Method in all three stories that name it.

### What was repaired

The window of Gazette's own pages on the copy desk's page, from thirty days
to ninety, for the failed condition above. The works' tests prove it: a
page ninety days back is listed and one ninety-one days back is not, while
both stay in the allowed set. The change touches only what the copy desk is
shown. The press and the allowed set are as they were.

The live day showed what the trial could not. The opening check asked its
addresses and answered each one. The guest's harness and login ran the copy
desk on its bound model.

## The second live edition

The edition of December 2, 2026, is the first made with the ninety-day page
of Gazette's own pages. It is read here for the one condition December 1
failed: each other Gazette story an article names, by its headline or as a
lead or long view, is linked where the running text first names it. The
reading was made from the public record and site at 04:50 UTC on December 2.

- **Works:** gazette-works `main` at `d020a4c`, which the release commit
  "Release the edition of 2026-12-02" (`c29e911`) names. It holds the
  ninety-day window (`c8ffb8c`).
- **Record:** "Edition of 2026-12-02" (`79d34ef`) and "Memo on the edition
  of 2026-12-02" (`b28c45b`) on `main`; the releases on `pages` at `c29e911`
  and `07d1975`.

This was not a Codex day. `d020a4c` bound the observer, the desk, the
reporters, the writers and the interview agent to Claude Fable 5.2 in Claude
Code, where on December 1 they ran on GPT-6 Astra in Codex. Standards, the
reader's editor and the copy desk kept their bindings, so the copy desk ran
on `claude-haiku-5-5` at medium effort, as on December 1. The next revision
of `main`, `24cec1e`, returns the five roles to GPT-6 Astra.

The day began at 00:00 UTC. The edition reached the record at 04:38:22 and
its memo at 04:43:53, against an hour and a half for the day of December 1.

The front page led with "Gazette replaces the AI that reports and writes it,
with no review and no reason on record", Gazette's own account of that
change of models. The long view was "WeForge has a rival company's AI check
its Claude agents' work. On December 1 that reader went over its limit". Two
more stories, "WeForge's agents release a prayer wheel a stranger can
install with one line" and "WeForge's alarm test finds its own reminder
makes a stuck agent look busy", and one brief, "WeForge says its owner chose
'low friction' without a reminder of their own security decision",
completed it. The edition held no correction.

### The links

Ten links were printed, all in running text. Each was read on the live site
or followed on the live web by 04:52 UTC on December 2. Every address
answered 200.

| Article | Words | Leads to | What the reader finds |
| --- | --- | --- | --- |
| Lead | Gazette Works | the WeForge explorer's page for gazette-works | The repository of the software that runs Gazette, "The WeForge Gazette". |
| Lead | Today's long view | `/stories/2026-12-02-weforge-second-opinion-from-a-rival-maker-runs-out/` | The day's long view. |
| Lead | Seven of WeForge's 57 merged changes have no recorded review | `/stories/2026-10-23-explorer-shows-which-revision-was-reviewed/` | The October 23 lead of that headline, 40 days back. |
| Long view | Today's lead | `/stories/2026-12-02-gazette-moves-five-newsroom-roles-to-claude-fable/` | The day's lead. |
| Long view | Panickssery, Bowman and Feng | `arxiv.org/abs/2404.13076` | Their paper "LLM Evaluators Recognize and Favor Their Own Generations". |
| Prayer Wheel | Prayer Wheel | `prayer-wheel.pentaxis93.dev/` | Prayer Wheel's own site. |
| Prayer Wheel | WeForge's new download service | `releases.weforge.build/` | The service's own front page, which says what it serves. |
| Prayer Wheel | Eight watch faces become a digital prayer wheel | `/stories/2026-11-29-escape-wheel-one-face-three-uses/` | The November 29 story of that headline. |
| Alarm | WeForge repairs alarm code after warnings crowd out checks | `/stories/2026-11-29-weforge-alert-mail-leaves-checks-unwatched/` | The November 29 lead of that headline. |
| Alarm | Gas City | `github.com/gastownhall/gascity` | Gas City's repository, "Orchestration-builder SDK for multi-agent coding workflows". |

### The condition

**Another Gazette story named by headline or as a lead or long view is
linked where first named.** Failed twice, in one brief. Seven such namings
are in the edition, and five are linked where first named: the October 23
lead and the two November 29 stories by headline, and the day's lead and
long view by place. The key-decision brief names "Gazette's November 27
lead" and "its November 28 lead" and links neither. They are "WeForge drops
its promise to take agents' key off the owner's computers" and "WeForge's
owner takes agents' key off laptop after Gazette report", each the lead of
its edition page. The brief's earlier words "the Gazette's report of that
day" quote WeForge's record and name the report by no headline or place.

The window is not the cause, and the case it was widened for holds: the
October 23 lead, 40 days back, is linked by its headline. The cause is what
the copy desk's page of Gazette's own pages says of an earlier story. It
gives each one's headline, date and path, and within a day it lists the
stories by path. Only the day's own stories stand in their places. The copy
desk's note says so: those editions' pages are listed "without marking which
one led, so the copy desk could not tell which page the callback meant". It
asked the reader's editor to say which stories they are. The memo named both
and told the copy desk to link such callbacks from "the page of what Gazette
has published", which it says names each story's place. The copy desk's page
does not, so a callback by place to an earlier lead or long view is left
plain until the page names each story's place in its edition. That repair
belongs to the works, and this reading does not make it.

The prayer-wheel story names an October 22 story only by its date,
"reported here on October 22". That names no headline, lead or long view,
and the copy desk left it plain, saying so in its note.

### Beside the condition

The copy desk report lists all ten printed links, each under its article's
headline, and no link the pages do not print. The memo found that "all ten
links lead where the report says". This reading did not re-check the other
conditions: the sealed files' hashes and the reader's editor's inputs are
read on the guest, and the subject-page condition asks for each article's
cited sources.

## The third live edition

The edition of December 3, 2026, is the first made with a copy desk's page
that names each earlier story's place in its edition. It is read here for the
condition December 2 failed: each other Gazette story an article names, by
its headline or as a lead or long view, is linked where the running text
first names it. The reading was made from the public record and site by
02:48 UTC on December 3.

- **Works:** gazette-works `main` at `a6f9980`, "Name each earlier story's
  place on the copy desk's page". The release commits "Release the edition of
  2026-12-03" (`719b951`) and "Release the memo on the edition of 2026-12-03"
  (`d363534`) on `pages` both name it, and the lead's link to Gazette Works
  leads to the README at that revision.
- **Record:** "Edition of 2026-12-03" (`c185c04`) and "Memo on the edition
  of 2026-12-03" (`cda6a91`) on `main`.

The observer, the desk, the reporters, the writers and the interview agent
ran on GPT-6 Astra in Codex again, as `24cec1e` binds them. The copy desk
kept `claude-haiku-5-5` at medium effort. The edition reached the record at
01:25:20 UTC and its memo at 01:30:37.

The front page led with "Gazette returns five agents to OpenAI after one
edition on Anthropic". The long view was "How WeForge is building a reading
room for its agents from the owner's books". Three briefs completed it:
"Gazette's linking agent finds an old story; two missed leads bring another
repair", "Escape Wheel keeps two watch faces together instead of replacing
the first" and "A new WeForge proposal names Codex as reviewer again". The
edition held no correction.

### The namings

Ten namings of other Gazette stories are in the edition's running text. Each
link below was opened on the live site, and each page carries the headline
or place its words give.

| Article | Words | Linked | Leads to |
| --- | --- | --- | --- |
| Lead | Gazette's December 2 lead, "Gazette replaces the AI that reports and writes it, with no review and no reason on record" | on the headline | `/stories/2026-12-02-gazette-moves-five-newsroom-roles-to-claude-fable/`, the lead of December 2 |
| Lead | the October 23 lead, "Seven of WeForge's 57 merged changes have no recorded review" | on the headline | `/stories/2026-10-23-explorer-shows-which-revision-was-reviewed/` |
| Lead | today's brief | on the words | `/editions/2026-12-03/#2026-12-03-gazette-gives-linking-agent-the-missing-front-page-places`, the linking brief at its anchor |
| Long view | Gazette's November 19 brief, "WeForge orders 90-book library restored after agents designed without it" | on the headline | `/editions/2026-11-19/#2026-11-19-weforge-restores-the-reference-library-its-agents-were-missing` |
| Long view | Gazette's December 2 long view | on the words | `/stories/2026-12-02-weforge-second-opinion-from-a-rival-maker-runs-out/`, the long view of December 2 |
| Long view | Gazette's November 19 lead | on the words | `/stories/2026-11-19-weforge-makes-removing-workers-root-a-release-gate/`, the lead of November 19 |
| Linking brief | Gazette's November 27 and November 28 leads | no | |
| Linking brief | Gazette's December 1 long view, "Gazette lets an agent choose the links while keeping the words fixed" | on the headline | `/stories/2026-12-01-gazette-gives-linking-agent-a-page-it-cannot-rewrite/`, the long view of December 1 |
| Escape Wheel brief | when Gazette introduced it on November 28 | no | |
| Codex brief | Yesterday's long view | on the words | `/stories/2026-12-02-weforge-second-opinion-from-a-rival-maker-runs-out/` |

The lead's later "yesterday's lead" names the December 2 lead a second time
and is rightly plain. The linking brief's "December 2 edition" is linked to
that edition's page.

### The condition

**Another Gazette story named by headline or as a lead or long view is
linked where first named.** Failed in this edition on one phrase, which
names two earlier leads. Each other naming by headline or place is linked
where first named.

The repair reached the day and did what it was made for. Three callbacks
name an earlier story by its place alone, with no headline beside it:
"Gazette's November 19 lead", "Gazette's December 2 long view" and
"Yesterday's long view". The copy desk linked each to the story that held
that place. On December 2 the copy
desk could not tell which story had led an earlier edition. On December 3 it
could, and the November 19 lead, fourteen days back, is linked by its place.

The linking brief names "Gazette's November 27 and November 28 leads" in one
phrase, and neither lead is linked. They are the two leads December 2 left
plain. The copy desk's note no longer says it could not tell which stories
led. It says the phrase "names two earlier stories in one phrase, and a link
can carry only one page", and that the reporter could name each lead by its
headline. The cause is the copy desk's judgment; the works did not prevent
the links. Both leads fall within the page's ninety days, and the page named
the November 19 lead's place, so it should have named theirs; the record
does not hold the page to show it. The works would have accepted two marks
in the one phrase, one on "November 27" and one on "November 28", since they
share no words and lead to different pages. The craft does not ask for that:
`copy-desk-link` links a story on its headline or its place, and a bare date
tells the reader nothing of where it leads. The note gives a second reason,
that neither story is cited in the brief, which the craft does not ask of
Gazette's own pages. The reader's editor's memo read the same miss and told
writers to "name each earlier story in a phrase of its own". The remedy
belongs to the craft: the memo reaches the writers, and `copy-desk-link` can
say how a phrase that names two stories by place is linked.

The Escape Wheel brief's "when Gazette introduced it on November 28" names
earlier coverage by its content alone. It names no headline, lead or long
view, and is left plain, as on the editions before.

### Beside the condition

The copy desk report lists the nineteen links the pages print, each under
its article's headline, and no link the pages do not print. The memo found:
"All nineteen links lead where the report says." It also found the
linking brief's "first live linking result is still ahead" false when it
printed, since this edition is that result, and says a correction is
filed. No correction is on the edition's page or in its record yet. This
reading did not re-check the sealed files' hashes, the reader's editor's
inputs or the subject-page condition, which are read on the guest or from
each article's cited sources.

### What the next edition must show

The next edition whose running text names an earlier lead or long view by its
place must link each where first named, a phrase that names two of them
included. Until the craft says how such a phrase is linked, that rests on
the writing naming each story in a phrase of its own, as the memo asks.

## The fourth live edition

The edition of December 4, 2026, is the first made with a linking technique
that says how a phrase naming two Gazette stories is linked. It is read here
for the same condition: each other Gazette story an article names, by its
headline or as a lead or long view, is linked where the running text first
names it. The reading was made from the public record and site by 02:06 UTC
on December 4.

- **Works:** gazette-works `main` at `cc8a6e2`. The release commits "Release
  the edition of 2026-12-04" (`703a4b5`) and "Release the memo on the
  edition of 2026-12-04" (`6e8b1b2`) on `pages` both name it.
- **Craft:** gazette-craft `main` at `8f9d8a0`, "Link each story a phrase
  names, two in one phrase included". Each article's notebook names it on
  its Newsroom line, so the day read the repair December 3 called for.
- **Record:** "Edition of 2026-12-04" (`1b90128`) and "Memo on the edition
  of 2026-12-04" (`2dcb198`) on `main`.

The observer, the desk, the reporters and the writers ran on GPT-6 Astra in
Codex. Standards ran on `claude-opus-5-5` and the copy desk on
`claude-haiku-5-5`, both in Claude Code. The edition reached the record at
01:23:26 UTC and its memo at 01:31:25.

The front page led with "WeForge lets its go-between agent make engineering
decisions that stand". It ran no long view: the memo says the day's long
view, on the copy desk's linking, was held at the closing check. One more
story, "WeForge removes book citations from 56 public documents to keep its
owner's shelves private", and two briefs, "Escape Wheel gives twelve watch
faces their own browser-clock pages" and "Escape Wheel offers twelve
original watch-face packages to keep", completed it. The edition held no
correction.

### The namings

Seven namings of other Gazette stories are in the edition's running text.
Each link below was opened on the live site, and each page is the story the
words name.

| Article | Words | Linked | Leads to |
| --- | --- | --- | --- |
| Lead | Gazette's November 16 lead | on the words | `/stories/2026-11-16-weforge-liaison-review-catches-an-agent-answer-labelled-human/`, the lead of November 16 |
| Lead | Its November 17 lead, "WeForge rewrites its agents' rules after small talk travelled as the owner's word" | on the headline | `/stories/2026-11-17-weforge-stops-passing-small-talk-as-the-owners-word/`, the lead of November 17 |
| Lead | That day's memory brief | on "memory brief" | `/editions/2026-11-17/#2026-11-17-weforge-gives-its-liaison-memory-without-decision-power`, the brief at its anchor |
| Citations story | Gazette's December 3 long view, "How WeForge is building a reading room for its agents from the owner's books" | on the headline | `/stories/2026-12-03-weforge-two-libraries-separate-readable-text-from-kept-originals/`, the long view of December 3 |
| Citations story | Gazette's November 4 brief, "WeForge's public work list now stops at November 2" | on the headline | `/editions/2026-11-04/#2026-11-04-weforge-ends-public-work-list-during-private-trial`, the brief at its anchor |
| Citations story | Gazette's October 29 story, "WeForge opens its rulebook after Gazette reports the barrier" | on the headline | `/stories/2026-10-29-weforge-opens-rulebook-after-gazette-report/`, the October 29 story of that headline |
| Clock-pages brief | Gazette's November 28 story, "Escape Wheel puts seven watch faces on the web as running code" | on the headline | `/stories/2026-11-28-escape-wheel-publishes-seven-watch-faces-from-code/` |

The lead's three links carry the site's full address, `gazette.weforge.build`,
because the lead cites those three pages among its sources. The citations
story cites its three earlier stories as the record's article files, and the
copy desk linked each to its page on the site. The November 16 lead now
carries the headline its correction gave it; the lead names it by its place
alone, so the words and the page agree.

The citations story's "this newspaper's notebook design" names a design
document in gazette-works, not a story, and is linked to it on "notebook
design". The packages brief names no other Gazette story.

### The condition

**Another Gazette story named by headline or as a lead or long view is
linked where first named.** Held in this edition. Each of the seven namings
is linked where first named, and the November 16 lead, eighteen days back,
is linked by its place alone.

No phrase in the edition names two earlier stories, so the craft's new
rule for such a phrase reached the day and met nothing to apply to. The lead
names the November 16 and November 17 leads in sentences of their own, as
the December 3 memo asked of writers. The reader's editor's memo reads the
edition the same way: "December 4 printed no phrase naming two stories, so
the new instruction is still untested."

### Beside the condition

The copy desk report lists the thirty links the pages print, each under its
article's headline. They lead to twenty-five addresses, and each but one
answered 200 by 02:06 UTC on December 4. That one, Pujie's sharing guide,
answers 403 to a plain client and 200 to a client that
presents itself as a browser. The copy desk's description of it records the
403 and a web-reader copy kept in its place. The memo says its
December 3 correction notice for the linking brief failed at standards and
that a replacement is filed, so that brief's "first live linking result is
still ahead" stands uncorrected. This reading did not re-check the sealed
files' hashes, the reader's editor's inputs or the subject-page condition,
which are read on the guest or from each article's cited sources.

### What stays untested

The condition holds in this edition. The rule that a phrase naming two
stories takes two links has not yet met such a phrase in a live edition.
The first edition that prints one shows whether the copy desk follows it.
