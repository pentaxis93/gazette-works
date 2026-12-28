//! The collector: the seed's state, the site's public pages and published
//! statistics, the day's changes and the statistics series. No role runs it.

use super::{Step, Work, complete, day_dir};
use crate::collect::{self, SiteCapture};
use crate::error::{Context, Error, Result};
use crate::observe;
use crate::published;
use crate::record::Done;
use crate::statistics;
use crate::store::{Ref, Store};
use crate::tasks::{self, Day};
use crate::world;
use serde::{Deserialize, Serialize};
use std::fs;

/// Collection's progress in `days/<date>/collect.json`, so a restart reuses a
/// baseline already written instead of capturing twice.
#[derive(Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Checkpoint {
    /// Capturing the seed; these baselines existed before the day began.
    Capturing { known: Vec<Ref> },
    /// The seed is captured; the site is next.
    Baseline { baseline: Ref },
    /// The seed and the site are captured.
    Captured { baseline: Ref, site: Option<Ref> },
}

pub fn run(day: &mut Day) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let date = day.date;
    let directory = day_dir(&date)?;
    let checkpoint_ref = directory.join("collect.json")?;
    let capture = day.newsroom.active()?.capture.clone();
    let mut checkpoint = if store.exists(&checkpoint_ref)? {
        store.read_json(&checkpoint_ref)?
    } else {
        let fresh = Checkpoint::Capturing {
            known: observe::baselines(&store)?,
        };
        store.replace_json(&checkpoint_ref, &fresh)?;
        fresh
    };
    if let Some(capture) = &capture
        && matches!(checkpoint, Checkpoint::Capturing { .. })
    {
        let imported = collect::import(capture, &store, &directory)
            .context(|| format!("cannot import the capture {}", capture.display()))?;
        usable(&store, &imported.baseline)?;
        checkpoint = Checkpoint::Captured {
            baseline: imported.baseline,
            site: imported.site,
        };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    if let Checkpoint::Capturing { known } = &checkpoint {
        let mut unclaimed = Vec::new();
        for reference in observe::baselines(&store)? {
            if !known.contains(&reference)
                && observe::read_baseline(&store, &reference)?.manifest.usable
            {
                unclaimed.push(reference);
            }
        }
        let baseline = match unclaimed.as_slice() {
            [] => observe::capture(&day.config.seed, &store, &day.edges.client)?,
            [one] => one.clone(),
            _ => {
                return Err(Error::new(
                    "collection recovery found more than one unclaimed baseline",
                ));
            }
        };
        usable(&store, &baseline)?;
        checkpoint = Checkpoint::Baseline { baseline };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    if let Checkpoint::Baseline { baseline } = &checkpoint {
        let site_dir = store.path(&directory.join("site")?);
        if site_dir.exists() {
            fs::remove_dir_all(&site_dir)
                .context(|| format!("cannot clear {}", site_dir.display()))?;
        }
        let site =
            collect::capture_site(&day.edges.client, &day.config.site_url, &store, &directory)?;
        checkpoint = Checkpoint::Captured {
            baseline: baseline.clone(),
            site: Some(site),
        };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    let Checkpoint::Captured { baseline, site } = checkpoint else {
        return Err(Error::new("the collection checkpoint did not complete"));
    };
    let capture = site
        .as_ref()
        .map(|site| store.read_json::<SiteCapture>(site))
        .transpose()?;
    let statistics = capture.as_ref().and_then(|site| site.statistics.clone());
    match statistics::run(
        &store,
        &day.config.site_url,
        &date,
        &baseline,
        capture.as_ref(),
    ) {
        Ok(lines) => {
            for line in lines {
                eprintln!("gazette: statistics: {line}");
            }
        }
        Err(error) => eprintln!("gazette: statistics: {error}"),
    }
    if let Err(error) = statistics::write_day_series(&store, &date) {
        eprintln!("gazette: statistics: {error}");
    }
    // The page of counts reads what the record now holds; like the record,
    // it never stops the day.
    if let Err(error) = statistics::counts::write_day_page(&store, &date) {
        eprintln!("gazette: statistics: {error}");
    }
    let changes = collect::changes(&store, &baseline, statistics.as_ref(), &date)?;
    let changes_ref = directory.join("changes.json")?;
    store.replace_json(&changes_ref, &changes)?;
    published::write_day_page(&store, &date)?;
    world::write_day_page(&store, &date, &tasks::own_hosts(&day.config))?;
    complete(
        day,
        &Work::Collect,
        Done::Collect {
            baseline,
            changes: changes_ref,
            site,
            statistics,
        },
    )
}

/// Fails plainly when the seed could not be observed. The unusable baseline
/// stays on record; the next collection captures afresh.
fn usable(store: &Store, baseline: &Ref) -> Result<()> {
    let manifest = observe::read_baseline(store, baseline)?.manifest;
    if manifest.usable {
        return Ok(());
    }
    Err(Error::new(format!(
        "the seed cannot be collected: {}",
        manifest
            .blocker
            .unwrap_or_else(|| "its observation is unusable".to_string())
    )))
}
