//! The statistics record: its files, and the codebook that defines every name
//! in them.

pub mod planning;
pub mod reading;
pub mod rows;

use crate::error::Result;
use crate::store::{Ref, Store};

pub const DIR: &str = "statistics";
pub const COLLECTIONS: &str = "statistics/collections.jsonl";
pub const CURSOR: &str = "statistics/cursor.json";
pub const CODEBOOK_FILE: &str = "statistics/codebook.md";

/// The codebook the record carries, embedded so the definitions travel with
/// the collector that writes rows under them.
pub const CODEBOOK: &str = include_str!("codebook.md");

/// The hash each collection row records to name the definitions in force.
pub fn codebook_hash() -> String {
    format!("sha256:{}", crate::json::sha256_hex(CODEBOOK.as_bytes()))
}

/// Writes the embedded codebook into the record when the file differs from it.
pub fn write_codebook(store: &Store) -> Result<()> {
    let file = Ref::new(CODEBOOK_FILE)?;
    if store.read_if_present(&file)?.as_deref() == Some(CODEBOOK.as_bytes()) {
        return Ok(());
    }
    store.replace(&file, CODEBOOK.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codebook_defines_every_name_and_is_written_when_its_text_differs() {
        for kind in rows::KINDS {
            assert!(CODEBOOK.contains(kind.name()), "{}", kind.name());
        }
        for metric in rows::METRICS {
            assert!(CODEBOOK.contains(metric), "{metric}");
        }
        for word in [
            "DuckDB",
            "cursor.json",
            "collections.jsonl",
            "observed",
            "occurred",
            "collected_at",
            "imported_from",
            "2026-10-21",
            "ok",
            "incomplete",
            "failed",
        ] {
            assert!(CODEBOOK.contains(word), "{word}");
        }
        let hash = codebook_hash();
        assert!(hash.starts_with("sha256:") && hash.len() == 71, "{hash}");

        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let file = Ref::new(CODEBOOK_FILE).unwrap();
        write_codebook(&store).unwrap();
        assert_eq!(store.read(&file).unwrap(), CODEBOOK.as_bytes());
        store.replace(&file, b"stale").unwrap();
        write_codebook(&store).unwrap();
        assert_eq!(store.read(&file).unwrap(), CODEBOOK.as_bytes());
    }
}
