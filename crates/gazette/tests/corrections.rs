//! A pending correction is delivered before observation, and an unresolved
//! one blocks new reporting.

mod support;

use gazette_fakes::harness::{PUBLIC_NOTICE, value};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

#[test]
fn a_pending_correction_is_delivered_before_observation() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    succeeded(&world.cycle("2026-10-02"));
    let tasks = world.tasks();
    assert!(tasks[7].starts_with("editor-correction-"), "{tasks:?}");
    assert_eq!(tasks[8], "reporter-pitch-1");
    let prompt = world.prompt(&tasks[7]);
    assert!(
        value(&prompt, "correction notice")
            .unwrap()
            .contains("/corrections/notices/")
    );
    assert!(
        value(&prompt, "published article")
            .unwrap()
            .ends_with("article.json")
    );
    assert!(
        value(&prompt, "held source descriptors")
            .unwrap()
            .starts_with('[')
    );
    let page = String::from_utf8(world.public("stories/2026-10-01/index.html").1).unwrap();
    let notice = format!(
        r#"<aside class="correction"><h2>Correction</h2><p>{}</p></aside>"#,
        PUBLIC_NOTICE.trim()
    );
    assert!(page.contains(&notice), "{page}");
    let feed: Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    assert_eq!(feed["stories"].as_array().unwrap().len(), 2);
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let first = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == "2026-10-01")
        .unwrap();
    assert_eq!(first["versions"].as_array().unwrap().len(), 2);
    assert_eq!(first["current"], 1);
    assert_eq!(first["versions"][1]["kind"], "correction");
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn an_unresolved_correction_blocks_new_reporting() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "default", "default"],
        "editor-correction": ["bad-type", "bad-type", "default"]
    }));
    succeeded(&world.cycle("2026-10-01"));
    succeeded(&world.cycle("2026-10-02"));
    let tasks = world.tasks();
    assert!(
        tasks[7].starts_with("editor-correction-") && tasks[8] == tasks[7],
        "{tasks:?}"
    );
    assert_eq!(tasks[9], "readers-editor");
    let held = world.result("2026-10-02");
    assert_eq!(held["outcome"], "hold");
    assert!(held["baseline"].is_null());
    succeeded(&world.cycle("2026-10-03"));
    let tasks = world.tasks();
    assert_eq!(tasks[10], tasks[7]);
    assert_eq!(tasks[11], "reporter-pitch-1");
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
}
