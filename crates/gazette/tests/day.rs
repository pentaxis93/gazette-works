//! The newspaper day routes every decision to the right successor.

mod support;

use gazette_fakes::harness::{TITLE, value};
use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";

fn tasks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn an_approved_story_is_delivered_and_reviewed() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks(),
        tasks(&[
            "reporter-pitch-1",
            "editor-meeting-1",
            "reporter-report-1",
            "writer-1",
            "standards-1",
            "editor-finish-1",
            "readers-editor"
        ])
    );
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "approved");
    assert_eq!(result["reviewed"], true);
    assert!(result["receipt"].is_string() && result["baseline"].is_string());
    let (status, page) = world.public(&format!("stories/{CYCLE}/index.html"));
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(page.contains(TITLE));
    assert!(page.contains("By Gazette · <time datetime="));
    let record = world.record();
    assert!(record["cycle"].is_null());
    assert_eq!(record["publication"]["status"], "delivered");
    assert!(!world.newsroom.join("work").join(CYCLE).exists());
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    assert_eq!(coverage["stories"][0]["story_id"], CYCLE);
    assert!(world.newsroom.join("beats/beat.md").is_file());
}

#[test]
fn a_meeting_send_back_returns_the_reporter_with_the_editors_note() {
    let world = World::new();
    world.plan(json!({"editor-meeting": ["send_back", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[..5],
        tasks(&[
            "reporter-pitch-1",
            "editor-meeting-1",
            "reporter-pitch-2",
            "editor-meeting-2",
            "reporter-report-1"
        ])
    );
    let challenge = value(&world.prompt("reporter-pitch-2"), "editor's challenge")
        .unwrap()
        .to_string();
    assert!(
        challenge.ends_with("tasks/editor-meeting-1/attempt-1/output/meeting.md"),
        "{challenge}"
    );
    let first_note = value(&world.prompt("editor-meeting-2"), "first meeting note")
        .unwrap()
        .to_string();
    assert_eq!(first_note, challenge);
    assert!(value(&world.prompt("editor-meeting-1"), "first meeting note").is_none());
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_meeting_hold_goes_straight_to_review() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks(),
        tasks(&["reporter-pitch-1", "editor-meeting-1", "readers-editor"])
    );
    assert_eq!(world.result(CYCLE)["outcome"], "hold");
    assert_eq!(world.activations(), 0);
}

#[test]
fn a_finishing_send_back_to_the_reporter_reruns_reporting_writing_and_standards() {
    let world = World::new();
    world.plan(json!({"editor-finish": ["send_reporter", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[5..],
        tasks(&[
            "editor-finish-1",
            "reporter-report-2",
            "writer-2",
            "standards-2",
            "editor-finish-2",
            "readers-editor"
        ])
    );
    let note = value(
        &world.prompt("reporter-report-2"),
        "editor's finishing send-back",
    )
    .unwrap()
    .to_string();
    assert!(
        note.ends_with("tasks/editor-finish-1/attempt-1/output/finish.md"),
        "{note}"
    );
    let writer = world.prompt("writer-2");
    assert!(
        value(&writer, "current article")
            .unwrap()
            .ends_with("tasks/editor-finish-1/attempt-1/output/article.json")
    );
    assert!(
        value(&writer, "current page")
            .unwrap()
            .ends_with(&format!("output/preview/stories/{CYCLE}/index.html"))
    );
    assert_eq!(
        value(&writer, "editor's finishing send-back").unwrap(),
        note
    );
    assert_eq!(
        value(&world.prompt("editor-finish-2"), "first finishing note").unwrap(),
        note
    );
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_finishing_send_back_to_the_writer_skips_reporting() {
    let world = World::new();
    world.plan(json!({"editor-finish": ["send_writer", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.tasks()[5..],
        tasks(&[
            "editor-finish-1",
            "writer-2",
            "standards-2",
            "editor-finish-2",
            "readers-editor"
        ])
    );
}

#[test]
fn a_spike_goes_to_review_without_delivery() {
    let world = World::new();
    world.plan(json!({"editor-finish": "spike"}));
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.result(CYCLE)["outcome"], "spike");
    assert_eq!(world.activations(), 0);
}

#[test]
fn an_uppercase_png_capture_becomes_a_published_figure() {
    let world = World::new();
    world.plan(json!({"reporter-report": "upper-png", "writer": "figure"}));
    succeeded(&world.cycle(CYCLE));
    let assets: Vec<String> = fs::read_dir(world.target.root.join("current/evidence/assets"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(assets.len(), 1);
    assert!(assets[0].ends_with(".png"));
    let page = String::from_utf8(world.public(&format!("stories/{CYCLE}/index.html")).1).unwrap();
    assert!(page.contains(r#"<img src="/evidence/assets/"#));
}

#[test]
fn a_completed_cycle_is_reported_complete_without_running_again() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle(CYCLE));
    let launched = world.tasks().len();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.tasks().len(), launched);
}

#[test]
fn another_cycle_waits_for_an_unfinished_one() {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    let first = world.cycle(CYCLE);
    assert_eq!(first.status.code(), Some(1), "{}", stderr(&first));
    let second = world.cycle("2026-10-02");
    assert_eq!(second.status.code(), Some(2));
    assert!(
        stderr(&second).contains("cycle 2026-10-01 is unfinished"),
        "{}",
        stderr(&second)
    );
}
