//! The rows one baseline adds to the statistics record, decided against the
//! cursor's bookmarks.

use super::codebook_hash;
use super::reading::{self, Listed};
use super::rows::{
    Bookmarks, CollectionRow, Kind, LedgerRow, Plan, RepositoryCursor, StateRow, Status,
};
use crate::collect::{SiteCapture, Statistics};
use crate::error::{Error, Result};
use crate::ids::EditionDate;
use crate::observe::{self, Baseline, Gap, Repository, RetrievalOutcome};
use crate::store::{Ref, Store};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What the day's site capture gave for the `site.*` rows.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteFigures {
    pub statistics: Option<Statistics>,
    /// The capture's account of `stats.json` when it was not read.
    pub problem: Option<String>,
}

impl SiteFigures {
    pub fn of(site: Option<&SiteCapture>) -> Self {
        match site {
            Some(capture) => Self {
                statistics: capture.statistics.clone(),
                problem: capture
                    .problems
                    .iter()
                    .find(|problem| problem.contains("stats.json"))
                    .cloned(),
            },
            None => Self {
                statistics: None,
                problem: Some("stats.json unavailable".into()),
            },
        }
    }
}

/// What a collection knows beyond its baseline.
pub struct Context<'a> {
    pub day: EditionDate,
    pub collected_at: String,
    pub site_url: &'a str,
    /// The baseline of the collection before this one.
    pub previous: Option<Ref>,
    /// Present for the day's own baseline, which reads the site.
    pub site: Option<SiteFigures>,
    pub replayed: bool,
}

/// Each activity kind with the ledger kinds of its first observation and of a
/// changed state.
const ACTIVITY: [(&str, Kind, Kind); 2] = [
    ("issues", Kind::IssueObserved, Kind::IssueChanged),
    ("patches", Kind::PatchObserved, Kind::PatchChanged),
];

/// Plans the rows `baseline` adds beyond what `before` records as written,
/// and the bookmarks once they are written.
pub fn plan(
    store: &Store,
    context: &Context<'_>,
    reference: &Ref,
    baseline: &Baseline,
    before: &Bookmarks,
) -> Result<Plan> {
    let node = &baseline.manifest.seed.node_id;
    let attributes = reading::listing(store, baseline)?;
    let mut listed: Vec<(&Repository, &Listed)> = Vec::new();
    for (rid, repository) in &baseline.manifest.repositories {
        if !repository.membership.listing {
            continue;
        }
        let entry = attributes
            .get(rid)
            .ok_or_else(|| Error::new(format!("{reference} lists {rid} without its entry")))?;
        listed.push((repository, entry));
    }
    let mut planner = Planner {
        store,
        reference,
        day: context.day,
        node,
        ledger: Vec::new(),
        detail: Vec::new(),
        after: before.clone(),
        baselines: BTreeMap::new(),
        gaps: &baseline.manifest.gaps,
        seed: Status::Ok,
        mirrored: 0,
        gapped: 0,
    };
    for (repository, entry) in &listed {
        planner.repository(repository, entry);
    }
    for (rid, bookmark) in &before.repositories {
        if bookmark.listed && !listed.iter().any(|(_, entry)| entry.rid == *rid) {
            planner.item(Kind::RepositoryWithdrawn, rid, rid, None, []);
            if let Some(cursor) = planner.after.repositories.get_mut(rid) {
                cursor.listed = false;
            }
        }
    }

    let level = |metric: &str, scope: &str, value, status, source: &str, attributes| StateRow {
        day: context.day,
        collected_at: context.collected_at.clone(),
        metric: metric.into(),
        scope: scope.into(),
        value,
        status,
        source: source.into(),
        attributes,
    };
    let entries = || listed.iter().map(|(_, entry)| *entry);
    let identities: BTreeSet<&str> = entries()
        .flat_map(|entry| entry.delegates.iter().map(|delegate| delegate.id.as_str()))
        .collect();
    let mut state = vec![
        level(
            "seed.repositories",
            node,
            Some(count(listed.len())),
            Status::Ok,
            "seed listing",
            BTreeMap::new(),
        ),
        level(
            "seed.identities",
            node,
            Some(count(identities.len())),
            Status::Ok,
            "seed listing",
            BTreeMap::new(),
        ),
    ];
    for (kind, metric) in [("issues", "seed.issues"), ("patches", "seed.patches")] {
        let mut sum = 0;
        let mut status = Status::Ok;
        for entry in entries() {
            let reported = if kind == "issues" {
                entry.issues
            } else {
                entry.patches
            };
            match reported {
                Some(value) => sum += value,
                None => {
                    status = Status::Incomplete;
                    planner
                        .detail
                        .push(format!("seed {}: no {kind} count listed", entry.rid));
                }
            }
        }
        state.push(level(
            metric,
            node,
            Some(sum),
            status,
            "seed listing",
            BTreeMap::new(),
        ));
    }
    for entry in entries() {
        let status = match entry.seeding {
            Some(_) => Status::Ok,
            None => {
                planner
                    .detail
                    .push(format!("seed {}: no seeding count listed", entry.rid));
                Status::Failed
            }
        };
        state.push(level(
            "seed.seeders",
            &entry.rid,
            entry.seeding,
            status,
            "seed listing",
            BTreeMap::new(),
        ));
    }

    let mirrors = if planner.mirrored == listed.len() && planner.gapped == 0 {
        Status::Ok
    } else if planner.mirrored == 0 {
        Status::Failed
    } else {
        Status::Incomplete
    };
    let seed = if state
        .iter()
        .any(|row| row.metric.starts_with("seed.") && row.status != Status::Ok)
    {
        planner.seed.max(Status::Incomplete)
    } else {
        planner.seed
    };
    let mut sources =
        BTreeMap::from([("seed".to_string(), seed), ("mirrors".to_string(), mirrors)]);
    if let Some(site) = &context.site {
        let status = match &site.statistics {
            Some(statistics) => {
                let attributes =
                    BTreeMap::from([("generated_at".to_string(), json!(statistics.generated_at))]);
                for (metric, value) in SITE_METRICS.into_iter().zip(site_values(statistics)) {
                    state.push(level(
                        metric,
                        context.site_url,
                        Some(value),
                        Status::Ok,
                        "site capture",
                        attributes.clone(),
                    ));
                }
                Status::Ok
            }
            None => {
                for metric in SITE_METRICS {
                    state.push(level(
                        metric,
                        context.site_url,
                        None,
                        Status::Failed,
                        "site capture",
                        BTreeMap::new(),
                    ));
                }
                planner.detail.push(format!(
                    "site: {}",
                    site.problem.as_deref().unwrap_or("stats.json unavailable")
                ));
                Status::Failed
            }
        };
        sources.insert("site".to_string(), status);
    }

    let mut detail = Vec::new();
    if context.replayed {
        detail.push("replayed".to_string());
    }
    detail.append(&mut planner.detail);
    Ok(Plan {
        collection: Some(CollectionRow {
            day: context.day,
            collected_at: context.collected_at.clone(),
            node: node.clone(),
            collector: format!("gazette {}", env!("CARGO_PKG_VERSION")),
            codebook: codebook_hash(),
            baseline: reference.clone(),
            previous: context.previous.clone(),
            sources,
            detail,
        }),
        ledger: planner.ledger,
        state,
        after: planner.after,
        retire: None,
        offsets: BTreeMap::new(),
    })
}

struct Planner<'a> {
    store: &'a Store,
    reference: &'a Ref,
    day: EditionDate,
    node: &'a str,
    ledger: Vec<LedgerRow>,
    detail: Vec<String>,
    after: Bookmarks,
    /// Baselines the bookmarks name, read once each.
    baselines: BTreeMap<Ref, Baseline>,
    /// What the baseline's capture recorded it could not observe.
    gaps: &'a [Gap],
    seed: Status,
    /// Listed repositories whose commit rows were written.
    mirrored: usize,
    /// Of those, the repositories whose mirror lacks a listed head.
    gapped: usize,
}

impl Planner<'_> {
    fn item<const N: usize>(
        &mut self,
        kind: Kind,
        subject: &str,
        id: &str,
        occurred: Option<String>,
        attributes: [(&str, Value); N],
    ) {
        self.ledger.push(LedgerRow {
            observed: self.day,
            kind,
            subject: subject.into(),
            id: id.into(),
            occurred,
            attributes: attributes
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        });
    }

    /// Adds one listed repository's rows: itself, its identities, tags,
    /// commits, issues and patches.
    fn repository(&mut self, repository: &Repository, entry: &Listed) {
        let rid = entry.rid.as_str();
        let mut cursor = match self.after.repositories.get(rid).cloned() {
            None => {
                let delegates: Vec<&str> = entry
                    .delegates
                    .iter()
                    .map(|delegate| delegate.id.as_str())
                    .collect();
                self.item(
                    Kind::RepositoryObserved,
                    rid,
                    rid,
                    None,
                    [
                        ("name", json!(entry.name)),
                        ("default_branch", json!(entry.default_branch)),
                        ("visibility", json!(entry.visibility)),
                        ("delegates", json!(delegates)),
                    ],
                );
                RepositoryCursor::default()
            }
            Some(cursor) => {
                if !cursor.listed {
                    self.item(Kind::RepositoryReturned, rid, rid, None, []);
                }
                cursor
            }
        };
        cursor.listed = true;

        for delegate in &entry.delegates {
            if self.after.identities.insert(delegate.id.clone()) {
                self.item(
                    Kind::IdentityObserved,
                    self.node,
                    &delegate.id,
                    None,
                    [("alias", json!(delegate.alias)), ("repository", json!(rid))],
                );
            }
        }

        let retrieval = &repository.retrieval;
        if retrieval.outcome != RetrievalOutcome::Failed {
            for (name, target) in &retrieval.tags {
                if cursor.tags.insert(name.clone()) {
                    self.item(
                        Kind::TagObserved,
                        rid,
                        name,
                        None,
                        [("target", json!(target))],
                    );
                }
            }
        }

        match self.commits(repository, entry, &cursor) {
            Ok(commits) => {
                for commit in commits {
                    self.item(
                        Kind::CommitObserved,
                        rid,
                        &commit.sha,
                        Some(commit.authored_at),
                        [
                            ("author_name", json!(commit.author_name)),
                            ("author_email", json!(commit.author_email)),
                            ("head", json!(commit.head)),
                        ],
                    );
                }
                cursor.heads = retrieval.heads.clone();
                self.mirrored += 1;
                if retrieval.outcome == RetrievalOutcome::FetchedWithGaps {
                    self.gapped += 1;
                    let heads: Vec<String> = self
                        .gaps
                        .iter()
                        .filter_map(|gap| match gap {
                            Gap::HeadNotRetrieved {
                                rid: gapped,
                                name,
                                commit,
                            } if gapped == rid => Some(format!("{name} at {commit}")),
                            _ => None,
                        })
                        .collect();
                    self.detail.push(format!(
                        "mirrors {rid}: heads not retrieved: {}",
                        heads.join(", ")
                    ));
                }
            }
            Err(problem) => self.detail.push(format!("mirrors {rid}: {problem}")),
        }

        for (kind, observed, changed) in ACTIVITY {
            let Some(activity) = repository
                .activity
                .get(kind)
                .filter(|activity| activity.complete)
            else {
                self.seed = Status::Incomplete;
                self.detail
                    .push(format!("seed {rid} {kind}: listing incomplete"));
                continue;
            };
            let read = reading::activity_items(self.store, kind, activity).and_then(|current| {
                let previous = match cursor.activity.get(kind) {
                    Some(covered) => self.states(covered, rid, kind)?,
                    None => BTreeMap::new(),
                };
                Ok((current, previous))
            });
            // The kind's bookmark stays, so the next collection reads it again.
            let (current, previous) = match read {
                Ok(read) => read,
                Err(error) => {
                    self.seed = Status::Incomplete;
                    self.detail.push(format!("seed {rid} {kind}: {error}"));
                    continue;
                }
            };
            if current.skipped > 0 {
                self.seed = Status::Incomplete;
                self.detail.push(format!(
                    "seed {rid} {kind}: {} entries without an id or state were skipped",
                    current.skipped
                ));
            }
            let mut untimed = Vec::new();
            let mut seen = BTreeSet::new();
            for item in current.items {
                if !seen.insert(item.id.clone()) {
                    continue;
                }
                match previous.get(&item.id) {
                    None => {
                        if item.unreadable_timestamp {
                            untimed.push(item.id.clone());
                        }
                        self.item(
                            observed,
                            rid,
                            &item.id,
                            item.occurred,
                            [("state", json!(item.state))],
                        );
                    }
                    Some(state) if *state != item.state => {
                        self.item(
                            changed,
                            rid,
                            &item.id,
                            None,
                            [("from", json!(state)), ("to", json!(item.state))],
                        );
                    }
                    Some(_) => {}
                }
            }
            if !untimed.is_empty() {
                self.seed = Status::Incomplete;
                self.detail.push(format!(
                    "seed {rid} {kind}: {} entries have a timestamp that is not whole seconds in range, so occurred is null: {}",
                    untimed.len(),
                    untimed.join(", ")
                ));
            }
            cursor
                .activity
                .insert(kind.to_string(), self.reference.clone());
        }

        self.after.repositories.insert(rid.to_string(), cursor);
    }

    /// The commits beyond the cursor's heads, or why they could not be read.
    fn commits(
        &self,
        repository: &Repository,
        entry: &Listed,
        cursor: &RepositoryCursor,
    ) -> std::result::Result<Vec<reading::NewCommit>, String> {
        let retrieval = &repository.retrieval;
        if retrieval.outcome == RetrievalOutcome::Failed {
            return Err(retrieval
                .error
                .clone()
                .unwrap_or_else(|| "the mirror was not fetched".into()));
        }
        let source = retrieval
            .source
            .as_ref()
            .ok_or_else(|| "the baseline names no mirror".to_string())?;
        let mut heads: Vec<(String, String)> = retrieval
            .heads
            .iter()
            .map(|(name, commit)| (name.clone(), commit.clone()))
            .collect();
        heads.sort_by_key(|(name, _)| entry.default_branch.as_deref() != Some(name.as_str()));
        let exclude: Vec<String> = cursor.heads.values().cloned().collect();
        reading::new_commits(&self.store.path(source), &heads, &exclude)
            .map_err(|error| error.to_string())
    }

    /// Each item's state on the pages of the baseline the cursor last covered.
    fn states(&mut self, covered: &Ref, rid: &str, kind: &str) -> Result<BTreeMap<String, String>> {
        let store = self.store;
        if !self.baselines.contains_key(covered) {
            let baseline = observe::read_baseline(store, covered)?;
            self.baselines.insert(covered.clone(), baseline);
        }
        let Some(activity) = self.baselines[covered]
            .manifest
            .repositories
            .get(rid)
            .and_then(|repository| repository.activity.get(kind))
        else {
            return Ok(BTreeMap::new());
        };
        Ok(reading::activity_items(store, kind, activity)?
            .items
            .into_iter()
            .map(|item| (item.id, item.state))
            .collect())
    }
}

fn count(value: usize) -> u64 {
    u64::try_from(value).expect("a count fits in u64")
}

pub(super) const SITE_METRICS: [&str; 6] = [
    "site.identities",
    "site.repositories",
    "site.issues",
    "site.commits",
    "site.patches",
    "site.releases",
];

/// The published figures in the order of `SITE_METRICS`.
pub(super) fn site_values(statistics: &Statistics) -> [u64; 6] {
    [
        statistics.identities,
        statistics.repositories,
        statistics.issues,
        statistics.commits,
        statistics.patches,
        statistics.releases,
    ]
}
