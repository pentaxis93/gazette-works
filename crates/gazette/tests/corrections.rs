//! The desk repairs published stories before observation and carries notices in the edition.

mod support;

use gazette_fakes::harness::{PUBLIC_NOTICE, value};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use support::{World, save_record, stderr, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";
const STORY: &str = "2026-10-15-client-arrives";

fn pending(world: &World) -> Vec<PathBuf> {
    fs::read_dir(world.newsroom.join("corrections"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect()
}

#[test]
fn a_pending_correction_is_handed_to_the_desk_after_collection_and_published_with_the_edition() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"], "correction": "wait"}));
    succeeded(&world.day(DATE));
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let id = notices[0].file_stem().unwrap().to_str().unwrap();
    let launched = world.tasks().len();
    let coordinator = world.spawn_day(NEXT);
    world.wait_for_state(&format!("correction-{id}.started"));
    let collected = world.record()["day"]["done"]["collect"].clone();
    let statistics = world.statistics_dates();
    world.release_agents();
    succeeded(&coordinator.wait_with_output().unwrap());
    assert!(collected["baseline"].is_string(), "{collected}");
    assert_eq!(statistics, [DATE, NEXT]);
    let tasks = world.tasks()[launched..].to_vec();
    assert_eq!(tasks[0], format!("correction-{id}"));
    assert_eq!(tasks[1], "observer-1");
    let prompt = world.prompt(&tasks[0]);
    assert!(value(&prompt, "earlier uncertainty").is_none());
    assert!(
        value(&prompt, "correction notice")
            .unwrap()
            .ends_with(&format!("/corrections/notices/{id}.md"))
    );
    assert!(
        value(&prompt, "published article")
            .unwrap()
            .ends_with("/articles/client-arrives.json")
    );
    let held: Vec<String> =
        serde_json::from_str(value(&prompt, "held source descriptors").unwrap()).unwrap();
    assert_eq!(held.len(), 1);
    assert!(std::path::Path::new(&held[0]).is_file());
    let (status, page) = world.public("stories/2026-10-15-client-arrives/index.html");
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(
        page.contains(&format!(
            r#"<aside class="correction"><h2>Correction</h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{page}"
    );
    let (status, dated) = world.public("editions/2026-10-15/index.html");
    assert_eq!(status, 200);
    let dated = String::from_utf8(dated).unwrap();
    assert!(
        dated.contains(&format!(
            r#"<aside class="correction"><h2>Correction</h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{dated}"
    );
    let (status, edition) = world.public("editions/2026-10-16/index.html");
    assert_eq!(status, 200);
    let edition = String::from_utf8(edition).unwrap();
    let corrections = edition.split("<h2>Corrections</h2>").nth(1).unwrap();
    assert!(
        corrections.contains("/stories/2026-10-15-client-arrives/"),
        "{edition}"
    );
    assert!(corrections.contains(PUBLIC_NOTICE.trim()), "{edition}");
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let story = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == STORY)
        .unwrap();
    assert_eq!(story["versions"].as_array().unwrap().len(), 2);
    assert_eq!(story["current"], 1);
    assert_eq!(story["versions"][1]["kind"], "correction");
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
    assert!(
        world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .is_file()
    );
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_correction_to_an_earlier_five_field_story_receives_its_uncertainty_text() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    world.retain_article_with_uncertainty(STORY, "Only one export was tried.");
    succeeded(&world.day(NEXT));
    let prompt = world.correction_prompt();
    assert_eq!(
        value(&prompt, "earlier uncertainty").unwrap(),
        "Only one export was tried."
    );
    assert!(world.delivered_article(STORY).get("uncertainty").is_none());
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn an_unresolved_correction_fails_the_day_before_the_observer() {
    let world = World::new();
    world.plan(
        json!({"readers-editor": ["correct", "default"], "correction": ["bad-type", "bad-type"]}),
    );
    succeeded(&world.day(DATE));
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let id = notices[0].file_stem().unwrap().to_str().unwrap();
    let before = fs::read(&notices[0]).unwrap();
    let page = world.public("stories/2026-10-15-client-arrives/index.html");
    let launched = world.tasks().len();
    assert_eq!(world.day(NEXT).status.code(), Some(3));
    assert_eq!(
        world.tasks()[launched..],
        [format!("correction-{id}"), format!("correction-{id}")]
    );
    let prompts = world.prompts(&format!("correction-{id}"));
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Problem: article.json is not valid:"),
        "{}",
        prompts[1]
    );
    assert!(prompts[1].contains("invalid type"), "{}", prompts[1]);
    assert_eq!(world.result(NEXT)["outcome"], "failed");
    assert!(
        world.result(NEXT)["failure"]
            .as_str()
            .unwrap()
            .contains("invalid type")
    );
    assert_eq!(pending(&world), notices);
    assert_eq!(fs::read(&notices[0]).unwrap(), before);
    assert!(
        !world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .exists()
    );
    assert_eq!(
        world.public("stories/2026-10-15-client-arrives/index.html"),
        page
    );
    assert_eq!(world.public("editions/2026-10-16/index.html").0, 404);
    assert_eq!(world.activations(), 1);
}

#[test]
fn a_corrected_article_with_uncertainty_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"], "correction": ["uncertainty-field", "default"]}));
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    let task = world
        .tasks()
        .into_iter()
        .find(|task| task.starts_with("correction-"))
        .unwrap();
    let prompts = world.prompts(&task);
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Problem: article.json is not valid: unknown field `uncertainty`"),
        "{}",
        prompts[1]
    );
    assert!(world.delivered_article(STORY).get("uncertainty").is_none());
    assert_eq!(world.result(NEXT)["outcome"], "published");
    assert!(
        String::from_utf8(
            world
                .public("stories/2026-10-15-client-arrives/index.html")
                .1
        )
        .unwrap()
        .contains(PUBLIC_NOTICE.trim())
    );
}

#[test]
fn a_correction_repeated_by_a_restart_writes_the_same_notice_once() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let output = world
        .newsroom
        .join("days/2026-10-15/tasks/readers-editor/attempt-1/output/corrections");
    fs::create_dir(&output).unwrap();
    fs::write(
        output.join("2026-10-15-client-arrives.md"),
        gazette_fakes::harness::CORRECTION_NOTICE,
    )
    .unwrap();
    let result_path = world.newsroom.join("days/2026-10-15/result.json");
    fs::create_dir(&result_path).unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("result.json"),
        "{}",
        stderr(&stopped)
    );
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let queued = fs::read(&notices[0]).unwrap();
    let notice: Value = serde_json::from_slice(&queued).unwrap();
    let prose = world.read(notice["notice"].as_str().unwrap());
    let log = world.craft_log();
    assert_eq!(log, ["File the memo for 2026-10-15", "Founding craft"]);
    // Resume after queuing and before saving the memo's completion.
    save_record(&world, |record| {
        record["day"]["done"]
            .as_object_mut()
            .unwrap()
            .remove("memo");
    });
    // HEAD holds the memo even if its worktree copy needs rematerializing.
    let memo = world.newsroom.join("craft/memos/2026-10-15.md");
    fs::remove_file(&memo).unwrap();
    fs::remove_dir(result_path).unwrap();
    succeeded(&world.day(DATE));
    assert_eq!(
        fs::read_to_string(memo).unwrap(),
        gazette_fakes::harness::MEMO
    );
    assert_eq!(pending(&world), notices);
    assert_eq!(fs::read(&notices[0]).unwrap(), queued);
    assert_eq!(world.read(notice["notice"].as_str().unwrap()), prose);
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/notices"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(world.craft_log(), log);
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.activations(), 1);
    assert_eq!(world.result(DATE)["memo"], true);
}
