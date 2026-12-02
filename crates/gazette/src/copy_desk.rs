//! What the copy desk may link and the pages it reads: the day's articles
//! with their keys and sources, Gazette's own pages, and each article's
//! allowed set. Everything here reads the newsroom's store and launches
//! nothing.

use crate::article::Article;
use crate::collect::SiteCapture;
use crate::coverage::Coverage;
use crate::error::{Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::json;
use crate::marks::{self, Allowed, ArticleMarks, Check, Link};
use crate::opening::Opening;
use crate::paper::records::Launched;
use crate::publish::candidate::Edition;
use crate::publish::release::Feed;
use crate::published::{Place, first_place};
use crate::record::{ActiveDay, COPY_DESK_TASK, Sealed};
use crate::render::{long_date, resolve_source};
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// How many days before the edition's date the page of Gazette's own pages
/// reaches back.
pub const WINDOW_DAYS: i64 = 90;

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
    /// The story's or brief's place in the edition that first printed it,
    /// where the sealed edition or its release says; `None` for an edition.
    pub place: Option<Place>,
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
        place: None,
        date: day,
        days_before: 0,
    });
    let full = std::iter::once((&edition.lead, Place::Lead))
        .chain(edition.talker.iter().map(|placed| (placed, Place::Talker)))
        .chain(
            edition
                .long_view
                .iter()
                .map(|placed| (placed, Place::LongView)),
        )
        .chain(
            edition
                .stories
                .iter()
                .map(|placed| (placed, Place::AlsoToday)),
        );
    for (placed, place) in full {
        pages.push(OwnPage {
            path: story_path(&placed.story),
            name: headline(&placed.article)?,
            kind: PageKind::Story,
            place: Some(place),
            date: day,
            days_before: 0,
        });
    }
    for placed in &edition.briefs {
        pages.push(OwnPage {
            path: brief_place(day, &placed.story),
            name: headline(&placed.article)?,
            kind: PageKind::Brief,
            place: Some(Place::Brief),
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
    let mut sealed = BTreeMap::new();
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
        // The page lists no story older than its window, so none needs its
        // place read.
        let place = (before(date) <= WINDOW_DAYS)
            .then(|| first_place(store, story, &mut sealed))
            .flatten();
        let (path, kind, date) = match brief_page_date(&version.page) {
            Some(date) => (brief_place(date, &story.story_id), PageKind::Brief, date),
            None => (story_path(&story.story_id), PageKind::Story, date),
        };
        published_pages.push(OwnPage {
            path,
            name: headline(reference)?,
            kind,
            place,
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
            place: None,
            date: *date,
            days_before: before(*date),
        });
    }
    // Newest first; within a day, the edition, then its stories in their
    // places as the front page runs them, then its briefs, each by path.
    published_pages.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| order(a).cmp(&order(b)))
            .then_with(|| a.path.cmp(&b.path))
    });
    pages.extend(published_pages);
    Ok(pages)
}

fn order(page: &OwnPage) -> u8 {
    match (page.kind, page.place) {
        (PageKind::Edition, _) => 0,
        (PageKind::Story, Some(Place::Lead)) => 1,
        (PageKind::Story, Some(Place::Talker)) => 2,
        (PageKind::Story, Some(Place::LongView)) => 3,
        (PageKind::Story, Some(Place::AlsoToday)) => 4,
        (PageKind::Story, _) => 5,
        (PageKind::Brief, _) => 6,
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
/// ninety days before the edition's date, newest first, each with its
/// headline, its place in its edition, its date and its path.
pub fn own_pages_page(own_pages: &[OwnPage], date: EditionDate) -> String {
    let mut page = String::from("# Gazette's own pages\n\n");
    page.push_str(
        "A link to one of Gazette's own pages gives its path exactly as it stands here. \
         Each story stands with its place in the edition that first printed it, so a story \
         named by its place, such as an edition's lead or long view, is found here by that \
         place and its date.\n\n",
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
        page.push_str("Gazette published nothing in the ninety days before.\n");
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
    let date = long_date(own.date.date());
    let name = &own.name;
    let what = match (own.kind, own.place) {
        (PageKind::Edition, _) => own.name.clone(),
        (PageKind::Brief, _) => format!("“{name}”, a brief of {date}"),
        (PageKind::Story, Some(Place::Lead)) => format!("“{name}”, the lead of {date}"),
        (PageKind::Story, Some(Place::LongView)) => format!("“{name}”, the long view of {date}"),
        (PageKind::Story, Some(Place::Talker)) => format!("“{name}”, the talker of {date}"),
        (PageKind::Story, Some(Place::AlsoToday)) => {
            format!("“{name}”, a story under “Also today” on {date}")
        }
        (PageKind::Story, _) => format!("“{name}”, a story of {date}"),
    };
    format!("- {what}: {}\n", own.path)
}

/// The copy desk's note, prose, in each attempt's output directory.
pub const NOTE: &str = "note.md";

/// Reads a file the copy desk left in its output through the store, so that
/// a symlink, a pipe or anything else but a regular file inside the newsroom
/// reads as none and nothing waits on it.
pub(crate) fn read_filed(store: &Store, path: &Path) -> Option<Vec<u8>> {
    let reference = store.reference(path).ok()?;
    store.read_if_present(&reference).ok().flatten()
}

/// The output directory of each attempt of the copy desk's task, in attempt
/// order: `days/<date>/tasks/copy-desk/attempt-<n>/output`.
pub fn attempts(store: &Store, date: EditionDate) -> Result<Vec<(u32, PathBuf)>> {
    let dir = store.path(&crate::tasks::task_dir(&date, COPY_DESK_TASK)?);
    let mut attempts = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(attempts),
        Err(error) => {
            return Err(Error::new(format!(
                "cannot list {}: {error}",
                dir.display()
            )));
        }
    };
    for entry in entries {
        let entry =
            entry.map_err(|error| Error::new(format!("cannot list {}: {error}", dir.display())))?;
        if let Some(number) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix("attempt-"))
            .and_then(|number| number.parse::<u32>().ok())
        {
            attempts.push((number, entry.path().join("output")));
        }
    }
    attempts.sort();
    Ok(attempts)
}

/// A mark the works dropped when it settled the step, with the check it
/// failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dropped {
    pub link: Link,
    pub check: Check,
    pub sentence: String,
}

/// One article's filing as the works read it: the attempt it came from, the
/// marks that passed and the marks dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filed {
    pub attempt: u32,
    pub marks: ArticleMarks,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<Dropped>,
}

/// The works' own reading of the copy desk's step, saved at
/// `days/<date>/copy-desk/settled.json` when the step is recorded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settled {
    /// Each article with a readable filing, by key.
    pub filed: BTreeMap<StoryId, Filed>,
    /// The articles with no readable filing, in reading order; each prints
    /// as sealed.
    pub undone: Vec<StoryId>,
    /// The latest readable note, with the attempt it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<Ref>,
}

/// Reads, outside any confinement, each article's latest filing that can be
/// read and parsed, falling back through earlier attempts, and puts every
/// mark through every check again. The note is read the same way.
pub fn settle(
    store: &Store,
    edition: &Edition,
    attempts: &[(u32, PathBuf)],
    published: &[EditionDate],
) -> Result<Settled> {
    let articles = articles(store, edition)?;
    let own_pages = own_pages(store, edition, published)?;
    let mut settled = Settled::default();
    for article in &articles {
        let filing = attempts.iter().rev().find_map(|(attempt, output)| {
            let path = output
                .join(crate::tools::marks::MARKS)
                .join(format!("{}.json", article.key));
            let bytes = read_filed(store, &path)?;
            let marks: ArticleMarks = serde_json::from_slice(&bytes).ok()?;
            Some((*attempt, marks))
        });
        let Some((attempt, filing)) = filing else {
            settled.undone.push(article.key.clone());
            continue;
        };
        let checked = marks::check(&article.article, &filing, &allowed(article, &own_pages));
        let dropped = checked
            .problems
            .into_iter()
            .map(|problem| Dropped {
                link: filing.links[problem.mark].clone(),
                check: problem.check,
                sentence: problem.sentence,
            })
            .collect();
        settled.filed.insert(
            article.key.clone(),
            Filed {
                attempt,
                marks: ArticleMarks {
                    links: checked
                        .passed
                        .into_iter()
                        .map(|resolved| resolved.link)
                        .collect(),
                },
                dropped,
            },
        );
    }
    settled.note = attempts.iter().rev().find_map(|(_, output)| {
        let path = output.join(NOTE);
        String::from_utf8(read_filed(store, &path)?).ok()?;
        store.reference(&path).ok()
    });
    Ok(settled)
}

/// The marks the press will print, sealed beside the edition's candidate:
/// each article the copy desk filed for, by key, with the marks that
/// passed, and the addresses the opening check found dead.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedMarks {
    pub articles: BTreeMap<StoryId, ArticleMarks>,
    pub dead: BTreeSet<String>,
}

impl SealedMarks {
    /// The marks that passed the settling, less every mark on an address the
    /// opening check found dead, with those addresses.
    pub fn of(settled: &Settled, dead: BTreeSet<String>) -> Self {
        SealedMarks {
            articles: settled
                .filed
                .iter()
                .map(|(key, filed)| {
                    let links = filed
                        .marks
                        .links
                        .iter()
                        .filter(|link| !dead.contains(&link.address))
                        .cloned()
                        .collect();
                    (key.clone(), ArticleMarks { links })
                })
                .collect(),
            dead,
        }
    }
}

/// The outside addresses the day's pages would link, which the opening
/// check asks: the address of every mark that passed and is not one of
/// Gazette's own pages, and the public address of every source a source line
/// names under a table or a figure of any article the press prints.
pub fn addresses(store: &Store, edition: &Edition, settled: &Settled) -> Result<BTreeSet<String>> {
    let mut addresses: BTreeSet<String> = settled
        .filed
        .values()
        .flat_map(|filed| &filed.marks.links)
        .map(|link| link.address.clone())
        .filter(|address| !address.starts_with('/'))
        .collect();
    for article in articles(store, edition)? {
        for citation in source_line_citations(&article.article) {
            let source = resolve_source(store, citation).map_err(Error::new)?;
            addresses.insert(source.public_url);
        }
    }
    Ok(addresses)
}

/// The citations a source line names: those of each table, its cells
/// included, and of each figure.
fn source_line_citations(article: &Article) -> Vec<&str> {
    let mut citations = Vec::new();
    for element in &article.body {
        match element {
            crate::article::Element::Comparison {
                headers,
                rows,
                citations: own,
            } => {
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    citations.extend(cell.citations.iter().map(String::as_str));
                }
                citations.extend(own.iter().map(String::as_str));
            }
            crate::article::Element::Figure { citations: own, .. } => {
                citations.extend(own.iter().map(String::as_str));
            }
            _ => {}
        }
    }
    citations
}

/// `days/<date>/copy-desk/opening.json`.
pub fn opening_ref(date: EditionDate) -> Result<Ref> {
    Ref::new(format!("days/{date}/copy-desk/opening.json"))
}

/// `publications/candidates/<name>/marks.json`, beside the sealed edition's
/// `edition.json`.
pub fn marks_ref(edition: &Sealed) -> Result<Ref> {
    let (folder, _) = edition
        .reference
        .as_str()
        .rsplit_once('/')
        .ok_or_else(|| Error::new(format!("{} names no candidate", edition.reference)))?;
    Ref::new(format!("{folder}/marks.json"))
}

/// Writes the sealed marks once beside the edition's candidate and returns
/// their reference and hash.
pub fn seal(store: &Store, edition: &Sealed, marks: &SealedMarks) -> Result<Sealed> {
    let reference = marks_ref(edition)?;
    let bytes = json::to_bytes(marks);
    store.write_once(&reference, &bytes)?;
    Ok(Sealed {
        reference,
        sha256: json::sha256_hex(&bytes),
    })
}

/// `days/<date>/copy-desk/settled.json`.
pub fn settled_ref(date: EditionDate) -> Result<Ref> {
    Ref::new(format!("days/{date}/copy-desk/settled.json"))
}

/// One article's links as the press prints them, with the harness and model
/// of the copy desk attempt whose filing stands, where they can be read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedArticle {
    pub marks: ArticleMarks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_desk: Option<Launched>,
}

/// Everything the press takes from the copy desk, settled once before its
/// delivery begins and kept in the delivery's intent, so that every build of
/// the delivery's release prints the same links.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Printed {
    /// Each article whose marks the press prints, by key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub articles: BTreeMap<StoryId, PrintedArticle>,
    /// The addresses the opening check found dead.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub dead: BTreeSet<String>,
    /// The address the statistics were read from: `<base_url>/stats.json` of
    /// the day's site capture, absent when the day collected no site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistics: Option<String>,
    /// The copy desk report, absent whenever it was not compiled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// What the press could not take from the copy desk, one sentence each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unprinted: Vec<String>,
}

/// Settles what the press prints of the copy desk's work: the sealed marks,
/// read through the hash the day's record holds, less every mark that no
/// longer matches the sealed article it names; the dead addresses; the
/// statistics' address; the copy desk's harness and model for each
/// article; and the copy desk report, compiled once the marks are settled.
/// It cannot fail: whatever it cannot read gives nothing to print and a
/// sentence.
pub fn printed(store: &Store, active: &ActiveDay, edition: &Edition) -> Printed {
    let mut printed = Printed::default();
    printed.statistics = statistics_address(store, active, &mut printed.unprinted);
    let Some((Some(sealed), undone)) = active.copy_desk() else {
        return printed;
    };
    let mut listed = BTreeMap::new();
    let mut left_out = Vec::new();
    match sealed_marks(store, sealed) {
        Ok(marks) => {
            settle_printed(
                store,
                active.date,
                edition,
                marks,
                &mut printed,
                &mut listed,
                &mut left_out,
            );
        }
        Err(reason) => {
            printed.unprinted.push(reason.clone());
            left_out.push(reason);
        }
    }
    match report(
        store,
        active.date,
        edition,
        &printed,
        &listed,
        &left_out,
        undone,
    ) {
        Ok(page) => printed.report = Some(page),
        Err(error) => printed
            .unprinted
            .push(format!("the copy desk report cannot be compiled: {error}")),
    }
    printed
}

/// Puts each article's sealed marks against its sealed article, keeping
/// those that still match, and lists each kept link for the report with
/// where it leads. Each mark left out is named in `left_out` and among the
/// value's sentences.
fn settle_printed(
    store: &Store,
    date: EditionDate,
    edition: &Edition,
    marks: SealedMarks,
    printed: &mut Printed,
    listed: &mut BTreeMap<StoryId, Vec<Listed>>,
    left_out: &mut Vec<String>,
) {
    let mut leave_out = |printed: &mut Printed, sentence: String| {
        printed.unprinted.push(sentence.clone());
        left_out.push(sentence);
    };
    let mut copy_desk = CopyDeskLaunches::read(store, date, &mut printed.unprinted);
    let sealed_articles: BTreeMap<StoryId, Ref> = reading_order(edition).into_iter().collect();
    let own = own_pages(store, edition, &[]).unwrap_or_default();
    for (key, filed) in marks.articles {
        let Some(reference) = sealed_articles.get(&key) else {
            leave_out(
                printed,
                format!("the marks for {key} name no article of the edition and are not printed"),
            );
            continue;
        };
        let article = store
            .read(reference)
            .and_then(|bytes| Article::parse(&bytes).map_err(Error::new));
        let article = match article {
            Ok(article) => article,
            Err(error) => {
                leave_out(
                    printed,
                    format!(
                        "the sealed article of {key} cannot be read, so its marks are not printed: {error}"
                    ),
                );
                continue;
            }
        };
        let checked = against_text(&article, &filed);
        for problem in &checked.problems {
            let link = &filed.links[problem.mark];
            leave_out(
                printed,
                format!(
                    "the link on {:?} to {} no longer matches the sealed article of {key} and is not printed",
                    link.words, link.address
                ),
            );
        }
        listed.insert(key.clone(), list(store, &article, &checked.passed, &own));
        let launched = copy_desk.of(&key, &mut printed.unprinted);
        printed.articles.insert(
            key,
            PrintedArticle {
                marks: ArticleMarks {
                    links: checked
                        .passed
                        .into_iter()
                        .map(|resolved| resolved.link)
                        .collect(),
                },
                copy_desk: launched,
            },
        );
    }
    printed.dead = marks.dead;
}

/// One printed link as the report lists it.
struct Listed {
    words: String,
    address: String,
    /// The source's name or the page's headline, where it can be read.
    leads_to: Option<String>,
    /// Whether it leads to a source the passage holding its words does not
    /// cite. A link to one of Gazette's own pages never does.
    cross_passage: bool,
}

/// The printed links of one article, in filing order, each with where it
/// leads and whether it crosses its passage.
fn list(
    store: &Store,
    article: &Article,
    passed: &[marks::Resolved],
    own: &[OwnPage],
) -> Vec<Listed> {
    let texts = marks::running_text(article);
    let address = |citation: &str| resolve_source(store, citation).ok();
    passed
        .iter()
        .map(|resolved| {
            let link = &resolved.link;
            let own_page = link.address.starts_with('/');
            let leads_to = if own_page {
                own_page_name(&link.address, own).map(|name| format!("“{name}”"))
            } else {
                article
                    .citations()
                    .into_iter()
                    .filter_map(address)
                    .find(|source| source.public_url == link.address)
                    .map(|source| source.description)
            };
            let cross_passage = !own_page
                && !texts[resolved.text]
                    .citations
                    .iter()
                    .filter_map(|citation| address(citation))
                    .any(|source| source.public_url == link.address);
            Listed {
                words: link.words.clone(),
                address: link.address.clone(),
                leads_to,
                cross_passage,
            }
        })
        .collect()
}

/// The headline or date of one of Gazette's own pages.
fn own_page_name(path: &str, own: &[OwnPage]) -> Option<String> {
    if let Some(page) = own.iter().find(|page| page.path == path) {
        return Some(page.name.clone());
    }
    let date: EditionDate = path
        .strip_prefix("/editions/")?
        .strip_suffix('/')?
        .parse()
        .ok()?;
    Some(format!("The edition of {}", long_date(date.date())))
}

/// The copy desk report: one page in Markdown for the reader's editor,
/// compiled from the copy desk's note, the settling's and the opening
/// check's saved results and what the press will print, so the same
/// results compile the same page. Its sections, in order: the note; the
/// links printed, article by article; the marks dropped; what the opening
/// check found; what the copy desk left undone. The last three appear only
/// when they have something to say.
fn report(
    store: &Store,
    date: EditionDate,
    edition: &Edition,
    printed: &Printed,
    listed: &BTreeMap<StoryId, Vec<Listed>>,
    left_out: &[String],
    undone: Option<&str>,
) -> Result<String> {
    let settled: Settled = store.read_json(&settled_ref(date)?)?;
    let opening: Opening = store.read_json(&opening_ref(date)?)?;
    let note = match &settled.note {
        Some(reference) => Some(
            String::from_utf8(store.read(reference)?)
                .map_err(|_| Error::new(format!("{reference} is not UTF-8")))?,
        ),
        None => None,
    };
    let order = reading_order(edition);
    let headline = |key: &StoryId| -> String {
        order
            .iter()
            .find(|(placed, _)| placed == key)
            .and_then(|(_, reference)| store.read(reference).ok())
            .and_then(|bytes| Article::parse(&bytes).ok())
            .map_or_else(|| key.to_string(), |article| article.title)
    };
    let keys: Vec<&StoryId> = order.iter().map(|(key, _)| key).collect();

    let mut page = format!(
        "# The copy desk report for the edition of {}\n\n",
        long_date(date.date())
    );

    page.push_str("## The copy desk's note\n\n");
    match note.as_deref() {
        None => page.push_str("The copy desk wrote no note.\n\n"),
        Some(note) if note.trim().is_empty() => {
            page.push_str("The copy desk's note is empty.\n\n");
        }
        Some(note) => {
            page.push_str(note.trim_end());
            page.push_str("\n\n");
        }
    }

    page.push_str("## The links printed\n\n");
    let printed_keys: Vec<&StoryId> = keys
        .iter()
        .copied()
        .filter(|key| printed.articles.contains_key(*key))
        .collect();
    if printed_keys.is_empty() {
        page.push_str("No link is printed.\n\n");
    }
    for key in printed_keys {
        page.push_str(&format!("### “{}”\n\n", headline(key)));
        let links = listed.get(key).map(Vec::as_slice).unwrap_or_default();
        if links.is_empty() {
            let filed_empty = settled
                .filed
                .get(key)
                .is_some_and(|filed| filed.marks.links.is_empty() && filed.dropped.is_empty());
            page.push_str(if filed_empty {
                "The copy desk read it and linked nothing.\n\n"
            } else {
                "None of its links is printed.\n\n"
            });
            continue;
        }
        for link in links {
            let leads_to = match &link.leads_to {
                Some(name) => format!("{name}, {}", link.address),
                None => link.address.clone(),
            };
            let cross = if link.cross_passage {
                " (cross-passage)"
            } else {
                ""
            };
            page.push_str(&format!("- “{}” leads to {leads_to}{cross}\n", link.words));
        }
        page.push('\n');
    }

    let dropped: Vec<String> = keys
        .iter()
        .filter_map(|key| settled.filed.get(*key).map(|filed| (key, filed)))
        .flat_map(|(key, filed)| {
            let headline = headline(key);
            filed.dropped.iter().map(move |dropped| {
                format!(
                    "- In “{headline}”, “{}” to {} failed {}: {}.\n",
                    dropped.link.words,
                    dropped.link.address,
                    dropped.check.name(),
                    dropped.sentence
                )
            })
        })
        .collect();
    if !dropped.is_empty() || !left_out.is_empty() {
        page.push_str("## The marks dropped\n\n");
        if !dropped.is_empty() {
            page.push_str("The works dropped these marks when it settled the step:\n\n");
            page.push_str(&dropped.concat());
            page.push('\n');
        }
        if !left_out.is_empty() {
            page.push_str("The press left these out:\n\n");
            for sentence in left_out {
                page.push_str(&format!("- {sentence}\n"));
            }
            page.push('\n');
        }
    }

    let dead = opening.dead();
    let dead_links: Vec<String> = keys
        .iter()
        .filter_map(|key| settled.filed.get(*key).map(|filed| (key, filed)))
        .flat_map(|(key, filed)| {
            let headline = headline(key);
            let dead = &dead;
            filed
                .marks
                .links
                .iter()
                .filter(move |link| dead.contains(&link.address))
                .map(move |link| {
                    format!("- In “{headline}”, “{}” to {}\n", link.words, link.address)
                })
        })
        .collect();
    // Under a table or a figure the press names a source plainly when its
    // address was found dead, so the report says which sources it named so.
    let mut dead_sources: Vec<String> = Vec::new();
    for article in articles(store, edition).unwrap_or_default() {
        let headline = headline(&article.key);
        for citation in source_line_citations(&article.article) {
            let Ok(source) = resolve_source(store, citation) else {
                continue;
            };
            let line = format!(
                "- Under a table or figure in “{headline}”, {} at {}\n",
                source.description, source.public_url
            );
            if printed.dead.contains(&source.public_url) && !dead_sources.contains(&line) {
                dead_sources.push(line);
            }
        }
    }
    let unsettled = opening.unsettled();
    let account = match &opening {
        Opening::FromCapture => {
            Some("The day ran from a capture, so the opening check asked no address.".to_string())
        }
        Opening::NotRun { reason } => Some(format!(
            "The opening check did not run, so every link was kept: {reason}."
        )),
        Opening::Asked { .. } => None,
    };
    if account.is_some()
        || !dead_links.is_empty()
        || !dead_sources.is_empty()
        || !unsettled.is_empty()
    {
        page.push_str("## What the opening check found\n\n");
        if let Some(account) = account {
            page.push_str(&account);
            page.push_str("\n\n");
        }
        if !dead_links.is_empty() {
            page.push_str("It dropped these links, whose addresses do not exist:\n\n");
            page.push_str(&dead_links.concat());
            page.push('\n');
        }
        if !dead_sources.is_empty() {
            page.push_str(
                "These sources are named without a link, since their addresses do not exist:\n\n",
            );
            page.push_str(&dead_sources.concat());
            page.push('\n');
        }
        if !unsettled.is_empty() {
            page.push_str("It could not settle these addresses, and their links were kept:\n\n");
            for (address, detail) in unsettled {
                page.push_str(&format!("- {address}: {detail}\n"));
            }
            page.push('\n');
        }
    }

    if !settled.undone.is_empty() || undone.is_some() {
        page.push_str("## What the copy desk left undone\n\n");
        if !settled.undone.is_empty() {
            for key in &settled.undone {
                page.push_str(&format!(
                    "- “{}” has no filing, so it prints as sealed.\n",
                    headline(key)
                ));
            }
            page.push('\n');
        }
        if let Some(undone) = undone {
            page.push_str(&format!("The step's account: {undone}.\n\n"));
        }
    }

    page.truncate(page.trim_end().len());
    page.push('\n');
    Ok(page)
}

/// Puts settled marks through the checks again against the article they
/// are printed with. They passed every check when they were sealed, so only
/// the checks against the article's running text can still refuse one.
pub fn against_text(article: &Article, marks: &ArticleMarks) -> marks::Checked {
    let allowed = Allowed::new(
        marks
            .links
            .iter()
            .map(|link| (link.address.clone(), String::new())),
        [],
        "",
    );
    marks::check(article, marks, &allowed)
}

/// The address the day's statistics were read from, when the day collected
/// a site and its capture can be read.
fn statistics_address(
    store: &Store,
    active: &ActiveDay,
    unprinted: &mut Vec<String>,
) -> Option<String> {
    let site = active.collected()?.site?;
    match store.read_json::<SiteCapture>(&site) {
        Ok(capture) => Some(format!("{}/stats.json", capture.base_url)),
        Err(error) => {
            unprinted.push(format!(
                "the site capture cannot be read, so the snapshot's source line is not linked: {error}"
            ));
            None
        }
    }
}

/// The sealed marks file, read through its hash.
fn sealed_marks(store: &Store, sealed: &Sealed) -> std::result::Result<SealedMarks, String> {
    let bytes = store.read(&sealed.reference).map_err(|error| {
        format!("the sealed marks cannot be read, so no link is printed: {error}")
    })?;
    if json::sha256_hex(&bytes) != sealed.sha256 {
        return Err(format!(
            "the sealed marks {} no longer match the hash the day recorded, so no link is printed",
            sealed.reference
        ));
    }
    json::parse(&bytes, sealed.reference.as_str())
        .map_err(|error| format!("the sealed marks cannot be read, so no link is printed: {error}"))
}

/// The sealed article of each article the press prints, by key, in
/// reading order.
fn reading_order(edition: &Edition) -> Vec<(StoryId, Ref)> {
    std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.long_view)
        .chain(&edition.stories)
        .chain(&edition.briefs)
        .map(|placed| (placed.story.clone(), placed.article.clone()))
        .chain(
            edition
                .corrections
                .iter()
                .map(|corrected| (corrected.story.clone(), corrected.article.clone())),
        )
        .collect()
}

/// The copy desk attempt whose filing stands for each article, from the
/// settling's saved result, and each attempt's harness and model, read once.
struct CopyDeskLaunches<'a> {
    store: &'a Store,
    date: EditionDate,
    attempts: BTreeMap<StoryId, u32>,
    read: BTreeMap<u32, Option<Launched>>,
}

impl<'a> CopyDeskLaunches<'a> {
    fn read(store: &'a Store, date: EditionDate, unprinted: &mut Vec<String>) -> Self {
        let settled =
            settled_ref(date).and_then(|reference| store.read_json::<Settled>(&reference));
        let attempts = match settled {
            Ok(settled) => settled
                .filed
                .into_iter()
                .map(|(key, filed)| (key, filed.attempt))
                .collect(),
            Err(error) => {
                unprinted.push(format!(
                    "the copy desk's settling cannot be read, so no notebook names the copy desk: {error}"
                ));
                BTreeMap::new()
            }
        };
        CopyDeskLaunches {
            store,
            date,
            attempts,
            read: BTreeMap::new(),
        }
    }

    /// The harness and model behind an article's filing, where its launch
    /// can be read.
    fn of(&mut self, key: &StoryId, unprinted: &mut Vec<String>) -> Option<Launched> {
        let attempt = *self.attempts.get(key)?;
        let (store, date) = (self.store, self.date);
        self.read
            .entry(attempt)
            .or_insert_with(|| {
                let output = crate::tasks::task_dir(&date, COPY_DESK_TASK)
                    .and_then(|task| task.join(&format!("attempt-{attempt}/output")));
                match output.and_then(|output| crate::day::launched::launched(store, &output)) {
                    Ok(launched) => Some(launched),
                    Err(error) => {
                        unprinted.push(format!(
                            "the copy desk's launch of attempt {attempt} cannot be read, so the notebooks of its articles do not name it: {error}"
                        ));
                        None
                    }
                }
            })
            .clone()
    }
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
    /// 20; coverage also holds a second November 20 story, a story of August
    /// 30 and one of August 29.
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
        let also_earlier = placed(&store, &earlier, "also-earlier", "Also earlier");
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
        let ninety: EditionDate = "2026-08-30".parse().unwrap();
        let ninety_one: EditionDate = "2026-08-29".parse().unwrap();
        let at_ninety = placed(&store, &ninety, "ninety", "Ninety days back");
        let at_ninety_one = placed(&store, &ninety_one, "ninety-one", "Ninety-one days back");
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
                    story_id: also_earlier.story.clone(),
                    current: 0,
                    versions: vec![version(
                        also_earlier.article.clone(),
                        "stories/2026-11-20-also-earlier/index.html",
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
                    story_id: at_ninety.story.clone(),
                    current: 0,
                    versions: vec![version(
                        at_ninety.article.clone(),
                        "stories/2026-08-30-ninety/index.html",
                    )],
                },
                Story {
                    story_id: at_ninety_one.story.clone(),
                    current: 0,
                    versions: vec![version(
                        at_ninety_one.article.clone(),
                        "stories/2026-08-29-ninety-one/index.html",
                    )],
                },
            ],
        };
        coverage.save(&store).unwrap();
        // The release every earlier delivery names gives one November 20
        // story the lead and the other a place under "Also today", and the
        // August 30 story the long view.
        let entry = |story: &StoryId, place: &str| {
            serde_json::json!({
                "title": "T", "standfirst": "S",
                "url": format!("https://gazette.example/stories/{story}/"),
                "published": story.date().unwrap().to_string(),
                "edition": story.date().unwrap().to_string(),
                "place": place,
            })
        };
        store
            .write_json_once(
                &r("publications/x/release/feed.json"),
                &serde_json::json!({"stories": [
                    entry(&old_story.story, "lead"),
                    entry(&also_earlier.story, "story"),
                    entry(&at_ninety.story, "long-view"),
                ]}),
            )
            .unwrap();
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
            &["2026-11-20".parse().unwrap(), "2026-08-29".parse().unwrap()],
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
            "/stories/2026-08-29-ninety-one/",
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
    fn the_own_pages_page_lists_the_day_then_ninety_days_and_no_more() {
        let fixture = fixture();
        let pages = day_pages(&fixture);
        let at = |path: &str| pages.iter().find(|page| page.path == path).unwrap();
        assert_eq!(at("/stories/2026-08-30-ninety/").days_before, 90);
        assert_eq!(at("/stories/2026-08-29-ninety-one/").days_before, 91);
        assert_eq!(at("/editions/2026-08-29/").days_before, 91);
        let page = own_pages_page(&pages, fixture.edition.date);
        let day = page
            .find("## The day's edition, November 28, 2026")
            .unwrap();
        let before = page.find("## The 90 days before").unwrap();
        assert!(day < before);
        for (line, place) in [
            (
                "- The edition of November 28, 2026: /editions/2026-11-28/\n",
                day,
            ),
            (
                "- “The lead”, the lead of November 28, 2026: /stories/2026-11-28-lead-story/\n",
                day,
            ),
            (
                "- “The long view”, the long view of November 28, 2026: /stories/2026-11-28-long-view/\n",
                day,
            ),
            (
                "- “Also today”, a story under “Also today” on November 28, 2026: /stories/2026-11-28-also-today/\n",
                day,
            ),
            (
                "- “A brief”, a brief of November 28, 2026: /editions/2026-11-28/#2026-11-28-a-brief\n",
                day,
            ),
            (
                "- “An old story, corrected”, the lead of November 20, 2026: /stories/2026-11-20-old-story/\n",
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
                "- “Ninety days back”, the long view of August 30, 2026: /stories/2026-08-30-ninety/\n",
                before,
            ),
        ] {
            let found = page.find(line).unwrap_or_else(|| panic!("{line}\n{page}"));
            assert!(found > place, "{line}");
        }
        assert!(!page.contains("ninety-one"), "{page}");
        assert!(!page.contains("/editions/2026-08-29/"), "{page}");
        let newest = page.find("/editions/2026-11-20/\n").unwrap();
        let oldest = page.find("/stories/2026-08-30-ninety/").unwrap();
        assert!(newest < oldest);
        assert!(page.contains("An older page Gazette published is accepted too"));
    }

    #[test]
    fn each_story_names_its_place_and_a_day_lists_its_stories_in_their_places() {
        let fixture = fixture();
        let pages = day_pages(&fixture);
        let at = |path: &str| pages.iter().find(|page| page.path == path).unwrap();
        assert_eq!(
            at("/stories/2026-11-28-lead-story/").place,
            Some(Place::Lead)
        );
        assert_eq!(
            at("/stories/2026-11-20-old-story/").place,
            Some(Place::Lead)
        );
        assert_eq!(
            at("/stories/2026-08-30-ninety/").place,
            Some(Place::LongView)
        );
        let page = own_pages_page(&pages, fixture.edition.date);
        let lead = page.find("/stories/2026-11-28-lead-story/").unwrap();
        let long_view = page.find("/stories/2026-11-28-long-view/").unwrap();
        let also_today = page.find("/stories/2026-11-28-also-today/").unwrap();
        assert!(lead < long_view && long_view < also_today, "{page}");
        // An earlier day lists its lead before a story under "Also today"
        // whose path sorts first.
        let earlier_lead = page.find("/stories/2026-11-20-old-story/").unwrap();
        let earlier_also = page
            .find("- “Also earlier”, a story under “Also today” on November 20, 2026: /stories/2026-11-20-also-earlier/\n")
            .unwrap_or_else(|| panic!("{page}"));
        assert!(earlier_lead < earlier_also, "{page}");
        assert!(page.contains("with its place in the edition that first printed it"));
        // A story whose place no record gives is named as a story of its date.
        let mut unplaced = at("/stories/2026-11-20-old-story/").clone();
        unplaced.place = None;
        assert_eq!(
            line(&unplaced),
            "- “An old story, corrected”, a story of November 20, 2026: /stories/2026-11-20-old-story/\n"
        );
    }

    fn write_filing(dir: &std::path::Path, key: &str, bytes: &[u8]) {
        let marks = dir.join(crate::tools::marks::MARKS);
        std::fs::create_dir_all(&marks).unwrap();
        std::fs::write(marks.join(format!("{key}.json")), bytes).unwrap();
    }

    fn filing(links: &[(&str, &str)]) -> Vec<u8> {
        json::to_bytes(&ArticleMarks {
            links: links
                .iter()
                .map(|(words, address)| Link {
                    words: words.to_string(),
                    address: address.to_string(),
                    occurrence: None,
                })
                .collect(),
        })
    }

    fn attempt_dirs(fixture: &Fixture, count: u32) -> Vec<(u32, PathBuf)> {
        (1..=count)
            .map(|attempt| {
                let output = fixture._dir.path().join(format!(
                    "days/2026-11-28/tasks/copy-desk/attempt-{attempt}/output"
                ));
                std::fs::create_dir_all(&output).unwrap();
                (attempt, output)
            })
            .collect()
    }

    #[test]
    fn the_works_reads_each_articles_latest_readable_filing() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 2);
        let lead = "2026-11-28-lead-story";
        let brief = "2026-11-28-a-brief";
        write_filing(
            &attempts[0].1,
            lead,
            &filing(&[("The lead", "/stories/2026-11-28-long-view/")]),
        );
        write_filing(&attempts[0].1, brief, &filing(&[]));
        let whole = filing(&[("A brief", "https://example.org/a-brief-one")]);
        write_filing(&attempts[1].1, lead, &whole[..whole.len() / 2]);
        write_filing(&attempts[1].1, brief, &whole);
        std::fs::write(attempts[0].1.join(NOTE), "Pujie has no page.\n").unwrap();
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        let lead = &settled.filed[&lead.parse::<StoryId>().unwrap()];
        assert_eq!(lead.attempt, 1);
        assert_eq!(
            lead.marks.links[0].address,
            "/stories/2026-11-28-long-view/"
        );
        let brief = &settled.filed[&brief.parse::<StoryId>().unwrap()];
        assert_eq!(brief.attempt, 2);
        assert_eq!(brief.marks.links.len(), 1);
        assert_eq!(
            settled.note.unwrap().as_str(),
            "days/2026-11-28/tasks/copy-desk/attempt-1/output/note.md"
        );
        assert_eq!(
            attempts,
            super::attempts(&fixture.store, fixture.edition.date).unwrap()
        );
    }

    #[test]
    fn a_filing_or_note_that_is_not_a_regular_file_is_read_as_none_without_waiting() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 2);
        let lead = "2026-11-28-lead-story";
        let brief = "2026-11-28-a-brief";
        write_filing(
            &attempts[0].1,
            lead,
            &filing(&[("The lead", "https://example.org/lead-story-one")]),
        );
        std::fs::write(attempts[0].1.join(NOTE), "Pujie has no page.\n").unwrap();
        let marks = attempts[1].1.join(crate::tools::marks::MARKS);
        std::fs::create_dir_all(&marks).unwrap();
        // A pipe would hold a plain read open until a writer came.
        let fifo = |path: &Path| {
            let status = std::process::Command::new("mkfifo")
                .arg(path)
                .status()
                .unwrap();
            assert!(status.success());
        };
        fifo(&marks.join(format!("{lead}.json")));
        fifo(&attempts[1].1.join(NOTE));
        let elsewhere = fixture._dir.path().join("elsewhere.json");
        std::fs::write(&elsewhere, filing(&[])).unwrap();
        std::os::unix::fs::symlink(&elsewhere, marks.join(format!("{brief}.json"))).unwrap();
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        assert_eq!(settled.filed[&lead.parse::<StoryId>().unwrap()].attempt, 1);
        assert!(settled.undone.contains(&brief.parse::<StoryId>().unwrap()));
        assert_eq!(
            settled.note.unwrap().as_str(),
            "days/2026-11-28/tasks/copy-desk/attempt-1/output/note.md"
        );
    }

    #[test]
    fn a_filing_written_past_the_tool_is_checked_and_its_bad_mark_dropped() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 1);
        write_filing(
            &attempts[0].1,
            "2026-11-28-lead-story",
            &filing(&[
                ("The lead", "https://example.org/lead-story-one"),
                ("Again", "https://elsewhere.invalid/"),
            ]),
        );
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        let filed = &settled.filed[&"2026-11-28-lead-story".parse::<StoryId>().unwrap()];
        assert_eq!(filed.marks.links.len(), 1);
        assert_eq!(filed.marks.links[0].words, "The lead");
        assert_eq!(filed.dropped.len(), 1);
        assert_eq!(filed.dropped[0].check, Check::OutsideTheSet);
        assert!(
            filed.dropped[0]
                .sentence
                .contains("https://elsewhere.invalid/")
        );
    }

    #[test]
    fn an_article_with_no_filing_is_left_undone_and_has_no_entry() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 1);
        write_filing(&attempts[0].1, "2026-11-28-lead-story", &filing(&[]));
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        assert_eq!(settled.filed.len(), 1);
        assert_eq!(
            settled
                .undone
                .iter()
                .map(StoryId::as_str)
                .collect::<Vec<_>>(),
            [
                "2026-11-28-long-view",
                "2026-11-28-also-today",
                "2026-11-28-a-brief",
                "2026-11-20-old-story",
                "2026-11-20-old-brief",
            ]
        );
        let sealed = SealedMarks::of(&settled, BTreeSet::new());
        assert_eq!(sealed.articles.len(), 1);
        assert_eq!(settled.note, None);
    }

    #[test]
    fn the_sealed_marks_hold_what_passed_and_are_written_once() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 1);
        write_filing(
            &attempts[0].1,
            "2026-11-28-lead-story",
            &filing(&[
                ("The lead", "https://example.org/lead-story-one"),
                ("Again", "https://elsewhere.invalid/"),
            ]),
        );
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        let marks = SealedMarks::of(&settled, BTreeSet::new());
        let edition = Sealed {
            reference: r("publications/candidates/edition-2026-11-28/edition.json"),
            sha256: String::new(),
        };
        let sealed = seal(&fixture.store, &edition, &marks).unwrap();
        assert_eq!(
            sealed.reference.as_str(),
            "publications/candidates/edition-2026-11-28/marks.json"
        );
        let bytes = fixture.store.read(&sealed.reference).unwrap();
        assert_eq!(json::sha256_hex(&bytes), sealed.sha256);
        let read: SealedMarks = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            read.articles[&"2026-11-28-lead-story".parse::<StoryId>().unwrap()]
                .links
                .iter()
                .map(|link| link.words.as_str())
                .collect::<Vec<_>>(),
            ["The lead"]
        );
        assert_eq!(seal(&fixture.store, &edition, &marks).unwrap(), sealed);
        assert!(seal(&fixture.store, &edition, &SealedMarks::default()).is_err());
    }

    #[test]
    fn the_addresses_asked_are_the_passed_marks_and_the_source_lines_and_no_own_page() {
        let mut fixture = fixture();
        let table = source(&fixture.store, "table-source");
        let figure = source(&fixture.store, "figure-source");
        let pixel = "evidence/assets/pixel.png";
        fixture.store.write_once(&r(pixel), b"png").unwrap();
        let article = write_article(
            &fixture.store,
            "publications/candidates/edition-2026-11-28/articles/with-a-table.json",
            "With a table",
            serde_json::json!([
                {"type": "paragraph", "text": "A table follows."},
                {"type": "comparison", "headers": [{"text": "Face"}], "rows": [[{"text": "Cupel", "citations": [table]}]]},
                {"type": "figure", "asset": pixel, "alt": "A face", "caption": "Cupel.", "citations": [figure]},
            ]),
        );
        fixture.edition.stories[0].article = article;
        let attempts = attempt_dirs(&fixture, 1);
        write_filing(
            &attempts[0].1,
            "2026-11-28-lead-story",
            &filing(&[
                ("The lead", "https://example.org/lead-story-one"),
                ("Again", "/stories/2026-11-28-long-view/"),
            ]),
        );
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        let addresses = addresses(&fixture.store, &fixture.edition, &settled).unwrap();
        assert_eq!(
            addresses.into_iter().collect::<Vec<_>>(),
            [
                "https://example.org/figure-source",
                "https://example.org/lead-story-one",
                "https://example.org/table-source",
            ]
        );
    }

    #[test]
    fn a_mark_on_a_dead_address_is_not_sealed_and_the_address_is() {
        let fixture = fixture();
        let attempts = attempt_dirs(&fixture, 1);
        write_filing(
            &attempts[0].1,
            "2026-11-28-lead-story",
            &filing(&[
                ("The lead", "https://example.org/lead-story-one"),
                ("Again", "https://example.org/lead-story-two"),
            ]),
        );
        let settled = settle(&fixture.store, &fixture.edition, &attempts, &[]).unwrap();
        let dead = BTreeSet::from(["https://example.org/lead-story-one".to_string()]);
        let sealed = SealedMarks::of(&settled, dead.clone());
        let links = &sealed.articles[&"2026-11-28-lead-story".parse::<StoryId>().unwrap()].links;
        assert_eq!(
            links
                .iter()
                .map(|link| link.address.as_str())
                .collect::<Vec<_>>(),
            ["https://example.org/lead-story-two"]
        );
        assert_eq!(sealed.dead, dead);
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
        assert!(page.contains("Gazette published nothing in the ninety days before."));
    }

    fn key(value: &str) -> StoryId {
        value.parse().unwrap()
    }

    fn link(words: &str, address: &str) -> Link {
        Link {
            words: words.into(),
            address: address.into(),
            occurrence: None,
        }
    }

    const LEAD: &str = "2026-11-28-lead-story";
    const BRIEF: &str = "2026-11-28-a-brief";

    /// Two sound links on the lead, one on the brief, and a dead address.
    fn sound_marks() -> SealedMarks {
        SealedMarks {
            articles: BTreeMap::from([
                (
                    key(LEAD),
                    ArticleMarks {
                        links: vec![
                            link("The lead", "https://example.org/lead-story-one"),
                            link("Again", "/stories/2026-11-28-long-view/"),
                        ],
                    },
                ),
                (
                    key(BRIEF),
                    ArticleMarks {
                        links: vec![link("A brief", "https://example.org/a-brief-one")],
                    },
                ),
            ]),
            dead: BTreeSet::from(["https://example.org/gone".to_string()]),
        }
    }

    /// The day as the press finds it: the marks sealed beside the edition's
    /// candidate, the copy desk's step recorded with their hash, the
    /// settling naming attempt 1 for each article and attempt 1's launch.
    fn sealed_day(fixture: &Fixture, marks: &SealedMarks) -> ActiveDay {
        let edition = Sealed {
            reference: r("publications/candidates/edition-2026-11-28/edition.json"),
            sha256: String::new(),
        };
        let sealed = seal(&fixture.store, &edition, marks).unwrap();
        let settled = Settled {
            filed: marks
                .articles
                .iter()
                .map(|(key, marks)| {
                    (
                        key.clone(),
                        Filed {
                            attempt: 1,
                            marks: marks.clone(),
                            dropped: vec![],
                        },
                    )
                })
                .collect(),
            undone: vec![],
            note: None,
        };
        fixture
            .store
            .write_json_once(&settled_ref(fixture.edition.date).unwrap(), &settled)
            .unwrap();
        fixture
            .store
            .write_json_once(
                &opening_ref(fixture.edition.date).unwrap(),
                &crate::opening::Opening::Asked {
                    answers: BTreeMap::new(),
                },
            )
            .unwrap();
        fixture
            .store
            .write_json_once(
                &r("days/2026-11-28/tasks/copy-desk/attempt-1/launch.json"),
                &serde_json::json!({"argv": [], "cwd": "/", "facts": {"harness": "claude", "model": "claude-haiku-5-5"}}),
            )
            .unwrap();
        let mut active = ActiveDay::new(fixture.edition.date, None, None);
        active.done.insert(
            "copy-desk".into(),
            crate::record::Done::CopyDesk {
                marks: Some(sealed),
                undone: None,
            },
        );
        active
    }

    fn words(printed: &Printed, article: &str) -> Vec<String> {
        printed.articles[&key(article)]
            .marks
            .links
            .iter()
            .map(|link| link.words.clone())
            .collect()
    }

    #[test]
    fn the_press_prints_the_sealed_marks_read_through_their_hash() {
        let fixture = fixture();
        let marks = sound_marks();
        let active = sealed_day(&fixture, &marks);
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(printed.unprinted, Vec::<String>::new());
        assert_eq!(words(&printed, LEAD), ["The lead", "Again"]);
        assert_eq!(words(&printed, BRIEF), ["A brief"]);
        assert_eq!(printed.dead, marks.dead);
        assert_eq!(
            printed.articles[&key(LEAD)].copy_desk,
            Some(Launched {
                harness: crate::bindings::Harness::Claude,
                model: "claude-haiku-5-5".into(),
            })
        );
        assert_eq!(printed.statistics, None);
        assert!(printed.report.is_some());
    }

    #[test]
    fn marks_whose_file_changed_or_is_gone_are_not_printed_and_the_reason_is_given() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        let Some((Some(sealed), _)) = active.copy_desk() else {
            panic!("the day holds sealed marks");
        };
        let path = fixture.store.path(&sealed.reference);
        let mut changed = sound_marks();
        changed.dead.clear();
        std::fs::write(&path, json::to_bytes(&changed)).unwrap();
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert!(printed.articles.is_empty() && printed.dead.is_empty());
        assert_eq!(printed.unprinted.len(), 1);
        assert!(
            printed.unprinted[0].contains("no longer match the hash"),
            "{:?}",
            printed.unprinted
        );

        std::fs::remove_file(&path).unwrap();
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        assert!(printed.articles.is_empty() && printed.dead.is_empty());
        assert_eq!(printed.unprinted.len(), 1);
        assert!(printed.unprinted[0].starts_with("the sealed marks cannot be read"));
    }

    #[test]
    fn a_mark_that_no_longer_matches_its_sealed_article_is_not_printed_and_is_named() {
        let fixture = fixture();
        let mut marks = sound_marks();
        marks.articles.get_mut(&key(LEAD)).unwrap().links.push(link(
            "Not in the lead",
            "https://example.org/lead-story-two",
        ));
        marks.articles.insert(
            key("2026-11-28-not-printed"),
            ArticleMarks {
                links: vec![link("Anything", "https://example.org/anything")],
            },
        );
        let active = sealed_day(&fixture, &marks);
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(words(&printed, LEAD), ["The lead", "Again"]);
        assert!(
            !printed
                .articles
                .contains_key(&key("2026-11-28-not-printed"))
        );
        assert_eq!(
            printed.unprinted,
            [
                "the link on \"Not in the lead\" to https://example.org/lead-story-two no longer matches the sealed article of 2026-11-28-lead-story and is not printed",
                "the marks for 2026-11-28-not-printed name no article of the edition and are not printed",
            ]
        );
    }

    #[test]
    fn a_day_that_collected_no_site_gives_the_snapshot_no_address() {
        let fixture = fixture();
        let mut active = sealed_day(&fixture, &sound_marks());
        let collect = |site: Option<Ref>| crate::record::Done::Collect {
            baseline: r("baselines/b.json"),
            changes: r("days/2026-11-28/changes.json"),
            site,
            statistics: None,
        };
        active.done.insert("collect".into(), collect(None));
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(printed.statistics, None);
        assert!(printed.unprinted.is_empty());

        let site = r("days/2026-11-28/site/site.json");
        fixture
            .store
            .write_json_once(
                &site,
                &SiteCapture {
                    base_url: "https://gazette.example".into(),
                    captured_at: time::OffsetDateTime::UNIX_EPOCH,
                    statistics: None,
                    pages: vec![],
                    problems: vec![],
                    note: None,
                },
            )
            .unwrap();
        active.done.insert("collect".into(), collect(Some(site)));
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(
            printed.statistics.as_deref(),
            Some("https://gazette.example/stats.json")
        );
    }

    #[test]
    fn a_launch_that_cannot_be_read_leaves_the_copy_desk_unnamed_and_the_marks_printed() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        std::fs::remove_file(
            fixture
                .store
                .path(&r("days/2026-11-28/tasks/copy-desk/attempt-1/launch.json")),
        )
        .unwrap();
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(words(&printed, LEAD), ["The lead", "Again"]);
        assert_eq!(printed.articles[&key(LEAD)].copy_desk, None);
        assert_eq!(printed.articles[&key(BRIEF)].copy_desk, None);
        assert_eq!(printed.unprinted.len(), 1, "{:?}", printed.unprinted);
        assert!(printed.unprinted[0].starts_with("the copy desk's launch of attempt 1"));

        std::fs::remove_file(
            fixture
                .store
                .path(&settled_ref(fixture.edition.date).unwrap()),
        )
        .unwrap();
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(words(&printed, BRIEF), ["A brief"]);
        assert_eq!(printed.articles[&key(BRIEF)].copy_desk, None);
        assert_eq!(printed.unprinted.len(), 2, "{:?}", printed.unprinted);
        assert!(printed.unprinted[0].starts_with("the copy desk's settling cannot be read"));
        assert!(printed.unprinted[1].starts_with("the copy desk report cannot be compiled"));
        assert_eq!(printed.report, None);
    }

    #[test]
    fn a_day_recorded_without_a_copy_desk_step_gives_an_empty_value_and_fails_nothing() {
        let fixture = fixture();
        let active = ActiveDay::new(fixture.edition.date, None, None);
        assert_eq!(
            printed(&fixture.store, &active, &fixture.edition),
            Printed::default()
        );
        let mut active = active;
        active.done.insert(
            "copy-desk".into(),
            crate::record::Done::CopyDesk {
                marks: None,
                undone: Some("no marks file could be sealed".into()),
            },
        );
        assert_eq!(
            printed(&fixture.store, &active, &fixture.edition),
            Printed::default()
        );
    }

    #[test]
    fn nothing_the_function_meets_makes_it_fail() {
        use std::os::unix::fs::PermissionsExt;

        // A sealed marks file that is not JSON, its hash recorded.
        let fixture = fixture();
        let mut active = sealed_day(&fixture, &sound_marks());
        let reference = r("publications/candidates/edition-2026-11-28/not-json.json");
        fixture.store.write_once(&reference, b"{ not json").unwrap();
        active.done.insert(
            "copy-desk".into(),
            crate::record::Done::CopyDesk {
                marks: Some(Sealed {
                    reference,
                    sha256: json::sha256_hex(b"{ not json"),
                }),
                undone: None,
            },
        );
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert!(printed.articles.is_empty(), "{printed:?}");
        assert_eq!(printed.unprinted.len(), 1);
        assert!(printed.unprinted[0].contains("is not valid"));

        // A sealed article that is gone.
        let mut fixture = super::tests::fixture();
        fixture.edition.corrections.clear();
        fixture.edition.long_view = None;
        fixture.edition.stories.clear();
        fixture.edition.briefs.clear();
        let marks = SealedMarks {
            articles: BTreeMap::from([(
                key(LEAD),
                ArticleMarks {
                    links: vec![link("The lead", "https://example.org/lead-story-one")],
                },
            )]),
            dead: BTreeSet::new(),
        };
        let active = sealed_day(&fixture, &marks);
        std::fs::remove_file(fixture.store.path(&fixture.edition.lead.article)).unwrap();
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        assert!(printed.articles.is_empty(), "{printed:?}");
        assert_eq!(printed.unprinted.len(), 1);
        assert!(printed.unprinted[0].starts_with("the sealed article of 2026-11-28-lead-story"));

        // A candidate folder that cannot be read.
        let fixture = super::tests::fixture();
        let active = sealed_day(&fixture, &sound_marks());
        let folder = fixture
            .store
            .path(&r("publications/candidates/edition-2026-11-28"));
        let permissions = std::fs::metadata(&folder).unwrap().permissions();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o000)).unwrap();
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        std::fs::set_permissions(&folder, permissions).unwrap();
        assert!(printed.articles.is_empty(), "{printed:?}");
        assert_eq!(printed.unprinted.len(), 1);
        assert!(printed.unprinted[0].starts_with("the sealed marks cannot be read"));
    }

    /// The day's saved settling, changed in place.
    fn resettle(fixture: &Fixture, change: impl FnOnce(&mut Settled)) {
        let reference = settled_ref(fixture.edition.date).unwrap();
        let mut settled: Settled = fixture.store.read_json(&reference).unwrap();
        change(&mut settled);
        fixture.store.replace_json(&reference, &settled).unwrap();
    }

    fn report(fixture: &Fixture, active: &ActiveDay) -> String {
        let printed = printed(&fixture.store, active, &fixture.edition);
        printed
            .report
            .unwrap_or_else(|| panic!("no report: {:?}", printed.unprinted))
    }

    /// The text of one section of a report, from its heading to the next.
    fn section<'a>(report: &'a str, heading: &str) -> &'a str {
        let start = report
            .find(&format!("\n## {heading}\n"))
            .unwrap_or_else(|| panic!("no section {heading:?} in:\n{report}"));
        let rest = &report[start + 1..];
        let end = rest[3..].find("\n## ").map_or(rest.len(), |end| end + 4);
        &rest[..end]
    }

    #[test]
    fn the_report_gives_the_note_as_written() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        let page = report(&fixture, &active);
        assert!(page.starts_with("# The copy desk report for the edition of November 28, 2026\n"));
        assert!(
            section(&page, "The copy desk's note").contains("The copy desk wrote no note."),
            "{page}"
        );

        let note = r("days/2026-11-28/tasks/copy-desk/attempt-1/output/note.md");
        let written = "Escape Wheel's own page was not among the lead's sources, so it is unlinked.\n\nThe brief and the lead give *different* counts of faces.\n";
        fixture.store.write_once(&note, written.as_bytes()).unwrap();
        resettle(&fixture, |settled| settled.note = Some(note.clone()));
        let page = report(&fixture, &active);
        assert!(
            section(&page, "The copy desk's note").contains(written),
            "{page}"
        );

        fixture.store.replace(&note, b"").unwrap();
        let page = report(&fixture, &active);
        assert!(
            section(&page, "The copy desk's note").contains("The copy desk's note is empty."),
            "{page}"
        );
    }

    #[test]
    fn every_printed_link_is_listed_with_its_words_and_where_it_leads() {
        let fixture = fixture();
        let mut marks = sound_marks();
        marks
            .articles
            .insert(key("2026-11-28-also-today"), ArticleMarks::default());
        let active = sealed_day(&fixture, &marks);
        let page = report(&fixture, &active);
        let links = section(&page, "The links printed");
        let lead = links.find("### “The lead”").expect("the lead's heading");
        let also = links.find("### “Also today”").expect("the story's heading");
        let brief = links.find("### “A brief”").expect("the brief's heading");
        assert!(lead < also && also < brief, "{links}");
        for line in [
            "- “The lead” leads to Source lead-story-one, https://example.org/lead-story-one\n",
            "- “Again” leads to “The long view”, /stories/2026-11-28-long-view/\n",
            "- “A brief” leads to Source a-brief-one, https://example.org/a-brief-one\n",
            "The copy desk read it and linked nothing.\n",
        ] {
            assert!(links.contains(line), "{line:?} not in:\n{links}");
        }
        assert!(!links.contains("cross-passage"), "{links}");
        for heading in [
            "The marks dropped",
            "What the opening check found",
            "What the copy desk left undone",
        ] {
            assert!(!page.contains(&format!("## {heading}")), "{page}");
        }
    }

    #[test]
    fn a_mark_the_press_left_out_is_not_among_the_links_printed_and_is_named_below() {
        let fixture = fixture();
        let mut marks = sound_marks();
        marks.articles.get_mut(&key(LEAD)).unwrap().links.push(link(
            "Not in the lead",
            "https://example.org/lead-story-two",
        ));
        let active = sealed_day(&fixture, &marks);
        let page = report(&fixture, &active);
        assert!(
            !section(&page, "The links printed").contains("Not in the lead"),
            "{page}"
        );
        assert!(
            section(&page, "The marks dropped").contains(
                "- the link on \"Not in the lead\" to https://example.org/lead-story-two no longer matches the sealed article of 2026-11-28-lead-story and is not printed\n"
            ),
            "{page}"
        );
    }

    #[test]
    fn a_link_to_a_source_its_passage_does_not_cite_is_marked_cross_passage() {
        let fixture = fixture();
        let one = "evidence/sources/lead-story-one.json";
        let two = "evidence/sources/lead-story-two.json";
        let body = serde_json::json!({
            "title": "The lead",
            "standfirst": "The standfirst.",
            "body": [
                {"type": "paragraph", "text": "Cupel ships seven faces.", "citations": [one]},
                {"type": "paragraph", "text": "The faces are listed.", "citations": [two]},
            ],
        });
        fixture
            .store
            .replace_json(&fixture.edition.lead.article, &body)
            .unwrap();
        let mut marks = sound_marks();
        marks.articles.insert(
            key(LEAD),
            ArticleMarks {
                links: vec![
                    link("Cupel", "https://example.org/lead-story-one"),
                    link("seven faces", "https://example.org/lead-story-two"),
                    link("listed", "/stories/2026-11-28-long-view/"),
                ],
            },
        );
        let active = sealed_day(&fixture, &marks);
        let page = report(&fixture, &active);
        let links = section(&page, "The links printed");
        for line in [
            "- “Cupel” leads to Source lead-story-one, https://example.org/lead-story-one\n",
            "- “seven faces” leads to Source lead-story-two, https://example.org/lead-story-two (cross-passage)\n",
            "- “listed” leads to “The long view”, /stories/2026-11-28-long-view/\n",
        ] {
            assert!(links.contains(line), "{line:?} not in:\n{links}");
        }
    }

    #[test]
    fn a_source_named_without_a_link_under_a_table_is_in_the_report() {
        let mut fixture = fixture();
        let table = source(&fixture.store, "table-source");
        let article = write_article(
            &fixture.store,
            "publications/candidates/edition-2026-11-28/articles/with-a-table.json",
            "With a table",
            serde_json::json!([
                {"type": "paragraph", "text": "A table follows."},
                {"type": "comparison", "headers": [{"text": "Face"}], "rows": [[{"text": "Cupel", "citations": [table]}]]},
            ]),
        );
        fixture.edition.stories[0].article = article;
        let mut marks = sound_marks();
        marks
            .dead
            .insert("https://example.org/table-source".to_string());
        let active = sealed_day(&fixture, &marks);
        let page = report(&fixture, &active);
        let opening = section(&page, "What the opening check found");
        assert!(
            opening.contains(
                "- Under a table or figure in “With a table”, Source table-source at https://example.org/table-source\n"
            ),
            "{page}"
        );
    }

    #[test]
    fn dropped_marks_dead_links_and_unsettled_addresses_each_have_their_section() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        resettle(&fixture, |settled| {
            let lead = settled.filed.get_mut(&key(LEAD)).unwrap();
            lead.marks
                .links
                .push(link("today", "https://example.org/gone"));
            lead.dropped.push(Dropped {
                link: link("Outside", "https://elsewhere.example/x"),
                check: Check::OutsideTheSet,
                sentence: "the link on \"Outside\" leads to \"https://elsewhere.example/x\", which is not among the addresses this article may link to".into(),
            });
        });
        let answer = |outcome, detail: &str| crate::opening::Answer {
            outcome,
            detail: detail.into(),
        };
        fixture
            .store
            .replace_json(
                &opening_ref(fixture.edition.date).unwrap(),
                &crate::opening::Opening::Asked {
                    answers: BTreeMap::from([
                        (
                            "https://example.org/gone".to_string(),
                            answer(crate::opening::Outcome::Dead, "404 Not Found"),
                        ),
                        (
                            "https://example.org/slow".to_string(),
                            answer(
                                crate::opening::Outcome::Unsettled,
                                "no answer in ten seconds",
                            ),
                        ),
                        (
                            "https://example.org/lead-story-one".to_string(),
                            answer(crate::opening::Outcome::Open, "200 OK"),
                        ),
                    ]),
                },
            )
            .unwrap();
        let page = report(&fixture, &active);
        assert!(
            section(&page, "The marks dropped").contains(
                "- In “The lead”, “Outside” to https://elsewhere.example/x failed outside-the-set: the link on \"Outside\" leads to \"https://elsewhere.example/x\", which is not among the addresses this article may link to.\n"
            ),
            "{page}"
        );
        let opening = section(&page, "What the opening check found");
        assert!(
            opening.contains("- In “The lead”, “today” to https://example.org/gone\n"),
            "{page}"
        );
        assert!(
            opening.contains("- https://example.org/slow: no answer in ten seconds\n"),
            "{page}"
        );
        assert!(!opening.contains("lead-story-one"), "{page}");

        fixture
            .store
            .replace_json(
                &opening_ref(fixture.edition.date).unwrap(),
                &crate::opening::Opening::NotRun {
                    reason: "its addresses could not be read".into(),
                },
            )
            .unwrap();
        let page = report(&fixture, &active);
        assert!(
            section(&page, "What the opening check found")
                .contains("The opening check did not run, so every link was kept: its addresses could not be read.")
        );
    }

    #[test]
    fn what_was_left_undone_is_named_with_its_reason() {
        let fixture = fixture();
        let mut active = sealed_day(&fixture, &sound_marks());
        resettle(&fixture, |settled| {
            settled.undone = vec![key("2026-11-28-also-today")];
        });
        let reason = "the harness failed twice; no readable filing for 2026-11-28-also-today, which print as sealed";
        let Some(crate::record::Done::CopyDesk { undone, .. }) = active.done.get_mut("copy-desk")
        else {
            panic!("the day records the copy desk's step");
        };
        *undone = Some(reason.into());
        let page = report(&fixture, &active);
        let left = section(&page, "What the copy desk left undone");
        assert!(
            left.contains("- “Also today” has no filing, so it prints as sealed.\n"),
            "{page}"
        );
        assert!(
            left.contains(&format!("The step's account: {reason}.\n")),
            "{page}"
        );
    }

    #[test]
    fn the_same_results_compile_the_same_page() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        let first = report(&fixture, &active);
        let second = report(&fixture, &active);
        assert_eq!(first.as_bytes(), second.as_bytes());
    }

    #[test]
    fn a_report_that_cannot_be_compiled_leaves_a_value_without_one_and_a_sentence() {
        let fixture = fixture();
        let active = sealed_day(&fixture, &sound_marks());
        resettle(&fixture, |settled| {
            settled.note = Some(r(
                "days/2026-11-28/tasks/copy-desk/attempt-1/output/note.md",
            ));
        });
        let printed = printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(printed.report, None);
        assert_eq!(words(&printed, LEAD), ["The lead", "Again"]);
        assert_eq!(printed.unprinted.len(), 1, "{:?}", printed.unprinted);
        assert!(
            printed.unprinted[0].starts_with("the copy desk report cannot be compiled"),
            "{:?}",
            printed.unprinted
        );

        let fixture = super::tests::fixture();
        let active = sealed_day(&fixture, &sound_marks());
        std::fs::remove_file(
            fixture
                .store
                .path(&opening_ref(fixture.edition.date).unwrap()),
        )
        .unwrap();
        let printed = super::printed(&fixture.store, &active, &fixture.edition);
        assert_eq!(printed.report, None);
        assert_eq!(printed.unprinted.len(), 1, "{:?}", printed.unprinted);
        assert!(printed.unprinted[0].starts_with("the copy desk report cannot be compiled"));
    }
}
