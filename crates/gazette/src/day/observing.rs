use super::{Step, Work};
use crate::error::{Error, Result};
use crate::json;
use crate::observe;
use crate::record::{Done, Observed, Stage};
use crate::roles::Round;
use crate::store::Ref;
use crate::tasks::Day;
use serde::{Deserialize, Serialize};

/// Observation's progress in `work/<cycle>/observation.json`, so a restart
/// reuses a baseline already written instead of observing twice.
#[derive(Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Checkpoint {
    Capturing { known: Vec<Ref> },
    Baseline { baseline: Ref },
    Complete { baseline: Ref, comparison: Ref },
}

pub fn run(day: &mut Day) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let id = day.newsroom.active()?.id.clone();
    let checkpoint_ref = Ref::new(format!("work/{id}/observation.json"))?;
    let mut checkpoint = if store.exists(&checkpoint_ref)? {
        store.read_json(&checkpoint_ref)?
    } else {
        let fresh = Checkpoint::Capturing {
            known: observe::baselines(&store)?,
        };
        store.replace_json(&checkpoint_ref, &fresh)?;
        fresh
    };
    if let Checkpoint::Capturing { known } = &checkpoint {
        let mut unclaimed = Vec::new();
        for reference in observe::baselines(&store)? {
            if !known.contains(&reference) {
                observe::read_baseline(&store, &reference)?;
                unclaimed.push(reference);
            }
        }
        let baseline = match unclaimed.as_slice() {
            [] => observe::capture(&day.config, &store, &day.edges.client)?,
            [one] => one.clone(),
            _ => {
                return Err(Error::new(
                    "observation recovery found more than one unclaimed baseline",
                ));
            }
        };
        checkpoint = Checkpoint::Baseline { baseline };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    if let Checkpoint::Baseline { baseline } = &checkpoint {
        let comparison = observe::compare(&store, baseline)?;
        let bytes = json::to_bytes(&comparison);
        let comparison_ref = Ref::new(format!(
            "work/{id}/changes/{}.json",
            json::sha256_hex(&bytes)
        ))?;
        store.write_once(&comparison_ref, &bytes)?;
        checkpoint = Checkpoint::Complete {
            baseline: baseline.clone(),
            comparison: comparison_ref,
        };
        store.replace_json(&checkpoint_ref, &checkpoint)?;
    }
    let Checkpoint::Complete {
        baseline,
        comparison,
    } = checkpoint
    else {
        return Err(Error::new("the observation checkpoint did not complete"));
    };
    observe::read_baseline(&store, &baseline)?;
    Ok(Step::Done(
        Work::Observe,
        Done::Observe {
            baseline: baseline.clone(),
            comparison: comparison.clone(),
        },
        Stage::Pitching {
            observed: Observed {
                baseline,
                comparison,
            },
            round: Round::First,
            challenge: None,
        },
    ))
}
