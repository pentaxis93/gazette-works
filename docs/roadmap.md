# Gazette direction

Gazette is the newspaper of WeForge. It reports on software and the activity
around it: what is being built, how projects develop, and what emerges as work,
decisions and relationships accumulate over time. Its stories explain technical
developments and, where relevant, activity and social behavior emerging within
the forge. It uses wider public sources to explain consequential ideas,
developments and tradeoffs, serving interested readers unfamiliar with the
subject.

The working newspaper runs one commission at a time: observe the territory,
find a story, commission reporting, investigate, write, challenge the complete
rendered story, and finish it in edit for approval or decline. Writing and editing
can request specific investigation within the commission, with no round cap or
guarantee of publication. Edit renders and reads the final page after revision;
no second challenge is required. Unavailable essential evidence calls for useful
narrowing or decline. Find and commission retain their early hold decisions.
Approved stories proceed to static publication with verification of the exact content readers receive.

## Open direction

Develop from individual stories toward a daily newspaper with scheduled
observation, editions, an archive, feeds and discoverable corrections.
Investigations and follow-ups should continue across editions without delaying
publication of other ready stories.

Deepen reporting through source conversations and reproducible experiments,
with retained context for later follow-up. Add statistics and discovery that
help readers find relevant projects and understand the ecosystem's development.

Keep improving story choice, wider context and explanatory form. Interactive
explanations remain a possible extension of static visual stories; publishing
machinery should grow in response to a useful editorial purpose.

The implemented [agent-routing design](gazette-agent-routing-design.md) separates
investigation from writing and assigns each stage a semantic agent type. Gazette
reads the shared catalog maintained in Method and installed by Babbie, while
owning editorial assignments and execution. This supersedes the historical GAZ-6
routing prohibition; Gazette does not read Orchestrate policy or templates or
invoke development skills. The implemented
[story-finding design](gazette-story-finding-design.md) adds separate find and
commission stages under contract 6, authored beat state and a coverage index
derived from verified deliveries. These changes have fixture test coverage; the
story-finding acceptance trial has not run, and they do not inherit the earlier
live cycle's delivery evidence.

Contract 8 implements the [Above-the-Fold doctrine](gazette-above-the-fold-design.md)
across the existing practices: find the most compelling truthful thing, test it
through reporting and put it where readers encounter it with enough orientation
and honest limits. The dossier carries one current framing through writing and
final editing, then removes it with working material. Contract checks establish
handoff and reference validity; reader interest and the quality of finished
openings still need assessment from actual articles.

The [newspaper design](gazette-design.md) describes the intended full product.
The [explanatory-journalism design](gazette-explanatory-journalism-design.md)
sets out its approach to relevance, public sources and expressive articles.
The [operations guide](operations.md) covers the public test installation.

## Shipped outcomes

- Autonomous story selection, sourced reporting, separate challenge and editorial disposition, demonstrated on the public test site.
- Fresh territory assessment, complete-story editorial practices, safe newsroom continuation and preservation of earlier published pages.
- Versioned article bodies with comparisons and PNG figures, localized citations and exact preview binding through review, approval and release.
- Reliable activity completeness checks and Git observations that reject invalid source repositories and expose collection gaps.
- Direct Codex or Claude stage launches, validated saved outcomes and interruption recovery, with a live Codex cycle delivered without WeForge Run.
