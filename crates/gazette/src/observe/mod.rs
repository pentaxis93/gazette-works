//! Observation of the configured seed: what it showed and what it could not
//! show, retained as evidence and summarized in a baseline.

pub mod compare;

pub use compare::compare;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::git::git;
use crate::http;
use crate::json;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use time::OffsetDateTime;

/// A listing that has not ended after this many pages is cut off.
pub const MAX_PAGES: usize = 1000;
const PAGE: usize = 100;

/// A stored baseline: its ID is the SHA-256 of the manifest's stored JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub id: String,
    pub manifest: Manifest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub seed: SeedIdentity,
    pub usable: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ended_at: OffsetDateTime,
    pub responses: Vec<Captured>,
    pub repositories: BTreeMap<String, Repository>,
    pub gaps: Vec<Gap>,
    pub blocker: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedIdentity {
    pub base_url: String,
    pub node_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {
    pub url: String,
    pub status: u16,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    #[serde(rename = "evidence_ref")]
    pub evidence: Ref,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub membership: Membership,
    pub heads: Vec<Head>,
    pub retrieval: Retrieval,
    /// `issues` and `patches`.
    pub activity: BTreeMap<String, Activity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub inventory: bool,
    pub policy: bool,
    pub listing: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub name: String,
    pub commit: String,
    /// The listing response that named this head.
    #[serde(rename = "evidence_ref")]
    pub evidence: Ref,
    pub authored_at: Option<String>,
    pub committed_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retrieval {
    pub outcome: RetrievalOutcome,
    #[serde(rename = "source_ref")]
    pub source: Option<Ref>,
    /// The mirror's heads after the fetch.
    pub heads: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: BTreeMap<String, String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrievalOutcome {
    Fetched,
    FetchedWithGaps,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activity {
    pub complete: bool,
    pub returned: u64,
    /// The SHA-256 of each page's retained response.
    pub responses: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Gap {
    InvalidRepositoryId {
        source: String,
        value: Value,
    },
    InvalidRepositoryEntry {
        source: String,
        value: Value,
    },
    MembershipDisagreement {
        rid: String,
        membership: Membership,
    },
    HeadChangedDuringCollection {
        rid: String,
        name: String,
        commits: Vec<String>,
    },
    InvalidHeadRef {
        rid: String,
        name: String,
        commit: Value,
    },
    RetrievalFailed {
        rid: String,
        error: String,
    },
    HeadNotRetrieved {
        rid: String,
        name: String,
        commit: String,
    },
    ActivityUnavailable {
        rid: String,
        activity: String,
        url: String,
        error: String,
    },
    ActivityCountMismatch {
        rid: String,
        activity: String,
        listed: u64,
        returned: u64,
    },
}

/// Observes the seed and writes a baseline, usable or not.
pub fn capture(config: &Config, store: &Store, client: &reqwest::blocking::Client) -> Result<Ref> {
    let started_at = OffsetDateTime::now_utc();
    let mut capture = Capture {
        config,
        store,
        client,
        responses: Vec::new(),
        gaps: Vec::new(),
    };
    let (repositories, blocker) = match capture.surface()? {
        Ok(surface) => (capture.repositories(&surface)?, None),
        Err(blocker) => (BTreeMap::new(), Some(blocker)),
    };
    let manifest = Manifest {
        seed: SeedIdentity {
            base_url: config.seed_url.clone(),
            node_id: config.node_id.clone(),
        },
        usable: blocker.is_none(),
        started_at,
        ended_at: OffsetDateTime::now_utc(),
        responses: capture.responses,
        repositories,
        gaps: capture.gaps,
        blocker,
    };
    let id = json::sha256_hex(&json::to_bytes(&manifest));
    let reference = Ref::new(format!("baselines/{id}.json"))?;
    store.write_json_once(&reference, &Baseline { id, manifest })?;
    Ok(reference)
}

/// Reads a baseline back, checking its name, its content hash and the hash of
/// every evidence file it cites.
pub fn read_baseline(store: &Store, reference: &Ref) -> Result<Baseline> {
    let stem = reference
        .as_str()
        .strip_prefix("baselines/")
        .and_then(|name| name.strip_suffix(".json"))
        .filter(|stem| {
            stem.len() == 64
                && stem
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .ok_or_else(|| Error::new(format!("{reference} does not name a baseline")))?;
    let baseline: Baseline = store.read_json(reference)?;
    if baseline.id != stem || json::sha256_hex(&json::to_bytes(&baseline.manifest)) != stem {
        return Err(Error::new(format!(
            "{reference} does not match its content"
        )));
    }
    for response in &baseline.manifest.responses {
        let named = response.evidence.as_str() == format!("evidence/{}", response.sha256);
        let bytes = store.read(&response.evidence)?;
        if !named || json::sha256_hex(&bytes) != response.sha256 {
            return Err(Error::new(format!(
                "{reference} cites evidence {} whose bytes changed",
                response.evidence
            )));
        }
    }
    Ok(baseline)
}

pub fn baselines(store: &Store) -> Result<Vec<Ref>> {
    store
        .list(&Ref::new("baselines")?)?
        .into_iter()
        .filter(|name| name.ends_with(".json"))
        .map(|name| Ref::new(format!("baselines/{name}")))
        .collect()
}

/// `rad:z` followed by base58 of 20 bytes that round-trips.
pub fn valid_rid(value: &str) -> bool {
    let Some(encoded) = value.strip_prefix("rad:z") else {
        return false;
    };
    bs58::decode(encoded)
        .into_vec()
        .is_ok_and(|bytes| bytes.len() == 20 && bs58::encode(&bytes).into_string() == encoded)
}

fn object_id(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn head_ref(value: &str) -> bool {
    value.starts_with("refs/heads/")
        && value
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
        && !value.ends_with('.')
        && !value.contains("..")
        && !value.contains("@{")
        && !value
            .chars()
            .any(|c| c.is_control() || " ~^:?*[\\".contains(c))
}

/// The issue or patch counts a listing entry reports, from either place it
/// may report them.
pub(crate) fn listed_counts(item: &Value, kind: &str) -> Vec<u64> {
    [
        item.get(kind),
        item.pointer(&format!("/payloads/xyz.radicle.project/meta/{kind}")),
    ]
    .into_iter()
    .flatten()
    .filter_map(|counts| {
        let map = counts.as_object().filter(|map| !map.is_empty())?;
        map.values().map(Value::as_u64).sum::<Option<u64>>()
    })
    .collect()
}

struct Surface {
    inventory: Vec<Value>,
    policies: Vec<Value>,
    listing: Vec<(Value, Ref)>,
}

enum Fetch {
    Json(Value, Ref),
    Failed(String),
}

struct Capture<'a> {
    config: &'a Config,
    store: &'a Store,
    client: &'a reqwest::blocking::Client,
    responses: Vec<Captured>,
    gaps: Vec<Gap>,
}

impl Capture<'_> {
    /// Fetches `path` from the seed and retains the body as evidence.
    fn get(&mut self, path: &str) -> Result<Fetch> {
        let url = format!("{}{path}", self.config.seed_url);
        let requested_at = OffsetDateTime::now_utc();
        let fetched = match http::get(self.client, &url) {
            Ok(fetched) => fetched,
            Err(problem) => return Ok(Fetch::Failed(format!("{url}: {problem}"))),
        };
        let sha256 = json::sha256_hex(&fetched.body);
        let evidence = Ref::new(format!("evidence/{sha256}"))?;
        self.store.write_once(&evidence, &fetched.body)?;
        self.responses.push(Captured {
            url: url.clone(),
            status: fetched.status,
            requested_at,
            captured_at: OffsetDateTime::now_utc(),
            evidence: evidence.clone(),
            sha256,
        });
        if fetched.status != 200 {
            return Ok(Fetch::Failed(format!(
                "{url} returned HTTP {}",
                fetched.status
            )));
        }
        Ok(match serde_json::from_slice(&fetched.body) {
            Ok(value) => Fetch::Json(value, evidence),
            Err(_) => Fetch::Failed(format!("{url} did not return JSON")),
        })
    }

    fn array(&mut self, path: &str) -> Result<std::result::Result<(Vec<Value>, Ref), String>> {
        Ok(match self.get(path)? {
            Fetch::Json(Value::Array(items), evidence) => Ok((items, evidence)),
            Fetch::Json(..) => Err(format!(
                "{}{path} is not a JSON array",
                self.config.seed_url
            )),
            Fetch::Failed(problem) => Err(problem),
        })
    }

    /// The node, inventory, policies and listing; any failure is a blocker.
    fn surface(&mut self) -> Result<std::result::Result<Surface, String>> {
        let node = match self.get("/api/v1/node")? {
            Fetch::Json(node, _) => node.get("id").and_then(Value::as_str).map(String::from),
            Fetch::Failed(problem) => return Ok(Err(problem)),
        };
        if node.as_deref() != Some(self.config.node_id.as_str()) {
            return Ok(Err(format!(
                "the seed reports node {}, not the configured {}",
                node.unwrap_or_default(),
                self.config.node_id
            )));
        }
        let inventory =
            match self.array(&format!("/api/v1/nodes/{}/inventory", self.config.node_id))? {
                Ok((items, _)) => items,
                Err(problem) => return Ok(Err(problem)),
            };
        let policies = match self.array("/api/v1/node/policies/repos")? {
            Ok((items, _)) => items,
            Err(problem) => return Ok(Err(problem)),
        };
        let mut listing = Vec::new();
        for page in 0..MAX_PAGES {
            match self.array(&format!(
                "/api/v1/repos?show=all&perPage={PAGE}&page={page}"
            ))? {
                Ok((items, evidence)) => {
                    let last = items.len() < PAGE;
                    listing.extend(items.into_iter().map(|item| (item, evidence.clone())));
                    if last {
                        return Ok(Ok(Surface {
                            inventory,
                            policies,
                            listing,
                        }));
                    }
                }
                Err(problem) => return Ok(Err(problem)),
            }
        }
        Ok(Err(format!(
            "the repository listing did not end within {MAX_PAGES} pages"
        )))
    }

    fn repositories(&mut self, surface: &Surface) -> Result<BTreeMap<String, Repository>> {
        let inventory = self.collect(surface.inventory.iter(), "inventory", false);
        let policy = self.collect(surface.policies.iter(), "policy", true);
        let listed = self.collect(
            surface.listing.iter().map(|(item, _)| item),
            "listing",
            true,
        );
        let all: BTreeSet<String> = inventory
            .iter()
            .chain(&policy)
            .chain(&listed)
            .cloned()
            .collect();
        let mut repositories = BTreeMap::new();
        for rid in all {
            let entries: Vec<&(Value, Ref)> = surface
                .listing
                .iter()
                .filter(|(item, _)| item.get("rid").and_then(Value::as_str) == Some(rid.as_str()))
                .collect();
            let membership = Membership {
                inventory: inventory.contains(&rid),
                policy: policy.contains(&rid),
                listing: listed.contains(&rid),
            };
            if !(membership.inventory && membership.policy && membership.listing) {
                self.gaps.push(Gap::MembershipDisagreement {
                    rid: rid.clone(),
                    membership,
                });
            }
            let heads = self.heads(&rid, &entries);
            let default_branch = entries.iter().find_map(|(item, _)| {
                item.pointer("/payloads/xyz.radicle.project/data/defaultBranch")
                    .and_then(Value::as_str)
                    .map(|name| format!("refs/heads/{name}"))
            });
            let (heads, retrieval) = self.retrieve(&rid, heads, default_branch.as_deref())?;
            let mut activity = BTreeMap::new();
            for kind in ["issues", "patches"] {
                activity.insert(kind.to_string(), self.activity(&rid, kind, &entries)?);
            }
            repositories.insert(
                rid,
                Repository {
                    membership,
                    heads,
                    retrieval,
                    activity,
                },
            );
        }
        Ok(repositories)
    }

    fn collect<'v>(
        &mut self,
        values: impl Iterator<Item = &'v Value>,
        source: &str,
        objects: bool,
    ) -> BTreeSet<String> {
        let mut accepted = BTreeSet::new();
        for value in values {
            let candidate = if objects {
                match value.as_object() {
                    Some(object) => object.get("rid").cloned().unwrap_or(Value::Null),
                    None => {
                        self.gaps.push(Gap::InvalidRepositoryEntry {
                            source: source.into(),
                            value: value.clone(),
                        });
                        continue;
                    }
                }
            } else {
                value.clone()
            };
            match candidate.as_str().filter(|rid| valid_rid(rid)) {
                Some(rid) => {
                    accepted.insert(rid.to_string());
                }
                None => self.gaps.push(Gap::InvalidRepositoryId {
                    source: source.into(),
                    value: candidate,
                }),
            }
        }
        accepted
    }

    fn heads(&mut self, rid: &str, entries: &[&(Value, Ref)]) -> Vec<Head> {
        let mut heads: Vec<Head> = Vec::new();
        for (item, evidence) in entries {
            let Some(refs) = item.pointer("/refs/refs").and_then(Value::as_object) else {
                continue;
            };
            for (name, commit) in refs {
                match commit.as_str().filter(|commit| object_id(commit)) {
                    Some(commit) if head_ref(name) => {
                        if !heads
                            .iter()
                            .any(|head| head.name == *name && head.commit == commit)
                        {
                            heads.push(Head {
                                name: name.clone(),
                                commit: commit.to_string(),
                                evidence: evidence.clone(),
                                authored_at: None,
                                committed_at: None,
                            });
                        }
                    }
                    _ => self.gaps.push(Gap::InvalidHeadRef {
                        rid: rid.into(),
                        name: name.clone(),
                        commit: commit.clone(),
                    }),
                }
            }
        }
        let names: BTreeSet<String> = heads.iter().map(|head| head.name.clone()).collect();
        for name in names {
            let commits: Vec<String> = heads
                .iter()
                .filter(|head| head.name == name)
                .map(|head| head.commit.clone())
                .collect();
            if commits.len() > 1 {
                self.gaps.push(Gap::HeadChangedDuringCollection {
                    rid: rid.into(),
                    name,
                    commits,
                });
            }
        }
        heads
    }

    /// Fetches the repository into its mirror. The mirror's `HEAD` names the
    /// seed's default branch when the listing reports one the mirror holds,
    /// and otherwise a branch the mirror holds.
    fn retrieve(
        &mut self,
        rid: &str,
        mut heads: Vec<Head>,
        default_branch: Option<&str>,
    ) -> Result<(Vec<Head>, Retrieval)> {
        let source = Ref::new(format!("sources/{rid}"))?;
        let sources = self.store.path(&Ref::new("sources")?);
        let path = self.store.path(&source);
        let url = format!("{}/{rid}.git", self.config.seed_url);
        let fetched = (|| -> Result<BTreeMap<String, String>> {
            for checked in [&sources, &path] {
                if fs::symlink_metadata(checked).is_ok_and(|meta| meta.file_type().is_symlink()) {
                    return Err(Error::new(format!("{} is a symlink", checked.display())));
                }
            }
            if !path.exists() {
                git(&sources, &["init", "--quiet", "--bare", rid])?;
            }
            git(
                &path,
                &["fetch", "--quiet", "--prune", &url, "+refs/*:refs/*"],
            )?;
            let listed = git(
                &path,
                &[
                    "for-each-ref",
                    "--format=%(refname) %(objectname)",
                    "refs/heads",
                    "refs/tags",
                ],
            )?;
            let delivered: BTreeMap<String, String> = String::from_utf8_lossy(&listed)
                .lines()
                .filter_map(|line| line.split_once(' '))
                .map(|(name, commit)| (name.to_string(), commit.to_string()))
                .collect();
            // A freshly initialized mirror may name a branch the seed lacks.
            if let Some(name) = default_branch.filter(|name| delivered.contains_key(*name)) {
                git(&path, &["symbolic-ref", "HEAD", name])?;
            } else if git(&path, &["rev-parse", "--verify", "HEAD"]).is_err()
                && let Some(name) = delivered
                    .keys()
                    .find(|name| name.starts_with("refs/heads/"))
            {
                git(&path, &["symbolic-ref", "HEAD", name])?;
            }
            Ok(delivered)
        })();
        let delivered = match fetched {
            Ok(delivered) => delivered,
            Err(error) => {
                self.gaps.push(Gap::RetrievalFailed {
                    rid: rid.into(),
                    error: error.to_string(),
                });
                let retrieval = Retrieval {
                    outcome: RetrievalOutcome::Failed,
                    source: None,
                    heads: BTreeMap::new(),
                    tags: BTreeMap::new(),
                    error: Some(error.to_string()),
                };
                return Ok((heads, retrieval));
            }
        };
        let mut missing = false;
        for head in &mut heads {
            let dates = git(
                &path,
                &[
                    "show",
                    "-s",
                    "--format=%aI%x00%cI",
                    "--end-of-options",
                    &format!("{}^{{commit}}", head.commit),
                ],
            );
            if let Ok(bytes) = dates {
                let text = String::from_utf8_lossy(&bytes);
                let mut parts = text.trim().split('\0');
                head.authored_at = parts
                    .next()
                    .filter(|part| !part.is_empty())
                    .map(String::from);
                head.committed_at = parts
                    .next()
                    .filter(|part| !part.is_empty())
                    .map(String::from);
            }
            if head.authored_at.is_none() || head.committed_at.is_none() {
                missing = true;
                self.gaps.push(Gap::HeadNotRetrieved {
                    rid: rid.into(),
                    name: head.name.clone(),
                    commit: head.commit.clone(),
                });
            }
        }
        let outcome = if missing {
            RetrievalOutcome::FetchedWithGaps
        } else {
            RetrievalOutcome::Fetched
        };
        Ok((
            heads,
            Retrieval {
                outcome,
                source: Some(source),
                heads: delivered
                    .iter()
                    .filter(|(name, _)| name.starts_with("refs/heads/"))
                    .map(|(name, commit)| (name.clone(), commit.clone()))
                    .collect(),
                tags: delivered
                    .into_iter()
                    .filter(|(name, _)| name.starts_with("refs/tags/"))
                    .collect(),
                error: None,
            },
        ))
    }

    fn activity(&mut self, rid: &str, kind: &str, entries: &[&(Value, Ref)]) -> Result<Activity> {
        let mut activity = Activity {
            complete: false,
            returned: 0,
            responses: Vec::new(),
        };
        let mut ended = false;
        for page in 0..MAX_PAGES {
            let path = format!("/api/v1/repos/{rid}/{kind}?status=all&perPage={PAGE}&page={page}");
            match self.array(&path)? {
                Ok((items, evidence)) => {
                    activity.responses.push(evidence.file_name().to_string());
                    activity.returned +=
                        u64::try_from(items.len()).expect("a page length fits in u64");
                    if items.len() < PAGE {
                        activity.complete = true;
                        ended = true;
                        break;
                    }
                }
                Err(error) => {
                    let url = format!("{}{path}", self.config.seed_url);
                    self.gaps.push(Gap::ActivityUnavailable {
                        rid: rid.into(),
                        activity: kind.into(),
                        url,
                        error,
                    });
                    ended = true;
                    break;
                }
            }
        }
        if !ended {
            self.gaps.push(Gap::ActivityUnavailable {
                rid: rid.into(),
                activity: kind.into(),
                url: format!("{}/api/v1/repos/{rid}/{kind}", self.config.seed_url),
                error: format!("the listing did not end within {MAX_PAGES} pages"),
            });
        }
        for (item, _) in entries {
            for listed in listed_counts(item, kind) {
                if listed != activity.returned {
                    activity.complete = false;
                    self.gaps.push(Gap::ActivityCountMismatch {
                        rid: rid.into(),
                        activity: kind.into(),
                        listed,
                        returned: activity.returned,
                    });
                }
            }
        }
        Ok(activity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_ids_are_rad_z_and_base58_of_twenty_bytes() {
        assert!(valid_rid("rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5"));
        for bad in [
            "",
            "rad:z",
            "z3gqcJUoA1n9HaHKufZs5FCSGazv5",
            "rad:z3gqcJUo",
            "rad:z0OIl",
            "rad:not-a-repository",
        ] {
            assert!(!valid_rid(bad), "{bad}");
        }
    }

    #[test]
    fn head_refs_and_object_ids_are_checked() {
        assert!(head_ref("refs/heads/main"));
        for bad in [
            "refs/tags/v1",
            "refs/heads/",
            "refs/heads/.x",
            "refs/heads/a..b",
            "refs/heads/a b",
            "refs/heads/x.lock",
        ] {
            assert!(!head_ref(bad), "{bad}");
        }
        assert!(object_id(&"a".repeat(40)));
        assert!(!object_id(&"A".repeat(40)));
        assert!(!object_id("abc"));
    }

    #[test]
    fn listed_activity_counts_come_from_either_place_a_listing_reports_them() {
        let item = serde_json::json!({
            "issues": {"open": 2, "closed": 1},
            "payloads": {"xyz.radicle.project": {"meta": {"issues": {"open": 3}, "patches": {}}}}
        });
        assert_eq!(listed_counts(&item, "issues"), [3, 3]);
        assert!(listed_counts(&item, "patches").is_empty());
    }
}
