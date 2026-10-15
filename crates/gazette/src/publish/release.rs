//! A release: the previous release's pages and figures, the candidate rendered
//! with its date, the home page, `feed.json` and the `release.json` manifest.

use super::candidate::{Candidate, Edition};
use crate::article::Article;
use crate::error::{Error, Result};
use crate::ids::EditionDate;
use crate::json;
use crate::render;
use crate::store::Store;
use maud::{DOCTYPE, html};
use serde::{Deserialize, Serialize};
use serde_json::json;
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

    pub fn sources_page(&self) -> String {
        format!(
            "{}sources/index.html",
            self.manifest.article.trim_end_matches("index.html")
        )
    }

    pub fn source_urls(&self) -> Vec<String> {
        let page = self
            .files
            .get(&self.sources_page())
            .unwrap_or_else(|| &self.files[&self.manifest.article]);
        source_urls(page)
    }
}

pub struct Build<'a> {
    pub store: &'a Store,
    pub candidate: &'a Candidate,
    pub selection_sha256: &'a str,
    pub previous: Option<&'a Release>,
    pub base_url: &'a str,
    pub today: Date,
}

pub fn build(input: &Build) -> Result<Release> {
    let candidate = input.candidate;
    let article = Article::parse(&input.store.read(&candidate.article)?).map_err(Error::new)?;
    let page = render::page_path(&candidate.story);
    let url = format!("{}/stories/{}/", input.base_url, candidate.story);
    let previous_feed = previous_feed(input.previous)?;
    let published = previous_feed
        .stories
        .iter()
        .find(|entry| entry.url == url)
        .map_or_else(|| input.today.to_string(), |entry| entry.published.clone());
    let rendered = render::render(
        input.store,
        &article,
        &candidate.story,
        input.base_url,
        candidate.notice.as_deref(),
        Some(parse_date(&published)?),
    )
    .map_err(Error::new)?;
    let mut files = carried_files(input.previous);
    let replaceable = if candidate.kind == crate::coverage::VersionKind::Correction {
        BTreeSet::from([page.clone(), rendered.sources_page.clone()])
    } else {
        BTreeSet::new()
    };
    merge_rendered(&mut files, rendered.files, &replaceable)?;
    let mut stories: Vec<FeedEntry> = previous_feed
        .stories
        .into_iter()
        .filter(|entry| entry.url != url)
        .collect();
    stories.push(FeedEntry {
        title: article.title,
        standfirst: article.standfirst,
        url,
        published,
        edition: None,
        place: None,
    });
    sort_stories(&mut stories);
    let feed = Feed {
        stories,
        editions: previous_feed.editions,
    };
    files.insert("index.html".into(), home(&feed, &rendered.stylesheet));
    files.insert("feed.json".into(), json::to_bytes(&feed));
    finish(files, page, None, input.selection_sha256, input.previous)
}

pub struct EditionBuild<'a> {
    pub store: &'a Store,
    pub edition: &'a Edition,
    pub selection_sha256: &'a str,
    pub previous: Option<&'a Release>,
    pub base_url: &'a str,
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
    let mut rendered = render::edition::render_edition(
        input.store,
        edition,
        &articles,
        &corrected,
        input.base_url,
        &earlier_editions,
    )
    .map_err(Error::new)?;
    let mut replaceable = BTreeSet::new();
    for correction in &edition.corrections {
        let url = story_url(input.base_url, &correction.story);
        let previous = feed.stories.iter().find(|entry| entry.url == url);
        let published =
            previous.map_or_else(|| edition.date.to_string(), |entry| entry.published.clone());
        let article = &corrected[&correction.notice_id];
        let story = render::render(
            input.store,
            article,
            &correction.story,
            input.base_url,
            Some(&correction.notice),
            Some(parse_date(&published)?),
        )
        .map_err(Error::new)?;
        replaceable.insert(story.page);
        replaceable.insert(story.sources_page);
        rendered.files.extend(story.files);
        let entry = FeedEntry {
            title: article.title.clone(),
            standfirst: article.standfirst.clone(),
            url,
            published,
            edition: previous.and_then(|entry| entry.edition.clone()),
            place: previous.and_then(|entry| entry.place.clone()),
        };
        update_story(&mut feed, entry);
    }
    for (placed, place) in std::iter::once((&edition.lead, "lead"))
        .chain(edition.talker.iter().map(|p| (p, "talker")))
        .chain(edition.stories.iter().map(|p| (p, "story")))
    {
        let article = &articles[&placed.slug];
        update_story(
            &mut feed,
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
    let mut files = carried_files(input.previous);
    files.remove("editions/index.html");
    merge_rendered(&mut files, rendered.files, &replaceable)?;
    files.insert("feed.json".into(), json::to_bytes(&feed));
    finish(
        files,
        render::page_path(&edition.lead.story),
        Some(date),
        input.selection_sha256,
        input.previous,
    )
}

fn story_url(base_url: &str, story: &crate::ids::StoryId) -> String {
    format!("{base_url}/stories/{story}/")
}

fn update_story(feed: &mut Feed, entry: FeedEntry) {
    feed.stories.retain(|known| known.url != entry.url);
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

fn carried_files(previous: Option<&Release>) -> BTreeMap<String, Vec<u8>> {
    previous
        .map(|previous| {
            previous
                .files
                .iter()
                .filter(|(path, _)| {
                    !matches!(path.as_str(), "index.html" | "feed.json" | "release.json")
                })
                .map(|(path, bytes)| (path.clone(), bytes.clone()))
                .collect()
        })
        .unwrap_or_default()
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
        json::sha256_hex(&json::to_bytes(
            &json!({"selection": selection_sha256, "files": hashes})
        ))
    );
    let manifest = Manifest {
        release_id: id.clone(),
        article: page,
        edition,
        files: hashes,
        previous_release: previous.map(|previous| previous.id.clone()),
    };
    files.insert("release.json".into(), json::to_bytes(&manifest));
    Ok(Release {
        id,
        manifest,
        files,
    })
}

pub fn action_id(
    selection_sha256: &str,
    public_base_url: &str,
    ssh_destination: &str,
    predecessor: Option<&str>,
) -> String {
    let value = json!({
        "selection": selection_sha256,
        "target": {"public_base_url": public_base_url, "ssh_destination": ssh_destination},
        "predecessor": predecessor,
    });
    format!("action-{}", json::sha256_hex(&json::to_bytes(&value)))
}

/// The release's files sorted by path, each mode 0644 with zero owner and time.
pub fn archive(release: &Release) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, bytes) in &release.files {
        let mut header = tar::Header::new_gnu();
        header.set_size(u64::try_from(bytes.len()).expect("a file length fits in u64"));
        header.set_mode(0o644);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        header.set_entry_type(tar::EntryType::Regular);
        builder
            .append_data(&mut header, path, bytes.as_slice())
            .expect("an in-memory archive accepts a release path");
    }
    builder.into_inner().expect("an in-memory archive finishes")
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

fn home(feed: &Feed, stylesheet: &str) -> Vec<u8> {
    let page = html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Gazette" }
                link rel="stylesheet" href={ "/" (stylesheet) };
            }
            body {
                main {
                    h1 { "Gazette" }
                    @for story in &feed.stories {
                        article {
                            h2 { a href=(story.url) { (story.title) } }
                            p class="standfirst" { (story.standfirst) }
                            p class="byline" {
                                time datetime=(story.published) {
                                    (parse_date(&story.published).map_or_else(|_| story.published.clone(), render::long_date))
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    let mut bytes = page.into_string().into_bytes();
    bytes.push(b'\n');
    bytes
}
