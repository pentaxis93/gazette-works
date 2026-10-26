//! Founding, the marker, the lock and inspection through the binary, and
//! the works revision the binary reports.

mod support;

use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";

/// Runs a day that fails at the conference, so it closes without publishing.
fn closed_day(world: &World) {
    world.plan(json!({"desk-conference": ["no-stories", "no-stories"]}));
    assert_eq!(world.day(DATE).status.code(), Some(3));
}

#[test]
fn the_first_day_founds_a_marked_newsroom_atomically() {
    let world = World::new();
    closed_day(&world);
    let marker: Value = serde_json::from_slice(&world.read("newsroom.json")).unwrap();
    assert_eq!(marker, json!({"format": "gazette-newsroom/2"}));
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/reader.md")).unwrap(),
        gazette::doctrine::READER
    );
    assert!(!world.root().join(".newsroom.gazette-founding").exists());
    assert_eq!(world.result(DATE)["outcome"], "failed");
}

#[test]
fn an_unmarked_directory_is_refused() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    fs::write(world.newsroom.join("notes.txt"), "mine").unwrap();
    let output = world.day(DATE);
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
    closed_day(&world);
    let lock = fs::File::options()
        .append(true)
        .open(world.newsroom.join(".gazette.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    let output = world.day("2026-10-16");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("an in-flight Gazette command holds the newsroom lock"));
}

#[test]
fn the_seed_must_report_the_configured_node_before_founding() {
    let world = World::new();
    world
        .seed
        .update(|state| state.node_id = "z6MkSomeOtherNode".into());
    let output = world.day(DATE);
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
    closed_day(&world);
    let config = world.config.to_str().unwrap().to_string();
    let record: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config])).stdout,
    )
    .unwrap();
    assert!(record["day"].is_null());
    let result: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config, "--date", DATE])).stdout,
    )
    .unwrap();
    assert_eq!(result["outcome"], "failed");
    assert_eq!(result["date"], DATE);
    let missing = world.gazette(&["inspect", "--config", &config, "--date", "2026-10-09"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(
        stderr(&missing).contains("no result"),
        "{}",
        stderr(&missing)
    );
}

#[test]
fn version_prints_the_works_revision() {
    let world = World::new();
    let output = world.gazette(&["--version"]);
    assert_eq!(
        String::from_utf8_lossy(&succeeded(&output).stdout),
        format!("gazette {}\n", gazette::works_revision())
    );
}

#[test]
fn inspect_founds_nothing_at_a_vacant_path() {
    let world = World::new();
    let config = world.config.to_str().unwrap().to_string();
    let record: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config])).stdout,
    )
    .unwrap();
    assert!(record["day"].is_null() && record["publication"].is_null());
    assert!(!world.newsroom.exists());
    let dated = world.gazette(&["inspect", "--config", &config, "--date", DATE]);
    assert_eq!(dated.status.code(), Some(2));
    assert!(
        stderr(&dated).contains("no newsroom exists"),
        "{}",
        stderr(&dated)
    );
    fs::create_dir_all(&world.newsroom).unwrap();
    let empty: Value = serde_json::from_slice(
        &succeeded(&world.gazette(&["inspect", "--config", &config])).stdout,
    )
    .unwrap();
    assert!(empty["day"].is_null());
    assert!(fs::read_dir(&world.newsroom).unwrap().next().is_none());
    fs::create_dir_all(world.newsroom.join("not-a-newsroom")).unwrap();
    let occupied = world.gazette(&["inspect", "--config", &config]);
    assert_eq!(occupied.status.code(), Some(2));
    assert!(
        stderr(&occupied).contains("is not a Gazette newsroom"),
        "{}",
        stderr(&occupied)
    );
}

#[test]
fn inspect_refuses_a_malformed_stored_result() {
    let world = World::new();
    closed_day(&world);
    let result = world.newsroom.join(format!("days/{DATE}/result.json"));
    fs::write(&result, br#"{"date":"2026-10-15","outcome":"failed"}"#).unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        DATE,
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
    closed_day(&world);
    let result = world.newsroom.join(format!("days/{DATE}/result.json"));
    fs::remove_file(&result).unwrap();
    fs::create_dir(&result).unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        DATE,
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
    closed_day(&world);
    fs::write(
        world.newsroom.join(format!("days/{DATE}/result.json")),
        [0xff],
    )
    .unwrap();
    let output = world.gazette(&[
        "inspect",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        DATE,
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
}

#[test]
fn a_format_1_newsroom_is_refused_by_its_format() {
    let world = World::new();
    closed_day(&world);
    fs::write(
        world.newsroom.join("newsroom.json"),
        r#"{"format": "gazette-newsroom/1"}"#,
    )
    .unwrap();
    fs::write(
        world.newsroom.join("record.json"),
        gazette::json::to_bytes(&json!({
            "cycle": {
                "id": "2026-10-02",
                "invocation": null,
                "tasks": {},
                "done": {}
            },
            "publication": null,
            "last_receipt": null
        })),
    )
    .unwrap();
    let config = world.config.to_str().unwrap().to_string();
    for args in [
        vec!["day", "--config", &config, "--date", "2026-10-16"],
        vec!["inspect", "--config", &config],
    ] {
        let refused = world.gazette(&args);
        assert_eq!(refused.status.code(), Some(2), "{args:?}");
        let message = stderr(&refused);
        assert!(
            message.contains("is a gazette-newsroom/1 newsroom")
                && message.contains("this Gazette keeps gazette-newsroom/2")
                && message.contains("start a new newsroom"),
            "{message}"
        );
    }
}

#[test]
fn a_date_outside_the_calendar_is_refused() {
    let world = World::new();
    for date in ["2026-02-30", "../escape", "2026-1-5"] {
        let output = world.day(date);
        assert_eq!(output.status.code(), Some(2), "{date}");
        assert!(
            stderr(&output).contains("YYYY-MM-DD"),
            "{date}: {}",
            stderr(&output)
        );
    }
    assert!(!world.newsroom.exists());
}
