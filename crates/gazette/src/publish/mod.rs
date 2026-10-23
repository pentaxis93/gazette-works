//! Edition delivery, receipts and coverage in the paper.

pub mod candidate;
pub mod readback;
pub mod release;

use self::release::Release;
use crate::config::Config;
use crate::coverage::{Coverage, Version, VersionKind};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::ids::EditionDate;
use crate::newsroom::Newsroom;
use crate::paper::Paper;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

pub struct Publisher {
    pub paper: Paper,
    pub client: reqwest::blocking::Client,
}

impl Publisher {
    pub fn new(config: &Config) -> Result<Self> {
        Ok(Self {
            paper: Paper::open(config).context(|| {
                format!(
                    "cannot open Gazette's record clone {}",
                    config.record.display()
                )
            })?,
            client: http::client()?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipted {
    pub receipt: Ref,
    pub release: String,
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryResult {
    Delivered(Receipted),
    Pending(String),
    Uncertain(String),
    Blocked(String),
    InFlight,
}

impl DeliveryResult {
    pub fn describe(&self) -> String {
        match self {
            DeliveryResult::Delivered(receipted) => format!("delivered {}", receipted.release),
            DeliveryResult::Pending(reason) => {
                format!("delivery is pending: {reason}; run the day again to resolve it")
            }
            DeliveryResult::Uncertain(reason) => {
                format!("delivery is uncertain: {reason}; run the day again to read it back")
            }
            DeliveryResult::Blocked(reason) => format!(
                "delivery is blocked: {reason}; examine the intent, the local release, the target and the public bytes, then run the day again"
            ),
            DeliveryResult::InFlight => {
                "another action holds the publication target; run the day again".to_string()
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub public_base_url: String,
    pub ssh_destination: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub action: String,
    pub release_id: String,
    pub selection: Pair,
    pub manifest_sha256: String,
    pub expected_current: Option<String>,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub action: String,
    pub release_id: String,
    pub manifest_sha256: String,
    #[serde(with = "time::serde::rfc3339")]
    pub verified_at: OffsetDateTime,
    pub intent: Pair,
    pub public: Public,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Public {
    pub article_url: String,
    #[serde(default)]
    pub edition_url: Option<String>,
    pub manifest_url: String,
    pub source_urls: Vec<String>,
}

/// Delivers the sealed edition at `selection`, dated `date`.
pub fn deliver(
    _newsroom: &mut Newsroom,
    _config: &Config,
    _publisher: &Publisher,
    _selection: &Ref,
    _date: EditionDate,
) -> Result<DeliveryResult> {
    Err(Error::new("delivery moves to the record in this build"))
}

/// Records every story, brief and corrected page under the edition's
/// receipt. A full story's page is its permanent address; a brief's is the
/// dated edition page that prints it, and its corrections stay there.
pub fn record_edition_coverage(
    store: &Store,
    selection: &Ref,
    receipted: &Receipted,
) -> Result<()> {
    let (edition, _) = candidate::load_edition(store, selection)?;
    let mut coverage = Coverage::load(store)?;
    let dated = format!("editions/{}/index.html", edition.date);
    let full = std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(&edition.stories)
        .map(|placed| (placed, crate::render::page_path(&placed.story)));
    let briefs = edition.briefs.iter().map(|placed| (placed, dated.clone()));
    let mut versions: Vec<_> = full
        .chain(briefs)
        .map(|(placed, page)| {
            (
                &placed.story,
                &placed.article,
                &placed.sources,
                VersionKind::Article,
                page,
            )
        })
        .collect();
    for correction in &edition.corrections {
        let page = coverage
            .current(&correction.story)
            .map(|version| version.page.clone())
            .filter(|page| page.starts_with("editions/"))
            .unwrap_or_else(|| crate::render::page_path(&correction.story));
        versions.push((
            &correction.story,
            &correction.article,
            &correction.sources,
            VersionKind::Correction,
            page,
        ));
    }
    for (story, article, sources, kind, page) in versions {
        coverage.record(
            story,
            Version {
                kind,
                article: article.clone(),
                sources: sources.clone(),
                receipt: receipted.receipt.clone(),
                release: receipted.release.clone(),
                page,
            },
        );
    }
    coverage.save(store)
}

/// The date of the edition the release a receipt verified carries, when it
/// carries one.
pub fn edition_date(store: &Store, receipt: &Ref) -> Result<Option<EditionDate>> {
    release_edition(&receipted_release(store, receipt)?)
}

fn release_edition(release: &Release) -> Result<Option<EditionDate>> {
    release
        .manifest
        .edition
        .as_deref()
        .map(|date| {
            date.parse()
                .map_err(|problem| Error::new(format!("release {}: {problem}", release.id)))
        })
        .transpose()
}

/// The edition page of the release a receipt verified, in the newsroom's
/// local copy of that release.
pub fn edition_page(store: &Store, receipt: &Ref) -> Result<Option<PathBuf>> {
    let release = receipted_release(store, receipt)?;
    let Some(date) = &release.manifest.edition else {
        return Ok(None);
    };
    let verified: Receipt = store.read_json(receipt)?;
    let page = Ref::new(format!(
        "publications/{}/release/editions/{date}/index.html",
        verified.action
    ))?;
    Ok(Some(store.path(&page)))
}

/// The release a receipt verified, checked against the receipt.
fn receipted_release(store: &Store, receipt_ref: &Ref) -> Result<Release> {
    let receipt: Receipt = store.read_json(receipt_ref)?;
    let release = load_release(store, &receipt.action)?
        .ok_or_else(|| Error::new(format!("the release of {receipt_ref} is missing")))?;
    if release.id != receipt.release_id || release.manifest_sha256() != receipt.manifest_sha256 {
        return Err(Error::new(format!(
            "{receipt_ref} disagrees with its local release"
        )));
    }
    Ok(release)
}

fn release_dir(store: &Store, action: &str) -> Result<PathBuf> {
    Ok(store.path(&Ref::new(format!("publications/{action}/release"))?))
}

fn load_release(store: &Store, action: &str) -> Result<Option<Release>> {
    let dir = release_dir(store, action)?;
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut files = BTreeMap::new();
    collect(&dir, &dir, &mut files)?;
    Release::from_files(files).map(Some)
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(dir).context(|| format!("cannot read {}", dir.display()))? {
        let entry = entry.context(|| format!("cannot read {}", dir.display()))?;
        let kind = entry
            .file_type()
            .context(|| "cannot inspect a release file".to_string())?;
        let path = entry.path();
        if kind.is_symlink() {
            return Err(Error::new(format!("{} is a symlink", path.display())));
        }
        if kind.is_dir() {
            collect(root, &path, files)?;
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("inside the release")
                .to_string_lossy()
                .into_owned();
            files.insert(
                relative,
                fs::read(&path).context(|| format!("cannot read {}", path.display()))?,
            );
        }
    }
    Ok(())
}
