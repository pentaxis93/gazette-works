mod support;

use gazette::collect::Statistics;
use gazette::config::Config;
use gazette::newsroom::Newsroom;
use gazette::observe::{self, Activity};
use gazette::statistics::planning::{self, Context, SiteFigures};
use gazette::statistics::reading;
use gazette::statistics::rows::{Bookmarks, Plan, Status};
use gazette::store::{Ref, Store};
use gazette_fakes::seed::{DELEGATE, NODE_ID, RID};
use serde_json::{Value, json};
use std::collections::BTreeMap;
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
fn new_commits_are_listed_from_the_heads_once_and_a_vanished_exclusion_is_dropped() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let second = world.seed.commit(RID);
    let (config, newsroom) = open(&world);
    observe::capture(&config, newsroom.store(), &client()).unwrap();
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
    let reference = observe::capture(&config, store, &client()).unwrap();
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
    let reference = observe::capture(&config, store, &client()).unwrap();
    let mut baseline = observe::read_baseline(store, &reference).unwrap();
    let template = baseline.manifest.responses[0].clone();
    baseline.manifest.responses.clear();
    let prefix = format!("{}/api/v1/repos", config.seed_url);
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
    let reference = observe::capture(config, store, &client()).unwrap();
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

fn state<'a>(plan: &'a Plan, metric: &str) -> Vec<&'a gazette::statistics::rows::StateRow> {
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
