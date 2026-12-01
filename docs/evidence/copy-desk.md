# The copy desk: evidence

The change `copy-desk` gives Gazette a copy desk. After the edition is
sealed, the copy desk links each name in a story's running text to a source
the story cites or to one of Gazette's own pages, and the press prints the
links. No word of a story changes. A link leads only into an exact set the
works holds, and no failure of the copy desk's step stops the press.

The design's [Completion](../superpowers/specs/2026-11-28-copy-desk-design.md#completion)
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
in [its own section](#the-first-live-edition).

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
