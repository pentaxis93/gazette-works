//! Delivery to the paper: corrections, editions and memos committed on
//! `main` and pushed to Gazette's node. An edition or a memo also delivers a
//! release on `pages`, built from its commit on `main`, waits for the guest's
//! puller to serve it and reads it back from the site. Each completed step
//! is recorded in the intent, so a run resumes where it stopped.

pub mod candidate;
pub mod readback;
pub mod release;

use self::candidate::{Corrected, Edition};
use self::readback::{Await, Readback};
use self::release::Release;
use crate::config::Config;
use crate::copy_desk::Printed;
use crate::coverage::{Coverage, Version, VersionKind};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::ids::{EditionDate, StoryId};
use crate::newsroom::Newsroom;
use crate::paper::export::{self, Material};
use crate::paper::records::{Launched, MemoEntry, NotebookRecord};
use crate::paper::{Committed, Paper, Push, Tree};
use crate::record::{Delivery, DeliveryStatus, Record};
use crate::render::notebook::{Links, RecordAt};
use crate::store::{Ref, Store, sync_directory};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use time::OffsetDateTime;

/// How long a delivery waits for the guest's puller to serve a pushed release.
const SETTLE: Duration = Duration::from_secs(60);

pub struct Publisher {
    pub paper: Paper,
    pub client: reqwest::blocking::Client,
    /// How long the readback waits for the site to serve a pushed release.
    pub settle: Duration,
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
            settle: SETTLE,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipted {
    pub receipt: Ref,
    /// The site release id, empty for a memo delivered only to `main`.
    pub release: String,
    /// The page the delivery published: an edition's lead story or a memo's
    /// page, empty for a memo delivered only to `main`.
    pub page: String,
    /// What the delivery printed of the copy desk's work: the value its
    /// intent holds, empty for a memo.
    pub printed: Printed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryResult {
    Delivered(Receipted),
    Pending(String),
    Uncertain(String),
    Blocked(String),
}

impl DeliveryResult {
    pub fn describe(&self) -> String {
        match self {
            DeliveryResult::Delivered(receipted) if receipted.release.is_empty() => {
                format!("delivered {}", receipted.receipt)
            }
            DeliveryResult::Delivered(receipted) => format!("delivered {}", receipted.release),
            DeliveryResult::Pending(reason) => {
                format!("delivery is pending: {reason}; run the day again to resolve it")
            }
            DeliveryResult::Uncertain(reason) => {
                format!("delivery is uncertain: {reason}; run the day again to read it back")
            }
            DeliveryResult::Blocked(reason) => format!(
                "delivery is blocked: {reason}; examine the intent, the local release, the record and the public bytes, then run the day again"
            ),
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
    /// The URL of the record clone's `rad` remote.
    pub remote: String,
}

/// What a delivery publishes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Kind {
    Edition { date: EditionDate },
    Memo { date: EditionDate },
}

/// The release commit on `pages`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PagesCommit {
    pub commit: String,
    pub release_id: String,
    pub size_bytes: u64,
}

/// The steps a delivery has completed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    /// Each correction's commit on `main`, by notice id.
    pub corrections: BTreeMap<String, String>,
    /// The edition or memo commit on `main`.
    pub main: Option<String>,
    pub pages: Option<PagesCommit>,
    /// The branches pushed to Gazette's node.
    pub pushed: BTreeSet<String>,
}

/// What a delivery is about to publish and the steps it has completed,
/// replaced each time a step completes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub action: String,
    pub kind: Kind,
    pub selection: Pair,
    /// The notice ids of the corrections the edition carries, in its order.
    pub corrections: Vec<String>,
    /// The tip of `main` when the intent was written.
    pub parent: Option<String>,
    /// The tip of `pages` when the intent was written.
    pub pages_parent: Option<String>,
    pub target: Target,
    pub steps: Steps,
    /// What the press settled it would print of the copy desk's work when
    /// the delivery began. Every build of the delivery's release prints from
    /// it; an intent that holds none prints nothing of the copy desk's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printed: Option<Printed>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub action: String,
    pub kind: Kind,
    pub release_id: Option<String>,
    pub manifest_sha256: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub verified_at: OffsetDateTime,
    pub intent: Ref,
    pub main_commit: String,
    pub pages_commit: Option<String>,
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

/// A delivery as a fresh preparation sees it: the sealed edition, the
/// release on `pages_parent` and the tips it builds on.
struct Prepared {
    action: String,
    selection: Pair,
    edition: Edition,
    previous: Option<Release>,
    parent: Option<String>,
    pages_parent: Option<String>,
    target: Target,
}

impl Prepared {
    fn intent(&self) -> Intent {
        Intent {
            action: self.action.clone(),
            kind: Kind::Edition {
                date: self.edition.date,
            },
            selection: self.selection.clone(),
            corrections: self.corrections(),
            parent: self.parent.clone(),
            pages_parent: self.pages_parent.clone(),
            target: self.target.clone(),
            steps: Steps::default(),
            printed: None,
        }
    }

    fn corrections(&self) -> Vec<String> {
        self.edition
            .corrections
            .iter()
            .map(|correction| correction.notice_id.clone())
            .collect()
    }

    fn intent_ref(&self) -> Result<Ref> {
        intent_ref(&self.action)
    }
}

fn intent_ref(action: &str) -> Result<Ref> {
    Ref::new(format!("publications/{action}/intent.json"))
}

fn delivery<'a>(record: &'a mut Record, kind: &Kind) -> &'a mut Option<Delivery> {
    match kind {
        Kind::Edition { .. } => &mut record.publication,
        Kind::Memo { .. } => &mut record.memo_publication,
    }
}

fn begin(newsroom: &mut Newsroom, intent: &Intent) -> Result<()> {
    let reference = intent_ref(&intent.action)?;
    newsroom.store().replace_json(&reference, intent)?;
    newsroom.update(|record| {
        *delivery(record, &intent.kind) = Some(Delivery {
            action: intent.action.clone(),
            selection: intent.selection.reference.clone(),
            status: DeliveryStatus::Pending,
            intent: reference.clone(),
            receipt: None,
            reason: None,
        });
    })
}

/// Delivers the sealed edition at `selection`, dated `date`, with the public
/// record `material` exports, and returns what the site shows.
pub fn deliver(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    selection: &Ref,
    date: EditionDate,
    material: &Material<'_>,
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
            return resume(newsroom, config, publisher, &saved, date, material);
        }
    }
    let paper = &publisher.paper;
    let prepared = prepare(
        newsroom.store(),
        config,
        paper,
        selection,
        date,
        paper.tip("main")?,
        paper.tip("pages")?,
    )?;
    let mut intent = prepared.intent();
    intent.printed = Some(material.printed.clone());
    begin(newsroom, &intent)?;
    run(
        newsroom,
        config,
        publisher,
        &prepared,
        intent,
        material,
        DeliveryStatus::Pending,
    )
}

/// Resumes a recorded delivery once its intent agrees with a fresh
/// preparation from the tips it names.
fn resume(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    saved: &Delivery,
    date: EditionDate,
    material: &Material<'_>,
) -> Result<DeliveryResult> {
    let paper = &publisher.paper;
    let store = newsroom.store();
    let intent = saved_intent(store, paper, saved)?;
    if let Some(stored) = load_release(store, &saved.action)? {
        let previous = match &intent.pages_parent {
            Some(commit) => Some(previous_release(paper, commit)?.id),
            None => None,
        };
        if stored.manifest.previous_release != previous {
            return Err(intent_mismatch(&saved.action, "pages_parent"));
        }
    }
    let prepared = prepare(
        store,
        config,
        paper,
        &saved.selection,
        date,
        intent.parent.clone(),
        intent.pages_parent.clone(),
    )?;
    reconcile(&intent, &prepared.intent())?;
    run(
        newsroom,
        config,
        publisher,
        &prepared,
        intent,
        material,
        saved.status,
    )
}

fn intent_mismatch(action: &str, field: &str) -> Error {
    Error::new(format!(
        "delivery {action} intent field {field} does not match its prepared delivery; examine publications/{action}/"
    ))
}

fn saved_intent(store: &Store, paper: &Paper, saved: &Delivery) -> Result<Intent> {
    let reference = intent_ref(&saved.action)?;
    if saved.intent != reference {
        return Err(Error::new(format!(
            "delivery {} intent path {} does not match the canonical path {}; examine publications/{}/",
            saved.action, saved.intent, reference, saved.action
        )));
    }
    let intent: Intent = store.read_json(&reference)?;
    if intent.action != saved.action {
        return Err(intent_mismatch(&saved.action, "action"));
    }
    for (field, commit) in [
        ("parent", &intent.parent),
        ("pages_parent", &intent.pages_parent),
    ] {
        if let Some(commit) = commit
            && !paper.has_commit(commit)?
        {
            return Err(intent_mismatch(&saved.action, field));
        }
    }
    Ok(intent)
}

fn reconcile(intent: &Intent, expected: &Intent) -> Result<()> {
    let mismatch = if intent.kind != expected.kind {
        Some("kind")
    } else if intent.selection != expected.selection {
        Some("selection")
    } else if intent.target != expected.target {
        Some("target")
    } else if intent.action != expected.action || intent.parent != expected.parent {
        Some("parent")
    } else if intent.pages_parent != expected.pages_parent {
        Some("pages_parent")
    } else if intent.corrections != expected.corrections {
        Some("corrections")
    } else {
        None
    };
    if let Some(field) = mismatch {
        return Err(intent_mismatch(&intent.action, field));
    }
    Ok(())
}

/// What the reader's editor's accepted memo delivers.
pub struct MemoMaterial<'a> {
    /// The edition the memo reads.
    pub date: EditionDate,
    pub memo: &'a Ref,
    /// The normalized passage on each story or brief the memo singles out.
    pub singled_out: BTreeMap<StoryId, String>,
    /// The harness and model of the reader's editor's shift that filed it.
    pub launched: Launched,
}

/// Commits the accepted memo on `main` with its passages in the notebook
/// records of the stories it singles out, releases the memo page and the
/// notebooks it touches on `pages`, pushes both and reads the release back.
pub fn deliver_memo(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    material: &MemoMaterial,
) -> Result<DeliveryResult> {
    let date = material.date;
    let memo = material.memo;
    let saved = newsroom.record().memo_publication.clone();
    if let Some(saved) = &saved {
        if saved.status == DeliveryStatus::Delivered && saved.selection == *memo {
            let receipt = saved.receipt.as_ref().ok_or_else(|| {
                Error::new(format!(
                    "delivery {} is recorded delivered without a receipt",
                    saved.action
                ))
            })?;
            return receipted(newsroom.store(), receipt).map(DeliveryResult::Delivered);
        }
        if saved.status != DeliveryStatus::Delivered && saved.selection != *memo {
            return Err(Error::new(format!(
                "delivery {} of another selection is {}",
                saved.action, saved.status
            )));
        }
    }
    let paper = &publisher.paper;
    let store = newsroom.store().clone();
    let saved = saved.filter(|saved| saved.status != DeliveryStatus::Delivered);
    let prior = saved
        .as_ref()
        .map_or(DeliveryStatus::Pending, |saved| saved.status);
    let stored = saved
        .as_ref()
        .map(|saved| saved_intent(&store, paper, saved))
        .transpose()?;
    let (parent, pages_parent) = match &stored {
        Some(intent) => (intent.parent.clone(), intent.pages_parent.clone()),
        None => (paper.tip("main")?, paper.tip("pages")?),
    };
    let bytes = store.read(memo)?;
    let text = std::str::from_utf8(&bytes).context(|| format!("cannot read the memo {memo}"))?;
    let sha256 = crate::json::sha256_hex(&bytes);
    let target = Target {
        public_base_url: config.public_base_url.clone(),
        remote: paper.remote()?,
    };
    let expected = Intent {
        action: release::action_id(
            &sha256,
            &target.public_base_url,
            &target.remote,
            parent.as_deref(),
        ),
        kind: Kind::Memo { date },
        selection: Pair {
            reference: memo.clone(),
            sha256,
        },
        corrections: Vec::new(),
        parent,
        pages_parent,
        target,
        steps: Steps::default(),
        printed: None,
    };
    let Some(pages_parent) = expected.pages_parent.clone() else {
        return Err(Error::new(format!(
            "the memo on the edition of {date} has no release on pages to follow"
        )));
    };
    let mut intent = match stored {
        Some(intent) => {
            reconcile(&intent, &expected)?;
            intent
        }
        None => {
            begin(newsroom, &expected)?;
            expected
        }
    };
    let reference = intent_ref(&intent.action)?;
    let commit = match recorded(paper, intent.steps.main.as_ref())? {
        Some(commit) => commit,
        None => {
            let tree = memo_tree(paper, intent.parent.as_deref(), material, text)?;
            let message = format!("Memo on the edition of {date}\n");
            match paper.commit("main", intent.parent.as_deref(), &tree, &message)? {
                Committed::At(commit) => {
                    intent.steps.main = Some(commit.clone());
                    store.replace_json(&reference, &intent)?;
                    commit
                }
                Committed::Moved { tip } => {
                    return block(
                        newsroom,
                        &intent.kind,
                        moved("main", tip, intent.parent.as_deref()),
                    );
                }
            }
        }
    };
    if let Some(reason) = unverified(paper, "memo", &commit) {
        return block(newsroom, &intent.kind, reason);
    }
    let previous = previous_release(paper, &pages_parent)?;
    let before = files(paper, intent.parent.as_deref())?;
    let after = paper.files(&commit)?;
    let links =
        Links::new(&config.site_url, &config.seed_url, &paper.rid()?).map_err(Error::new)?;
    let craft = craft_links(config, paper)?;
    let record = RecordAt {
        before: &before,
        files: &after,
        commit: &commit,
        links: &links,
        craft: Some(&craft),
    };
    let singled_out: Vec<StoryId> = material.singled_out.keys().cloned().collect();
    let release = built_once(&store, &intent.action, || {
        release::build_memo(&release::MemoBuild {
            previous: &previous,
            record: &record,
            date,
            singled_out: &singled_out,
            selection_sha256: &intent.selection.sha256,
        })
    })?;
    let message = format!(
        "Release the memo on the edition of {date}\n\nMemo: {commit}\nWorks: {}\nSize: {} bytes\n",
        crate::works_revision(),
        release.manifest.size_bytes
    );
    let base = &config.public_base_url;
    let public = Public {
        article_url: format!("{base}/editions/{date}/memo/"),
        edition_url: Some(format!("{base}/editions/{date}/")),
        manifest_url: format!("{base}/release.json"),
        source_urls: Vec::new(),
    };
    publish_release(
        newsroom,
        config,
        publisher,
        intent,
        &Released {
            release: &release,
            main_commit: &commit,
            message: &message,
            public,
        },
        prior,
    )
}

/// The memo commit's tree: `main` at `parent`, the memo, and the notebook
/// record of each story or brief the memo singles out with its passage
/// appended. A folder without a notebook record gains one holding only the
/// memo's entry.
fn memo_tree(
    paper: &Paper,
    parent: Option<&str>,
    material: &MemoMaterial,
    text: &str,
) -> Result<Tree> {
    let mut tree = files(paper, parent)?;
    for (story, passage) in &material.singled_out {
        let (folder, _) = export::record_folder(&tree, story).ok_or_else(|| {
            Error::new(format!(
                "the record holds no folder for {story}, which the memo singles out"
            ))
        })?;
        let path = format!("{folder}/notebook.json");
        let mut notebook: NotebookRecord = match tree.get(&path) {
            Some(bytes) => crate::json::parse(bytes, &path).map_err(Error::new)?,
            None => NotebookRecord::default(),
        };
        notebook.memos.push(MemoEntry {
            edition: material.date,
            harness: material.launched.harness,
            model: material.launched.model.clone(),
            passage: passage.clone(),
        });
        tree.insert(path, crate::json::to_bytes(&notebook));
    }
    let (path, bytes) = export::memo_file(&material.date, text);
    tree.insert(path, bytes);
    Ok(tree)
}

/// Loads the sealed edition and the release on `pages_parent`, and refuses
/// an edition for another date or dated at or before that release's.
fn prepare(
    store: &Store,
    config: &Config,
    paper: &Paper,
    selection: &Ref,
    date: EditionDate,
    parent: Option<String>,
    pages_parent: Option<String>,
) -> Result<Prepared> {
    let (edition, selection_sha256) = candidate::load_edition(store, selection)?;
    if edition.date != date {
        return Err(Error::new(format!(
            "{selection} is the edition of {}, not of {date}",
            edition.date
        )));
    }
    let previous = match &pages_parent {
        Some(commit) => Some(previous_release(paper, commit)?),
        None => None,
    };
    // The newest edition is the site's front page, so an edition dated at
    // or before the published one would replace it.
    if let Some(published) = previous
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
    let target = Target {
        public_base_url: config.public_base_url.clone(),
        remote: paper.remote()?,
    };
    let action = release::action_id(
        &selection_sha256,
        &target.public_base_url,
        &target.remote,
        parent.as_deref(),
    );
    Ok(Prepared {
        action,
        selection: Pair {
            reference: selection.clone(),
            sha256: selection_sha256,
        },
        edition,
        previous,
        parent,
        pages_parent,
        target,
    })
}

/// Where the commits of the configured checkout of gazette-craft open. Its
/// repository ID is read with the paper's command environment.
fn craft_links(config: &Config, paper: &Paper) -> Result<Links> {
    let rid = crate::craft::Craft::open(config)?.rid(config, paper.env())?;
    Links::new(&config.site_url, &config.seed_url, &rid).map_err(Error::new)
}

/// Builds the delivery's release from the record at the edition commit, on
/// the release at `pages_parent`.
fn release_for(
    store: &Store,
    config: &Config,
    prepared: &Prepared,
    record: &RecordAt,
    printed: &Printed,
) -> Result<Release> {
    built_once(store, &prepared.action, || {
        release::build_edition(&release::EditionBuild {
            store,
            edition: &prepared.edition,
            selection_sha256: &prepared.selection.sha256,
            previous: prepared.previous.as_ref(),
            base_url: &config.public_base_url,
            record,
            printed,
        })
    })
}

/// Builds a delivery's release twice and refuses one that does not rebuild
/// identically or differs from the release already stored for the delivery;
/// the first build of a delivery is stored.
fn built_once(store: &Store, action: &str, build: impl Fn() -> Result<Release>) -> Result<Release> {
    let release = build()?;
    if build()? != release {
        return Err(Error::new("the release does not rebuild identically"));
    }
    match load_release(store, action)? {
        Some(stored) if stored != release => {
            return Err(Error::new(format!(
                "the release does not rebuild identically; examine publications/{action}/release/"
            )));
        }
        Some(_) => {}
        None => write_release(store, action, &release)?,
    }
    Ok(release)
}

/// The release a `pages` commit holds, checked against its manifest.
fn previous_release(paper: &Paper, commit: &str) -> Result<Release> {
    Release::from_files(paper.files(commit)?)
        .context(|| format!("the pages commit {commit} does not hold a release"))
}

/// Runs the delivery's steps in order, skipping each one the intent records:
/// the corrections and the edition on `main`, the release built from the
/// edition commit on `pages`, the pushes, then the readback.
fn run(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    prepared: &Prepared,
    mut intent: Intent,
    material: &Material<'_>,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    if *material.edition != prepared.edition {
        return Err(Error::new(format!(
            "the public record handed to delivery {} is not its sealed edition",
            prepared.action
        )));
    }
    // Everything the delivery exports and builds takes the copy desk's work
    // from the value it began with, never the material's: a resumed
    // delivery's material holds what its rerun settled afresh.
    let material = &Material {
        printed: intent.printed.clone().unwrap_or_default(),
        ..material.clone()
    };
    let paper = &publisher.paper;
    let store = newsroom.store().clone();
    let intent_ref = prepared.intent_ref()?;
    let save = |intent: &Intent| store.replace_json(&intent_ref, intent);
    let date = prepared.edition.date;
    let mut previous = prepared.parent.clone();
    let coverage = Coverage::load(&store)?;
    for correction in &prepared.edition.corrections {
        let notice = &correction.notice_id;
        let commit = match recorded(paper, intent.steps.corrections.get(notice))? {
            Some(commit) => commit,
            None => {
                let tree = correction_tree(
                    &store,
                    &coverage,
                    correction,
                    &date,
                    material.findings.get(&correction.story).map(Vec::as_slice),
                    &material.printed,
                    files(paper, previous.as_deref())?,
                )?;
                let message = format!(
                    "Correct {}\n\n{}\n",
                    correction.story,
                    first_sentence(&correction.notice)
                );
                match paper.commit("main", previous.as_deref(), &tree, &message)? {
                    Committed::At(commit) => {
                        intent
                            .steps
                            .corrections
                            .insert(notice.clone(), commit.clone());
                        save(&intent)?;
                        commit
                    }
                    Committed::Moved { tip } => {
                        return block(
                            newsroom,
                            &intent.kind,
                            moved("main", tip, previous.as_deref()),
                        );
                    }
                }
            }
        };
        if let Some(reason) = unverified(paper, "correction", &commit) {
            return block(newsroom, &intent.kind, reason);
        }
        previous = Some(commit);
    }
    let edition_commit = match recorded(paper, intent.steps.main.as_ref())? {
        Some(commit) => commit,
        None => {
            let mut tree = files(paper, previous.as_deref())?;
            let (readme, text) = export::readme_file(&prepared.target.public_base_url, &tree)?;
            tree.extend(export::edition_files(material)?);
            tree.insert(readme, text);
            tree.extend(crate::paper::records::schema_files());
            let message = format!("Edition of {date}\n");
            match paper.commit("main", previous.as_deref(), &tree, &message)? {
                Committed::At(commit) => {
                    intent.steps.main = Some(commit.clone());
                    save(&intent)?;
                    commit
                }
                Committed::Moved { tip } => {
                    return block(
                        newsroom,
                        &intent.kind,
                        moved("main", tip, previous.as_deref()),
                    );
                }
            }
        }
    };
    if let Some(reason) = unverified(paper, "edition", &edition_commit) {
        return block(newsroom, &intent.kind, reason);
    }
    let before = files(paper, prepared.parent.as_deref())?;
    let after = paper.files(&edition_commit)?;
    let links =
        Links::new(&config.site_url, &config.seed_url, &paper.rid()?).map_err(Error::new)?;
    let craft = craft_links(config, paper)?;
    let release = release_for(
        &store,
        config,
        prepared,
        &RecordAt {
            before: &before,
            files: &after,
            commit: &edition_commit,
            links: &links,
            craft: Some(&craft),
        },
        &material.printed,
    )?;
    let message = release_message(prepared, &release, &intent.steps, &edition_commit);
    let base = &config.public_base_url;
    let public = Public {
        edition_url: Some(format!("{base}/editions/{date}/")),
        article_url: format!("{base}/{}", release.page()),
        manifest_url: format!("{base}/release.json"),
        source_urls: release.source_urls(),
    };
    publish_release(
        newsroom,
        config,
        publisher,
        intent,
        &Released {
            release: &release,
            main_commit: &edition_commit,
            message: &message,
            public,
        },
        prior,
    )
}

/// The tree of a correction's commit on `main`: the record at its `parent`,
/// less the paths the correction removes, with the files it writes.
fn correction_tree(
    store: &Store,
    coverage: &Coverage,
    correction: &Corrected,
    date: &EditionDate,
    findings: Option<&[u8]>,
    printed: &Printed,
    parent: Tree,
) -> Result<Tree> {
    let files = export::correction_files(
        store, coverage, correction, date, findings, &parent, printed,
    )?;
    Ok(files.onto(parent))
}

/// A built release and what its receipt records once the site serves it.
struct Released<'a> {
    release: &'a Release,
    /// The commit on `main` the release publishes.
    main_commit: &'a str,
    /// The message of the release's commit on `pages`.
    message: &'a str,
    public: Public,
}

/// Commits the release on `pages` after the tip the intent names, pushes
/// `main` and `pages`, waits for the site to serve the release, then reads
/// it back, skipping each step the intent records.
fn publish_release(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    mut intent: Intent,
    released: &Released,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    let paper = &publisher.paper;
    let release = released.release;
    let pages_parent = intent.pages_parent.clone();
    let recorded_pages = intent.steps.pages.as_ref().map(|pages| &pages.commit);
    let pages_commit = match recorded(paper, recorded_pages)? {
        Some(commit) => commit,
        None => {
            match paper.commit(
                "pages",
                pages_parent.as_deref(),
                &release.files,
                released.message,
            )? {
                Committed::At(commit) => {
                    intent.steps.pages = Some(PagesCommit {
                        commit: commit.clone(),
                        release_id: release.id.clone(),
                        size_bytes: release.manifest.size_bytes,
                    });
                    newsroom
                        .store()
                        .replace_json(&intent_ref(&intent.action)?, &intent)?;
                    commit
                }
                Committed::Moved { tip } => {
                    return block(
                        newsroom,
                        &intent.kind,
                        moved("pages", tip, pages_parent.as_deref()),
                    );
                }
            }
        }
    };
    if let Some(reason) = unverified(paper, "release", &pages_commit) {
        return block(newsroom, &intent.kind, reason);
    }
    for (branch, commit) in [("main", released.main_commit), ("pages", &pages_commit)] {
        if let Some(result) = push(newsroom, paper, &mut intent, branch, commit)? {
            return Ok(result);
        }
    }
    let previous_release = release.manifest.previous_release.as_deref();
    match readback::await_release(
        &publisher.client,
        &config.public_base_url,
        &release.id,
        previous_release,
        publisher.settle,
    ) {
        Await::Serving => {}
        Await::StillPrevious => {
            let served = previous_release.map_or_else(
                || "no release".to_string(),
                |release| format!("release {release}"),
            );
            return pending(
                newsroom,
                &intent.kind,
                format!("the site still serves {served}"),
            );
        }
        Await::Other(served) => {
            return block(
                newsroom,
                &intent.kind,
                format!(
                    "the site serves {served}, neither {} nor the previous release",
                    release.id
                ),
            );
        }
        Await::Unreachable(problem) => {
            return pending(
                newsroom,
                &intent.kind,
                format!("the site cannot be read: {problem}"),
            );
        }
    }
    verify(
        newsroom,
        config,
        publisher,
        &intent,
        released,
        &pages_commit,
        prior,
    )
}

/// A recorded commit the clone still holds.
fn recorded(paper: &Paper, commit: Option<&String>) -> Result<Option<String>> {
    match commit {
        Some(commit) if paper.has_commit(commit)? => Ok(Some(commit.clone())),
        _ => Ok(None),
    }
}

/// Why a commit the delivery is about to push cannot be Gazette's, if it
/// does not verify against Gazette's key.
fn unverified(paper: &Paper, what: &str, commit: &str) -> Option<String> {
    paper
        .verify(commit)
        .err()
        .map(|error| format!("the {what} commit {commit} does not verify as Gazette's: {error}"))
}

fn files(paper: &Paper, commit: Option<&str>) -> Result<Tree> {
    commit.map_or_else(|| Ok(Tree::new()), |commit| paper.files(commit))
}

/// The notice's first sentence, on one line.
fn first_sentence(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = text
        .char_indices()
        .find(|(index, mark)| {
            matches!(mark, '.' | '!' | '?') && text[index + mark.len_utf8()..].starts_with(' ')
        })
        .map_or(text.len(), |(index, mark)| index + mark.len_utf8());
    text[..end].to_string()
}

/// The release commit's message: the edition it publishes, each correction
/// it carries, the works revision that built it and its size.
fn release_message(
    prepared: &Prepared,
    release: &Release,
    steps: &Steps,
    edition_commit: &str,
) -> String {
    let mut message = format!(
        "Release the edition of {}\n\nEdition: {edition_commit}\n",
        prepared.edition.date
    );
    for correction in &prepared.edition.corrections {
        message.push_str(&format!(
            "Correction: {}\n",
            steps.corrections[&correction.notice_id]
        ));
    }
    message.push_str(&format!(
        "Works: {}\nSize: {} bytes\n",
        crate::works_revision(),
        release.manifest.size_bytes
    ));
    message
}

fn moved(branch: &str, tip: Option<String>, expected: Option<&str>) -> String {
    format!(
        "{branch} is at {}, not {}; the record moved outside the works",
        tip.as_deref().unwrap_or("no commit"),
        expected.unwrap_or("no commit")
    )
}

/// Why a push git rejected blocks the delivery; only the fast-forward
/// refusals say the node's branch moved.
fn rejected(branch: &str, commit: &str, reason: &str) -> String {
    let refused = format!("the node refused {branch} at {commit} ({reason})");
    if matches!(reason, "non-fast-forward" | "fetch first") {
        format!("{refused}; the node's {branch} moved away from the record's")
    } else {
        refused
    }
}

/// Reads the release back and, once every file matches, records the receipt.
fn verify(
    newsroom: &mut Newsroom,
    config: &Config,
    publisher: &Publisher,
    intent: &Intent,
    released: &Released,
    pages_commit: &str,
    prior: DeliveryStatus,
) -> Result<DeliveryResult> {
    let kind = &intent.kind;
    let release = released.release;
    match readback::readback(&publisher.client, &config.public_base_url, release) {
        Readback::Verified(verified_at) => finish(
            newsroom,
            &Receipt {
                action: intent.action.clone(),
                kind: kind.clone(),
                release_id: Some(release.id.clone()),
                manifest_sha256: Some(release.manifest_sha256()),
                verified_at,
                intent: intent_ref(&intent.action)?,
                main_commit: released.main_commit.to_string(),
                pages_commit: Some(pages_commit.to_string()),
                public: released.public.clone(),
            },
        ),
        Readback::Mismatch(reason) => block(newsroom, kind, reason),
        Readback::Unverifiable(reason)
            if matches!(prior, DeliveryStatus::Uncertain | DeliveryStatus::Blocked) =>
        {
            block(
                newsroom,
                kind,
                format!("the site remains unverifiable: {reason}"),
            )
        }
        Readback::Unverifiable(reason) => {
            mark(newsroom, kind, DeliveryStatus::Uncertain, &reason)?;
            Ok(DeliveryResult::Uncertain(reason))
        }
    }
}

/// Pushes a completed branch and records its success in the intent.
fn push(
    newsroom: &mut Newsroom,
    paper: &Paper,
    intent: &mut Intent,
    branch: &str,
    commit: &str,
) -> Result<Option<DeliveryResult>> {
    if intent.steps.pushed.contains(branch) {
        return Ok(None);
    }
    let tip = paper.tip(branch)?;
    if tip.as_deref() != Some(commit) {
        return block(newsroom, &intent.kind, moved(branch, tip, Some(commit))).map(Some);
    }
    match paper.push(branch) {
        Ok(Push::Pushed) => {}
        Ok(Push::Rejected(reason)) => {
            return block(newsroom, &intent.kind, rejected(branch, commit, &reason)).map(Some);
        }
        Err(error) => return pending(newsroom, &intent.kind, error.to_string()).map(Some),
    }
    intent.steps.pushed.insert(branch.to_string());
    newsroom
        .store()
        .replace_json(&intent_ref(&intent.action)?, intent)?;
    Ok(None)
}

/// Records the receipt and settles the delivery it names.
fn finish(newsroom: &mut Newsroom, receipt: &Receipt) -> Result<DeliveryResult> {
    let reference = Ref::new(format!("publications/{}/receipt.json", receipt.action))?;
    if !newsroom.store().exists(&reference)? {
        newsroom.store().write_json_once(&reference, receipt)?;
    }
    newsroom.update(|record| {
        if let Some(delivery) = delivery(record, &receipt.kind).as_mut() {
            delivery.status = DeliveryStatus::Delivered;
            delivery.receipt = Some(reference.clone());
            delivery.reason = None;
        }
        if matches!(receipt.kind, Kind::Edition { .. }) {
            record.last_receipt = Some(reference.clone());
        }
    })?;
    receipted(newsroom.store(), &reference).map(DeliveryResult::Delivered)
}

fn pending(newsroom: &mut Newsroom, kind: &Kind, reason: String) -> Result<DeliveryResult> {
    mark(newsroom, kind, DeliveryStatus::Pending, &reason)?;
    Ok(DeliveryResult::Pending(reason))
}

fn block(newsroom: &mut Newsroom, kind: &Kind, reason: String) -> Result<DeliveryResult> {
    mark(newsroom, kind, DeliveryStatus::Blocked, &reason)?;
    Ok(DeliveryResult::Blocked(reason))
}

fn mark(newsroom: &mut Newsroom, kind: &Kind, status: DeliveryStatus, reason: &str) -> Result<()> {
    newsroom.update(|record| {
        if let Some(delivery) = delivery(record, kind).as_mut() {
            delivery.status = status;
            delivery.reason = Some(reason.to_string());
        }
    })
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
        .chain(edition.long_view.iter())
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

fn receipted(store: &Store, receipt_ref: &Ref) -> Result<Receipted> {
    let receipt: Receipt = store.read_json(receipt_ref)?;
    if matches!(receipt.kind, Kind::Memo { .. }) && receipt.release_id.is_none() {
        return Ok(Receipted {
            receipt: receipt_ref.clone(),
            release: String::new(),
            page: String::new(),
            printed: Printed::default(),
        });
    }
    let release = receipted_release(store, receipt_ref)?;
    let (page, printed) = match receipt.kind {
        Kind::Edition { .. } => (release.page().to_string(), printed(store, &receipt)),
        Kind::Memo { date } => (crate::render::notebook::memo_path(date), Printed::default()),
    };
    Ok(Receipted {
        receipt: receipt_ref.clone(),
        release: release.id.clone(),
        page,
        printed,
    })
}

/// What the delivery a receipt names printed of the copy desk's work, as its
/// intent holds it. A receipt or an intent that cannot be read gives nothing
/// and a sentence.
pub fn printed_by(store: &Store, receipt: &Ref) -> Printed {
    match store.read_json::<Receipt>(receipt) {
        Ok(receipt) => printed(store, &receipt),
        Err(error) => Printed {
            unprinted: vec![format!(
                "the delivery's receipt cannot be read for what it printed: {error}"
            )],
            ..Printed::default()
        },
    }
}

/// What a delivered edition printed of the copy desk's work, as its intent
/// holds it. An intent that cannot be read gives nothing and a sentence.
fn printed(store: &Store, receipt: &Receipt) -> Printed {
    match store.read_json::<Intent>(&receipt.intent) {
        Ok(intent) => intent.printed.unwrap_or_default(),
        Err(error) => Printed {
            unprinted: vec![format!(
                "the delivery's intent cannot be read for what it printed: {error}"
            )],
            ..Printed::default()
        },
    }
}

/// The release a receipt verified, checked against the receipt.
pub(crate) fn receipted_release(store: &Store, receipt_ref: &Ref) -> Result<Release> {
    let receipt: Receipt = store.read_json(receipt_ref)?;
    check_release(
        load_release(store, &receipt.action)?,
        receipt_ref,
        receipt.release_id.as_deref(),
        receipt.manifest_sha256.as_deref(),
    )
}

pub(crate) fn check_release(
    release: Option<Release>,
    receipt_ref: &Ref,
    release_id: Option<&str>,
    manifest_sha256: Option<&str>,
) -> Result<Release> {
    let release =
        release.ok_or_else(|| Error::new(format!("the release of {receipt_ref} is missing")))?;
    if release_id != Some(release.id.as_str())
        || manifest_sha256 != Some(release.manifest_sha256().as_str())
    {
        return Err(Error::new(format!(
            "{receipt_ref} disagrees with its local release"
        )));
    }
    Ok(release)
}

fn release_dir(store: &Store, action: &str) -> Result<PathBuf> {
    Ok(store.path(&Ref::new(format!("publications/{action}/release"))?))
}

pub(crate) fn load_release(store: &Store, action: &str) -> Result<Option<Release>> {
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

/// An edition delivered into a store with no press: its intent, a release
/// holding its front page alone and the receipt that verified it.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// The intent of a hypothetical delivery of the edition of November 28,
    /// 2026, holding `printed`.
    pub(crate) fn intent(printed: Option<Printed>) -> Intent {
        Intent {
            action: "edition-2026-11-28-hypothetical".into(),
            kind: Kind::Edition {
                date: "2026-11-28".parse().unwrap(),
            },
            selection: Pair {
                reference: Ref::new("publications/candidates/edition-2026-11-28/edition.json")
                    .unwrap(),
                sha256: "0".repeat(64),
            },
            corrections: vec![],
            parent: None,
            pages_parent: None,
            target: Target {
                public_base_url: "https://gazette.example".into(),
                remote: "rad://hypothetical".into(),
            },
            steps: Steps::default(),
            printed,
        }
    }

    /// Writes the delivery whose intent holds `printed` and returns its
    /// receipt.
    pub(crate) fn delivered(store: &Store, printed: Option<Printed>) -> Ref {
        let intent = intent(printed);
        let action = intent.action.clone();
        let intent_ref = intent_ref(&action).unwrap();
        store.write_json_once(&intent_ref, &intent).unwrap();
        let page = "editions/2026-11-28/index.html";
        let front = b"<html>The edition of November 28, 2026</html>".to_vec();
        let manifest = release::Manifest {
            release_id: "release-2026-11-28-hypothetical".into(),
            article: page.into(),
            edition: Some("2026-11-28".into()),
            files: BTreeMap::from([(page.to_string(), crate::json::sha256_hex(&front))]),
            size_bytes: 0,
            previous_release: None,
        };
        let manifest_bytes = crate::json::to_bytes(&manifest);
        let dir = format!("publications/{action}/release");
        store
            .write_once(&Ref::new(format!("{dir}/{page}")).unwrap(), &front)
            .unwrap();
        store
            .write_once(
                &Ref::new(format!("{dir}/release.json")).unwrap(),
                &manifest_bytes,
            )
            .unwrap();
        let receipt = Ref::new(format!("publications/{action}/receipt.json")).unwrap();
        store
            .write_json_once(
                &receipt,
                &Receipt {
                    action,
                    kind: intent.kind,
                    release_id: Some(manifest.release_id),
                    manifest_sha256: Some(crate::json::sha256_hex(&manifest_bytes)),
                    verified_at: OffsetDateTime::UNIX_EPOCH,
                    intent: intent_ref,
                    main_commit: String::new(),
                    pages_commit: None,
                    public: Public {
                        article_url: String::new(),
                        edition_url: None,
                        manifest_url: String::new(),
                        source_urls: vec![],
                    },
                },
            )
            .unwrap();
        receipt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fast_forward_refusal_says_the_nodes_branch_moved() {
        for reason in ["non-fast-forward", "fetch first"] {
            assert!(rejected("pages", "abc", reason).ends_with("moved away from the record's"));
        }
        assert_eq!(
            rejected("pages", "abc", "needs force"),
            "the node refused pages at abc (needs force)"
        );
    }

    #[test]
    fn a_correction_the_press_prints_no_marks_for_removes_the_marks_beside_the_corrected_article() {
        use crate::paper::export::testing::*;
        let newsroom = Newsroom::new();
        let lead = newsroom.placed("2026-11-20", "lead-story");
        let edition = newsroom.edition("2026-11-20", lead, vec![]);
        let story = &edition.lead.story;
        let parent = export::edition_files(&material(
            &newsroom.store,
            &edition,
            printed(&[(story, marks("the first words"), None)]),
        ))
        .unwrap();
        let folder = "editions/2026-11-20/lead-story";
        let live = format!("{folder}/marks.json");
        assert!(parent.contains_key(&live));
        let corrected = newsroom.corrected(story, "2026-11-28");
        let tree = correction_tree(
            &newsroom.store,
            &coverage(&edition.lead, false),
            &corrected,
            &"2026-11-28".parse().unwrap(),
            Some(b"findings"),
            &Printed::default(),
            parent.clone(),
        )
        .unwrap();
        assert!(!tree.contains_key(&live), "{:?}", tree.keys());
        // The marks first published stay beside the article first published.
        assert_eq!(
            tree[&format!("{folder}/corrections/2026-11-28/marks.json")],
            parent[&live]
        );
        assert_eq!(
            tree[&format!("{folder}/article.json")],
            newsroom.store.read(&corrected.article).unwrap()
        );
    }

    #[test]
    fn a_correction_commit_names_the_notices_first_sentence_on_one_line() {
        assert_eq!(
            first_sentence("The page misnamed\nthe host. It is the seed."),
            "The page misnamed the host."
        );
        assert_eq!(
            first_sentence("Version 1.2 was wrong!"),
            "Version 1.2 was wrong!"
        );
        assert_eq!(first_sentence("No full stop"), "No full stop");
    }

    use testing::intent;

    #[test]
    fn an_intent_records_what_the_press_settled_and_one_without_it_reads_as_before() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let settled = Printed {
            articles: BTreeMap::from([(
                "2026-11-28-a-story".parse().unwrap(),
                crate::copy_desk::PrintedArticle {
                    marks: crate::marks::ArticleMarks {
                        links: vec![crate::marks::Link {
                            words: "Cupel".into(),
                            address: "https://example.org/cupel".into(),
                            occurrence: None,
                        }],
                    },
                    copy_desk: None,
                },
            )]),
            dead: BTreeSet::from(["https://example.org/gone".to_string()]),
            statistics: Some("https://gazette.example/stats.json".into()),
            report: None,
            unprinted: vec!["the site capture cannot be read".into()],
        };
        let with = intent(Some(settled.clone()));
        let bytes = crate::json::to_bytes(&with);
        assert_eq!(serde_json::from_slice::<Intent>(&bytes).unwrap(), with);
        let reference = Ref::new("publications/with/intent.json").unwrap();
        store.write_once(&reference, &bytes).unwrap();
        let receipt = |intent: Ref| Receipt {
            action: "edition-2026-11-28-hypothetical".into(),
            kind: Kind::Edition {
                date: "2026-11-28".parse().unwrap(),
            },
            release_id: None,
            manifest_sha256: None,
            verified_at: OffsetDateTime::UNIX_EPOCH,
            intent,
            main_commit: String::new(),
            pages_commit: None,
            public: Public {
                article_url: String::new(),
                edition_url: None,
                manifest_url: String::new(),
                source_urls: vec![],
            },
        };
        assert_eq!(printed(&store, &receipt(reference)), settled);

        // An intent written before this build: the same bytes read and
        // write back, and it prints nothing of the copy desk's.
        let before = crate::json::to_bytes(&intent(None));
        assert!(!String::from_utf8_lossy(&before).contains("printed"));
        let read: Intent = serde_json::from_slice(&before).unwrap();
        assert_eq!(read.printed, None);
        assert_eq!(crate::json::to_bytes(&read), before);
        let reference = Ref::new("publications/before/intent.json").unwrap();
        store.write_once(&reference, &before).unwrap();
        assert_eq!(printed(&store, &receipt(reference)), Printed::default());

        // The delivery's intent gone: nothing printed, and a sentence.
        let gone = printed(
            &store,
            &receipt(Ref::new("publications/gone/intent.json").unwrap()),
        );
        assert!(gone.articles.is_empty());
        assert_eq!(gone.unprinted.len(), 1);
    }
}
