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
use crate::png_check;
use crate::store::{Ref, Store};
use maud::{DOCTYPE, Markup, html};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime, UtcOffset};

pub const MARKER: &str = ".gazette-render";
const MARKER_BYTES: &[u8] = b"gazette.render/1\n";

#[derive(Clone, Debug)]
pub struct Rendered {
    /// The look, the story and sources pages, and every figure, keyed by release path.
    pub files: BTreeMap<String, Vec<u8>>,
    pub page: String,
    pub sources_page: String,
    pub stylesheet: String,
    /// The sources page's links, in numbered order.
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

pub fn sources_path(story: &StoryId) -> String {
    format!("stories/{story}/sources/index.html")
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

pub fn render(
    store: &Store,
    article: &Article,
    story: &StoryId,
    base_url: &str,
    notice: Option<Notice>,
    published: Option<Date>,
) -> Result<Rendered, String> {
    let sources = resolve_sources(store, &article.citations())?;
    let figures = resolve_figures(store, article)?;
    let blocks = article_blocks(article, &sources);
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
                    p { a href={ "/stories/" (story) "/sources/" } { "Sources" } }
                    p { "Published by Gazette." }
                }
            }
        }
    };
    let sources_page = html! {
        (DOCTYPE)
        html lang="en" {
            (head)
            body {
                header { a class="nameplate" href="/" { "Gazette" } }
                main {
                    h1 { "Sources for " (article.title) }
                    p { a href={ "/stories/" (story) "/" } { "Back to the story" } }
                    ol class="citations" {
                        @for (index, source) in sources.iter().enumerate() {
                            li id={ "citation-" (index + 1) } {
                                a class="source" href=(source.public_url) {
                                    "[" (index + 1) "] " (source.description)
                                }
                                " Captured " (instant(&source.captured_at))
                                @if let Some(revision) = &source.revision { " · revision " (revision) }
                            }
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
    let page_path = page_path(story);
    let sources_path = sources_path(story);
    let mut files = figures;
    files.extend(look::look().files.clone());
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    files.insert(page_path.clone(), bytes);
    let mut bytes = sources_page.into_string().into_bytes();
    bytes.push(b'\n');
    files.insert(sources_path.clone(), bytes);
    Ok(Rendered {
        files,
        page: page_path,
        sources_page: sources_path,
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
    let rendered = render(store, &parsed, story, base_url, notice, None)?;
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

fn article_blocks(article: &Article, sources: &[SourceDescriptor]) -> Vec<Markup> {
    let order = article.citations();
    let descriptions: BTreeMap<&str, &str> = order
        .iter()
        .copied()
        .zip(sources.iter().map(|source| source.description.as_str()))
        .collect();
    article
        .body
        .iter()
        .map(|element| block(element, &descriptions))
        .collect()
}

fn source_line<'a>(
    citations: impl Iterator<Item = &'a String>,
    descriptions: &BTreeMap<&str, &str>,
) -> Markup {
    let mut seen = HashSet::new();
    let names: Vec<&str> = citations
        .filter(|citation| seen.insert(citation.as_str()))
        .map(|citation| descriptions[citation.as_str()])
        .collect();
    html! {
        @if !names.is_empty() {
            p class="source-line" { "Source: " (names.join("; ")) }
        }
    }
}

fn block(element: &Element, descriptions: &BTreeMap<&str, &str>) -> Markup {
    match element {
        Element::Paragraph { text, .. } => html! { p { (text) } },
        Element::Heading { text, level, .. } => match level {
            2 => html! { h2 { (text) } },
            3 => html! { h3 { (text) } },
            _ => html! { h4 { (text) } },
        },
        Element::List { style, items, .. } => {
            let items = html! { @for item in items { li { (item.text) } } };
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
                descriptions,
            );
            html! {
                div class="comparison" {
                    table {
                        thead { tr { @for header in headers { th { (header.text) } } } }
                        tbody { @for row in rows { tr { @for item in row { td { (item.text) } } } } }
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
            let trailing = source_line(citations.iter(), descriptions);
            html! {
                figure { img src={ "/" (asset) } alt=(alt); figcaption { (caption) } }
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

fn resolve_source(store: &Store, reference: &str) -> Result<SourceDescriptor, String> {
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
            "Sources",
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
            rendered.sources_page.clone(),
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
        )
        .unwrap();
        let html = page(&rendered);
        let sources = String::from_utf8(rendered.files[&rendered.sources_page].clone()).unwrap();
        let links = crate::look::head_links().into_string();
        assert!(html.contains(&format!("</title>{links}</head>")), "{html}");
        assert!(sources.contains(&links));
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
        assert!(html.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p><a href="/stories/story-1/sources/">Sources</a></p><p>Published by Gazette.</p></footer>"#), "{html}");
        assert!(
            html.contains(r#"<p class="disclosure">D</p></article>"#),
            "{html}"
        );
        assert_eq!(html.matches(">Sources</a>").count(), 1);
        assert_eq!(rendered.sources_page, "stories/story-1/sources/index.html");
        let sources = String::from_utf8(rendered.files[&rendered.sources_page].clone()).unwrap();
        assert!(
            sources.contains(
                r#"<body><header><a class="nameplate" href="/">Gazette</a></header><main>"#
            ),
            "{sources}"
        );
        assert!(sources.contains(r#"<footer><p class="disclosure">Gazette is WeForge’s own newspaper and a project on the forge it covers.</p><p>Published by Gazette.</p></footer>"#), "{sources}");
        assert!(sources.contains(r#"<a class="source" href="https://example.org/one">"#));
        assert!(sources.contains("revision abc123"));
        assert!(
            sources.contains("Captured September 27, 2026, 00:00 UTC"),
            "{sources}"
        );
        assert!(sources.contains("<h1>Sources for The code moves &lt;house&gt;</h1>"));
        assert!(sources.contains(r#"<a href="/stories/story-1/">Back to the story</a>"#));
        assert_eq!(sources.matches("<li id=\"citation-").count(), 2);
        assert!(sources.find("Source one").unwrap() < sources.find("Source two").unwrap());
        assert_eq!(
            rendered.source_urls,
            ["https://example.org/one", "https://example.org/two"]
        );
    }

    #[test]
    fn a_table_or_figure_names_its_sources_beneath_it_once_each() {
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
        )
        .unwrap();
        let html = page(&rendered);
        let table_line = r#"<p class="source-line">Source: Source one; Source two</p>"#;
        let figure_line = r#"<p class="source-line">Source: Source two</p>"#;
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
        )
        .unwrap();
        assert!(!page(&rendered).contains("source-line"));
    }

    #[test]
    fn a_retained_article_renders_without_an_uncertainty_section() {
        let (_dir, store) = newsroom();
        let mut value = serde_json::to_value(article(BODY)).unwrap();
        value["uncertainty"] = "A retained qualification.".into();
        let (article, uncertainty) =
            Article::parse_retained(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(uncertainty.as_deref(), Some("A retained qualification."));
        let rendered = render(&store, &article, &story(), "https://g.invalid", None, None).unwrap();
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
        )
        .unwrap_err();
        assert!(problem.contains("not a regular file"), "{problem}");
        assert!(!problem.contains("missing"), "{problem}");
    }
}
