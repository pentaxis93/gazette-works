//! A rerun resolves a delivery the first run could not settle.

mod support;

use gazette_fakes::target::Fault;
use serde_json::json;
use std::fs;
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";

fn page() -> String {
    format!("stories/{DATE}-client-arrives/index.html")
}

#[test]
fn a_lost_activation_reply_is_reconciled_without_a_second_upload() {
    let world = World::new();
    world.faults(json!({"lose_activation_reply": true, "lose_inspection_after_activation": true}));
    let first = world.day(DATE);
    assert_eq!(first.status.code(), Some(2), "{}", stderr(&first));
    assert_eq!(world.record()["publication"]["status"], "pending");
    succeeded(&world.day(DATE));
    assert_eq!(world.activations(), 1);
    assert_eq!(world.public(&page()).0, 200);
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert_eq!(world.public(&format!("editions/{DATE}/index.html")).0, 200);
}

#[test]
fn a_blocked_delivery_is_delivered_once_the_public_bytes_are_repaired() {
    let world = World::new();
    world
        .target
        .fault(&page(), Fault::Bytes(b"tampered".to_vec()));
    assert_eq!(world.day(DATE).status.code(), Some(1));
    let still = world.day(DATE);
    assert_eq!(still.status.code(), Some(1));
    assert!(stderr(&still).contains("blocked"), "{}", stderr(&still));
    world.target.clear();
    succeeded(&world.day(DATE));
    assert_eq!(world.activations(), 1);
    assert_eq!(world.record()["publication"]["status"], "delivered");
}

#[test]
fn a_second_unverifiable_readback_blocks() {
    let world = World::new();
    world.target.fault(&page(), Fault::Failure);
    assert_eq!(world.day(DATE).status.code(), Some(1));
    assert_eq!(world.record()["publication"]["status"], "uncertain");
    assert_eq!(world.day(DATE).status.code(), Some(1));
    assert_eq!(world.record()["publication"]["status"], "blocked");
    assert_eq!(world.activations(), 1);
}

#[test]
fn a_changed_intent_field_is_refused_before_reconciliation() {
    let world = World::new();
    world.faults(json!({"lose_activation_reply": true, "lose_inspection_after_activation": true}));
    assert_eq!(world.day(DATE).status.code(), Some(2));

    let record = world.record();
    let intent_path = record["publication"]["intent"].as_str().unwrap();
    let intent_file = world.newsroom.join(intent_path);
    let mut intent: serde_json::Value =
        serde_json::from_slice(&fs::read(&intent_file).expect("the recorded intent exists"))
            .expect("the recorded intent is JSON");
    intent["action"] = json!("a-different-action");
    fs::write(
        intent_file,
        serde_json::to_vec_pretty(&intent).expect("the changed intent is JSON"),
    )
    .expect("the intent is changed");

    let rerun = world.day(DATE);
    assert_eq!(rerun.status.code(), Some(2));
    assert!(
        stderr(&rerun).contains("intent field action"),
        "{}",
        stderr(&rerun)
    );
    assert_eq!(world.activations(), 1);
}

#[test]
fn a_noncanonical_intent_path_is_refused_before_reconciliation() {
    let world = World::new();
    world.faults(json!({"lose_activation_reply": true, "lose_inspection_after_activation": true}));
    assert_eq!(world.day(DATE).status.code(), Some(2));

    let mut record = world.record();
    record["publication"]["intent"] = json!("publications/elsewhere/intent.json");
    fs::write(
        world.newsroom.join("record.json"),
        serde_json::to_vec_pretty(&record).expect("the changed record is JSON"),
    )
    .expect("the intent reference is changed");

    let rerun = world.day(DATE);
    assert_eq!(rerun.status.code(), Some(2));
    assert!(stderr(&rerun).contains("intent path"), "{}", stderr(&rerun));
    assert_eq!(world.activations(), 1);
}
