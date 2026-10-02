//! Delivery through the binary: the release, its readback and its statuses.

mod support;

use gazette_fakes::harness::TITLE;
use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

#[test]
fn the_first_delivery_publishes_the_page_the_feed_and_the_manifest() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    let feed: Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    assert_eq!(
        feed["stories"][0]["url"],
        format!("{}/stories/{CYCLE}/", world.target.url())
    );
    assert_eq!(
        feed["stories"][0]["published"],
        time::OffsetDateTime::now_utc().date().to_string()
    );
    let manifest: Value = serde_json::from_slice(&world.public("release.json").1).unwrap();
    assert_eq!(manifest["article"], format!("stories/{CYCLE}/index.html"));
    let receipt = world.record()["last_receipt"].as_str().unwrap().to_string();
    let receipt: Value = serde_json::from_slice(&world.read(&receipt)).unwrap();
    assert_eq!(receipt["release_id"], manifest["release_id"]);
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("blocked"), "{}", stderr(&output));
    let record = world.record();
    assert_eq!(record["publication"]["status"], "blocked");
    assert_eq!(
        record["cycle"]["done"]["finish-1"]["decision"]["decision"],
        "approve"
    );
    assert!(record["cycle"]["done"].get("deliver").is_none());
    assert!(!world.tasks().contains(&"readers-editor".to_string()));
}

/// Runs the cycle until its delivery finds the target busy, then frees the target.
fn stop_before_delivery(world: &World) {
    world.faults(json!({"in_flight": true}));
    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    world.faults(json!({}));
}

fn candidate(world: &World) -> std::path::PathBuf {
    let record = world.record();
    let reference = record["cycle"]["done"]["finish-1"]["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap();
    world.newsroom.join(reference)
}

#[test]
fn an_unresolved_delivery_exits_1_once_per_command_without_a_second_activation() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    for _ in 0..2 {
        let output = world.cycle(CYCLE);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(stderr(&output).matches("gazette:").count(), 1);
        assert_eq!(world.activations(), 1);
    }
}

#[test]
fn an_article_replaced_after_its_approval_does_not_reach_the_page() {
    let world = World::new();
    stop_before_delivery(&world);
    let returned = world.newsroom.join(format!(
        "work/{CYCLE}/tasks/editor-finish-1/attempt-1/output/article.json"
    ));
    let text = std::fs::read_to_string(&returned).unwrap();
    assert!(text.contains(TITLE));
    std::fs::write(&returned, text.replace(TITLE, "A title nobody approved.")).unwrap();

    succeeded(&world.cycle(CYCLE));
    let page = String::from_utf8(world.public(&format!("stories/{CYCLE}/index.html")).1).unwrap();
    assert!(page.contains(TITLE), "{page}");
    assert!(!page.contains("A title nobody approved."), "{page}");
}

#[test]
fn a_replaced_sealed_article_is_refused_before_it_reaches_the_target() {
    let world = World::new();
    stop_before_delivery(&world);
    let article = candidate(&world).with_file_name("article.json");
    let text = std::fs::read_to_string(&article).unwrap();
    std::fs::write(&article, text.replace(TITLE, "A title nobody approved.")).unwrap();

    let refused = world.cycle(CYCLE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("the article of publications/candidates/"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.activations(), 0);
    assert!(world.record()["publication"].is_null());
}

#[test]
fn a_replaced_candidate_is_refused_before_it_reaches_the_target() {
    let world = World::new();
    stop_before_delivery(&world);
    let path = candidate(&world);
    let mut changed: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    changed["notice"] = json!("A notice nobody approved.");
    std::fs::write(&path, gazette::json::to_bytes(&changed)).unwrap();

    let refused = world.cycle(CYCLE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("candidate.json changed after it was recorded"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.activations(), 0);
    assert!(world.record()["publication"].is_null());
}
