//! Pairs a baseline with the latest earlier usable baseline from the same seed
//! and reports, for each repository, what the two observations show.

use super::{Baseline, Gap, Repository, baselines, read_baseline};
use crate::error::{Context, Result};
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const LIMITS: &str = "Observation differences are not event dates. Stable refs or listings do not establish that nothing else happened.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub mode: Mode,
    pub current: Ref,
    pub previous: Option<Ref>,
    pub repositories: Vec<RepositoryChange>,
    pub gaps: Gaps,
    pub limits: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    InitialSurvey,
    Comparison,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    InitiallyObserved,
    NewlyObserved,
    NoLongerObserved,
    Unchanged,
    Changed,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryChange {
    pub rid: String,
    pub membership: Change,
    pub heads: HeadsChange,
    pub activity: BTreeMap<String, ActivityChange>,
    #[serde(default)]
    pub new_tags: Vec<String>,
    /// Tags the earlier observation named at another object.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved_tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadsChange {
    pub previous: Option<Vec<(String, String)>>,
    pub current: Option<Vec<(String, String)>>,
    pub comparison: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityChange {
    pub previous: Vec<String>,
    pub current: Vec<String>,
    pub comparison: Change,
}

/// Both baselines' gaps; `previous` is `None` when no comparable prior
/// observation exists and prior territory is unknown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gaps {
    pub previous: Option<Vec<Gap>>,
    pub current: Vec<Gap>,
}

pub fn compare(store: &Store, current_ref: &Ref) -> Result<Comparison> {
    let current = read_baseline(store, current_ref)?;
    let mut previous: Option<(Ref, Baseline)> = None;
    for reference in baselines(store)? {
        if reference == *current_ref {
            continue;
        }
        let candidate = read_baseline(store, &reference)
            .context(|| format!("cannot read earlier baseline {reference}"))?;
        let comparable = candidate.manifest.usable
            && candidate.manifest.seed == current.manifest.seed
            && candidate.manifest.ended_at <= current.manifest.started_at;
        let later = previous.as_ref().is_none_or(|(known, best)| {
            (candidate.manifest.ended_at, &reference) > (best.manifest.ended_at, known)
        });
        if comparable && later {
            previous = Some((reference, candidate));
        }
    }
    let before = previous
        .as_ref()
        .map(|(_, baseline)| &baseline.manifest.repositories);
    let after = &current.manifest.repositories;
    let rids: BTreeSet<&String> = after
        .keys()
        .chain(before.into_iter().flat_map(BTreeMap::keys))
        .collect();
    let repositories = rids
        .into_iter()
        .map(|rid| {
            change(
                rid,
                before.map(|repositories| repositories.get(rid)),
                after.get(rid),
                current.manifest.usable,
            )
        })
        .collect();
    Ok(Comparison {
        mode: if previous.is_some() {
            Mode::Comparison
        } else {
            Mode::InitialSurvey
        },
        current: current_ref.clone(),
        previous: previous.as_ref().map(|(reference, _)| reference.clone()),
        repositories,
        gaps: Gaps {
            previous: previous
                .as_ref()
                .map(|(_, baseline)| baseline.manifest.gaps.clone()),
            current: current.manifest.gaps.clone(),
        },
        limits: current.manifest.blocker.as_ref().map_or_else(
            || LIMITS.into(),
            |blocker| format!("{LIMITS} Current observation is unusable: {blocker}"),
        ),
    })
}

/// `before` is `None` without a previous baseline, `Some(None)` when the
/// previous baseline did not name the repository.
fn change(
    rid: &str,
    before: Option<Option<&Repository>>,
    after: Option<&Repository>,
    current_usable: bool,
) -> RepositoryChange {
    let membership = if current_usable {
        match (before, after) {
            (None, _) => Change::InitiallyObserved,
            (Some(None), _) => Change::NewlyObserved,
            (Some(Some(_)), None) => Change::NoLongerObserved,
            (Some(Some(prior)), Some(now)) if prior.membership == now.membership => {
                Change::Unchanged
            }
            (Some(Some(_)), Some(_)) => Change::Changed,
        }
    } else {
        Change::Unavailable
    };
    let prior = before.flatten();
    let heads = HeadsChange {
        previous: prior.map(head_pairs),
        current: after.map(head_pairs),
        comparison: if current_usable {
            match (prior, after) {
                (Some(prior), Some(now)) if head_pairs(prior) == head_pairs(now) => {
                    Change::Unchanged
                }
                (Some(_), Some(_)) => Change::Changed,
                _ => Change::Unavailable,
            }
        } else {
            Change::Unavailable
        },
    };
    let activity = ["issues", "patches"]
        .into_iter()
        .map(|kind| {
            let was = prior.and_then(|repository| repository.activity.get(kind));
            let is = after.and_then(|repository| repository.activity.get(kind));
            let comparison = if current_usable {
                match (was, is) {
                    (Some(was), Some(is)) if was.complete && is.complete => {
                        if was.responses == is.responses {
                            Change::Unchanged
                        } else {
                            Change::Changed
                        }
                    }
                    _ => Change::Unavailable,
                }
            } else {
                Change::Unavailable
            };
            let change = ActivityChange {
                previous: was
                    .map(|activity| activity.responses.clone())
                    .unwrap_or_default(),
                current: is
                    .map(|activity| activity.responses.clone())
                    .unwrap_or_default(),
                comparison,
            };
            (kind.to_string(), change)
        })
        .collect();
    RepositoryChange {
        rid: rid.to_string(),
        membership,
        heads,
        activity,
        new_tags: after
            .into_iter()
            .flat_map(|repo| repo.retrieval.tags.keys())
            .filter(|name| prior.is_none_or(|repo| !repo.retrieval.tags.contains_key(*name)))
            .cloned()
            .collect(),
        moved_tags: after
            .into_iter()
            .flat_map(|repo| &repo.retrieval.tags)
            .filter(|(name, object)| {
                prior
                    .and_then(|repo| repo.retrieval.tags.get(*name))
                    .is_some_and(|earlier| earlier != *object)
            })
            .map(|(name, _)| name.clone())
            .collect(),
    }
}

fn head_pairs(repository: &Repository) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = repository
        .heads
        .iter()
        .map(|head| (head.name.clone(), head.commit.clone()))
        .collect();
    pairs.sort();
    pairs.dedup();
    pairs
}
