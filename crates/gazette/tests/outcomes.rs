//! Each completed piece of work leaves its outcome in the record.

mod support;

use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn names(done: &Value) -> Vec<&str> {
    done.as_object()
        .expect("done is a map")
        .keys()
        .map(String::as_str)
        .collect()
}

/// Runs the cycle until its delivery finds the target busy.
fn stop_before_delivery(world: &World, cycle: &str) -> Value {
    world.faults(json!({"in_flight": true}));
    let output = world.cycle(cycle);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    world.record()["cycle"]["done"].clone()
}

#[test]
fn an_approved_story_has_an_outcome_for_each_piece_of_work_before_delivery() {
    let world = World::new();
    let done = stop_before_delivery(&world, CYCLE);
    assert_eq!(
        names(&done),
        [
            "check-1", "finish-1", "meet-1", "observe", "pitch-1", "report-1", "write-1"
        ]
    );
    assert_eq!(done["observe"]["work"], "observe");
    assert!(
        done["observe"]["baseline"]
            .as_str()
            .unwrap()
            .starts_with("baselines/")
    );
    assert_eq!(
        done["pitch-1"]["files"],
        json!(["pitch-a.md", "pitch-b.md"])
    );
    assert_eq!(done["meet-1"]["decision"]["decision"], "assign");
    assert!(
        done["meet-1"]["decision"]["pitch"]
            .as_str()
            .unwrap()
            .ends_with("reporter-pitch-1/attempt-1/output/pitches/pitch-a.md")
    );
    assert_eq!(
        done["report-1"]["held_sources"].as_array().unwrap().len(),
        1
    );
    assert!(
        done["write-1"]["page"]
            .as_str()
            .unwrap()
            .ends_with(&format!("preview/stories/{CYCLE}/index.html"))
    );
    assert!(done["write-1"]["note"].is_null());
    assert!(
        done["check-1"]["findings"]
            .as_str()
            .unwrap()
            .ends_with("findings.md")
    );
    let finish = &done["finish-1"];
    assert_eq!(finish["decision"]["decision"], "approve");
    let candidate = finish["decision"]["candidate"]["ref"].as_str().unwrap();
    assert!(candidate.starts_with("publications/candidates/story-"));
    assert_eq!(
        finish["decision"]["candidate"]["sha256"],
        gazette::json::sha256_hex(&world.read(candidate))
    );
}

#[test]
fn a_send_back_leaves_both_rounds_and_what_was_sent_back() {
    let world = World::new();
    world.plan(json!({
        "editor-meeting": ["send_back", "default"],
        "editor-finish": ["send_reporter", "default"]
    }));
    let done = stop_before_delivery(&world, CYCLE);
    assert_eq!(
        names(&done),
        [
            "check-1", "check-2", "finish-1", "finish-2", "meet-1", "meet-2", "observe", "pitch-1",
            "pitch-2", "report-1", "report-2", "write-1", "write-2"
        ]
    );
    assert_eq!(done["meet-1"]["decision"], json!({"decision": "send_back"}));
    assert_eq!(done["meet-2"]["decision"]["decision"], "assign");
    let sent = &done["finish-1"]["decision"];
    assert_eq!(sent["decision"], "send_back");
    assert_eq!(sent["target"], "reporter");
    assert!(
        sent["article"]
            .as_str()
            .unwrap()
            .ends_with("editor-finish-1/attempt-1/output/article.json")
    );
    let first_sources = done["report-1"]["held_sources"].as_array().unwrap();
    let second_sources = done["report-2"]["held_sources"].as_array().unwrap();
    for source in first_sources {
        assert!(second_sources.contains(source), "report-2 omits {source}");
    }
    assert_eq!(done["finish-2"]["decision"]["decision"], "approve");
}

#[test]
fn a_hold_and_a_spike_are_recorded_as_decisions() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    assert_eq!(
        world.record()["cycle"]["done"]["meet-1"]["decision"],
        json!({"decision": "hold"})
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());

    let world = World::new();
    world.plan(json!({"editor-finish": "spike", "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    assert_eq!(
        world.record()["cycle"]["done"]["finish-1"]["decision"],
        json!({"decision": "spike"})
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn a_correction_records_its_sealed_candidate_and_a_delivery_its_receipt() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "wait"]}));
    succeeded(&world.cycle(CYCLE));
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
    let done = world.record()["cycle"]["done"].clone();
    let [name] = names(&done)[..] else {
        panic!("one outcome is recorded: {done}");
    };
    assert!(name.starts_with("correct-"), "{name}");
    let candidate = &done[name]["candidate"];
    assert_eq!(
        candidate["sha256"],
        gazette::json::sha256_hex(&world.read(candidate["ref"].as_str().unwrap()))
    );

    world.target.clear();
    let mut coordinator = world.spawn_cycle("2026-10-02");
    world.wait_for_state("readers-editor.started");
    let record = world.record();
    assert_eq!(record["cycle"]["done"]["deliver"]["work"], "deliver");
    assert_eq!(
        record["cycle"]["done"]["deliver"]["receipt"],
        record["last_receipt"]
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn a_stage_the_rules_do_not_propose_stops_the_cycle() {
    let world = World::new();
    stop_before_delivery(&world, CYCLE);
    let path = world.newsroom.join("record.json");
    let mut record = world.record();
    record["cycle"]["stage"] = json!({"stage": "observing"});
    std::fs::write(&path, gazette::json::to_bytes(&record)).unwrap();
    let before = std::fs::read(&path).unwrap();

    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("the day is at observe, but the rules propose deliver"),
        "{}",
        stderr(&output)
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
