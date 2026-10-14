//! A release: the previous release's pages and figures, the candidate rendered
//! with its date, the home page, `feed.json` and the `release.json` manifest.

use super::candidate::Candidate;
use crate::article::Article;
use crate::error::{Error, Result};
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
    pub files: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_release: Option<String>,
}

/// The story index each release carries forward. Readers may rely on these
/// fields; later fields are added, never renamed or removed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    pub stories: Vec<FeedEntry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedEntry {
    pub title: String,
    pub standfirst: String,
    pub url: String,
    pub published: String,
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
    let previous_feed: Feed = match input.previous {
        Some(previous) => {
            let bytes = previous
                .files
                .get("feed.json")
                .ok_or_else(|| Error::new("the previous release has no feed.json"))?;
            json::parse(bytes, "the previous feed.json").map_err(Error::new)?
        }
        None => Feed::default(),
    };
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
    let mut files: BTreeMap<String, Vec<u8>> = input
        .previous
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
        .unwrap_or_default();
    for (path, bytes) in rendered.files {
        let may_replace_page = (path == page || path == rendered.sources_page)
            && candidate.kind == crate::coverage::VersionKind::Correction;
        if files.get(&path).is_some_and(|kept| *kept != bytes) && !may_replace_page {
            return Err(Error::new(format!(
                "the new page's {path} would overwrite a different file kept from the previous release"
            )));
        }
        files.insert(path, bytes);
    }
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
    });
    stories.sort_by(|a, b| {
        b.published
            .cmp(&a.published)
            .then_with(|| a.url.cmp(&b.url))
    });
    let feed = Feed { stories };
    files.insert("index.html".into(), home(&feed, &rendered.stylesheet));
    files.insert("feed.json".into(), json::to_bytes(&feed));
    let hashes: BTreeMap<String, String> = files
        .iter()
        .map(|(path, bytes)| (path.clone(), json::sha256_hex(bytes)))
        .collect();
    let id = format!(
        "release-{}",
        json::sha256_hex(&json::to_bytes(
            &json!({"selection": input.selection_sha256, "files": hashes})
        ))
    );
    let manifest = Manifest {
        release_id: id.clone(),
        article: page,
        files: hashes,
        previous_release: input.previous.map(|previous| previous.id.clone()),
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
