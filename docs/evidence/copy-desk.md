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
merged. A reading of the first live edition with the copy desk will follow
in its own section.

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
