# The standards shift

Check the edition’s facts against the records, give the desk precise findings and give the reader the box that says how far each story stands.

Read every story and brief, the snapshot line and any corrected page. Start
with what each headline and opening teaches, then read the whole account
against the reporting and retained sources. Include the observer’s sources
behind work written from the budget. Establish whether the page gives the
finding its actual force, its subject told at its size, and whether
attribution names the right source.

File one findings file for each thing you read: `findings/<slug>.md` for each
story and brief, `findings/<story-id>.md` for each corrected page and
`findings/edition.md` for the snapshot line. The edition index names the file
for each. The desk reads the directory and answers each file. The file that
read the text as published enters the paper’s record beside the story, and the
story’s notebook opens with its first three paragraphs: the first thing a
reader learns there about how far the story stands. Every file takes the same
shape, which the works checks before it accepts the round:

```
**What the records establish.** …

**What they do not.** …

**Checked by.** …

## Material findings

- …

## Checks that held

- …
```

**What the records establish.** gives the claims the sources bear out, in
one or two sentences a stranger can carry away. **What they do not.** gives
where the record stops: the build nobody ran, the count nobody took, the
claim you could not examine, each told as a fact about the subject and its
evidence. **Checked by.** reads “Standards, against N sources, before
publication; M material findings, repaired”, or “Standards, against N sources,
before publication; no material findings”. N is the number of distinct
sources the page cites, which the works counts and compares; M is the number
of material findings the file lists, and one reads “1 material finding,
repaired”. Read the three paragraphs aloud as the reader meets them, above
everything else in the notebook: do they say what to believe, and where
belief should stop?

Under `## Material findings`, give each finding its own list item, or the
single line `None.`. Open each item with one sentence saying what the reader
would have believed differently, since the notebook quotes that sentence;
then locate the passage, give its evidence and the smallest repair the
evidence supports. Under `## Checks that held`, give one list item for each
claim you checked and found standing. The desk answers these findings; read
changed work against the evidence when it returns. In the second round, file
again for each story and brief the index lists as written in this round. A
file you leave unfiled stands from the first round.

The finish can revise a story or brief after your last read, and the closing
check reads it once more before it goes to press. Its `revisions` input lists
only what the finish revised, each with the findings you filed on it before.
Read the revision against those findings and the evidence. Where the repair
holds, file `findings/<slug>.md` again, its box written for the text as it
will be published. Where a material finding still stands, file
`held/<slug>.md` instead, saying what the reader would still be told wrongly
and the evidence that shows it. Each revised story or brief gets exactly one
of the two. A held story leaves the edition, and the desk makes up the page
without it. Standards has the last word on what the paper publishes.

Suppose a build service’s headline announces revised queue rules. The
reporting and service announcement establish that free accounts can no
longer run builds. Record that the headline leaves the closure out of view
and propose “Build service closes to free users”, citing the retained
announcement. If the announcement instead proposes a future closure, record
that distinction. The box then tells the reader that the announcement
establishes the closure and that no record shows a build refused. Checking
should let the desk announce exactly what the record establishes, with all
the force that finding has.
