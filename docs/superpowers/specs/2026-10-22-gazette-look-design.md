# The Gazette's look

Gazette is an independent paper whose beat is WeForge, published at a
subdomain of the forge's own domain. Its look follows the same topology: the
page inherits WeForge's colour palette and dark mode, and everything that makes
it read as a newspaper is the Gazette's own. This design sets the palette, the
typography and the nameplate, ships the faces with the paper, and gives the
Gazette a check that tells it when the forge's palette has moved.

## Intent

A reader who moves between weforge.build and gazette.weforge.build should see
the same ground and the same green, and should never mistake one for the
other. The explorer is an application: cards, navigation, elevations, sans and
mono type. The Gazette is a front page: a nameplate, a lead headline at full
size, a talker between its rules, briefs, a column of serif text. The two share
a palette and nothing else.

The newsroom channels Neuharth, and USA Today's page was built to stop a reader
at a newsrack: a nameplate in a solid block of colour, bold sans headlines,
serif text, one colour used with nerve. The Gazette's look channels that page,
with WeForge's green where USA Today had its blue.

Typography is a central part of the Gazette's identity, so every level of the
page gets a conscious choice and the chosen faces ship with the paper.

## Goals

- The page uses WeForge's palette, in both light and dark, and follows the
  reader's system theme with no script.
- Every face on the page is chosen, shipped by the Gazette under an open
  licence, and served from the Gazette's own host.
- The nameplate reads as the Gazette's and carries the forge's colour.
- A change to WeForge's palette reaches the Gazette as a reviewed patch, found
  by a check the Gazette runs, never by a reader noticing.
- No page depends on another host for its style or its type.
- The whole site wears one look. Every page in a release, the archive's
  earlier editions included, links the current stylesheet, so a palette sync
  or a new face moves the archive with the front page and a release carries
  one stylesheet and one set of fonts.

## Non-goals

- A theme toggle. The explorer offers one and remembers it per browser; browser
  storage does not cross origins, and carrying the choice across would mean the
  explorer writing state for the Gazette's benefit. The Gazette follows the
  system setting, which is also what the explorer does until a reader overrides
  it.
- Sharing anything beyond colour with the explorer: no layout, components,
  elevations or navigation.
- Section colours. USA Today coded its sections in four colours. WeForge's
  other accents already mean open, merged and closed on the forge, and a forge
  reader would read them that way on the paper.
- Changes to what the page says or how stories are chosen and written. The
  renderer's structure stays; its classes and the shell gain what the
  stylesheet needs.

## Anti-goals

- A page that looks like the explorer. A reader who cannot tell the paper from
  the forge has lost the paper's independence at a glance.
- A page that loads type or style from a third host, or a font service.
- A palette copied once and left. Drift the Gazette cannot see is the failure
  the check exists to prevent.
- Script on the page. The Gazette's pages carry none.

## Constraints

- Production reporting runs without development tools. The palette check is a
  development-time tool; nothing at press time reaches for the explorer.
- The stylesheet is compiled into the binary and served under a content-hashed
  name. Every file this design adds is served the same way, so a stylesheet and
  the fonts it names always agree.
- Open Font License faces only, with each licence file shipped in the
  repository beside its font.
- The reference library was consulted for design systems, design tokens, dark
  mode and screen typography and holds nothing on them: the catalogue's cards,
  tables of contents and the originals (`design token`, `dark mode`,
  `prefers-color-scheme`, `colour palette`) matched only an aside on corporate
  slide colours and a passage on image quantisation. This design rests on the
  explorer's own stylesheet and on USA Today's documented page.

## Approaches

Three ways for the Gazette to take WeForge's palette were weighed.

**Link the forge's stylesheet live.** Every page links `weforge.build/colors.css`
and composes on its tokens. Always in sync, nothing to maintain. The paper's
look then changes whenever the forge deploys, unreviewed; every edition page
depends on a second host at load; and because the explorer's dark theme is
keyed on a `data-theme` attribute set by script, the Gazette would still have
to write its own dark mapping over the explorer's primitive scales. Rejected.

**Vendor the values with a drift check.** The Gazette keeps a short palette of
the values it uses, each named for the WeForge token it came from, compiled
into the binary. A check compares them with the explorer's current stylesheet
and reports every value that has moved. The paper stays self-contained, and a
WeForge rebrand arrives as a Gazette patch. The two can diverge between syncs,
by design. **Chosen.**

**Copy the hex values by hand.** The same palette with no check. The match
lasts as long as someone's memory. Rejected.

## The palette

The Gazette's stylesheet defines its own tokens, named for what they do on the
page, and gives each a light and a dark value taken from the explorer's
`colors.css`. Light values sit on `:root`; dark values sit under
`@media (prefers-color-scheme: dark)`, and the root declares
`color-scheme: light dark` so form controls and scrollbars follow.

Each Gazette token names one of the explorer's semantic tokens, the ones its
own pages use, and takes that token's resolved value under the explorer's light
scope and under its dark scope. The explorer composes its semantic tokens over
primitive scales and remaps them per theme; a rebrand is as likely to move a
mapping as a primitive, and tracking the semantic token catches both.

| Gazette token | Use on the page | WeForge token | Light | Dark |
| --- | --- | --- | --- | --- |
| ground | page background | `surface-base` | #f0f3f2 | #040907 |
| ink | text | `text-primary` | #28302d | #dae4e1 |
| ink-muted | header, footer, bylines, source lines | `text-secondary` | #3c4542 | #c0cac7 |
| rule | table and section rules | `border-strong` | #b6c0bd | #3d4643 |
| brand | nameplate block, talker rules, links, focus ring | `surface-brand-primary` | #016e5b | #49b49b |
| on-brand | nameplate letters | `text-on-brand` | #f8fbfa | #101816 |
| correction | correction mark | `feedback-warning-border` | #d48806 | #ad6800 |

The values above are the explorer's at commit `25af07b3` of 2026-09-11, the
last to touch `public/colors.css`. The builder takes them from the live file at
build time and records in the palette which revision they came from. Where a
pairing fails the contrast a reading page needs, the builder moves one step
along the same WeForge scale and notes it; the palette never introduces a
colour the forge does not have.

The brand green is the paper's one colour, used boldly: it fills the nameplate
block, draws the rules above and below the talker, and colours links. Nothing
else on the page is green. Corrections keep the forge's warning amber: the
mark on the correction aside and the rule above the corrections section.

### The drift check

A check, runnable from the repository root during development, reads the
explorer's current `colors.css` (from `https://weforge.build/colors.css` or a
path given to it), resolves each WeForge token the palette names through the
explorer's `var()` chains under the light scope and the dark scope, and
compares the results with the Gazette's values. It prints each token whose
value has moved, with both values, and exits non-zero when any has. It is run
as part of preparing a patch for merge. The check is a development tool and
never runs at press time.

## The type

Three families, each with one job, all under the Open Font License:

| Level | Face | Where |
| --- | --- | --- |
| Nameplate and headlines | Jost, bold, tight leading | the nameplate, the lead h1, the talker h2, brief h3s, section heads ("In brief", "Corrections"), the sources page h1, the correction aside's heading |
| Text | Newsreader, variable with optical sizes | standfirst at the large optical size and a lighter weight, body text, list items, the disclosure, the archive's edition list |
| Lines of fact | Fira Code, with tabular figures | the dateline beside the nameplate, bylines, the "paper of" line's date, source lines, the citations page's capture times and revisions, the snapshot table |

Jost carries Futura's lineage, which is the face USA Today's page was set in
after 2012. Newsreader was drawn for news text on screens. Fira Code is the
forge's mono: the paper's prose is its own, and the facts it reports about the
forge are stamped in the forge's face.

The faces ship as Latin-subset woff2 files, variable where the family offers
one, compiled into the binary and served under content-hashed names that the
stylesheet references. The body face is preloaded; all faces declare
`font-display: swap` with system fallbacks in the same class (a geometric sans,
a serif, a monospace). Each family's licence file lives beside its font files
in the repository.

The production host needs no change to serve them. The publisher validates a
release by its manifest's names and hashes and rejects links and non-regular
files; it filters nothing by extension. Caddy's file server types a file by its
extension, so a woff2 arrives as a font. The one limit is the thirty-second
delivery call that carries the whole release, which the subsetting keeps far
from: the three families together stay under half a megabyte.

## The page

The shell changes are small and confined to the renderer's header:

- **Nameplate.** The header's "Gazette" link becomes a nameplate: the word in
  Jost, light letters on a solid brand-green block, linking to the front page.
  The date sits beside it in Fira Code. The dated edition page keeps its "This
  is the paper of" line under the nameplate. The story page keeps the paper's
  address beside the nameplate, in Fira Code where the front page has the
  date, so a story saved elsewhere still says where it came from. The sources
  and archive pages carry the nameplate alone.
- **Headlines.** Unchanged in structure; the stylesheet sets them in Jost. The
  lead keeps its full size.
- **Talker.** Rules above and below in the brand green, two pixels.
- **Snapshot.** The table in Fira Code with tabular figures, rules in the rule
  token.
- **Corrections.** The aside's left rule and the section's top rule in the
  correction token.
- **Measure and rhythm.** The 44rem measure, line height and padding stay; the
  builder tunes sizes and leading to the new faces.
- **The archive.** Building a release re-points every page carried forward
  from the previous release at the current stylesheet and drops the earlier
  stylesheet and font files, so the release holds one stylesheet, one set of
  fonts, and pages that all name them. Correcting a page already does this for
  one page; the release step does it for all.

Light and dark differ only in the token values. The nameplate is the brand
green in both; its letters are the forge's text-on-brand value in each.

## Left to the builder

- How the fonts and stylesheet are content-hashed together, so that a change
  to a font changes the stylesheet's name and every page, re-pointed at
  release time, picks up the pair.
- How the release step rewrites the stylesheet link in carried pages and
  retires the previous stylesheet and fonts, within the release's rule that a
  carried file is otherwise never overwritten.
- The harness for the drift check (a test gated on an environment variable, a
  subcommand of the binary, or a script), provided it runs from the repository
  root, takes a URL or a path, and never runs at press time.
- Subsetting tooling and the exact font files, within the licence, format and
  size constraints above.
- Exact sizes, weights, leading and spacing at each level, tuned on the live
  front page in both themes and at phone width.
- Updating the renderer's tests that assert the header's markup.
