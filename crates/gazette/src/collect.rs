//! The day's statistics, public pages, commit changes and portable captures.

use crate::error::{Context, Error, Result};
use crate::git::git;
use crate::http;
use crate::ids::EditionDate;
use crate::observe::{self, Baseline};
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use time::OffsetDateTime;

pub const SERIES: &str = "statistics.jsonl";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statistics {
    pub generated_at: String,
    pub identities: u64,
    pub repositories: u64,
    pub issues: u64,
    pub commits: u64,
    pub patches: u64,
    pub releases: u64,
}

impl Statistics {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Published {
            version: u64,
            #[serde(rename = "generatedAt")]
            generated_at: String,
            stats: Counts,
        }
        #[derive(Deserialize)]
        struct Counts {
            identities: u64,
            repositories: u64,
            issues: u64,
            commits: u64,
            patches: u64,
            releases: u64,
        }
        let value: Published = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        if value.version != 1 {
            return Err(format!(
                "statistics version {} is unsupported",
                value.version
            ));
        }
        Ok(Self {
            generated_at: value.generated_at,
            identities: value.stats.identities,
            repositories: value.stats.repositories,
            issues: value.stats.issues,
            commits: value.stats.commits,
            patches: value.stats.patches,
            releases: value.stats.releases,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct StatisticsLine {
    date: EditionDate,
    #[serde(flatten)]
    statistics: Statistics,
}

fn statistics_lines(store: &Store) -> Result<Vec<StatisticsLine>> {
    let bytes = store
        .read_if_present(&Ref::new(SERIES)?)?
        .unwrap_or_default();
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).context(|| format!("cannot read {SERIES}")))
        .collect()
}

pub fn append_statistics(store: &Store, date: &EditionDate, statistics: &Statistics) -> Result<()> {
    if statistics_lines(store)?
        .iter()
        .any(|line| line.date == *date)
    {
        return Ok(());
    }
    let reference = Ref::new(SERIES)?;
    let mut bytes = store.read_if_present(&reference)?.unwrap_or_default();
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend(
        serde_json::to_vec(&StatisticsLine {
            date: *date,
            statistics: statistics.clone(),
        })
        .context(|| format!("cannot serialize {SERIES}"))?,
    );
    bytes.push(b'\n');
    store.replace(&reference, &bytes)
}

pub fn previous_statistics(
    store: &Store,
    date: &EditionDate,
) -> Result<Option<(EditionDate, Statistics)>> {
    Ok(statistics_lines(store)?
        .into_iter()
        .filter(|line| line.date < *date)
        .max_by_key(|line| line.date)
        .map(|line| (line.date, line.statistics)))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteCapture {
    pub base_url: String,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    pub statistics: Option<Statistics>,
    pub pages: Vec<SitePage>,
    pub problems: Vec<String>,
    /// A plain statement about what the pages hold, when a reader of the
    /// capture would otherwise mistake it: a site whose pages carry no
    /// readable text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SitePage {
    pub url: String,
    pub status: u16,
    pub file: Ref,
}

/// At most this many pages are fetched beyond the root.
const LINKED_PAGES: usize = 50;

/// Links with these endings name files a reader downloads or a page loads,
/// not pages, and are not fetched.
const NOT_PAGES: &[&str] = &[
    ".css",
    ".js",
    ".mjs",
    ".map",
    ".wasm",
    ".png",
    ".jpg",
    ".jpeg",
    ".gif",
    ".svg",
    ".ico",
    ".webp",
    ".avif",
    ".woff",
    ".woff2",
    ".ttf",
    ".otf",
    ".pdf",
    ".zip",
    ".gz",
    ".tgz",
    ".tar",
    ".xz",
    ".bz2",
    ".zst",
    ".mp3",
    ".mp4",
    ".webm",
    ".xml",
    ".webmanifest",
];

/// Captures the site's statistics, its root page, the pages the root links
/// with `<a href>` and the pages an XML sitemap lists. It keeps what a reader
/// reads there: pages served as HTML and data served as JSON.
pub fn capture_site(
    client: &reqwest::blocking::Client,
    site_url: &str,
    store: &Store,
    day_dir: &Ref,
) -> Result<Ref> {
    let site_dir = day_dir.join("site")?;
    let mut site = SiteCapture {
        base_url: site_url.trim_end_matches('/').into(),
        captured_at: OffsetDateTime::now_utc(),
        statistics: None,
        pages: Vec::new(),
        problems: Vec::new(),
        note: None,
    };
    let stats_url = format!("{}/stats.json", site.base_url);
    match http::get(client, &stats_url) {
        Ok(fetched) => {
            store.write_once(&site_dir.join("stats.json")?, &fetched.body)?;
            if fetched.status == 200 {
                match Statistics::parse(&fetched.body) {
                    Ok(statistics) => site.statistics = Some(statistics),
                    Err(error) => site.problems.push(format!("{stats_url}: {error}")),
                }
            } else {
                site.problems
                    .push(format!("{stats_url} returned HTTP {}", fetched.status));
            }
        }
        Err(error) => site.problems.push(format!("{stats_url}: {error}")),
    }
    let root_url = format!("{}/", site.base_url);
    let mut readable = Readable::default();
    let known = site.problems.len();
    let root = capture_page(
        client,
        store,
        &site_dir,
        &root_url,
        &mut site,
        &mut readable,
    );
    // A root that was not kept and named no problem of its own was served as
    // something other than a page.
    if !site.pages.iter().any(|page| page.url == root_url) && site.problems.len() == known {
        site.problems
            .push(format!("{root_url} is not served as an HTML page"));
    }
    if let Ok(base) = reqwest::Url::parse(&root_url) {
        let mut candidates: Vec<String> = Vec::new();
        if let Some(html) = &root {
            candidates.extend(anchor_links(html).into_iter().map(String::from));
        }
        let sitemap_url = format!("{}/sitemap.xml", site.base_url);
        if let Ok(fetched) = http::get(client, &sitemap_url)
            && fetched.status == 200
            && fetched.content_type.as_deref().is_some_and(is_xml)
        {
            candidates.extend(sitemap_locations(&String::from_utf8_lossy(&fetched.body)));
        }
        let mut seen: BTreeSet<_> = site.pages.iter().map(|page| page.file.clone()).collect();
        let mut urls = Vec::new();
        for href in candidates {
            let Ok(mut url) = base.join(&href) else {
                continue;
            };
            if url.origin() != base.origin() || !matches!(url.scheme(), "http" | "https") {
                continue;
            }
            url.set_query(None);
            url.set_fragment(None);
            let path = url.path().to_ascii_lowercase();
            if NOT_PAGES.iter().any(|ending| path.ends_with(ending)) {
                continue;
            }
            let file = match page_file(&site_dir, url.as_str()) {
                Ok(file) => file,
                Err(error) => {
                    site.problems.push(format!("{url}: {error}"));
                    continue;
                }
            };
            if seen.insert(file) {
                urls.push(url.to_string());
                if urls.len() == LINKED_PAGES {
                    break;
                }
            }
        }
        for url in urls {
            capture_page(client, store, &site_dir, &url, &mut site, &mut readable);
        }
    }
    if readable.pages > 0 && !readable.text {
        site.note = Some(if readable.scripts {
            "The site's pages carry no readable text. Each is a shell that scripts fill in \
             the reader's browser, so what a visitor reads there is fetched when the page \
             opens and is not in this capture."
                .into()
        } else {
            "The site's pages carry no readable text.".into()
        });
    }
    let reference = site_dir.join("site.json")?;
    store.write_json_once(&reference, &site)?;
    Ok(reference)
}

/// What the captured HTML pages hold for a reader.
#[derive(Default)]
struct Readable {
    pages: usize,
    text: bool,
    scripts: bool,
}

fn is_html(content_type: &str) -> bool {
    matches!(content_type, "text/html" | "application/xhtml+xml")
}

fn is_json(content_type: &str) -> bool {
    content_type == "application/json" || content_type.ends_with("+json")
}

fn is_xml(content_type: &str) -> bool {
    matches!(content_type, "application/xml" | "text/xml")
}

/// Fetches `url` and keeps it when it is served as HTML or JSON, returning
/// an HTML page's text.
fn capture_page(
    client: &reqwest::blocking::Client,
    store: &Store,
    site_dir: &Ref,
    url: &str,
    site: &mut SiteCapture,
    readable: &mut Readable,
) -> Option<String> {
    let fetched = match http::get(client, url) {
        Ok(fetched) => fetched,
        Err(error) => {
            site.problems.push(format!("{url}: {error}"));
            return None;
        }
    };
    let content_type = fetched.content_type.as_deref().unwrap_or_default();
    let html = is_html(content_type);
    if !html && !is_json(content_type) {
        if fetched.status != 200 {
            site.problems
                .push(format!("{url} returned HTTP {}", fetched.status));
        }
        return None;
    }
    let retain = || -> Result<Ref> {
        let file = page_file(site_dir, url)?;
        store.write_once(&file, &fetched.body)?;
        Ok(file)
    };
    let file = match retain() {
        Ok(file) => file,
        Err(error) => {
            site.problems.push(format!("{url}: {error}"));
            return None;
        }
    };
    site.pages.push(SitePage {
        url: url.into(),
        status: fetched.status,
        file,
    });
    if fetched.status != 200 {
        site.problems
            .push(format!("{url} returned HTTP {}", fetched.status));
        return None;
    }
    if !html {
        return None;
    }
    let page = String::from_utf8_lossy(&fetched.body).into_owned();
    readable.pages += 1;
    readable.scripts |= !elements(&page, "script").is_empty();
    readable.text |= !visible_text(&page).is_empty();
    Some(page)
}

/// The `href` of every `<a>` element, in page order.
fn anchor_links(html: &str) -> Vec<&str> {
    elements(html, "a")
        .into_iter()
        .filter_map(|tag| attribute(tag, "href"))
        .collect()
}

/// The opening tags of the elements named `name`, without their `<` and `>`.
fn elements<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    html.split('<')
        .skip(1)
        .filter_map(|part| {
            let tag = part.split('>').next().unwrap_or(part);
            let rest = tag.get(..name.len())?;
            let after = tag[name.len()..].chars().next();
            (rest.eq_ignore_ascii_case(name)
                && after.is_none_or(|c| c.is_ascii_whitespace() || c == '/'))
            .then_some(tag)
        })
        .collect()
}

/// The quoted or bare value of attribute `name` in an opening tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(offset) = lower[from..].find(name) {
        let at = from + offset;
        from = at + name.len();
        if !lower[..at].ends_with(|c: char| c.is_ascii_whitespace()) {
            continue;
        }
        let rest = tag[from..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        return Some(match value.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let value = &value[1..];
                value.split(quote).next().unwrap_or(value)
            }
            _ => value.split(|c: char| c.is_ascii_whitespace()).next()?,
        });
    }
    None
}

/// The text a reader sees in a page's body: everything outside tags, with
/// scripts, styles, templates and `noscript` fallbacks removed.
fn visible_text(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<body").unwrap_or(0);
    let mut text = String::new();
    let mut cursor = start;
    while cursor < html.len() {
        let Some(offset) = lower[cursor..].find('<') else {
            text.push_str(&html[cursor..]);
            break;
        };
        text.push_str(&html[cursor..cursor + offset]);
        let open = cursor + offset;
        let close = lower[open..]
            .find('>')
            .map_or(html.len(), |end| open + end + 1);
        cursor = close;
        for hidden in ["script", "style", "template", "noscript"] {
            let tag = &lower[open + 1..close.min(lower.len())];
            if tag.starts_with(hidden)
                && tag[hidden.len()..].starts_with(|c: char| c.is_ascii_whitespace() || c == '>')
            {
                let end = format!("</{hidden}");
                cursor = lower[close..]
                    .find(&end)
                    .map_or(html.len(), |found| close + found);
            }
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `<loc>` entries of an XML sitemap.
fn sitemap_locations(xml: &str) -> Vec<String> {
    xml.split("<loc>")
        .skip(1)
        .filter_map(|part| part.split_once("</loc>"))
        .map(|(location, _)| location.trim().replace("&amp;", "&"))
        .collect()
}

fn page_file(site_dir: &Ref, url: &str) -> Result<Ref> {
    let parsed = reqwest::Url::parse(url).map_err(|error| Error::new(error.to_string()))?;
    let path = parsed.path().trim_start_matches('/');
    let path = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.into()
    };
    site_dir.join(&format!("pages/{path}"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    pub authored_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatisticsChange {
    pub previous: Option<(EditionDate, Statistics)>,
    pub current: Statistics,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    pub comparison: observe::compare::Comparison,
    pub commits: BTreeMap<String, BTreeMap<String, Vec<Commit>>>,
    pub statistics: Option<StatisticsChange>,
    /// Plain statements about what `commits` leaves out, such as a branch
    /// that lists only its latest commits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

pub fn changes(
    store: &Store,
    baseline: &Ref,
    statistics: Option<&Statistics>,
    date: &EditionDate,
) -> Result<Changes> {
    let comparison = observe::compare(store, baseline)?;
    let current = observe::read_baseline(store, baseline)?;
    let previous = comparison
        .previous
        .as_ref()
        .map(|reference| observe::read_baseline(store, reference))
        .transpose()?;
    let mut commits = BTreeMap::new();
    let mut notes = Vec::new();
    for (rid, repo) in &current.manifest.repositories {
        let Some(source) = &repo.retrieval.source else {
            continue;
        };
        for head in &repo.heads {
            if head.authored_at.is_none() {
                continue;
            }
            let prior = previous
                .as_ref()
                .and_then(|baseline| baseline.manifest.repositories.get(rid))
                .and_then(|repo| repo.heads.iter().find(|prior| prior.name == head.name));
            if prior.is_some_and(|prior| prior.commit == head.commit) {
                continue;
            }
            let mirror = store.path(source);
            // A prior commit the mirror no longer holds, after a force-push or
            // a replaced mirror, is read like a newly observed head.
            let prior = prior.filter(|prior| {
                let commit = format!("{}^{{commit}}", prior.commit);
                git(
                    &mirror,
                    &[
                        "rev-parse",
                        "--verify",
                        "--quiet",
                        "--end-of-options",
                        &commit,
                    ],
                )
                .is_ok()
            });
            let (limit, revision) = match prior {
                Some(prior) => (200, format!("{}..{}", prior.commit, head.commit)),
                None => (50, head.commit.clone()),
            };
            let bytes = git(
                &mirror,
                &[
                    "log",
                    "--format=%H%x00%s%x00%aI",
                    "-n",
                    &(limit + 1).to_string(),
                    "--end-of-options",
                    &revision,
                    "--",
                ],
            )?;
            let mut entries: Vec<Commit> = String::from_utf8_lossy(&bytes)
                .lines()
                .map(|line| {
                    let mut fields = line.splitn(3, '\0');
                    let sha = fields.next().unwrap_or_default().to_string();
                    let subject = fields.next().unwrap_or_default().to_string();
                    let authored_at = fields.next().unwrap_or_default().to_string();
                    Commit {
                        sha,
                        subject,
                        authored_at,
                    }
                })
                .collect();
            if entries.len() > limit {
                entries.truncate(limit);
                let counted = git(
                    &mirror,
                    &["rev-list", "--count", "--end-of-options", &revision, "--"],
                )?;
                let total = String::from_utf8_lossy(&counted).trim().to_string();
                notes.push(format!(
                    "{rid} {}: the latest {limit} of {total} commits are listed.",
                    head.name
                ));
            }
            commits
                .entry(rid.clone())
                .or_insert_with(BTreeMap::new)
                .insert(head.name.clone(), entries);
        }
    }
    Ok(Changes {
        comparison,
        commits,
        notes,
        statistics: statistics
            .map(|current| {
                Ok(StatisticsChange {
                    previous: previous_statistics(store, date)?,
                    current: current.clone(),
                })
            })
            .transpose()?,
    })
}

/// Copies regular files and directories from beneath `root`, refusing
/// symlinks at any depth below it.
fn copy_tree(root: &Path, source: &Path, target: &Store, destination: &Ref) -> Result<()> {
    check_below(root, source)?;
    let metadata =
        fs::symlink_metadata(source).context(|| format!("cannot inspect {}", source.display()))?;
    if metadata.is_dir() {
        let directory = target.path(destination);
        check_below(target.root(), &directory)?;
        fs::create_dir_all(&directory)
            .context(|| format!("cannot create {}", directory.display()))?;
        for entry in fs::read_dir(source).context(|| format!("cannot list {}", source.display()))? {
            let entry = entry.context(|| format!("cannot list {}", source.display()))?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| Error::new("capture path is not UTF-8"))?;
            copy_tree(root, &entry.path(), target, &destination.join(&name)?)?;
        }
    } else if metadata.is_file() {
        let bytes = fs::read(source).context(|| format!("cannot read {}", source.display()))?;
        target.write_once(destination, &bytes)?;
    } else {
        return Err(Error::new(format!(
            "{} is not a regular capture file",
            source.display()
        )));
    }
    Ok(())
}

/// Refuses `path` when it, or any directory between `root` and it, is a
/// symlink. `root` and the directories above it are the operator's to choose.
fn check_below(root: &Path, path: &Path) -> Result<()> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| Error::new(format!("{} is outside {}", path.display(), root.display())))?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        if fs::symlink_metadata(&current).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(format!("{} is a symlink", current.display())));
        }
    }
    Ok(())
}

pub fn export(store: &Store, baseline: &Ref, site: Option<&Ref>, output: &Path) -> Result<()> {
    let captured = observe::read_baseline(store, baseline)?;
    fs::create_dir_all(output).context(|| format!("cannot create capture {}", output.display()))?;
    let target = Store::new(output);
    target.write_once(&Ref::new("baseline.json")?, &store.read(baseline)?)?;
    for response in &captured.manifest.responses {
        target.write_once(&response.evidence, &store.read(&response.evidence)?)?;
    }
    for (rid, repo) in &captured.manifest.repositories {
        if let Some(source) = &repo.retrieval.source {
            copy_tree(
                store.root(),
                &store.path(source),
                &target,
                &Ref::new(format!("sources/{rid}"))?,
            )?;
        }
    }
    if let Some(site) = site {
        let mut capture: SiteCapture = store.read_json(site)?;
        let parent = site
            .as_str()
            .strip_suffix("/site.json")
            .ok_or_else(|| Error::new(format!("{site} does not name a site capture")))?;
        // Copy the tree without its manifest: the portable manifest uses local paths.
        copy_site_files(
            store.root(),
            &store.path(&Ref::new(parent)?),
            &target,
            &Ref::new("site")?,
        )?;
        for page in &mut capture.pages {
            let local = page
                .file
                .as_str()
                .strip_prefix(&format!("{parent}/"))
                .ok_or_else(|| Error::new(format!("{} is outside {parent}", page.file)))?;
            page.file = Ref::new(local)?;
        }
        target.write_json_once(&Ref::new("site/site.json")?, &capture)?;
    }
    Ok(())
}

fn copy_site_files(root: &Path, source: &Path, target: &Store, destination: &Ref) -> Result<()> {
    check_below(root, source)?;
    for entry in fs::read_dir(source).context(|| format!("cannot list {}", source.display()))? {
        let entry = entry.context(|| format!("cannot list {}", source.display()))?;
        if entry.file_name() == "site.json" {
            continue;
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::new("capture path is not UTF-8"))?;
        copy_tree(root, &entry.path(), target, &destination.join(&name)?)?;
    }
    Ok(())
}

/// What a bare mirror needs from a capture: its objects, refs and `HEAD`.
/// Hooks, config and every other file stay behind; the import initializes
/// the mirror's own config.
const MIRROR_PARTS: [&str; 4] = ["objects", "refs", "packed-refs", "HEAD"];

/// Copies a captured mirror's objects, refs and `HEAD`, without alternates
/// that would point outside it.
fn copy_mirror(root: &Path, source: &Path, target: &Store, destination: &Ref) -> Result<()> {
    check_below(root, source)?;
    for part in MIRROR_PARTS {
        let path = source.join(part);
        if fs::symlink_metadata(&path).is_err() && part == "packed-refs" {
            continue;
        }
        copy_tree(root, &path, target, &destination.join(part)?)?;
    }
    for alternates in ["objects/info/alternates", "objects/info/http-alternates"] {
        let path = target.path(&destination.join(alternates)?);
        if fs::symlink_metadata(&path).is_ok() {
            fs::remove_file(&path).context(|| format!("cannot drop {}", path.display()))?;
        }
    }
    Ok(())
}

#[derive(Debug)]
pub struct Imported {
    pub baseline: Ref,
    pub site: Option<Ref>,
}

pub fn import(dir: &Path, store: &Store, day_dir: &Ref) -> Result<Imported> {
    let input = Store::new(dir);
    let bytes = input.read(&Ref::new("baseline.json")?)?;
    let baseline: Baseline = crate::json::parse(&bytes, "baseline.json").map_err(Error::new)?;
    let reference = Ref::new(format!("baselines/{}.json", baseline.id))?;
    // Validate in a temporary store before changing the newsroom.
    let staged = tempfile::tempdir().context(|| "cannot stage capture".into())?;
    let staging = Store::new(staged.path());
    staging.write_once(&reference, &bytes)?;
    for response in &baseline.manifest.responses {
        staging.write_once(&response.evidence, &input.read(&response.evidence)?)?;
    }
    observe::read_baseline(&staging, &reference)?;
    for (rid, repo) in &baseline.manifest.repositories {
        if !observe::valid_rid(rid) {
            return Err(Error::new(format!("invalid repository ID {rid}")));
        }
        if let Some(source) = &repo.retrieval.source {
            let expected = Ref::new(format!("sources/{rid}"))?;
            if source != &expected {
                return Err(Error::new(format!("{source} does not name {rid}'s mirror")));
            }
            copy_mirror(dir, &input.path(source), &staging, source)?;
        }
    }
    let site = if input.exists(&Ref::new("site/site.json")?)? {
        let mut capture: SiteCapture = input.read_json(&Ref::new("site/site.json")?)?;
        let site_dir = day_dir.join("site")?;
        copy_site_files(dir, &dir.join("site"), &staging, &site_dir)?;
        for page in &mut capture.pages {
            input.read(&Ref::new("site")?.join(page.file.as_str())?)?;
            page.file = site_dir.join(page.file.as_str())?;
        }
        let site = site_dir.join("site.json")?;
        staging.write_json_once(&site, &capture)?;
        Some(site)
    } else {
        None
    };
    for response in &baseline.manifest.responses {
        store.write_once(&response.evidence, &staging.read(&response.evidence)?)?;
    }
    store.write_once(&reference, &bytes)?;
    for repo in baseline.manifest.repositories.values() {
        if let Some(source) = &repo.retrieval.source {
            let target = store.path(source);
            check_below(store.root(), &target)?;
            if target.exists() {
                fs::remove_dir_all(&target).context(|| format!("cannot replace {source}"))?;
            }
            copy_tree(staging.root(), &staging.path(source), store, source)?;
            git(
                &target,
                &[
                    "init",
                    "--quiet",
                    "--bare",
                    "--template=",
                    "--end-of-options",
                    ".",
                ],
            )?;
        }
    }
    if site.is_some() {
        let site_dir = day_dir.join("site")?;
        copy_tree(staging.root(), &staging.path(&site_dir), store, &site_dir)?;
    }
    Ok(Imported {
        baseline: reference,
        site,
    })
}
