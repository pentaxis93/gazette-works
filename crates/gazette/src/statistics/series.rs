//! The site's published figures, read from the record for the day's inputs.

use super::rows::{StateRow, Status, lines, read_table};
use crate::collect::Statistics;
use crate::day::day_dir;
use crate::error::Result;
use crate::ids::EditionDate;
use crate::store::{Ref, Store};
use serde::Serialize;
use std::collections::BTreeMap;

pub const DAY_SERIES: &str = "statistics.jsonl";

pub fn site_series(store: &Store) -> Result<Vec<(EditionDate, Statistics)>> {
    let mut days: BTreeMap<EditionDate, BTreeMap<String, StateRow>> = BTreeMap::new();
    for row in read_table::<StateRow>(store, "state")? {
        if !row.metric.starts_with("site.") || row.status != Status::Ok {
            continue;
        }
        let metrics = days.entry(row.day).or_default();
        if metrics
            .get(&row.metric)
            .is_none_or(|previous| row.collected_at >= previous.collected_at)
        {
            metrics.insert(row.metric.clone(), row);
        }
    }
    Ok(days
        .into_iter()
        .filter_map(|(day, metrics)| {
            Some((
                day,
                Statistics {
                    generated_at: metrics
                        .get("site.identities")?
                        .attributes
                        .get("generated_at")?
                        .as_str()?
                        .to_string(),
                    identities: metrics.get("site.identities")?.value?,
                    repositories: metrics.get("site.repositories")?.value?,
                    issues: metrics.get("site.issues")?.value?,
                    commits: metrics.get("site.commits")?.value?,
                    patches: metrics.get("site.patches")?.value?,
                    releases: metrics.get("site.releases")?.value?,
                },
            ))
        })
        .collect())
}

pub fn previous_statistics(
    store: &Store,
    date: &EditionDate,
) -> Result<Option<(EditionDate, Statistics)>> {
    Ok(site_series(store)?
        .into_iter()
        .rev()
        .find(|(day, _)| day < date))
}

#[derive(Serialize)]
struct StatisticsLine {
    date: EditionDate,
    #[serde(flatten)]
    statistics: Statistics,
}

pub fn write_day_series(store: &Store, date: &EditionDate) -> Result<Option<Ref>> {
    let series: Vec<_> = site_series(store)?
        .into_iter()
        .map(|(date, statistics)| StatisticsLine { date, statistics })
        .collect();
    if series.is_empty() {
        return Ok(None);
    }
    let file = day_dir(date)?.join(DAY_SERIES)?;
    store.replace(&file, &lines(&series))?;
    Ok(Some(file))
}
