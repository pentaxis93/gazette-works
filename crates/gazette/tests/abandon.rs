//! An idle day can end with its reason; publication and the memo must settle.

mod support;

use gazette_fakes::target::Fault;
use serde_json::{Value, json};
use std::fs;
use std::time::Duration;
use support::{World, kill, save_record, stderr, succeeded, wait_exit, wait_gone};

const DATE: &str = "2026-10-01";

fn abandon(world: &World, date: &str, reason: &str) -> std::process::Output {
    world.gazette(&[
        "abandon",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        date,
        "--reason",
        reason,
    ])
}

/// Stops the press before delivery writes an intent, leaving the sealed
/// edition idle: a `pages` tip that holds no release refuses the delivery.
fn idle_day(world: &World) {
    world.stray_pages(true);
    let stopped = world.day(DATE);
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("does not hold a release"),
        "{}",
        stderr(&stopped)
    );
    assert!(world.record()["publication"].is_null());
    assert!(world.record()["day"]["done"]["finish-1"].is_object());
}

#[test]
fn an_abandoned_day_records_its_reason_and_clears_the_newsroom() {
    let world = World::new();
    idle_day(&world);
    let baseline = world.record()["day"]["done"]["collect"]["baseline"].clone();
    let tasks = world.tasks();
    succeeded(&abandon(&world, DATE, "  The observation is incomplete.  "));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "abandoned");
    assert_eq!(result["reason"], "The observation is incomplete.");
    assert_eq!(result["memo"], false);
    assert_eq!(result["baseline"], baseline);
    assert!(baseline.is_string());
    assert!(world.record()["day"].is_null());
    assert!(world.newsroom.join(format!("days/{DATE}/tasks")).is_dir());
    assert!(
        world
            .newsroom
            .join(format!("days/{DATE}/collect.json"))
            .is_file()
    );
    assert_eq!(world.tasks(), tasks);
    assert_eq!(world.releases(), 0);
    world.stray_pages(false);
    succeeded(&world.day("2026-10-02"));
}

#[test]
fn only_an_active_day_is_abandoned_and_only_for_a_reason() {
    let world = World::new();
    idle_day(&world);
    let record = world.read("record.json");
    let other = abandon(&world, "2026-10-09", "The observation is incomplete.");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("not active"), "{}", stderr(&other));
    let blank = abandon(&world, DATE, "   ");
    assert_eq!(blank.status.code(), Some(2));
    assert!(stderr(&blank).contains("--reason"), "{}", stderr(&blank));
    assert_eq!(world.read("record.json"), record);
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
    succeeded(&abandon(&world, DATE, "The observation is incomplete."));
    let closed = abandon(&world, DATE, "Another reason.");
    assert_eq!(closed.status.code(), Some(2));
    assert!(
        stderr(&closed).contains("not active"),
        "{}",
        stderr(&closed)
    );
    assert_eq!(
        world.result(DATE)["reason"],
        "The observation is incomplete."
    );
}

#[test]
fn a_live_role_prevents_abandonment() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state("observer-1.started");
    let agent = world.agent_pid("observer-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    let record = world.read("record.json");
    let refused = abandon(&world, DATE, "Stop the day.");
    world.release_agents();
    wait_gone(agent);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("live role"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.read("record.json"), record);
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
    succeeded(&abandon(&world, DATE, "Stop the day."));
    assert_eq!(world.result(DATE)["outcome"], "abandoned");
}

#[test]
fn a_blocked_delivery_prevents_abandonment_and_new_days() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{DATE}-client-arrives/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    let stopped = world.day(DATE);
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    assert_eq!(world.record()["publication"]["status"], "blocked");
    let record = world.read("record.json");
    let tasks = world.tasks();
    let refused = abandon(&world, DATE, "Give up.");
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("unresolved delivery"),
        "{}",
        stderr(&refused)
    );
    let other = world.day("2026-10-02");
    assert_eq!(other.status.code(), Some(2));
    assert!(stderr(&other).contains("unfinished"), "{}", stderr(&other));
    assert_eq!(world.read("record.json"), record);
    assert_eq!(world.tasks(), tasks);
    assert_eq!(world.releases(), 1);
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
}

#[test]
fn abandonment_is_refused_once_the_readers_editor_has_started() {
    // Each independently durable sign of the memo must prevent abandonment.
    for evidence in ["outcome", "accepted", "failed", "invocation"] {
        let world = World::new();
        idle_day(&world);
        match evidence {
            "outcome" => fs::write(
                world
                    .newsroom
                    .join(format!("days/{DATE}/memo-outcome.json")),
                "{}\n",
            )
            .unwrap(),
            "accepted" => save_record(&world, |record| {
                record["day"]["tasks"]["readers-editor"] = json!({"result": "accepted", "output": format!("days/{DATE}/tasks/readers-editor/attempt-1/output")});
            }),
            "failed" => save_record(&world, |record| {
                record["day"]["tasks"]["readers-editor"] =
                    json!({"result": "failed", "attempt": 2, "problem": "No memo."});
            }),
            "invocation" => save_record(&world, |record| {
                record["day"]["invocation"] = json!({"task": "readers-editor", "attempt": 1, "dir": format!("days/{DATE}/tasks/readers-editor/attempt-1"), "repair": null});
            }),
            _ => unreachable!(),
        }
        let record = world.read("record.json");
        let refused = abandon(&world, DATE, "Stop the day.");
        assert_eq!(
            refused.status.code(),
            Some(2),
            "{evidence}: {}",
            stderr(&refused)
        );
        assert!(
            stderr(&refused).contains("reader's editor"),
            "{evidence}: {}",
            stderr(&refused)
        );
        assert_eq!(world.read("record.json"), record);
        assert!(
            !world
                .newsroom
                .join(format!("days/{DATE}/result.json"))
                .exists()
        );
    }
}

#[test]
fn a_sealed_edition_waiting_for_its_receipt_cannot_be_abandoned() {
    let world = World::new();
    world.target.fault(
        &format!("stories/{DATE}-client-arrives/index.html"),
        Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.day(DATE).status.code(), Some(1));
    assert!(world.record()["day"]["done"].get("press").is_none());
    // Delivery has settled, but the press has not yet recorded its receipt.
    save_record(&world, |record| {
        record["publication"]["status"] = json!("delivered")
    });
    let record = world.read("record.json");
    let refused = abandon(&world, DATE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("run the day again to finish recording the edition"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.read("record.json"), record);
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
    // The press outcome itself protects the day even without a delivery selection.
    save_record(&world, |record| {
        record["publication"] = Value::Null;
        record["day"]["done"]["press"] =
            json!({"work": "press", "receipt": "publications/edition/receipt.json"});
    });
    let refused = abandon(&world, DATE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("run the day again to finish recording the edition"),
        "{}",
        stderr(&refused)
    );
    assert!(world.record()["day"].is_object());
}

#[test]
fn a_day_whose_capture_can_no_longer_be_read_can_still_be_abandoned() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state("observer-1.started");
    let agent = world.agent_pid("observer-1");
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    wait_exit(&mut coordinator, Duration::from_secs(10));
    kill(-agent, "-KILL");
    wait_gone(agent);
    let baseline = world.record()["day"]["done"]["collect"]["baseline"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(world.newsroom.join(&baseline), b"{}\n").unwrap();
    let store = gazette::store::Store::new(&world.newsroom);
    assert!(
        gazette::observe::read_baseline(&store, &gazette::store::Ref::new(&baseline).unwrap())
            .is_err()
    );
    succeeded(&abandon(&world, DATE, "The capture is unreadable."));
    assert_eq!(world.result(DATE)["outcome"], "abandoned");
    assert_eq!(world.result(DATE)["baseline"], baseline);
    assert_eq!(world.result(DATE)["reason"], "The capture is unreadable.");
    assert!(world.record()["day"].is_null());
    assert_eq!(world.releases(), 0);
}

#[test]
fn an_unresolved_memo_delivery_prevents_abandonment() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    world.target.refuse_push(true);
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(1), "{}", stderr(&stopped));
    let record = world.read("record.json");
    let refused = abandon(&world, DATE, "Stop the day.");
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains("unresolved delivery"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.read("record.json"), record);
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .exists()
    );
}
