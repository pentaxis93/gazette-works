//! The dated front page, edition archive and permanent story pages.

pub use super::Rendered;
use super::notebook::Counts;
use super::{
    Footer, Links, NO_ADDRESSES, Notice, article_blocks, edition_date, instant, long_date, render,
    resolve_figures, resolve_sources, stylesheet_name,
};
use crate::article::Article;
use crate::collect::Statistics;
use crate::doctrine;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::look;
use crate::marks::Resolved;
use crate::publish::candidate::{Edition, Placed, Snapshot};
use crate::store::Store;
use maud::{DOCTYPE, Markup, html};
use std::collections::{BTreeMap, BTreeSet};

/// The front page, the dated edition page, the archive and the lead's,
/// talker's or long view's, and additional stories' pages. Corrected stories' pages are the
/// release's to render, with their first publication dates;
/// `corrected_briefs` names the dated page that carries each corrected brief,
/// and `marks` the links laid over each article's running text, by story.
#[allow(clippy::too_many_arguments)]
pub fn render_edition(
    store: &Store,
    edition: &Edition,
    articles: &BTreeMap<Slug, Article>,
    corrected_briefs: &BTreeMap<StoryId, EditionDate>,
    base_url: &str,
    earlier_editions: &[EditionDate],
    counts: &BTreeMap<StoryId, Counts>,
    links: EditionLinks,
) -> Result<Rendered, String> {
    edition.validate().map_err(|error| error.to_string())?;
    let mut files = BTreeMap::new();
    let mut source_urls = Vec::new();
    for placed in std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(edition.long_view.iter())
        .chain(&edition.stories)
    {
        let article = article_for(articles, placed)?;
        let rendered = render(
            store,
            article,
            &placed.story,
            base_url,
            None,
            Some(edition.date.date()),
            counts
                .get(&placed.story)
                .copied()
                .map_or(Footer::Preview, Footer::Counts),
            links.of(&placed.story),
        )?;
        if placed == &edition.lead {
            source_urls = rendered.source_urls;
        }
        files.extend(rendered.files);
    }
    let lead_article = article_for(articles, &edition.lead)?;
    let lead = full_story(
        store,
        &edition.lead.story,
        lead_article,
        edition.date,
        Place::Lead,
        None,
        links.of(&edition.lead.story),
    )?;
    // The talker and the long view are one place on the page; an edition
    // has one or the other.
    let second = edition
        .talker
        .as_ref()
        .map(|placed| (placed, Place::Talker))
        .or_else(|| {
            edition
                .long_view
                .as_ref()
                .map(|placed| (placed, Place::LongView))
        })
        .map(|(placed, place)| {
            let article = article_for(articles, placed)?;
            full_story(
                store,
                &placed.story,
                article,
                edition.date,
                place,
                None,
                links.of(&placed.story),
            )
        })
        .transpose()?;
    let mut briefs = Vec::new();
    for placed in &edition.briefs {
        let article = article_for(articles, placed)?;
        files.extend(resolve_figures(store, article)?);
        briefs.push(brief(
            store,
            &placed.story,
            article,
            None,
            links.of(&placed.story),
        )?);
    }
    let mut stories = Vec::new();
    for placed in &edition.stories {
        let article = article_for(articles, placed)?;
        stories.push(teaser(&placed.story, article, None));
    }
    let stylesheet = stylesheet_name();
    files.extend(look::look().files.clone());
    let head = super::head(&format!("Gazette — {}", edition.date));
    let content = html! {
        main {
            (lead)
            @if let Some(second) = second { (second) }
            @if !stories.is_empty() {
                section class="stories" {
                    h2 { "Also today" }
                    @for story in &stories { (story) }
                }
            }
            @if !briefs.is_empty() {
                section class="briefs" {
                    h2 { "In brief" }
                    @for brief in &briefs { (brief) }
                }
            }
            @if let Some(snapshot) = &edition.snapshot { (snapshot_place(snapshot, links.statistics)) }
            @if !edition.corrections.is_empty() {
                section class="corrections" { h2 { "Corrections" }
                    @for correction in &edition.corrections {
                        p {
                            (correction.notice) " "
                            @if let Some(date) = corrected_briefs.get(&correction.story) {
                                a href={ "/editions/" (date) "/#" (correction.story) } { "Read the corrected brief" }
                            } @else {
                                a href={ "/stories/" (correction.story) "/" } { "Read the corrected story" }
                            }
                        }
                    }
                }
            }
        }
        footer {
            p class="disclosure" { (doctrine::DISCLOSURE) }
            p { a href="/editions/" { "All editions" } }
            @if !edition.briefs.is_empty() {
                p class="notebook" {
                    a href={ "/" (super::notebook::edition_notebook_path(edition.date).trim_end_matches("index.html")) } { "How the briefs were reported" }
                }
            }
            p { "Published by Gazette." }
        }
    };
    let front = html! {
        (DOCTYPE) html lang="en" {
            (head)
            body {
                header {
                    a class="nameplate" href="/" { "Gazette" }
                    p class="dateline" {
                        time datetime=(edition.date) { (edition_date(edition.date.date())) }
                    }
                }
                (content)
            }
        }
    };
    let dated = html! {
        (DOCTYPE) html lang="en" {
            (head)
            body {
                header {
                    a class="nameplate" href="/" { "Gazette" }
                    p class="edition" {
                        "This is the paper of "
                        time datetime=(edition.date) { (edition_date(edition.date.date())) }
                        ". " a href="/" { "Read today’s paper" }
                    }
                }
                (content)
            }
        }
    };
    files.insert("index.html".into(), bytes(front));
    files.insert(
        format!("editions/{}/index.html", edition.date),
        bytes(dated),
    );
    let mut dates = earlier_editions.to_vec();
    dates.push(edition.date);
    dates.sort_by(|a, b| b.cmp(a));
    dates.dedup();
    let archive = html! {
        (DOCTYPE)
        html lang="en" {
            (super::head("Editions — Gazette"))
            body {
                header { a class="nameplate" href="/" { "Gazette" } }
                main {
                    h1 { "Editions" }
                    ul {
                        @for date in dates {
                            li { a href={ "/editions/" (date) "/" } { (edition_date(date.date())) } }
                        }
                    }
                }
                footer {
                    p class="disclosure" { (doctrine::DISCLOSURE) }
                    p { "Published by Gazette." }
                }
            }
        }
    };
    files.insert("editions/index.html".into(), bytes(archive));
    Ok(Rendered {
        files,
        page: super::page_path(&edition.lead.story),
        stylesheet,
        source_urls,
    })
}

/// The dated page of `date` with the story corrected in the edition of
/// `corrected_on`, its notice, the links laid over its running text, the
/// current stylesheet link and the standing disclosure as its footer's one
/// disclosure.
#[allow(clippy::too_many_arguments)]
pub fn correct_edition_page(
    store: &Store,
    page: &[u8],
    date: EditionDate,
    corrected_on: EditionDate,
    story: &StoryId,
    article: &Article,
    notice: &str,
    links: Links,
) -> Result<Vec<u8>, String> {
    let notice = Notice {
        text: notice,
        corrected: Some(corrected_on.date()),
    };
    let page = std::str::from_utf8(page)
        .map_err(|error| format!("the edition page for {story} on {date} is not UTF-8: {error}"))?;
    let target = format!(r#"<a href="/stories/{story}/">"#);
    let brief_marker = format!(r#"<article class="brief" id="{story}">"#);
    let mut cursor = 0;
    while let Some(offset) = page[cursor..].find("<article") {
        let start = cursor + offset;
        let Some(offset) = page[start..].find("</article>") else {
            break;
        };
        let end = start + offset + "</article>".len();
        let block = &page[start..end];
        // A brief is known by its marker. Any other block's first link to a
        // story is its headline's, since the copy desk's links to other
        // stories stand in the running text below it.
        let own = if block.starts_with(r#"<article class="brief""#) {
            block.starts_with(&brief_marker)
        } else {
            block
                .find(r#"<a href="/stories/"#)
                .is_some_and(|offset| block[offset..].starts_with(&target))
        };
        if own {
            let place = [Place::Lead, Place::Talker, Place::LongView]
                .into_iter()
                .find(|place| {
                    block.starts_with(&format!(r#"<article class="{}">"#, place.class()))
                });
            let replacement = if block.starts_with(&brief_marker) {
                brief(store, story, article, Some(notice), links)?
            } else if let Some(place) = place {
                full_story(store, story, article, date, place, Some(notice), links)?
            } else {
                teaser(story, article, Some(notice))
            };
            let mut corrected = page.to_owned();
            corrected.replace_range(start..end, &replacement.into_string());
            if let Some(start) = corrected.find("<footer>") {
                let start = start + "<footer>".len();
                let footer = corrected[start..]
                    .split("</footer>")
                    .next()
                    .unwrap_or_default();
                let opening = r#"<p class="disclosure">"#;
                let disclosure = footer.find(opening).and_then(|offset| {
                    let end = footer[offset..].find("</p>")? + "</p>".len();
                    Some(start + offset..start + offset + end)
                });
                let standing =
                    html! { p class="disclosure" { (doctrine::DISCLOSURE) } }.into_string();
                match disclosure {
                    Some(range) => corrected.replace_range(range, &standing),
                    None => corrected.insert_str(start, &standing),
                }
            }
            return Ok(look::carry_page(corrected.as_bytes()));
        }
        cursor = end;
    }
    Err(format!(
        "the edition page on {date} carries no block for {story}"
    ))
}

/// What the press lays over an edition's pages: each article's links by its
/// story, the outside addresses found dead, and the address the statistics
/// were read from, which links the snapshot's source line. The default
/// carries none of them.
#[derive(Clone, Copy, Debug)]
pub struct EditionLinks<'a> {
    pub marks: &'a BTreeMap<StoryId, Vec<Resolved>>,
    pub dead: &'a BTreeSet<String>,
    pub statistics: Option<&'a str>,
}

static NO_MARKS: BTreeMap<StoryId, Vec<Resolved>> = BTreeMap::new();

impl Default for EditionLinks<'_> {
    fn default() -> Self {
        EditionLinks {
            marks: &NO_MARKS,
            dead: &NO_ADDRESSES,
            statistics: None,
        }
    }
}

impl<'a> EditionLinks<'a> {
    /// What the press lays over one story's page or block.
    pub fn of(&self, story: &StoryId) -> Links<'a> {
        Links {
            marks: self.marks.get(story).map_or(&[], Vec::as_slice),
            dead: self.dead,
        }
    }
}

fn article_for<'a>(
    articles: &'a BTreeMap<Slug, Article>,
    placed: &Placed,
) -> Result<&'a Article, String> {
    articles
        .get(&placed.slug)
        .ok_or_else(|| format!("the article for {} is missing", placed.slug))
}

/// A brief, whole, in the block its dated page can find again by its story.
fn brief(
    store: &Store,
    story: &StoryId,
    article: &Article,
    notice: Option<Notice>,
    links: Links,
) -> Result<Markup, String> {
    let sources = resolve_sources(store, &article.citations())?;
    let blocks = article_blocks(article, &sources, links);
    Ok(html! {
        article class="brief" id=(story) {
            h3 { (article.title) }
            @if let Some(notice) = notice { (super::correction(notice.text, notice.corrected)) }
            @for block in &blocks { (block) }
            @if let Some(disclosure) = &article.disclosure { p class="disclosure" { (disclosure) } }
        }
    })
}

/// An "Also today" entry: the headline and standfirst of a story told on its
/// own page, and a link that says the story continues there. The link's name
/// is its visible words; it is described by the headline, so a screen reader
/// names the story each "Continue reading" leads to.
fn teaser(story: &StoryId, article: &Article, notice: Option<Notice>) -> Markup {
    let headline = format!("{story}-headline");
    html! {
        article {
            h3 id=(headline) { a href={ "/stories/" (story) "/" } { (article.title) } }
            p class="standfirst" { (article.standfirst) }
            @if let Some(notice) = notice { (super::correction(notice.text, notice.corrected)) }
            p class="continue" {
                a href={ "/stories/" (story) "/" } aria-describedby=(headline) { "Continue reading" }
            }
        }
    }
}

/// The front page's places for a story printed in full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Lead,
    Talker,
    LongView,
}

impl Place {
    fn class(self) -> &'static str {
        match self {
            Self::Lead => "lead",
            Self::Talker => "talker",
            Self::LongView => "long-view",
        }
    }
}

/// A story in full in its place on the front page. The long view prints its
/// label above its headline, the first element of its block.
fn full_story(
    store: &Store,
    story: &StoryId,
    article: &Article,
    date: EditionDate,
    place: Place,
    notice: Option<Notice>,
    links: Links,
) -> Result<Markup, String> {
    let sources = resolve_sources(store, &article.citations())?;
    let blocks = article_blocks(article, &sources, links);
    let lead = place == Place::Lead;
    Ok(html! {
        article class=(place.class()) {
            @if place == Place::LongView { p class="label" { "The long view" } }
            @if lead { h1 { a href={ "/stories/" (story) "/" } { (article.title) } } }
            @else { h2 { a href={ "/stories/" (story) "/" } { (article.title) } } }
            p class="standfirst" { (article.standfirst) }
            p class="byline" { "By Gazette · " time datetime=(date) { (long_date(date.date())) } }
            @if let Some(notice) = notice { (super::correction(notice.text, notice.corrected)) }
            @for block in blocks { (block) }
            @if let Some(disclosure) = &article.disclosure { p class="disclosure" { (disclosure) } }
        }
    })
}

/// Each published count under a label naming, in the reader's words, the
/// record it counts: a Radicle identity is a key that signs, a patch is a
/// proposed change, and a Radicle release is a record on the network rather
/// than a Git tag or a download.
fn counts(statistics: &Statistics) -> [(&'static str, u64); 6] {
    [
        ("Signing keys", statistics.identities),
        ("Repositories", statistics.repositories),
        ("Issues", statistics.issues),
        ("Proposed changes", statistics.patches),
        ("Commits", statistics.commits),
        ("Release records", statistics.releases),
    ]
}

/// The observer's line as plain text, without Markdown's heading, quote and
/// list markers, emphasis, code marks or link targets.
fn plain(line: &str) -> String {
    let mut text = line.trim();
    loop {
        let stripped = if let Some(rest) = text.strip_prefix('#') {
            rest.trim_start_matches('#')
        } else if let Some(rest) = text.strip_prefix('>') {
            rest
        } else if let Some(rest) = ["- ", "* ", "+ "]
            .iter()
            .find_map(|marker| text.strip_prefix(marker))
        {
            rest
        } else {
            break;
        };
        text = stripped.trim_start();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").and_then(|middle| {
            let close = rest[open + middle..].find(')')?;
            Some((open + middle, open + middle + close))
        });
        match link {
            Some((middle, close)) => {
                out.push_str(&rest[..open]);
                out.push_str(&rest[open + 1..middle]);
                rest = &rest[close + 1..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out.replace(['*', '`'], "").replace("__", "")
}

/// The snapshot's place. Its source line links the statistics' name to the
/// address they were read from, when there is one; its line of prose takes
/// no link.
fn snapshot_place(snapshot: &Snapshot, statistics: Option<&str>) -> Markup {
    let previous = snapshot
        .previous
        .as_ref()
        .map(|(_, statistics)| counts(statistics));
    html! {
        section class="snapshot" {
            h2 { "WeForge by the numbers" }
            table {
                thead { tr { th { "" } th { "Today" } th {
                    @if let Some((date, _)) = &snapshot.previous {
                        "Change since " time datetime=(date) { (long_date(date.date())) }
                    } @else { "Change" }
                } } }
                tbody { @for (index, (label, value)) in counts(&snapshot.current).iter().enumerate() {
                    tr { th { (label) } td { (value) } td {
                        @if let Some(previous) = &previous { (format!("{:+}", i128::from(*value) - i128::from(previous[index].1))) } @else { "—" }
                    } }
                } }
            }
            @if !plain(&snapshot.line).is_empty() { p { (plain(&snapshot.line)) } }
            p class="source-line" {
                "Source: "
                @if let Some(address) = statistics { a href=(address) { "WeForge’s published statistics" } }
                @else { "WeForge’s published statistics" }
                ", " (instant(&snapshot.current.generated_at))
            }
        }
    }
}

fn bytes(markup: Markup) -> Vec<u8> {
    let mut bytes = markup.into_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::article::Article;
    use crate::collect::Statistics;
    use crate::handover::SourceDescriptor;
    use crate::ids::{EditionDate, Slug, StoryId};
    use crate::publish::candidate::{Corrected, Edition, Placed, Snapshot};
    use crate::store::{Ref, Store};
    use std::collections::BTreeMap;

    fn fixture() -> (tempfile::TempDir, Store, Edition, BTreeMap<Slug, Article>) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        for name in ["one", "two"] {
            let file = format!("evidence/held/{name}");
            store
                .write_once(&Ref::new(&file).unwrap(), b"held")
                .unwrap();
            store
                .write_json_once(
                    &Ref::new(format!("evidence/sources/{name}.json")).unwrap(),
                    &SourceDescriptor {
                        public_url: format!("https://example.org/{name}"),
                        captured_at: "2026-10-15T00:00:00Z".into(),
                        description: format!("Source {name}"),
                        file,
                        pointer: None,
                        revision: None,
                    },
                )
                .unwrap();
        }
        let mut pixel = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut pixel, 1, 1);
            encoder.set_color(png::ColorType::Grayscale);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[128])
                .unwrap();
        }
        store
            .write_once(&Ref::new("evidence/assets/pixel.png").unwrap(), &pixel)
            .unwrap();
        let date: EditionDate = "2026-10-15".parse().unwrap();
        let mut articles = BTreeMap::new();
        let mut placed = |name: &str, title: &str, figure: bool| {
            let slug = Slug::new(name).unwrap();
            let mut body = vec![
                serde_json::json!({"type":"paragraph", "text":"News <today>.", "citations":["evidence/sources/one.json", "evidence/sources/two.json"]}),
            ];
            if figure {
                body.push(serde_json::json!({"type":"figure", "asset":"evidence/assets/pixel.png", "alt":"A pixel", "caption":"One pixel."}));
            }
            let article = Article::parse(&serde_json::to_vec(&serde_json::json!({"title":title,"standfirst":"The standfirst.","body":body,"disclosure": if name == "client-arrives" { Some("Disclosed <fully>.") } else { None }})).unwrap()).unwrap();
            articles.insert(slug.clone(), article);
            Placed {
                story: StoryId::of(&date, &slug),
                slug,
                article: Ref::new("unused.json").unwrap(),
                article_sha256: String::new(),
                sources: vec![],
            }
        };
        let lead = placed("client-arrives", "A client arrives", true);
        let talker = placed("registration-delay", "Registration waits", false);
        let brief = placed("cache-rules", "Cache <rules>", false);
        let current = Statistics {
            generated_at: "2026-10-15T12:00:00Z".into(),
            identities: 10,
            repositories: 3,
            issues: 4,
            commits: 2764,
            patches: 5,
            releases: 0,
        };
        let previous = Statistics {
            commits: 2752,
            issues: 6,
            ..current.clone()
        };
        let edition = Edition {
            date,
            lead,
            talker: Some(talker),
            long_view: None,
            stories: vec![],
            briefs: vec![brief],
            snapshot: Some(Snapshot {
                line: "Three repositories, no releases yet.".into(),
                current,
                previous: Some(("2026-10-14".parse().unwrap(), previous)),
            }),
            corrections: vec![],
        };
        (dir, store, edition, articles)
    }

    fn corrected_article() -> Article {
        Article::parse(
            &serde_json::to_vec(&serde_json::json!({
                "title": "Corrected <title>",
                "standfirst": "Corrected standfirst.",
                "body": [{"type": "paragraph", "text": "Corrected <text>.", "citations": ["evidence/sources/one.json"]}],
                "disclosure": "Disclosed <fully>."
            }))
            .unwrap(),
        )
        .unwrap()
    }

    fn page_part<'a>(page: &'a str, opening: &str, closing: &str) -> &'a str {
        let start = page.find(opening).unwrap();
        let end = start + page[start..].find(closing).unwrap() + closing.len();
        &page[start..end]
    }

    /// The marks that pass for `words` linked to the fixture's first source.
    fn linked(article: &Article, words: &str) -> Vec<Resolved> {
        let address = "https://example.org/one";
        let allowed = crate::marks::Allowed::new(
            [(address.to_string(), "Source one".to_string())],
            [],
            "/stories/none/",
        );
        let marks = crate::marks::ArticleMarks {
            links: vec![crate::marks::Link {
                words: words.into(),
                address: address.into(),
                occurrence: None,
            }],
        };
        let checked = crate::marks::check(article, &marks, &allowed);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        checked.passed
    }

    /// "News" linked in every placed article of the edition.
    fn news_marks(
        edition: &Edition,
        articles: &BTreeMap<Slug, Article>,
    ) -> BTreeMap<StoryId, Vec<Resolved>> {
        std::iter::once(&edition.lead)
            .chain(edition.talker.iter())
            .chain(edition.long_view.iter())
            .chain(&edition.stories)
            .chain(&edition.briefs)
            .map(|placed| {
                (
                    placed.story.clone(),
                    linked(&articles[&placed.slug], "News"),
                )
            })
            .collect()
    }

    const NEWS: &str = r#"<p><a href="https://example.org/one">News</a> &lt;today&gt;.</p>"#;

    #[test]
    fn the_lead_the_long_view_and_each_brief_carry_their_links_on_the_front_and_dated_pages() {
        let (_dir, store, edition, articles) = long_view_fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks {
                marks: &news_marks(&edition, &articles),
                ..EditionLinks::default()
            },
        )
        .unwrap();
        for file in ["index.html", "editions/2026-10-15/index.html"] {
            let page = std::str::from_utf8(&rendered.files[file]).unwrap();
            for opening in [
                r#"<article class="lead">"#,
                r#"<article class="long-view">"#,
                r#"<article class="brief" id="2026-10-15-cache-rules">"#,
            ] {
                let block = page_part(page, opening, "</article>");
                assert!(block.contains(NEWS), "{file} {opening}\n{block}");
            }
        }
        for story in ["2026-10-15-client-arrives", "2026-10-15-registration-delay"] {
            let page = std::str::from_utf8(&rendered.files[&format!("stories/{story}/index.html")])
                .unwrap();
            assert!(page.contains(NEWS), "{story}\n{page}");
        }
    }

    #[test]
    fn a_teaser_carries_no_link() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.stories.extend(edition.talker.take());
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks {
                marks: &news_marks(&edition, &articles),
                ..EditionLinks::default()
            },
        )
        .unwrap();
        for file in ["index.html", "editions/2026-10-15/index.html"] {
            let page = std::str::from_utf8(&rendered.files[file]).unwrap();
            let stories = page_part(page, r#"<section class="stories">"#, "</section>");
            assert!(!stories.contains("example.org"), "{stories}");
        }
        let page = std::str::from_utf8(
            &rendered.files["stories/2026-10-15-registration-delay/index.html"],
        )
        .unwrap();
        assert!(page.contains(NEWS), "{page}");
    }

    #[test]
    fn a_corrected_story_and_a_corrected_brief_carry_their_links_in_their_blocks() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let corrected = corrected_article();
        let links = linked(&corrected, "Corrected");
        let expected = r#"<p><a href="https://example.org/one">Corrected</a> &lt;text&gt;.</p>"#;
        for (story, opening) in [
            (&edition.lead.story, r#"<article class="lead">"#),
            (
                &edition.briefs[0].story,
                r#"<article class="brief" id="2026-10-15-cache-rules">"#,
            ),
        ] {
            let page = String::from_utf8(
                correct_edition_page(
                    &store,
                    &rendered.files["editions/2026-10-15/index.html"],
                    edition.date,
                    "2026-10-16".parse().unwrap(),
                    story,
                    &corrected,
                    "The page misnamed the <host>.",
                    Links {
                        marks: &links,
                        ..Links::default()
                    },
                )
                .unwrap(),
            )
            .unwrap();
            let block = page_part(&page, opening, "</article>");
            assert!(block.contains(expected), "{block}");
            assert!(block.starts_with(opening), "{block}");
        }
    }

    /// The marks that pass for `words` linked to the page of `story`.
    fn linked_to_story(article: &Article, words: &str, story: &StoryId) -> Vec<Resolved> {
        let page = format!("/stories/{story}/");
        let allowed =
            crate::marks::Allowed::new([], [(page.clone(), "A story".into())], "/stories/none/");
        let marks = crate::marks::ArticleMarks {
            links: vec![crate::marks::Link {
                words: words.into(),
                address: page,
                occurrence: None,
            }],
        };
        let checked = crate::marks::check(article, &marks, &allowed);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        checked.passed
    }

    #[test]
    fn a_corrected_story_replaces_its_own_block_not_one_that_links_to_it() {
        let (_dir, store, edition, articles) = fixture();
        let talker = edition.talker.clone().unwrap();
        let marks: BTreeMap<StoryId, Vec<Resolved>> = [&edition.lead, &edition.briefs[0]]
            .into_iter()
            .map(|placed| {
                (
                    placed.story.clone(),
                    linked_to_story(&articles[&placed.slug], "News", &talker.story),
                )
            })
            .collect();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks {
                marks: &marks,
                ..EditionLinks::default()
            },
        )
        .unwrap();
        let original =
            std::str::from_utf8(&rendered.files["editions/2026-10-15/index.html"]).unwrap();
        let link = format!(r#"<a href="/stories/{}/">News</a>"#, talker.story);
        let lead = page_part(original, r#"<article class="lead">"#, "</article>");
        let brief = page_part(
            original,
            r#"<article class="brief" id="2026-10-15-cache-rules">"#,
            "</article>",
        );
        assert!(lead.contains(&link), "{lead}");
        assert!(brief.contains(&link), "{brief}");
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original.as_bytes(),
                edition.date,
                "2026-10-16".parse().unwrap(),
                &talker.story,
                &corrected_article(),
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            page_part(&page, r#"<article class="lead">"#, "</article>"),
            lead
        );
        assert_eq!(
            page_part(
                &page,
                r#"<article class="brief" id="2026-10-15-cache-rules">"#,
                "</article>"
            ),
            brief
        );
        let corrected = page_part(&page, r#"<article class="talker">"#, "</article>");
        assert!(corrected.contains("Corrected &lt;title&gt;"), "{corrected}");
    }

    #[test]
    fn the_dated_page_links_the_briefs_notebook_only_when_it_prints_briefs() {
        let (_dir, store, mut edition, articles) = fixture();
        let line = r#"<p class="notebook"><a href="/editions/2026-10-15/notebook/">How the briefs were reported</a></p>"#;
        for has_briefs in [true, false] {
            if !has_briefs {
                edition.briefs.clear();
            }
            let rendered = render_edition(
                &store,
                &edition,
                &articles,
                &BTreeMap::new(),
                "https://g.invalid",
                &[],
                &BTreeMap::new(),
                EditionLinks::default(),
            )
            .unwrap();
            let dated =
                std::str::from_utf8(&rendered.files["editions/2026-10-15/index.html"]).unwrap();
            assert_eq!(dated.contains(line), has_briefs, "{dated}");
        }
    }

    #[test]
    fn a_corrected_lead_replaces_its_block_and_keeps_the_rest_of_the_page() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let original = &rendered.files["editions/2026-10-15/index.html"];
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original,
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.lead.story,
                &corrected_article(),
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        let links = crate::look::head_links().into_string();
        assert_eq!(page.matches(&links).count(), 1, "{page}");
        assert_eq!(page.matches(r#"rel="preload""#).count(), 1, "{page}");
        let lead = page_part(&page, r#"<article class="lead">"#, "</article>");
        assert!(lead.contains("Corrected &lt;title&gt;"), "{lead}");
        assert!(lead.contains(r#"</time></p><aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The page misnamed the &lt;host&gt;.</p></aside><p>Corrected &lt;text&gt;.</p>"#), "{lead}");
        assert!(!lead.contains("News &lt;today&gt;."), "{lead}");
        assert!(
            lead.ends_with(r#"<p class="disclosure">Disclosed &lt;fully&gt;.</p></article>"#),
            "{lead}"
        );
        let original = std::str::from_utf8(original).unwrap();
        for (opening, closing) in [
            (r#"<article class="talker">"#, "</article>"),
            (r#"<section class="briefs">"#, "</section>"),
            (r#"<section class="snapshot">"#, "</section>"),
            ("<footer>", "</footer>"),
        ] {
            assert_eq!(
                page_part(&page, opening, closing),
                page_part(original, opening, closing)
            );
        }
        assert!(page.ends_with("</html>\n"), "{page}");
    }

    /// The fixture's edition with its second story in the long view's place.
    fn long_view_fixture() -> (tempfile::TempDir, Store, Edition, BTreeMap<Slug, Article>) {
        let (dir, store, mut edition, articles) = fixture();
        edition.long_view = edition.talker.take();
        (dir, store, edition, articles)
    }

    #[test]
    fn the_front_page_carries_lead_long_view_briefs_and_snapshot_in_order() {
        let (_dir, store, edition, articles) = long_view_fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        assert!(
            rendered
                .files
                .contains_key("stories/2026-10-15-registration-delay/index.html")
        );
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let positions: Vec<_> = [
            "<article class=\"lead\">",
            "<article class=\"long-view\">",
            "In brief",
            "WeForge by the numbers",
            "Published by Gazette.",
        ]
        .iter()
        .map(|s| page.find(s).unwrap_or_else(|| panic!("{s}: {page}")))
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]));
        assert!(!page.contains(r#"class="talker""#), "{page}");
        let long_view = page_part(&page, r#"<article class="long-view">"#, "</article>");
        assert!(
            long_view.starts_with(r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/2026-10-15-registration-delay/">Registration waits</a></h2><p class="standfirst">The standfirst.</p>"#),
            "{long_view}"
        );
        assert_eq!(page.matches("The long view").count(), 1, "{page}");
    }

    #[test]
    fn a_long_view_placed_as_the_lead_prints_no_label() {
        let (_dir, store, mut edition, articles) = long_view_fixture();
        let lead = edition.long_view.take().unwrap();
        edition
            .stories
            .push(std::mem::replace(&mut edition.lead, lead));
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let lead = page_part(&page, r#"<article class="lead">"#, "</article>");
        assert!(
            lead.starts_with(r#"<article class="lead"><h1><a href="/stories/2026-10-15-registration-delay/">Registration waits</a></h1>"#),
            "{lead}"
        );
        assert!(!page.contains("The long view"), "{page}");
        assert!(!page.contains(r#"class="long-view""#), "{page}");
    }

    #[test]
    fn a_corrected_long_view_replaces_its_block_and_keeps_its_label() {
        let (_dir, store, edition, articles) = long_view_fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let original = &rendered.files["editions/2026-10-15/index.html"];
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original,
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.long_view.as_ref().unwrap().story,
                &corrected_article(),
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        let long_view = page_part(&page, r#"<article class="long-view">"#, "</article>");
        assert!(
            long_view.starts_with(r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/2026-10-15-registration-delay/">Corrected &lt;title&gt;</a></h2>"#),
            "{long_view}"
        );
        assert!(long_view.contains(r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The page misnamed the &lt;host&gt;.</p></aside>"#), "{long_view}");
        let original = std::str::from_utf8(original).unwrap();
        for (opening, closing) in [
            (r#"<article class="lead">"#, "</article>"),
            (r#"<section class="briefs">"#, "</section>"),
            (r#"<section class="snapshot">"#, "</section>"),
        ] {
            assert_eq!(
                page_part(&page, opening, closing),
                page_part(original, opening, closing)
            );
        }
    }

    #[test]
    fn an_also_today_entry_says_its_story_continues_on_its_page() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.stories.extend(edition.talker.take());
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        for file in ["index.html", "editions/2026-10-15/index.html"] {
            let page = std::str::from_utf8(&rendered.files[file]).unwrap();
            let stories = page_part(page, r#"<section class="stories">"#, "</section>");
            assert!(stories.contains(r#"<article><h3 id="2026-10-15-registration-delay-headline"><a href="/stories/2026-10-15-registration-delay/">Registration waits</a></h3><p class="standfirst">The standfirst.</p><p class="continue"><a href="/stories/2026-10-15-registration-delay/" aria-describedby="2026-10-15-registration-delay-headline">Continue reading</a></p></article>"#), "{stories}");
            let lead = page_part(page, r#"<article class="lead">"#, "</article>");
            assert!(!lead.contains("Continue reading"), "{lead}");
        }
    }

    #[test]
    fn a_corrected_talker_and_an_also_today_entry_keep_their_places() {
        let (_dir, store, mut edition, articles) = fixture();
        let story = edition.talker.as_ref().unwrap().story.clone();
        for also_today in [false, true] {
            if also_today {
                edition.stories.extend(edition.talker.take());
            }
            let rendered = render_edition(
                &store,
                &edition,
                &articles,
                &BTreeMap::new(),
                "https://gazette.example.invalid",
                &[],
                &BTreeMap::new(),
                EditionLinks::default(),
            )
            .unwrap();
            let page = String::from_utf8(
                correct_edition_page(
                    &store,
                    &rendered.files["editions/2026-10-15/index.html"],
                    edition.date,
                    "2026-10-16".parse().unwrap(),
                    &story,
                    &corrected_article(),
                    "The page misnamed the <host>.",
                    Links::default(),
                )
                .unwrap(),
            )
            .unwrap();
            if also_today {
                let stories = page_part(&page, r#"<section class="stories">"#, "</section>");
                assert!(stories.contains(r#"<article><h3 id="2026-10-15-registration-delay-headline"><a href="/stories/2026-10-15-registration-delay/">Corrected &lt;title&gt;</a></h3><p class="standfirst">Corrected standfirst.</p><aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The page misnamed the &lt;host&gt;.</p></aside><p class="continue"><a href="/stories/2026-10-15-registration-delay/" aria-describedby="2026-10-15-registration-delay-headline">Continue reading</a></p></article>"#), "{stories}");
            } else {
                let talker = page_part(&page, r#"<article class="talker">"#, "</article>");
                assert!(talker.starts_with(r#"<article class="talker"><h2><a href="/stories/2026-10-15-registration-delay/">Corrected &lt;title&gt;</a></h2>"#), "{talker}");
                assert!(talker.contains(r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The page misnamed the &lt;host&gt;.</p></aside>"#), "{talker}");
            }
        }
    }

    #[test]
    fn a_corrected_block_replaces_the_footers_earlier_disclosure_with_the_standing_one() {
        let (_dir, store, edition, _articles) = fixture();
        let earlier = "Gazette is WeForge’s own open-source newspaper.";
        let original = format!(
            "{}{earlier}{}\n",
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Gazette — 2026-10-15</title><link rel="stylesheet" href="/site-old.css"></head><body><header><p><a href="/">Gazette</a></p><p class="edition">This is the paper of <time datetime="2026-10-15">Thursday, October 15, 2026</time>. <a href="/">Read today’s paper</a></p></header><main><article class="lead"><h1><a href="/stories/2026-10-15-client-arrives/">A client arrives</a></h1><p class="standfirst">S.</p><p class="byline">By Gazette · <time datetime="2026-10-15">October 15, 2026</time></p><p>Old text.</p></article></main><footer><p class="disclosure">"#,
            r#"</p><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer></body></html>"#,
        );
        let mut article = corrected_article();
        article.disclosure = None;
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original.as_bytes(),
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.lead.story,
                &article,
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            page_part(&page, "<footer>", "</footer>"),
            r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer>"#
        );
        assert_eq!(page.matches(doctrine::DISCLOSURE).count(), 1, "{page}");
        assert_eq!(page.matches(r#"class="disclosure""#).count(), 1, "{page}");
        assert!(!page.contains(earlier), "{page}");
        assert!(page.contains("Corrected &lt;title&gt;"), "{page}");
        assert!(page.ends_with("</html>\n"), "{page}");
    }

    #[test]
    fn a_corrected_block_on_a_page_whose_footer_has_no_disclosure_adds_the_standing_one() {
        let (_dir, store, edition, _articles) = fixture();
        let original = concat!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Gazette — 2026-10-15</title><link rel="stylesheet" href="/site-old.css"></head><body><header><p>Gazette</p><time datetime="2026-10-15">Thursday, October 15, 2026</time></header><main><article class="lead"><h1><a href="/stories/2026-10-15-client-arrives/">A client arrives</a></h1><p class="standfirst">S.</p><p class="byline">By Gazette · <time datetime="2026-10-15">Thursday, October 15, 2026</time></p><p>Old text.</p><p class="disclosure">Disclosed &lt;fully&gt;.</p></article></main><footer><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer></body></html>"#,
            "\n"
        );
        let mut article = corrected_article();
        article.disclosure = None;
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original.as_bytes(),
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.lead.story,
                &article,
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        let lead = page_part(&page, r#"<article class="lead">"#, "</article>");
        assert!(!lead.contains(r#"class="disclosure""#), "{lead}");
        assert!(page.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href="/editions/">"#), "{page}");
        assert!(!page.contains("Old text."), "{page}");
        assert_eq!(
            page_part(&page, "<header>", "</header>"),
            page_part(original, "<header>", "</header>")
        );
        assert!(
            page.contains(&format!(r#"href="/{}""#, stylesheet_name())),
            "{page}"
        );
        assert!(!page.contains("site-old.css"), "{page}");
        assert!(page.ends_with("</html>\n"), "{page}");
    }

    #[test]
    fn a_story_corrected_twice_carries_the_latest_notice() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let mut page = rendered.files["editions/2026-10-15/index.html"].clone();
        for notice in [
            "The page misnamed the <host>.",
            "The page gave the wrong date.",
        ] {
            page = correct_edition_page(
                &store,
                &page,
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.lead.story,
                &corrected_article(),
                notice,
                Links::default(),
            )
            .unwrap();
        }
        let page = String::from_utf8(page).unwrap();
        assert_eq!(page.matches(r#"<aside class="correction">"#).count(), 1);
        assert!(page.contains("The page gave the wrong date."), "{page}");
        assert!(!page.contains("The page misnamed the"), "{page}");
    }

    #[test]
    fn the_block_search_ignores_text_that_names_the_story() {
        let (_dir, store, edition, mut articles) = fixture();
        articles.insert(
            edition.lead.slug.clone(),
            Article::parse(&serde_json::to_vec(&serde_json::json!({
                "title": "A client arrives",
                "standfirst": "The standfirst.",
                "body": [{"type": "paragraph", "text": "</article> <a href=\"/stories/2026-10-15-registration-delay/\">", "citations": ["evidence/sources/one.json"]}],
                "disclosure": "Disclosed <fully>."
            })).unwrap()).unwrap(),
        );
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let original = &rendered.files["editions/2026-10-15/index.html"];
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original,
                edition.date,
                "2026-10-16".parse().unwrap(),
                &edition.talker.as_ref().unwrap().story,
                &corrected_article(),
                "The page misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            page_part(&page, r#"<article class="lead">"#, "</article>"),
            page_part(
                std::str::from_utf8(original).unwrap(),
                r#"<article class="lead">"#,
                "</article>"
            )
        );
        let talker = page_part(&page, r#"<article class="talker">"#, "</article>");
        assert!(talker.contains("Corrected &lt;title&gt;"), "{talker}");
        assert!(
            talker.contains("The page misnamed the &lt;host&gt;."),
            "{talker}"
        );
    }

    #[test]
    fn a_page_without_the_story_is_refused() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let problem = correct_edition_page(
            &store,
            &rendered.files["editions/2026-10-15/index.html"],
            edition.date,
            "2026-10-16".parse().unwrap(),
            &"2026-10-14-absent".parse().unwrap(),
            &corrected_article(),
            "The page misnamed the <host>.",
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("2026-10-14-absent"), "{problem}");
        assert!(problem.contains("2026-10-15"), "{problem}");
    }

    #[test]
    fn an_edition_refuses_conflicting_story_addresses_before_rendering() {
        let mut failures = Vec::new();
        for correction in [false, true] {
            let (_dir, store, mut edition, articles) = fixture();
            let second = if correction {
                edition.corrections.push(Corrected {
                    notice_id: "host".into(),
                    story: edition.lead.story.clone(),
                    article: Ref::new("corrected.json").unwrap(),
                    article_sha256: String::new(),
                    sources: vec![],
                    notice: "The host was misnamed.".into(),
                });
                "corrections[0]"
            } else {
                edition.talker.as_mut().unwrap().story = edition.lead.story.clone();
                "talker"
            };
            let result = render_edition(
                &store,
                &edition,
                &articles,
                &BTreeMap::new(),
                "https://gazette.example.invalid",
                &[],
                &BTreeMap::new(),
                EditionLinks::default(),
            );
            match result {
                Err(error)
                    if [edition.lead.story.as_str(), "lead", second]
                        .iter()
                        .all(|part| error.contains(part)) => {}
                other => failures.push(format!("lead and {second}: {:?}", other.map(|_| ()))),
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn the_front_page_carries_lead_talker_briefs_and_snapshot_in_order() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let mut expected = vec![
            "editions/2026-10-15/index.html".to_string(),
            "editions/index.html".into(),
            "evidence/assets/pixel.png".into(),
            "index.html".into(),
            "stories/2026-10-15-client-arrives/index.html".into(),
            "stories/2026-10-15-registration-delay/index.html".into(),
        ];
        expected.extend(crate::look::look().files.keys().cloned());
        expected.sort();
        assert_eq!(rendered.files.keys().cloned().collect::<Vec<_>>(), expected);
        let front = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let dated =
            String::from_utf8(rendered.files["editions/2026-10-15/index.html"].clone()).unwrap();
        assert!(front.contains(r#"<header><a class="nameplate" href="/">Gazette</a><p class="dateline"><time datetime="2026-10-15">Thursday, October 15, 2026</time></p></header>"#), "{front}");
        assert!(dated.contains(r#"<header><a class="nameplate" href="/">Gazette</a><p class="edition">This is the paper of <time datetime="2026-10-15">Thursday, October 15, 2026</time>. <a href="/">Read today’s paper</a></p></header>"#), "{dated}");
        assert_eq!(
            front.split("</header>").nth(1),
            dated.split("</header>").nth(1)
        );
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let positions: Vec<_> = [
            "<article class=\"lead\">",
            "<article class=\"talker\">",
            "In brief",
            "WeForge by the numbers",
            "Published by Gazette.",
        ]
        .iter()
        .map(|s| page.find(s).unwrap())
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]));
        assert!(page.contains("Thursday, October 15, 2026"));
        assert!(
            page.contains("<th>Commits</th><td>2764</td><td>+12</td>"),
            "{page}"
        );
        assert!(page.contains("<th>Signing keys</th><td>10</td><td>+0</td>"));
        assert!(page.contains("<th>Issues</th><td>4</td><td>-2</td>"));
        assert!(page.contains("<th>Proposed changes</th><td>5</td><td>+0</td>"));
        assert!(page.contains("<th>Release records</th><td>0</td><td>+0</td>"));
        let rows: Vec<_> = [
            "Signing keys",
            "Repositories",
            "Issues",
            "Proposed changes",
            "Commits",
            "Release records",
        ]
        .iter()
        .map(|label| page.find(&format!("<th>{label}</th>")).unwrap())
        .collect();
        assert!(rows.windows(2).all(|w| w[0] < w[1]));
        assert!(
            page.contains(r#"Change since <time datetime="2026-10-14">October 14, 2026</time>"#),
            "{page}"
        );
        assert!(
            page.contains("Source: WeForge’s published statistics, October 15, 2026, 12:00 UTC"),
            "{page}"
        );
        assert!(page.contains("Three repositories, no releases yet."));
        assert!(page.contains("Cache &lt;rules&gt;"));
        assert!(!page.contains("<today>"));
        assert!(page.contains("News &lt;today&gt;."));
        assert_eq!(page.matches("class=\"disclosure\"").count(), 2);
        let lead = page_part(&page, r#"<article class="lead">"#, "</article>");
        assert_eq!(
            lead.matches(r#"<p class="disclosure">Disclosed &lt;fully&gt;.</p>"#)
                .count(),
            1,
            "{lead}"
        );
        let talker = page_part(&page, r#"<article class="talker">"#, "</article>");
        assert!(!talker.contains(r#"class="disclosure""#), "{talker}");
        assert!(page.contains(
            r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href="/editions/">All editions</a></p>"#
        ), "{page}");
        assert!(
            !rendered
                .files
                .contains_key("stories/2026-10-15-cache-rules/index.html")
        );
    }

    #[test]
    fn each_story_prints_its_particular_stake_with_its_body() {
        let (_dir, store, edition, mut articles) = fixture();
        articles
            .get_mut(&edition.talker.as_ref().unwrap().slug)
            .unwrap()
            .disclosure = Some("The talker's subject is Gazette.".into());
        articles
            .get_mut(&edition.briefs[0].slug)
            .unwrap()
            .disclosure = Some("The brief's subject is Gazette.".into());
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        for path in ["index.html", "editions/2026-10-15/index.html"] {
            let page = String::from_utf8(rendered.files[path].clone()).unwrap();
            assert_eq!(page.matches("class=\"disclosure\"").count(), 4, "{page}");
            assert!(
                page.contains(
                    r#"<p class="disclosure">The talker's subject is Gazette.</p></article>"#
                ),
                "{page}"
            );
            assert!(
                page.contains(
                    r#"<p class="disclosure">The brief's subject is Gazette.</p></article>"#
                ),
                "{page}"
            );
            assert_eq!(
                page.matches("Disclosed &lt;fully&gt;.").count(),
                1,
                "{page}"
            );
            assert!(
                page.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p>"#),
                "{page}"
            );
        }
    }

    #[test]
    fn a_full_story_prints_its_correction_after_the_byline_and_before_the_body() {
        let (_dir, store, edition, articles) = fixture();
        for place in [Place::Lead, Place::Talker, Place::LongView] {
            let page = full_story(
                &store,
                &edition.lead.story,
                &articles[&edition.lead.slug],
                edition.date,
                place,
                Some(Notice {
                    text: "The host was <misnamed>.\n",
                    corrected: Some(time::macros::date!(2026 - 10 - 16)),
                }),
                Links::default(),
            )
            .unwrap()
            .into_string();
            assert!(page.contains(
                r#"</time></p><aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The host was &lt;misnamed&gt;.</p></aside><p>News &lt;today&gt;.</p>"#
            ), "{page}");
            assert!(
                page.ends_with(r#"<p class="disclosure">Disclosed &lt;fully&gt;.</p></article>"#),
                "{page}"
            );
        }
    }

    #[test]
    fn the_editions_list_has_its_own_title_and_leads_home() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let archive = String::from_utf8(rendered.files["editions/index.html"].clone()).unwrap();
        assert!(
            archive.contains("<title>Editions — Gazette</title>"),
            "{archive}"
        );
        assert!(
            archive.contains(r#"<header><a class="nameplate" href="/">Gazette</a></header>"#),
            "{archive}"
        );
        assert!(archive.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p>Published by Gazette.</p></footer>"#), "{archive}");
        assert!(!archive.contains("<title>Gazette — 2026-10-15</title>"));
    }

    #[test]
    fn an_edition_without_statistics_or_corrections_omits_those_places() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.snapshot = None;
        edition.talker = None;
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(!page.contains("Also today"), "{page}");
        assert!(page.contains("<section class=\"briefs\"><h2>In brief</h2>"));
        assert!(!page.contains("WeForge by the numbers"));
        assert!(!page.contains("Corrections"));
        assert!(!page.contains("class=\"talker\""));
    }

    #[test]
    fn a_lead_alone_prints_no_empty_section_and_the_footer_links_the_archive() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.talker = None;
        edition.briefs.clear();
        edition.snapshot.as_mut().unwrap().line = String::new();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(!page.contains("Also today"), "{page}");
        assert!(!page.contains("In brief"), "{page}");
        assert!(!page.contains("<p></p>"), "{page}");
        assert_eq!(page.matches("Source: WeForge").count(), 1, "{page}");
        assert!(
            page.contains(
                "<footer><p class=\"disclosure\">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href=\"/editions/\">All editions</a></p><p>Published by Gazette.</p></footer>"
            ),
            "{page}"
        );
        let (_dir, store, mut edition, articles) = fixture();
        edition.stories.extend(edition.talker.take());
        edition.briefs.clear();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<section class=\"stories\"><h2>Also today</h2>"));
        assert!(!page.contains("In brief"), "{page}");
    }

    #[test]
    fn a_correction_is_listed_on_the_front_page_and_its_page_left_to_the_release() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.corrections.push(Corrected {
            notice_id: "host".into(),
            story: "2026-10-14-old".parse().unwrap(),
            article: Ref::new("corrected.json").unwrap(),
            article_sha256: String::new(),
            sources: vec![],
            notice: "The host was <misnamed>.".into(),
        });
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        assert!(
            !rendered
                .files
                .keys()
                .any(|path| path.starts_with("stories/2026-10-14-old/"))
        );
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<section class=\"corrections\"><h2>Corrections</h2>"));
        assert!(page.contains("href=\"/stories/2026-10-14-old/\""));
        assert!(page.contains("The host was &lt;misnamed&gt;."));
    }

    #[test]
    fn a_brief_carries_its_story_marker_and_its_correction_replaces_it_in_place() {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let original = &rendered.files["editions/2026-10-15/index.html"];
        let text = std::str::from_utf8(original).unwrap();
        assert!(
            text.contains(
                r#"<article class="brief" id="2026-10-15-cache-rules"><h3>Cache &lt;rules&gt;</h3>"#
            ),
            "{text}"
        );
        let brief = &edition.briefs[0].story;
        let page = String::from_utf8(
            correct_edition_page(
                &store,
                original,
                edition.date,
                "2026-10-16".parse().unwrap(),
                brief,
                &corrected_article(),
                "The brief misnamed the <host>.",
                Links::default(),
            )
            .unwrap(),
        )
        .unwrap();
        let block = page_part(&page, r#"<article class="brief""#, "</article>");
        assert!(
            block.starts_with(r#"<article class="brief" id="2026-10-15-cache-rules"><h3>Corrected &lt;title&gt;</h3><aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The brief misnamed the &lt;host&gt;.</p></aside><p>Corrected &lt;text&gt;.</p>"#),
            "{block}"
        );
        assert!(
            block.ends_with(r#"<p class="disclosure">Disclosed &lt;fully&gt;.</p></article>"#),
            "{block}"
        );
        for (opening, closing) in [
            (r#"<article class="lead">"#, "</article>"),
            (r#"<article class="talker">"#, "</article>"),
            (r#"<section class="snapshot">"#, "</section>"),
            ("<footer>", "</footer>"),
        ] {
            assert_eq!(
                page_part(&page, opening, closing),
                page_part(text, opening, closing)
            );
        }
    }

    #[test]
    fn the_front_page_links_a_corrected_brief_on_its_dated_page() {
        let (_dir, store, mut edition, articles) = fixture();
        for story in ["2026-10-14-old", "2026-10-14-short"] {
            edition.corrections.push(Corrected {
                notice_id: story.into(),
                story: story.parse().unwrap(),
                article: Ref::new("corrected.json").unwrap(),
                article_sha256: String::new(),
                sources: vec![],
                notice: "The host was misnamed.".into(),
            });
        }
        let briefs = BTreeMap::from([(
            "2026-10-14-short".parse().unwrap(),
            "2026-10-14".parse().unwrap(),
        )]);
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &briefs,
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let corrections = page_part(&page, r#"<section class="corrections">"#, "</section>");
        assert!(
            corrections
                .contains(r#"<a href="/stories/2026-10-14-old/">Read the corrected story</a>"#),
            "{corrections}"
        );
        assert!(
            corrections.contains(
                r#"<a href="/editions/2026-10-14/#2026-10-14-short">Read the corrected brief</a>"#
            ),
            "{corrections}"
        );
    }

    #[test]
    fn the_snapshot_line_prints_as_plain_text() {
        assert_eq!(
            plain(
                "## **One** Radicle release, `v1`, per [the seed](https://seed.example.invalid)."
            ),
            "One Radicle release, v1, per the seed."
        );
        assert_eq!(plain("> - Patches doubled."), "Patches doubled.");
        assert_eq!(plain("-3 issues [closed]."), "-3 issues [closed].");
        assert_eq!(plain("**"), "");
        let (_dir, store, mut edition, articles) = fixture();
        edition.snapshot.as_mut().unwrap().line = "**3** repositories".into();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<p>3 repositories</p>"), "{page}");
    }

    fn snapshot_of(links: EditionLinks) -> String {
        let (_dir, store, edition, articles) = fixture();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            links,
        )
        .unwrap();
        let page = std::str::from_utf8(&rendered.files["index.html"]).unwrap();
        page_part(page, r#"<section class="snapshot">"#, "</section>").to_string()
    }

    #[test]
    fn the_snapshots_source_line_links_the_statistics_address() {
        let snapshot = snapshot_of(EditionLinks {
            statistics: Some("https://seed.example.invalid/stats.json"),
            ..EditionLinks::default()
        });
        assert!(
            snapshot.contains(r#"<p class="source-line">Source: <a href="https://seed.example.invalid/stats.json">WeForge’s published statistics</a>, October 15, 2026, 12:00 UTC</p>"#),
            "{snapshot}"
        );
    }

    #[test]
    fn the_snapshots_source_line_prints_as_before_with_no_address() {
        let snapshot = snapshot_of(EditionLinks::default());
        assert!(
            snapshot.contains(r#"<p class="source-line">Source: WeForge’s published statistics, October 15, 2026, 12:00 UTC</p>"#),
            "{snapshot}"
        );
        assert!(!snapshot.contains("<a "), "{snapshot}");
    }

    #[test]
    fn the_snapshots_prose_takes_no_link() {
        let snapshot = snapshot_of(EditionLinks {
            statistics: Some("https://seed.example.invalid/stats.json"),
            ..EditionLinks::default()
        });
        assert!(
            snapshot.contains("<p>Three repositories, no releases yet.</p>"),
            "{snapshot}"
        );
        assert_eq!(snapshot.matches("<a ").count(), 1, "{snapshot}");
    }

    #[test]
    fn the_snapshot_without_a_previous_edition_has_no_change() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.snapshot.as_mut().unwrap().previous = None;
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks::default(),
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<th>Commits</th><td>2764</td><td>—</td>"));
        assert!(!page.contains("Change since"));
    }

    #[test]
    fn write_a_preview_when_asked() {
        let Ok(dir) = std::env::var("GAZETTE_PREVIEW") else {
            eprintln!(
                "set GAZETTE_PREVIEW to a directory to write the fixture edition there for viewing"
            );
            return;
        };
        let (_store_dir, store, edition, mut articles) = fixture();
        // The preview shows a link in running text, under a table, under a
        // figure and under the snapshot.
        let lead = articles.get_mut(&edition.lead.slug).unwrap();
        lead.body.insert(
            1,
            serde_json::from_value(serde_json::json!({
                "type": "comparison",
                "headers": [{"text": "Client"}, {"text": "Arrives"}],
                "rows": [[{"text": "The first client"}, {"text": "Today"}]],
                "citations": ["evidence/sources/one.json"]
            }))
            .unwrap(),
        );
        if let Some(crate::article::Element::Figure { citations, .. }) = lead.body.last_mut() {
            citations.push("evidence/sources/two.json".into());
        }
        let mark = |article: &Article, address: &str, name: &str| {
            let allowed =
                crate::marks::Allowed::new([(address.to_string(), name.to_string())], [], "");
            let marks = crate::marks::ArticleMarks {
                links: vec![crate::marks::Link {
                    words: "News".into(),
                    address: address.into(),
                    occurrence: None,
                }],
            };
            crate::marks::check(article, &marks, &allowed).passed
        };
        let marks = BTreeMap::from([
            (
                edition.lead.story.clone(),
                mark(
                    &articles[&edition.lead.slug],
                    "https://example.org/one",
                    "Source one",
                ),
            ),
            (
                edition.briefs[0].story.clone(),
                mark(
                    &articles[&edition.briefs[0].slug],
                    "/stories/2026-10-15-client-arrives/",
                    "A client arrives",
                ),
            ),
        ]);
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
            &BTreeMap::new(),
            EditionLinks {
                marks: &marks,
                statistics: Some("https://seed.example.invalid/stats.json"),
                ..EditionLinks::default()
            },
        )
        .unwrap();
        // Cargo runs tests from the package directory; a relative directory
        // is taken from the repository root.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dir);
        let dir = dir.as_path();
        let relative = |text: &str| {
            text.replace("href=\"/", "href=\"")
                .replace("src=\"/", "src=\"")
        };
        std::fs::create_dir_all(dir.join("fonts")).unwrap();
        for (path, bytes) in &crate::look::look().files {
            if path.ends_with(".css") {
                std::fs::write(
                    dir.join(path),
                    std::str::from_utf8(bytes)
                        .unwrap()
                        .replace("url(\"/", "url(\""),
                )
                .unwrap();
            } else {
                std::fs::write(dir.join(path), bytes).unwrap();
            }
        }
        for (path, bytes) in rendered
            .files
            .iter()
            .filter(|(path, _)| path.starts_with("evidence/"))
        {
            std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), bytes).unwrap();
        }
        for (name, path) in [
            ("front", "index.html"),
            ("dated", "editions/2026-10-15/index.html"),
            ("story", "stories/2026-10-15-client-arrives/index.html"),
            ("editions", "editions/index.html"),
        ] {
            let page = relative(std::str::from_utf8(&rendered.files[path]).unwrap());
            std::fs::write(dir.join(format!("{name}.html")), page).unwrap();
        }
    }
}
