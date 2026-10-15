# Worked examples from great journalism

## Intent

Every Gazette role learns its job from its skills, and each skill describes
a decision: what leads, what the headline promises, what the first sentence
carries, what shrinks to a brief, what a fact rests on. The skills
illustrate those decisions with hypothetical cases and, in a few places,
with real ones: Woodhull's launch-night judgment, Neuharth's Malaga
headline, the memo that said "Too much prose, not enough facts". This change
gives every skill that makes such a decision one or two more real cases,
written into the skill at the point where it decides: a story from the
record of journalism in which someone made the same decision well, told in
a paragraph that says what the journalist had, what they put first, what a
stranger got from it, and what the same move looks like on Gazette's beat.

Most of the stories are modest. A free browser reaches version 1.0. A
version-control tool appears at 0.04. An encyclopedia's servers fail for a
day. A kernel release is counted by author. That is the size of Gazette's
news on most days, and the examples show it told well at that size.

## Why

A reporter learns the trade by reading the paper. The craft a skill can
state in prose (lead with the discovery, keep the promise of the headline,
cut what delays the news) becomes usable judgment when the reader of the
skill sees it done. The skills already work this way where they quote
Prichard: the Malaga paragraph in `write-the-front-page` teaches the turn
from a death toll to a miracle better than any rule about headlines could.

An example teaches by analogy, and analogy copies what it sees. The output
follows the examples' majority and the most recent example, an example that
is too narrow is applied rigidly, and an ambiguous one teaches the wrong
lesson (Lipenkova, *The Art of AI Product Development*, §6.2 and §A.6.5).
Two or three demonstrations per task, with the reasoning shown where the
task requires judgment, give the best results (Shahani, *Building Reliable
AI Systems*, §2.7.2 and §2.7.3). Three consequences follow for the design.

The examples show the move done well, and only that. A role that reads a
failed version beside the good one has read the failed version, and will
reproduce its rhythm as readily as the good one's.

The examples are the size of Gazette's news. A collection anchored on
disasters and once-a-decade security incidents teaches a desk to rank the
incident over the arrival, and most days the arrival is the story.

Each example reads as a paragraph of judgment, in the register the skills
already use, and not as a form. A form taught by example is the thing the
role copies: it would fill the form instead of making the decision.

## Goals

- Each of the ten skills in the table below carries one or two worked
  examples in its `SKILL.md`, at the point where it makes its decision. The
  table is the scope of the founding set; the other skills keep their
  hypothetical cases.
- Most examples show modest news told at its true size: a release, a
  milestone, a day's outage, a count.
- Each example reads as the skills already read, with the credit in the
  sentence and the judgment in the paragraph.
- Where a story's words are free to reproduce and the sentences themselves
  teach, the skill quotes them, so the role sees great prose and not only a
  description of it.
- The reader's editor goes on adding examples from Gazette's own editions
  as it revises skills. `revise-a-skill` already asks for a worked example
  with each revision; it gains a sentence saying where the reader's
  editor's examples come from (below).

## Non-goals

- Reference files beside the skills, a catalogue of story forms, a new
  writer skill, or any change to how skills are compiled, prompted or
  revised. The examples are prose in files that already exist.
- Fetching examples at run time.
- Hands-on tests or reviews. Those forms rest on the newsroom staging its
  own event; Gazette reports what happened on its beat.
- Interviews with people.

## Anti-goals

- Pastiche. A page that borrows USA Today's rhythms or The Register's puns
  without the decision behind them has failed, however lively it reads.
- An example the role must account for. No role reports which example it
  used, no shape gains a field for it, and no judgment of the result looks
  for evidence that a role read one.
- A rule without a demonstration. A note that restates the skill's rule in
  general terms has failed: it names the particular choice in the
  particular story.
- A failed draft beside the good one. An example may describe a real page
  that buried its news, as the transistor item below does, because the
  judgment of a real page is the lesson. It never shows an invented poor
  version of Gazette copy next to a better one.
- Catastrophe as the measure of news. A security incident or a disaster
  appears where its decision is the clearest case, and the collection as a
  whole is modest news.
- Invented text or invented reasons. A quotation comes from a page the
  contributor read. A journalist's reason appears only where a source
  records it, as Prichard records Woodhull's; otherwise the example says
  what is on the page and what it gave the reader.

## Constraints

- **Everything in the repository is public copy.** A story whose text is
  free to reproduce (a United States work published in 1930 or earlier, or
  a Wikinews story under the licence its page states, with attribution) can
  be quoted at the length its lesson needs. Any other story is described,
  with its headline and at most a sentence or two quoted. The credit in the
  skill names the outlet, the date, the author where the page names one,
  and the headline, as the skills already credit Prichard and Slate; the
  address where each story was read lives in this document's references,
  not in the skill's text. The contributor who writes an example has read
  the page it quotes.
- **Invent nothing.** This is the charter's floor, and it applies to the
  examples as to the paper. An example attributes a reason only to a source
  that gives it.
- **Hypothetical transfers.** The move onto Gazette's beat is a plainly
  hypothetical case in the style the skills already use ("Suppose,
  hypothetically, …"). No founding example names Gazette's own editions.
  Examples the reader's editor adds later come from Gazette's published
  work and say so.
- **A skill stays readable in one sitting**, as `revise-a-skill` already
  requires of a role's whole set. An example that does the job of a skill's
  hypothetical case replaces it; a skill carries at most three worked
  examples, real cases included.

## A worked example

The model is the paragraph the skills already use for Prichard's cases, and
this sketch of the item that announced the transistor. It is written here as
the builder would write it into `write-the-front-page`:

> On 1 July 1948 The New York Times carried the first public demonstration
> of the transistor as the last item of its radio column, "The News of
> Radio", below two new CBS summer shows, a full hour of "Waltz Time" on NBC
> and the holiday week-end's traffic reports. The item's own words had the
> story: "A device called a transistor, which has several applications in
> radio where a vacuum tube ordinarily is employed, was demonstrated for the
> first time yesterday at Bell Telephone Laboratories", in "a radio receiver,
> which contained none of the conventional tubes". A radio without tubes was
> the consequence a reader could grasp that morning, and it sat in a
> subordinate clause at the foot of the column. The knowable consequence
> belongs first. Suppose, hypothetically, a storage library's release note
> says two machines can now merge offline edits. The note describes a data
> structure; the story says what a team can now do without a server, and
> claims no more than that.

The paragraph says what the paper had, what it put where, what the reader
could have taken from it, and the same move on the beat. Its length and
order follow the story. Another example may open on the headline, or on the
figure that made the story, or on the sentence that kept the promise; the
skill's voice decides, not a form.

## Where examples go

Each example goes into the skill's `SKILL.md`, where the skill makes its
decision, replacing or joining its hypothetical case. The real cases the
skills already carry stay. The table gives the recommended story for each
skill and the move it demonstrates; the builder reads each story at its link
before writing a word of the example, may substitute an equal or stronger
case that meets the constraints, and writes the example in the skill's
voice.

| Skill | Story | The move |
| --- | --- | --- |
| desk/news-conference | USA Today, 9 November 2004, Byron Acohido, "Firefox ignites demand for alternative browser" | On the day a free browser reached 1.0, the Money cover opened on the 19-year-old who helped write it, up until 5 a.m. watching the download requests come in, and sized the contest with one figure: Explorer's 95% share since 1999. A release led the section because the desk found the person and the number in it. |
| desk/write-the-front-page | The Register, 23 March 2016, Chris Williams, "How one developer just broke Node, Babel and thousands of projects in 11 lines of JavaScript"; the 1948 transistor item, as sketched above | The headline put the disproportion in numbers a stranger feels, one developer, thousands of projects, eleven lines, and the first sentence opened on what programmers saw that morning, broken builds, before naming the package registry. A limited outage told at its true size. The transistor item is the same move missed: its consequence, a radio without tubes, sat in a subordinate clause at the foot of the column. |
| desk/assign | Wikinews, 1 May 2005, "Firefox browser reaches fifty million downloads" (public domain); Wikinews, 13 February 2006, "Wikipedia suffers outage" (CC BY 2.5) | The desk commissions the shape of a story in a sentence of plain prose, and these show two shapes. The download story is told through a public counter, to the minute ("The fifty millionth download itself came at 8:58am PST on April 29"), with what the count leaves out: upgrades. The outage is told by the clock, from the failed server at 10:00 UTC to editing back near normal at 21:45, and ends on what was still unknown. An assignment can say "tell it through the counter and what the counter misses" or "tell it by the clock" without any catalogue of forms. |
| observer/walk-the-beat | The Register, 2 January 2018, "Kernel-memory-leaking Intel processor design flaw forces Linux, Windows redesign" | The reporters found a story under embargo in records anyone could read: patches to the Linux kernel, posted for all to see with their comments redacted, and a chipmaker's message to the kernel mailing list saying it was not affected. The same records Gazette's observer reads. |
| reporter/establish-the-story | LWN.net, 21 February 2007, Jonathan Corbet, "Who wrote 2.6.20?"; Wikinews, 5 February 2005, "GNU Hurd operating system: first user program run using L4 microkernel" (CC BY 2.5) | A magazine called Linux volunteer-created. LWN counted the 4,983 changesets of one kernel release by author and employer and found at least 65% of the code came from people working for companies: a claim tested against the repository. The Hurd story reported a first program running on a new kernel, then quoted the developer's own later post on how little yet worked, so the finding was the size the record supported. |
| writer/write-tight | The New York Times, 14 October 2011, Steve Lohr, "Dennis Ritchie, Trailblazer in Digital Era, Dies at 70"; Wikinews, 27 October 2005, "First beta of Windows API 'Wine' released" (CC BY 2.5) | For a man most readers had never heard of, the first sentence named what his tools power that the reader uses, "search engines like Google and smartphones", before C or Unix. The Wine story opened on twelve years of work reaching a first beta, said in its second paragraph what the software lets a user do, and stated plainly that more work was expected while some had used it for years. |
| writer/write-a-brief | Wikinews, 13 April 2005, "Torvalds codes temporary replacement for Bitkeeper" (quoted whole under the licence its page states); The New York Times, 1 August 1901, "Telegraph Line to Dawson" (public domain, whole) | The git brief put the licensing dispute in its opening clause and the new program in the main one, named it by version and by its author's own description, and was done in three paragraphs. The 1901 brief put the news in one sentence, direct telegraph between Ottawa and Dawson City tomorrow, then the line's sections and their miles, 1,754 in all. |
| writer/use-the-page | Wikinews, 27 February 2008, "Biological Encyclopedia website too popular on first day, crashes" (CC BY 2.5); LWN's tables in "Who wrote 2.6.20?" | Two figures sized a launch-day crash, 11.5 million hits in five and a half hours, and two more sized the site itself, 25 full profiles against a goal of 1.8 million species. LWN's tables of changesets by developer and by employer let a reader hold the whole count at once while the prose says what it means. |
| standards/check-the-facts | The New York Times, 16 January 1880, "Thomas A. Edison's Workshop" (public domain); Ars Technica, 29 March 2024, Dan Goodin, on the xz backdoor | Against glowing published accounts of Menlo Park, the Times printed what a visitor found: a half-dozen small buildings, one assistant testing telephones, and the answer to "How many lights have you in operation?": "Somewhere about 70 or 80". The xz headline said the backdoor "breaks" encrypted SSH connections in its first hour and "targets" them once researchers had read the code: the verb corrected to what the evidence established. |
| readers-editor/write-the-memo | The Guardian, 28 June 2017, Paul Chadwick, "Flawed reporting about WhatsApp" | The readers' editor opened with the verdict against his own paper's story, separated what it got right from what it got wrong, and named the exact failure in one sentence: "having dialled back the cause for alarm, the Guardian failed to dial back expressions of alarm". A memo that points at a passage and the choice that produced it. |

Two cases in the table describe a real page that buried its news, the 1948
transistor item and the Edison workshop's published accounts. They teach by
the judgment of a real page and are the only kind of failure an example
shows.

The real cases the skills already carry stand unless a reading of the
source they cite shows one unsupported. One is: the `news-conference`
skill's sentence that Neuharth tested interest by polling people in a hotel
bar has no support in Prichard's text as read for this change; the St.
James Encyclopedia of Popular Culture records instead that the editors
spent much of 14 September 1982 on the streets and in offices in suburban
Washington. The builder replaces the sentence with that account, credited,
or cuts it. A case whose source the builder cannot reach stands as it is.

## What the code does

Nothing. Skills remain single `SKILL.md` files, compiled, prompted and
revised as they are now. The reader's editor's revisions reach examples by
the path it already uses. A newsroom founded before this change keeps its
craft; the examples reach a newsroom through a fresh founding, which is how
every trial starts.

## What the reader's editor adds

The reader's editor grows the collection from the newsroom's own work. When
an edition gets a decision right, such as a headline that turns a commit
into two numbers a stranger feels, it may write that passage into the skill
that makes the decision, as a worked example in the same register, naming
the edition. It also sharpens the founding examples when an edition shows
one was misread. It adds no outside stories: outside journalism enters the
founding set through the repository, under the constraints above.
`revise-a-skill` says this in a sentence beside its existing call for a
worked example: an example the reader's editor adds comes from a Gazette
edition it names, and a skill carries at most three.

## Judging the result

Judge by the journalism. Run the client-arrival capture again on a fresh
newsroom, dated the day it runs so the dateline agrees with the reporting,
and publish it to gazette.weforge.build after a reset. Read the front page
as a stranger beside the edition the same capture produced before this
change. That edition, its release and its reporting stay in the earlier
trial's newsroom, which the reset does not touch.

- Does the lead's opening deliver what appeared and what it enables, and
  does the talker open on its discovery?
- Is each story told at its own size, with the figure or the person that
  makes a stranger stop where the stranger will see it?
- Does the copy state facts about the software rather than the paper's
  procedure, and is each happening told once?
- Does the page read as Gazette's own, without borrowed tics?

The reader's editor's memo on that edition is the newsroom's own verdict.
Review and merge wait on the judging day and its memo: the examples exist
to change the published page, so the patch is finished when that page has
been read. The reset and publication to gazette.weforge.build wait on the
publisher's go-ahead. The launch test continues from there as the publisher
chooses.

This change ships as its own patch stacked on the newspaper-day patch, and
the judging day replaces the remaining days of the launch test that stopped
after the client-arrival edition; that edition is the one to compare
against.

## Left to the builder

- The wording of every example, and whether it replaces or joins the
  skill's hypothetical case.
- The choice between the two stories offered for a skill, or a substitute
  that meets the constraints and demonstrates the same move.
- How much of a free story to quote: enough that the sentences teach, and
  no more than the skill can carry in one sitting.

## References

- Lipenkova, *The Art of AI Product Development* (Manning, 2025),
  `urn:isbn:9781633437050`, `The_Art_of_AI_Product_Development.epub`
  (sha256 `da5602683288cb43`): `OEBPS/Text/chapter-6.html#p46`, §6.2
  "Few-shot prompting: Learning by analogy", read in full;
  `OEBPS/Text/appendix.html#p94`, §A.6.5 "Troubleshooting common issues in
  few-shot prompts", read in full. The appendix covers majority, recency,
  over-narrow and ambiguous examples; the library holds nothing on showing a
  poor version beside a good one in a prompt, and that anti-goal is this
  design's own inference from the pattern the appendix describes.
- Shahani, *Building Reliable AI Systems* (Manning, 2026),
  `urn:isbn:9781633436732`, `Building_Reliable_AI_Systems.epub` (sha256
  `f7a4a2e0dadbfe6d`): `OEBPS/Text/chapter-2.html#p186`, §2.7.2 "Few-shot
  prompting for contextual stability", read in full, and the opening of
  §2.7.3.
- Prichard, *The Making of McPaper* (1987), pp. 6, 177, 308, for the
  Princess Grace judgment, the Malaga headline, the bomb-threat story and
  Neuharth's memos.
- Milner, "USA Today", *St. James Encyclopedia of Popular Culture*, as
  carried by Encyclopedia.com, for the editors on the streets of suburban
  Washington on 14 September 1982.
- The stories in the table, at the addresses the builder reads them from:
  USA Today on Firefox 1.0
  (web.archive.org/web/20051026011646/http://www.usatoday.com/money/industries/technology/2004-11-09-firefox-cover_x.htm);
  the transistor item, reproduced in Technics History, "The Transistor,
  Part 3: Endless Reinvention", 31 March 2018
  (technicshistory.com/2018/03/31/the-transistor-part-3-endless-reinvention/);
  The Register on left-pad
  (theregister.com/2016/03/23/npm_left_pad_chaos/) and on the Intel flaw
  (theregister.com/2018/01/02/intel_cpu_design_flaw/);
  Wikinews on fifty million Firefox downloads
  (en.wikinews.org/wiki/Firefox_browser_reaches_fifty_million_downloads),
  the Wikipedia outage (en.wikinews.org/wiki/Wikipedia_suffers_outage),
  the Hurd on L4
  (en.wikinews.org/wiki/GNU_Hurd_operating_system:_first_user_program_run_using_L4_microkernel),
  Wine's first beta
  (en.wikinews.org/wiki/First_beta_of_Windows_API_%27Wine%27_released),
  git (en.wikinews.org/wiki/Torvalds_codes_temporary_replacement_for_Bitkeeper)
  and the Encyclopedia of Life
  (en.wikinews.org/wiki/Biological_Encyclopedia_website_too_popular_on_first_day,_crashes);
  LWN, "Who wrote 2.6.20?" (lwn.net/Articles/222773/);
  The New York Times on Ritchie
  (nytimes.com/2011/10/14/technology/dennis-ritchie-programming-trailblazer-dies-at-70.html),
  "Telegraph Line to Dawson" and "Thomas A. Edison's Workshop" (both on
  Wikisource under The New York Times, 1901/08/01 and 1880/01/16);
  Ars Technica on xz
  (arstechnica.com/security/2024/03/backdoor-found-in-widely-used-linux-utility-breaks-encrypted-ssh-connections/,
  with the first-hour headline at
  web.archive.org/web/20240329190635/ of the same address);
  The Guardian's readers' editor on WhatsApp
  (theguardian.com/technology/commentisfree/2017/jun/28/flawed-reporting-about-whatsapp).
