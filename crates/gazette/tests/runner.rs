mod support;

use gazette::bindings::Bindings;
use gazette::doctrine;
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveCycle, Invocation, TaskResult};
use gazette::roles::TaskKind;
use gazette::store::Ref;
use gazette::tasks::{Day, Handed, Inputs, run_task};
use serde_json::json;
use std::fs;
use std::path::Path;
use support::World;

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.cycle = Some(ActiveCycle::new("2026-10-01".parse().unwrap())))
        .unwrap();
    Day {
        newsroom,
        config,
        bindings: Bindings::compiled().unwrap(),
        edges: world.edges(),
        interrupt: agent_launch::Interrupt::new(),
    }
}

fn inputs(world: &World) -> Inputs {
    Inputs::default().path("beat notes", &world.newsroom.join("beats"))
}

fn pitches(output: &Path) -> Result<usize, String> {
    gazette::handover::prose(&output.join("recommendation.md"), "recommendation.md")?;
    let count = fs::read_dir(output.join("pitches"))
        .map_err(|_| "pitches/ is missing".to_string())?
        .count();
    if count == 0 {
        Err("pitches/ is empty".into())
    } else {
        Ok(count)
    }
}

#[test]
fn a_usable_return_is_accepted_on_the_first_attempt() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &inputs(&world),
        pitches,
    )
    .unwrap();
    let Handed::Accepted { output, value } = handed else {
        panic!("the pitch was not accepted")
    };
    assert_eq!(value, 2);
    assert!(output.ends_with("work/2026-10-01/tasks/reporter-pitch-1/attempt-1/output"));
    let cycle = day.newsroom.active().unwrap();
    assert_eq!(cycle.invocation, None);
    assert!(matches!(
        cycle.tasks["reporter-pitch-1"],
        TaskResult::Accepted { .. }
    ));
    let task_dir = world
        .newsroom
        .join("work/2026-10-01/tasks/reporter-pitch-1");
    let saved: Inputs =
        serde_json::from_slice(&fs::read(task_dir.join("inputs.json")).unwrap()).unwrap();
    assert_eq!(saved, inputs(&world));
    let prompt = fs::read_to_string(task_dir.join("attempt-1/prompt.txt")).unwrap();
    assert!(prompt.starts_with(&format!("# Charter\n\n{}", doctrine::CHARTER.trim())));
    let launched: serde_json::Value =
        serde_json::from_slice(&fs::read(task_dir.join("attempt-1/launch.json")).unwrap()).unwrap();
    assert_eq!(launched["facts"]["role"], "reporter");
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn an_unusable_return_gets_one_repair_that_names_its_problem() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["missing", "default"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &inputs(&world),
        pitches,
    )
    .unwrap();
    let Handed::Accepted { output, .. } = handed else {
        panic!("the repair was not accepted")
    };
    assert!(output.ends_with("attempt-2/output"));
    let prompts = world.prompts("reporter-pitch-1");
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains(doctrine::REPAIR.trim()));
    assert!(
        prompts[1].contains("Problem: recommendation.md is missing"),
        "{}",
        prompts[1]
    );
}

#[test]
fn a_second_unusable_return_is_recorded_as_the_tasks_failure() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["missing", "missing"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &inputs(&world),
        pitches,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("the task was accepted")
    };
    assert!(problem.contains("recommendation.md"));
    let recorded = &day.newsroom.active().unwrap().tasks["reporter-pitch-1"];
    assert!(
        matches!(recorded, TaskResult::Failed { attempt: 2, .. }),
        "{recorded:?}"
    );
}

#[test]
fn a_nonzero_exit_receives_the_repair() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["crash", "default"]}));
    let mut day = day(&world);
    run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &inputs(&world),
        pitches,
    )
    .unwrap();
    assert!(
        world
            .prompt("reporter-pitch-1")
            .contains("Problem: the agent exited with status 7")
    );
}

#[test]
fn a_claude_role_leaves_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        TaskKind::Standards,
        "standards-1",
        &inputs(&world),
        |output| gazette::handover::prose(&output.join("findings.md"), "findings.md"),
    )
    .unwrap();
    assert!(matches!(handed, Handed::Accepted { .. }));
    let message = fs::read_to_string(
        world
            .newsroom
            .join("work/2026-10-01/tasks/standards-1/attempt-1/last-message.txt"),
    )
    .unwrap();
    assert!(message.contains("Fake standards-1 finished"), "{message}");
}

#[test]
fn a_settled_claude_return_recovered_without_relaunch_keeps_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let accept =
        |output: &Path| gazette::handover::prose(&output.join("findings.md"), "findings.md");
    let first = run_task(
        &mut day,
        TaskKind::Standards,
        "standards-1",
        &inputs(&world),
        accept,
    )
    .unwrap();
    assert!(matches!(first, Handed::Accepted { .. }));
    let dir = world
        .newsroom
        .join("work/2026-10-01/tasks/standards-1/attempt-1");
    fs::remove_file(dir.join("last-message.txt")).unwrap();
    day.newsroom
        .update(|record| {
            let cycle = record.cycle.as_mut().unwrap();
            cycle.tasks.remove("standards-1");
            cycle.invocation = Some(Invocation {
                task: "standards-1".into(),
                attempt: 1,
                dir: Ref::new("work/2026-10-01/tasks/standards-1/attempt-1").unwrap(),
                repair: None,
            });
        })
        .unwrap();

    let recovered = run_task(
        &mut day,
        TaskKind::Standards,
        "standards-1",
        &inputs(&world),
        accept,
    )
    .unwrap();
    assert!(matches!(recovered, Handed::Accepted { .. }));
    assert_eq!(world.prompts("standards-1").len(), 1);
    let message = fs::read_to_string(dir.join("last-message.txt")).unwrap();
    assert!(message.contains("Fake standards-1 finished"), "{message}");
}

#[test]
fn changed_inputs_are_refused() {
    let world = World::new();
    let mut day = day(&world);
    run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &inputs(&world),
        pitches,
    )
    .unwrap();
    let other = Inputs::default().path("beat notes", &world.root().join("elsewhere"));
    let error = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        "reporter-pitch-1",
        &other,
        pitches,
    )
    .err()
    .unwrap()
    .to_string();
    assert!(error.contains("changed"), "{error}");
}

#[test]
fn a_recorded_invocation_without_exit_facts_is_rerun() {
    let world = World::new();
    let mut day = day(&world);
    let task = "reporter-pitch-1";
    day.newsroom
        .update(|record| {
            record.cycle.as_mut().unwrap().invocation = Some(gazette::record::Invocation {
                task: task.to_string(),
                attempt: 1,
                dir: gazette::store::Ref::new("work/2026-10-01/tasks/reporter-pitch-1/attempt-1")
                    .unwrap(),
                repair: None,
            });
        })
        .unwrap();

    let handed = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        task,
        &inputs(&world),
        pitches,
    )
    .unwrap();

    let Handed::Accepted { output, .. } = handed else {
        panic!("the rerun was not accepted")
    };
    assert!(output.ends_with("attempt-2/output"));
    assert_eq!(world.prompts(task).len(), 1);
}

#[test]
fn a_recorded_task_failure_is_returned_without_writing_inputs() {
    let world = World::new();
    let mut day = day(&world);
    let task = "reporter-pitch-1";
    day.newsroom
        .update(|record| {
            record.cycle.as_mut().unwrap().tasks.insert(
                task.to_string(),
                TaskResult::Failed {
                    attempt: 1,
                    problem: "already recorded".to_string(),
                },
            );
        })
        .unwrap();

    let handed = run_task(
        &mut day,
        TaskKind::ReporterPitch,
        task,
        &inputs(&world),
        pitches,
    )
    .unwrap();

    assert!(matches!(handed, Handed::Failed(problem) if problem == "already recorded"));
    assert!(
        !world
            .newsroom
            .join("work/2026-10-01/tasks/reporter-pitch-1")
            .exists()
    );
}
