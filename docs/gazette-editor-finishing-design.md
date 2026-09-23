# Gazette: the editor finishes the story

This design upgrades the final editor from deciding the fate of a frozen draft
to finishing an article for publication. The design is implemented as editorial contract 7.
It extends the [newspaper design](gazette-design.md) and replaces the requirement
in the [explanatory-journalism design](gazette-explanatory-journalism-design.md)
that every substantive editorial revision receive another challenge. Contract 8's
[Above-the-Fold doctrine](gazette-above-the-fold-design.md) gives this authority an
explicit opening duty: promote the most compelling truthful thing, with enough
orientation and its necessary qualifications. Editing may replace the current
dossier `framing` on approval or an investigation request carrying an article;
omission preserves it. Framing stays out of publication packages and is removed
with working material.

## Purpose and evidence

The editor owns the quality of the finished story. Its principal work is the
story and writing: finding the central account, making the opening intelligible,
ordering the explanation, choosing emphasis, and improving the prose. Accuracy
is part of that work. A repairable accuracy concern should lead to a correction
in the article and a finished publication decision within the same commission.

The live trial at `/var/lib/orca/.local/state/gazette-trials/20260923-2/`
exposed the current failure. Challenge identified one material concern: the
article described a public search for external Commons use, but the retained
evidence supported only a narrower observation about the project documents
inspected. The editor accepted both the concern and a viable narrowing, then
held the entire story because the contract prohibited changing it. Its decision
described the draft as useful and generally well supported. A known repair
became future work instead of a corrected article.

The first-reader assessment also noticed a dense standfirst, demanding technical
passages and internal targeting language interrupting the opening. Those
observations illustrate the work available to an editor beyond handling the
single formal finding. They do not establish a complete diagnosis of the
article's writing style; that remains a separate assignment.

## Editorial authority and attention

The editor reads the complete rendered draft as a story, then uses the
challenger's reading, findings and relevant reporting to improve it. Its
assignment begins with the reader's experience, rather than a list of findings
to dispose of. A clean challenge does not excuse weak writing.

The editor may change the headline, standfirst, structure, explanation, prose,
citations, qualifications and presentation. It may narrow claims or remove
unsupported material. Small repairs will often suffice, but an arbitrary size
limit must not prevent a necessary rewrite. Changes must remain supported by
the evidence and within the commission's subject; a different story belongs to
story selection.

Editorial attention is a judgment, not a quota or a score. No required number of
rewrites, paragraphs of commentary or percentage of time demonstrates that the
editor attended to the writing. The finished page is the principal result.

The challenger remains a separate reader of the writer's draft. Its findings
inform the editor, who has final authority over their materiality and resolution.
The editor may correct the problem, remove the affected claim, or explain a
supported disagreement. It must account for every finding, including material
concerns it discovers itself. A private explanation cannot repair misleading
public wording, and calling a concern nonmaterial requires a reason about its
effect on the reader.

There is no mandatory second challenge after editorial changes, including
substantive revisions. The editor is already another reader and is responsible
for the finished account. An exceptional request for another opinion could be
useful when a new central conclusion or disputed interpretation warrants it,
but this upgrade adds no further review stage or automatic recheck mechanism.

## Complete the current commission

The ordinary path becomes:

`write → challenge → edit and read the final preview → approve → publish`

Editing and previewing may repeat within the editor's assignment. Revisions do
not send the article back through writing and challenge. The editor can approve
the draft unchanged when it already works; revision is an authority, not a quota.

When a consequential gap cannot be repaired from retained reporting, the editor
can request specific additional investigation within the same commission. Reuse
the existing investigation request and response mechanism, extending it to
remember that the request came from editing. Keep the current working article
and relevant notes available until the response returns to the editor, rather
than automatically starting writing and challenge again. The request must name what is missing and
why it matters to the article. Further reporting has no promise of publication.

When reporting establishes that essential evidence is unavailable, the editor
first considers whether a useful supported story survives narrowing. If it
does not, decline the commission with the substantive reason. Preserve a future
lead only when new evidence or changed circumstances could make it worth
selecting again. Do not create a held-article backlog or repeatedly request the
same unavailable evidence merely to obtain a publishable answer.

If writing returned unresolved work without a draft, there is no article to
approve. The editor can request investigation for a concrete remaining route
or decline. If that investigation makes a draft possible, return to writing
and the initial challenge before final editing. This exceptional path must not
manufacture a draft solely to satisfy the pipeline.

Remove `hold` as a final editing decision. Earlier decisions not to select or
commission a story are outside this change; they are not repairs to an existing
article. Invalid artifacts, a failed render and unavailable execution remain
operational blockers with existing recovery semantics, not editorial verdicts.
Neither a deadline nor this change requires publishing an unsupported story.

## Publications are the record; drafts are working material

Gazette's durable record is its actual publications. Drafts, previews, challenge
notes and intermediate editorial decisions are working material, not an archive.
The editor can revise the working article in place. There is no requirement to
save each draft, a chain of revisions or a permanent account of editorial changes.
Challenge feedback concerns the draft that was read; using it to edit does not
mean claiming that the challenger reviewed the finished article.

Keep only the working state needed to complete the active commission and recover
from an interruption. This may include a current article, relevant reporting,
feedback and a pending investigation request. Temporary persistence serves that
work; it does not create a historical retention obligation. Replace obsolete
working material rather than accumulating superseded versions.

Extend the existing candidate rendering helper to editing. The editor renders
and reads the complete final page, including citations, figures, captions and
accessible presentation. Changes after that reading require a new render and
reading. Record enough temporary state to associate the approval with what the
editor read; do not require a permanent reader-pass archive or another independent
first-reader assessment. An unchanged article can reuse its existing preview when the
reporting and rendering inputs still match; the editor still reads and approves it.

Approval binds the exact finished article and complete preview: HTML, stylesheet,
figure assets and relevant rendering inputs, including the public base URL.
A digest can detect a change after approval without retaining every preceding
version. The coordinator validates the final selection against the current
assignment before accepting it. A candidate render alone does not authorize
publication.

Publication verifies the editor's final approval and reuses its approved page
and asset bytes. Publication does not depend on retaining or reopening the
challenged draft. Stale input, a changed public base URL or a substituted preview
still prevents publication. Approval remains distinct from successful delivery;
only verified delivery updates what the coverage index says readers have received.

After verified publication, keep the publication, its assets and the source
material necessary to support its citations and account. That material belongs
with the publication, without dependencies on a discarded newsroom directory.
Remove the commission's temporary drafts, previews and execution material. After
decline or abandonment, remove its working material as well. Keep useful current
beat knowledge and actionable leads, without preserving their drafting history.
If delivery is uncertain, first reconcile it using the current publication state;
cleanup must not destroy the information needed to finish or verify delivery.

Deprecated newsrooms and trial workspaces are disposable. Test comparison
artifacts can be used while evaluating a run and removed when that work ends;
the trial does not establish a permanent archive requirement. Implementation
must include this lifecycle, rather than defer cleanup to a future service.

## Implementation boundaries

This is an editorial contract change, not just a prompt edit. Update the active
contract coherently and retire superseded draft and newsroom machinery. Do not
add legacy adapters, migration paths or parallel workflow implementations for
disposable newsrooms. Start the acceptance trial with the new workflow. Existing
publications must remain usable independently of the newsroom that produced them.

The affected surfaces are the editor and charter practices, assignment and
return descriptions in `cycle.py`, article and decision validation and artifact
creation in `editorial.py`, rendering helpers in `outcome.py`, investigation
return routing, approval verification in `publish.py`, and working-state cleanup.
Simplify existing revision and association machinery where the new lifecycle
makes it unnecessary. Update the existing
design and operational descriptions when the behavior is implemented. Runtime
editorial work continues to use Gazette's own practices, independently of the
repository's development methodology.

This upgrade does not redesign the writer's style guidance, add a review panel,
build a scheduler or backlog service, or publish the retained trial automatically.

## Demonstrate the result

Use focused behavioral checks to establish that:

- A challenged draft can receive an actual editorial repair and be approved in
  the same commission without another challenge. An unchanged draft also works.
- Publication serves the editor-approved article and assets. Stale or substituted
  inputs are rejected without depending on an archive of earlier drafts.
- A clean challenge still permits improvements to the opening or structure.
  Finding dispositions describe corrections present in the finished article.
- An editor's investigation request resumes the right work with the current
  article and necessary context available; unavailable essential evidence leads to useful narrowing
  or decline, not an automatic hold or repeated identical request.
- Interruption and continuation preserve the current working article without selecting
  it early, applying the same outcome twice or publishing before final approval.
- Completion, decline and abandonment remove temporary working material.
  Published pages, assets and necessary source support remain usable after their
  newsroom is removed; obsolete workflow compatibility is unnecessary.

Replay the trial's repairable concern as a controlled acceptance case, then run
a fresh autonomous trial. Inspect the before-and-after story as well as the
decision and delivered bytes. The controlled case demonstrates the repair path;
the fresh trial tests whether the editor also spends its judgment on the writing.
Passing schema checks or successfully publishing a page alone demonstrates
neither editorial quality nor reader understanding.
