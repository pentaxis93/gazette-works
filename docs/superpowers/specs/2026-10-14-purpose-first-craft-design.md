# Writing to a purpose

## Intent

A Gazette page is written to what its reader will understand when they finish
it. The story meeting states that purpose when it commissions a story; the
writer begins from it and works downward to the page; every later role judges
the page against it. The newsroom reports what happens in the world of the seed
and does not stage happenings of its own. Every page gives a stranger what they
need to know about its subject.

This design changes the charter, the craft of four roles and three documents.
The runtime is unchanged.

## Why

Without a stated purpose, the roles work upward from a finding. The reporter
marks the finding the story turns on; the writer puts the finding in the
opening and selects details that make it vivid; the finishing editor moves the
passage that made it sit up to the top. Each step is faithful to the craft and
each step can carry the page further from the story the meeting chose. The
vivid instance becomes the subject. When the instance is something the newsroom
built in order to have something to observe, the page ends up about the
newsroom's own fixture, and the happening the world supplied is left in
paragraph eleven.

A purpose stated at the commission and held by the writer makes that drift
impossible rather than detectable. The writer who knows what the reader must
understand cannot build the page around a detail that does not serve it. The
editor who commissioned the understanding recognises a page that delivers a
different one.

The experiment licence has the same root. "Use an experiment to settle a
consequential question" let the newsroom make happenings when the seed offered
few. It turns the reporter into the protagonist, turns the paper into a
demonstration run by the vendor that owns it, and spends the day's reporting
hours on a scenario instead of on finding out what happened to other people.
Checking a claim is reporting: installing a released program and reading its
version, reading the commit that fixed a defect, trying what any reader could
try. Constructing a situation so that there is something to observe is not.

## Goals

- The commission states who the page is for and what they will understand at
  its end, apart from the question the reporting must answer.
- The writer works from a concept downward: purpose, then what the reader must
  come to understand in what order, then the material that achieves it. The
  concept is visible to the finishing editor.
- The newsroom reports; it does not stage. Checking what others did remains
  ordinary reporting.
- Every page orients a stranger: what the subject is, what it does, whose it
  is, in the place the story makes natural. Prior coverage changes how much,
  never whether.
- The reader's editor judges a page against the purpose its meeting stated.

## Non-goals

- Memory indexed by subject, plural beats and the scale of attention across
  many repositories. That is a separate design.
- Publishing retained captures at public addresses so readers can audit the
  evidence behind a page. That is a delivery design.
- Investigative reproduction of a disputed claim under controlled conditions.
  The editor can commission such checking when a story needs it; the craft
  need not anticipate it now.

## Anti-goals

- A checklist. No role receives a list of conditions to verify before handing
  over. The craft states the purpose and the method and trusts the role's
  judgment, as the rest of the craft does.
- A form. No typed field, box or mandatory section carries the purpose or the
  orientation. The Uncertainty footer shows what a mandatory field does to
  prose.
- Cautions. The experiment licence is removed, not replaced by a warning. A
  sentence saying what the newsroom does is enough.
- Witness marks. No authored text refers to the cycle, trial, page or date
  that prompted it.

## Constraints

- Only true examples from journalism or plainly hypothetical software
  situations outside Gazette's own undertaking appear in craft.
- The charter stays short and fixed. It gains one idea in as few words as it
  takes.
- The reader's editor can revise craft but not the charter, so the shared
  obligation lives in the charter and the method in craft.
- The runtime's hand-overs, article shape, decision objects and rules do not
  change. The meeting's account already reaches the reporter, writer and
  finishing editor; the writer's note already reaches the finishing editor.
- Craft stays readable in one sitting. Each role file stays near its current
  length; the editor's and writer's files may grow by a section and should
  lose at least as much elsewhere.
- The reference library at `~/.local/share/library` holds only software and
  infrastructure books and has nothing on newsroom craft. The craft draws on
  the journalism tradition it already cites and on sources the author
  verifies before naming.

## Decisions

### The charter carries the obligation

One passage, placed after "A newspaper is an act of selection", says that a
story is written to what its reader will understand at the end, that the
newsroom reports what happens and does not make happenings, and that every
page tells a stranger what its subject is. Three sentences at most. The rest of
the charter is unchanged.

### The editor commissions an understanding

"Give the work a direction" is regenerated. The commission carries, in prose
in `meeting.md`, two things kept apart: the understanding the page exists to
give its reader, and the question the reporting must answer to earn it. The
first names the reader as a stranger to the subject and says what they know
when they finish. The second is the reporter's work. An experiment is never
the second: when a claim needs checking, the editor says what to check and how
a reader would check it.

The worked hypothetical in "Choose the story worth the trouble" is regenerated
so that the happening belongs to the world. The witnessed recovery exercise,
in which the newsroom commissions a demonstration, becomes a happening the
subject performs and the reporter observes or reconstructs from records.

"Make the page braver and better" keeps its licence to put a stronger happening
above the fold, and adds the test the editor applies: a stronger happening
serves the understanding the meeting commissioned, or the editor names the new
understanding the page gives instead. A page that delivers a smaller
understanding than the one commissioned, however vivid, is not finished.

### The writer begins from a concept

"Choose what the reader needs" is regenerated as the writer's first act:
before selecting, state the concept in a few sentences at the head of
`note.md`. The concept names the reader, what they understand at the end, and
the order in which they come to understand it. The page is then built downward
from the concept; every passage is chosen because the concept needs it. When
the reporting has changed what the page can honestly give, the concept says so
and the note makes the case to the finishing editor, as the craft already
allows.

"Give the opening something to do" gains orientation. Somewhere the story
makes natural, a stranger learns what the subject is, what it does and whose
it is. This is a duty to the stranger, discharged in a sentence or two where
curiosity calls for it. The existing instruction to read a sentence without
the project's names stays.

The rest of the writer's craft, including the McPhee and Pavlus passages,
stands.

### The reporter reports

"Report to establish it" loses the experiment sentence. In its place one
sentence says what the reporter does to establish a claim: check it the way a
reader could, read the record, observe the attempt others make. The finding the
story turns on is the finding that gives the reader the commissioned
understanding.

### The reader's editor judges against the purpose

"Find the choice that made the difference" gains the question the meeting's
stated purpose makes available: did the page give the reader the understanding
the meeting commissioned, or a smaller one? A page that is accurate, well made
and about something other than its story is a selection failure to trace to
the role that let it happen.

### Documents

- `docs/gazette-newsroom-design.md`: "Coverage across the life of a beat"
  says that every page orients the stranger and that prior coverage sets how
  much; the paragraph introducing the meeting's commission says it states the
  understanding and the question.
- `docs/gazette-design.md`: the section "Sources, participation and
  experiments" becomes "Sources and participation" and loses the paragraph on
  planned experiment workspaces.
- `docs/roadmap.md`: the "Reproducible experiment workspaces" item goes.
- `README.md`: unchanged unless a sentence there contradicts the above.

### Authoring and check

The charter sentence is written by the implementer. All craft is authored by
the advanced tier, with the implementer repairing in low-effort rounds, as the
craft was authored before. The author receives the charter, the current role
file, this design and the instruction to regenerate whole sections rather than
patch sentences.

The change is checked before merge by rerunning the meeting and the writer on
real material from a retained delivered cycle: the saved prompt of each task
with the new charter and craft substituted for the old, the same pitches and
reporting, the same model and effort. The two reruns test the two halves of
the design separately.

The meeting rerun reads the cycle's real pitches. It passes when its account
states the reader's understanding and the reporting question apart, and the
question is one the reporter answers by checking and observing, with no staged
happening commissioned.

The writer rerun reads the cycle's retained reporting with the original
meeting account, the one that invited the drift. It passes in either of two
ways: the page, read as a stranger, is about the story the meeting chose, says
what its subject is, and uses any newsroom-made material as evidence at most;
or the concept at the head of `note.md` says that the reporting cannot deliver
the commissioned understanding and makes the case to the finishing editor. A
page built around the newsroom's own fixture fails.

When the meeting rerun assigns the same pitch the cycle ran, a third rerun
feeds its new account to the writer with the same reporting, and is read by the
same standard. A live zero-history cycle follows the merge.

## Left to the builder

- The exact words of the charter passage and of every regenerated section.
- Where in each role file the orientation and concept passages sit.
- Which journalism sources, if any, the regenerated sections cite, verified
  before they are named.
- The mechanics of substituting craft into a saved prompt for the rerun check.
