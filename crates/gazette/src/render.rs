//! Renders the one article shape into a page, escaping every text by
//! construction with `maud`.

use crate::article::{Article, Cell, Element, ListStyle};
use crate::doctrine;
use crate::handover::SourceDescriptor;
use crate::ids::StoryId;
use crate::json;
use crate::png_check;
use crate::store::{Ref, Store};
use maud::{DOCTYPE, Markup, html};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use time::Date;

pub const MARKER: &str = ".gazette-render";
const MARKER_BYTES: &[u8] = b"gazette.render/1\n";

#[derive(Clone, Debug)]
pub struct Rendered {
    /// The stylesheet, the page and every figure, keyed by release path.
    pub files: BTreeMap<String, Vec<u8>>,
    pub page: String,
    pub stylesheet: String,
    /// The page's source links, in numbered order.
    pub source_urls: Vec<String>,
}

pub fn stylesheet_name() -> String {
    format!("site-{}.css", json::sha256_hex(doctrine::STYLESHEET))
}

pub fn page_path(story: &StoryId) -> String {
    format!("stories/{story}/index.html")
}

/// `1 October 2026`.
pub fn long_date(date: Date) -> String {
    format!("{} {} {}", date.day(), date.month(), date.year())
}

pub fn render(
    store: &Store,
    article: &Article,
    story: &StoryId,
    base_url: &str,
    notice: Option<&str>,
    published: Option<Date>,
) -> Result<Rendered, String> {
    let order = article.citations();
    let sources = resolve_sources(store, &order)?;
    let figures = resolve_figures(store, article)?;
    let mut numbers = Numbers {
        order: &order,
        seen: HashSet::new(),
    };
    let mut blocks = Vec::new();
    for element in &article.body {
        blocks.push(block(element, &mut numbers));
    }
    let stylesheet = stylesheet_name();
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (article.title) " — Gazette" }
                link rel="stylesheet" href={ "/" (stylesheet) };
            }
            body {
                header { p { a href="/" { "Gazette" } " · " (base_url) } }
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
                            aside class="correction" { h2 { "Correction" } p { (notice.trim()) } }
                        }
                        @for block in &blocks { (block) }
                        section {
                            h2 { "Sources" }
                            ol class="citations" {
                                @for (index, source) in sources.iter().enumerate() {
                                    li id={ "citation-" (index + 1) } {
                                        a class="source" href=(source.public_url) {
                                            "[" (index + 1) "] " (source.description)
                                        }
                                        " Captured " (source.captured_at)
                                        @if let Some(revision) = &source.revision { " · revision " (revision) }
                                        " "
                                        a href={ "#citation-ref-" (index + 1) } { "↩" }
                                    }
                                }
                            }
                        }
                        section { h2 { "Uncertainty" } p { (article.uncertainty) } }
                        section { h2 { "Affiliation and disclosure" } p { (article.disclosure) } }
                    }
                }
                footer { p { "Published by Gazette." } }
            }
        }
    };
    let page_path = page_path(story);
    let mut files = figures;
    files.insert(stylesheet.clone(), doctrine::STYLESHEET.to_vec());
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
    let parsed = Article::parse(&bytes)?;
    let rendered = render(store, &parsed, story, base_url, notice, None)?;
    install(output, &rendered.files, &bytes)?;
    Ok(rendered)
}

struct Numbers<'a> {
    order: &'a [&'a str],
    seen: HashSet<usize>,
}

impl Numbers<'_> {
    /// The source's number and whether this is its first citation.
    fn mark(&mut self, reference: &str) -> (usize, bool) {
        let number = self
            .order
            .iter()
            .position(|known| *known == reference)
            .expect("every cited reference is in the reading order")
            + 1;
        (number, self.seen.insert(number))
    }
}

fn markers(citations: &[String], numbers: &mut Numbers<'_>) -> Markup {
    let marks: Vec<(usize, bool)> = citations
        .iter()
        .map(|citation| numbers.mark(citation))
        .collect();
    html! {
        @for (number, first) in marks {
            sup class="citation-marker" {
                a href={ "#citation-" (number) } id=[first.then(|| format!("citation-ref-{number}"))] {
                    "[" (number) "]"
                }
            }
        }
    }
}

fn cell(cell: &Cell, numbers: &mut Numbers<'_>) -> Markup {
    let marks = markers(&cell.citations, numbers);
    html! { (cell.text) (marks) }
}

fn container(citations: &[String], numbers: &mut Numbers<'_>) -> Markup {
    if citations.is_empty() {
        return html! {};
    }
    let marks = markers(citations, numbers);
    html! { p class="citation-markers" { (marks) } }
}

fn block(element: &Element, numbers: &mut Numbers<'_>) -> Markup {
    match element {
        Element::Paragraph { text, citations } => {
            let marks = markers(citations, numbers);
            html! { p { (text) (marks) } }
        }
        Element::Heading {
            text,
            level,
            citations,
        } => {
            let marks = markers(citations, numbers);
            match level {
                2 => html! { h2 { (text) (marks) } },
                3 => html! { h3 { (text) (marks) } },
                _ => html! { h4 { (text) (marks) } },
            }
        }
        Element::List {
            style,
            items,
            citations,
        } => {
            let mut rendered = Vec::new();
            for item in items {
                rendered.push(cell(item, numbers));
            }
            let trailing = container(citations, numbers);
            match style {
                ListStyle::Ordered => {
                    html! { ol { @for item in &rendered { li { (item) } } } (trailing) }
                }
                ListStyle::Unordered => {
                    html! { ul { @for item in &rendered { li { (item) } } } (trailing) }
                }
            }
        }
        Element::Comparison {
            headers,
            rows,
            citations,
        } => {
            let mut head = Vec::new();
            for header in headers {
                head.push(cell(header, numbers));
            }
            let mut body = Vec::new();
            for row in rows {
                let mut cells = Vec::new();
                for item in row {
                    cells.push(cell(item, numbers));
                }
                body.push(cells);
            }
            let trailing = container(citations, numbers);
            html! {
                div class="comparison" {
                    table {
                        thead { tr { @for header in &head { th { (header) } } } }
                        tbody { @for row in &body { tr { @for item in row { td { (item) } } } } }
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
            let marks = markers(citations, numbers);
            html! { figure { img src={ "/" (asset) } alt=(alt); figcaption { (caption) (marks) } } }
        }
    }
}

fn resolve_sources(store: &Store, order: &[&str]) -> Result<Vec<SourceDescriptor>, String> {
    let mut sources = Vec::new();
    for reference in order {
        if !reference.starts_with("evidence/") || !reference.ends_with(".json") {
            return Err(format!(
                "citation {reference} is not a held source descriptor under evidence/"
            ));
        }
        let descriptor_ref = Ref::new(*reference).map_err(|error| error.to_string())?;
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
        sources.push(descriptor);
    }
    Ok(sources)
}

fn resolve_figures(store: &Store, article: &Article) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut figures = BTreeMap::new();
    for asset in article.figures() {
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
        figures.insert(asset.to_string(), bytes);
    }
    Ok(figures)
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
            r#"{{"title":"The code moves <house>","standfirst":"S","body":{body},"uncertainty":"U","disclosure":"D"}}"#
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
            "Sources",
            "Uncertainty",
            "Affiliation and disclosure",
        ];
        let positions: Vec<usize> = order.iter().map(|part| html.find(part).unwrap()).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{positions:?}"
        );
        assert_eq!(
            rendered.files.keys().cloned().collect::<Vec<_>>(),
            [
                "evidence/assets/pixel.png".to_string(),
                stylesheet_name(),
                rendered.page.clone()
            ]
        );
    }

    #[test]
    fn a_repeated_source_keeps_its_number_and_container_citations_follow_items() {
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
        assert_eq!(html.matches(r##"href="#citation-1""##).count(), 2);
        assert_eq!(html.matches(r#"id="citation-ref-1""#).count(), 1);
        assert_eq!(html.matches("<li id=\"citation-").count(), 2);
        assert!(html.find("</ul>").unwrap() < html.find(r##"href="#citation-2""##).unwrap());
        assert_eq!(
            rendered.source_urls,
            ["https://example.org/one", "https://example.org/two"]
        );
        assert!(html.contains("revision abc123"));
    }

    #[test]
    fn a_publication_date_and_a_correction_appear_on_the_page() {
        let (_dir, store) = newsroom();
        let rendered = render(
            &store,
            &article(BODY),
            &story(),
            "https://g.invalid",
            Some("The page said Tuesday.\n"),
            Some(date!(2026 - 10 - 01)),
        )
        .unwrap();
        let html = page(&rendered);
        assert!(
            html.contains(r#"By Gazette · <time datetime="2026-10-01">1 October 2026</time>"#),
            "{html}"
        );
        assert!(html.contains(
            r#"<aside class="correction"><h2>Correction</h2><p>The page said Tuesday.</p></aside>"#
        ));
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
