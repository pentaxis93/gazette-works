//! Founding, the marker, the lock and inspection through the binary.

mod support;

use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

#[test]
fn the_first_cycle_founds_a_marked_newsroom_atomically() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let marker: Value = serde_json::from_slice(&world.read("newsroom.json")).unwrap();
    assert_eq!(marker, json!({"format": "gazette-newsroom/1"}));
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert!(!world.root().join(".newsroom.gazette-founding").exists());
}

#[test]
fn an_unmarked_directory_is_refused() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    fs::write(world.newsroom.join("notes.txt"), "mine").unwrap();
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).starts_with("gazette: "));
    assert!(
        stderr(&output).contains("configure a new newsroom path"),
        "{}",
        stderr(&output)
    );
    assert!(world.tasks().is_empty());
}

#[test]
fn a_held_lock_refuses_a_second_command() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let lock = fs::File::options()
        .append(true)
        .open(world.newsroom.join(".gazette.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    let output = world.cycle("2026-10-02");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("an in-flight Gazette command holds the newsroom lock"));
}

#[test]
fn the_seed_must_report_the_configured_node_before_founding() {
    let world = World::new();
    world
        .seed
        .update(|state| state.node_id = "z6MkSomeOtherNode".into());
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("z6MkSomeOtherNode"),
        "{}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains(gazette_fakes::seed::NODE_ID),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
}

#[test]
fn inspect_prints_the_record_and_a_finished_result() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let config = world.config.to_str().unwrap().to_string();
    let record: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config])).stdout,
    )
    .unwrap();
    assert!(record["cycle"].is_null());
    let result: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config, "--cycle", "2026-10-01"]))
            .stdout,
    )
    .unwrap();
    assert_eq!(result["outcome"], "hold");
    let missing = world.gazette(&["inspect", "--config", &config, "--cycle", "2026-10-09"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no result"),
        "{}",
        stderr(&missing)
    );
}

#[test]
fn inspect_founds_nothing_at_a_missing_path() {
    let world = World::new();
    let output = world.gazette(&["inspect", "--config", world.config.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("no newsroom exists"),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
}

#[test]
fn inspect_refuses_a_malformed_stored_result() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let result = world.newsroom.join("cycles/2026-10-01.json");
    fs::write(&result, br#"{"cycle":"2026-10-01","outcome":"hold"}"#).unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--cycle",
        "2026-10-01",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("is not valid"),
        "{}",
        stderr(&output)
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn inspect_reports_an_unreadable_result_as_corruption() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let result = world.newsroom.join("cycles/2026-10-01.json");
    fs::remove_file(&result).unwrap();
    fs::create_dir(&result).unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--cycle",
        "2026-10-01",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        !stderr(&output).contains("no result"),
        "{}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("not a regular file"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn inspect_refuses_invalid_utf8_in_a_stored_result() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    fs::write(world.newsroom.join("cycles/2026-10-01.json"), [0xff]).unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--cycle",
        "2026-10-01",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}

#[test]
fn an_active_cycle_saved_with_a_stage_is_refused_by_name() {
    let world = World::new();
    world.plan(json!({"editor-meeting": "hold"}));
    succeeded(&world.cycle("2026-10-01"));
    let idle = world.read("record.json");
    fs::write(
        world.newsroom.join("record.json"),
        gazette::json::to_bytes(&json!({
            "cycle": {
                "id": "2026-10-02",
                "stage": {"stage": "observing"},
                "invocation": null,
                "tasks": {}
            },
            "publication": null,
            "last_receipt": null
        })),
    )
    .unwrap();
    let config = world.config.to_str().unwrap().to_string();
    for args in [
        vec!["cycle", "--config", &config, "--cycle", "2026-10-02"],
        vec!["inspect", "--config", &config],
        vec!["decide", "--config", &config],
    ] {
        let refused = world.gazette(&args);
        assert_eq!(refused.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&refused).contains("holds an active cycle with a stage"),
            "{}",
            stderr(&refused)
        );
    }
    assert_eq!(
        String::from_utf8(idle).unwrap(),
        "{\n  \"cycle\": null,\n  \"publication\": null,\n  \"last_receipt\": null\n}\n"
    );
}
