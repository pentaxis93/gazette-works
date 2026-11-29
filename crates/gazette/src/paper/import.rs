//! Founds the paper's record from the editions the newsroom has delivered,
//! or empty for a newsroom that has published nothing.

use super::export::{self, Material};
use super::{Committed, Paper, Push, Tree};
use crate::bindings::Bindings;
use crate::config::Config;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::ids::EditionDate;
use crate::newsroom::Newsroom;
use crate::preflight;
use crate::publish::candidate::{self, Edition};
use crate::publish::release::Release;
use crate::publish::{self, Intent, Kind, PagesCommit, Pair, Public, Receipt, Steps, Target};
use crate::statistics;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const IMPORT_INTENT: &str = "publications/import/intent.json";
const FOUNDING: &str =
    "Found the record of the paper\n\nNo edition was published before the record.\n";

/// The fields that identify the verified release, including a release delivered
/// before the paper's record existed.
#[derive(Deserialize)]
struct DeliveredRelease {
    action: String,
    release_id: String,
    manifest_sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportIntent {
    /// The delivered editions the record begins with; none when the newsroom
    /// has published nothing and the import founds an empty record.
    editions: Option<Imported>,
    clone: PathBuf,
    works: String,
    steps: ImportSteps,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Imported {
    source: Ref,
    first: EditionDate,
    last: EditionDate,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportSteps {
    clone_created: bool,
    main: Option<String>,
    pages: Option<String>,
    /// The RID reported by Gazette's node.
    registered: Option<String>,
    rule_set: bool,
    pages_pushed: bool,
    receipt: Option<Ref>,
}

impl Imported {
    /// The imported editions as the import's commits name them.
    fn describe(&self) -> String {
        if self.first == self.last {
            format!("edition of {}", self.first)
        } else {
            format!("editions of {} to {}", self.first, self.last)
        }
    }
}

impl ImportIntent {
    fn save(&self, store: &Store) -> Result<()> {
        store.replace_json(&Ref::new(IMPORT_INTENT)?, self)
    }
}

struct Prepared {
    delivered: DeliveredRelease,
    edition: Edition,
    selection: Pair,
    release: Release,
    size_bytes: u64,
}

pub fn run(config: &Config) -> Result<u8> {
    let description = export::description()?;
    preflight::check(config, &Bindings::compiled()?)?;
    let mut newsroom = Newsroom::open_or_found(config)?;
    if newsroom.record().day.is_some() {
        return Err(Error::new("an active day must finish before the import"));
    }
    if newsroom.record().unresolved_delivery().is_some() {
        return Err(Error::new(
            "an unresolved delivery must finish before the import",
        ));
    }
    let store = newsroom.store().clone();
    let mut intent: ImportIntent = match store.read_if_present(&Ref::new(IMPORT_INTENT)?)? {
        Some(bytes) => crate::json::parse(&bytes, IMPORT_INTENT).map_err(Error::new)?,
        None => {
            let editions = published(&newsroom)?;
            require_vacant(&config.record)?;
            ImportIntent {
                editions,
                clone: config.record.clone(),
                works: crate::works_revision().into(),
                steps: ImportSteps::default(),
            }
        }
    };
    if intent.clone != config.record {
        return Err(Error::new(format!(
            "the import intent names clone {}, not the configured record.path {}",
            intent.clone.display(),
            config.record.display()
        )));
    }
    // A founding is complete once the pages rule is set, an import once its
    // receipt is written; editions delivered since then build on either.
    let complete = match &intent.editions {
        Some(_) => intent.steps.receipt.is_some(),
        None => intent.steps.rule_set,
    };
    if complete && let (Some(main), Some(rid)) = (&intent.steps.main, &intent.steps.registered) {
        println!("the record of the paper exists\nmain {main}\n{rid}");
        return Ok(0);
    }
    let (tree, prepared) = step("prepare record", || match &intent.editions {
        Some(editions) => {
            prepare(&store, editions, config).map(|(tree, prepared)| (tree, Some(prepared)))
        }
        None => Ok((founding_tree(&store, &config.public_base_url)?, None)),
    })?;
    step("record intent", || intent.save(&store))?;
    let paper = step("create clone", || {
        let paper = if intent.steps.clone_created || config.record.join(".git").exists() {
            Paper::open_clone_with(&config.record, config, Vec::new())?
        } else {
            Paper::create(config)?
        };
        intent.steps.clone_created = true;
        intent.save(&store)?;
        Ok(paper)
    })?;
    let message = match &intent.editions {
        Some(editions) => format!("Import the {} as published", editions.describe()),
        None => FOUNDING.into(),
    };
    let main = step("commit main", || {
        let main = commit(
            &paper,
            "main",
            intent.steps.main.as_deref(),
            &tree,
            &message,
        )?;
        intent.steps.main = Some(main.clone());
        intent.save(&store)?;
        Ok(main)
    })?;
    step("verify main", || paper.verify(&main))?;
    let pages = match (&prepared, &intent.editions) {
        (Some(prepared), Some(editions)) => {
            let message = format!(
                "Release the import of the {}\n\nEdition: {main}\nWorks: {}\nSize: {} bytes",
                editions.describe(),
                intent.works,
                prepared.size_bytes,
            );
            let pages = step("commit pages", || {
                let pages = commit(
                    &paper,
                    "pages",
                    intent.steps.pages.as_deref(),
                    &prepared.release.files,
                    &message,
                )?;
                intent.steps.pages = Some(pages.clone());
                intent.save(&store)?;
                Ok(pages)
            })?;
            step("verify pages", || paper.verify(&pages))?;
            Some(pages)
        }
        _ => None,
    };
    // A trial's repository stays private, so it is never announced.
    let visibility = if config.trial {
        "--private"
    } else {
        "--public"
    };
    let mut output = None;
    let rid = step("register repository", || {
        let rid = if let Some(rid) = &intent.steps.registered {
            paper.remote()?;
            rid.clone()
        } else {
            if !paper.text(&["remote"])?.lines().any(|name| name == "rad") {
                output = Some(rad(
                    config,
                    &[
                        "init",
                        "--name",
                        "gazette",
                        "--description",
                        &description,
                        "--default-branch",
                        "main",
                        visibility,
                        "--no-confirm",
                    ],
                )?);
            }
            let bytes = rad(config, &["inspect", "--rid"])?;
            let rid = String::from_utf8(bytes)
                .context(|| "rad inspect returned an unreadable RID".into())?;
            let rid = rid.trim();
            if !rid.starts_with("rad:") || rid.chars().any(char::is_whitespace) {
                return Err(Error::new("rad inspect must report one RID"));
            }
            rid.to_string()
        };
        intent.steps.registered = Some(rid.clone());
        intent.save(&store)?;
        Ok(rid)
    })?;
    step("set pages rule", || {
        if !intent.steps.rule_set {
            rad(
                config,
                &[
                    "id",
                    "update",
                    "--no-confirm",
                    "--title",
                    "Govern pages",
                    "--description",
                    "Allow the sole delegate to update pages.",
                    "--payload",
                    "xyz.radicle.project",
                    "rules",
                    r#"{"refs/heads/pages": {"allow": {"delegates": {"threshold": 1}}}}"#,
                ],
            )?;
            intent.steps.rule_set = true;
            intent.save(&store)?;
        }
        Ok(())
    })?;
    if let Some(prepared) = &prepared {
        step("push pages", || {
            if !intent.steps.pages_pushed {
                if let Push::Rejected(reason) = paper.push("pages")? {
                    return Err(Error::new(format!(
                        "the node refused pages ({reason}); the node's pages moved away from the record's"
                    )));
                }
                intent.steps.pages_pushed = true;
                intent.save(&store)?;
            }
            Ok(())
        })?;
        step("write receipt", || {
            finish(&mut newsroom, &mut intent, prepared, &paper, config)
        })?;
    }
    println!("main {main}");
    if let Some(pages) = pages {
        println!("pages {pages}");
    }
    if let Some(output) = output {
        print!("{}", String::from_utf8_lossy(&output));
    } else {
        println!("{rid}");
    }
    Ok(0)
}

/// The editions the newsroom has delivered, from its latest receipt and its
/// coverage; none when it has published nothing.
fn published(newsroom: &Newsroom) -> Result<Option<Imported>> {
    let coverage = Coverage::load(newsroom.store())?;
    let dates: BTreeSet<_> = coverage
        .stories
        .iter()
        .filter_map(|story| story.story_id.date())
        .collect();
    match (
        newsroom.record().last_receipt.clone(),
        dates.first(),
        dates.last(),
    ) {
        (None, None, _) => Ok(None),
        (Some(source), Some(&first), Some(&last)) => Ok(Some(Imported {
            source,
            first,
            last,
        })),
        (None, Some(_), _) => Err(Error::new(
            "the coverage names published stories but the newsroom holds no delivery receipt",
        )),
        (Some(_), _, _) => Err(Error::new(
            "the newsroom's delivery receipt names no published story in its coverage",
        )),
    }
}

/// The record of a newsroom that has published nothing: the README and the
/// statistics record as it stands, which holds at least its codebook.
fn founding_tree(store: &Store, public_base_url: &str) -> Result<Tree> {
    statistics::write_codebook(store)?;
    let mut tree = export::statistics_files(store)?;
    let (path, text) = export::readme_file(public_base_url, &tree)?;
    tree.insert(path, text);
    tree.extend(super::records::schema_files());
    Ok(tree)
}

fn require_vacant(path: &Path) -> Result<()> {
    if path.exists()
        && (!path.is_dir()
            || fs::read_dir(path)
                .context(|| format!("cannot read {}", path.display()))?
                .next()
                .transpose()
                .context(|| format!("cannot read {}", path.display()))?
                .is_some())
    {
        return Err(Error::new(format!(
            "{} is not empty; the import creates the clone",
            path.display()
        )));
    }
    Ok(())
}

fn prepare(store: &Store, intent: &Imported, config: &Config) -> Result<(Tree, Prepared)> {
    let delivered: DeliveredRelease = store.read_json(&intent.source)?;
    let release = publish::check_release(
        publish::load_release(store, &delivered.action)?,
        &intent.source,
        Some(&delivered.release_id),
        Some(&delivered.manifest_sha256),
    )?;
    if release.manifest.edition.as_deref() != Some(&intent.last.to_string()) {
        return Err(Error::new(
            "the verified release must carry the last imported edition",
        ));
    }
    let size_bytes = release
        .files
        .iter()
        .filter(|(path, _)| path.as_str() != "release.json")
        .map(|(_, bytes)| bytes.len() as u64)
        .sum();
    let memos = delivered_memos(store)?;
    let coverage = Coverage::load(store)?;
    let dates: BTreeSet<_> = coverage
        .stories
        .iter()
        .filter_map(|story| story.story_id.date())
        .filter(|date| *date >= intent.first && *date <= intent.last)
        .collect();
    if dates.first() != Some(&intent.first) || dates.last() != Some(&intent.last) {
        return Err(Error::new(
            "the delivered dates disagree with the import intent",
        ));
    }
    let mut tree = export::statistics_files(store)?;
    let mut selected = None;
    for date in dates {
        let reference = Ref::new(format!(
            "publications/candidates/edition-{date}/edition.json"
        ))?;
        let (edition, sha256) = candidate::load_edition(store, &reference)?;
        edition_tree(store, &coverage, &edition, &memos, &mut tree)?;
        selected = Some((edition, Pair { reference, sha256 }));
    }
    let (edition, selection) = selected.expect("the delivered dates include the last edition");
    let (path, text) = export::readme_file(&config.public_base_url, &tree)?;
    tree.insert(path, text);
    tree.extend(super::records::schema_files());
    Ok((
        tree,
        Prepared {
            delivered,
            edition,
            selection,
            release,
            size_bytes,
        },
    ))
}

fn commit(
    paper: &Paper,
    branch: &str,
    recorded: Option<&str>,
    tree: &Tree,
    message: &str,
) -> Result<String> {
    if let Some(recorded) = recorded
        && paper.tip(branch)?.as_deref() != Some(recorded)
    {
        return Err(Error::new(format!(
            "{branch} tip disagrees with the import intent"
        )));
    }
    match paper.commit(branch, None, tree, message)? {
        Committed::At(sha) => Ok(sha),
        Committed::Moved { .. } => Err(Error::new(format!(
            "{branch} tip disagrees with the import intent"
        ))),
    }
}

fn finish(
    newsroom: &mut Newsroom,
    journal: &mut ImportIntent,
    prepared: &Prepared,
    paper: &Paper,
    config: &Config,
) -> Result<()> {
    let store = newsroom.store().clone();
    let main = journal.steps.main.as_ref().expect("main is committed");
    let pages = journal.steps.pages.as_ref().expect("pages is committed");
    let action = &prepared.delivered.action;
    let intent_ref = Ref::new(format!("publications/{action}/import-intent.json"))?;
    let receipt_ref = Ref::new(format!("publications/{action}/import-receipt.json"))?;
    let kind = Kind::Edition {
        date: prepared.edition.date,
    };
    let corrections: Vec<_> = prepared
        .edition
        .corrections
        .iter()
        .map(|correction| correction.notice_id.clone())
        .collect();
    store.write_json_once(
        &intent_ref,
        &Intent {
            action: action.clone(),
            kind: kind.clone(),
            selection: prepared.selection.clone(),
            corrections: corrections.clone(),
            parent: None,
            pages_parent: None,
            target: Target {
                public_base_url: config.public_base_url.clone(),
                remote: paper.remote()?,
            },
            steps: Steps {
                corrections: corrections
                    .into_iter()
                    .map(|notice| (notice, main.clone()))
                    .collect(),
                main: Some(main.clone()),
                pages: Some(PagesCommit {
                    commit: pages.clone(),
                    release_id: prepared.release.id.clone(),
                    size_bytes: prepared.size_bytes,
                }),
                pushed: BTreeSet::from(["main".into(), "pages".into()]),
            },
            printed: None,
        },
    )?;
    if store.exists(&receipt_ref)? {
        let receipt: Receipt = store.read_json(&receipt_ref)?;
        if receipt.main_commit != *main
            || receipt.pages_commit.as_ref() != Some(pages)
            || receipt.intent != intent_ref
            || receipt.release_id.as_deref() != Some(&prepared.release.id)
            || receipt.manifest_sha256.as_deref() != Some(&prepared.delivered.manifest_sha256)
        {
            return Err(Error::new(
                "the import receipt disagrees with its recorded steps",
            ));
        }
    } else {
        store.write_json_once(
            &receipt_ref,
            &Receipt {
                action: action.clone(),
                kind,
                release_id: Some(prepared.release.id.clone()),
                manifest_sha256: Some(prepared.release.manifest_sha256()),
                verified_at: OffsetDateTime::now_utc(),
                intent: intent_ref,
                main_commit: main.clone(),
                pages_commit: Some(pages.clone()),
                public: Public {
                    article_url: format!("{}/{}", config.public_base_url, prepared.release.page()),
                    edition_url: Some(format!(
                        "{}/editions/{}/",
                        config.public_base_url, prepared.edition.date
                    )),
                    manifest_url: format!("{}/release.json", config.public_base_url),
                    source_urls: prepared.release.source_urls(),
                },
            },
        )?;
    }
    journal.steps.receipt = Some(receipt_ref.clone());
    journal.save(&store)?;
    newsroom.update(|record| record.last_receipt = Some(receipt_ref))
}

fn step<T>(name: &str, operation: impl FnOnce() -> Result<T>) -> Result<T> {
    operation().context(|| format!("import step {name} failed; rerun gazette import to resume"))
}

/// Adds an imported edition's files to `tree`, the record as the editions
/// before it leave it.
fn edition_tree(
    store: &Store,
    coverage: &Coverage,
    edition: &Edition,
    memos: &BTreeMap<EditionDate, Vec<u8>>,
    tree: &mut Tree,
) -> Result<()> {
    let tasks = store.root().join(format!("days/{}/tasks", edition.date));
    let mut interviews = BTreeMap::new();
    for placed in std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.long_view)
        .chain(&edition.stories)
    {
        if let Some(output) =
            latest_output(&tasks, &format!("reporter-{}-", placed.slug), "interviews")?
        {
            interviews.insert(placed.slug.clone(), vec![output]);
        }
    }
    tree.extend(export::edition_files(&Material {
        store,
        edition,
        interviews,
        imported: true,
        findings: BTreeMap::new(),
        edition_findings: None,
        notebooks: BTreeMap::new(),
        printed: Default::default(),
    })?);
    for correction in &edition.corrections {
        let files = export::correction_files(
            store,
            coverage,
            correction,
            &edition.date,
            None,
            tree,
            &Default::default(),
        )?;
        *tree = files.onto(std::mem::take(tree));
    }
    if let Some(bytes) = memos.get(&edition.date) {
        let text = std::str::from_utf8(bytes)
            .context(|| format!("the memo on {} must be UTF-8", edition.date))?;
        let (path, bytes) = export::memo_file(&edition.date, text);
        tree.insert(path, bytes);
    }
    Ok(())
}

/// Memo bytes selected by a delivered memo's intent and checked against its
/// hash.
fn delivered_memos(store: &Store) -> Result<BTreeMap<EditionDate, Vec<u8>>> {
    #[derive(Deserialize)]
    struct ReceiptKind {
        #[serde(default)]
        kind: Option<Kind>,
    }

    let publications = store.root().join("publications");
    let mut memos = BTreeMap::new();
    for entry in
        fs::read_dir(&publications).context(|| "cannot list retained publications".into())?
    {
        let entry = entry.context(|| "cannot read a retained publication".into())?;
        if !entry
            .file_type()
            .context(|| "cannot inspect a retained publication".into())?
            .is_dir()
        {
            continue;
        }
        let directory = store.reference(&entry.path())?;
        let reference = directory.join("receipt.json")?;
        let Some(bytes) = store.read_if_present(&reference)? else {
            continue;
        };
        let delivered: ReceiptKind =
            crate::json::parse(&bytes, reference.as_str()).map_err(Error::new)?;
        let Some(Kind::Memo { date }) = delivered.kind else {
            continue;
        };
        let receipt: Receipt =
            crate::json::parse(&bytes, reference.as_str()).map_err(Error::new)?;
        let intent: Intent = store.read_json(&receipt.intent)?;
        if receipt.intent != directory.join("intent.json")?
            || receipt.action != intent.action
            || receipt.kind != intent.kind
        {
            return Err(Error::new(format!(
                "the memo receipt on {date} disagrees with its intent"
            )));
        }
        let bytes = store.read(&intent.selection.reference)?;
        if crate::json::sha256_hex(&bytes) != intent.selection.sha256 {
            return Err(Error::new(format!(
                "the delivered memo on {date} no longer matches its recorded hash"
            )));
        }
        if memos.get(&date).is_some_and(|known| known != &bytes) {
            return Err(Error::new(format!(
                "there are conflicting delivered memos on {date}"
            )));
        }
        memos.insert(date, bytes);
    }
    Ok(memos)
}

/// The highest numbered round and attempt that retained the named material.
fn latest_output(tasks: &Path, prefix: &str, material: &str) -> Result<Option<PathBuf>> {
    let mut latest = None;
    for (round, task) in numbered_directories(tasks, prefix)? {
        for (attempt, path) in numbered_directories(&task, "attempt-")? {
            let output = path.join("output");
            if output.join(material).exists()
                && latest
                    .as_ref()
                    .is_none_or(|(number, _)| (round, attempt) > *number)
            {
                latest = Some(((round, attempt), output));
            }
        }
    }
    Ok(latest.map(|(_, output)| output))
}

fn numbered_directories(directory: &Path, prefix: &str) -> Result<Vec<(u32, PathBuf)>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(Error::new(format!(
                "cannot read {}: {error}",
                directory.display()
            )));
        }
    };
    let mut directories = Vec::new();
    for entry in entries {
        let entry = entry.context(|| format!("cannot read {}", directory.display()))?;
        if entry
            .file_type()
            .context(|| format!("cannot inspect {}", entry.path().display()))?
            .is_dir()
            && let Some(number) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(prefix))
                .and_then(|number| number.parse().ok())
        {
            directories.push((number, entry.path()));
        }
    }
    Ok(directories)
}

fn rad(config: &Config, args: &[&str]) -> Result<Vec<u8>> {
    let output = crate::git::rad()
        .args(args)
        .current_dir(&config.record)
        .env("RAD_HOME", &config.rad_home)
        .env("SSH_AUTH_SOCK", &config.agent)
        .output()
        .context(|| "rad cannot be started; install it on PATH".into())?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "rad {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}
