//! A release: the previous release's pages and figures, the edition rendered
//! with its date, the front page, `feed.json` and the `release.json` manifest.
//! A memo's release carries the previous release on the current look and
//! adds the memo page and the notebooks the memo touches.

use super::candidate::Edition;
use crate::article::Article;
use crate::error::{Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::json;
use crate::render;
use crate::render::notebook::{self, RecordAt};
use crate::store::Store;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;
use time::macros::format_description;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub release_id: String,
    pub article: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_release: Option<String>,
}

/// The story index each release carries forward. Readers may rely on these
/// fields; later fields are added, never renamed or removed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    pub stories: Vec<FeedEntry>,
    #[serde(default)]
    pub editions: Vec<FeedEdition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedEntry {
    pub title: String,
    pub standfirst: String,
    pub url: String,
    pub published: String,
    #[serde(default)]
    pub edition: Option<String>,
    #[serde(default)]
    pub place: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedEdition {
    pub date: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub id: String,
    pub manifest: Manifest,
    /// Every file, `release.json` included, keyed by path.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Release {
    /// Checks that the files are exactly the manifest's, with its hashes.
    pub fn from_files(files: BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let bytes = files
            .get("release.json")
            .ok_or_else(|| Error::new("the release has no release.json"))?;
        let manifest: Manifest = json::parse(bytes, "release.json").map_err(Error::new)?;
        if !manifest.files.contains_key(&manifest.article) {
            return Err(Error::new(format!(
                "release {} does not list its article {}",
                manifest.release_id, manifest.article
            )));
        }
        let declared: BTreeSet<&str> = manifest
            .files
            .keys()
            .map(String::as_str)
            .chain(["release.json"])
            .collect();
        let present: BTreeSet<&str> = files.keys().map(String::as_str).collect();
        if declared != present {
            return Err(Error::new(format!(
                "release {} holds files its manifest does not list",
                manifest.release_id
            )));
        }
        for (path, digest) in &manifest.files {
            if json::sha256_hex(&files[path]) != *digest {
                return Err(Error::new(format!(
                    "{path} differs from release {}",
                    manifest.release_id
                )));
            }
        }
        Ok(Self {
            id: manifest.release_id.clone(),
            manifest,
            files,
        })
    }

    pub fn manifest_sha256(&self) -> String {
        json::sha256_hex(&self.files["release.json"])
    }

    pub fn page(&self) -> &str {
        &self.manifest.article
    }

    pub fn notebook_page(&self) -> String {
        format!(
            "{}notebook/index.html",
            self.manifest.article.trim_end_matches("index.html")
        )
    }

    pub fn source_urls(&self) -> Vec<String> {
        let page = self
            .files
            .get(&self.notebook_page())
            .unwrap_or_else(|| &self.files[&self.manifest.article]);
        source_urls(page)
    }
}

pub struct EditionBuild<'a> {
    pub store: &'a Store,
    pub edition: &'a Edition,
    pub selection_sha256: &'a str,
    pub previous: Option<&'a Release>,
    pub base_url: &'a str,
    /// The record on `main` at the commit the release publishes.
    pub record: &'a RecordAt<'a>,
}

pub fn build_edition(input: &EditionBuild) -> Result<Release> {
    let edition = input.edition;
    edition.validate()?;
    let mut feed = previous_feed(input.previous)?;
    let earlier_editions: Vec<EditionDate> = feed
        .editions
        .iter()
        .map(|entry| entry.date.parse().map_err(Error::new))
        .collect::<Result<_>>()?;
    let articles = std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(edition.long_view.iter())
        .chain(&edition.stories)
        .chain(&edition.briefs)
        .map(|placed| {
            Ok((
                placed.slug.clone(),
                Article::parse(&input.store.read(&placed.article)?).map_err(Error::new)?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let corrected = edition
        .corrections
        .iter()
        .map(|correction| {
            Ok((
                correction.notice_id.clone(),
                Article::parse(&input.store.read(&correction.article)?).map_err(Error::new)?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let counts = std::iter::once(&edition.lead.story)
        .chain(edition.talker.iter().map(|placed| &placed.story))
        .chain(edition.long_view.iter().map(|placed| &placed.story))
        .chain(edition.stories.iter().map(|placed| &placed.story))
        .chain(edition.briefs.iter().map(|placed| &placed.story))
        .chain(
            edition
                .corrections
                .iter()
                .map(|correction| &correction.story),
        )
        .map(|story| {
            let folder = crate::paper::export::record_folder(input.record.files, story)
                .map(|(folder, _)| Ok(folder))
                .unwrap_or_else(|| crate::paper::export::story_folder(story))?;
            Ok((story.clone(), notebook::counts(input.record.files, &folder)))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut files = carried_files(input.previous);
    // A brief has no story page or feed entry; its dated page carries it.
    let mut corrected_briefs = BTreeMap::new();
    for correction in &edition.corrections {
        let path = story_path(&correction.story);
        if !feed.stories.iter().any(|entry| entry.url.ends_with(&path))
            && let Some(date) = brief_page(&files, &correction.story)?
        {
            corrected_briefs.insert(correction.story.clone(), date);
        }
    }
    let mut rendered = render::edition::render_edition(
        input.store,
        edition,
        &articles,
        &corrected_briefs,
        input.base_url,
        &earlier_editions,
        &counts,
        render::edition::EditionLinks::default(),
    )
    .map_err(Error::new)?;
    let mut replaceable = BTreeSet::new();
    for correction in &edition.corrections {
        let article = &corrected[&correction.notice_id];
        if let Some(date) = corrected_briefs.get(&correction.story) {
            let path = format!("editions/{date}/index.html");
            let page = render::edition::correct_edition_page(
                input.store,
                &files[&path],
                *date,
                edition.date,
                &correction.story,
                article,
                &correction.notice,
                render::Links::default(),
            )
            .map_err(Error::new)?;
            files.insert(path, page);
            rendered
                .files
                .extend(render::resolve_figures(input.store, article).map_err(Error::new)?);
            continue;
        }
        let url = story_url(input.base_url, &correction.story);
        let path = story_path(&correction.story);
        let previous = feed.stories.iter().find(|entry| entry.url.ends_with(&path));
        let published =
            previous.map_or_else(|| edition.date.to_string(), |entry| entry.published.clone());
        if let Some(date) = previous.and_then(|entry| entry.edition.as_deref()) {
            let path = format!("editions/{date}/index.html");
            let page = files.get(&path).ok_or_else(|| {
                Error::new(format!(
                    "the edition page on {date} for {} is missing",
                    correction.story
                ))
            })?;
            let page = render::edition::correct_edition_page(
                input.store,
                page,
                date.parse().map_err(Error::new)?,
                edition.date,
                &correction.story,
                article,
                &correction.notice,
                render::Links::default(),
            )
            .map_err(Error::new)?;
            files.insert(path, page);
        }
        let story = render::render(
            input.store,
            article,
            &correction.story,
            input.base_url,
            Some(render::Notice {
                text: &correction.notice,
                corrected: Some(edition.date.date()),
            }),
            Some(parse_date(&published)?),
            render::Footer::Counts(counts[&correction.story]),
            render::Links::default(),
        )
        .map_err(Error::new)?;
        replaceable.insert(story.page);
        rendered.files.extend(story.files);
        let entry = FeedEntry {
            title: article.title.clone(),
            standfirst: article.standfirst.clone(),
            url,
            published,
            edition: previous.and_then(|entry| entry.edition.clone()),
            place: previous.and_then(|entry| entry.place.clone()),
        };
        update_story(&mut feed, &correction.story, entry);
    }
    for (placed, place) in std::iter::once((&edition.lead, "lead"))
        .chain(edition.talker.iter().map(|p| (p, "talker")))
        .chain(edition.long_view.iter().map(|p| (p, "long-view")))
        .chain(edition.stories.iter().map(|p| (p, "story")))
    {
        let article = &articles[&placed.slug];
        update_story(
            &mut feed,
            &placed.story,
            FeedEntry {
                title: article.title.clone(),
                standfirst: article.standfirst.clone(),
                url: story_url(input.base_url, &placed.story),
                published: edition.date.to_string(),
                edition: Some(edition.date.to_string()),
                place: Some(place.into()),
            },
        );
    }
    sort_stories(&mut feed.stories);
    let date = edition.date.to_string();
    feed.editions.retain(|entry| entry.date != date);
    feed.editions.push(FeedEdition {
        date: date.clone(),
        url: format!("{}/editions/{date}/", input.base_url),
    });
    feed.editions.sort_by(|a, b| b.date.cmp(&a.date));
    files.remove("editions/index.html");
    let notebooks = notebook_files(input.record, input.previous)?;
    replaceable.extend(notebooks.keys().cloned());
    rendered.files.extend(notebooks);
    merge_rendered(&mut files, rendered.files, &replaceable)?;
    files.insert("feed.json".into(), json::to_bytes(&feed));
    files.insert("404.html".into(), render::not_found());
    files.insert(
        "_headers".into(),
        b"/feed.json\n  Access-Control-Allow-Origin: *\n".to_vec(),
    );
    files.insert(
        "_redirects".into(),
        b"# Every address Gazette has published still serves.\n".to_vec(),
    );
    finish(
        files,
        render::page_path(&edition.lead.story),
        Some(date),
        input.selection_sha256,
        input.previous,
    )
}

pub struct MemoBuild<'a> {
    /// The release on `pages` the memo's release follows.
    pub previous: &'a Release,
    /// The record on `main` at the memo commit.
    pub record: &'a RecordAt<'a>,
    /// The edition the memo reads.
    pub date: EditionDate,
    /// Each story and brief the memo singles out.
    pub singled_out: &'a [StoryId],
    pub selection_sha256: &'a str,
}

/// The memo's release: every file of the previous release carried on the
/// current look, that look's files, the notebooks every release builds
/// (those whose folders the memo commit touched and those the previous
/// release lacks), the memo page, and the notebook of each story the memo
/// singles out (the edition notebook for a brief) and of every story and
/// brief in the memo's own edition. The manifest names the previous
/// release's article and edition.
pub fn build_memo(input: &MemoBuild) -> Result<Release> {
    let record = input.record;
    let mut files = carried(input.previous, &[]);
    files.extend(crate::look::look().files.clone());
    files.extend(notebook_files(record, Some(input.previous))?);
    files.insert(
        notebook::memo_path(input.date),
        notebook::memo_page(record, input.date).map_err(Error::new)?,
    );
    let mut stories: BTreeSet<StoryId> = input.singled_out.iter().cloned().collect();
    let mut editions = BTreeSet::new();
    for folder in notebook::folders(record.files) {
        match folder {
            notebook::Folder::Story(story) if story.date() == Some(input.date) => {
                stories.insert(story);
            }
            notebook::Folder::Brief(date, _) if date == input.date => {
                editions.insert(date);
            }
            _ => {}
        }
    }
    if record
        .files
        .contains_key(&format!("editions/{}/findings.md", input.date))
    {
        editions.insert(input.date);
    }
    for story in &stories {
        match crate::paper::export::record_folder(record.files, story) {
            Some((_, "brief.json")) => {
                editions.insert(story.date().expect("a brief's folder is dated"));
            }
            Some(_) => {
                files.insert(
                    notebook::notebook_path(story),
                    notebook::story_notebook(record, story).map_err(Error::new)?,
                );
            }
            None => {
                return Err(Error::new(format!(
                    "the record holds no folder for {story}, which the memo singles out"
                )));
            }
        }
    }
    for date in editions {
        files.insert(
            notebook::edition_notebook_path(date),
            notebook::edition_notebook(record, date).map_err(Error::new)?,
        );
    }
    finish(
        files,
        input.previous.manifest.article.clone(),
        input.previous.manifest.edition.clone(),
        input.selection_sha256,
        Some(input.previous),
    )
}

/// Builds touched notebooks and the notebook and memo pages a release lacks.
pub(super) fn notebook_files(
    record: &RecordAt,
    previous: Option<&Release>,
) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let missing = |path: &str| previous.is_none_or(|release| !release.files.contains_key(path));
    let changed = |folder: &str| {
        let prefix = format!("{folder}/");
        record
            .before
            .iter()
            .filter(|(path, _)| path.starts_with(&prefix))
            .ne(record
                .files
                .iter()
                .filter(|(path, _)| path.starts_with(&prefix)))
    };
    for folder in notebook::folders(record.files) {
        if let notebook::Folder::Story(story) = folder {
            let path = notebook::notebook_path(&story);
            let folder = crate::paper::export::story_folder(&story)?;
            if missing(&path) || changed(&folder) {
                files.insert(
                    path,
                    notebook::story_notebook(record, &story).map_err(Error::new)?,
                );
            }
        }
    }
    for (path, bytes) in record.files {
        let parts: Vec<_> = path.split('/').collect();
        let ["editions", date, "edition.json"] = parts.as_slice() else {
            continue;
        };
        let date: EditionDate = date.parse().map_err(Error::new)?;
        let edition: crate::paper::export::PublicEdition =
            json::parse(bytes, path).map_err(Error::new)?;
        let folder = format!("editions/{date}");
        let path = notebook::edition_notebook_path(date);
        if (!edition.briefs.is_empty()
            || record.files.contains_key(&format!("{folder}/findings.md")))
            && (missing(&path) || changed(&folder))
        {
            files.insert(
                path,
                notebook::edition_notebook(record, date).map_err(Error::new)?,
            );
        }
        let path = notebook::memo_path(date);
        if record.files.contains_key(&format!("{folder}/memo.md")) && missing(&path) {
            files.insert(path, notebook::memo_page(record, date).map_err(Error::new)?);
        }
    }
    Ok(files)
}

/// The date of the carried edition page that prints `story` as a brief.
fn brief_page(files: &BTreeMap<String, Vec<u8>>, story: &StoryId) -> Result<Option<EditionDate>> {
    let marker = format!(r#"<article class="brief" id="{story}">"#);
    for (path, bytes) in files {
        let Some(date) = path
            .strip_prefix("editions/")
            .and_then(|rest| rest.strip_suffix("/index.html"))
        else {
            continue;
        };
        if String::from_utf8_lossy(bytes).contains(&marker) {
            return date.parse().map(Some).map_err(Error::new);
        }
    }
    Ok(None)
}

fn story_path(story: &StoryId) -> String {
    format!("/stories/{story}/")
}

fn story_url(base_url: &str, story: &StoryId) -> String {
    format!("{base_url}{}", story_path(story))
}

fn update_story(feed: &mut Feed, story: &StoryId, entry: FeedEntry) {
    let path = story_path(story);
    feed.stories.retain(|known| !known.url.ends_with(&path));
    feed.stories.push(entry);
}

fn sort_stories(stories: &mut [FeedEntry]) {
    stories.sort_by(|a, b| {
        b.published
            .cmp(&a.published)
            .then_with(|| a.url.cmp(&b.url))
    });
}

fn previous_feed(previous: Option<&Release>) -> Result<Feed> {
    match previous {
        Some(previous) => {
            let bytes = previous
                .files
                .get("feed.json")
                .ok_or_else(|| Error::new("the previous release has no feed.json"))?;
            json::parse(bytes, "the previous feed.json").map_err(Error::new)
        }
        None => Ok(Feed::default()),
    }
}

/// What an edition release carries from the previous one: every file but
/// the front page and the conventions the edition writes afresh.
fn carried_files(previous: Option<&Release>) -> BTreeMap<String, Vec<u8>> {
    previous
        .map(|previous| {
            carried(
                previous,
                &[
                    "index.html",
                    "feed.json",
                    "404.html",
                    "_headers",
                    "_redirects",
                ],
            )
        })
        .unwrap_or_default()
}

/// Every file of `previous` but its manifest, its look and the paths in
/// `rebuilt`, each page linked to the current look with its navigation to
/// the notebooks.
fn carried(previous: &Release, rebuilt: &[&str]) -> BTreeMap<String, Vec<u8>> {
    previous
        .files
        .iter()
        .filter(|(path, _)| {
            path.as_str() != "release.json"
                && !rebuilt.contains(&path.as_str())
                && !crate::look::is_look_file(path)
        })
        .map(|(path, bytes)| {
            let bytes = if path.ends_with(".html") {
                let page = crate::look::carry_page(bytes);
                let page = carry_story_footer(path, &page);
                carry_briefs_line(path, &page)
            } else {
                bytes.clone()
            };
            (path.clone(), bytes)
        })
        .collect()
}

/// Repoints a story’s Sources anchor, preserving every surrounding byte.
pub(crate) fn carry_story_footer(path: &str, page: &[u8]) -> Vec<u8> {
    let Some(story) = path
        .strip_prefix("stories/")
        .and_then(|rest| rest.strip_suffix("/index.html"))
        .filter(|story| !story.contains('/'))
    else {
        return page.to_vec();
    };
    let Ok(text) = std::str::from_utf8(page) else {
        return page.to_vec();
    };
    text.replace(
        &format!(r#"<a href="/stories/{story}/sources/">Sources</a>"#),
        &format!(r#"<a href="/stories/{story}/notebook/">How this story was reported</a>"#),
    )
    .into_bytes()
}

/// Adds the notebook navigation to a dated page that prints briefs.
pub(crate) fn carry_briefs_line(path: &str, page: &[u8]) -> Vec<u8> {
    let Some(date) = path
        .strip_prefix("editions/")
        .and_then(|rest| rest.strip_suffix("/index.html"))
        .and_then(|date| date.parse::<EditionDate>().ok())
    else {
        return page.to_vec();
    };
    let Ok(text) = std::str::from_utf8(page) else {
        return page.to_vec();
    };
    let line = format!(
        r#"<p class="notebook"><a href="/editions/{date}/notebook/">How the briefs were reported</a></p>"#
    );
    if !text.contains(r#"<section class="briefs">"#) || text.contains(&line) {
        return page.to_vec();
    }
    let Some(footer) = text.rfind("<footer>") else {
        return page.to_vec();
    };
    let Some(published) = text[footer..].find("<p>Published by Gazette.</p>") else {
        return page.to_vec();
    };
    let mut carried = text.to_string();
    carried.insert_str(footer + published, &line);
    carried.into_bytes()
}

fn merge_rendered(
    files: &mut BTreeMap<String, Vec<u8>>,
    rendered: BTreeMap<String, Vec<u8>>,
    replaceable: &BTreeSet<String>,
) -> Result<()> {
    for (path, bytes) in rendered {
        if files.get(&path).is_some_and(|kept| *kept != bytes) && !replaceable.contains(&path) {
            return Err(Error::new(format!(
                "the new page's {path} would overwrite a different file kept from the previous release"
            )));
        }
        files.insert(path, bytes);
    }
    Ok(())
}

#[derive(Serialize)]
struct ReleaseIdentity<'a> {
    files: &'a BTreeMap<String, String>,
    selection: &'a str,
}

fn finish(
    mut files: BTreeMap<String, Vec<u8>>,
    page: String,
    edition: Option<String>,
    selection_sha256: &str,
    previous: Option<&Release>,
) -> Result<Release> {
    let hashes: BTreeMap<String, String> = files
        .iter()
        .map(|(path, bytes)| (path.clone(), json::sha256_hex(bytes)))
        .collect();
    let id = format!(
        "release-{}",
        json::sha256_hex(&json::to_bytes(&ReleaseIdentity {
            files: &hashes,
            selection: selection_sha256,
        }))
    );
    let manifest = Manifest {
        release_id: id.clone(),
        article: page,
        edition,
        files: hashes,
        size_bytes: files.values().map(|bytes| bytes.len() as u64).sum(),
        previous_release: previous.map(|previous| previous.id.clone()),
    };
    files.insert("release.json".into(), json::to_bytes(&manifest));
    Ok(Release {
        id,
        manifest,
        files,
    })
}

#[derive(Serialize)]
struct ActionIdentity<'a> {
    parent: Option<&'a str>,
    selection: &'a str,
    target: TargetIdentity<'a>,
}

#[derive(Serialize)]
struct TargetIdentity<'a> {
    public_base_url: &'a str,
    remote: &'a str,
}

/// Names one delivery: the sealed selection, where it is published and the
/// tip of `main` it builds on.
pub fn action_id(
    selection_sha256: &str,
    public_base_url: &str,
    remote: &str,
    parent: Option<&str>,
) -> String {
    let value = ActionIdentity {
        parent,
        selection: selection_sha256,
        target: TargetIdentity {
            public_base_url,
            remote,
        },
    };
    format!("action-{}", json::sha256_hex(&json::to_bytes(&value)))
}

/// The `href` of each `<a class="source">` in a rendered page, in order.
pub fn source_urls(page: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(page);
    let marker = r#"<a class="source" href=""#;
    text.match_indices(marker)
        .filter_map(|(start, _)| {
            let rest = &text[start + marker.len()..];
            rest.find('"').map(|end| unescape(&rest[..end]))
        })
        .collect()
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn parse_date(value: &str) -> Result<Date> {
    Date::parse(value, format_description!("[year]-[month]-[day]"))
        .map_err(|_| Error::new(format!("{value:?} is not a publication date")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_urls_read_the_notebook_before_other_pages() {
        let release = finish(BTreeMap::from([
            ("stories/2026-10-22-x/index.html".into(), br#"<a class="source" href="https://example.org/story">Story</a>"#.to_vec()),
            ("stories/2026-10-22-x/sources/index.html".into(), br#"<a class="source" href="https://example.org/sources">Sources</a>"#.to_vec()),
            ("stories/2026-10-22-x/notebook/index.html".into(), br#"<a class="source" href="https://example.org/notebook?a=1&amp;b=2">Notebook</a>"#.to_vec()),
        ]), "stories/2026-10-22-x/index.html".into(), None, "selection", None).unwrap();
        assert_eq!(
            release.source_urls(),
            ["https://example.org/notebook?a=1&b=2"]
        );
    }

    #[test]
    fn a_carried_story_page_leads_to_its_notebook_and_nothing_else_changes() {
        let page = br#"<footer><p class="disclosure">D</p><p><a href="/stories/2026-10-22-x/sources/">Sources</a></p><p>Published by Gazette.</p></footer>"#;
        assert_eq!(carry_story_footer("stories/2026-10-22-x/index.html", page),
            br#"<footer><p class="disclosure">D</p><p><a href="/stories/2026-10-22-x/notebook/">How this story was reported</a></p><p>Published by Gazette.</p></footer>"#);
        let inline = br#"<p>Read the <a href="/stories/2026-10-22-x/sources/">Sources</a>.</p>"#;
        assert!(
            String::from_utf8(carry_story_footer(
                "stories/2026-10-22-x/index.html",
                inline
            ))
            .unwrap()
            .contains("/notebook/\">How this story was reported</a>")
        );
        let bare = b"<footer><p>Published by Gazette.</p></footer>";
        assert_eq!(
            carry_story_footer("stories/2026-10-22-x/index.html", bare),
            bare
        );
        assert_eq!(
            carry_story_footer("stories/2026-10-22-x/sources/index.html", page),
            page
        );
        let carried = carry_story_footer("stories/2026-10-22-x/index.html", page);
        assert_eq!(
            carry_story_footer("stories/2026-10-22-x/index.html", &carried),
            carried
        );
        assert_eq!(carry_story_footer("index.html", page), page);
        assert_eq!(
            carry_story_footer("stories/2026-10-22-x/notebook/index.html", page),
            page
        );
        let other = br#"<a href="/stories/2026-10-21-y/sources/">Sources</a>"#;
        assert_eq!(
            carry_story_footer("stories/2026-10-22-x/index.html", other),
            other
        );
    }

    #[test]
    fn a_carried_dated_page_with_briefs_gains_the_briefs_line_once() {
        let page = br#"<main><section class="briefs"><h2>In brief</h2></section></main><footer><p class="disclosure">D</p><p><a href="/editions/">All editions</a></p><p>Published by Gazette.</p></footer>"#;
        let carried = carry_briefs_line("editions/2026-10-22/index.html", page);
        assert_eq!(
            String::from_utf8(carried.clone()).unwrap(),
            concat!(
                r#"<main><section class="briefs"><h2>In brief</h2></section></main><footer><p class="disclosure">D</p><p><a href="/editions/">All editions</a></p>"#,
                r#"<p class="notebook"><a href="/editions/2026-10-22/notebook/">How the briefs were reported</a></p><p>Published by Gazette.</p></footer>"#
            )
        );
        assert_eq!(
            carry_briefs_line("editions/2026-10-22/index.html", &carried),
            carried
        );
        let without = b"<main></main><footer><p>Published by Gazette.</p></footer>";
        assert_eq!(
            carry_briefs_line("editions/2026-10-22/index.html", without),
            without
        );
        assert_eq!(carry_briefs_line("index.html", page), page);
        assert_eq!(
            carry_briefs_line("editions/2026-10-22/notebook/index.html", page),
            page
        );
        assert_eq!(
            carry_briefs_line("editions/not-a-date/index.html", page),
            page
        );
    }

    #[test]
    fn carried_files_update_navigation_and_relink_the_sources_pages_look() {
        let story = br#"<head><link rel="stylesheet" href="/old.css"></head><footer><p><a href="/stories/2026-10-22-x/sources/">Sources</a></p></footer>"#.to_vec();
        let sources = br#"<head><link rel="stylesheet" href="/old.css"></head><main>Sources as published</main>"#.to_vec();
        let dated =
            br#"<section class="briefs"></section><footer><p>Published by Gazette.</p></footer>"#
                .to_vec();
        let previous = finish(
            BTreeMap::from([
                ("stories/2026-10-22-x/index.html".into(), story.clone()),
                (
                    "stories/2026-10-22-x/sources/index.html".into(),
                    sources.clone(),
                ),
                ("editions/2026-10-22/index.html".into(), dated.clone()),
            ]),
            "stories/2026-10-22-x/index.html".into(),
            None,
            "selection",
            None,
        )
        .unwrap();
        let carried = carried_files(Some(&previous));
        assert_eq!(
            carried["stories/2026-10-22-x/index.html"],
            carry_story_footer(
                "stories/2026-10-22-x/index.html",
                &crate::look::carry_page(&story)
            )
        );
        assert_eq!(
            carried["stories/2026-10-22-x/sources/index.html"],
            crate::look::carry_page(&sources)
        );
        assert_eq!(
            carried["editions/2026-10-22/index.html"],
            carry_briefs_line(
                "editions/2026-10-22/index.html",
                &crate::look::carry_page(&dated)
            )
        );
    }

    #[test]
    fn the_action_id_keeps_its_bytes() {
        assert_eq!(
            action_id(
                "abc",
                "https://gazette.example",
                "/srv/gazette/record.git",
                Some("0123456789abcdef0123456789abcdef01234567")
            ),
            "action-528ea4301ecefbab50cc2e5f50a424a7c7fb763426f6fe0bbb0db68dbdf21eb7"
        );
    }

    #[test]
    fn the_release_id_keeps_its_bytes() {
        let release = finish(
            BTreeMap::from([("a".into(), b"a".to_vec())]),
            "p".into(),
            None,
            "abc",
            None,
        )
        .unwrap();
        assert_eq!(
            release.id,
            "release-bbac5d2645fa5949847da6f6780d39c0a81acc4091ce36a482245fb297de5a48"
        );
    }
}
