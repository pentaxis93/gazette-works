mod support;

use gazette::bindings::Bindings;
use gazette::doctrine;
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveDay, Invocation, TaskResult};
use gazette::roles::Role;
use gazette::store::Ref;
use gazette::tasks::{Day, Filing, Handed, Inputs, REPAIR, run_task};
use serde_json::json;
use std::fs;
use std::path::Path;
use support::World;

const DATE: &str = "2026-10-15";
const OBSERVER: &str = "days/2026-10-15/tasks/observer-1";
const FILING: Filing = Filing {
    write: "budget.md, snapshot.md, notebook.md",
    shapes: &[],
};

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.day = Some(ActiveDay::new(DATE.parse().unwrap(), None)))
        .unwrap();
    Day {
        date: DATE.parse().unwrap(),
        newsroom,
        config,
        bindings: Bindings::compiled().unwrap(),
        edges: world.edges(),
        interrupt: agent_launch::Interrupt::new(),
    }
}

fn inputs(world: &World) -> Inputs {
    Inputs::default().path("capture", &world.newsroom.join("baselines"))
}

fn budget(output: &Path) -> Result<usize, String> {
    gazette::handover::prose(&output.join("budget.md"), "budget.md")?;
    let count = fs::read_dir(output.join("sources"))
        .map_err(|_| "sources/ is missing".to_string())?
        .count();
    if count == 0 {
        Err("sources/ is empty".into())
    } else {
        Ok(count)
    }
}

fn findings(output: &Path) -> Result<String, String> {
    gazette::handover::prose(&output.join("findings.md"), "findings.md")
}

#[test]
fn a_usable_return_is_accepted_on_the_first_attempt() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();
    let Handed::Accepted { output, value } = handed else {
        panic!("the budget was not accepted")
    };
    assert_eq!(value, 2);
    assert!(output.ends_with(format!("{OBSERVER}/attempt-1/output")));
    let active = day.newsroom.active().unwrap();
    assert_eq!(active.invocation, None);
    assert!(matches!(
        active.tasks["observer-1"],
        TaskResult::Accepted { .. }
    ));
    let task_dir = world.newsroom.join(OBSERVER);
    let saved: Inputs =
        serde_json::from_slice(&fs::read(task_dir.join("inputs.json")).unwrap()).unwrap();
    assert_eq!(saved, inputs(&world));
    let prompt = fs::read_to_string(task_dir.join("attempt-1/prompt.txt")).unwrap();
    assert!(prompt.starts_with(&format!("# Charter\n\n{}", doctrine::CHARTER.trim())));
    assert!(prompt.contains(&format!("# The reader\n\n{}", doctrine::READER.trim())));
    assert!(prompt.contains("# Yesterday's memo\n\nNone.\n"));
    assert!(
        prompt.contains("Write in the output directory: budget.md, snapshot.md, notebook.md\n")
    );
    let launched: serde_json::Value =
        serde_json::from_slice(&fs::read(task_dir.join("attempt-1/launch.json")).unwrap()).unwrap();
    assert_eq!(launched["facts"]["role"], "observer");
    assert_eq!(launched["facts"]["task"], "observer-1");
    assert_eq!(launched["facts"]["harness"], "codex");
    assert_eq!(launched["facts"]["model"], "gpt-6-astra");
    assert_eq!(launched["facts"]["effort"], "high");
    assert_eq!(world.tasks(), ["observer-1"]);
}

#[test]
fn an_unusable_return_gets_one_repair_that_names_its_problem() {
    let world = World::new();
    world.plan(json!({"observer": ["missing", "default"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();
    let Handed::Accepted { output, .. } = handed else {
        panic!("the repair was not accepted")
    };
    assert!(output.ends_with("attempt-2/output"));
    let prompts = world.prompts("observer-1");
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].ends_with(&format!("{REPAIR}\n\nProblem: budget.md is missing\n")));
    assert!(
        prompts[1].contains("Problem: budget.md is missing"),
        "{}",
        prompts[1]
    );
}

#[test]
fn a_second_unusable_return_is_recorded_as_the_tasks_failure() {
    let world = World::new();
    world.plan(json!({"observer": ["missing", "missing"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("the task was accepted")
    };
    assert!(problem.contains("budget.md"));
    let recorded = &day.newsroom.active().unwrap().tasks["observer-1"];
    assert!(
        matches!(recorded, TaskResult::Failed { attempt: 2, .. }),
        "{recorded:?}"
    );
}

#[test]
fn a_nonzero_exit_receives_the_repair() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "default"]}));
    let mut day = day(&world);
    run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();
    assert!(
        world
            .prompt("observer-1")
            .contains("Problem: the agent exited with status 7")
    );
}

#[test]
fn a_claude_role_leaves_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &inputs(&world),
        &FILING,
        findings,
    )
    .unwrap();
    assert!(matches!(handed, Handed::Accepted { .. }));
    let message = fs::read_to_string(
        world
            .newsroom
            .join("days/2026-10-15/tasks/standards-1/attempt-1/last-message.txt"),
    )
    .unwrap();
    assert!(message.contains("Fake standards-1 finished"), "{message}");
}

#[test]
fn a_settled_claude_return_recovered_without_relaunch_keeps_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let first = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &inputs(&world),
        &FILING,
        findings,
    )
    .unwrap();
    assert!(matches!(first, Handed::Accepted { .. }));
    let dir = world
        .newsroom
        .join("days/2026-10-15/tasks/standards-1/attempt-1");
    fs::remove_file(dir.join("last-message.txt")).unwrap();
    day.newsroom
        .update(|record| {
            let active = record.day.as_mut().unwrap();
            active.tasks.remove("standards-1");
            active.invocation = Some(Invocation {
                task: "standards-1".into(),
                attempt: 1,
                dir: Ref::new("days/2026-10-15/tasks/standards-1/attempt-1").unwrap(),
                repair: None,
            });
        })
        .unwrap();

    let recovered = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &inputs(&world),
        &FILING,
        findings,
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
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();
    let other = Inputs::default().path("capture", &world.root().join("elsewhere"));
    let error = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &other,
        &FILING,
        budget,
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
    let task = "observer-1";
    day.newsroom
        .update(|record| {
            record.day.as_mut().unwrap().invocation = Some(Invocation {
                task: task.to_string(),
                attempt: 1,
                dir: Ref::new(format!("{OBSERVER}/attempt-1")).unwrap(),
                repair: None,
            });
        })
        .unwrap();

    let handed = run_task(
        &mut day,
        Role::Observer,
        task,
        &inputs(&world),
        &FILING,
        budget,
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
    let task = "observer-1";
    day.newsroom
        .update(|record| {
            record.day.as_mut().unwrap().tasks.insert(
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
        Role::Observer,
        task,
        &inputs(&world),
        &FILING,
        budget,
    )
    .unwrap();

    assert!(matches!(handed, Handed::Failed(problem) if problem == "already recorded"));
    assert!(!world.newsroom.join(OBSERVER).exists());
}
