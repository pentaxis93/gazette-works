//! A pending correction is delivered before observation, and an unresolved
//! one blocks new reporting.

mod support;

use gazette_fakes::harness::{PUBLIC_NOTICE, value};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use support::{World, stderr, succeeded};

#[test]
fn a_correction_to_an_earlier_five_field_story_receives_its_uncertainty_text() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    world.retain_article_with_uncertainty("2026-10-01", "Only one export was tried.");
    succeeded(&world.cycle("2026-10-02"));
    let prompt = world.correction_prompt();
    assert_eq!(
        value(&prompt, "earlier uncertainty").unwrap(),
        "Only one export was tried."
    );
    let corrected = world.delivered_article("2026-10-01");
    assert!(corrected.get("uncertainty").is_none());
    assert_eq!(world.result("2026-10-02")["outcome"], "approved");
}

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
    assert!(value(&prompt, "earlier uncertainty").is_none());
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

#[test]
fn an_abandoned_correction_attempt_can_be_delivered_in_a_later_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle("2026-10-01"));
    let current = world.target.root.join("current");
    let prior = fs::read_link(&current).unwrap();
    fs::remove_file(&current).unwrap();
    fs::create_dir(world.target.root.join("releases/other-release")).unwrap();
    symlink("releases/other-release", &current).unwrap();

    let stopped = world.cycle("2026-10-02");
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("last verified release"),
        "{}",
        stderr(&stopped)
    );
    let done = world.record()["cycle"]["done"].clone();
    let (name, corrected) = done.as_object().unwrap().iter().next().unwrap();
    assert!(name.starts_with("correct-"), "{name}");
    let first_selection = corrected["candidate"]["ref"].as_str().unwrap().to_string();
    assert_ne!(world.record()["publication"]["selection"], first_selection);
    let abandoned = world.gazette(&[
        "abandon",
        "--config",
        world.config.to_str().unwrap(),
        "--cycle",
        "2026-10-02",
        "--reason",
        "The target selected an unverified release.",
    ]);
    succeeded(&abandoned);
    fs::remove_file(&current).unwrap();
    symlink(prior, &current).unwrap();
    world.plan(json!({"editor-correction": "changed-standfirst"}));

    let delivered = world.cycle("2026-10-03");
    succeeded(&delivered);
    let candidates = fs::read_dir(world.newsroom.join("publications/candidates"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("correction-")
        })
        .count();
    assert_eq!(candidates, 2);
    assert!(world.newsroom.join(first_selection).exists());
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn a_corrected_article_with_uncertainty_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"], "editor-correction": ["uncertainty-field", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    succeeded(&world.cycle("2026-10-02"));
    let prompt = world.correction_prompt();
    assert!(prompt.contains("unknown field `uncertainty`"), "{prompt}");
    assert!(
        world
            .delivered_article("2026-10-01")
            .get("uncertainty")
            .is_none()
    );
}
