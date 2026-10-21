mod support;

use gazette::config::Config;
use gazette::newsroom::Newsroom;
use gazette::observe::{self, Activity};
use gazette::statistics::reading;
use gazette::store::{Ref, Store};
use gazette_fakes::seed::{DELEGATE, RID};
use serde_json::{Value, json};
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
