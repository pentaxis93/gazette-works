//! `gazette decide` shows why the day is where it is, and changes nothing.

mod support;

use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn decided(world: &World, work: Option<&str>) -> Value {
    let output = world.decide(work);
    serde_json::from_slice(&succeeded(&output).stdout).expect("decide prints JSON")
}

/// Every file under `root` with its bytes.
fn bytes_under(root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            bytes_under(&path, files);
        } else {
            files.insert(path.display().to_string(), fs::read(&path).unwrap());
        }
    }
}

#[test]
fn decide_prints_the_facts_the_rules_and_the_proposed_work() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, None);
    assert_eq!(report["cycle"], CYCLE);
    assert_eq!(report["facts"]["Finish1.decision"], "approve");
    assert_eq!(report["facts"]["Story.delivered"], false);
    assert_eq!(report["facts"].as_object().unwrap().len(), 18);
    assert_eq!(report["proposed"], json!(["deliver"]));
    assert_eq!(report["fired"], json!(["DeliverTheApprovedStory"]));
    assert_eq!(report["rules"]["engine"], "rust-rule-engine 1.21.7");
    let source = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("rules/day.grl")).unwrap();
    assert_eq!(
        report["rules"]["sha256"],
        gazette::json::sha256_hex(&source)
    );
    assert!(report["role"].is_null() && report["delivery"].is_null());
    assert!(report.get("explanation").is_none());
}

#[test]
fn decide_explains_a_named_piece_of_work() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, Some("review-approved"));
    let explanation = report["explanation"].as_array().unwrap();
    assert_eq!(explanation.len(), 1);
    assert_eq!(explanation[0]["rule"], "ReviewTheDeliveredStory");
    assert_eq!(
        explanation[0]["when"]["all"][1]["comparison"],
        json!({"fact": "Story.delivered", "operator": "==", "literal": true, "value": false, "held": false})
    );
    let report = decided(&world, Some("deliver"));
    let comparisons = report["explanation"][0]["when"]["all"].as_array().unwrap();
    assert_eq!(comparisons[1]["any"][0]["comparison"]["held"], true);

    let refused = world.decide(Some("finish-3"));
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("names no work of the day"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn decide_shows_the_live_role_and_the_unresolved_delivery() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let report = decided(&world, None);
    assert_eq!(
        report["role"],
        json!({"task": "reporter-pitch-1", "live": true})
    );
    assert_eq!(report["proposed"], json!(["pitch-1"]));
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());

    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let report = decided(&world, None);
    assert_eq!(report["delivery"]["status"], "blocked");
    assert_eq!(report["proposed"], json!(["deliver"]));
}

#[test]
fn decide_on_an_idle_newsroom_prints_the_pending_corrections_and_the_recorded_delivery() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    let report = decided(&world, None);
    assert!(report["cycle"].is_null());
    assert_eq!(report["facts"]["Corrections.pending"], 1);
    assert_eq!(report["facts"]["Correction.id"].as_str().unwrap().len(), 24);
    assert_eq!(report["delivery"]["status"], "delivered");
    assert_eq!(report["proposed"], json!([]));
    assert_eq!(report["fired"], json!([]));
}

#[test]
fn decide_leaves_every_byte_of_the_newsroom_as_it_was() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let mut before = BTreeMap::new();
    bytes_under(&world.newsroom, &mut before);
    decided(&world, None);
    decided(&world, Some("finish-2"));
    let mut after = BTreeMap::new();
    bytes_under(&world.newsroom, &mut after);
    assert!(before == after, "decide changed the newsroom");
}

#[test]
fn decide_prints_nothing_a_role_wrote() {
    const MARKER: &str = "MARKER-7f3a-only-in-the-roles-work";
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let reporting = world.record()["cycle"]["done"]["report-1"]["reporting"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(
        world.newsroom.join(reporting).join("reporting.md"),
        format!("{MARKER}\n"),
    )
    .unwrap();
    for work in [None, Some("deliver"), Some("review-approved")] {
        let output = world.decide(work);
        let printed = String::from_utf8_lossy(&succeeded(&output).stdout).into_owned();
        assert!(!printed.contains(MARKER), "{printed}");
        assert!(
            !printed.contains(gazette_fakes::harness::TITLE),
            "{printed}"
        );
        assert!(!printed.contains("work/"), "{printed}");
    }
}

#[test]
fn decide_founds_nothing_and_refuses_a_newsroom_it_cannot_observe() {
    let world = World::new();
    let missing = world.decide(None);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no newsroom exists"),
        "{}",
        stderr(&missing)
    );
    assert!(!world.newsroom.exists());

    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let findings = world.record()["cycle"]["done"]["check-1"]["findings"]
        .as_str()
        .unwrap()
        .to_string();
    fs::remove_file(world.newsroom.join(findings)).unwrap();
    let refused = world.decide(None);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("which is missing"),
        "{}",
        stderr(&refused)
    );
}
