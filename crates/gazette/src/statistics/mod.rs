//! The statistics record: its files, the codebook that defines every name in
//! them, and the run that brings the record up to the newsroom's baselines.

pub mod counts;
pub mod planning;
pub mod reading;
pub mod rows;
pub mod series;

pub use series::{DAY_SERIES, previous_statistics, site_series, write_day_series};

use crate::collect::{SiteCapture, Statistics};
use crate::error::{Context as _, Result};
use crate::ids::EditionDate;
use crate::observe;
use crate::store::{Ref, Store};
use planning::{Context, SiteFigures};
use rows::{CollectionRow, Plan, StateRow, Status};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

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

/// The series of published figures the record's `site.*` rows replace, kept
/// at the newsroom root until the record imports it.
const RETIRED_SERIES: &str = "statistics.jsonl";

/// One line of the retired series: a day and the figures read on it.
#[derive(Deserialize)]
struct SeriesLine {
    date: EditionDate,
    #[serde(flatten)]
    statistics: Statistics,
}

/// The moment a row is written, in UTC to the whole second.
pub(crate) fn now() -> String {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .expect("zero nanoseconds is a valid time")
        .format(&Rfc3339)
        .expect("a UTC time formats as RFC 3339")
}

/// Brings the record up to the newsroom's baselines: writes the codebook,
/// finishes a staged plan, imports the retired series once, and covers every
/// usable baseline the record has not covered, oldest first. `own` is the
/// day's baseline, which alone reads `site`. Returns one line per failed
/// source of each collection written.
pub fn run(
    store: &Store,
    site_url: &str,
    date: &EditionDate,
    own: &Ref,
    site: Option<&SiteCapture>,
) -> Result<Vec<String>> {
    write_codebook(store)?;
    let mut cursor = rows::load_cursor(store)?;
    let mut made = Vec::new();
    if let Some(collection) = cursor
        .pending
        .as_ref()
        .and_then(|plan| plan.collection.clone())
    {
        made.push(collection);
    }
    rows::apply(store, &mut cursor)?;

    let retired = Ref::new(RETIRED_SERIES)?;
    if store.exists(&retired)? {
        let collected_at = now();
        let mut state = Vec::new();
        for line in rows::read_rows::<SeriesLine>(store, &retired)? {
            let attributes = BTreeMap::from([
                (
                    "generated_at".to_string(),
                    json!(line.statistics.generated_at),
                ),
                ("imported_from".to_string(), json!(RETIRED_SERIES)),
            ]);
            for (metric, value) in planning::SITE_METRICS
                .into_iter()
                .zip(planning::site_values(&line.statistics))
            {
                state.push(StateRow {
                    day: line.date,
                    collected_at: collected_at.clone(),
                    metric: metric.into(),
                    scope: site_url.into(),
                    value: Some(value),
                    status: Status::Ok,
                    source: "site capture".into(),
                    attributes: attributes.clone(),
                });
            }
        }
        let plan = Plan {
            collection: None,
            ledger: Vec::new(),
            state,
            after: cursor.bookmarks.clone(),
            retire: Some(retired),
            offsets: BTreeMap::new(),
        };
        rows::stage(store, &mut cursor, plan)?;
        rows::apply(store, &mut cursor)?;
    }

    let covered: Vec<CollectionRow> = rows::read_rows(store, &Ref::new(COLLECTIONS)?)?;
    let mut previous = covered.last().map(|row| row.baseline.clone());
    let covered: BTreeSet<Ref> = covered.into_iter().map(|row| row.baseline).collect();
    let mut candidates = Vec::new();
    for reference in observe::baselines(store)? {
        if covered.contains(&reference) {
            continue;
        }
        let baseline = observe::read_baseline(store, &reference)?;
        if baseline.manifest.usable {
            candidates.push((baseline.manifest.ended_at, reference, baseline));
        }
    }
    candidates.sort_by(|(left, left_ref, _), (right, right_ref, _)| {
        (left, left_ref).cmp(&(right, right_ref))
    });

    for (ended_at, reference, baseline) in candidates {
        let is_own = reference == *own;
        let context = Context {
            day: if is_own {
                *date
            } else {
                EditionDate::from(ended_at.to_offset(UtcOffset::UTC).date())
            },
            collected_at: now(),
            site_url,
            previous: previous.clone(),
            site: is_own.then(|| SiteFigures::of(site)),
            replayed: !is_own,
        };
        let plan = planning::plan(store, &context, &reference, &baseline, &cursor.bookmarks)
            .context(|| format!("cannot plan {reference}"))?;
        made.extend(plan.collection.clone());
        rows::stage(store, &mut cursor, plan)?;
        rows::apply(store, &mut cursor)?;
        previous = Some(reference);
    }

    Ok(made.iter().flat_map(failures).collect())
}

/// One line per failed source of `collection`: the source's own detail lines,
/// each of which begins with the source's name.
fn failures(collection: &CollectionRow) -> Vec<String> {
    collection
        .sources
        .iter()
        .filter(|(_, status)| **status == Status::Failed)
        .map(|(source, _)| {
            let lines: Vec<&str> = collection
                .detail
                .iter()
                .map(String::as_str)
                .filter(|line| {
                    line.strip_prefix(source.as_str())
                        .is_some_and(|rest| rest.starts_with([' ', ':']))
                })
                .collect();
            if lines.is_empty() {
                format!("{source}: failed")
            } else {
                lines.join("; ")
            }
        })
        .collect()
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
            "the `gazette` repository",
            "written by the newsroom",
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
