//! The reader's editor's memo and revisions reach tomorrow's newsroom.

mod support;

use gazette::filing::Rule;
use gazette::roles::Role;
use gazette_fakes::harness::{CORRECTION_NOTICE, LEARNED_READER, LEARNED_SKILL, MEMO};
use serde_json::{Value, json};
use std::fs;
use support::craft::shift_body;
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";

#[test]
fn the_memo_is_committed_and_read_by_every_role_the_next_day() {
    let world = World::new();
    world.without_craft();
    succeeded(&world.day(DATE));
    assert_eq!(
        world.craft_log(),
        ["File the memo for 2026-10-15", "Founding craft"]
    );
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/memos/2026-10-15.md")).unwrap(),
        MEMO
    );
    let launched = world.launches().len();
    succeeded(&world.day(NEXT));
    let memo = format!("# Yesterday's memo\n\n{MEMO}");
    for task in ["observer-1", "desk-finish-1"] {
        assert!(world.prompt(task).contains(&memo), "{task}");
    }
    for launch in &world.launches()[launched..] {
        assert!(
            launch["prompt"].as_str().unwrap().contains(&memo),
            "{}",
            launch["task"]
        );
    }
}

#[test]
fn the_reader_s_editor_reads_the_published_edition_at_its_public_address() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let prompt = world.prompt("readers-editor");
    let lines: Vec<&str> = prompt.lines().collect();
    let address = lines
        .iter()
        .position(|line| line.starts_with("- edition address: "))
        .unwrap_or_else(|| panic!("{prompt}"));
    assert!(
        lines[address].ends_with(&format!("/editions/{DATE}/")),
        "{}",
        lines[address]
    );
    assert!(
        lines[address + 1].starts_with("  The published edition's public address"),
        "{}",
        lines[address + 1]
    );
    assert!(!prompt.contains("- edition: "), "{prompt}");
}

#[test]
fn a_skill_revision_is_committed_and_in_the_next_days_prompt() {
    let world = World::new();
    let skill = support::craft::technique(gazette::roles::Role::Observer)
        .1
        .replace("observer-notice", "observer-walk-the-beat");
    world.craft.commit(
        "skills/observer-walk-the-beat/SKILL.md",
        &skill,
        "Give the observer a walking technique",
    );
    world.plan(json!({"readers-editor": ["revise-walk-the-beat", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world.craft_log(),
        [
            "Revise the observer's walk-the-beat skill",
            "Give the observer a walking technique",
            "Founding craft"
        ]
    );
    assert_eq!(
        world.craft.file("skills/observer-walk-the-beat/SKILL.md"),
        gazette_fakes::harness::LEARNED_WALK_THE_BEAT
    );
    assert!(!world.prompt("observer-1").contains(LEARNED_SKILL.trim()));
    succeeded(&world.day(NEXT));
    assert!(world.prompt("observer-1").contains(LEARNED_SKILL.trim()));
    assert!(!world.prompt("desk-finish-1").contains(LEARNED_SKILL.trim()));
}

#[test]
fn a_new_skill_is_added_after_the_shift() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["add-skill", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world.craft_log(),
        ["Add the desk's newsrack skill", "Founding craft"]
    );
    let newsrack = "# Newsrack\n\nA learned newsrack lesson.";
    assert_eq!(
        world.craft.file("skills/desk-newsrack/SKILL.md"),
        format!(
            "---\nname: desk-newsrack\ndescription: Read when a story needs a newsrack lesson.\n---\n\n{newsrack}\n"
        )
    );
    assert!(!world.prompt("desk-finish-1").contains(newsrack));
    succeeded(&world.day(NEXT));
    let desk = world.prompt("desk-finish-1");
    let shift = shift_body(Role::Desk);
    assert!(
        desk.find(shift.trim()).unwrap() < desk.find(newsrack).unwrap(),
        "{desk}"
    );
}

#[test]
fn the_reader_page_revision_is_one_commit_and_the_memo_goes_to_the_record() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["revise-reader", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world.craft_log(),
        ["Revise the reader page", "Founding craft"]
    );
    assert_eq!(world.craft.file("reader.md"), LEARNED_READER);
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/memo.md")),
        MEMO.as_bytes()
    );
    assert!(!world.craft.path.join("memos").exists());
    let launched = world.launches().len();
    succeeded(&world.day(NEXT));
    for launch in &world.launches()[launched..] {
        assert!(
            launch["prompt"]
                .as_str()
                .unwrap()
                .contains(&format!("# The reader\n\n{LEARNED_READER}")),
            "{}",
            launch["task"]
        );
    }
}

#[test]
fn a_skill_revision_that_states_a_filing_label_is_repaired_before_anything_is_committed() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["form-in-skill", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Rule: A skill states no label or section title the works checks"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert!(
        !world
            .craft
            .file("skills/standards-notice/SKILL.md")
            .contains("**Checked by.** reads against the sources.")
    );
    assert!(
        !world
            .craft
            .path
            .join("skills/standards-check-the-facts")
            .exists()
    );
}

#[test]
fn a_skill_outside_the_roles_or_without_frontmatter_is_repaired_before_anything_is_committed() {
    for (mode, problem) in [
        ("bad-role-dir", "skills/boss/ names no role"),
        (
            "bad-skill-name",
            "skills/observer/Bad Name/ must be named with lowercase letters, digits and hyphens",
        ),
        (
            "empty-skill",
            "skills/observer/walk-the-beat/SKILL.md is empty",
        ),
        (
            "nested-skill",
            "skills/observer/walk-the-beat/SKILL.md needs frontmatter with name and description",
        ),
    ] {
        let world = World::new();
        let log = world.craft_log();
        world.plan(json!({"readers-editor": [mode, "default"]}));
        succeeded(&world.day(DATE));
        let prompts = world.prompts("readers-editor");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(
            prompts[1].contains(&format!("Problem: {problem}")),
            "{mode}: {}",
            prompts[1]
        );
        if mode == "nested-skill" {
            assert!(
                prompts[1].contains(&format!("Rule: {}", Rule::SkillFrontmatter.statement())),
                "{}",
                prompts[1]
            );
        }
        assert_eq!(world.craft_log(), log, "{mode}");
        assert_eq!(world.result(DATE)["memo"], true, "{mode}");
        assert!(!world.craft.path.join("skills/boss-x").exists());
        assert!(!world.craft.path.join("skills/observer-Bad Name").exists());
        assert!(
            !world
                .craft
                .path
                .join("skills/observer-walk-the-beat")
                .exists()
        );
    }
}

fn failed_memo(world: &World, problem: &str) {
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published");
    assert_eq!(result["memo"], false);
    assert!(
        result["memo_failure"].as_str().unwrap().contains(problem),
        "{result}"
    );
    let diagnostic = String::from_utf8(world.read("days/2026-10-15/memo-failure.txt")).unwrap();
    assert!(diagnostic.contains(problem), "{diagnostic}");
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert_eq!(world.main_log(), [format!("Edition of {DATE}")]);
    assert!(world.record()["memo_publication"].is_null());
    assert_eq!(
        world
            .public("stories/2026-10-15-client-arrives/index.html")
            .0,
        200
    );
    assert_eq!(world.public("editions/2026-10-15/index.html").0, 200);
    assert_eq!(world.releases(), 1);
}

#[test]
fn a_missing_memo_fails_the_review_and_the_edition_stands() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["missing-memo", "missing-memo"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("Problem: memo.md is missing"));
    failed_memo(&world, "memo.md is missing");
}

#[test]
fn the_craft_is_read_only_to_a_shift_and_a_stray_edit_is_discarded() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["dirty-craft", "default"]}));
    succeeded(&world.day(DATE));
    // The confinement refuses the shift's edit in place, so its attempt fails
    // and the relaunch files the memo.
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem:"), "{}", prompts[1]);
    assert_eq!(world.result(DATE)["memo"], true);
    assert_eq!(world.craft_log(), ["Founding craft"]);
    let reader = world.craft.path.join("reader.md");
    assert_ne!(fs::read_to_string(&reader).unwrap(), LEARNED_READER);

    fs::write(&reader, LEARNED_READER).unwrap();
    let stray = world.craft.path.join("skills/desk-stray/SKILL.md");
    fs::create_dir_all(stray.parent().unwrap()).unwrap();
    fs::write(&stray, LEARNED_SKILL).unwrap();
    succeeded(&world.day(NEXT));
    assert_eq!(world.prompts("readers-editor").len(), 3);
    assert_eq!(world.result(NEXT)["memo"], true);
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert_ne!(fs::read_to_string(&reader).unwrap(), LEARNED_READER);
    assert!(!stray.exists());
    assert_eq!(world.releases(), 4);
}

#[test]
fn a_correction_notice_is_queued_for_the_next_day() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.day(DATE));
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
    assert_eq!(record["story_id"], "2026-10-15-client-arrives");
    assert_eq!(record["date"], DATE);
    let id = pending[0].file_stem().unwrap().to_str().unwrap();
    assert_eq!(id.len(), 24);
    assert_eq!(
        fs::read_to_string(world.newsroom.join(format!("corrections/notices/{id}.md"))).unwrap(),
        CORRECTION_NOTICE
    );
    assert!(
        !world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .exists()
    );
    assert!(
        !world
            .tasks()
            .iter()
            .any(|task| task.starts_with("correction-"))
    );
}

#[test]
fn a_correction_for_an_undelivered_story_is_repaired() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["unknown-story-correction", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("Problem: corrections/2000-01-01-unknown.md corrects 2000-01-01-unknown, which has not been delivered"), "{}", prompts[1]);
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert!(!world.newsroom.join("corrections/notices").exists());
}

#[test]
fn an_unrepaired_unknown_role_or_undelivered_correction_commits_nothing_and_the_edition_stands() {
    for (mode, problem) in [
        ("bad-role-dir", "skills/boss/ names no role"),
        (
            "unknown-story-correction",
            "corrections/2000-01-01-unknown.md corrects 2000-01-01-unknown, which has not been delivered",
        ),
    ] {
        let world = World::new();
        world.plan(json!({"readers-editor": [mode, mode]}));
        succeeded(&world.day(DATE));
        let prompts = world.prompts("readers-editor");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(
            prompts[1].contains(&format!("Problem: {problem}")),
            "{}",
            prompts[1]
        );
        failed_memo(&world, problem);
        assert!(!world.newsroom.join("corrections/notices").exists());
        assert!(!world.craft.path.join("skills/boss-x").exists());
    }
}

#[test]
fn a_refused_push_of_the_memo_leaves_the_day_waiting_and_the_next_run_pushes_it() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    world.target.refuse_push(true);
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    assert!(stderr(&stopped).contains("pending"), "{}", stderr(&stopped));
    assert_eq!(world.main_log(), [format!("Edition of {DATE}")]);
    assert_eq!(world.record()["memo_publication"]["status"], "pending");
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
    let edition = world.record()["publication"].clone();
    let memo = world.record()["memo_publication"].clone();
    assert_ne!(memo["action"], edition["action"]);
    let intent_path = memo["intent"].as_str().unwrap();
    let intent: Value = serde_json::from_slice(&world.read(intent_path)).unwrap();
    assert_eq!(intent["kind"], json!({"type": "memo", "date": DATE}));
    assert_eq!(
        intent["selection"]["sha256"],
        gazette::json::sha256_hex(MEMO.as_bytes())
    );
    assert!(intent["steps"]["pages"]["commit"].is_string());
    let commit = intent["steps"]["main"].as_str().unwrap();
    world.target.refuse_push(false);
    succeeded(&world.day(DATE));
    let record = world.record();
    assert_eq!(record["publication"], edition);
    assert_eq!(record["memo_publication"]["status"], "delivered");
    assert_eq!(world.result(DATE)["memo"], true);
    assert_eq!(
        world.main_log(),
        [
            format!("Memo on the edition of {DATE}"),
            format!("Edition of {DATE}")
        ]
    );
    assert_eq!(
        world.record_file(commit, &format!("editions/{DATE}/memo.md")),
        MEMO.as_bytes()
    );
    assert_eq!(
        world.pages_log(),
        [
            format!("Release the memo on the edition of {DATE}"),
            format!("Release the edition of {DATE}")
        ]
    );
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.craft_log(), ["Founding craft"]);
    let receipt: Value = serde_json::from_slice(
        &world.read(record["memo_publication"]["receipt"].as_str().unwrap()),
    )
    .unwrap();
    assert_eq!(receipt["main_commit"], commit);
    assert_eq!(receipt["pages_commit"], intent["steps"]["pages"]["commit"]);
    assert_eq!(
        receipt["release_id"],
        intent["steps"]["pages"]["release_id"]
    );
    assert_eq!(record["last_receipt"], edition["receipt"]);
}
