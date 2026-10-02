//! A restarted cycle recovers every hand-over without duplicating or losing it.

mod support;

use gazette_fakes::harness::{CORRECTION_NOTICE, SOURCE_BYTES};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::time::Duration;
use support::{World, kill, stderr, succeeded, wait_exit, wait_gone};

const CYCLE: &str = "2026-10-01";

/// Starts the cycle, waits for `task`'s agent, SIGKILLs the coordinator and
/// returns the waiting agent's pid.
fn crash_during(world: &World, task: &str) -> i32 {
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state(&format!("{task}.started"));
    let agent = world.agent_pid(task);
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    agent
}

#[test]
fn sigterm_to_the_coordinator_terminates_the_agents_group() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("reporter-pitch-1.started");
    let agent = world.agent_pid("reporter-pitch-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-TERM");
    let status = wait_exit(&mut coordinator, Duration::from_secs(20));
    assert_eq!(status.code(), Some(2));
    let mut message = String::new();
    coordinator
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut message)
        .unwrap();
    assert!(message.contains("signal 15"), "{message}");
    wait_gone(agent);
    let exit: Value = serde_json::from_slice(&world.read(&format!(
        "work/{CYCLE}/tasks/reporter-pitch-1/attempt-1/exit.json"
    )))
    .unwrap();
    assert_eq!(exit["interrupted_by"], 15);
}

#[test]
fn after_sigkill_a_live_agent_refuses_a_duplicate_launch() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let agent = crash_during(&world, "reporter-pitch-1");
    let refused = world.cycle(CYCLE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("still running"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.prompts("reporter-pitch-1").len(), 1);
    world.release_agents();
    wait_gone(agent);
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("reporter-pitch-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem:"));
    assert!(prompts[1].contains("/attempt-2/output"));
}

#[test]
fn after_sigkill_a_dead_agent_is_rerun_from_the_same_inputs_without_its_repair() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let agent = crash_during(&world, "reporter-pitch-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    world.release_agents();
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("reporter-pitch-1");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1],
        prompts[0].replace("/attempt-1/output", "/attempt-2/output")
    );
}

#[test]
fn an_interruption_keeps_the_repair() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "wait", "default"]}));
    let agent = crash_during(&world, "writer-1");
    kill(-agent, "-KILL");
    wait_gone(agent);
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("writer-1");
    assert_eq!(prompts.len(), 3);
    assert!(prompts[1].contains("Problem: ") && prompts[2].contains("Problem: "));
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn an_accepted_return_is_accepted_once() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-30"));
    world.plan(json!({}));
    let collision = world
        .newsroom
        .join("evidence/held")
        .join(gazette::json::sha256_hex(SOURCE_BYTES));
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different bytes\n").unwrap();
    let stopped = world.cycle(CYCLE);
    assert_eq!(stopped.status.code(), Some(2));
    assert!(
        stderr(&stopped).contains("already holds different bytes"),
        "{}",
        stderr(&stopped)
    );
    fs::remove_file(&collision).unwrap();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.prompts("reporter-report-1").len(), 1);
}

#[test]
fn a_craft_revision_commits_once_across_a_restart() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-30"));
    world.plan(json!({"readers-editor": "revise-and-correct"}));
    let identity = json!({"cycle": CYCLE, "story_id": CYCLE, "notice": CORRECTION_NOTICE});
    let id = gazette::json::sha256_hex(&gazette::json::to_bytes(&identity))[..24].to_string();
    let collision = world.newsroom.join(format!("corrections/notices/{id}.md"));
    fs::create_dir_all(collision.parent().unwrap()).unwrap();
    fs::write(&collision, "different notice\n").unwrap();
    let stopped = world.cycle(CYCLE);
    assert_eq!(stopped.status.code(), Some(2));
    assert_eq!(
        world.craft_log(),
        ["Revise the reporter's craft", "Founding craft"]
    );
    fs::remove_file(&collision).unwrap();
    succeeded(&world.cycle(CYCLE));
    assert_eq!(
        world.craft_log(),
        ["Revise the reporter's craft", "Founding craft"]
    );
    assert_eq!(fs::read_to_string(&collision).unwrap(), CORRECTION_NOTICE);
    assert_eq!(world.prompts("readers-editor").len(), 2);
}

#[test]
fn repeated_cycles_launch_nothing_while_a_role_is_live() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": "wait"}));
    let agent = crash_during(&world, "reporter-pitch-1");
    for _ in 0..3 {
        let refused = world.cycle(CYCLE);
        assert_eq!(refused.status.code(), Some(2));
        assert!(
            stderr(&refused).contains("still running"),
            "{}",
            stderr(&refused)
        );
    }
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
    world.release_agents();
    wait_gone(agent);
}

/// Makes `cycles/` read-only, so a cycle's result cannot be written.
fn lock_results(world: &World, locked: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if locked { 0o555 } else { 0o755 };
    fs::set_permissions(
        world.newsroom.join("cycles"),
        fs::Permissions::from_mode(mode),
    )
    .unwrap();
}

#[test]
fn a_cycle_stopped_after_its_notices_are_queued_closes_without_another_role() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-29"));
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    lock_results(&world, true);
    let stopped = world.cycle(CYCLE);
    lock_results(&world, false);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(world.record()["cycle"].is_object());
    assert_eq!(
        world.record()["cycle"]["done"]["deliver"]["work"],
        "deliver"
    );
    let queued = fs::read_dir(world.newsroom.join("corrections/notices"))
        .unwrap()
        .count();
    assert_eq!(queued, 1);
    let launched = world.tasks().len();

    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.tasks().len(), launched);
    assert!(world.record()["cycle"].is_null());
    assert_eq!(world.result(CYCLE)["outcome"], "approved");

    succeeded(&world.cycle("2026-10-02"));
    let tasks = world.tasks();
    assert!(
        tasks[launched].starts_with("editor-correction-"),
        "{tasks:?}"
    );
    assert_eq!(tasks[launched + 1], "reporter-pitch-1");
}

#[test]
fn a_failed_review_stopped_before_the_close_is_carried_into_the_result() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-09-29"));
    world.plan(json!({"editor-meeting": "hold", "readers-editor": ["missing", "missing"]}));
    lock_results(&world, true);
    let stopped = world.cycle(CYCLE);
    lock_results(&world, false);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert_eq!(world.prompts("readers-editor").len(), 3);

    succeeded(&world.cycle(CYCLE));
    assert_eq!(world.prompts("readers-editor").len(), 3);
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "hold");
    assert_eq!(result["reviewed"], false);
    assert!(result["review_failure"].is_string());
    assert!(result["failure"].is_null());
}
