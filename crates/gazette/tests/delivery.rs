//! Delivery through the binary: the release, its readback and its statuses.

mod support;

use gazette_fakes::target::Fault;
use serde_json::Value;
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
    assert_eq!(record["cycle"]["stage"]["stage"], "delivering");
    assert!(!world.tasks().contains(&"readers-editor".to_string()));
}
