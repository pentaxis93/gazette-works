//! Observation projects the facts from a newsroom on disk, and refuses a
//! newsroom whose outcomes do not hold together.

mod support;

use gazette::day::Snapshot;
use gazette::day::facts::{Facts, Finish, Meeting, observe};
use gazette::newsroom::read_record;
use gazette::store::Store;
use gazette_fakes::harness::TITLE;
use serde_json::{Value, json};
use std::fs;
use support::{World, stderr, succeeded};

const CYCLE: &str = "2026-10-01";
const MARKER: &str = "MARKER-7f3a-only-in-the-roles-work";

/// A newsroom stopped mid-day: the story is approved and not yet delivered.
fn mid_day() -> World {
    let world = World::new();
    world.faults(json!({"in_flight": true}));
    let output = world.cycle(CYCLE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    world
}

fn observed(world: &World) -> gazette::Result<Snapshot> {
    let record = read_record(&world.newsroom)?;
    observe(&Store::new(&world.newsroom), &record)
}

fn refusal(world: &World) -> String {
    observed(world).unwrap_err().to_string()
}

fn save_record(world: &World, change: impl FnOnce(&mut Value)) {
    let mut record = world.record();
    change(&mut record);
    fs::write(
        world.newsroom.join("record.json"),
        gazette::json::to_bytes(&record),
    )
    .unwrap();
}

fn done(world: &World, name: &str) -> Value {
    world.record()["cycle"]["done"][name].clone()
}

fn approved() -> Facts {
    Facts {
        observed: true,
        pitched: [true, false],
        meetings: [Meeting::Assign, Meeting::None],
        reported: [true, false],
        drafted: [true, false],
        checked: [true, false],
        finishes: [Finish::Approve, Finish::None],
        ..Facts::default()
    }
}

#[test]
fn a_newsroom_mid_day_projects_its_outcomes_and_its_operational_state() {
    let world = mid_day();
    let snapshot = observed(&world).unwrap();
    assert_eq!(snapshot.cycle.as_ref().unwrap().as_str(), CYCLE);
    assert_eq!(snapshot.facts, approved());
    assert_eq!(snapshot.role, None);
    assert_eq!(snapshot.delivery, None);
}

#[test]
fn an_idle_newsroom_projects_its_pending_corrections_and_recorded_delivery() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    let snapshot = observed(&world).unwrap();
    assert_eq!(snapshot.cycle, None);
    assert_eq!(snapshot.facts.pending, 1);
    assert_eq!(snapshot.facts.correction.len(), 24);
    assert!(!snapshot.facts.edited);
    assert_eq!(
        Facts {
            pending: 0,
            correction: String::new(),
            ..snapshot.facts.clone()
        },
        Facts::default()
    );
    let delivery = snapshot.delivery.unwrap();
    assert_eq!(delivery.status.to_string(), "delivered");
}

#[test]
fn a_failed_hand_over_and_an_edited_correction_are_facts() {
    let world = World::new();
    world.plan(json!({"readers-editor": "correct"}));
    succeeded(&world.cycle(CYCLE));
    world.target.fault(
        &format!("stories/{CYCLE}/index.html"),
        gazette_fakes::target::Fault::Bytes(b"tampered".to_vec()),
    );
    assert_eq!(world.cycle("2026-10-02").status.code(), Some(1));
    let snapshot = observed(&world).unwrap();
    assert!(snapshot.facts.edited && !snapshot.facts.observed);
    assert_eq!(snapshot.delivery.unwrap().status.to_string(), "blocked");

    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "bad-citation"], "readers-editor": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("readers-editor.started");
    let snapshot = observed(&world).unwrap();
    assert!(snapshot.facts.failed);
    assert!(snapshot.facts.reported[0] && !snapshot.facts.drafted[0]);
    let role = snapshot.role.unwrap();
    assert_eq!((role.task.as_str(), role.live), ("readers-editor", true));
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn an_attempt_with_files_and_no_outcome_is_not_done() {
    let world = mid_day();
    save_record(&world, |record| {
        let done = record["cycle"]["done"].as_object_mut().unwrap();
        for name in ["write-1", "check-1", "finish-1"] {
            done.remove(name);
        }
    });
    assert!(
        world
            .newsroom
            .join(format!(
                "work/{CYCLE}/tasks/writer-1/attempt-1/output/article.json"
            ))
            .is_file()
    );
    let facts = observed(&world).unwrap().facts;
    assert_eq!(
        facts,
        Facts {
            drafted: [false, false],
            checked: [false, false],
            finishes: [Finish::None, Finish::None],
            ..approved()
        }
    );
}

#[test]
fn a_record_that_does_not_parse_is_refused() {
    let world = mid_day();
    fs::write(world.newsroom.join("record.json"), "{").unwrap();
    assert!(refusal(&world).contains("record.json"));
}

#[test]
fn a_missing_file_an_outcome_names_is_refused() {
    let world = mid_day();
    let findings = done(&world, "check-1")["findings"]
        .as_str()
        .unwrap()
        .to_string();
    fs::remove_file(world.newsroom.join(&findings)).unwrap();
    let text = refusal(&world);
    assert!(
        text.contains("check-1 names") && text.contains("which is missing"),
        "{text}"
    );
}

#[test]
fn a_missing_candidate_is_refused_by_the_work_that_approved_it() {
    let world = mid_day();
    let candidate = done(&world, "finish-1")["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap()
        .to_string();
    fs::remove_file(world.newsroom.join(&candidate)).unwrap();
    assert_eq!(
        refusal(&world),
        format!("finish-1 names {candidate}, which is missing")
    );
}

#[test]
fn an_outcome_without_the_outcome_it_was_made_from_is_refused() {
    for (removed, problem) in [
        ("check-1", "the record holds finish-1 without check-1"),
        ("write-1", "the record holds check-1 without write-1"),
        ("report-1", "the record holds write-1 without report-1"),
        (
            "meet-1",
            "the record holds report-1 without a meeting's assignment",
        ),
        ("observe", "the record holds pitch-1 without observe"),
    ] {
        let world = mid_day();
        save_record(&world, |record| {
            record["cycle"]["done"]
                .as_object_mut()
                .unwrap()
                .remove(removed);
        });
        assert_eq!(refusal(&world), problem);
    }

    let world = mid_day();
    save_record(&world, |record| {
        let written = record["cycle"]["done"]["write-1"].clone();
        record["cycle"]["done"]["write-2"] = written;
    });
    assert_eq!(
        refusal(&world),
        "the record holds write-2 without the send-back that calls for it"
    );

    let world = mid_day();
    save_record(&world, |record| {
        let findings = record["cycle"]["done"]["check-1"].clone();
        record["cycle"]["done"]["launch-1"] = findings;
    });
    assert_eq!(
        refusal(&world),
        "the record holds an outcome under launch-1 that is not that work's"
    );

    let world = mid_day();
    save_record(&world, |record| {
        let findings = record["cycle"]["done"]["check-1"].clone();
        record["cycle"]["done"]["write-1"] = findings;
    });
    assert_eq!(
        refusal(&world),
        "the record holds an outcome under write-1 that is not that work's"
    );
}

#[test]
fn a_changed_candidate_or_sealed_article_is_refused() {
    let world = mid_day();
    let candidate = done(&world, "finish-1")["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap()
        .to_string();
    let path = world.newsroom.join(&candidate);
    let mut changed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    changed["notice"] = json!("A notice nobody approved.");
    fs::write(&path, gazette::json::to_bytes(&changed)).unwrap();
    assert_eq!(
        refusal(&world),
        format!("{candidate} changed after it was recorded")
    );

    let world = mid_day();
    let article = world
        .newsroom
        .join(candidate.replace("candidate.json", "article.json"));
    let text = fs::read_to_string(&article).unwrap();
    fs::write(&article, text.replace(TITLE, "Another title.")).unwrap();
    assert_eq!(
        refusal(&world),
        format!("the article of {candidate} changed")
    );
}

#[test]
fn a_pending_correction_of_an_undelivered_story_is_refused() {
    let world = mid_day();
    fs::write(
        world.newsroom.join("corrections/0a1b.json"),
        gazette::json::to_bytes(&json!({
            "story_id": "never-delivered",
            "notice": "corrections/notices/0a1b.md",
            "cycle": "2026-09-30",
            "queued_at": "2026-09-30T00:00:00Z",
            "position": 0
        })),
    )
    .unwrap();
    assert_eq!(
        refusal(&world),
        "correction 0a1b names never-delivered, which has no delivered version"
    );
}

#[test]
fn nothing_a_role_wrote_reaches_the_facts() {
    let world = mid_day();
    let reporting = done(&world, "report-1")["reporting"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(
        world.newsroom.join(&reporting).join("reporting.md"),
        format!("{MARKER}\n"),
    )
    .unwrap();
    let evidence = world.newsroom.join("evidence/held");
    for entry in fs::read_dir(&evidence).unwrap() {
        fs::write(entry.unwrap().path(), MARKER).unwrap();
    }
    let snapshot = observed(&world).unwrap();
    let shown = format!(
        "{snapshot:?} {}",
        serde_json::to_string(&snapshot.facts).unwrap()
    );
    assert!(!shown.contains(MARKER) && !shown.contains(TITLE), "{shown}");
    assert!(!shown.contains("work/"), "{shown}");
}
