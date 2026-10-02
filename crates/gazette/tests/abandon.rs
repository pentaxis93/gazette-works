//! Abandonment ends an idle cycle, and only an idle one.

mod support;

use gazette_fakes::target::Fault;
use serde_json::json;
use std::fs;
use std::time::Duration;
use support::{World, kill, stderr, succeeded, wait_exit, wait_gone};

const CYCLE: &str = "2026-10-01";

fn abandon(world: &World, cycle: &str, reason: &str) -> std::process::Output {
    world.gazette(&[
        "abandon",
        "--config",
        world.config.to_str().unwrap(),
        "--cycle",
        cycle,
        "--reason",
        reason,
    ])
}

#[test]
fn an_abandoned_cycle_records_its_reason_and_clears_the_newsroom() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    succeeded(&abandon(
        &world,
        CYCLE,
        "  The observation is incomplete.  ",
    ));
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "abandoned");
    assert_eq!(result["reviewed"], false);
    assert_eq!(result["reason"], "The observation is incomplete.");
    assert!(result["baseline"].is_string());
    assert!(world.record()["cycle"].is_null());
    assert!(!world.newsroom.join("work").join(CYCLE).exists());
    world.faults(json!({}));
    succeeded(&world.cycle("2026-10-02"));
}

#[test]
fn only_an_active_cycle_is_abandoned_and_only_for_a_reason() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let other = abandon(&world, "2026-10-09", "No reason needed.");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("not active"), "{}", stderr(&other));
    let blank = abandon(&world, CYCLE, "   ");
    assert_eq!(blank.status.code(), Some(2));
    assert!(stderr(&blank).contains("--reason"), "{}", stderr(&blank));
}

#[test]
fn a_live_role_prevents_abandonment() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let agent = world.agent_pid("reporter-pitch-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("live role"),
        "{}",
        stderr(&refused)
    );
    world.release_agents();
    wait_gone(agent);
    succeeded(&abandon(&world, CYCLE, "Stop the day."));
}

#[test]
fn a_blocked_delivery_prevents_abandonment_and_new_cycles() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let refused = abandon(&world, CYCLE, "Give up.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("unresolved delivery"),
        "{}",
        stderr(&refused)
    );
    let other = world.cycle("2026-10-02");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("unfinished"), "{}", stderr(&other));
}

#[test]
fn abandonment_is_refused_once_the_readers_editor_has_started() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    let agent = world.agent_pid("readers-editor");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    kill(-agent, "-KILL");
    wait_gone(agent);
    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("reader's editor"),
        "{}",
        stderr(&refused)
    );
}

fn save_record(world: &World, change: impl FnOnce(&mut serde_json::Value)) {
    let path = world.newsroom.join("record.json");
    let mut record = world.record();
    change(&mut record);
    fs::write(path, gazette::json::to_bytes(&record)).unwrap();
}

#[test]
fn a_verified_story_waiting_for_coverage_cannot_be_abandoned() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let done = world.record()["cycle"]["done"].clone();
    assert_eq!(done["finish-1"]["decision"]["decision"], "approve");
    assert!(done.get("deliver").is_none());
    save_record(&world, |record| {
        record["publication"]["status"] = json!("delivered")
    });

    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("run the cycle again to finish recording the delivery"),
        "{}",
        stderr(&refused)
    );
    assert!(world.record()["cycle"].is_object());
}

#[test]
fn a_verified_correction_waiting_for_resolution_cannot_be_abandoned() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
    let done = world.record()["cycle"]["done"].clone();
    assert!(
        done.as_object()
            .unwrap()
            .keys()
            .all(|name| name.starts_with("correct-")),
        "{done}"
    );
    save_record(&world, |record| {
        record["publication"]["status"] = json!("delivered")
    });

    let refused = abandon(&world, "2026-10-02", "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("run the cycle again to finish recording the delivery"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn an_approved_review_waiting_to_be_saved_cannot_be_abandoned() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    save_record(&world, |record| {
        record["cycle"]["done"]["deliver"] =
            json!({"work": "deliver", "receipt": "publications/action/receipt.json"});
    });

    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("run the cycle again to finish recording the delivery"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn a_saved_review_outcome_prevents_abandonment() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    let path = world
        .newsroom
        .join(format!("work/{CYCLE}/review-outcome.json"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"{}\n").unwrap();

    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("reader's editor"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn a_settled_readers_editor_task_prevents_abandonment() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    save_record(&world, |record| {
        record["cycle"]["tasks"]["readers-editor"] =
            json!({"result": "failed", "attempt": 2, "problem": "No review."});
    });

    let refused = abandon(&world, CYCLE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("reader's editor"),
        "{}",
        stderr(&refused)
    );
}

#[test]
fn a_cycle_that_can_no_longer_be_observed_can_still_be_abandoned() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    assert_eq!(world.cycle(CYCLE).status.code(), Some(1));
    world.faults(json!({}));
    let record = world.record();
    let candidate = record["cycle"]["done"]["finish-1"]["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap();
    fs::write(world.newsroom.join(candidate), b"{}\n").unwrap();
    let stopped = world.cycle(CYCLE);
    assert_eq!(stopped.status.code(), Some(2));
    assert!(
        stderr(&stopped).contains("changed after it was recorded"),
        "{}",
        stderr(&stopped)
    );

    succeeded(&abandon(&world, CYCLE, "The candidate was changed."));
    assert_eq!(world.result(CYCLE)["outcome"], "abandoned");
    assert!(world.result(CYCLE)["baseline"].is_string());
    assert_eq!(world.activations(), 0);
}
