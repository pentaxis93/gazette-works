//! Renders the one article shape into a page, escaping every text by
//! construction with `maud`.

pub mod edition;
pub mod markdown;
pub mod notebook;

use crate::article::{Article, Element, ListStyle};
use crate::doctrine;
use crate::handover::SourceDescriptor;
use crate::ids::StoryId;
use crate::look;
use crate::marks::{self, Resolved};
use crate::png_check;
use crate::store::{Ref, Store};
use maud::{DOCTYPE, Markup, html};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::Path;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime, UtcOffset};

pub const MARKER: &str = ".gazette-render";
const MARKER_BYTES: &[u8] = b"gazette.render/1\n";

#[derive(Clone, Debug)]
pub struct Rendered {
    /// The look, the story page and every figure, keyed by release path.
    pub files: BTreeMap<String, Vec<u8>>,
    pub page: String,
    pub stylesheet: String,
    /// The article’s cited source URLs, in citation order.
    pub source_urls: Vec<String>,
}

pub fn stylesheet_name() -> String {
    look::look().stylesheet.clone()
}

pub(crate) fn head(title: &str) -> Markup {
    html! {
        head {
            meta charset="utf-8";
            meta name="viewport" content="width=device-width, initial-scale=1";
            title { (title) }
            (look::head_links())
        }
    }
}

pub fn not_found() -> Vec<u8> {
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            (head("Not found — Gazette"))
            body {
                header { a class="nameplate" href="/" { "Gazette" } }
                main {
                    p { "Gazette has no page at this address." }
                    nav {
                        a href="/" { "Today's paper" }
                        " · "
                        a href="/editions/" { "Editions" }
                    }
                }
                footer {
                    p class="disclosure" { (doctrine::DISCLOSURE) }
                    p { "Published by Gazette." }
                }
            }
        }
    };
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

pub fn page_path(story: &StoryId) -> String {
    format!("stories/{story}/index.html")
}

/// The house style for a date a reader sees: `October 16, 2026`.
pub fn long_date(date: Date) -> String {
    format!("{} {}, {}", date.month(), date.day(), date.year())
}

/// An edition's day in the house style: `Friday, October 16, 2026`.
pub fn edition_date(date: Date) -> String {
    format!("{}, {}", date.weekday(), long_date(date))
}

/// An RFC 3339 instant in the house style, in UTC:
/// `October 16, 2026, 14:00 UTC`. Text that is not such an instant is kept.
pub fn instant(text: &str) -> String {
    match OffsetDateTime::parse(text, &Rfc3339) {
        Ok(instant) => {
            let utc = instant.to_offset(UtcOffset::UTC);
            format!(
                "{}, {:02}:{:02} UTC",
                long_date(utc.date()),
                utc.hour(),
                utc.minute()
            )
        }
        Err(_) => text.to_string(),
    }
}

/// A public correction notice and the date of the edition that corrected
/// the story; a preview has no such date yet.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    pub text: &'a str,
    pub corrected: Option<Date>,
}

/// What the press lays over one article's page beyond its words: the links
/// of its running text, and the outside addresses the opening check found
/// dead, which the source lines under its tables and figures name in plain
/// text. The default carries no link and no dead address.
#[derive(Clone, Copy, Debug)]
pub struct Links<'a> {
    pub marks: &'a [Resolved],
    pub dead: &'a BTreeSet<String>,
}

pub(crate) static NO_ADDRESSES: BTreeSet<String> = BTreeSet::new();

impl Default for Links<'_> {
    fn default() -> Self {
        Links {
            marks: &[],
            dead: &NO_ADDRESSES,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Footer {
    Preview,
    Counts(notebook::Counts),
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    store: &Store,
    article: &Article,
    story: &StoryId,
    base_url: &str,
    notice: Option<Notice>,
    published: Option<Date>,
    footer: Footer,
    links: Links,
) -> Result<Rendered, String> {
    let sources = resolve_sources(store, &article.citations())?;
    let figures = resolve_figures(store, article)?;
    let blocks = article_blocks(article, &sources, links);
    let stylesheet = stylesheet_name();
    let head = head(&format!("{} — Gazette", article.title));
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            (head)
            body {
                header {
                    a class="nameplate" href="/" { "Gazette" }
                    p class="dateline" { (base_url) }
                }
                main {
                    article {
                        h1 { (article.title) }
                        p class="standfirst" { (article.standfirst) }
                        p class="byline" {
                            "By Gazette"
                            @if let Some(date) = published {
                                " · " time datetime=(date) { (long_date(date)) }
                            }
                        }
                        @if let Some(notice) = notice {
                            (correction(notice.text, notice.corrected))
                        }
                        @for block in &blocks { (block) }
                        @if let Some(disclosure) = &article.disclosure {
                            p class="disclosure" { (disclosure) }
                        }
                    }
                }
                footer {
                    p class="disclosure" { (doctrine::DISCLOSURE) }
                    p class="notebook" {
                        a href={ "/" (notebook::notebook_path(story).trim_end_matches("index.html")) } { "How this story was reported" }
                        @if let Footer::Counts(counts) = footer {
                            " · " (counts.sources) " "
                            @if counts.sources == 1 { "source" } @else { "sources" }
                            " · "
                            @match counts.interviews {
                                0 => { "no interviews" },
                                1 => { "1 interview" },
                                count => { (count) " interviews" },
                            }
                            " · checked by standards"
                        }
                    }
                    p { "Published by Gazette." }
                }
            }
        }
    };
    let page_path = page_path(story);
    let mut files = figures;
    files.extend(look::look().files.clone());
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    files.insert(page_path.clone(), bytes);
    Ok(Rendered {
        files,
        page: page_path,
        stylesheet,
        source_urls: sources
            .into_iter()
            .map(|source| source.public_url)
            .collect(),
    })
}

pub(crate) fn correction(notice: &str, corrected: Option<Date>) -> Markup {
    html! {
        aside class="correction" {
            h2 {
                "Correction"
                @if let Some(date) = corrected {
                    ": " time datetime=(date) { (long_date(date)) }
                }
            }
            p { (notice.trim()) }
        }
    }
}

/// Renders the article at `article` into `output`, replacing an earlier render
/// there, and copies the article beside the page.
pub fn render_to_directory(
    store: &Store,
    article: &Path,
    story: &StoryId,
    output: &Path,
    base_url: &str,
    notice: Option<&str>,
) -> Result<Rendered, String> {
    let bytes = fs::read(article)
        .map_err(|error| format!("{} cannot be read: {error}", article.display()))?;
    render_bytes_to_directory(store, &bytes, story, output, base_url, notice)
}

/// Renders an article given as its file's bytes into `output`, as
/// `render_to_directory` does.
pub fn render_bytes_to_directory(
    store: &Store,
    bytes: &[u8],
    story: &StoryId,
    output: &Path,
    base_url: &str,
    notice: Option<&str>,
) -> Result<Rendered, String> {
    let (parsed, _) = Article::parse_retained(bytes)?;
    let notice = notice.map(|text| Notice {
        text,
        corrected: None,
    });
    let rendered = render(
        store,
        &parsed,
        story,
        base_url,
        notice,
        None,
        Footer::Preview,
        Links::default(),
    )?;
    install(output, &rendered.files, bytes)?;
    Ok(rendered)
}

/// Every problem the held evidence has with an article's citations and
/// figures, one sentence each. A citation or asset that is not a
/// newsroom-relative path is left to the article's own rules to name.
pub fn evidence_problems(store: &Store, article: &Article) -> Vec<String> {
    let citations = article
        .citations()
        .into_iter()
        .filter(|reference| Ref::new(*reference).is_ok())
        .filter_map(|reference| resolve_source(store, reference).err());
    let figures = article
        .figures()
        .into_iter()
        .filter(|asset| Ref::new(*asset).is_ok())
        .filter_map(|asset| resolve_figure(store, asset).err());
    citations.chain(figures).collect()
}

/// The blocks of an article's body, each text of its running text carrying
/// the links laid over it. A link that does not resolve against the article
/// is not printed.
fn article_blocks(article: &Article, sources: &[SourceDescriptor], links: Links) -> Vec<Markup> {
    let order = article.citations();
    let sources = Sources {
        cited: order.iter().copied().zip(sources).collect(),
        dead: links.dead,
    };
    let laid = laid(article, links.marks);
    article
        .body
        .iter()
        .enumerate()
        .map(|(index, element)| block(element, index, &sources, &laid))
        .collect()
}

/// The held sources an article cites, by citation, and the addresses found
/// dead.
struct Sources<'a> {
    cited: BTreeMap<&'a str, &'a SourceDescriptor>,
    dead: &'a BTreeSet<String>,
}

/// Each link's span and address, by the place of the text it stands in.
type Laid<'a> = BTreeMap<marks::Place, Vec<(Range<usize>, &'a str)>>;

fn laid<'a>(article: &Article, links: &'a [Resolved]) -> Laid<'a> {
    let texts = marks::running_text(article);
    let mut laid = Laid::new();
    for link in links {
        let Some(passage) = texts.get(link.text) else {
            continue;
        };
        if passage.text.get(link.span.clone()) != Some(link.link.words.as_str()) {
            continue;
        }
        laid.entry(passage.place)
            .or_default()
            .push((link.span.clone(), link.link.address.as_str()));
    }
    laid
}

/// A text of the running text as its plain runs and its linked runs, every
/// run escaped.
fn linked(text: &str, place: marks::Place, laid: &Laid) -> Markup {
    let spans = laid.get(&place).map_or(&[][..], Vec::as_slice);
    html! {
        @for run in marks::lay(text, spans) {
            @if let Some(address) = run.link { a href=(address) { (run.text) } }
            @else { (run.text) }
        }
    }
}

/// The line under a table or a figure naming each source it cites once, each
/// linked to its public address unless the address was found dead.
fn source_line<'a>(citations: impl Iterator<Item = &'a String>, sources: &Sources) -> Markup {
    let mut seen = HashSet::new();
    let named: Vec<&SourceDescriptor> = citations
        .filter(|citation| seen.insert(citation.as_str()))
        .map(|citation| sources.cited[citation.as_str()])
        .collect();
    html! {
        @if !named.is_empty() {
            p class="source-line" {
                "Source: "
                @for (index, source) in named.iter().enumerate() {
                    @if index > 0 { "; " }
                    @if sources.dead.contains(&source.public_url) { (source.description) }
                    @else { a href=(source.public_url) { (source.description) } }
                }
            }
        }
    }
}

fn block(element: &Element, index: usize, sources: &Sources, laid: &Laid) -> Markup {
    use marks::Place;
    match element {
        Element::Paragraph { text, .. } => {
            html! { p { (linked(text, Place::Paragraph { element: index }, laid)) } }
        }
        Element::Heading { text, level, .. } => match level {
            2 => html! { h2 { (text) } },
            3 => html! { h3 { (text) } },
            _ => html! { h4 { (text) } },
        },
        Element::List { style, items, .. } => {
            let items = html! {
                @for (item, cell) in items.iter().enumerate() {
                    li { (linked(&cell.text, Place::Item { element: index, item }, laid)) }
                }
            };
            match style {
                ListStyle::Ordered => html! { ol { (items) } },
                ListStyle::Unordered => html! { ul { (items) } },
            }
        }
        Element::Comparison {
            headers,
            rows,
            citations,
        } => {
            let trailing = source_line(
                headers
                    .iter()
                    .chain(rows.iter().flatten())
                    .flat_map(|cell| &cell.citations)
                    .chain(citations),
                sources,
            );
            html! {
                div class="comparison" {
                    table {
                        thead { tr { @for header in headers { th { (header.text) } } } }
                        tbody { @for (row, cells) in rows.iter().enumerate() { tr {
                            @for (column, cell) in cells.iter().enumerate() {
                                td { (linked(&cell.text, Place::Cell { element: index, row, column }, laid)) }
                            }
                        } } }
                    }
                }
                (trailing)
            }
        }
        Element::Figure {
            asset,
            alt,
            caption,
            citations,
        } => {
            let trailing = source_line(citations.iter(), sources);
            html! {
                figure {
                    img src={ "/" (asset) } alt=(alt);
                    figcaption { (linked(caption, Place::Caption { element: index }, laid)) }
                }
                (trailing)
            }
        }
    }
}

fn resolve_sources(store: &Store, order: &[&str]) -> Result<Vec<SourceDescriptor>, String> {
    order
        .iter()
        .map(|reference| resolve_source(store, reference))
        .collect()
}

pub(crate) fn resolve_source(store: &Store, reference: &str) -> Result<SourceDescriptor, String> {
    if !reference.starts_with("evidence/") || !reference.ends_with(".json") {
        return Err(format!(
            "citation {reference} is not a held source descriptor under evidence/"
        ));
    }
    let descriptor_ref = Ref::new(reference).map_err(|error| error.to_string())?;
    let bytes = store
        .read_if_present(&descriptor_ref)
        .map_err(|error| format!("cannot read held source descriptor {reference}: {error}"))?
        .ok_or_else(|| format!("held source descriptor {reference} is missing"))?;
    let descriptor =
        SourceDescriptor::parse(&bytes).map_err(|problem| format!("{reference}: {problem}"))?;
    if !descriptor.file.starts_with("evidence/") {
        return Err(format!(
            "{reference} names a file outside evidence/: {}",
            descriptor.file
        ));
    }
    let file = Ref::new(descriptor.file.as_str()).map_err(|error| error.to_string())?;
    if !store.exists(&file).map_err(|error| error.to_string())? {
        return Err(format!(
            "{reference} names {}, which is missing",
            descriptor.file
        ));
    }
    Ok(descriptor)
}

/// Each figure the article prints, read from held evidence and checked.
pub(crate) fn resolve_figures(
    store: &Store,
    article: &Article,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    article
        .figures()
        .into_iter()
        .map(|asset| Ok((asset.to_string(), resolve_figure(store, asset)?)))
        .collect()
}

fn resolve_figure(store: &Store, asset: &str) -> Result<Vec<u8>, String> {
    if !asset.starts_with("evidence/") || !asset.ends_with(".png") {
        return Err(format!(
            "figure asset {asset} must be a held PNG under evidence/"
        ));
    }
    let reference = Ref::new(asset).map_err(|error| error.to_string())?;
    let bytes = store
        .read_if_present(&reference)
        .map_err(|error| format!("cannot read figure asset {asset}: {error}"))?
        .ok_or_else(|| format!("figure asset {asset} is missing"))?;
    png_check::check(&bytes).map_err(|problem| format!("figure asset {asset}: {problem}"))?;
    Ok(bytes)
}

/// Builds the render in a staging directory beside `output`, then renames it
/// over `output`. An existing, non-empty `output` is replaced only when it
/// carries the render marker.
fn install(output: &Path, files: &BTreeMap<String, Vec<u8>>, article: &[u8]) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = output
        .file_name()
        .ok_or_else(|| format!("{} does not name a directory", output.display()))?
        .to_string_lossy()
        .into_owned();
    let fail =
        |error: std::io::Error| format!("cannot write the render at {}: {error}", output.display());
    let replacing = match fs::symlink_metadata(output) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
            return Err(format!("{} is not a directory", output.display()));
        }
        Ok(_) => {
            let empty = fs::read_dir(output).map_err(fail)?.next().is_none();
            let owned = fs::read(output.join(MARKER)).is_ok_and(|bytes| bytes == MARKER_BYTES);
            if !empty && !owned {
                return Err(format!("{} is not Gazette render output", output.display()));
            }
            !empty
        }
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(fail(error)),
    };
    fs::create_dir_all(parent).map_err(fail)?;
    let staging = tempfile::Builder::new()
        .prefix(&format!(".{name}.gazette-render-"))
        .tempdir_in(parent)
        .map_err(fail)?;
    for (path, bytes) in files {
        let target = staging.path().join(path);
        fs::create_dir_all(target.parent().expect("release paths have a parent")).map_err(fail)?;
        fs::write(&target, bytes).map_err(fail)?;
    }
    fs::write(staging.path().join("article.json"), article).map_err(fail)?;
    fs::write(staging.path().join(MARKER), MARKER_BYTES).map_err(fail)?;
    let staging = staging.keep();
    if replacing {
        let previous = tempfile::Builder::new()
            .prefix(&format!(".{name}.gazette-previous-"))
            .tempdir_in(parent)
            .map_err(fail)?
            .keep();
        fs::remove_dir(&previous).map_err(fail)?;
        fs::rename(output, &previous).map_err(fail)?;
        if let Err(error) = fs::rename(&staging, output) {
            let _ = fs::rename(&previous, output);
            let _ = fs::remove_dir_all(&staging);
            return Err(fail(error));
        }
        let _ = fs::remove_dir_all(&previous);
    } else if let Err(error) = fs::rename(&staging, output) {
        let _ = fs::remove_dir_all(&staging);
        return Err(fail(error));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::{self, Allowed, ArticleMarks, Link};
    use crate::store::Ref;
    use time::macros::date;

    fn pixel() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 1, 1);
            encoder.set_color(png::ColorType::Grayscale);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[128]).unwrap();
        }
        out
    }

    fn newsroom() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let r = |value: &str| Ref::new(value).unwrap();
        store
            .write_once(&r("evidence/held/one"), b"captured one\n")
            .unwrap();
        store
            .write_once(&r("evidence/held/two"), b"captured two\n")
            .unwrap();
        store
            .write_once(&r("evidence/assets/pixel.png"), &pixel())
            .unwrap();
        for (name, file, revision) in [
            ("one", "evidence/held/one", Some("abc123")),
            ("two", "evidence/held/two", None),
        ] {
            let descriptor = SourceDescriptor {
                public_url: format!("https://example.org/{name}"),
                captured_at: "2026-09-27T00:00:00Z".into(),
                description: format!("Source {name}"),
                file: file.into(),
                pointer: None,
                revision: revision.map(String::from),
            };
            store
                .write_json_once(&r(&format!("evidence/sources/{name}.json")), &descriptor)
                .unwrap();
        }
        (dir, store)
    }

    fn article(body: &str) -> Article {
        let text = format!(
            r#"{{"title":"The code moves <house>","standfirst":"S","body":{body},"disclosure":"D"}}"#
        );
        Article::parse(text.as_bytes()).unwrap()
    }

    fn story() -> StoryId {
        "story-1".parse().unwrap()
    }

    const BODY: &str = r#"[
      {"type":"paragraph","text":"First.","citations":["evidence/sources/one.json"]},
      {"type":"paragraph","text":"Again.","citations":["evidence/sources/one.json"]},
      {"type":"list","style":"unordered","items":[{"text":"Item"}],"citations":["evidence/sources/two.json"]},
      {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel."}
    ]"#;

    fn page(rendered: &Rendered) -> String {
        String::from_utf8(rendered.files[&rendered.page].clone()).unwrap()
    }

    /// The marks that pass for `links`, every address allowed.
    fn checked(article: &Article, links: &[(&str, &str)]) -> Vec<Resolved> {
        let links: Vec<Link> = links
            .iter()
            .map(|(words, address)| Link {
                words: words.to_string(),
                address: address.to_string(),
                occurrence: None,
            })
            .collect();
        let allowed = Allowed::new(
            links
                .iter()
                .map(|link| (link.address.clone(), link.words.clone())),
            [],
            "/stories/story-1/",
        );
        let checked = marks::check(article, &ArticleMarks { links }, &allowed);
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        checked.passed
    }

    fn render_with(store: &Store, article: &Article, links: &[Resolved]) -> String {
        page(
            &render(
                store,
                article,
                &story(),
                "https://g.invalid",
                None,
                None,
                Footer::Preview,
                Links {
                    marks: links,
                    ..Links::default()
                },
            )
            .unwrap(),
        )
    }

    const LINKED: &str = r#"[
      {"type":"paragraph","text":"Escape Wheel ships faces."},
      {"type":"list","style":"unordered","items":[{"text":"Cupel ticks"}]},
      {"type":"comparison","headers":[{"text":"Face"}],"rows":[[{"text":"Panthera waits"}]]},
      {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"Pujie in one pixel."}
    ]"#;

    #[test]
    fn a_story_page_carries_its_links_over_its_words() {
        let (_dir, store) = newsroom();
        let article = article(LINKED);
        let pairs = [
            ("Escape Wheel", "https://example.org/one"),
            ("Cupel", "https://example.org/two"),
            ("Panthera", "/stories/story-2/"),
            ("Pujie", "/editions/2026-11-28/"),
        ];
        let html = render_with(&store, &article, &checked(&article, &pairs));
        for expected in [
            r#"<p><a href="https://example.org/one">Escape Wheel</a> ships faces.</p>"#,
            r#"<li><a href="https://example.org/two">Cupel</a> ticks</li>"#,
            r#"<td><a href="/stories/story-2/">Panthera</a> waits</td>"#,
            r#"<figcaption><a href="/editions/2026-11-28/">Pujie</a> in one pixel.</figcaption>"#,
        ] {
            assert!(html.contains(expected), "{expected}\n{html}");
        }
        let mut unlinked = html.clone();
        for (words, address) in pairs {
            unlinked = unlinked.replace(&format!(r#"<a href="{address}">{words}</a>"#), words);
        }
        assert_eq!(unlinked, render_with(&store, &article, &[]));
    }

    #[test]
    fn a_linked_text_is_still_escaped() {
        let (_dir, store) = newsroom();
        let article = article(r#"[{"type":"paragraph","text":"Use <b> & Co, then <i> & more."}]"#);
        let html = render_with(
            &store,
            &article,
            &checked(
                &article,
                &[("<b> & Co", "https://example.org/one?a=1&b=2\"")],
            ),
        );
        assert!(
            html.contains(r#"<p>Use <a href="https://example.org/one?a=1&amp;b=2&quot;">&lt;b&gt; &amp; Co</a>, then &lt;i&gt; &amp; more.</p>"#),
            "{html}"
        );
        assert!(!html.contains("<b>") && !html.contains("<i>"), "{html}");
    }

    #[test]
    fn one_of_gazettes_own_pages_is_linked_as_a_path() {
        let (_dir, store) = newsroom();
        let article = article(
            r#"[{"type":"paragraph","text":"It follows today’s lead and a brief of the day before."}]"#,
        );
        let html = render_with(
            &store,
            &article,
            &checked(
                &article,
                &[
                    ("today’s lead", "/stories/2026-11-28-lead/"),
                    ("a brief", "/editions/2026-11-27/#2026-11-27-a-brief"),
                ],
            ),
        );
        assert!(
            html.contains(r#"<p>It follows <a href="/stories/2026-11-28-lead/">today’s lead</a> and <a href="/editions/2026-11-27/#2026-11-27-a-brief">a brief</a> of the day before.</p>"#),
            "{html}"
        );
        assert!(!html.contains("https://g.invalid/stories/2026-11-28-lead/"));
    }

    #[test]
    fn a_heading_a_column_header_and_the_disclosure_take_no_link() {
        let (_dir, store) = newsroom();
        let text = r#"{"title":"Cupel","standfirst":"Cupel","body":[
          {"type":"heading","level":2,"text":"Cupel"},
          {"type":"comparison","headers":[{"text":"Cupel"}],"rows":[[{"text":"A cell"}]]},
          {"type":"paragraph","text":"Cupel ticks."}
        ],"disclosure":"Cupel"}"#;
        let article = Article::parse(text.as_bytes()).unwrap();
        let mut links = checked(&article, &[("Cupel", "https://example.org/one")]);
        // A mark that does not resolve against the article is not printed.
        links.push(Resolved {
            mark: 1,
            link: Link {
                words: "Other".into(),
                address: "https://example.org/two".into(),
                occurrence: None,
            },
            text: 0,
            span: 0..5,
        });
        links.push(Resolved {
            mark: 2,
            link: Link {
                words: "A cell".into(),
                address: "https://example.org/two".into(),
                occurrence: None,
            },
            text: 7,
            span: 0..6,
        });
        let html = render_with(&store, &article, &links);
        for expected in [
            "<h1>Cupel</h1>",
            r#"<p class="standfirst">Cupel</p>"#,
            "<h2>Cupel</h2>",
            "<th>Cupel</th>",
            "<td>A cell</td>",
            r#"<p><a href="https://example.org/one">Cupel</a> ticks.</p>"#,
            r#"<p class="disclosure">Cupel</p>"#,
        ] {
            assert!(html.contains(expected), "{expected}\n{html}");
        }
        assert_eq!(html.matches("<a href=\"https://example.org").count(), 1);
    }

    #[test]
    fn a_page_with_no_marks_is_byte_for_byte_the_page_before() {
        let (_dir, store) = newsroom();
        let body = r#"[
          {"type":"paragraph","text":"First <one> & more.","citations":["evidence/sources/one.json"]},
          {"type":"heading","level":2,"text":"A heading"},
          {"type":"list","style":"ordered","items":[{"text":"Item"}],"citations":["evidence/sources/two.json"]},
          {"type":"comparison","headers":[{"text":"Header"}],"rows":[[{"text":"Cell"}]]},
          {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel."}
        ]"#;
        let rendered = render(
            &store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        let start = html.find("<article>").unwrap();
        let end = html.find("</article>").unwrap() + "</article>".len();
        assert_eq!(
            &html[start..end],
            r#"<article><h1>The code moves &lt;house&gt;</h1><p class="standfirst">S</p><p class="byline">By Gazette</p><p>First &lt;one&gt; &amp; more.</p><h2>A heading</h2><ol><li>Item</li></ol><div class="comparison"><table><thead><tr><th>Header</th></tr></thead><tbody><tr><td>Cell</td></tr></tbody></table></div><figure><img src="/evidence/assets/pixel.png" alt="A pixel"><figcaption>One pixel.</figcaption></figure><p class="disclosure">D</p></article>"#
        );
    }

    #[test]
    fn the_notebook_footer_uses_the_folders_counts_and_pluralizes_them() {
        let (_dir, store) = newsroom();
        for (sources, interviews, line) in [
            (2, 1, "2 sources · 1 interview"),
            (1, 0, "1 source · no interviews"),
            (0, 2, "0 sources · 2 interviews"),
        ] {
            let rendered = render(
                &store,
                &article(BODY),
                &story(),
                "https://g.invalid",
                None,
                None,
                Footer::Counts(notebook::Counts {
                    sources,
                    interviews,
                }),
                Links::default(),
            )
            .unwrap();
            let page = page(&rendered);
            assert!(page.contains(&format!(r#"<p class="notebook"><a href="/stories/story-1/notebook/">How this story was reported</a> · {line} · checked by standards</p>"#)), "{page}");
            assert!(
                !rendered
                    .files
                    .contains_key("stories/story-1/sources/index.html")
            );
        }
    }

    #[test]
    fn a_page_carries_every_part_in_order_and_escapes_text() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://gazette.example.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        assert_eq!(rendered.page, "stories/story-1/index.html");
        assert!(html.contains("The code moves &lt;house&gt;"), "{html}");
        assert!(!html.contains("<house>"));
        assert!(html.contains(r#"<p class="byline">By Gazette</p>"#));
        assert!(!html.contains("<time"));
        assert!(html.contains(&format!(r#"href="/{}""#, stylesheet_name())));
        let order = [
            "standfirst",
            "First.",
            "disclosure",
            "How this story was reported",
            "Published by Gazette.",
        ];
        let positions: Vec<usize> = order.iter().map(|part| html.find(part).unwrap()).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{positions:?}"
        );
        let mut expected = vec![
            "evidence/assets/pixel.png".to_string(),
            rendered.page.clone(),
        ];
        expected.extend(crate::look::look().files.keys().cloned());
        expected.sort();
        assert_eq!(rendered.files.keys().cloned().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn every_page_preloads_the_body_face_then_links_the_stylesheet() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        let links = crate::look::head_links().into_string();
        assert!(html.contains(&format!("</title>{links}</head>")), "{html}");
        for path in crate::look::look().files.keys() {
            assert!(rendered.files.contains_key(path), "{path}");
        }
    }

    #[test]
    fn the_story_page_carries_attribution_only_in_its_sentences() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        assert!(
            html.contains(r#"<header><a class="nameplate" href="/">Gazette</a><p class="dateline">https://g.invalid</p></header>"#),
            "{html}"
        );
        assert!(!html.contains("citation-marker"));
        assert!(!html.contains("<h2>Sources</h2>"));
        assert!(!html.contains("Uncertainty"));
        assert!(html.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p class="notebook"><a href="/stories/story-1/notebook/">How this story was reported</a></p><p>Published by Gazette.</p></footer>"#), "{html}");
        assert!(
            html.contains(r#"<p class="disclosure">D</p></article>"#),
            "{html}"
        );
        assert_eq!(html.matches("How this story was reported</a>").count(), 1);
        assert!(
            !rendered
                .files
                .contains_key("stories/story-1/sources/index.html")
        );
        assert_eq!(
            rendered.source_urls,
            ["https://example.org/one", "https://example.org/two"]
        );
    }

    #[test]
    fn a_table_or_figure_links_each_source_it_names_once() {
        let (_dir, store) = newsroom();
        let body = r#"[
            {"type":"comparison","headers":[{"text":"Header","citations":["evidence/sources/one.json"]}],
             "rows":[[{"text":"Cell","citations":["evidence/sources/one.json","evidence/sources/two.json"]}]]},
            {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel.",
             "citations":["evidence/sources/two.json","evidence/sources/two.json"]}
        ]"#;
        let rendered = render(
            &store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        let table_line = r#"<p class="source-line">Source: <a href="https://example.org/one">Source one</a>; <a href="https://example.org/two">Source two</a></p>"#;
        let figure_line = r#"<p class="source-line">Source: <a href="https://example.org/two">Source two</a></p>"#;
        assert_eq!(html.matches(table_line).count(), 1, "{html}");
        assert_eq!(html.matches(figure_line).count(), 1, "{html}");
        assert!(html.contains(&format!("</table></div>{table_line}")));
        assert!(html.contains(&format!("</figure>{figure_line}")));
        let paragraphs =
            r#"[{"type":"paragraph","text":"P","citations":["evidence/sources/one.json"]}]"#;
        let rendered = render(
            &store,
            &article(paragraphs),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        assert!(!page(&rendered).contains("source-line"));
    }

    #[test]
    fn a_dead_source_is_named_in_plain_text_under_its_table() {
        let (_dir, store) = newsroom();
        let body = r#"[
            {"type":"comparison","headers":[{"text":"Header"}],
             "rows":[[{"text":"Cell","citations":["evidence/sources/one.json","evidence/sources/two.json"]}]]},
            {"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel.",
             "citations":["evidence/sources/one.json"]}
        ]"#;
        let dead = BTreeSet::from(["https://example.org/one".to_string()]);
        let rendered = render(
            &store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links {
                dead: &dead,
                ..Links::default()
            },
        )
        .unwrap();
        let html = page(&rendered);
        assert!(
            html.contains(r#"</table></div><p class="source-line">Source: Source one; <a href="https://example.org/two">Source two</a></p>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"</figure><p class="source-line">Source: Source one</p>"#),
            "{html}"
        );
        assert!(
            !html.contains(r#"href="https://example.org/one""#),
            "{html}"
        );
    }

    #[test]
    fn a_page_with_no_marks_no_table_and_no_figure_is_the_page_before() {
        let (_dir, store) = newsroom();
        let body = r#"[
          {"type":"paragraph","text":"First <one> & more.","citations":["evidence/sources/one.json"]},
          {"type":"heading","level":3,"text":"A heading","citations":["evidence/sources/two.json"]},
          {"type":"list","style":"unordered","items":[{"text":"Item","citations":["evidence/sources/one.json"]}],"citations":["evidence/sources/two.json"]}
        ]"#;
        let html = page(
            &render(
                &store,
                &article(body),
                &story(),
                "https://g.invalid",
                None,
                None,
                Footer::Preview,
                Links::default(),
            )
            .unwrap(),
        );
        let start = html.find("<article>").unwrap();
        let end = html.find("</article>").unwrap() + "</article>".len();
        assert_eq!(
            &html[start..end],
            r#"<article><h1>The code moves &lt;house&gt;</h1><p class="standfirst">S</p><p class="byline">By Gazette</p><p>First &lt;one&gt; &amp; more.</p><h3>A heading</h3><ul><li>Item</li></ul><p class="disclosure">D</p></article>"#
        );
        assert!(!html.contains(r#"<a href="https"#), "{html}");
    }

    #[test]
    fn a_retained_article_renders_without_an_uncertainty_section() {
        let (_dir, store) = newsroom();
        let mut value = serde_json::to_value(article(BODY)).unwrap();
        value["uncertainty"] = "A retained qualification.".into();
        let (article, uncertainty) =
            Article::parse_retained(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(uncertainty.as_deref(), Some("A retained qualification."));
        let rendered = render(
            &store,
            &article,
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        assert!(!page(&rendered).contains("Uncertainty"));
        assert!(!page(&rendered).contains("A retained qualification."));
    }

    #[test]
    fn instants_print_in_the_house_style_in_utc() {
        assert_eq!(
            instant("2026-10-15T23:56:54+02:00"),
            "October 15, 2026, 21:56 UTC"
        );
        assert_eq!(
            instant("2026-10-14T23:56:54Z"),
            "October 14, 2026, 23:56 UTC"
        );
        assert_eq!(instant("yesterday"), "yesterday");
        assert_eq!(
            edition_date(date!(2026 - 10 - 16)),
            "Friday, October 16, 2026"
        );
    }

    #[test]
    fn a_publication_date_and_a_correction_appear_on_the_page() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            Some(Notice {
                text: "The page said Tuesday.\n",
                corrected: Some(date!(2026 - 10 - 16)),
            }),
            Some(date!(2026 - 10 - 01)),
            Footer::Preview,
            Links::default(),
        )
        .unwrap();
        let html = page(&rendered);
        assert!(
            html.contains(r#"By Gazette · <time datetime="2026-10-01">October 1, 2026</time>"#),
            "{html}"
        );
        assert!(html.contains(
            r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>The page said Tuesday.</p></aside>"#
        ), "{html}");
        let preview = correction("The page said Tuesday.", None).into_string();
        assert_eq!(
            preview,
            r#"<aside class="correction"><h2>Correction</h2><p>The page said Tuesday.</p></aside>"#
        );
    }

    #[test]
    fn citations_and_figures_must_resolve_to_held_evidence() {
        let (dir, store) = newsroom();
        let refusals = [
            (
                r#"[{"type":"paragraph","text":"P","citations":["evidence/sources/absent.json"]}]"#,
                "missing",
            ),
            (
                r#"[{"type":"paragraph","text":"P","citations":["sources/one.json"]}]"#,
                "held source descriptor",
            ),
            (
                r#"[{"type":"figure","asset":"evidence/held/one","alt":"A","caption":"C"}]"#,
                "held PNG",
            ),
            (
                r#"[{"type":"figure","asset":"evidence/assets/absent.png","alt":"A","caption":"C"}]"#,
                "missing",
            ),
        ];
        for (body, named) in refusals {
            let problem = render(
                &store,
                &article(body),
                &story(),
                "https://g.invalid",
                None,
                None,
                Footer::Preview,
                Links::default(),
            )
            .unwrap_err();
            assert!(problem.contains(named), "{body}: {problem}");
        }
        let outside = SourceDescriptor {
            public_url: "https://example.org/x".into(),
            captured_at: "t".into(),
            description: "d".into(),
            file: "held/x".into(),
            pointer: None,
            revision: None,
        };
        store
            .write_json_once(
                &Ref::new("evidence/sources/outside.json").unwrap(),
                &outside,
            )
            .unwrap();
        let body =
            r#"[{"type":"paragraph","text":"P","citations":["evidence/sources/outside.json"]}]"#;
        let problem = render(
            &store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("outside evidence"), "{problem}");
        std::fs::write(dir.path().join("evidence/assets/bad.png"), b"not a png").unwrap();
        let body =
            r#"[{"type":"figure","asset":"evidence/assets/bad.png","alt":"A","caption":"C"}]"#;
        let problem = render(
            &store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("not a PNG"), "{problem}");
    }

    #[test]
    fn symlinked_evidence_reports_the_symlink_refusal_instead_of_missing() {
        let (dir, store) = newsroom();
        let held = dir.path().join("evidence/held/one");
        let captured = dir.path().join("captured-one");
        std::fs::rename(&held, &captured).unwrap();
        std::os::unix::fs::symlink(&captured, &held).unwrap();
        let problem = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("symlink"), "{problem}");
        assert!(!problem.contains("missing"), "{problem}");

        let descriptor = dir.path().join("evidence/sources/one.json");
        let held_descriptor = dir.path().join("descriptor-one.json");
        std::fs::rename(&descriptor, &held_descriptor).unwrap();
        std::os::unix::fs::symlink(&held_descriptor, &descriptor).unwrap();
        let problem = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("not a regular file"), "{problem}");
        assert!(!problem.contains("missing"), "{problem}");

        let (figure_dir, figure_store) = newsroom();
        let figure = figure_dir.path().join("evidence/assets/pixel.png");
        let held_figure = figure_dir.path().join("pixel.png");
        std::fs::rename(&figure, &held_figure).unwrap();
        std::os::unix::fs::symlink(&held_figure, &figure).unwrap();
        let body = r#"[{"type":"figure","asset":"evidence/assets/pixel.png","alt":"A pixel","caption":"One pixel."}]"#;
        let problem = render(
            &figure_store,
            &article(body),
            &story(),
            "https://g.invalid",
            None,
            None,
            Footer::Preview,
            Links::default(),
        )
        .unwrap_err();
        assert!(problem.contains("not a regular file"), "{problem}");
        assert!(!problem.contains("missing"), "{problem}");
    }
}
