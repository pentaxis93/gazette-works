//! Founding, the format marker, the lock and the one handle that writes the record.

use crate::config::Config;
use crate::craft::{self, Craft};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::json;
use crate::record::{ActiveDay, Record};
use crate::store::{Ref, Store, sync_directory};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::Path;

pub const FORMAT: &str = "gazette-newsroom/2";
/// The directories a new newsroom starts with. Unless the configuration
/// names a checkout of the craft, the craft repository is founded beside
/// them; `notebook.md` and `statistics/` appear when first written.
pub const LAYOUT: [&str; 6] = [
    "baselines",
    "sources",
    "evidence",
    "publications",
    "corrections",
    "days",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    format: String,
}

/// A locked newsroom. Only this handle writes `record.json`.
pub struct Newsroom {
    store: Store,
    record: Record,
    _lock: File,
}

impl Newsroom {
    /// Opens the configured newsroom, founding it first at a missing path or
    /// an empty directory. A newsroom founded with a configured checkout of
    /// the craft requires that checkout and writes no craft of its own.
    pub fn open_or_found(config: &Config) -> Result<Self> {
        if vacant(&config.newsroom)? {
            check_seed(config)?;
            let checkout = Craft::open(config, &config.newsroom)?.is_checkout();
            found(&config.newsroom, !checkout)?;
        }
        Self::open(&config.newsroom)
    }

    pub fn open(path: &Path) -> Result<Self> {
        require_marker(path)?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(path.join(".gazette.lock"))
            .context(|| format!("cannot open the lock in {}", path.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(Error::new(
                    "an in-flight Gazette command holds the newsroom lock",
                ));
            }
            Err(TryLockError::Error(error)) => {
                return Err(Error::new(format!(
                    "cannot lock {}: {error}",
                    path.display()
                )));
            }
        }
        let store = Store::new(path);
        let record = read_record_file(&store)?;
        Ok(Self {
            store,
            record,
            _lock: lock,
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn root(&self) -> &Path {
        self.store.root()
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    /// Replaces `record.json` through a synced temporary file.
    pub fn save(&mut self, record: Record) -> Result<()> {
        self.store
            .replace_json(&Ref::new("record.json")?, &record)?;
        self.record = record;
        Ok(())
    }

    pub fn update(&mut self, change: impl FnOnce(&mut Record)) -> Result<()> {
        let mut record = self.record.clone();
        change(&mut record);
        self.save(record)
    }

    pub fn active(&self) -> Result<&ActiveDay> {
        self.record
            .day
            .as_ref()
            .ok_or_else(|| Error::new("no day is active"))
    }
}

/// Reads a newsroom's record without taking its lock.
pub fn read_record(path: &Path) -> Result<Record> {
    require_marker(path)?;
    read_record_file(&Store::new(path))
}

/// Confirms that the seed reports the configured node ID.
pub fn check_seed(config: &Config) -> Result<()> {
    #[derive(Deserialize)]
    struct Node {
        id: String,
    }
    let url = format!("{}/api/v1/node", config.seed_url);
    let fetched = http::get(&http::client()?, &url).map_err(|problem| {
        Error::new(format!("cannot verify the seed node at {url}: {problem}"))
    })?;
    let node: Node = (fetched.status == 200)
        .then(|| serde_json::from_slice(&fetched.body).ok())
        .flatten()
        .ok_or_else(|| Error::new(format!("{url} did not describe a seed node")))?;
    if node.id != config.node_id {
        return Err(Error::new(format!(
            "the seed at {} is node {}, not the configured {}",
            config.seed_url, node.id, config.node_id
        )));
    }
    Ok(())
}

fn read_record_file(store: &Store) -> Result<Record> {
    let bytes = store.read(&Ref::new("record.json")?)?;
    json::parse(&bytes, "record.json")
        .map_err(|problem| Error::new(format!("newsroom {}: {problem}", store.root().display())))
}

/// Whether `path` is missing or an empty directory, where a newsroom is founded.
pub(crate) fn vacant(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(Error::new(format!(
            "cannot inspect {}: {error}",
            path.display()
        ))),
        Ok(meta) if meta.is_dir() => Ok(fs::read_dir(path)
            .context(|| format!("cannot read {}", path.display()))?
            .next()
            .is_none()),
        Ok(_) => Ok(false),
    }
}

/// Refuses a directory without this Gazette's format marker, naming the
/// format a newsroom of another format keeps.
fn require_marker(path: &Path) -> Result<()> {
    let refuse = || {
        Error::new(format!(
            "{} is not a Gazette newsroom ({FORMAT}); configure a new newsroom path",
            path.display()
        ))
    };
    let bytes = Store::new(path)
        .read(&Ref::new("newsroom.json")?)
        .map_err(|_| refuse())?;
    let marker: Marker = serde_json::from_slice(&bytes).map_err(|_| refuse())?;
    if marker.format != FORMAT {
        return Err(Error::new(format!(
            "{} is a {} newsroom; this Gazette keeps {FORMAT}; start a new newsroom at another path and keep this one intact",
            path.display(),
            marker.format
        )));
    }
    Ok(())
}

fn found(target: &Path, seed: bool) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| Error::new("the newsroom path has no parent directory"))?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::new("the newsroom path does not end in a UTF-8 name"))?;
    fs::create_dir_all(parent).context(|| format!("cannot create {}", parent.display()))?;
    let lock = File::create(parent.join(format!(".{name}.gazette-founding.lock")))
        .context(|| "cannot create the founding lock".to_string())?;
    if lock.try_lock().is_err() {
        return Err(Error::new(
            "another Gazette command is founding this newsroom",
        ));
    }
    if !vacant(target)? {
        return Ok(());
    }
    let staging = parent.join(format!(".{name}.gazette-founding"));
    if fs::symlink_metadata(&staging).is_ok() {
        fs::remove_dir_all(&staging).context(|| format!("cannot clear {}", staging.display()))?;
    }
    fs::create_dir(&staging).context(|| format!("cannot create {}", staging.display()))?;
    if let Err(error) = build(&staging, seed) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    fs::rename(&staging, target)
        .context(|| format!("cannot move the new newsroom to {}", target.display()))?;
    sync_directory(parent)
}

/// Lays out a new newsroom in `staging`, seeding its own craft repository
/// when `seed` is set.
fn build(staging: &Path, seed: bool) -> Result<()> {
    for directory in LAYOUT {
        fs::create_dir(staging.join(directory)).context(|| format!("cannot create {directory}"))?;
    }
    if seed {
        fs::create_dir(staging.join("craft")).context(|| "cannot create craft".to_string())?;
        craft::seed(&staging.join("craft"))?;
    }
    let store = Store::new(staging);
    store.replace_json(
        &Ref::new("coverage.json")?,
        &serde_json::json!({"stories": []}),
    )?;
    store.replace_json(&Ref::new("record.json")?, &Record::default())?;
    store.replace_json(
        &Ref::new("newsroom.json")?,
        &Marker {
            format: FORMAT.into(),
        },
    )?;
    sync_tree(staging)
}

fn sync_tree(path: &Path) -> Result<()> {
    for entry in fs::read_dir(path).context(|| format!("cannot read {}", path.display()))? {
        let entry = entry.context(|| format!("cannot read {}", path.display()))?;
        let kind = entry
            .file_type()
            .context(|| "cannot inspect a new file".to_string())?;
        if kind.is_dir() {
            sync_tree(&entry.path())?;
        } else if kind.is_file() {
            match File::open(entry.path()).and_then(|file| file.sync_all()) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(Error::new(format!(
                        "cannot sync {}: {error}",
                        entry.path().display()
                    )));
                }
            }
        }
    }
    sync_directory(path)
}
