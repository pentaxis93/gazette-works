//! Delivery: an intent before the target changes, conditional activation
//! against the verified predecessor, and HTTPS readback before a receipt.

pub mod candidate;
pub mod host;
pub mod readback;
pub mod release;

use self::host::{Activation, Host, Inspection};
use self::readback::Readback;
use self::release::Release;
use crate::config::Config;
use crate::coverage::{Coverage, Version, VersionKind};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::ids::EditionDate;
use crate::json;
use crate::newsroom::Newsroom;
use crate::record::{Delivery, DeliveryStatus};
use crate::store::{Ref, Store, sync_directory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const SSH_DESTINATION: &str = "gazette@record.invalid";

pub struct Publisher {
    pub host: Host,
    pub client: reqwest::blocking::Client,
}

impl Publisher {
    pub fn new(_config: &Config) -> Result<Self> {
        Ok(Self {
            host: Host::new(SSH_DESTINATION),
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

struct Prepared {
    action: String,
    selection_sha256: String,
    release: Release,
    predecessor: Option<Release>,
}

impl Prepared {
    fn expected(&self) -> Option<&str> {
        self.predecessor.as_ref().map(|release| release.id.as_str())
    }

    fn intent_ref(&self) -> Result<Ref> {
        Ref::new(format!("publications/{}/intent.json", self.action))
    }

    fn intent(&self, selection: &Ref, config: &Config) -> Intent {
        Intent {
            action: self.action.clone(),
            release_id: self.release.id.clone(),
            selection: Pair {
                reference: selection.clone(),
                sha256: self.selection_sha256.clone(),
            },
            manifest_sha256: self.release.manifest_sha256(),
            expected_current: self.expected().map(String::from),
            target: Target {
                public_base_url: config.public_base_url.clone(),
                ssh_destination: SSH_DESTINATION.to_string(),
            },
        }
    }

    fn receipt_ref(&self) -> Result<Ref> {
        Ref::new(format!("publications/{}/receipt.json", self.action))
    }
}

/// Delivers the sealed edition at `selection`, dated `date`, and returns what
/// the target shows.
pub fn deliver(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    selection: &Ref,
    date: EditionDate,
) -> Result<DeliveryResult> {
    if let Some(saved) = newsroom.record().publication.clone() {
        if saved.status == DeliveryStatus::Delivered && saved.selection == *selection {
            let receipt = saved.receipt.ok_or_else(|| {
                Error::new(format!(
                    "delivery {} is recorded delivered without a receipt",
                    saved.action
                ))
            })?;
            return receipted(newsroom.store(), &receipt).map(DeliveryResult::Delivered);
        }
        if saved.status != DeliveryStatus::Delivered {
            if saved.selection != *selection {
                return Err(Error::new(format!(
                    "delivery {} of another selection is {}",
                    saved.action, saved.status
                )));
            }
            return reconcile(newsroom, config, publisher, &saved, date);
        }
    }
    let prepared = prepare(newsroom, config, selection, date)?;
    let Inspection::Target {
        initialized,
        current,
        releases,
    } = publisher.host.inspect()?
    else {
        return Ok(DeliveryResult::InFlight);
    };
    if !initialized {
        return Err(Error::new("the publication target is not initialized"));
    }
    match prepared.expected() {
        None if current.is_some() || !releases.is_empty() => {
            return Err(Error::new(
                "a newsroom's first delivery needs an empty publication target; empty the target first",
            ));
        }
        Some(expected) if current.as_deref() != Some(expected) => {
            return Err(Error::new(format!(
                "the publication target selects {}, not the last verified release {expected}",
                current.as_deref().unwrap_or("nothing")
            )));
        }
        _ => {}
    }
    let intent_ref = prepared.intent_ref()?;
    let intent = prepared.intent(selection, config);
    newsroom.store().write_json_once(&intent_ref, &intent)?;
    newsroom.update(|record| {
        record.publication = Some(Delivery {
            action: prepared.action.clone(),
            selection: selection.clone(),
            status: DeliveryStatus::Pending,
            intent: intent_ref.clone(),
            receipt: None,
            reason: None,
        });
    })?;
    activate_and_verify(
        newsroom,
        config,
        publisher,
        &prepared,
        DeliveryStatus::Pending,
    )
}

/// Resolves a recorded delivery by inspecting the target: a release already
/// current is read back without another upload; a target still at the
/// predecessor is activated again, conditionally; a blocked delivery stays
/// blocked until its release is current and reads back.
fn reconcile(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    saved: &Delivery,
    date: EditionDate,
) -> Result<DeliveryResult> {
    let prepared = prepare(newsroom, config, &saved.selection, date)?;
    if prepared.action != saved.action {
        return Err(Error::new(format!(
            "delivery action {} does not match its prepared release; examine publications/{}/",
            saved.action, saved.action
        )));
    }
    let intent_ref = prepared.intent_ref()?;
    if saved.intent != intent_ref {
        return Err(Error::new(format!(
            "delivery {} intent path {} does not match the canonical path {}; examine publications/{}/",
            saved.action, saved.intent, intent_ref, saved.action
        )));
    }
    let intent: Intent = newsroom.store().read_json(&intent_ref)?;
    let expected_intent = prepared.intent(&saved.selection, config);
    let mismatch = if intent.action != expected_intent.action {
        Some("action")
    } else if intent.selection != expected_intent.selection {
        Some("selection")
    } else if intent.target != expected_intent.target {
        Some("target")
    } else if intent.release_id != expected_intent.release_id {
        Some("release_id")
    } else if intent.manifest_sha256 != expected_intent.manifest_sha256 {
        Some("manifest_sha256")
    } else if intent.expected_current != expected_intent.expected_current {
        Some("expected_current")
    } else {
        None
    };
    if let Some(field) = mismatch {
        return Err(Error::new(format!(
            "delivery {} intent field {field} does not match its prepared release; examine publications/{}/",
            saved.action, saved.action
        )));
    }
    match publisher.host.inspect()? {
        Inspection::InFlight => Ok(DeliveryResult::InFlight),
        Inspection::Target { current, .. }
            if current.as_deref() == Some(prepared.release.id.as_str()) =>
        {
            verify(newsroom, config, publisher, &prepared, saved.status)
        }
        Inspection::Target { .. } if saved.status == DeliveryStatus::Blocked => Ok(
            DeliveryResult::Blocked(saved.reason.clone().unwrap_or_default()),
        ),
        Inspection::Target { current, .. } if current.as_deref() == prepared.expected() => {
            activate_and_verify(newsroom, config, publisher, &prepared, saved.status)
        }
        Inspection::Target { current, .. } => block(
            newsroom,
            format!(
                "the target selects {}, neither {} nor the previous release",
                current.as_deref().unwrap_or("nothing"),
                prepared.release.id
            ),
        ),
    }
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

fn prepare(
    newsroom: &Newsroom,
    config: &Config,
    selection: &Ref,
    date: EditionDate,
) -> Result<Prepared> {
    let store = newsroom.store();
    let (edition, selection_sha256) = candidate::load_edition(store, selection)?;
    if edition.date != date {
        return Err(Error::new(format!(
            "{selection} is the edition of {}, not of {date}",
            edition.date
        )));
    }
    let predecessor = match &newsroom.record().last_receipt {
        Some(receipt) => Some(receipted_release(store, receipt)?),
        None => None,
    };
    // The newest edition is the site's front page, so an edition dated at
    // or before the published one would replace it.
    if let Some(published) = predecessor
        .as_ref()
        .map(release_edition)
        .transpose()?
        .flatten()
        && date <= published
    {
        return Err(Error::new(format!(
            "the edition of {date} comes at or before the published edition of {published}"
        )));
    }
    let action = release::action_id(
        &selection_sha256,
        &config.public_base_url,
        SSH_DESTINATION,
        predecessor.as_ref().map(|release| release.id.as_str()),
    );
    let release = match load_release(store, &action)? {
        Some(release) => release,
        None => {
            let built = release::build_edition(&release::EditionBuild {
                store,
                edition: &edition,
                selection_sha256: &selection_sha256,
                previous: predecessor.as_ref(),
                base_url: &config.public_base_url,
            })?;
            write_release(store, &action, &built)?;
            built
        }
    };
    Ok(Prepared {
        action,
        selection_sha256,
        release,
        predecessor,
    })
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

fn activate_and_verify(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    prepared: &Prepared,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    let archive = release::archive(&prepared.release);
    let note = match publisher
        .host
        .activate(&prepared.release.id, prepared.expected(), &archive)?
    {
        Activation::InFlight => return Ok(DeliveryResult::InFlight),
        Activation::Reported => None,
        Activation::Refused(error) => Some(format!("the target refused activation: {error}")),
        Activation::Unanswered(problem) => Some(problem),
    };
    match publisher.host.inspect()? {
        Inspection::InFlight => Ok(DeliveryResult::InFlight),
        Inspection::Target { current, .. }
            if current.as_deref() == Some(prepared.release.id.as_str()) =>
        {
            verify(newsroom, config, publisher, prepared, prior)
        }
        Inspection::Target { current, .. } if current.as_deref() == prepared.expected() => {
            Ok(DeliveryResult::Pending(note.unwrap_or_else(|| {
                "the target still selects the previous release".to_string()
            })))
        }
        Inspection::Target { current, .. } => block(
            newsroom,
            format!(
                "the target selects {}, neither {} nor the previous release",
                current.as_deref().unwrap_or("nothing"),
                prepared.release.id
            ),
        ),
    }
}

fn verify(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    prepared: &Prepared,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    match readback::readback(
        &publisher.client,
        &config.public_base_url,
        &prepared.release,
    ) {
        Readback::Verified(verified_at) => {
            let receipt_ref = prepared.receipt_ref()?;
            if !newsroom.store().exists(&receipt_ref)? {
                let intent_ref = prepared.intent_ref()?;
                let intent_sha256 = json::sha256_hex(&newsroom.store().read(&intent_ref)?);
                let receipt = Receipt {
                    action: prepared.action.clone(),
                    release_id: prepared.release.id.clone(),
                    manifest_sha256: prepared.release.manifest_sha256(),
                    verified_at,
                    intent: Pair {
                        reference: intent_ref,
                        sha256: intent_sha256,
                    },
                    public: Public {
                        edition_url: prepared
                            .release
                            .manifest
                            .edition
                            .as_ref()
                            .map(|date| format!("{}/editions/{date}/", config.public_base_url)),
                        article_url: format!(
                            "{}/{}",
                            config.public_base_url,
                            prepared.release.page()
                        ),
                        manifest_url: format!("{}/release.json", config.public_base_url),
                        source_urls: prepared.release.source_urls(),
                    },
                };
                newsroom.store().write_json_once(&receipt_ref, &receipt)?;
            }
            newsroom.update(|record| {
                if let Some(delivery) = record.publication.as_mut() {
                    delivery.status = DeliveryStatus::Delivered;
                    delivery.receipt = Some(receipt_ref.clone());
                    delivery.reason = None;
                }
                record.last_receipt = Some(receipt_ref.clone());
            })?;
            Ok(DeliveryResult::Delivered(Receipted {
                receipt: receipt_ref,
                release: prepared.release.id.clone(),
                page: prepared.release.page().to_string(),
            }))
        }
        Readback::Mismatch(reason) => block(newsroom, reason),
        Readback::Unverifiable(reason)
            if matches!(prior, DeliveryStatus::Uncertain | DeliveryStatus::Blocked) =>
        {
            block(
                newsroom,
                format!("the target remains unverifiable: {reason}"),
            )
        }
        Readback::Unverifiable(reason) => {
            mark(newsroom, DeliveryStatus::Uncertain, &reason)?;
            Ok(DeliveryResult::Uncertain(reason))
        }
    }
}

fn block(newsroom: &mut Newsroom, reason: String) -> Result<DeliveryResult> {
    mark(newsroom, DeliveryStatus::Blocked, &reason)?;
    Ok(DeliveryResult::Blocked(reason))
}

fn mark(newsroom: &mut Newsroom, status: DeliveryStatus, reason: &str) -> Result<()> {
    newsroom.update(|record| {
        if let Some(delivery) = record.publication.as_mut() {
            delivery.status = status;
            delivery.reason = Some(reason.to_string());
        }
    })
}

fn receipted(store: &Store, receipt_ref: &Ref) -> Result<Receipted> {
    let release = receipted_release(store, receipt_ref)?;
    Ok(Receipted {
        receipt: receipt_ref.clone(),
        release: release.id.clone(),
        page: release.page().to_string(),
    })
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

/// Writes the release once: into a staging directory, then renamed into place.
fn write_release(store: &Store, action: &str, release: &Release) -> Result<()> {
    let dir = release_dir(store, action)?;
    let parent = dir.parent().expect("a release directory has a parent");
    fs::create_dir_all(parent).context(|| format!("cannot create {}", parent.display()))?;
    let staging = tempfile::Builder::new()
        .prefix(".release-")
        .tempdir_in(parent)
        .context(|| format!("cannot stage a release in {}", parent.display()))?;
    for (path, bytes) in &release.files {
        let target = staging.path().join(path);
        fs::create_dir_all(target.parent().expect("inside staging"))
            .context(|| format!("cannot stage {path}"))?;
        let mut file = File::create(&target).context(|| format!("cannot stage {path}"))?;
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .context(|| format!("cannot stage {path}"))?;
    }
    fs::rename(staging.keep(), &dir)
        .context(|| format!("cannot place the release at {}", dir.display()))?;
    sync_directory(parent)
}
