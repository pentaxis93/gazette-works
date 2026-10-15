mod support;

use gazette_fakes::harness::value;
use std::fs;
use std::path::Path;
use support::{World, stderr, succeeded};

#[test]
fn the_desk_exercise_runs_the_meeting_on_the_prepared_pitches() {
    let world = World::new();
    let out = world.root().join("exercise");
    let exercise = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        &exercise.to_string_lossy(),
        "--output",
        &out.to_string_lossy(),
    ]);
    succeeded(&output);
    assert!(out.join("meeting.md").exists());
    let decision: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("decision.json")).unwrap()).unwrap();
    assert_eq!(decision["pitch"], "01-release.md");
    let launches = world.launches();
    let launch = launches.last().unwrap();
    assert_eq!(launch["task"], "editor-meeting-exercise");
    assert_eq!(launch["cwd"], out.to_string_lossy().as_ref());
    let prompt = launch["prompt"].as_str().unwrap();
    assert!(prompt.contains("# The reader"));
    assert!(prompt.contains("# Skills"));
    let desk_shift = gazette::doctrine::SKILLS
        .iter()
        .find(|(role, name, _)| *role == gazette::roles::Role::Desk && *name == "shift")
        .unwrap()
        .2;
    assert!(prompt.contains(desk_shift.trim()));
    assert!(
        value(prompt, "pitches")
            .unwrap()
            .ends_with("exercises/desk/pitches")
    );
    assert_eq!(
        value(prompt, "recommendation").unwrap(),
        exercise
            .canonicalize()
            .unwrap()
            .join("recommendation.md")
            .to_str()
            .unwrap()
    );
    assert_eq!(
        value(prompt, "pitch reporting").unwrap(),
        exercise
            .canonicalize()
            .unwrap()
            .join("pitches")
            .to_str()
            .unwrap()
    );
    let beats = Path::new(value(prompt, "beat notes").unwrap());
    assert_eq!(fs::read_dir(beats).unwrap().count(), 0);
    let coverage = fs::read(value(prompt, "delivered coverage").unwrap()).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&coverage).unwrap(),
        serde_json::json!({"stories": []})
    );
}

#[test]
fn the_desk_exercise_refuses_a_failed_or_invalid_handover() {
    let world = World::new();
    let exercise = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk");
    for (mode, problem) in [
        ("crash", "exited with status 7"),
        ("missing", "meeting.md is missing"),
        ("unknown-pitch", "not one of the pitches"),
        ("decision-array", "decision.json"),
    ] {
        world.plan(serde_json::json!({"editor-meeting": mode}));
        let out = world.root().join(mode);
        let output = world.gazette(&[
            "exercise",
            "--exercise",
            exercise.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ]);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains(problem),
            "{mode}: {}",
            stderr(&output)
        );
        assert!(!out.join("meeting.md").exists());
        assert!(!out.join("decision.json").exists());
    }
}

#[test]
fn the_desk_exercise_accepts_the_first_meetings_hold_and_send_back() {
    let world = World::new();
    let exercise = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk");
    for mode in ["hold", "send_back"] {
        world.plan(serde_json::json!({"editor-meeting": mode}));
        let out = world.root().join(mode);
        succeeded(&world.gazette(&[
            "exercise",
            "--exercise",
            exercise.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ]));
        assert!(out.join("meeting.md").is_file());
        let decision: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("decision.json")).unwrap()).unwrap();
        assert_eq!(decision, serde_json::json!({"decision": mode}));
    }
}
