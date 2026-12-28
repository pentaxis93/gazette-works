mod support;

use gazette::newsroom::Newsroom;
use gazette::observe::compare::{Change, Mode};
use gazette::observe::{self, Gap, RetrievalOutcome};
use gazette_fakes::seed::RID;
use serde_json::json;
use std::process::Command;
use support::World;

fn open(world: &World) -> (gazette::config::Config, Newsroom) {
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    (config, newsroom)
}

fn capture(config: &gazette::config::Config, newsroom: &Newsroom) -> gazette::store::Ref {
    observe::capture(
        &config.seed,
        newsroom.store(),
        &gazette::http::client().unwrap(),
    )
    .unwrap()
}

#[test]
fn a_usable_baseline_mirrors_each_repository_and_dates_its_heads() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    world.seed.tag(RID, "v1");
    let (config, newsroom) = open(&world);
    let reference = capture(&config, &newsroom);
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    let manifest = &baseline.manifest;
    assert!(manifest.usable);
    assert!(manifest.gaps.is_empty(), "{:?}", manifest.gaps);
    let repository = &manifest.repositories[RID];
    assert_eq!(repository.retrieval.outcome, RetrievalOutcome::Fetched);
    assert_eq!(repository.retrieval.heads["refs/heads/main"], head);
    assert_eq!(repository.retrieval.tags["refs/tags/v1"], head);
    assert_eq!(repository.heads[0].commit, head);
    assert!(repository.heads[0].authored_at.is_some());
    assert!(repository.activity["issues"].complete);
    let mirrored = Command::new("git")
        .arg("-C")
        .arg(world.newsroom.join("sources").join(RID))
        .args(["cat-file", "-e", &format!("{head}^{{commit}}")])
        .status()
        .unwrap();
    assert!(mirrored.success());
    for response in &manifest.responses {
        assert!(newsroom.store().exists(&response.evidence).unwrap());
    }
    assert_eq!(
        reference.as_str(),
        format!("baselines/{}.json", baseline.id)
    );
    let stored = newsroom.store().read(&reference).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&stored).unwrap();
    let rendered = value.to_string();
    assert!(rendered.contains("source_ref"), "{rendered}");
    assert!(rendered.contains("evidence_ref"), "{rendered}");
    assert!(!rendered.contains("\"source\":"), "{rendered}");
    assert!(!rendered.contains("\"evidence\":"), "{rendered}");
}

#[test]
fn a_failed_listing_marks_the_baseline_unusable() {
    let world = World::new();
    world
        .seed
        .update(|state| state.failing.push("/api/v1/repos".into()));
    let (config, newsroom) = open(&world);
    let baseline = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom)).unwrap();
    assert!(!baseline.manifest.usable);
    assert!(baseline.manifest.blocker.unwrap().contains("503"));
}

#[test]
fn a_listing_that_never_ends_is_cut_off() {
    let world = World::new();
    world.seed.update(|state| state.endless_listing = true);
    let (config, newsroom) = open(&world);
    let baseline = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom)).unwrap();
    assert!(!baseline.manifest.usable);
    assert!(baseline.manifest.blocker.unwrap().contains("1000 pages"));
    assert_eq!(baseline.manifest.responses.len(), 3 + observe::MAX_PAGES);
}

#[test]
fn disagreements_and_missing_activity_are_recorded_as_gaps() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.update(|state| {
        state.policies = json!([]);
        state
            .inventory
            .as_array_mut()
            .unwrap()
            .push(json!("rad:not-a-repository"));
        state.failing.push(format!("/api/v1/repos/{RID}/patches"));
        state.listing[0][0]["issues"] = json!({"open": 2});
    });
    let (config, newsroom) = open(&world);
    let manifest = observe::read_baseline(newsroom.store(), &capture(&config, &newsroom))
        .unwrap()
        .manifest;
    let gaps = &manifest.gaps;
    assert!(
        gaps.iter()
            .any(|gap| matches!(gap, Gap::MembershipDisagreement { rid, .. } if rid == RID)),
        "{gaps:?}"
    );
    assert!(gaps.iter().any(
        |gap| matches!(gap, Gap::InvalidRepositoryId { source, .. } if source == "inventory")
    ));
    assert!(gaps.iter().any(
        |gap| matches!(gap, Gap::ActivityUnavailable { activity, .. } if activity == "patches")
    ));
    assert!(gaps.iter().any(|gap| matches!(gap, Gap::ActivityCountMismatch { activity, listed: 2, returned: 0, .. } if activity == "issues")));
    assert!(!manifest.repositories[RID].activity["issues"].complete);
}

#[test]
fn reading_back_checks_every_evidence_hash() {
    let world = World::new();
    let (config, newsroom) = open(&world);
    let reference = capture(&config, &newsroom);
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    let evidence = newsroom
        .store()
        .path(&baseline.manifest.responses[0].evidence);
    std::fs::write(evidence, b"tampered").unwrap();
    let error = observe::read_baseline(newsroom.store(), &reference)
        .unwrap_err()
        .to_string();
    assert!(error.contains("evidence"), "{error}");
}

#[test]
fn a_comparison_pairs_the_latest_earlier_usable_baseline() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let first = capture(&config, &newsroom);
    let initial = observe::compare(newsroom.store(), &first).unwrap();
    assert_eq!(initial.mode, Mode::InitialSurvey);
    assert_eq!(
        initial.repositories[0].membership,
        Change::InitiallyObserved
    );
    assert_eq!(initial.gaps.previous, None);
    world.seed.commit(RID);
    let second = capture(&config, &newsroom);
    let changed = observe::compare(newsroom.store(), &second).unwrap();
    assert_eq!(changed.mode, Mode::Comparison);
    assert_eq!(changed.previous.as_ref(), Some(&first));
    assert_eq!(changed.repositories[0].membership, Change::Unchanged);
    assert_eq!(changed.repositories[0].heads.comparison, Change::Changed);
    let third = capture(&config, &newsroom);
    let steady = observe::compare(newsroom.store(), &third).unwrap();
    assert_eq!(steady.previous.as_ref(), Some(&second));
    assert_eq!(steady.repositories[0].heads.comparison, Change::Unchanged);
    assert!(steady.limits.contains("not event dates"));
}

#[test]
fn a_tampered_earlier_baseline_makes_comparison_fail_by_name() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let earlier = capture(&config, &newsroom);
    let later = capture(&config, &newsroom);
    let path = newsroom.store().path(&earlier);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] ^= 1;
    std::fs::write(path, bytes).unwrap();
    let error = observe::compare(newsroom.store(), &later)
        .unwrap_err()
        .to_string();
    assert!(error.contains(earlier.as_str()), "{error}");
}

#[test]
fn a_failed_current_listing_makes_earlier_repository_changes_unavailable() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let earlier = capture(&config, &newsroom);
    world
        .seed
        .update(|state| state.failing.push("/api/v1/repos".into()));
    let current = capture(&config, &newsroom);
    let comparison = observe::compare(newsroom.store(), &current).unwrap();
    assert_eq!(comparison.previous.as_ref(), Some(&earlier));
    let repository = &comparison.repositories[0];
    assert_eq!(repository.rid, RID);
    assert_eq!(repository.membership, Change::Unavailable);
    assert_eq!(repository.heads.comparison, Change::Unavailable);
    assert_eq!(
        repository.activity["issues"].comparison,
        Change::Unavailable
    );
    assert_eq!(
        repository.activity["patches"].comparison,
        Change::Unavailable
    );
    assert_ne!(repository.membership, Change::NoLongerObserved);
    assert!(comparison.limits.contains("503"));
}

#[test]
fn a_comparison_lists_tags_new_since_the_earlier_baseline() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.tag(RID, "v1");
    let (config, newsroom) = open(&world);
    let earlier = capture(&config, &newsroom);
    assert_eq!(
        observe::compare(newsroom.store(), &earlier)
            .unwrap()
            .repositories[0]
            .new_tags,
        ["refs/tags/v1"]
    );
    world.seed.tag(RID, "v2");
    let later = capture(&config, &newsroom);
    assert_eq!(
        observe::compare(newsroom.store(), &later)
            .unwrap()
            .repositories[0]
            .new_tags,
        ["refs/tags/v2"]
    );
}

#[test]
fn a_baseline_without_tags_keeps_its_original_content_hash() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let (config, newsroom) = open(&world);
    let reference = capture(&config, &newsroom);
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    let without_tags = |bytes: Vec<u8>| {
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .filter(|line| line.trim() != "\"tags\": {},")
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    };
    let manifest = without_tags(gazette::json::to_bytes(&baseline.manifest));
    let old_id = gazette::json::sha256_hex(manifest.as_bytes());
    let bytes =
        without_tags(newsroom.store().read(&reference).unwrap()).replace(&baseline.id, &old_id);
    let old_ref = gazette::store::Ref::new(format!("baselines/{old_id}.json")).unwrap();
    newsroom
        .store()
        .write_once(&old_ref, bytes.as_bytes())
        .unwrap();
    assert!(
        observe::read_baseline(newsroom.store(), &old_ref)
            .unwrap()
            .manifest
            .repositories[RID]
            .retrieval
            .tags
            .is_empty()
    );
}
