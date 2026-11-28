//! What the copy desk may link and the pages it reads: the day's articles
//! with their keys and sources, Gazette's own pages, and each article's
//! allowed set. Everything here reads the newsroom's store and launches
//! nothing.

use crate::article::Article;
use crate::coverage::Coverage;
use crate::error::{Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::json;
use crate::marks::{self, Allowed};
use crate::publish::candidate::Edition;
use crate::publish::release::Feed;
use crate::render::{long_date, resolve_source};
use crate::store::{Ref, Store};
use std::collections::BTreeSet;

/// How many days before the edition's date the page of Gazette's own pages
/// reaches back.
pub const WINDOW_DAYS: i64 = 30;

/// One article the press prints on the day.
#[derive(Clone, Debug, PartialEq)]
pub struct DayArticle {
    /// The article's key: its story id. A corrected page keeps the id of the
    /// story or brief it corrects.
    pub key: StoryId,
    /// The sealed article.
    pub article: Article,
    /// Each source the article cites, once, in reading order: the name its
    /// descriptor gives and its public address.
    pub sources: Vec<(String, String)>,
    /// The article's own page or place: `/stories/<story-id>/` for an
    /// article with a page, `/editions/<date>/#<story-id>` for a brief.
    pub target: String,
}

/// Every article the press prints that day, in reading order: the lead, the
/// long view or an earlier talker, the stories, the briefs, then each
/// corrected story or brief. Two articles with one key are an error.
pub fn articles(store: &Store, edition: &Edition) -> Result<Vec<DayArticle>> {
    let coverage = Coverage::load(store)?;
    let mut articles = Vec::new();
    let full = std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(edition.long_view.iter())
        .chain(&edition.stories);
    for placed in full {
        articles.push(day_article(
            store,
            &placed.story,
            &placed.article,
            story_path(&placed.story),
        )?);
    }
    for placed in &edition.briefs {
        articles.push(day_article(
            store,
            &placed.story,
            &placed.article,
            brief_place(edition.date, &placed.story),
        )?);
    }
    for corrected in &edition.corrections {
        let target = match coverage
            .current(&corrected.story)
            .and_then(|version| brief_page_date(&version.page))
        {
            Some(date) => brief_place(date, &corrected.story),
            None => story_path(&corrected.story),
        };
        articles.push(day_article(
            store,
            &corrected.story,
            &corrected.article,
            target,
        )?);
    }
    let mut keys = BTreeSet::new();
    for article in &articles {
        if !keys.insert(&article.key) {
            return Err(Error::new(format!(
                "two articles of the edition of {} have the key {}",
                edition.date, article.key
            )));
        }
    }
    Ok(articles)
}

fn day_article(
    store: &Store,
    key: &StoryId,
    reference: &Ref,
    target: String,
) -> Result<DayArticle> {
    let article = Article::parse(&store.read(reference)?)
        .map_err(|problem| Error::new(format!("{reference}: {problem}")))?;
    let sources = article
        .citations()
        .into_iter()
        .map(|citation| {
            resolve_source(store, citation)
                .map(|source| (source.description, source.public_url))
                .map_err(Error::new)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(DayArticle {
        key: key.clone(),
        article,
        sources,
        target,
    })
}

fn story_path(story: &StoryId) -> String {
    format!("/stories/{story}/")
}

fn brief_place(date: EditionDate, story: &StoryId) -> String {
    format!("/editions/{date}/#{story}")
}

fn edition_path(date: EditionDate) -> String {
    format!("/editions/{date}/")
}

/// The date of the dated page a coverage version names, when the version is
/// a brief's: `editions/<date>/index.html`.
fn brief_page_date(page: &str) -> Option<EditionDate> {
    page.strip_prefix("editions/")?
        .strip_suffix("/index.html")?
        .parse()
        .ok()
}

/// What one of Gazette's own pages is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Story,
    Brief,
    Edition,
}

/// One of Gazette's own pages, as a path on the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnPage {
    pub path: String,
    /// The story's or brief's headline, or the edition's date in the house
    /// style.
    pub name: String,
    pub kind: PageKind,
    pub date: EditionDate,
    /// How many days before the day's edition the page was published; 0 for
    /// the day's own.
    pub days_before: i64,
}

/// The dates of the editions Gazette has published, read from the feed of
/// the release the last delivery's receipt names; none before a first
/// delivery.
pub fn published_editions(store: &Store, last_receipt: Option<&Ref>) -> Result<Vec<EditionDate>> {
    let Some(receipt) = last_receipt else {
        return Ok(Vec::new());
    };
    let release = crate::publish::receipted_release(store, receipt)?;
    let mut dates = Vec::new();
    if let Some(bytes) = release.files.get("feed.json") {
        let feed: Feed = json::parse(bytes, "the published feed.json").map_err(Error::new)?;
        for entry in feed.editions {
            dates.push(entry.date.parse().map_err(Error::new)?);
        }
    }
    if let Some(date) = &release.manifest.edition {
        dates.push(date.parse().map_err(Error::new)?);
    }
    dates.sort();
    dates.dedup();
    Ok(dates)
}

/// Gazette's own pages: each story and brief the coverage record holds,
/// each published edition, and the day's edition with its stories and
/// briefs as the sealed edition places them. A story the day's makeup held
/// or folded is in neither, and so has no page. A corrected story keeps the
/// page it has, under its corrected headline.
pub fn own_pages(
    store: &Store,
    edition: &Edition,
    published: &[EditionDate],
) -> Result<Vec<OwnPage>> {
    let coverage = Coverage::load(store)?;
    let day = edition.date;
    let before = |date: EditionDate| (day.date() - date.date()).whole_days();
    let mut pages = Vec::new();
    let headline = |reference: &Ref| -> Result<String> {
        Article::parse_retained(&store.read(reference)?)
            .map(|(article, _)| article.title)
            .map_err(|problem| Error::new(format!("{reference}: {problem}")))
    };
    // The day's own pages first, in their places.
    pages.push(OwnPage {
        path: edition_path(day),
        name: format!("The edition of {}", long_date(day.date())),
        kind: PageKind::Edition,
        date: day,
        days_before: 0,
    });
    let full = std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(edition.long_view.iter())
        .chain(&edition.stories);
    for placed in full {
        pages.push(OwnPage {
            path: story_path(&placed.story),
            name: headline(&placed.article)?,
            kind: PageKind::Story,
            date: day,
            days_before: 0,
        });
    }
    for placed in &edition.briefs {
        pages.push(OwnPage {
            path: brief_place(day, &placed.story),
            name: headline(&placed.article)?,
            kind: PageKind::Brief,
            date: day,
            days_before: 0,
        });
    }
    let corrected: Vec<(&StoryId, &Ref)> = edition
        .corrections
        .iter()
        .map(|corrected| (&corrected.story, &corrected.article))
        .collect();
    let mut published_pages = Vec::new();
    for story in &coverage.stories {
        let Some(version) = story.versions.get(story.current) else {
            continue;
        };
        let Some(date) = story.story_id.date() else {
            continue;
        };
        let place = format!("#{}", story.story_id);
        if pages
            .iter()
            .any(|page| page.path.ends_with(&place) || page.path == story_path(&story.story_id))
        {
            continue;
        }
        let reference = corrected
            .iter()
            .find(|(id, _)| **id == story.story_id)
            .map_or(&version.article, |(_, article)| *article);
        let (path, kind, date) = match brief_page_date(&version.page) {
            Some(date) => (brief_place(date, &story.story_id), PageKind::Brief, date),
            None => (story_path(&story.story_id), PageKind::Story, date),
        };
        published_pages.push(OwnPage {
            path,
            name: headline(reference)?,
            kind,
            date,
            days_before: before(date),
        });
    }
    for date in published {
        if *date == day {
            continue;
        }
        published_pages.push(OwnPage {
            path: edition_path(*date),
            name: format!("The edition of {}", long_date(date.date())),
            kind: PageKind::Edition,
            date: *date,
            days_before: before(*date),
        });
    }
    // Newest first; within a day, the edition, then its stories, then its
    // briefs, each by path.
    published_pages.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| order(a.kind).cmp(&order(b.kind)))
            .then_with(|| a.path.cmp(&b.path))
    });
    pages.extend(published_pages);
    Ok(pages)
}

fn order(kind: PageKind) -> u8 {
    match kind {
        PageKind::Edition => 0,
        PageKind::Story => 1,
        PageKind::Brief => 2,
    }
}

/// The addresses one article may link to: its cited sources' public
/// addresses and every one of Gazette's own pages but its own.
pub fn allowed(article: &DayArticle, own_pages: &[OwnPage]) -> Allowed {
    Allowed::new(
        article
            .sources
            .iter()
            .map(|(name, address)| (address.clone(), name.clone())),
        own_pages
            .iter()
            .map(|page| (page.path.clone(), page.name.clone())),
        &article.target,
    )
}

/// The page compiled for the shift for one article: its key, its running
/// text in reading order with each text on lines of its own exactly as the
/// words of a link are matched against it, then each source it cites by
/// its name with its public address.
pub fn article_page(article: &DayArticle) -> String {
    let mut page = format!("# {}\n\n", article.key);
    page.push_str(&format!("Headline: {}\n\n", article.article.title));
    page.push_str(
        "The article's running text follows, one text to a block between rules, \
         character for character as the words of a link are matched against it. \
         A link's words lie within one block.\n\n",
    );
    for passage in marks::running_text(&article.article) {
        page.push_str("---\n\n");
        page.push_str(passage.text);
        page.push_str("\n\n");
    }
    page.push_str("---\n\n## The sources this article cites\n\n");
    if article.sources.is_empty() {
        page.push_str(
            "The article cites no source with a public address, so it can link only to \
             Gazette's own pages.\n",
        );
    } else {
        page.push_str("A link to one of them gives its address exactly as it stands here.\n\n");
        for (name, address) in &article.sources {
            page.push_str(&format!("- {name}: {address}\n"));
        }
    }
    page
}

/// The one page of Gazette's own pages: the day's edition with each story
/// and brief in its place, then the stories, briefs and editions of the
/// thirty days before the edition's date, newest first, each with its
/// headline, its date and its path.
pub fn own_pages_page(own_pages: &[OwnPage], date: EditionDate) -> String {
    let mut page = String::from("# Gazette's own pages\n\n");
    page.push_str(
        "A link to one of Gazette's own pages gives its path exactly as it stands here.\n\n",
    );
    page.push_str(&format!(
        "## The day's edition, {}\n\n",
        long_date(date.date())
    ));
    for own in own_pages.iter().filter(|own| own.days_before == 0) {
        page.push_str(&line(own));
    }
    let recent: Vec<&OwnPage> = own_pages
        .iter()
        .filter(|own| (1..=WINDOW_DAYS).contains(&own.days_before))
        .collect();
    page.push_str(&format!("\n## The {WINDOW_DAYS} days before\n\n"));
    if recent.is_empty() {
        page.push_str("Gazette published nothing in the thirty days before.\n");
    }
    for own in recent {
        page.push_str(&line(own));
    }
    page.push_str(
        "\nAn older page Gazette published is accepted too, named by its path: \
         /stories/<story-id>/ for a story, /editions/<date>/#<story-id> for a brief and \
         /editions/<date>/ for an edition.\n",
    );
    page
}

fn line(own: &OwnPage) -> String {
    let what = match own.kind {
        PageKind::Story => format!("“{}”, a story of {}", own.name, long_date(own.date.date())),
        PageKind::Brief => format!("“{}”, a brief of {}", own.name, long_date(own.date.date())),
        PageKind::Edition => own.name.clone(),
    };
    format!("- {what}: {}\n", own.path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::{Story, Version, VersionKind};
    use crate::handover::SourceDescriptor;
    use crate::ids::Slug;
    use crate::publish::candidate::{Corrected, Placed};

    struct Fixture {
        _dir: tempfile::TempDir,
        store: Store,
        edition: Edition,
    }

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    fn source(store: &Store, name: &str) -> String {
        let file = format!("evidence/held/{name}");
        store.write_once(&r(&file), b"held").unwrap();
        let reference = format!("evidence/sources/{name}.json");
        store
            .write_json_once(
                &r(&reference),
                &SourceDescriptor {
                    public_url: format!("https://example.org/{name}"),
                    captured_at: "2026-11-28T00:00:00Z".into(),
                    description: format!("Source {name}"),
                    file,
                    pointer: None,
                    revision: None,
                },
            )
            .unwrap();
        reference
    }

    fn write_article(store: &Store, path: &str, title: &str, body: serde_json::Value) -> Ref {
        let reference = r(path);
        store
            .write_json_once(
                &reference,
                &serde_json::json!({"title": title, "standfirst": "The standfirst.", "body": body}),
            )
            .unwrap();
        reference
    }

    fn placed(store: &Store, date: &EditionDate, slug: &str, title: &str) -> Placed {
        let slug = Slug::new(slug).unwrap();
        let one = source(store, &format!("{slug}-one"));
        let two = source(store, &format!("{slug}-two"));
        let article = write_article(
            store,
            &format!("publications/candidates/edition-{date}/articles/{slug}.json"),
            title,
            serde_json::json!([
                {"type": "paragraph", "text": format!("{title} today\u{2019}s <news>."), "citations": [one, two]},
                {"type": "paragraph", "text": "Again.", "citations": [one]},
            ]),
        );
        Placed {
            story: StoryId::of(date, &slug),
            slug,
            article,
            article_sha256: String::new(),
            sources: vec![],
        }
    }

    fn version(article: Ref, page: &str) -> Version {
        Version {
            kind: VersionKind::Article,
            article,
            sources: vec![],
            receipt: r("publications/x/receipt.json"),
            release: "release".into(),
            page: page.into(),
        }
    }

    /// The edition of November 28, 2026, with a lead, a long view, a story
    /// and a brief, which corrects a story and a brief published on November
    /// 20; coverage also holds a story of October 29 and one of October 28.
    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let day: EditionDate = "2026-11-28".parse().unwrap();
        let earlier: EditionDate = "2026-11-20".parse().unwrap();
        let lead = placed(&store, &day, "lead-story", "The lead");
        let long_view = placed(&store, &day, "long-view", "The long view");
        let story = placed(&store, &day, "also-today", "Also today");
        let brief = placed(&store, &day, "a-brief", "A brief");
        let old_story = placed(&store, &earlier, "old-story", "An old story");
        let old_brief = placed(&store, &earlier, "old-brief", "An old brief");
        let corrected_story = write_article(
            &store,
            "publications/candidates/edition-2026-11-28/corrections/n1.json",
            "An old story, corrected",
            serde_json::json!([{"type": "paragraph", "text": "Corrected."}]),
        );
        let corrected_brief = write_article(
            &store,
            "publications/candidates/edition-2026-11-28/corrections/n2.json",
            "An old brief, corrected",
            serde_json::json!([{"type": "paragraph", "text": "Corrected too."}]),
        );
        let thirty: EditionDate = "2026-10-29".parse().unwrap();
        let thirty_one: EditionDate = "2026-10-28".parse().unwrap();
        let at_thirty = placed(&store, &thirty, "thirty", "Thirty days back");
        let at_thirty_one = placed(&store, &thirty_one, "thirty-one", "Thirty-one days back");
        let coverage = Coverage {
            stories: vec![
                Story {
                    story_id: old_story.story.clone(),
                    current: 0,
                    versions: vec![version(
                        old_story.article.clone(),
                        "stories/2026-11-20-old-story/index.html",
                    )],
                },
                Story {
                    story_id: old_brief.story.clone(),
                    current: 0,
                    versions: vec![version(
                        old_brief.article.clone(),
                        "editions/2026-11-20/index.html",
                    )],
                },
                Story {
                    story_id: at_thirty.story.clone(),
                    current: 0,
                    versions: vec![version(
                        at_thirty.article.clone(),
                        "stories/2026-10-29-thirty/index.html",
                    )],
                },
                Story {
                    story_id: at_thirty_one.story.clone(),
                    current: 0,
                    versions: vec![version(
                        at_thirty_one.article.clone(),
                        "stories/2026-10-28-thirty-one/index.html",
                    )],
                },
            ],
        };
        coverage.save(&store).unwrap();
        let correction = |story: &StoryId, article: Ref, id: &str| Corrected {
            notice_id: id.into(),
            story: story.clone(),
            article,
            article_sha256: String::new(),
            sources: vec![],
            notice: "The page was wrong.".into(),
        };
        let edition = Edition {
            date: day,
            lead,
            talker: None,
            long_view: Some(long_view),
            stories: vec![story],
            briefs: vec![brief],
            snapshot: None,
            corrections: vec![
                correction(&old_story.story, corrected_story, "n1"),
                correction(&old_brief.story, corrected_brief, "n2"),
            ],
        };
        Fixture {
            _dir: dir,
            store,
            edition,
        }
    }

    fn keys(articles: &[DayArticle]) -> Vec<(&str, &str)> {
        articles
            .iter()
            .map(|article| (article.key.as_str(), article.target.as_str()))
            .collect()
    }

    #[test]
    fn every_article_the_press_prints_is_listed_once_with_its_key() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        assert_eq!(
            keys(&articles),
            [
                ("2026-11-28-lead-story", "/stories/2026-11-28-lead-story/"),
                ("2026-11-28-long-view", "/stories/2026-11-28-long-view/"),
                ("2026-11-28-also-today", "/stories/2026-11-28-also-today/"),
                (
                    "2026-11-28-a-brief",
                    "/editions/2026-11-28/#2026-11-28-a-brief"
                ),
                ("2026-11-20-old-story", "/stories/2026-11-20-old-story/"),
                (
                    "2026-11-20-old-brief",
                    "/editions/2026-11-20/#2026-11-20-old-brief"
                ),
            ]
        );
        assert_eq!(articles[4].article.title, "An old story, corrected");
    }

    #[test]
    fn two_articles_with_one_key_are_an_error() {
        let mut fixture = fixture();
        let mut twin = fixture.edition.briefs[0].clone();
        twin.slug = Slug::new("a-brief-again").unwrap();
        twin.story = fixture.edition.lead.story.clone();
        fixture.edition.briefs.push(twin);
        let error = articles(&fixture.store, &fixture.edition)
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "two articles of the edition of 2026-11-28 have the key 2026-11-28-lead-story"
        );
    }

    #[test]
    fn an_articles_sources_are_the_ones_it_cites_by_name_and_address() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        assert_eq!(
            articles[0].sources,
            [
                (
                    "Source lead-story-one".to_string(),
                    "https://example.org/lead-story-one".to_string()
                ),
                (
                    "Source lead-story-two".to_string(),
                    "https://example.org/lead-story-two".to_string()
                ),
            ]
        );
        assert!(articles[4].sources.is_empty());
    }

    fn day_pages(fixture: &Fixture) -> Vec<OwnPage> {
        own_pages(
            &fixture.store,
            &fixture.edition,
            &["2026-11-20".parse().unwrap(), "2026-10-28".parse().unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn the_allowed_set_holds_cited_sources_and_gazettes_pages_and_not_the_articles_own() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        let pages = day_pages(&fixture);
        let lead = allowed(&articles[0], &pages);
        for address in [
            "https://example.org/lead-story-one",
            "https://example.org/lead-story-two",
            "/stories/2026-11-28-long-view/",
            "/editions/2026-11-28/",
            "/editions/2026-11-28/#2026-11-28-a-brief",
            "/stories/2026-11-20-old-story/",
            "/editions/2026-11-20/#2026-11-20-old-brief",
            "/editions/2026-11-20/",
            "/stories/2026-10-28-thirty-one/",
        ] {
            assert!(lead.contains(address), "{address}");
        }
        assert!(!lead.contains("/stories/2026-11-28-lead-story/"));
        assert!(!lead.contains("https://example.org/long-view-one"));
        assert_eq!(
            lead.get("/stories/2026-11-20-old-story/").unwrap().name(),
            "An old story, corrected"
        );
    }

    #[test]
    fn a_brief_is_a_place_on_its_dated_page_and_never_links_to_it() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        let brief = allowed(&articles[3], &day_pages(&fixture));
        assert!(!brief.contains("/editions/2026-11-28/#2026-11-28-a-brief"));
        assert!(!brief.contains("/stories/2026-11-28-a-brief/"));
        assert!(brief.contains("/stories/2026-11-28-lead-story/"));
        assert!(brief.contains("/editions/2026-11-28/"));
    }

    #[test]
    fn a_corrected_brief_never_links_to_its_place_on_the_page_that_printed_it() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        let corrected = allowed(&articles[5], &day_pages(&fixture));
        assert!(!corrected.contains("/editions/2026-11-20/#2026-11-20-old-brief"));
        assert!(corrected.contains("/editions/2026-11-20/"));
        assert!(corrected.contains("/stories/2026-11-20-old-story/"));
    }

    #[test]
    fn a_story_the_makeup_held_or_folded_has_no_page() {
        let fixture = fixture();
        // A story placed in an earlier candidate and then held is in neither
        // the sealed edition nor the coverage record.
        placed(&fixture.store, &fixture.edition.date, "held-story", "Held");
        let pages = day_pages(&fixture);
        assert!(
            !pages.iter().any(|page| page.path.contains("held-story")),
            "{pages:#?}"
        );
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        assert!(!allowed(&articles[0], &pages).contains("/stories/2026-11-28-held-story/"));
    }

    #[test]
    fn the_article_page_prints_every_text_character_for_character() {
        let fixture = fixture();
        let articles = articles(&fixture.store, &fixture.edition).unwrap();
        let page = article_page(&articles[0]);
        assert!(page.starts_with("# 2026-11-28-lead-story\n"), "{page}");
        for passage in marks::running_text(&articles[0].article) {
            assert!(page.contains(&format!("\n{}\n", passage.text)), "{page}");
        }
        assert!(page.contains("The lead today\u{2019}s <news>."), "{page}");
        assert!(
            page.contains("- Source lead-story-one: https://example.org/lead-story-one\n"),
            "{page}"
        );
        let corrected = article_page(&articles[4]);
        assert!(corrected.contains("cites no source"), "{corrected}");
    }

    #[test]
    fn the_own_pages_page_lists_the_day_then_thirty_days_and_no_more() {
        let fixture = fixture();
        let pages = day_pages(&fixture);
        let at = |path: &str| pages.iter().find(|page| page.path == path).unwrap();
        assert_eq!(at("/stories/2026-10-29-thirty/").days_before, 30);
        assert_eq!(at("/stories/2026-10-28-thirty-one/").days_before, 31);
        assert_eq!(at("/editions/2026-10-28/").days_before, 31);
        let page = own_pages_page(&pages, fixture.edition.date);
        let day = page
            .find("## The day's edition, November 28, 2026")
            .unwrap();
        let before = page.find("## The 30 days before").unwrap();
        assert!(day < before);
        for (line, place) in [
            (
                "- The edition of November 28, 2026: /editions/2026-11-28/\n",
                day,
            ),
            (
                "- “The lead”, a story of November 28, 2026: /stories/2026-11-28-lead-story/\n",
                day,
            ),
            (
                "- “A brief”, a brief of November 28, 2026: /editions/2026-11-28/#2026-11-28-a-brief\n",
                day,
            ),
            (
                "- “An old story, corrected”, a story of November 20, 2026: /stories/2026-11-20-old-story/\n",
                before,
            ),
            (
                "- “An old brief, corrected”, a brief of November 20, 2026: /editions/2026-11-20/#2026-11-20-old-brief\n",
                before,
            ),
            (
                "- The edition of November 20, 2026: /editions/2026-11-20/\n",
                before,
            ),
            (
                "- “Thirty days back”, a story of October 29, 2026: /stories/2026-10-29-thirty/\n",
                before,
            ),
        ] {
            let found = page.find(line).unwrap_or_else(|| panic!("{line}\n{page}"));
            assert!(found > place, "{line}");
        }
        assert!(!page.contains("thirty-one"), "{page}");
        assert!(!page.contains("/editions/2026-10-28/"), "{page}");
        let newest = page.find("/editions/2026-11-20/\n").unwrap();
        let oldest = page.find("/stories/2026-10-29-thirty/").unwrap();
        assert!(newest < oldest);
        assert!(page.contains("An older page Gazette published is accepted too"));
    }

    #[test]
    fn a_newsroom_that_has_published_nothing_lists_only_the_day() {
        let mut fixture = fixture();
        Coverage::default().save(&fixture.store).unwrap();
        fixture.edition.corrections.clear();
        assert_eq!(published_editions(&fixture.store, None).unwrap(), []);
        let pages = own_pages(&fixture.store, &fixture.edition, &[]).unwrap();
        assert!(pages.iter().all(|page| page.days_before == 0), "{pages:#?}");
        assert_eq!(pages.len(), 5);
        let page = own_pages_page(&pages, fixture.edition.date);
        assert!(page.contains("Gazette published nothing in the thirty days before."));
    }
}
