//! The reader's editor's learning reaches the craft repository and the corrections queue.

mod support;

use gazette_fakes::harness::{CORRECTION_NOTICE, LEARNED_REPORTER};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

#[test]
fn a_craft_revision_is_committed_and_used_by_the_next_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["revise", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    assert_eq!(
        world.craft_log(),
        ["Revise the reporter's craft", "Founding craft"]
    );
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/reporter.md")).unwrap(),
        LEARNED_REPORTER
    );
    succeeded(&world.cycle("2026-10-02"));
    let prompts = world.prompts("reporter-pitch-1");
    assert!(!prompts[0].contains("A learned fixture lesson."));
    assert!(prompts[1].contains("A learned fixture lesson."));
}

#[test]
fn a_failed_review_is_retained_and_the_outcome_stands() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["malformed", "malformed"]}));
    succeeded(&world.cycle("2026-10-01"));
    let result = world.result("2026-10-01");
    assert_eq!(result["outcome"], "approved");
    assert_eq!(result["reviewed"], false);
    assert!(result["review_failure"].is_string());
    let diagnostic = String::from_utf8(world.read("cycles/2026-10-01-review-failure.txt")).unwrap();
    assert!(diagnostic.starts_with("The reader's editor's hand-over failed after its repair: "));
    assert_eq!(world.craft_log().len(), 1);
}

#[test]
fn a_correction_notice_is_queued_for_the_next_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle("2026-10-01"));
    let pending: Vec<_> = fs::read_dir(world.newsroom.join("corrections"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    assert_eq!(pending.len(), 1);
    let record: Value = serde_json::from_slice(&fs::read(&pending[0]).unwrap()).unwrap();
    assert_eq!(record["story_id"], "2026-10-01");
    let id = pending[0]
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(id.len(), 24);
    assert_eq!(
        fs::read_to_string(world.newsroom.join(format!("corrections/notices/{id}.md"))).unwrap(),
        CORRECTION_NOTICE
    );
}

#[test]
fn duplicate_correction_notices_get_a_repair_before_any_is_queued() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["duplicate-correct", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2, "{}", prompts.len());
    assert!(
        prompts[1].contains("Problem: learning.json repeats a correction"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.result("2026-10-01")["reviewed"], true);
    let queued = fs::read_dir(world.newsroom.join("corrections"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "json")
        });
    assert!(!queued);
}
