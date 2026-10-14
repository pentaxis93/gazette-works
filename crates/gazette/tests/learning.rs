//! The reader's editor's learning reaches the craft repository and the corrections queue.

mod support;

use gazette_fakes::harness::{CORRECTION_NOTICE, LEARNED_REPORTER, LEARNED_SKILL};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

#[test]
fn a_skill_revision_is_committed_and_listed_for_the_next_cycle() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["revise-skill", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    assert_eq!(
        world.craft_log(),
        ["Revise the interview skill", "Founding craft"]
    );
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/skills/interview/SKILL.md")).unwrap(),
        LEARNED_SKILL
    );
    succeeded(&world.cycle("2026-10-02"));
    let prompts = world.prompts("reporter-pitch-1");
    assert!(!prompts[0].contains("A learned interview lesson."));
    assert!(prompts[1].contains("- interview: A learned interview lesson."));
}

#[test]
fn a_new_skill_is_added_and_a_bad_skill_name_is_repaired() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["add-skill", "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    assert_eq!(world.craft_log()[0], "Add the newsrack skill");
    assert!(
        world
            .newsroom
            .join("craft/skills/newsrack/SKILL.md")
            .exists()
    );

    refused_skill("bad-skill-name", "Problem: learning.json's skill name");
}

fn refused_skill(mode: &str, problem: &str) {
    let world = World::new();
    world.plan(json!({"readers-editor": [mode, "default"]}));
    succeeded(&world.cycle("2026-10-01"));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains(problem), "{}", prompts[1]);
    assert_eq!(world.result("2026-10-01")["reviewed"], true);
    assert_eq!(world.craft_log(), ["Founding craft"]);
}

#[test]
fn a_skill_name_with_a_slash_is_repaired_before_any_craft_is_committed() {
    refused_skill("slash-skill-name", "Problem: learning.json's skill name");
}

#[test]
fn an_uppercase_skill_name_is_repaired_before_any_craft_is_committed() {
    refused_skill(
        "uppercase-skill-name",
        "Problem: learning.json's skill name",
    );
}

#[test]
fn a_skill_path_outside_the_output_is_repaired_before_any_craft_is_committed() {
    for mode in ["outside-skill-path", "absolute-skill-path"] {
        refused_skill(mode, "Problem: learning.json's interview skill path");
    }
}

#[test]
fn a_skill_path_through_a_symlink_is_repaired_before_any_craft_is_committed() {
    refused_skill(
        "symlink-skill-path",
        "Problem: skills/interview/SKILL.md passes through a symlink",
    );
}

#[test]
fn an_empty_skill_replacement_is_repaired_before_any_craft_is_committed() {
    refused_skill(
        "empty-skill",
        "Problem: the interview skill replacement skills/interview/SKILL.md is empty",
    );
}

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

#[test]
fn a_skill_without_a_description_is_repaired_before_any_craft_is_committed() {
    refused_skill("heading-only-skill", "has no description line");
}
