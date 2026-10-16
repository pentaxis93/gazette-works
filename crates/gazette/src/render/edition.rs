//! The dated front page, edition archive and permanent story pages.

pub use super::Rendered;
use super::{article_blocks, render, resolve_figures, resolve_sources, stylesheet_name};
use crate::article::Article;
use crate::collect::Statistics;
use crate::doctrine;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::publish::candidate::{Edition, Placed, Snapshot};
use crate::store::Store;
use maud::{DOCTYPE, Markup, html};
use std::collections::BTreeMap;

pub fn render_edition(
    store: &Store,
    edition: &Edition,
    articles: &BTreeMap<Slug, Article>,
    corrected: &BTreeMap<String, Article>,
    base_url: &str,
    earlier_editions: &[EditionDate],
) -> Result<Rendered, String> {
    edition.validate().map_err(|error| error.to_string())?;
    let mut files = BTreeMap::new();
    let mut source_urls = Vec::new();
    for placed in std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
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
        )?;
        if placed == &edition.lead {
            source_urls = rendered.source_urls;
        }
        files.extend(rendered.files);
    }
    for correction in &edition.corrections {
        let article = corrected.get(&correction.notice_id).ok_or_else(|| {
            format!(
                "the corrected article for {} is missing",
                correction.notice_id
            )
        })?;
        let rendered = render(
            store,
            article,
            &correction.story,
            base_url,
            Some(&correction.notice),
            Some(edition.date.date()),
        )?;
        files.extend(rendered.files);
    }
    let lead_article = article_for(articles, &edition.lead)?;
    let lead = full_story(
        store,
        &edition.lead.story,
        lead_article,
        edition.date,
        true,
        None,
        false,
    )?;
    let talker = edition
        .talker
        .as_ref()
        .map(|placed| {
            let article = article_for(articles, placed)?;
            full_story(
                store,
                &placed.story,
                article,
                edition.date,
                false,
                None,
                article.disclosure != lead_article.disclosure,
            )
        })
        .transpose()?;
    let mut briefs = Vec::new();
    for placed in &edition.briefs {
        let article = article_for(articles, placed)?;
        let sources = resolve_sources(store, &article.citations())?;
        files.extend(resolve_figures(store, article)?);
        let blocks = article_blocks(article, &sources);
        briefs.push(html! {
            article {
                h3 { (article.title) }
                @for block in &blocks { (block) }
                @if article.disclosure != lead_article.disclosure {
                    p class="disclosure" { (article.disclosure) }
                }
            }
        });
    }
    let mut stories = Vec::new();
    for placed in &edition.stories {
        let article = article_for(articles, placed)?;
        stories.push(html! {
            article {
                h3 { a href={ "/stories/" (placed.story) "/" } { (article.title) } }
                p class="standfirst" { (article.standfirst) }
            }
        });
    }
    let stylesheet = stylesheet_name();
    files.insert(stylesheet.clone(), doctrine::STYLESHEET.to_vec());
    let head = html! {
        head {
            meta charset="utf-8";
            meta name="viewport" content="width=device-width, initial-scale=1";
            title { "Gazette — " (edition.date) }
            link rel="stylesheet" href={ "/" (stylesheet) };
        }
    };
    let content = html! {
        main {
            (lead)
            @if let Some(talker) = talker { (talker) }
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
            @if let Some(snapshot) = &edition.snapshot { (snapshot_place(snapshot)) }
            @if !edition.corrections.is_empty() {
                section class="corrections" { h2 { "Corrections" }
                    @for correction in &edition.corrections {
                        p { (correction.notice) " " a href={ "/stories/" (correction.story) "/" } { "Read the corrected story" } }
                    }
                }
            }
        }
        footer {
            p class="disclosure" { (lead_article.disclosure) }
            p { a href="/editions/" { "All editions" } }
            p { "Published by Gazette." }
        }
    };
    let front = html! {
        (DOCTYPE) html lang="en" {
            (head)
            body {
                header {
                    p { a href="/" { "Gazette" } }
                    time datetime=(edition.date) { (long_date(edition.date)) }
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
                    p { a href="/" { "Gazette" } }
                    p class="edition" {
                        "This is the paper of "
                        time datetime=(edition.date) { (long_date(edition.date)) }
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
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Editions — Gazette" }
                link rel="stylesheet" href={ "/" (stylesheet) };
            }
            body {
                header { p { a href="/" { "Gazette" } } }
                main {
                    h1 { "Editions" }
                    ul {
                        @for date in dates {
                            li { a href={ "/editions/" (date) "/" } { (long_date(date)) } }
                        }
                    }
                }
                footer { p { "Published by Gazette." } }
            }
        }
    };
    files.insert("editions/index.html".into(), bytes(archive));
    Ok(Rendered {
        files,
        page: super::page_path(&edition.lead.story),
        sources_page: super::sources_path(&edition.lead.story),
        stylesheet,
        source_urls,
    })
}

fn article_for<'a>(
    articles: &'a BTreeMap<Slug, Article>,
    placed: &Placed,
) -> Result<&'a Article, String> {
    articles
        .get(&placed.slug)
        .ok_or_else(|| format!("the article for {} is missing", placed.slug))
}

fn full_story(
    store: &Store,
    story: &StoryId,
    article: &Article,
    date: EditionDate,
    lead: bool,
    notice: Option<&str>,
    disclosure: bool,
) -> Result<Markup, String> {
    let sources = resolve_sources(store, &article.citations())?;
    let blocks = article_blocks(article, &sources);
    Ok(html! {
        article class=(if lead { "lead" } else { "talker" }) {
            @if lead { h1 { a href={ "/stories/" (story) "/" } { (article.title) } } }
            @else { h2 { a href={ "/stories/" (story) "/" } { (article.title) } } }
            p class="standfirst" { (article.standfirst) }
            p class="byline" { "By Gazette · " time datetime=(date) { (long_date(date)) } }
            @if let Some(notice) = notice { (super::correction(notice)) }
            @for block in blocks { (block) }
            @if disclosure { p class="disclosure" { (article.disclosure) } }
        }
    })
}

fn long_date(date: EditionDate) -> String {
    let date = date.date();
    format!(
        "{}, {} {}, {}",
        date.weekday(),
        date.month(),
        date.day(),
        date.year()
    )
}

fn counts(statistics: &Statistics) -> [(&'static str, u64); 6] {
    [
        ("identities", statistics.identities),
        ("repositories", statistics.repositories),
        ("issues", statistics.issues),
        ("patches", statistics.patches),
        ("commits", statistics.commits),
        ("releases", statistics.releases),
    ]
}

fn snapshot_place(snapshot: &Snapshot) -> Markup {
    let previous = snapshot
        .previous
        .as_ref()
        .map(|(_, statistics)| counts(statistics));
    html! {
        section class="snapshot" {
            h2 { "WeForge by the numbers" }
            table {
                thead { tr { th { "" } th { "Today" } th {
                    @if let Some((date, _)) = &snapshot.previous { "Change since " (date) } @else { "Change" }
                } } }
                tbody { @for (index, (label, value)) in counts(&snapshot.current).iter().enumerate() {
                    tr { th { (label) } td { (value) } td {
                        @if let Some(previous) = &previous { (format!("{:+}", i128::from(*value) - i128::from(previous[index].1))) } @else { "—" }
                    } }
                } }
            }
            @if !snapshot.line.is_empty() { p { (snapshot.line) } }
            p class="source-line" { "Source: WeForge's published statistics, " (snapshot.current.generated_at) }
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
            let article = Article::parse(&serde_json::to_vec(&serde_json::json!({"title":title,"standfirst":"The standfirst.","body":body,"disclosure":"Disclosed <fully>."})).unwrap()).unwrap();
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

    #[test]
    fn an_edition_refuses_conflicting_story_addresses_before_rendering() {
        let mut failures = Vec::new();
        for correction in [false, true] {
            let (_dir, store, mut edition, articles) = fixture();
            let mut corrected = BTreeMap::new();
            let second = if correction {
                edition.corrections.push(Corrected {
                    notice_id: "host".into(),
                    story: edition.lead.story.clone(),
                    article: Ref::new("corrected.json").unwrap(),
                    article_sha256: String::new(),
                    sources: vec![],
                    notice: "The host was misnamed.".into(),
                });
                corrected.insert("host".into(), articles[&edition.lead.slug].clone());
                "corrections[0]"
            } else {
                edition.talker.as_mut().unwrap().story = edition.lead.story.clone();
                "talker"
            };
            let result = render_edition(
                &store,
                &edition,
                &articles,
                &corrected,
                "https://gazette.example.invalid",
                &[],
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
        )
        .unwrap();
        let mut expected = vec![
            "editions/2026-10-15/index.html".to_string(),
            "editions/index.html".into(),
            "evidence/assets/pixel.png".into(),
            crate::render::stylesheet_name(),
            "index.html".into(),
            "stories/2026-10-15-client-arrives/index.html".into(),
            "stories/2026-10-15-client-arrives/sources/index.html".into(),
            "stories/2026-10-15-registration-delay/index.html".into(),
            "stories/2026-10-15-registration-delay/sources/index.html".into(),
        ];
        expected.sort();
        assert_eq!(rendered.files.keys().cloned().collect::<Vec<_>>(), expected);
        let front = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        let dated =
            String::from_utf8(rendered.files["editions/2026-10-15/index.html"].clone()).unwrap();
        assert!(front.contains(r#"<header><p><a href="/">Gazette</a></p><time datetime="2026-10-15">Thursday, October 15, 2026</time></header>"#), "{front}");
        assert!(dated.contains(r#"<header><p><a href="/">Gazette</a></p><p class="edition">This is the paper of <time datetime="2026-10-15">Thursday, October 15, 2026</time>. <a href="/">Read today’s paper</a></p></header>"#), "{dated}");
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
            page.contains("<th>commits</th><td>2764</td><td>+12</td>"),
            "{page}"
        );
        assert!(page.contains("<th>issues</th><td>4</td><td>-2</td>"));
        assert!(page.contains("Change since 2026-10-14"));
        assert!(
            page.contains("Source: WeForge&#39;s published statistics, 2026-10-15T12:00:00Z")
                || page.contains("Source: WeForge's published statistics, 2026-10-15T12:00:00Z")
        );
        assert!(page.contains("Three repositories, no releases yet."));
        assert!(page.contains("Cache &lt;rules&gt;"));
        assert!(!page.contains("<today>"));
        assert!(page.contains("News &lt;today&gt;."));
        assert_eq!(page.matches("class=\"disclosure\"").count(), 1);
        assert!(page.contains(
            r#"<footer><p class="disclosure">Disclosed &lt;fully&gt;.</p><p><a href="/editions/">All editions</a></p>"#
        ), "{page}");
        assert!(
            !rendered
                .files
                .contains_key("stories/2026-10-15-cache-rules/index.html")
        );
    }

    #[test]
    fn a_story_whose_disclosure_differs_from_the_leads_keeps_its_own() {
        let (_dir, store, edition, mut articles) = fixture();
        articles
            .get_mut(&edition.talker.as_ref().unwrap().slug)
            .unwrap()
            .disclosure = "The talker's subject is Gazette.".into();
        articles
            .get_mut(&edition.briefs[0].slug)
            .unwrap()
            .disclosure = "The brief's subject is Gazette.".into();
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &BTreeMap::new(),
            "https://gazette.example.invalid",
            &[],
        )
        .unwrap();
        for path in ["index.html", "editions/2026-10-15/index.html"] {
            let page = String::from_utf8(rendered.files[path].clone()).unwrap();
            assert_eq!(page.matches("class=\"disclosure\"").count(), 3, "{page}");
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
                page.contains(r#"<footer><p class="disclosure">Disclosed &lt;fully&gt;.</p>"#),
                "{page}"
            );
        }
    }

    #[test]
    fn a_full_story_prints_its_correction_after_the_byline_and_before_the_body() {
        let (_dir, store, edition, articles) = fixture();
        for lead in [true, false] {
            let page = full_story(
                &store,
                &edition.lead.story,
                &articles[&edition.lead.slug],
                edition.date,
                lead,
                Some("The host was <misnamed>.\n"),
                true,
            )
            .unwrap()
            .into_string();
            assert!(page.contains(
                r#"</time></p><aside class="correction"><h2>Correction</h2><p>The host was &lt;misnamed&gt;.</p></aside><p>News &lt;today&gt;.</p>"#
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
        )
        .unwrap();
        let archive = String::from_utf8(rendered.files["editions/index.html"].clone()).unwrap();
        assert!(
            archive.contains("<title>Editions — Gazette</title>"),
            "{archive}"
        );
        assert!(
            archive.contains(r#"<header><p><a href="/">Gazette</a></p></header>"#),
            "{archive}"
        );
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
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(!page.contains("Also today"), "{page}");
        assert!(!page.contains("In brief"), "{page}");
        assert!(!page.contains("<p></p>"), "{page}");
        assert_eq!(page.matches("Source: WeForge").count(), 1, "{page}");
        assert!(
            page.contains(
                "<footer><p class=\"disclosure\">Disclosed &lt;fully&gt;.</p><p><a href=\"/editions/\">All editions</a></p><p>Published by Gazette.</p></footer>"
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
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<section class=\"stories\"><h2>Also today</h2>"));
        assert!(!page.contains("In brief"), "{page}");
    }

    #[test]
    fn a_corrected_story_page_carries_its_notice_and_the_front_page_links_it() {
        let (_dir, store, mut edition, articles) = fixture();
        edition.corrections.push(Corrected {
            notice_id: "host".into(),
            story: "2026-10-14-old".parse().unwrap(),
            article: Ref::new("corrected.json").unwrap(),
            article_sha256: String::new(),
            sources: vec![],
            notice: "The host was <misnamed>.".into(),
        });
        let corrected = BTreeMap::from([("host".into(), articles[&edition.lead.slug].clone())]);
        let rendered = render_edition(
            &store,
            &edition,
            &articles,
            &corrected,
            "https://gazette.example.invalid",
            &[],
        )
        .unwrap();
        let story =
            String::from_utf8(rendered.files["stories/2026-10-14-old/index.html"].clone()).unwrap();
        assert!(story.contains("<aside class=\"correction\">"));
        assert!(story.contains("The host was &lt;misnamed&gt;."));
        assert!(
            rendered
                .files
                .contains_key("stories/2026-10-14-old/sources/index.html")
        );
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<section class=\"corrections\"><h2>Corrections</h2>"));
        assert!(page.contains("href=\"/stories/2026-10-14-old/\""));
        assert!(page.contains("The host was &lt;misnamed&gt;."));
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
        )
        .unwrap();
        let page = String::from_utf8(rendered.files["index.html"].clone()).unwrap();
        assert!(page.contains("<th>commits</th><td>2764</td><td>—</td>"));
        assert!(!page.contains("Change since"));
    }
}
