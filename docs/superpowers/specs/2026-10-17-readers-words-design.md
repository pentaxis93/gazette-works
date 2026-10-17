# Tell it in the reader's words

## Intent

Every Gazette page is written in the words of its reader: someone who follows
the agentic internet, knows software and the people who make it, and has never
heard WeForge's or Radicle's names for the parts of the forge. That reader
reads each sentence once and finishes it knowing what happened. The facts, the
figures, the people and the limits that give a story its depth stay on the
page. What changes is the words they are told in and the order they come in:
each thing named by what it is or does, people and agents as the subjects of
the sentences that report what they did, one idea to a sentence, and the
project's own term kept beside the plain description only where the reader
will meet it again.

This design changes the reader page, one sentence of the charter, the craft of
five roles, the description of the standfirst the writer files, and how the
press prints Gazette's disclosure. The runtime is otherwise unchanged.

## Why

The record's vocabulary flows unchanged from the source to the page. The
observer reads commits, patches, guides and release notes and describes them
in their own terms. The desk commissions from that budget and hands the terms
to the writer. The reporter's hand-over names what it found as the record
names it. The writer cites a held source under every paragraph, and standards
reads each sentence against the source's words. At every step the safest word
is the record's word, so the record's word survives: the seed, the node, the
delegate, the signing identity, the registry, the patch, the contract, the
writer and the reader of a library's own interface. The page that results is
accurate and unreadable. Its sentences carry three qualifications each. Its
subjects are mechanisms, where the record names the people and the models that
acted. Its standfirst packs the story's size into a stack of nouns.

Nothing in the newsroom asks whether the reader will understand the sentence.
The reader page says the reader knows software; it says nothing about the
words the reader has never met, so a role judging a page against it finds no
fault in the forge's vocabulary. Standards asks whether each fact traces to the
record. The finish asks whether the page announces the strongest news. The
reader's editor asks whether the significance reached the page. A paragraph
written like a manual passes all three.

The masters answer this with the reader, not with a style sheet. USA Today's
writing guide, as Katharine Seelye quoted it in "Neuharth's technicolor baby"
(Columbia Journalism Review, March/April 1983), ran under the heading "Tight,
tighter, tightest": stories "must emphasize what's new and what's coming" and
"must be pointed, compelling, crammed with details"; "The stories are
uniformly short. They rarely contain more than one idea." The same guide cut
what readers already carried, "Don't prattle on for several grafs explaining
what happened at Love Canal", and Ted Iliff, the assistant world editor, said
of a cut quotation, "I'm asking the reader to trust me." The guide's rule was
written from research into who the reader was. The complement of that rule is
the one this design adds: what the reader has never met is told in words they
already have.

George Orwell's "Politics and the English Language" (1946) gives the test in
one line: "Never use a foreign phrase, a scientific word or a jargon word if
you can think of an everyday English equivalent", and before it, "What is above
all needed is to let the meaning choose the word, and not the other way
about." John Markoff's report of the first internet worm for The New York
Times News Service, "Computer Network Disrupted by 'Virus'" (3 November 1988),
shows the technique on a technical subject. Its first sentence told the news:
a nationwide Department of Defense data network "has been disrupted since
Wednesday night by a rapidly spreading 'virus' software program apparently
introduced by a computer science student's malicious experiment". Its second
said what the program did in words anyone could follow: it "reproduced itself
through the computer network, making hundreds of copies in each machine it
reached, effectively clogging systems". The explanation of the term waited for
the eighth paragraph, after the experts and the extent of the damage:
"Computer viruses are so named because they parallel in the computer world the
behavior of biological viruses. A virus is a program, or a set of instructions
to a computer, that is deliberately planted". Where a technical term had to
appear, the plain description came first and the term followed in apposition:
"the computer's master software, or operating system". A stranger read the
whole story without stopping and finished it knowing what a virus was.

Carlin Romano's "We Are Pragmatic" (Slate, 19 July 1996) records Neuharth's
rewrite of a headline on a health study: "Death Rate Drops" became "We're
Living Longer". The measure became its meaning in the reader's life. That is
the move every sentence of a Gazette page makes when it names a thing by what
it does for the reader rather than by what the project calls it.

The reference library (pentaxis93-library, 70 books) holds nothing on
journalism or on writing for a lay reader; searches of its cards and tables of
contents for journalism, newspaper, plain language, readability, jargon and
lay reader found no book. This design cites the record above.

## Goals

- The reader page says what this reader knows and what they have never met,
  so every role judges a page's words against it.
- The writer names each thing by what it is or does for the reader, tells one
  idea in a sentence, makes the people and agents who acted the subjects of
  the sentences that report what they did, and keeps a project's term beside
  the plain description only where the reader will meet the term again.
- The desk writes a headline a stranger could repeat and a standfirst that
  tells what happened and what it means, in the reader's words; the finish
  reads the page as that reader and rewrites every sentence the reader would
  stop at, keeping its facts, figures and limits.
- The reporter's hand-over gives the writer the reader's word for each thing
  the story turns on, beside the record's.
- Standards checks a plain description for whether it means what the record
  means, so a description in the reader's words passes when it is exact and
  is a finding when it says more or less than the record.
- The reader's editor records, in the first impression, the words and
  sentences where the reader stopped, traces each to the role that introduced
  it, and carries forward a description that worked.
- Gazette's disclosure appears once on every page, printed by the press, and
  an article says more only when Gazette has a particular stake in its subject.
- A story keeps its depth: every fact, figure, person and limit the reporting
  established stays on the page, told in words the reader has.

## Non-goals

- A glossary page, a hover definition or a box of terms. The sentence carries
  its own explanation.
- A copy desk. The publisher has settled that the copy desk is the role after
  this change, taking the page's form from the finish; this change gives the
  finish the reader's read of the words. The copy desk design decides what
  moves to it.
- Links from a story to earlier Gazette stories and topic pages, which follow
  the reader-knowledge change.
- A writer exercise run outside the day. The writer files through a tool
  against held sources, so an exercise needs a newsroom store; the live day
  is this change's proof.
- A measured readability score or a word list the runtime enforces. The craft
  puts the question to the role and the reader's editor judges the answer.

## Anti-goals

- Vagueness in place of a term. "A component", "a system", "a service" and
  "a record" say less than "seed". The plain description is as exact as the
  term it replaces: the server that keeps a copy of each project registered
  with it, so the project stays reachable when its maintainer's machine is
  off.
- Condescension. The reader knows software and agents; a page that explains
  Git or a code review to them wastes the minutes they gave it.
- An explainer that delays the news. The term's explanation comes in the
  sentence that needs it, after the news, as Markoff placed it.
- A house lexicon. The craft teaches the move and shows it; a fixed table of
  approved translations would be recited. The reader's editor may carry
  forward a description that worked, in the memo and in a skill's example.
- Fewer facts. A page made readable by cutting the figure, the limit or the
  person has lost its depth, which the charter and this design both keep.
- Lists of what not to do in any skill, and any reference in authored text to
  the edition, trial or page that prompted this design.

## Constraints

- The newsroom's roles are agents; nothing here introduces a human judgment.
- The charter's floor stands: invent nothing, attribute borrowed work,
  disclose Gazette's stake.
- Skills are open questions from the tradition with worked examples from real
  journalism or plainly hypothetical cases. They carry no field names, file
  formats or tool argument names, no record of past trials and no negatives.
- Typed hand-overs carry the structure. The only type that changes is the
  article's disclosure, described below.
- The reader page is the publisher's standing finding about the reader; this
  design revises it as that finding, and the reader's editor continues to
  revise it only on evidence about readers.
- One change per live test. This design is tested by one zero-history day
  before anything builds on it.
- Base: the reader-knowledge change, designed in
  `2026-10-16-reader-knowledge-design.md`, whose live day established the
  significance craft this design writes into the reader's words. The two
  changes ship to `main` together or in that order.

## The design

### The reader page

The reader page gains what the reader has and has never met. In substance:
they know Git, a pull request, a code review, a release, a key that signs a
commit, and what an agent working on a language model can do. They have never
heard WeForge's and Radicle's names for the parts of the forge: a seed, a
node, a delegate, a registry, a signing identity, a patch as the forge means
it. Each reaches them as a stranger meets a thing, by what it does. They read
each sentence once.

The page keeps its finding about what the reader follows and wants, and its
rule that what is new is new to this reader.

### The charter

The charter's sentence on the telling gains one clause: prefer events over
abstractions, consequences over mechanisms, concrete details over categories,
strong verbs over system descriptions, and the reader's words over the
project's names for its parts.

### The writer

A new skill, `say-what-it-is`, carries the technique. It puts Orwell's
question to each sentence: whether there is an everyday equivalent for the
term, and whether the meaning chose the word. It teaches the move: name the
thing by what it is or does for the reader; make the person, the model or the
project that acted the subject of the sentence that reports the act; give a
sentence one idea; put the number beside the thing it measures; and where the
reader will meet the project's term again, on the forge or in a later story,
print it once beside the plain description, as Markoff printed "the computer's
master software, or operating system". Its worked examples are Markoff's worm
story, read for where the explanation sits and how the term is introduced, and
Neuharth's "We're Living Longer", read for the measure becoming its meaning.
Its hypothetical case is an invented project whose record states a rule in its
own terms: a scheduling tool's permission rules say a "steward" whose
appointment has been withdrawn may still approve a schedule by citing the
earlier appointment. The page says that someone whose power to approve the
project's schedules was taken away can still approve them, because the rule
accepts the old appointment as proof, and prints "steward" once beside that
description if the reader will meet the word again. The test it closes on is
the tradition's read-aloud test addressed to the reader on the reader page:
read the sentence to them, and find the word they stop at.

`write-tight` keeps its work and gains one paragraph: a sentence carries one
idea, and the qualifications a claim needs, such as the version, the platform
and the status of a patch, each take a sentence of their own beside the claim
they limit rather than clauses inside it. `write-a-brief` says the brief's
one paragraph is told in the same words, since a brief has no room for a term
and its explanation both. `use-the-page` says a table's labels are the
reader's words for the things compared. The writer's shift names the new
skill among the techniques it calls on.

### The desk

`write-the-front-page` adds the test the headline meets before it runs: a
stranger could repeat it to someone else, and the words in it are theirs.
"Miracle: 327 survive, 55 die" and "We're Living Longer" already stand in the
desk's skills as the models. The standfirst tells what happened and what it
means in one sentence a stranger reads once; the doc comment on the article's
standfirst, which is the description the writer reads when filing, says so.

`commission-the-writing` opens, as now, with the story as the desk would tell
it at dinner, and names the subject by what it is to the reader. Where the
record's own term must reach the page, because the reader will meet it again,
the commission says so and gives the plain description to print beside it.

`finish` gains the reader's read of the words. After the finish has settled
what the page announces, it reads the page as the reader on the reader page,
once through, and rewrites each sentence that reader would stop at: the term
without its description, the sentence carrying three ideas, the mechanism
standing where the record names who acted, the figure apart from the thing it
measures. The rewrite keeps every fact, figure, person and limit; the finish
keeps the writer's exactness, humour and rhythm, as now. The finish is the
last hand on the words until the copy desk exists.

### The reporter

`give-the-desk-the-news` says the hand-over names each thing the story turns
on by what it does, the first time it appears, beside the record's own term,
so the writer has the reader's word and the record's word together and
standards can follow either to the source. `establish-the-story` gains the
finding the newsroom's own reader's editor reached and revised into its craft:
establish who did the work as the record names them, the models, tools and
people who wrote, reviewed or approved it, with what a signature cannot prove
stated once beside the attributed account.

### Standards

`check-the-facts` gains the check a plain description needs. A description in
the reader's words means what the record means or it does not; standards reads
the meaning against the record, and a description that is exact passes as the
record's own term would. "The server that keeps a copy of each project
registered with it" for a seed means what the record means. "The server that
runs the forge" means more.
A repair standards proposes for a description that says too much or too little
is a plainer description that is exact, since a page that returns to the
record's term has traded the reader's understanding for the newsroom's ease.
The skill's worked case is a plainly hypothetical pair of descriptions of one
recorded thing, one exact and one that reaches past the record.

### The reader's editor

`read-as-the-reader` asks the first impression to record the words and
sentences where the reader stopped, and what the reader took them to mean,
before opening the newsroom's work; then, with the budget, the commission, the
reporting and the finish open, to trace each such word to where it entered the
page. `write-the-memo` names those words to the role that introduced them,
and carries forward a description that worked, so tomorrow's writer has a
reader's word the paper has already used. A description that worked may become
a worked example in a revised skill, through `revise-a-skill` as it stands.

### The disclosure

The charter requires the paper to disclose Gazette's stake in WeForge and in
anything it covers. Today each article carries a disclosure sentence of its
writer's wording, and the press prints an article's sentence wherever it
differs from the lead's, so a front page whose three writers each worded the
same stake prints it three times and a story page prints it twice.

The press prints Gazette's standing disclosure once, in the footer of every
page: the front page, each story page, each dated edition and the archive. The
sentence is fixed text in the press, in substance "Gazette is WeForge's own
newspaper and a project on the forge it covers." The article's disclosure
becomes optional and means Gazette's particular stake in this story's subject,
beyond the standing one: a story about Gazette's own repository, its runtime
or its publication says so in that sentence, and the press prints it with the
article, once, under the body. An article with nothing particular to disclose
omits it, and the press prints only the footer's sentence. The tool
description the writer reads says what the sentence is for, and the finish's
reader's read treats a particular stake that restates the standing one as a
sentence the reader has already read, and cuts it. The corrected block of a
dated page keeps the same rule, and when the press corrects a block on a page
published before the standing sentence existed, whose footer carries a
writer's own sentence or none, it makes the standing sentence that footer's
one disclosure, so every page the press touches discloses once.

### The live test

One zero-history day from this head, dated to its UTC slot, with the site
empty, published live. It passes when the outcome is `published`, every page
prints Gazette's disclosure once, in its footer, and the lead, read by the reader's
editor in its memo and by the publisher, reads through once without a word
the reader on the reader page would stop at, with every fact, figure, person
and limit the reporting established still on the page.

## Left to the builder

- The exact wording of the reader page, the charter's clause, the standfirst's
  description, the new skill and the revised skills, which belongs to the
  skill-writing tier, with the citations below as its material.
- Where in the press the standing disclosure lives, how the dated page's
  corrected block and the brief's block carry a particular stake, and how the
  splice adds the standing sentence to a carried footer that lacks it.
- Fake-harness support so the day's tests cover an article with and without a
  particular stake.
- Whether `establish-the-story` carries the authorship finding as a paragraph
  or as its hypothetical case.

## Citations

- Katharine Seelye, "Neuharth's technicolor baby", Columbia Journalism
  Review, March/April 1983. archive.org
  `sim_columbia-journalism-review_march-april-1983_21_6`, djvu text; the
  writing-guide passage read in full: "Tight, tighter, tightest"; "must
  emphasize what's new and what's coming"; "pointed, compelling, crammed with
  details"; "The stories are uniformly short. They rarely contain more than
  one idea."; "Our readers are upscale, well-informed, and looking for a
  supplement"; the Love Canal and Phyllis Schlafly lines; Ted Iliff on
  background, attribution and "I'm asking the reader to trust me."
- George Orwell, "Politics and the English Language" (1946), the Orwell
  Foundation's text; the six rules and the paragraph introducing them read in
  full, with the passage on letting the meaning choose the word.
- John Markoff, "Computer Network Disrupted by 'Virus'", New York Times News
  Service, 3 November 1988, as reproduced in RISKS Digest volume 7 issue 70
  (catless.ncl.ac.uk/risks/7/70); read in full. The New York Times printed the
  story on 4 November 1988.
- Carlin Romano, "We Are Pragmatic", Slate, 19 July 1996: "Death Rate Drops"
  rewritten as "We're Living Longer"; already carried in `finish`.
- Peter Prichard, *The Making of McPaper* (1987), p. 6, the Malaga crash
  headline; already carried in `write-the-front-page`.
- pentaxis93-library: searched for journalism, newspaper, plain language,
  readability, jargon, lay reader and technical writing in cards and tables
  of contents; nothing covers the question.
