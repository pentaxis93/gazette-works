//! Repository attributes and activity read from a baseline's retained evidence.

use crate::error::{Context, Result};
use crate::git::git;
use crate::observe::{Activity, Baseline, listed_counts, valid_rid};
use crate::store::{Ref, Store};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub struct Delegate {
    pub id: String,
    pub alias: Option<String>,
}

pub struct Listed {
    pub rid: String,
    pub name: Option<String>,
    pub default_branch: Option<String>,
    pub visibility: Option<String>,
    pub delegates: Vec<Delegate>,
    pub seeding: Option<u64>,
    pub issues: Option<u64>,
    pub patches: Option<u64>,
}

/// Reads the first entry for each valid repository from successful listing pages.
pub fn listing(store: &Store, baseline: &Baseline) -> Result<BTreeMap<String, Listed>> {
    let prefix = format!("{}/api/v1/repos?", baseline.manifest.seed.base_url);
    let mut listed = BTreeMap::new();
    for response in &baseline.manifest.responses {
        if response.status != 200 || !response.url.starts_with(&prefix) {
            continue;
        }
        let items: Vec<Value> = store.read_json(&response.evidence)?;
        for item in items {
            let Some(rid) = item
                .get("rid")
                .and_then(Value::as_str)
                .filter(|rid| valid_rid(rid))
            else {
                continue;
            };
            if listed.contains_key(rid) {
                continue;
            }
            let project = item.pointer("/payloads/xyz.radicle.project/data");
            let name = project
                .and_then(|data| data.get("name"))
                .and_then(Value::as_str)
                .or_else(|| item.get("name").and_then(Value::as_str))
                .map(String::from);
            let default_branch = project
                .and_then(|data| data.get("defaultBranch"))
                .and_then(Value::as_str)
                .map(|name| format!("refs/heads/{name}"));
            let delegates = item
                .get("delegates")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|delegate| {
                    let id = delegate
                        .as_str()
                        .or_else(|| delegate.get("id").and_then(Value::as_str))?;
                    Some(Delegate {
                        id: id.to_string(),
                        alias: delegate
                            .get("alias")
                            .and_then(Value::as_str)
                            .map(String::from),
                    })
                })
                .collect();
            listed.insert(
                rid.to_string(),
                Listed {
                    rid: rid.to_string(),
                    name,
                    default_branch,
                    visibility: item
                        .pointer("/visibility/type")
                        .and_then(Value::as_str)
                        .map(String::from),
                    delegates,
                    seeding: item.get("seeding").and_then(Value::as_u64),
                    issues: listed_counts(&item, "issues").first().copied(),
                    patches: listed_counts(&item, "patches").first().copied(),
                },
            );
        }
    }
    Ok(listed)
}

pub struct Item {
    pub id: String,
    pub state: String,
    pub occurred: Option<String>,
    /// A timestamp on the item is not whole seconds in range, so `occurred`
    /// is unknown and left empty.
    pub unreadable_timestamp: bool,
}

pub struct Items {
    pub items: Vec<Item>,
    pub skipped: usize,
}

/// Reads activity IDs, states and earliest timestamps from the retained pages.
pub fn activity_items(store: &Store, kind: &str, activity: &Activity) -> Result<Items> {
    let mut result = Items {
        items: Vec::new(),
        skipped: 0,
    };
    let timestamps = if kind == "issues" {
        "discussion"
    } else {
        "revisions"
    };
    for sha in &activity.responses {
        let file = Ref::new(format!("evidence/{sha}"))?;
        let items: Vec<Value> = store.read_json(&file)?;
        for item in items {
            let (Some(id), Some(state)) = (
                item.get("id").and_then(Value::as_str),
                item.pointer("/state/status").and_then(Value::as_str),
            ) else {
                result.skipped += 1;
                continue;
            };
            let occurred = earliest(
                item.get(timestamps)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| entry.get("timestamp")),
            );
            result.items.push(Item {
                id: id.to_string(),
                state: state.to_string(),
                unreadable_timestamp: occurred.is_err(),
                occurred: occurred.unwrap_or(None),
            });
        }
    }
    Ok(result)
}

/// The earliest of `timestamps`, seconds since the epoch, as RFC 3339 UTC.
/// `Err` when one is not whole seconds in range or the earliest falls in a
/// year RFC 3339 cannot write.
fn earliest<'a>(timestamps: impl Iterator<Item = &'a Value>) -> Result<Option<String>, ()> {
    let mut earliest: Option<OffsetDateTime> = None;
    for timestamp in timestamps {
        let time = timestamp
            .as_i64()
            .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
            .ok_or(())?;
        earliest = Some(earliest.map_or(time, |earlier| earlier.min(time)));
    }
    earliest
        .map(|time| time.format(&Rfc3339).map_err(|_| ()))
        .transpose()
}

pub struct NewCommit {
    pub sha: String,
    pub author_name: String,
    pub author_email: String,
    pub authored_at: String,
    pub head: String,
}

/// Lists each head's commits beyond the recorded history, descendants before
/// ancestors, attributing shared history to the first head.
pub fn new_commits(
    mirror: &Path,
    heads: &[(String, String)],
    exclude: &[String],
) -> Result<Vec<NewCommit>> {
    let mut exclusions: Vec<String> = exclude
        .iter()
        .filter(|sha| {
            let commit = format!("{sha}^{{commit}}");
            git(
                mirror,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    &commit,
                ],
            )
            .is_ok()
        })
        .map(|sha| format!("^{sha}"))
        .collect();
    let mut commits = Vec::new();
    for (head, commit) in heads {
        let mut args = vec![
            "log",
            "--topo-order",
            "--format=%H%x00%an%x00%ae%x00%aI",
            "--end-of-options",
            commit,
        ];
        args.extend(exclusions.iter().map(String::as_str));
        args.push("--");
        let bytes =
            git(mirror, &args).context(|| format!("cannot read commits for head {head}"))?;
        commits.extend(String::from_utf8_lossy(&bytes).lines().map(|line| {
            let mut fields = line.splitn(4, '\0');
            NewCommit {
                sha: fields.next().unwrap_or_default().to_string(),
                author_name: fields.next().unwrap_or_default().to_string(),
                author_email: fields.next().unwrap_or_default().to_string(),
                authored_at: fields.next().unwrap_or_default().to_string(),
                head: head.clone(),
            }
        }));
        exclusions.push(format!("^{commit}"));
    }
    Ok(commits)
}
