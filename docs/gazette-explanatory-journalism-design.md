# Gazette: relevant stories and expressive explainers

This extends the [newspaper design](gazette-design.md) with the editorial and
publication principles for contextual explanations and visual stories. The
[editor-finishing design](gazette-editor-finishing-design.md), implemented in
editorial contract 7, supersedes this design's original mandatory rechallenge rule.
Contract 8's [Above-the-Fold doctrine](gazette-above-the-fold-design.md) connects
this explanatory duty to earning attention: begin with the most compelling
truthful thing, orient readers enough to grasp it, then develop background as the
story creates a need for it. A quiet explainer can lead with an idea or comparison;
voice follows the story, with necessary qualifications beside the attraction.

## Purpose and success

Gazette should help interested readers understand why a subject matters, what is
distinctive about it, and how it connects to problems and developments outside its
repository. Accurate descriptions of internal mechanisms can still leave a
subject's wider relevance unclear, especially when dense presentation obscures the
connection to a reader's problem.

Document-based explainers are a legitimate form of journalism for this newspaper.
Every story need not establish an independent conclusion, include an interview,
or execute code. Early source material is expected to be sparse and to become
richer as the ecosystem develops. Gazette must make worthwhile explanations from
what is available, with evidence supporting both the technical account and the
connections that give it significance.

Success is a reader who can explain the problem, the subject's contribution and
its important tradeoffs without first learning the project's internal vocabulary.
The story can achieve that through prose, a visual explanation, or a combination.
Length, source counts and the presence of a graphic do not establish success.

## Chosen approach

Develop editorial practice and expressive publication together. Editorial
practices need an article format capable of carrying the explanation. A general
multimedia publishing platform would add machinery before Gazette has
demonstrated which capabilities improve its journalism. Extend the existing
newsroom and static publication path with a small vocabulary of article elements
and retained visual assets, while preserving room for later forms.

The established selection, reporting, challenge and editing responsibilities
remain. No additional editorial stage, scoring service or research platform is
needed. Runtime journalism remains independent of the development methodology.

## The beat and the sources

WeForge defines the newspaper's beat. Reporters and editors can consult wider
public sources for background, comparisons, competing approaches, criticism and
current developments whenever those sources help answer the editorial question.
A source need not belong to a seeded repository or be linked from one. The seed
territory is not the research boundary.

Source choice rests on editorial relevance and credibility. Strong evidence may
come from documentation, papers, public discussions, operational accounts or
other reporting. An outside source receives the same scrutiny as a WeForge source;
affiliation and the mere existence of a citation supply no endorsement.

Retain the material actually used, its origin, capture time and relevant version
or dated snapshot. The existing source records already accept public HTTPS URLs
and retained evidence; reuse them, documenting how to identify a captured web
page when no upstream version exists. Do not invent a repository revision for it.
Additional research stays distinguishable from the seed observation so coverage
memory does not misrepresent outside research as an ecosystem membership change.

Reading public sources and initiating conversations are separate capabilities.
The product's existing allowance for interviews remains; this design does not
require building outreach or reply handling to enable wider source gathering.

## Commission the explanation

Selection should find a question that matters to the intended reader. Investigate
the larger problem, relevant developments and alternative approaches early enough
to shape the commission. A repository's organization should not determine the
story's organization.

The commission describes the reader's question, why it is worth examining and
what sources could illuminate it. Reporting tests the proposed opening and returns
findings and limits that may overturn it. Under contract 8, commission and
investigation carry the dossier's `framing` unchanged; writing returns the current
framing with an article, and editing may replace it with an article-bearing return.
An explainer's freshness can come from a useful connection, comparison or way of
making an unfamiliar idea intelligible. Claims of historical novelty or practical
advantage still need evidence. A broader trend belongs in the account only when
its connection to the subject is specific enough to explain.

Preserve these judgments in the active commission and findings, and useful
continuing attention in current beat state.
Do not add a mandatory essay about relevance to every stage return. Reader value
must appear in the published work, not just its internal justification.

## Choose the form that teaches

Reporting considers explanatory form while developing the account. A comparison
may call for a table; a change over time for a sequence; an authority relationship
for a diagram; a difficult mechanism for an annotated example. A visual may carry
the main explanation rather than decorate an otherwise complete prose article.
The editor can also choose prose when it serves the reader best.

The article format supports an ordered body containing paragraphs,
headings, lists, comparisons and figures with captions and accessible descriptions.
Retained figure assets can carry diagrams, charts or infographics. These elements
are available tools, not a prescribed article template. A visual explanation must
remain understandable on a narrow screen and through its text alternative.

Use familiar language and concrete situations before necessary technical terms.
Give each section a reader purpose, vary pacing where it helps understanding,
and keep consequential qualifications close to the claims they affect. Supporting
methods and detail should be reachable without dominating the explanation.

Interactive explanations remain a legitimate future form. The first useful
delivery can establish expressive static stories without committing to a general
interactive runtime or excluding it from the product's direction.

## Carry the complete story through review and publication

The canonical article uses a versioned body representation, retaining support
for existing paragraph-only articles. The static renderer supports retained PNG
figures; the [README](../README.md) describes the available elements. References
to figure bytes include their content digests, so changing a visual changes the article
revision. The writer's draft receives challenge; subsequent editorial changes
require a final render, reading and approval, without another challenge.

The reporter prepares the complete article and a rendered preview through the
same rendering path used for publication. The challenger first encounters the
story as readers will, including graphics, captions and comparisons, and saves
the existing immutable reader assessment before inspecting the dossier. Bind
that assessment to the article and its visual assets. Subsequent evidence review
examines visual assertions as well as sentences: relationships, labels, quantities,
omissions and illustrated outcomes can all make consequential claims.

Citations should attach to the element or part of an explanation they support.
Navigation headings need no ritual citation; substantive claims need recoverable
evidence regardless of form. Distinguish an explanatory illustration from observed
events in the place where readers encounter it.

The editor judges whether the actual story establishes relevance, explains its
distinctive contribution and makes its account intelligible. An accurate account
that leaves those essentials unclear has a substantive editorial defect. A merely
preferred visual style does not. The original requirement that every substantive
revision receive another challenge is superseded by editorial contract 7. The
editor improves the story and writing, repairs accuracy in the article, accounts
for every finding, then renders and reads the finished page before approval.
Its authority includes substantive revision within the commission and evidence;
no second challenge or quota of changes is required.

Publication verifies the editor's final approval and reuses its page and asset
bytes. The publication package retains the final article, account and source
support independently of discarded drafts and assessments. Preserve earlier pages
and assets byte-for-byte.
Reject missing or changed assets, invalid content references and unreviewed
substitutions rather than silently dropping a figure or publishing a different
explanation. Use validated content and asset types through the renderer; reading
an outside source does not make its executable page content a publication input.

If retained reporting lacks essential context, request specific investigation
within the commission. Its response returns to edit when a working article exists.
When essential evidence is unavailable, narrow to a useful supported account or
decline. Editing has no hold decision. A failed retrieval establishes a gap. A
failed render establishes an unready publication. Neither is a reason to invent a conclusion or silently
change the approved form.

## Demonstrate the result

Evaluate editorial judgment and publishing behavior separately:

- Compare an accurate repository walkthrough, an engaging but unsupported claim
  of significance, and an explanation whose wider context earns its technical
  detail. Assess actual reader understanding and evidence, with no required
  headline, length, interview or experiment.
- Demonstrate useful public-source research beyond the seeded repositories,
  retaining the exact support for a contextual claim or comparison.
- Take a story with a substantive visual explanation through preview, challenge,
  approval and release. Check mobile reading, text alternatives, source access
  and agreement between the reviewed and delivered content.
- Extend existing focused checks for legacy articles, altered or missing assets,
  citation association, approval mismatch and preservation of previous releases.
  Reuse the current test infrastructure and delivery machinery.

A later autonomous trial should choose its own question and form. Do not force
a graphic into that story to prove format support; demonstrate the capability
separately if editorial judgment favors prose. Save reader feedback before the
process assessment. Successful rendering does not establish successful journalism.
