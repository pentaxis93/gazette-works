//! Newsroom-relative references, write-once artifacts and atomic replacement.
//!
//! A write-once artifact is created through a synced temporary file and a hard
//! link, so its name appears only with its complete bytes. A mutable file (the
//! record, coverage, the beat) is replaced through a synced temporary file and a
//! rename. Every path is walked component by component; a symlink anywhere on
//! the way is refused.

use crate::error::{Context, Error, Result};
use crate::json;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ref(String);

impl Ref {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        let canonical = !value.is_empty()
            && !value.contains('\0')
            && value
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if canonical {
            Ok(Self(value))
        } else {
            Err(Error::new(format!(
                "{value:?} is not a canonical newsroom-relative path"
            )))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn join(&self, tail: &str) -> Result<Self> {
        Self::new(format!("{}/{tail}", self.0))
    }

    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }
}

impl TryFrom<String> for Ref {
    type Error = String;
    fn try_from(value: String) -> std::result::Result<Self, String> {
        Self::new(value).map_err(|error| error.to_string())
    }
}

impl From<Ref> for String {
    fn from(value: Ref) -> String {
        value.0
    }
}

impl std::fmt::Display for Ref {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self, reference: &Ref) -> PathBuf {
        self.root.join(&reference.0)
    }

    /// The reference naming a path inside the newsroom.
    pub fn reference(&self, path: &Path) -> Result<Ref> {
        let relative = path
            .strip_prefix(&self.root)
            .map_err(|_| Error::new(format!("{} is outside the newsroom", path.display())))?;
        let text = relative
            .to_str()
            .ok_or_else(|| Error::new(format!("{} is not a UTF-8 path", path.display())))?;
        Ref::new(text)
    }

    pub fn write_once(&self, reference: &Ref, bytes: &[u8]) -> Result<()> {
        let parent = self
            .parent(reference, true)?
            .expect("created parents exist");
        let target = parent.join(reference.file_name());
        let collision = || Error::new(format!("{reference} already holds different bytes"));
        if let Some(existing) = existing_file(&target, reference)? {
            return if existing == bytes {
                sync_directory(&parent)
            } else {
                Err(collision())
            };
        }
        let mut temporary = tempfile::NamedTempFile::new_in(&parent)
            .context(|| format!("cannot stage {reference}"))?;
        temporary
            .write_all(bytes)
            .context(|| format!("cannot write {reference}"))?;
        temporary
            .as_file()
            .sync_all()
            .context(|| format!("cannot sync {reference}"))?;
        match fs::hard_link(temporary.path(), &target) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if existing_file(&target, reference)?.as_deref() != Some(bytes) {
                    return Err(collision());
                }
            }
            Err(error) => return Err(Error::new(format!("cannot create {reference}: {error}"))),
        }
        drop(temporary);
        sync_directory(&parent)
    }

    pub fn write_json_once<T: Serialize>(&self, reference: &Ref, value: &T) -> Result<()> {
        self.write_once(reference, &json::to_bytes(value))
    }

    pub fn replace(&self, reference: &Ref, bytes: &[u8]) -> Result<()> {
        let parent = self
            .parent(reference, true)?
            .expect("created parents exist");
        let target = parent.join(reference.file_name());
        if fs::symlink_metadata(&target).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(format!("{reference} is a symlink")));
        }
        let mut temporary = tempfile::NamedTempFile::new_in(&parent)
            .context(|| format!("cannot stage {reference}"))?;
        temporary
            .write_all(bytes)
            .context(|| format!("cannot write {reference}"))?;
        temporary
            .as_file()
            .sync_all()
            .context(|| format!("cannot sync {reference}"))?;
        temporary
            .persist(&target)
            .map_err(|error| Error::new(format!("cannot replace {reference}: {}", error.error)))?;
        sync_directory(&parent)
    }

    pub fn replace_json<T: Serialize>(&self, reference: &Ref, value: &T) -> Result<()> {
        self.replace(reference, &json::to_bytes(value))
    }

    pub fn read(&self, reference: &Ref) -> Result<Vec<u8>> {
        self.read_if_present(reference)?
            .ok_or_else(|| Error::new(format!("{reference} is missing")))
    }

    /// Reads a regular artifact, returning `None` only when its path is absent.
    pub(crate) fn read_if_present(&self, reference: &Ref) -> Result<Option<Vec<u8>>> {
        let Some(parent) = self.parent(reference, false)? else {
            return Ok(None);
        };
        existing_file(&parent.join(reference.file_name()), reference)
    }

    pub fn read_json<T: DeserializeOwned>(&self, reference: &Ref) -> Result<T> {
        json::parse(&self.read(reference)?, reference.as_str()).map_err(Error::new)
    }

    pub fn exists(&self, reference: &Ref) -> Result<bool> {
        let Some(parent) = self.parent(reference, false)? else {
            return Ok(false);
        };
        match fs::symlink_metadata(parent.join(reference.file_name())) {
            Ok(meta) if meta.file_type().is_symlink() => {
                Err(Error::new(format!("{reference} is a symlink")))
            }
            Ok(meta) => Ok(meta.is_file()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(Error::new(format!("cannot inspect {reference}: {error}"))),
        }
    }

    /// Names of the regular files directly inside `directory`, sorted.
    pub fn list(&self, directory: &Ref) -> Result<Vec<String>> {
        let Some(parent) = self.parent(&directory.join("_")?, false)? else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for entry in fs::read_dir(&parent).context(|| format!("cannot list {directory}"))? {
            let entry = entry.context(|| format!("cannot list {directory}"))?;
            let is_file = entry
                .file_type()
                .context(|| format!("cannot inspect {}", entry.path().display()))?
                .is_file();
            if let (true, Ok(name)) = (is_file, entry.file_name().into_string()) {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    /// Walks to `reference`'s parent directory, refusing symlinks. With
    /// `create`, missing directories are made; without it, a missing one
    /// yields `None`.
    fn parent(&self, reference: &Ref, create: bool) -> Result<Option<PathBuf>> {
        let mut current = self.root.clone();
        let parts: Vec<&str> = reference.0.split('/').collect();
        for part in &parts[..parts.len() - 1] {
            current.push(part);
            match fs::symlink_metadata(&current) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(Error::new(format!("{reference} passes through a symlink")));
                }
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => {
                    return Err(Error::new(format!("{reference} passes through a file")));
                }
                Err(error) if error.kind() == ErrorKind::NotFound && create => {
                    fs::create_dir(&current)
                        .context(|| format!("cannot create {}", current.display()))?;
                }
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) => {
                    return Err(Error::new(format!(
                        "cannot inspect {}: {error}",
                        current.display()
                    )));
                }
            }
        }
        Ok(Some(current))
    }
}

fn existing_file(target: &Path, reference: &Ref) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(target) {
        Ok(meta) if meta.file_type().is_symlink() || !meta.is_file() => {
            Err(Error::new(format!("{reference} is not a regular file")))
        }
        Ok(_) => fs::read(target)
            .map(Some)
            .context(|| format!("cannot read {reference}")),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::new(format!("cannot inspect {reference}: {error}"))),
    }
}

/// Makes a directory's entries durable.
pub fn sync_directory(path: &Path) -> Result<()> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .context(|| format!("cannot sync {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    #[test]
    fn references_are_canonical_relative_paths() {
        for good in [
            "a",
            "evidence/held/abc",
            "days/2026-10-15/tasks/writer-briefs-1",
        ] {
            assert!(Ref::new(good).is_ok(), "{good}");
        }
        for bad in ["", "/a", "a/", "a//b", "a/./b", "../a", "a/..", "a\0b"] {
            assert!(Ref::new(bad).is_err(), "{bad:?}");
        }
        assert_eq!(r("a/b").join("c.json").unwrap(), r("a/b/c.json"));
        assert_eq!(r("a/b/c.json").file_name(), "c.json");
    }

    #[test]
    fn a_write_once_artifact_appears_with_its_bytes_and_never_changes() {
        let (_dir, store) = store();
        let artifact = r("evidence/held/one");
        store.write_once(&artifact, b"first").unwrap();
        assert_eq!(store.read(&artifact).unwrap(), b"first");
        store.write_once(&artifact, b"first").unwrap();
        let error = store
            .write_once(&artifact, b"second")
            .unwrap_err()
            .to_string();
        assert!(error.contains("evidence/held/one"), "{error}");
        assert_eq!(store.read(&artifact).unwrap(), b"first");
        assert_eq!(store.list(&r("evidence/held")).unwrap(), ["one"]);
    }

    #[test]
    fn a_symlink_on_the_way_is_refused() {
        let (dir, store) = store();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join("evidence")).unwrap();
        assert!(store.write_once(&r("evidence/x"), b"x").is_err());
        assert!(store.read(&r("evidence/x")).is_err());
        assert!(!elsewhere.path().join("x").exists());
    }

    #[test]
    fn replacement_is_atomic_and_leaves_no_temporary_files() {
        let (dir, store) = store();
        let record = r("record.json");
        store
            .replace_json(&record, &serde_json::json!({"n": 1}))
            .unwrap();
        store
            .replace_json(&record, &serde_json::json!({"n": 2}))
            .unwrap();
        let value: serde_json::Value = store.read_json(&record).unwrap();
        assert_eq!(value["n"], 2);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["record.json"]);
    }

    #[test]
    fn exists_and_reference_describe_newsroom_paths() {
        let (dir, store) = store();
        assert!(!store.exists(&r("days/x.json")).unwrap());
        store.write_once(&r("days/x.json"), b"{}\n").unwrap();
        assert!(store.exists(&r("days/x.json")).unwrap());
        assert_eq!(
            store.reference(&dir.path().join("days/x.json")).unwrap(),
            r("days/x.json")
        );
        assert!(store.reference(Path::new("/elsewhere")).is_err());
    }
}
