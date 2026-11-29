//! Interrupted shifts resume their saved work, and each edition reaches readers once.

mod support;

use gazette_fakes::harness::{
    CORRECTION_NOTICE, LEARNED_SKILL, LEARNED_WALK_THE_BEAT, SOURCE_BYTES,
};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::process::Output;
use std::time::Duration;
use support::{
    World, anchor, kill, page, save_record, sealed_candidate, sealed_marks, stderr, succeeded,
    wait_exit, wait_gone,
};

const DATE: &str = "2026-10-01";
const NEXT: &str = "2026-10-02";

/// Kills the coordinator while a role waits, leaving its group alive.
fn crash_during(world: &World, task: &str) -> i32 {
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state(&format!("{task}.started"));
    let agent = world.agent_pid(task);
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    assert!(!wait_exit(&mut coordinator, Duration::from_secs(10)).success());
    agent
}

#[test]
fn a_new_day_records_the_works_that_claimed_it() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    assert_eq!(world.record()["day"]["works"], gazette::works_revision());
    world.release_agents();
    wait_gone(agent);
}

#[test]
fn a_day_claimed_by_another_works_is_refused() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    world.release_agents();
    wait_gone(agent);
    let other = "0123456789abcdef0123456789abcdef01234567";
    save_record(&world, |record| record["day"]["works"] = json!(other));
    let refused = world.day(DATE);
    assert_eq!(refused.status.code(), Some(2));
    let message = stderr(&refused);
    assert!(
        message.contains(other) && message.contains(gazette::works_revision()),
        "{message}"
    );
    assert!(
        message.contains("finish the day with the works that claimed it, or abandon it"),
        "{message}"
    );
    assert_eq!(world.record()["day"]["works"], other);
    // Abandonment is not guarded: the works that claimed the day may be gone.
    let config = world.config_arg().to_string();
    succeeded(&world.gazette(&[
        "abandon",
        "--config",
        &config,
        "--date",
        DATE,
        "--reason",
        "its works is gone",
    ]));
    assert!(world.record()["day"].is_null());
    assert_eq!(world.result(DATE)["outcome"], "abandoned");
}

#[test]
fn a_day_claimed_before_the_works_was_recorded_resumes() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    world.release_agents();
    wait_gone(agent);
    save_record(&world, |record| {
        record["day"].as_object_mut().unwrap().remove("works");
    });
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn sigterm_to_the_coordinator_terminates_the_agents_group() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state("observer-1.started");
    let agent = world.agent_pid("observer-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-TERM");
    assert_eq!(
        wait_exit(&mut coordinator, Duration::from_secs(20)).code(),
        Some(2)
    );
    let mut message = String::new();
    coordinator
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut message)
        .unwrap();
    assert!(message.contains("signal 15"), "{message}");
    wait_gone(agent);
    let exit: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/tasks/observer-1/attempt-1/exit.json")),
    )
    .unwrap();
    assert_eq!(exit["interrupted_by"], 15);
}

#[test]
fn after_sigkill_a_live_agent_refuses_a_duplicate_launch() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    let refused = world.day(DATE);
    // Release the group before assertions so a failed assertion leaves no waiting agent.
    world.release_agents();
    wait_gone(agent);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("still running"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.tasks(), ["observer-1"]);
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn after_sigkill_a_dead_agent_is_rerun_from_the_same_inputs_without_its_repair() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    let inputs = world.read(&format!("days/{DATE}/tasks/observer-1/inputs.json"));
    world.release_agents();
    succeeded(&world.day(DATE));
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem:"));
    assert_eq!(
        prompts[1],
        prompts[0].replace("/attempt-1/output", "/attempt-2/output")
    );
    assert_eq!(
        world.read(&format!("days/{DATE}/tasks/observer-1/inputs.json")),
        inputs
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn an_interruption_keeps_the_repair() {
    let world = World::new();
    world.plan(json!({"desk-conference": ["no-stories", "wait", "default"]}));
    let agent = crash_during(&world, "desk-conference-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    succeeded(&world.day(DATE));
    let prompts = world.prompts("desk-conference-1");
    assert_eq!(prompts.len(), 3);
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains("Problem: "));
    assert_eq!(
        prompts[2],
        prompts[1].replace("/attempt-2/output", "/attempt-3/output")
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn an_accepted_return_is_accepted_once() {
    let world = World::new();
    world.plan(json!({"desk-conference": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("desk-conference-1.started");
    let collision = world
        .newsroom
        .join("evidence/held")
        .join(gazette::json::sha256_hex(SOURCE_BYTES));
    fs::write(&collision, "different bytes\n").unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(2));
    assert!(
        stderr(&stopped).contains("already holds different bytes"),
        "{}",
        stderr(&stopped)
    );
    assert_eq!(
        world.record()["day"]["tasks"]["reporter-client-arrives-1"]["result"],
        "accepted"
    );
    assert!(
        world.record()["day"]["done"]
            .get("report-client-arrives-1")
            .is_none()
    );
    fs::remove_file(collision).unwrap();
    succeeded(&world.day(DATE));
    assert_eq!(world.prompts("reporter-client-arrives-1").len(), 1);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_collection_interrupted_after_its_baseline_reuses_it() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    let baseline = world.record()["day"]["done"]["collect"]["baseline"].clone();
    let baseline_bytes = world.read(baseline.as_str().unwrap());
    let changes = world.read(&format!("days/{DATE}/changes.json"));
    fs::write(
        world.newsroom.join(format!("days/{DATE}/collect.json")),
        gazette::json::to_bytes(&json!({"phase": "baseline", "baseline": baseline})),
    )
    .unwrap();
    save_record(&world, |record| {
        record["day"]["done"]
            .as_object_mut()
            .unwrap()
            .remove("collect");
    });
    world.release_agents();
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["baseline"], baseline);
    assert_eq!(world.read(baseline.as_str().unwrap()), baseline_bytes);
    assert_eq!(
        fs::read_dir(world.newsroom.join("baselines"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(world.read(&format!("days/{DATE}/changes.json")), changes);
    assert_eq!(world.statistics_dates(), [DATE]);
    assert_eq!(
        fs::read_dir(world.newsroom.join(format!("days/{DATE}")))
            .unwrap()
            .filter(|entry| entry.as_ref().unwrap().file_name() == "changes.json")
            .count(),
        1
    );
}

#[test]
fn a_day_stopped_after_the_edition_is_pushed_records_it_without_a_second_release() {
    let world = World::new();
    world.target.hold_pull(true);
    let stopped = world.day(DATE);
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("the site still serves no release"),
        "{}",
        stderr(&stopped)
    );
    assert_eq!(world.record()["publication"]["status"], "pending");
    assert_eq!(world.releases(), 1);
    world.target.hold_pull(false);
    world.target.pull();
    assert!(world.prompts("readers-editor").is_empty());
    assert!(world.record()["day"]["done"].get("press").is_none());
    // Keep the day active after the memo so the press outcome can be inspected.
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let press = world.record()["day"]["done"]["press"].clone();
    world.release_agents();
    let resumed = coordinator.wait_with_output().unwrap();
    succeeded(&resumed);
    assert_eq!(world.releases(), 2);
    assert!(press["receipt"].is_string(), "{press}");
    assert_eq!(world.result(DATE)["receipt"], press["receipt"]);
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_delivered_edition_waiting_for_the_press_record_keeps_one_version_per_receipt() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    let notice = fs::read_dir(world.newsroom.join("corrections/notices"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let id = notice.file_stem().unwrap().to_str().unwrap();
    let collision = world
        .newsroom
        .join(format!("corrections/resolved/{id}.json"));
    world.plan(json!({"desk-finish": "wait"}));
    let coordinator = world.spawn_day(NEXT);
    world.wait_for_state("desk-finish-1.started");
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different resolution\n").unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("already holds different bytes"),
        "{}",
        stderr(&stopped)
    );
    assert_eq!(world.record()["publication"]["status"], "delivered");
    assert!(world.record()["day"]["done"].get("press").is_none());
    let coverage = world.read("coverage.json");
    fs::remove_file(&collision).unwrap();
    succeeded(&world.day(NEXT));
    assert_eq!(world.read("coverage.json"), coverage);
    let coverage: Value = serde_json::from_slice(&coverage).unwrap();
    for story in coverage["stories"].as_array().unwrap() {
        let corrected = story["story_id"] == format!("{DATE}-client-arrives");
        assert_eq!(
            story["versions"].as_array().unwrap().len(),
            if corrected { 2 } else { 1 }
        );
        assert_eq!(story["current"], if corrected { 1 } else { 0 });
    }
    assert_eq!(world.releases(), 4);
    assert_eq!(world.prompts("readers-editor").len(), 2);
    assert_eq!(
        fs::read_dir(collision.parent().unwrap()).unwrap().count(),
        1
    );
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_memo_revision_commits_once_across_a_restart() {
    let world = World::new();
    let skill = support::craft::technique(gazette::roles::Role::Observer)
        .1
        .replace("observer-notice", "observer-walk-the-beat");
    world.craft.commit(
        "skills/observer-walk-the-beat/SKILL.md",
        &skill,
        "Give the observer a walking technique",
    );
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let output = world
        .newsroom
        .join(format!("days/{DATE}/tasks/readers-editor/attempt-1/output"));
    let skill = output.join("skills/observer/walk-the-beat/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(skill, LEARNED_WALK_THE_BEAT).unwrap();
    fs::create_dir(output.join("corrections")).unwrap();
    fs::write(
        output.join(format!("corrections/{DATE}-client-arrives.md")),
        CORRECTION_NOTICE,
    )
    .unwrap();
    let identity = json!({"date": DATE, "notice": CORRECTION_NOTICE, "story_id": format!("{DATE}-client-arrives")});
    let id = gazette::json::sha256_hex(&gazette::json::to_bytes(&identity))[..24].to_string();
    let collision = world.newsroom.join(format!("corrections/notices/{id}.md"));
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different notice\n").unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("already holds different bytes"),
        "{}",
        stderr(&stopped)
    );
    let log = world.craft_log();
    assert_eq!(
        log,
        [
            "Revise the observer's walk-the-beat skill",
            "Give the observer a walking technique",
            "Founding craft"
        ]
    );
    assert_eq!(
        world.record()["day"]["tasks"]["readers-editor"]["result"],
        "accepted"
    );
    assert!(world.record()["day"]["done"].get("memo").is_none());
    fs::remove_file(&collision).unwrap();
    succeeded(&world.day(DATE));
    assert_eq!(world.craft_log(), log);
    assert_eq!(
        world.main_log(),
        [
            format!("Memo on the edition of {DATE}"),
            format!("Edition of {DATE}")
        ]
    );
    assert_eq!(fs::read_to_string(collision).unwrap(), CORRECTION_NOTICE);
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.result(DATE)["memo"], true);
}

/// Prevents only the final result from being written; shifts can finish saving.
fn stop_before_close(world: &World) -> Output {
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("observer-1.started");
    fs::create_dir(world.newsroom.join(format!("days/{DATE}/result.json"))).unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    fs::remove_dir(world.newsroom.join(format!("days/{DATE}/result.json"))).unwrap();
    stopped
}

#[test]
fn a_day_stopped_after_its_notices_are_queued_closes_without_another_role() {
    let world = World::new();
    world.plan(json!({"observer": "wait", "readers-editor": ["correct", "default"]}));
    let stopped = stop_before_close(&world);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("result.json"),
        "{}",
        stderr(&stopped)
    );
    assert!(world.record()["day"]["done"]["press"]["receipt"].is_string());
    assert!(world.record()["day"]["done"]["memo"]["memo"].is_string());
    let notices: Vec<_> = fs::read_dir(world.newsroom.join("corrections/notices"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(notices.len(), 1);
    let notice = fs::read(&notices[0]).unwrap();
    let pending_path = notices[0].file_stem().unwrap().to_str().unwrap();
    let pending_path = format!("corrections/{pending_path}.json");
    let pending = world.read(&pending_path);
    let launched = world.tasks().len();
    // Replay the accepted memo from just before its completion record. Its
    // persisted start time must give the already queued notice identical bytes.
    save_record(&world, |record| {
        record["day"]["done"]
            .as_object_mut()
            .unwrap()
            .remove("memo");
    });
    let replayed = world.day(DATE);
    succeeded(&replayed);
    assert_eq!(world.tasks().len(), launched);
    assert_eq!(world.read(&pending_path), pending);
    assert_eq!(fs::read(&notices[0]).unwrap(), notice);
    assert_eq!(
        fs::read_dir(notices[0].parent().unwrap()).unwrap().count(),
        1
    );
    assert!(world.record()["day"].is_null());
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert_eq!(world.releases(), 2);
    succeeded(&world.day(NEXT));
    let tasks = world.tasks();
    assert!(tasks[launched].starts_with("correction-"), "{tasks:?}");
    assert_eq!(tasks[launched + 1], "observer-1");
}

#[test]
fn a_failed_memo_stopped_before_the_close_is_carried_into_the_result() {
    let world = World::new();
    world.plan(json!({"observer": "wait", "readers-editor": ["missing-memo", "missing-memo"]}));
    let stopped = stop_before_close(&world);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("result.json"),
        "{}",
        stderr(&stopped)
    );
    assert_eq!(world.prompts("readers-editor").len(), 2);
    let diagnostic = world.read(&format!("days/{DATE}/memo-failure.txt"));
    let launched = world.tasks().len();
    succeeded(&world.day(DATE));
    assert_eq!(world.tasks().len(), launched);
    assert_eq!(world.prompts("readers-editor").len(), 2);
    assert_eq!(world.releases(), 1);
    assert_eq!(
        world.read(&format!("days/{DATE}/memo-failure.txt")),
        diagnostic
    );
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published");
    assert_eq!(result["memo"], false);
    assert!(
        result["memo_failure"]
            .as_str()
            .unwrap()
            .contains("memo.md is missing")
    );
    assert!(result["failure"].is_null());
}

#[test]
fn repeated_days_launch_nothing_while_a_role_is_live() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    let refused: Vec<_> = (0..3).map(|_| world.day(DATE)).collect();
    world.release_agents();
    wait_gone(agent);
    for output in refused {
        assert_eq!(output.status.code(), Some(2));
        assert!(
            stderr(&output).contains("still running"),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(world.tasks(), ["observer-1"]);
}

/// Edits the craft repository in place the way a stray agent might: a
/// committed change to the reader page and an untracked skill.
fn edit_craft_in_place(world: &World) {
    let craft = &world.craft.path;
    fs::write(craft.join("reader.md"), "# The reader\n\nA stray edit.\n").unwrap();
    let committed = std::process::Command::new("git")
        .arg("-C")
        .arg(craft)
        .args([
            "-c",
            "user.name=Stray",
            "-c",
            "user.email=stray@example.invalid",
            "commit",
            "--quiet",
            "--all",
            "--message",
            "Stray commit",
        ])
        .status()
        .unwrap();
    assert!(committed.success());
    let stray = craft.join("skills/desk-stray/SKILL.md");
    fs::create_dir_all(stray.parent().unwrap()).unwrap();
    fs::write(stray, LEARNED_SKILL).unwrap();
}

/// The checkout holds its fixture craft, and the record holds the day's memo.
fn the_checkout_and_record_hold_the_accepted_work(world: &World) {
    assert_eq!(world.craft_log(), ["Founding craft"]);
    let craft = &world.craft.path;
    assert_eq!(
        fs::read_to_string(craft.join("reader.md")).unwrap(),
        support::craft::READER
    );
    assert!(!craft.join("skills/desk-stray").exists());
    assert!(!craft.join("memos").exists());
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/memo.md")),
        gazette_fakes::harness::MEMO.as_bytes()
    );
}

#[test]
fn a_memo_attempt_that_edited_the_craft_and_settled_after_a_crash_is_repaired() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["wait", "default"]}));
    let agent = crash_during(&world, "readers-editor");
    edit_craft_in_place(&world);
    let index = world
        .newsroom
        .join(format!("days/{DATE}/tasks/standards-1/edition.json"));
    // While the attempt is live, a rerun touches neither its craft edits nor
    // anything it reads.
    let refused = world.day(DATE);
    let stray = world.craft.path.join("skills/desk-stray/SKILL.md");
    let still_there = stray.is_file();
    world.release_agents();
    wait_gone(agent);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("still running"),
        "{}",
        stderr(&refused)
    );
    assert!(still_there, "a rerun discarded a live attempt's edits");
    assert!(index.is_file());
    // The attempt settled and its exit was recorded before the coordinator
    // could judge it.
    let attempt = world
        .newsroom
        .join(format!("days/{DATE}/tasks/readers-editor/attempt-1"));
    assert!(attempt.join("output/memo.md").is_file());
    fs::write(
        attempt.join(agent_launch::EXIT),
        gazette::json::to_bytes(&json!({
            "code": 0,
            "signal": null,
            "group_killed": false,
            "interrupted_by": null
        })),
    )
    .unwrap();
    succeeded(&world.day(DATE));
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Problem: the craft repository was edited in place"),
        "{}",
        prompts[1]
    );
    the_checkout_and_record_hold_the_accepted_work(&world);
    assert_eq!(world.result(DATE)["memo"], true);
}

#[test]
fn a_memo_relaunch_starts_from_the_craft_its_crashed_attempt_edited() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["wait", "default"]}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let agent = world.agent_pid("readers-editor");
    edit_craft_in_place(&world);
    kill(-agent, "-KILL");
    let finished = coordinator.wait_with_output().unwrap();
    succeeded(&finished);
    let prompts = world.prompts("readers-editor");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem:"), "{}", prompts[1]);
    the_checkout_and_record_hold_the_accepted_work(&world);
    assert_eq!(world.result(DATE)["memo"], true);
}

#[test]
fn a_rerun_leaves_a_live_standards_shift_its_edition_index() {
    let world = World::new();
    world.plan(json!({"standards": "wait"}));
    let agent = crash_during(&world, "standards-1");
    let index = world
        .newsroom
        .join(format!("days/{DATE}/tasks/standards-1/edition.json"));
    let before = fs::metadata(&index).unwrap();
    let refused = world.day(DATE);
    let after = fs::metadata(&index).unwrap();
    world.release_agents();
    wait_gone(agent);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("still running"),
        "{}",
        stderr(&refused)
    );
    use std::os::unix::fs::MetadataExt;
    assert_eq!(after.ino(), before.ino(), "the index was rewritten");
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_memo_committed_before_its_step_is_saved_is_adopted() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    world.target.refuse_push(true);
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    let record = world.record();
    let path = record["memo_publication"]["intent"].as_str().unwrap();
    let mut intent: Value = serde_json::from_slice(&world.read(path)).unwrap();
    let commit = intent["steps"]["main"].clone();
    intent["steps"]["main"] = Value::Null;
    fs::write(
        world.newsroom.join(path),
        serde_json::to_vec(&intent).unwrap(),
    )
    .unwrap();
    world.target.refuse_push(false);
    succeeded(&world.day(DATE));
    let resumed: Value = serde_json::from_slice(&world.read(path)).unwrap();
    assert_eq!(resumed["steps"]["main"], commit);
    assert_eq!(
        world.main_log(),
        [
            format!("Memo on the edition of {DATE}"),
            format!("Edition of {DATE}")
        ]
    );
    assert_eq!(
        world.pages_log(),
        [
            format!("Release the memo on the edition of {DATE}"),
            format!("Release the edition of {DATE}")
        ]
    );
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.result(DATE)["memo"], true);
}

const LEAD: &str = "2026-10-01-client-arrives";

#[test]
fn a_day_whose_delivery_was_stopped_and_whose_sealed_marks_were_then_lost_publishes_the_release_it_began()
 {
    let world = World::new();
    world.plan(json!({"copy-desk": "links"}));
    world.target.refuse_push(true);
    let stopped = world.day(DATE);
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    assert_eq!(world.record_log("main")[0], format!("Edition of {DATE}"));
    assert_eq!(world.releases(), 0);
    let commit = std::process::Command::new("git")
        .arg("-C")
        .arg(&world.record)
        .args(["rev-parse", "refs/heads/main"])
        .output()
        .unwrap();
    let commit = String::from_utf8(succeeded(&commit).stdout.clone())
        .unwrap()
        .trim()
        .to_string();
    // The delivery's intent holds what it began to print; the sealed marks
    // it was settled from are lost.
    let links = sealed_marks(&world, DATE)["articles"][LEAD]["links"].clone();
    assert_eq!(links.as_array().unwrap().len(), 1, "{links}");
    fs::remove_file(sealed_candidate(&world, DATE).join("marks.json")).unwrap();
    world.target.refuse_push(false);
    succeeded(&world.day(DATE));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published", "{result}");
    assert!(result.get("copy_desk").is_none(), "{result}");
    // The edition commit made before the stop is the one delivered, and the
    // site holds its release and the memo's.
    assert!(world.target.commits("main").contains(&commit), "{commit}");
    assert_eq!(
        world
            .main_log()
            .iter()
            .filter(|subject| **subject == format!("Edition of {DATE}"))
            .count(),
        1
    );
    assert_eq!(world.releases(), 2);
    let story = page(&world, &format!("stories/{LEAD}/index.html"));
    assert!(story.contains(&anchor(&links[0])), "{story}");
    let report = world
        .newsroom
        .join(format!("days/{DATE}/copy-desk-report.md"));
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/copy-desk.md")),
        fs::read(&report).unwrap()
    );
    let prompt = world.prompt("readers-editor");
    assert!(
        prompt.contains(&format!("- copy desk report: {}", report.display())),
        "{prompt}"
    );
}

#[test]
fn sealed_marks_lost_before_the_press_leave_the_edition_published_unlinked_and_say_so() {
    let world = World::new();
    world.plan(json!({"copy-desk": "links"}));
    // A `pages` tip that holds no release stops the press before its
    // delivery begins, after the copy desk's step.
    world.stray_pages(true);
    let stopped = world.day(DATE);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(world.record()["day"]["done"]["copy-desk"].is_object());
    assert!(world.record()["publication"].is_null());
    let links = sealed_marks(&world, DATE)["articles"][LEAD]["links"].clone();
    assert_eq!(links.as_array().unwrap().len(), 1, "{links}");
    fs::remove_file(sealed_candidate(&world, DATE).join("marks.json")).unwrap();
    world.stray_pages(false);
    let output = world.day(DATE);
    succeeded(&output);
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published", "{result}");
    assert_eq!(result["memo"], true, "{result}");
    let reason = result["copy_desk"].as_str().unwrap_or_default();
    assert!(reason.contains("sealed marks"), "{result}");
    assert!(
        stderr(&output).contains(&format!("gazette: the copy desk: {reason}\n")),
        "{}",
        stderr(&output)
    );
    let story = page(&world, &format!("stories/{LEAD}/index.html"));
    assert!(!story.contains(&anchor(&links[0])), "{story}");
    assert!(
        world
            .target
            .show(
                "main",
                &format!("editions/{DATE}/client-arrives/marks.json")
            )
            .is_none()
    );
}
