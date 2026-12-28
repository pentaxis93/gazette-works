mod support;

use gazette::collect::{self, SiteCapture, Statistics};
use gazette::config::Config;
use gazette::ids::EditionDate;
use gazette::newsroom::Newsroom;
use gazette::observe::{self, Activity};
use gazette::statistics::planning::{self, Context, SiteFigures};
use gazette::statistics::rows::{
    self, Bookmarks, CollectionRow, LedgerRow, Plan, StateRow, Status,
};
use gazette::statistics::{self, reading, series};
use gazette::store::{Ref, Store};
use gazette_fakes::seed::{DELEGATE, NODE_ID, RID};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use support::World;

fn open(world: &World) -> (Config, Newsroom) {
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    (config, newsroom)
}

fn client() -> reqwest::blocking::Client {
    gazette::http::client().unwrap()
}

#[test]
fn new_commits_list_descendants_before_ancestors_when_timestamps_match() {
    let dir = tempfile::tempdir().unwrap();
    let mirror = dir.path();
    gazette::git::git(mirror, &["init", "-q", "-b", "main"]).unwrap();
    let tree = gazette::git::git(mirror, &["write-tree"]).unwrap();
    let tree = String::from_utf8(tree).unwrap();
    let commit = |message: &str, parents: &[&str]| {
        let mut args = vec!["commit-tree", tree.trim(), "-m", message];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        let date = std::ffi::OsStr::new("2026-10-22T00:00:00Z");
        let bytes = gazette::git::git_with(
            mirror,
            &args,
            &[("GIT_AUTHOR_DATE", date), ("GIT_COMMITTER_DATE", date)],
            None,
        )
        .unwrap();
        String::from_utf8(bytes).unwrap().trim().to_string()
    };
    let root = commit("Root", &[]);
    let first = commit("First", &[&root]);
    let second = commit("Second", &[&first]);
    let third = commit("Third", &[&second]);
    let side = commit("Side", &[&root]);
    let merge = commit("Merge", &[&third, &side]);

    let commits =
        reading::new_commits(mirror, &[("refs/heads/main".into(), merge.clone())], &[]).unwrap();

    let listed: Vec<&str> = commits.iter().map(|c| c.sha.as_str()).collect();
    let at = |sha: &str| listed.iter().position(|listed| *listed == sha).unwrap();
    assert_eq!(listed.len(), 6);
    for (child, parent) in [
        (&merge, &third),
        (&merge, &side),
        (&third, &second),
        (&second, &first),
        (&first, &root),
        (&side, &root),
    ] {
        assert!(at(child) < at(parent), "{child} is listed after {parent}");
    }
}

#[test]
fn new_commits_are_listed_from_the_heads_once_and_a_vanished_exclusion_is_dropped() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let second = world.seed.commit(RID);
    let (config, newsroom) = open(&world);
    observe::capture(&config.seed, newsroom.store(), &client()).unwrap();
    let mirror = world.newsroom.join("sources").join(RID);
    let main = ("refs/heads/main".to_string(), second.clone());
    let all = reading::new_commits(&mirror, std::slice::from_ref(&main), &[]).unwrap();
    assert_eq!(
        all.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>(),
        [second.as_str(), first.as_str()]
    );
    assert_eq!(
        (
            all[0].author_name.as_str(),
            all[0].author_email.as_str(),
            all[0].head.as_str()
        ),
        ("Fixture", "fixture@example.invalid", "refs/heads/main")
    );
    assert!(all[0].authored_at.starts_with("20"));
    let since = reading::new_commits(
        &mirror,
        std::slice::from_ref(&main),
        std::slice::from_ref(&first),
    )
    .unwrap();
    assert_eq!(since.len(), 1);
    assert_eq!(since[0].sha, second);
    let gone =
        reading::new_commits(&mirror, std::slice::from_ref(&main), &["0".repeat(40)]).unwrap();
    assert_eq!(gone.len(), 2);
    let twice = reading::new_commits(
        &mirror,
        &[main.clone(), ("refs/heads/other".into(), second.clone())],
        &[],
    )
    .unwrap();
    assert_eq!(
        twice.len(),
        2,
        "a commit reachable from two heads is listed under the first"
    );
    assert!(twice.iter().all(|commit| commit.head == "refs/heads/main"));
    let ordered = reading::new_commits(
        &mirror,
        &[("refs/heads/other".into(), first.clone()), main.clone()],
        &[],
    )
    .unwrap();
    assert_eq!(
        ordered
            .iter()
            .map(|commit| (commit.sha.as_str(), commit.head.as_str()))
            .collect::<Vec<_>>(),
        [
            (first.as_str(), "refs/heads/other"),
            (second.as_str(), "refs/heads/main")
        ]
    );
    assert!(
        reading::new_commits(&mirror, &[main], &[second])
            .unwrap()
            .is_empty()
    );
    assert!(reading::new_commits(&mirror, &[], &[]).unwrap().is_empty());
    let missing = reading::new_commits(&mirror, &[("refs/heads/x".into(), "1".repeat(40))], &[]);
    let error = missing
        .err()
        .expect("a missing head is an error")
        .to_string();
    assert!(error.contains("refs/heads/x"), "{error}");
}

fn evidence(store: &Store, value: Value) -> Ref {
    let bytes = gazette::json::to_bytes(&value);
    let file = Ref::new(format!("evidence/{}", gazette::json::sha256_hex(&bytes))).unwrap();
    store.write_once(&file, &bytes).unwrap();
    file
}

#[test]
fn the_listing_and_activity_pages_are_read_from_the_baselines_evidence() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.activity.insert(format!("{RID}/issues"), vec![json!([
            {"id": "11".repeat(20), "state": {"status": "open"}, "discussion": [{"timestamp": 1792074359}, {"timestamp": 1792074000}]},
            {"title": "no id"}
        ])]);
        state.activity.insert(format!("{RID}/patches"), vec![json!([
            {"id": "22".repeat(20), "state": {"status": "merged"}, "revisions": [{"timestamp": 1792140921}]}
        ])]);
    });
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let reference = observe::capture(&config.seed, store, &client()).unwrap();
    let baseline = observe::read_baseline(store, &reference).unwrap();
    let listed = reading::listing(store, &baseline).unwrap();
    let repo = &listed[RID];
    assert_eq!(repo.rid, RID);
    assert_eq!(repo.name.as_deref(), Some("fixture"));
    assert_eq!(repo.default_branch.as_deref(), Some("refs/heads/main"));
    assert_eq!(repo.visibility.as_deref(), Some("public"));
    assert_eq!(repo.delegates[0].id, DELEGATE);
    assert_eq!(repo.delegates[0].alias.as_deref(), Some("fixture"));
    assert_eq!(
        (repo.seeding, repo.issues, repo.patches),
        (Some(3), Some(2), Some(1))
    );
    assert!(baseline.manifest.repositories[RID].activity["issues"].complete);
    assert!(baseline.manifest.repositories[RID].activity["patches"].complete);
    let issues = reading::activity_items(
        store,
        "issues",
        &baseline.manifest.repositories[RID].activity["issues"],
    )
    .unwrap();
    assert_eq!(issues.skipped, 1);
    assert_eq!(issues.items.len(), 1);
    assert_eq!(issues.items[0].id, "11".repeat(20));
    assert_eq!(
        issues.items[0].occurred.as_deref(),
        Some("2026-10-15T14:20:00Z")
    );
    assert_eq!(issues.items[0].state, "open");
    let patches = reading::activity_items(
        store,
        "patches",
        &baseline.manifest.repositories[RID].activity["patches"],
    )
    .unwrap();
    assert_eq!(patches.items[0].id, "22".repeat(20));
    assert_eq!(patches.items[0].state, "merged");
    assert_eq!(
        patches.items[0].occurred.as_deref(),
        Some("2026-10-16T08:55:21Z")
    );
}

#[test]
fn listing_keeps_the_first_valid_repository_from_successful_listing_pages() {
    let world = World::new();
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let reference = observe::capture(&config.seed, store, &client()).unwrap();
    let mut baseline = observe::read_baseline(store, &reference).unwrap();
    let template = baseline.manifest.responses[0].clone();
    baseline.manifest.responses.clear();
    let prefix = format!("{}/api/v1/repos", config.seed.base_url);
    for (url, status, page) in [
        (
            format!("{prefix}?page=0"),
            503,
            json!([{"rid": RID, "name": "failed"}]),
        ),
        (
            format!("{prefix}/{RID}/issues?page=0"),
            200,
            json!([{"rid": RID, "name": "activity"}]),
        ),
        (
            format!("{prefix}?page=0"),
            200,
            json!([
                {"rid": "rad:invalid", "name": "invalid"},
                {"name": "no rid"},
                {"rid": RID, "name": "top level", "delegates": [DELEGATE, {"id": "did:key:other"}],
                 "issues": {"open": 2, "closed": 1},
                 "payloads": {"xyz.radicle.project": {"meta": {"issues": {"open": 99}, "patches": {"open": 4}}}}}
            ]),
        ),
        (
            format!("{prefix}?page=1"),
            200,
            json!([{"rid": RID, "name": "duplicate", "seeding": 50}]),
        ),
    ] {
        let file = evidence(store, page);
        let mut response = template.clone();
        response.url = url;
        response.status = status;
        response.sha256 = file.file_name().to_string();
        response.evidence = file;
        baseline.manifest.responses.push(response);
    }
    let listed = reading::listing(store, &baseline).unwrap();
    assert_eq!(listed.len(), 1);
    let repo = &listed[RID];
    assert_eq!(repo.name.as_deref(), Some("top level"));
    assert_eq!(repo.default_branch, None);
    assert_eq!(repo.visibility, None);
    assert_eq!(repo.seeding, None);
    assert_eq!((repo.issues, repo.patches), (Some(3), Some(4)));
    assert_eq!(repo.delegates.len(), 2);
    assert_eq!(repo.delegates[0].id, DELEGATE);
    assert_eq!(repo.delegates[0].alias, None);
    assert_eq!(repo.delegates[1].id, "did:key:other");
    assert_eq!(repo.delegates[1].alias, None);
}

#[test]
fn activity_reads_every_page_and_skips_entries_missing_an_id_or_status() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let first = evidence(
        &store,
        json!([
            {"id": "first", "state": {"status": "open"}},
            {"state": {"status": "open"}},
            {"id": "missing status"}
        ]),
    );
    let second = evidence(
        &store,
        json!([
            {"id": "second", "state": {"status": "closed"}, "discussion": [{"timestamp": 0}], "revisions": [{"timestamp": 1792140921}, {"timestamp": 1792074000}]}
        ]),
    );
    let activity = Activity {
        complete: true,
        returned: 4,
        responses: vec![
            first.file_name().to_string(),
            second.file_name().to_string(),
        ],
    };
    let result = reading::activity_items(&store, "patches", &activity).unwrap();
    assert_eq!(result.skipped, 2);
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.items[0].id, "first");
    assert_eq!(result.items[0].occurred, None);
    assert_eq!(result.items[1].id, "second");
    assert_eq!(result.items[1].state, "closed");
    assert_eq!(
        result.items[1].occurred.as_deref(),
        Some("2026-10-15T14:20:00Z")
    );
    assert!(result.items.iter().all(|item| !item.unreadable_timestamp));
}

#[test]
fn activity_leaves_occurred_null_when_any_timestamp_is_not_whole_seconds_in_range() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let page = evidence(
        &store,
        json!([
            {"id": "milliseconds", "state": {"status": "open"}, "discussion": [{"timestamp": 1792074359000_i64}]},
            {"id": "fraction", "state": {"status": "open"}, "discussion": [{"timestamp": 1792074000}, {"timestamp": 1.5}]},
            {"id": "text", "state": {"status": "open"}, "discussion": [{"timestamp": "yesterday"}]},
            {"id": "seconds", "state": {"status": "open"}, "discussion": [{"timestamp": 1792074000}, {}]}
        ]),
    );
    let activity = Activity {
        complete: true,
        returned: 4,
        responses: vec![page.file_name().to_string()],
    };
    let result = reading::activity_items(&store, "issues", &activity).unwrap();
    assert_eq!(result.skipped, 0);
    let read: Vec<(&str, Option<&str>, bool)> = result
        .items
        .iter()
        .map(|item| {
            (
                item.id.as_str(),
                item.occurred.as_deref(),
                item.unreadable_timestamp,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("milliseconds", None, true),
            ("fraction", None, true),
            ("text", None, true),
            ("seconds", Some("2026-10-15T14:20:00Z"), false),
        ]
    );
}

#[test]
fn the_seed_infers_listing_counts_only_when_neither_location_has_a_usable_count() {
    let world = World::new();
    let client = client();
    for kind in ["issues", "patches"] {
        for (top, meta, inferred) in [
            (None, None, true),
            (Some(json!(null)), None, true),
            (Some(json!({})), None, true),
            (None, Some(json!(null)), true),
            (None, Some(json!({})), true),
            (Some(json!(null)), Some(json!({})), true),
            (Some(json!({"open": "2"})), None, true),
            (Some(json!({"open": 2, "closed": null})), None, true),
            (Some(json!({"open": -1})), None, true),
            (Some(json!({"open": 0})), None, false),
            (
                Some(json!({"open": 7, "closed": 2})),
                Some(json!(null)),
                false,
            ),
            (None, Some(json!({"open": 0})), false),
            (
                Some(json!(null)),
                Some(json!({"open": 7, "closed": 2})),
                false,
            ),
            (Some(json!({"open": 7})), Some(json!({"closed": 9})), false),
        ] {
            let mut entry = json!({"rid": RID});
            if let Some(count) = &top {
                entry[kind] = count.clone();
            }
            if let Some(count) = &meta {
                entry["payloads"]["xyz.radicle.project"]["meta"][kind] = count.clone();
            }
            world.seed.update(|state| {
                state.listing = vec![json!([entry])];
                state.activity.insert(
                    format!("{RID}/{kind}"),
                    vec![
                        json!([{"id": "one"}, {"id": "two"}]),
                        json!([{"id": "three"}]),
                    ],
                );
            });
            let bytes = client
                .get(format!("{}/api/v1/repos?page=0", world.seed.url()))
                .send()
                .unwrap()
                .bytes()
                .unwrap();
            let response: Value = serde_json::from_slice(&bytes).unwrap();
            let repo = &response[0];
            assert_eq!(repo.get(kind), top.as_ref());
            let expected = if inferred {
                Some(json!({"open": 3}))
            } else {
                meta.clone()
            };
            assert_eq!(
                repo.pointer(&format!("/payloads/xyz.radicle.project/meta/{kind}")),
                expected.as_ref(),
                "{kind}: top={top:?}, meta={meta:?}"
            );
        }
    }
}

const SITE: &str = "https://weforge.example.invalid/";

fn figures() -> SiteFigures {
    SiteFigures {
        statistics: Some(Statistics {
            generated_at: "2026-10-21T23:00:00Z".into(),
            identities: 4,
            repositories: 1,
            issues: 1,
            commits: 2,
            patches: 1,
            releases: 0,
        }),
        problem: None,
    }
}

/// Captures the seed and plans the baseline against `before`.
fn capture_and_plan(
    config: &Config,
    newsroom: &Newsroom,
    before: &Bookmarks,
    site: Option<SiteFigures>,
) -> (Ref, Plan) {
    let store = newsroom.store();
    let reference = observe::capture(&config.seed, store, &client()).unwrap();
    let baseline = observe::read_baseline(store, &reference).unwrap();
    let context = Context {
        day: "2026-10-22".parse().unwrap(),
        collected_at: "2026-10-22T00:04:11Z".into(),
        site_url: SITE,
        previous: None,
        site,
        replayed: false,
    };
    let plan = planning::plan(store, &context, &reference, &baseline, before).unwrap();
    (reference, plan)
}

fn kinds(plan: &Plan) -> Vec<&'static str> {
    plan.ledger.iter().map(|row| row.kind.name()).collect()
}

fn state<'a>(plan: &'a Plan, metric: &str) -> Vec<&'a StateRow> {
    plan.state
        .iter()
        .filter(|row| row.metric == metric)
        .collect()
}

fn activity_page(id: &str, status: &str) -> Value {
    json!([{"id": id, "state": {"status": status}, "discussion": [{"timestamp": 1792074000}], "revisions": [{"timestamp": 1792074000}]}])
}

#[test]
fn a_first_plan_observes_everything_the_seed_lists_and_a_second_adds_only_what_is_new() {
    let world = World::new();
    let issue = "11".repeat(20);
    let patch = "22".repeat(20);
    let first = world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state
            .activity
            .insert(format!("{RID}/issues"), vec![activity_page(&issue, "open")]);
        state.activity.insert(
            format!("{RID}/patches"),
            vec![activity_page(&patch, "open")],
        );
    });
    world.seed.tag(RID, "v1");
    let (config, newsroom) = open(&world);
    let (reference, plan) =
        capture_and_plan(&config, &newsroom, &Bookmarks::default(), Some(figures()));
    assert_eq!(
        kinds(&plan),
        [
            "repository.observed",
            "identity.observed",
            "tag.observed",
            "commit.observed",
            "issue.observed",
            "patch.observed"
        ]
    );
    let day = "2026-10-22".parse().unwrap();
    assert!(plan.ledger.iter().all(|row| row.observed == day));
    let repository = &plan.ledger[0];
    assert_eq!(
        (repository.subject.as_str(), repository.id.as_str()),
        (RID, RID)
    );
    assert_eq!(repository.occurred, None);
    assert_eq!(
        repository.attributes,
        BTreeMap::from([
            ("name".to_string(), json!("fixture")),
            ("default_branch".to_string(), json!("refs/heads/main")),
            ("visibility".to_string(), json!("public")),
            ("delegates".to_string(), json!([DELEGATE])),
        ])
    );
    let identity = &plan.ledger[1];
    assert_eq!(
        (identity.subject.as_str(), identity.id.as_str()),
        (NODE_ID, DELEGATE)
    );
    assert_eq!(
        identity.attributes,
        BTreeMap::from([
            ("alias".to_string(), json!("fixture")),
            ("repository".to_string(), json!(RID)),
        ])
    );
    let tag = &plan.ledger[2];
    assert_eq!(
        (tag.subject.as_str(), tag.id.as_str()),
        (RID, "refs/tags/v1")
    );
    assert_eq!(tag.attributes["target"], json!(first));
    let commit = &plan.ledger[3];
    assert_eq!(
        (commit.subject.as_str(), commit.id.as_str()),
        (RID, first.as_str())
    );
    assert!(commit.occurred.as_deref().unwrap().starts_with("20"));
    assert_eq!(
        commit.attributes,
        BTreeMap::from([
            ("author_name".to_string(), json!("Fixture")),
            ("author_email".to_string(), json!("fixture@example.invalid")),
            ("head".to_string(), json!("refs/heads/main")),
        ])
    );
    for (row, id) in [(&plan.ledger[4], &issue), (&plan.ledger[5], &patch)] {
        assert_eq!((row.subject.as_str(), row.id.as_str()), (RID, id.as_str()));
        assert_eq!(row.occurred.as_deref(), Some("2026-10-15T14:20:00Z"));
        assert_eq!(
            row.attributes,
            BTreeMap::from([("state".to_string(), json!("open"))])
        );
    }

    let metrics: Vec<&str> = plan.state.iter().map(|row| row.metric.as_str()).collect();
    assert_eq!(
        metrics,
        [
            "seed.repositories",
            "seed.identities",
            "seed.issues",
            "seed.patches",
            "seed.seeders",
            "site.identities",
            "site.repositories",
            "site.issues",
            "site.commits",
            "site.patches",
            "site.releases"
        ]
    );
    let values: Vec<Option<u64>> = plan.state.iter().map(|row| row.value).collect();
    assert_eq!(values, [1, 1, 1, 1, 3, 4, 1, 1, 2, 1, 0].map(Some));
    assert!(plan.state.iter().all(|row| row.status == Status::Ok
        && row.day == day
        && row.collected_at == "2026-10-22T00:04:11Z"));
    for row in &plan.state[..4] {
        assert_eq!(
            (row.scope.as_str(), row.source.as_str()),
            (NODE_ID, "seed listing")
        );
        assert!(row.attributes.is_empty());
    }
    assert_eq!(plan.state[4].scope, RID);
    for row in &plan.state[5..] {
        assert_eq!(
            (row.scope.as_str(), row.source.as_str()),
            (SITE, "site capture")
        );
        assert_eq!(
            row.attributes,
            BTreeMap::from([("generated_at".to_string(), json!("2026-10-21T23:00:00Z"))])
        );
    }

    let collection = plan.collection.as_ref().unwrap();
    assert_eq!(
        collection.sources,
        BTreeMap::from([
            ("seed".to_string(), Status::Ok),
            ("mirrors".to_string(), Status::Ok),
            ("site".to_string(), Status::Ok),
        ])
    );
    assert!(
        collection.collector.starts_with("gazette "),
        "{}",
        collection.collector
    );
    assert_eq!(collection.codebook, gazette::statistics::codebook_hash());
    assert_eq!(collection.node, NODE_ID);
    assert_eq!(collection.baseline, reference);
    assert_eq!(collection.previous, None);
    assert!(collection.detail.is_empty(), "{:?}", collection.detail);
    assert_eq!(plan.retire, None);
    let bookmark = &plan.after.repositories[RID];
    assert!(bookmark.listed);
    assert_eq!(
        bookmark.heads,
        BTreeMap::from([("refs/heads/main".to_string(), first.clone())])
    );
    assert_eq!(bookmark.activity["issues"], reference);
    assert_eq!(bookmark.activity["patches"], reference);
    assert!(bookmark.tags.contains("refs/tags/v1"));
    assert!(plan.after.identities.contains(DELEGATE));

    let second = world.seed.commit(RID);
    world.seed.update(|state| {
        state.activity.insert(
            format!("{RID}/issues"),
            vec![activity_page(&issue, "closed")],
        );
    });
    let (_, next) = capture_and_plan(&config, &newsroom, &plan.after, Some(figures()));
    assert_eq!(kinds(&next), ["commit.observed", "issue.changed"]);
    assert_eq!(next.ledger[0].id, second);
    assert_eq!(next.ledger[1].id, issue);
    assert_eq!(next.ledger[1].occurred, None);
    assert_eq!(
        next.ledger[1].attributes,
        BTreeMap::from([
            ("from".to_string(), json!("open")),
            ("to".to_string(), json!("closed")),
        ])
    );
}

#[test]
fn a_withdrawn_repository_is_recorded_and_returns() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let (_, first) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), None);
    world.seed.update(|state| state.listing[0] = json!([]));
    let (_, withdrawn) = capture_and_plan(&config, &newsroom, &first.after, None);
    assert_eq!(kinds(&withdrawn), ["repository.withdrawn"]);
    assert_eq!(
        (
            withdrawn.ledger[0].subject.as_str(),
            withdrawn.ledger[0].id.as_str()
        ),
        (RID, RID)
    );
    assert!(withdrawn.ledger[0].attributes.is_empty());
    assert_eq!(state(&withdrawn, "seed.repositories")[0].value, Some(0));
    assert!(state(&withdrawn, "seed.seeders").is_empty());
    assert!(!withdrawn.after.repositories[RID].listed);
    assert_eq!(
        withdrawn.after.repositories[RID].heads,
        first.after.repositories[RID].heads
    );
    assert!(
        !withdrawn
            .collection
            .as_ref()
            .unwrap()
            .sources
            .contains_key("site")
    );

    world
        .seed
        .update(|state| state.listing[0] = json!([gazette_fakes::seed::listing(RID, &head)]));
    let (_, returned) = capture_and_plan(&config, &newsroom, &withdrawn.after, None);
    assert_eq!(kinds(&returned), ["repository.returned"]);
    assert!(returned.ledger[0].attributes.is_empty());
    assert!(returned.after.repositories[RID].listed);
}

#[test]
fn a_failed_mirror_keeps_its_heads_and_the_next_plan_writes_the_commits_once() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let (_, first) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), None);
    let one = world.seed.commit(RID);
    let two = world.seed.commit(RID);
    world
        .seed
        .update(|state| state.failing.push(format!("/{RID}.git/info/refs")));
    let (_, failed) = capture_and_plan(&config, &newsroom, &first.after, None);
    assert!(
        !kinds(&failed).contains(&"commit.observed"),
        "{:?}",
        kinds(&failed)
    );
    let collection = failed.collection.as_ref().unwrap();
    assert_eq!(collection.sources["mirrors"], Status::Failed);
    assert_eq!(collection.sources["seed"], Status::Ok);
    assert!(
        collection
            .detail
            .iter()
            .any(|line| line.starts_with(&format!("mirrors {RID}: "))),
        "{:?}",
        collection.detail
    );
    assert_eq!(
        failed.after.repositories[RID].heads,
        first.after.repositories[RID].heads
    );

    world.seed.update(|state| state.failing.clear());
    let (_, caught_up) = capture_and_plan(&config, &newsroom, &failed.after, None);
    assert_eq!(kinds(&caught_up), ["commit.observed", "commit.observed"]);
    assert_eq!(
        caught_up
            .ledger
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        [two.as_str(), one.as_str()]
    );
    assert_eq!(
        caught_up.collection.as_ref().unwrap().sources["mirrors"],
        Status::Ok
    );
    assert_eq!(
        caught_up.after.repositories[RID].heads,
        BTreeMap::from([("refs/heads/main".to_string(), two)])
    );
}

#[test]
fn missing_counts_and_statistics_are_failed_rows_with_a_reason() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.listing[0][0]
            .as_object_mut()
            .unwrap()
            .remove("seeding");
        state.activity.insert(
            format!("{RID}/issues"),
            vec![json!([{"state": {"status": "open"}}])],
        );
    });
    let (config, newsroom) = open(&world);
    let site = SiteFigures {
        statistics: None,
        problem: Some("stats.json returned HTTP 503".into()),
    };
    let (_, plan) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), Some(site));
    let seeders = state(&plan, "seed.seeders");
    assert_eq!(seeders.len(), 1);
    assert_eq!(
        (seeders[0].value, seeders[0].status),
        (None, Status::Failed)
    );
    let site_rows: Vec<_> = plan
        .state
        .iter()
        .filter(|row| row.metric.starts_with("site."))
        .collect();
    assert_eq!(site_rows.len(), 6);
    assert!(site_rows.iter().all(|row| row.value.is_none()
        && row.status == Status::Failed
        && row.attributes.is_empty()));
    assert!(!kinds(&plan).contains(&"issue.observed"));
    let collection = plan.collection.as_ref().unwrap();
    for line in [
        format!("seed {RID}: no seeding count listed"),
        format!("seed {RID} issues: 1 entries without an id or state were skipped"),
        "site: stats.json returned HTTP 503".to_string(),
    ] {
        assert!(
            collection.detail.contains(&line),
            "{line}: {:?}",
            collection.detail
        );
    }
    assert_eq!(
        collection
            .detail
            .iter()
            .filter(|line| line.starts_with("site"))
            .count(),
        1
    );
    assert_eq!(
        collection.sources,
        BTreeMap::from([
            ("seed".to_string(), Status::Incomplete),
            ("mirrors".to_string(), Status::Ok),
            ("site".to_string(), Status::Failed),
        ])
    );
}

#[test]
fn a_head_the_mirror_did_not_retrieve_leaves_the_mirrors_incomplete() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let unretrieved = "ab".repeat(20);
    world.seed.update(|state| {
        state.listing[0] = json!([gazette_fakes::seed::listing(RID, &unretrieved)]);
    });
    let (config, newsroom) = open(&world);
    let (_, plan) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), None);
    let collection = plan.collection.as_ref().unwrap();
    assert_eq!(collection.sources["mirrors"], Status::Incomplete);
    assert_eq!(
        collection.detail,
        [format!(
            "mirrors {RID}: heads not retrieved: refs/heads/main at {unretrieved}"
        )]
    );
    let commits: Vec<&str> = plan
        .ledger
        .iter()
        .filter(|row| row.kind.name() == "commit.observed")
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(commits, [first.as_str()]);
}

#[test]
fn an_unreadable_earlier_baseline_leaves_the_kind_incomplete_and_keeps_its_bookmark() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let (first_ref, first) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), None);
    let broken = Ref::new(format!("baselines/{}.json", "0".repeat(64))).unwrap();
    newsroom.store().replace(&broken, b"not json").unwrap();
    let mut before = first.after.clone();
    before
        .repositories
        .get_mut(RID)
        .unwrap()
        .activity
        .insert("issues".into(), broken.clone());

    let (second_ref, second) = capture_and_plan(&config, &newsroom, &before, None);

    let collection = second.collection.as_ref().unwrap();
    assert_eq!(collection.sources["seed"], Status::Incomplete);
    assert_eq!(collection.detail.len(), 1, "{:?}", collection.detail);
    assert!(
        collection.detail[0].starts_with(&format!("seed {RID} issues: ")),
        "{:?}",
        collection.detail
    );
    let activity = &second.after.repositories[RID].activity;
    assert_eq!(activity["issues"], broken);
    assert_eq!(activity["patches"], second_ref);
    assert_ne!(second_ref, first_ref);
}

#[test]
fn a_missing_count_alone_leaves_the_seed_incomplete() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.listing[0][0]
            .as_object_mut()
            .unwrap()
            .remove("seeding");
    });
    let (config, newsroom) = open(&world);
    let (_, plan) = capture_and_plan(&config, &newsroom, &Bookmarks::default(), None);
    let collection = plan.collection.as_ref().unwrap();
    assert_eq!(
        collection.detail,
        [format!("seed {RID}: no seeding count listed")]
    );
    assert_eq!(collection.sources["seed"], Status::Incomplete);
    assert_eq!(collection.sources["mirrors"], Status::Ok);
}

/// The collection day a replay of `reference` files under: the UTC date on
/// which its capture ended.
fn capture_day(store: &Store, reference: &Ref) -> EditionDate {
    let ended_at = observe::read_baseline(store, reference)
        .unwrap()
        .manifest
        .ended_at;
    EditionDate::from(ended_at.to_offset(time::UtcOffset::UTC).date())
}

fn collections(store: &Store) -> Vec<CollectionRow> {
    rows::read_rows(store, &Ref::new(statistics::COLLECTIONS).unwrap()).unwrap()
}

fn ledger_ids(store: &Store, kind: &str) -> Vec<String> {
    rows::read_table::<LedgerRow>(store, "ledger")
        .unwrap()
        .into_iter()
        .filter(|row| row.kind.name() == kind)
        .map(|row| row.id)
        .collect()
}

/// Every file under `statistics/`, by its path inside the newsroom.
fn record_files(world: &World) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                files.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(
        &world.newsroom,
        &world.newsroom.join("statistics"),
        &mut files,
    );
    files
}

#[test]
fn the_first_run_replays_every_usable_baseline_in_order_and_imports_the_series() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let a = observe::capture(&config.seed, store, &client()).unwrap();
    world.seed.commit(RID);
    let b = observe::capture(&config.seed, store, &client()).unwrap();
    let series = ["2026-10-18", "2026-10-19"]
        .map(|date| {
            format!(
                "{{\"date\":\"{date}\",\"generated_at\":\"{date}T00:00:00Z\",\"identities\":1,\"repositories\":1,\"issues\":0,\"commits\":5,\"patches\":0,\"releases\":0}}\n"
            )
        })
        .concat();
    std::fs::write(world.newsroom.join("statistics.jsonl"), series).unwrap();
    let site_ref = collect::capture_site(
        &client(),
        &world.site.url(),
        store,
        &Ref::new("days/2026-10-20").unwrap(),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&site_ref).unwrap();
    let date: EditionDate = "2026-10-20".parse().unwrap();

    let lines = statistics::run(store, SITE, &date, &b, Some(&site)).unwrap();

    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        store
            .read(&Ref::new(statistics::CODEBOOK_FILE).unwrap())
            .unwrap(),
        statistics::CODEBOOK.as_bytes()
    );
    let made = collections(store);
    assert_eq!(
        made.iter().map(|row| &row.baseline).collect::<Vec<_>>(),
        [&a, &b]
    );
    assert_eq!(made[0].detail.first().map(String::as_str), Some("replayed"));
    assert_eq!(made[0].day, capture_day(store, &a));
    assert_eq!(made[0].previous, None);
    assert!(!made[0].sources.contains_key("site"));
    assert!(made[1].detail.is_empty(), "{:?}", made[1].detail);
    assert_eq!(made[1].day, date);
    assert_eq!(made[1].previous.as_ref(), Some(&a));
    assert_eq!(made[1].sources["site"], Status::Ok);
    for row in &made {
        assert!(
            row.collected_at.ends_with('Z') && !row.collected_at.contains('.'),
            "{}",
            row.collected_at
        );
    }

    let state = rows::read_table::<StateRow>(store, "state").unwrap();
    for day in ["2026-10-18", "2026-10-19"] {
        let day: EditionDate = day.parse().unwrap();
        let imported: Vec<_> = state.iter().filter(|row| row.day == day).collect();
        assert_eq!(
            imported
                .iter()
                .map(|row| row.metric.as_str())
                .collect::<Vec<_>>(),
            [
                "site.identities",
                "site.repositories",
                "site.issues",
                "site.commits",
                "site.patches",
                "site.releases"
            ]
        );
        for row in imported {
            assert_eq!(row.status, Status::Ok);
            assert_eq!(
                (row.scope.as_str(), row.source.as_str()),
                (SITE, "site capture")
            );
            assert_eq!(
                row.attributes,
                BTreeMap::from([
                    (
                        "generated_at".to_string(),
                        json!(format!("{day}T00:00:00Z"))
                    ),
                    ("imported_from".to_string(), json!("statistics.jsonl")),
                ])
            );
        }
    }
    let commits = state
        .iter()
        .find(|row| row.day.to_string() == "2026-10-18" && row.metric == "site.commits")
        .unwrap();
    assert_eq!(commits.value, Some(5));
    assert!(!world.newsroom.join("statistics.jsonl").exists());
    assert_eq!(ledger_ids(store, "commit.observed").len(), 2);
    assert!(rows::load_cursor(store).unwrap().pending.is_none());
    let cursor = String::from_utf8(world.read("statistics/cursor.json")).unwrap();
    assert!(cursor.contains("\"pending\": null"), "{cursor}");
}

#[test]
fn a_second_run_appends_and_changes_no_earlier_line() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let date: EditionDate = "2026-10-20".parse().unwrap();
    let a = observe::capture(&config.seed, store, &client()).unwrap();
    statistics::run(store, SITE, &date, &a, None).unwrap();
    let mut before = record_files(&world);
    before.remove("statistics/cursor.json");

    world.seed.commit(RID);
    let c = observe::capture(&config.seed, store, &client()).unwrap();
    let next: EditionDate = "2026-10-21".parse().unwrap();
    statistics::run(store, SITE, &next, &c, None).unwrap();
    let after = record_files(&world);
    for (name, bytes) in &before {
        assert!(
            after[name].starts_with(bytes),
            "{name} changed an earlier line"
        );
    }
    assert_eq!(collections(store).len(), 2);

    let lines = statistics::run(store, SITE, &next, &c, None).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(record_files(&world), after);
}

#[test]
fn an_uncovered_baseline_from_an_unfinished_day_is_caught_up_by_the_next_run() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let a = observe::capture(&config.seed, store, &client()).unwrap();
    let lines = statistics::run(store, SITE, &"2026-10-20".parse().unwrap(), &a, None).unwrap();
    assert_eq!(lines, ["site: stats.json unavailable"]);
    let b = observe::capture(&config.seed, store, &client()).unwrap();
    let second = world.seed.commit(RID);
    let c = observe::capture(&config.seed, store, &client()).unwrap();
    statistics::run(store, SITE, &"2026-10-21".parse().unwrap(), &c, None).unwrap();

    let made = collections(store);
    assert_eq!(
        made.iter().map(|row| &row.baseline).collect::<Vec<_>>(),
        [&a, &b, &c]
    );
    assert_eq!(made[1].detail.first().map(String::as_str), Some("replayed"));
    assert_eq!(made[1].previous.as_ref(), Some(&a));
    assert_eq!(made[2].previous.as_ref(), Some(&b));
    assert_eq!(ledger_ids(store, "commit.observed"), [first, second]);
}

#[test]
fn two_usable_baselines_on_one_day_each_get_a_collection_and_the_ledger_grows_once() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let a = observe::capture(&config.seed, store, &client()).unwrap();
    let b = observe::capture(&config.seed, store, &client()).unwrap();
    let day = capture_day(store, &a);
    statistics::run(store, SITE, &day, &b, None).unwrap();

    let made = collections(store);
    assert_eq!(
        made.iter().map(|row| &row.baseline).collect::<Vec<_>>(),
        [&a, &b]
    );
    assert_eq!(made[0].detail.first().map(String::as_str), Some("replayed"));
    assert_ne!(made[1].detail.first().map(String::as_str), Some("replayed"));
    assert!(made.iter().all(|row| row.day == day));
    let state = rows::read_table::<StateRow>(store, "state").unwrap();
    assert_eq!(
        state
            .iter()
            .filter(|row| row.metric == "seed.repositories" && row.day == day)
            .count(),
        2
    );
    assert_eq!(ledger_ids(store, "repository.observed").len(), 1);
    assert_eq!(ledger_ids(store, "commit.observed").len(), 1);
}

#[test]
fn a_timestamp_in_milliseconds_leaves_occurred_null_and_the_record_continues() {
    let world = World::new();
    let issue = "33".repeat(20);
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.activity.insert(
            format!("{RID}/issues"),
            vec![json!([{"id": issue, "state": {"status": "open"}, "discussion": [{"timestamp": 1_792_074_359_000_i64}]}])],
        );
    });
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let a = observe::capture(&config.seed, store, &client()).unwrap();

    let lines = statistics::run(store, SITE, &"2026-10-20".parse().unwrap(), &a, None).unwrap();

    assert_eq!(lines, ["site: stats.json unavailable"]);
    let made = collections(store);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].sources["seed"], Status::Incomplete);
    assert_eq!(
        made[0].detail,
        [
            format!(
                "seed {RID} issues: 1 entries have a timestamp that is not whole seconds in range, so occurred is null: {issue}"
            ),
            "site: stats.json unavailable".to_string()
        ]
    );
    let issues: Vec<LedgerRow> = rows::read_table::<LedgerRow>(store, "ledger")
        .unwrap()
        .into_iter()
        .filter(|row| row.kind.name() == "issue.observed")
        .collect();
    assert_eq!(issues.len(), 1);
    assert_eq!(
        (issues[0].id.as_str(), &issues[0].occurred),
        (issue.as_str(), &None)
    );

    let b = observe::capture(&config.seed, store, &client()).unwrap();
    statistics::run(store, SITE, &"2026-10-21".parse().unwrap(), &b, None).unwrap();
    let made = collections(store);
    assert_eq!(made.len(), 2);
    assert_eq!(made[1].sources["seed"], Status::Ok);
    assert_eq!(made[1].detail, ["site: stats.json unavailable"]);
    assert_eq!(ledger_ids(store, "issue.observed"), [issue]);
}

#[test]
fn an_interrupted_apply_finishes_on_the_next_run_without_duplicates() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let a = observe::capture(&config.seed, store, &client()).unwrap();
    let baseline = observe::read_baseline(store, &a).unwrap();
    let date: EditionDate = "2026-10-20".parse().unwrap();
    let mut cursor = rows::load_cursor(store).unwrap();
    let context = Context {
        day: date,
        collected_at: "2026-10-20T00:04:11Z".into(),
        site_url: SITE,
        previous: None,
        site: None,
        replayed: false,
    };
    let plan = planning::plan(store, &context, &a, &baseline, &cursor.bookmarks).unwrap();
    let written = plan.ledger.len();
    rows::stage(store, &mut cursor, plan).unwrap();

    let lines = statistics::run(store, SITE, &date, &a, None).unwrap();

    assert!(lines.is_empty(), "{lines:?}");
    let made = collections(store);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].baseline, a);
    assert_eq!(
        rows::read_table::<LedgerRow>(store, "ledger")
            .unwrap()
            .len(),
        written
    );
    for kind in [
        "repository.observed",
        "identity.observed",
        "commit.observed",
    ] {
        assert_eq!(ledger_ids(store, kind).len(), 1, "{kind}");
    }
    assert!(rows::load_cursor(store).unwrap().pending.is_none());
}

#[test]
fn two_replays_on_one_day_with_nothing_new_each_keep_their_rows() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let store = newsroom.store();
    let captured: Vec<Ref> = (0..3)
        .map(|_| observe::capture(&config.seed, store, &client()).unwrap())
        .collect();
    let days: Vec<EditionDate> = captured
        .iter()
        .map(|reference| capture_day(store, reference))
        .collect();
    statistics::run(store, SITE, &days[2], &captured[2], None).unwrap();

    let made = collections(store);
    assert_eq!(
        made.iter().map(|row| &row.baseline).collect::<Vec<_>>(),
        captured.iter().collect::<Vec<_>>()
    );
    assert_eq!(made.iter().map(|row| row.day).collect::<Vec<_>>(), days);
    let state = rows::read_table::<StateRow>(store, "state").unwrap();
    for metric in [
        "seed.repositories",
        "seed.identities",
        "seed.issues",
        "seed.patches",
        "seed.seeders",
    ] {
        assert_eq!(
            state
                .iter()
                .filter(|row| row.metric == metric)
                .map(|row| row.day)
                .collect::<Vec<_>>(),
            days,
            "{metric}"
        );
    }
    assert_eq!(ledger_ids(store, "repository.observed").len(), 1);
    assert_eq!(ledger_ids(store, "commit.observed").len(), 1);
}

fn published_row(day: &str, collected_at: &str, metric: &str, value: u64) -> Value {
    json!({
        "day": day,
        "collected_at": collected_at,
        "metric": metric,
        "scope": "https://weforge.example",
        "value": value,
        "status": "ok",
        "source": "site capture",
        "attributes": {"generated_at": "2026-10-12T09:00:00Z"}
    })
}

#[test]
fn the_published_figures_are_read_from_the_state_table_by_the_latest_earlier_day() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let mut state = Vec::new();
    for (day, collected_at, commits) in [
        ("2026-10-14", "2026-10-14T12:00:00Z", 9000),
        ("2026-10-14", "2026-10-14T10:00:00Z", 2764),
        ("2026-10-12", "2026-10-12T10:00:00Z", 2764),
        ("2026-10-16", "2026-10-16T10:00:00Z", 2764),
        ("2026-10-13", "2026-10-13T10:00:00Z", 2764),
    ] {
        for (metric, value) in [
            ("site.identities", 3),
            ("site.repositories", 3),
            ("site.issues", 25),
            ("site.commits", commits),
            ("site.patches", 54),
            ("site.releases", 0),
        ] {
            if day != "2026-10-13" || metric != "site.releases" {
                state.push(published_row(day, collected_at, metric, value));
            }
        }
    }
    let mut failed = published_row("2026-10-12", "2026-10-17T10:00:00Z", "site.commits", 0);
    failed["status"] = json!("failed");
    failed["value"] = Value::Null;
    state.push(failed);
    let mut incomplete = published_row("2026-10-12", "2026-10-17T10:00:00Z", "site.commits", 1);
    incomplete["status"] = json!("incomplete");
    state.push(incomplete);
    state.push(published_row(
        "2026-10-11",
        "2026-10-11T10:00:00Z",
        "seed.identities",
        100,
    ));
    store
        .replace(
            &Ref::new("statistics/state/2026-10.jsonl").unwrap(),
            &rows::lines(&state),
        )
        .unwrap();

    let figures = series::site_series(&store).unwrap();
    assert_eq!(
        figures
            .iter()
            .map(|(day, _)| day.to_string())
            .collect::<Vec<_>>(),
        ["2026-10-12", "2026-10-14", "2026-10-16"]
    );
    assert_eq!(figures[1].1.commits, 9000);
    let date = "2026-10-15".parse().unwrap();
    let previous = series::previous_statistics(&store, &date).unwrap().unwrap();
    assert_eq!(previous.0.to_string(), "2026-10-14");
    assert_eq!(previous.1.commits, 9000);
    assert!(
        series::previous_statistics(&store, &"2026-10-12".parse().unwrap())
            .unwrap()
            .is_none()
    );
    let file = series::write_day_series(&store, &date).unwrap().unwrap();
    assert_eq!(file.as_str(), "days/2026-10-15/statistics.jsonl");
    let text = String::from_utf8(store.read(&file).unwrap()).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert_eq!(
        text.lines().next().unwrap(),
        r#"{"date":"2026-10-12","generated_at":"2026-10-12T09:00:00Z","identities":3,"repositories":3,"issues":25,"commits":2764,"patches":54,"releases":0}"#
    );
    store.replace(&file, b"stale").unwrap();
    series::write_day_series(&store, &date).unwrap();
    assert_eq!(store.read(&file).unwrap(), text.as_bytes());
}

#[test]
fn published_figures_with_equal_collection_times_use_the_later_table_row() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let day = "2026-10-14";
    let collected_at = "2026-10-14T12:00:00Z";
    let mut state = Vec::new();
    for (metric, value) in [
        ("site.identities", 3),
        ("site.repositories", 3),
        ("site.issues", 25),
        ("site.commits", 2764),
        ("site.patches", 54),
        ("site.releases", 0),
    ] {
        state.push(published_row(day, collected_at, metric, value));
    }
    state.push(published_row(day, collected_at, "site.commits", 9000));
    store
        .replace(
            &Ref::new("statistics/state/2026-10.jsonl").unwrap(),
            &rows::lines(&state),
        )
        .unwrap();
    assert_eq!(series::site_series(&store).unwrap()[0].1.commits, 9000);

    let mut identities = published_row(day, collected_at, "site.identities", 4);
    identities["attributes"]["generated_at"] = json!("2026-10-14T11:00:00Z");
    store
        .replace(
            &Ref::new("statistics/state/2026-11.jsonl").unwrap(),
            &rows::lines(&[
                published_row(day, collected_at, "site.commits", 9100),
                identities,
                published_row(day, "2026-10-14T10:00:00Z", "site.commits", 1),
            ]),
        )
        .unwrap();
    let figures = series::site_series(&store).unwrap();
    assert_eq!(figures[0].1.commits, 9100);
    assert_eq!(figures[0].1.identities, 4);
    assert_eq!(figures[0].1.generated_at, "2026-10-14T11:00:00Z");
}

#[test]
fn empty_published_figures_write_no_day_series() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let date = "2026-10-15".parse().unwrap();
    assert!(series::site_series(&store).unwrap().is_empty());
    assert!(
        series::previous_statistics(&store, &date)
            .unwrap()
            .is_none()
    );
    assert!(series::write_day_series(&store, &date).unwrap().is_none());
    assert!(
        !store
            .exists(&Ref::new("days/2026-10-15/statistics.jsonl").unwrap())
            .unwrap()
    );
}
