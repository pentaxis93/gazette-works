mod support;

use gazette::bindings::Bindings;
use gazette::filing::{Problem, Rule, Shape, Skeleton};
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveDay, Invocation, TaskResult};
use gazette::roles::Role;
use gazette::store::Ref;
use gazette::tasks::{Day, Filing, Handed, Inputs, REPAIR, run_task};
use serde_json::json;
use std::fs;
use std::path::Path;
use support::{World, craft};

const DATE: &str = "2026-10-15";
const OBSERVER: &str = "days/2026-10-15/tasks/observer-1";
const FILING: Filing = Filing {
    write: "budget.json, snapshot.md, notebook.md",
    tools: &[],
    shapes: &[],
};
const STANDARDS_FILING: Filing = Filing {
    write: "findings/edition.md",
    tools: &[],
    shapes: &[],
};

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.day = Some(ActiveDay::new(DATE.parse().unwrap(), None, None)))
        .unwrap();
    gazette::published::write_day_page(newsroom.store(), &DATE.parse().unwrap()).unwrap();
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
    Inputs::default()
        .path("capture", &world.newsroom.join("baselines"))
        .path(
            "published stories",
            &world.newsroom.join(format!("days/{DATE}/published.md")),
        )
}

fn budget(output: &Path) -> Result<usize, Vec<Problem>> {
    let bytes = fs::read(output.join("budget.json"))
        .map_err(|_| vec![Problem::other("budget.json is missing")])?;
    gazette::budget::Budget::parse(&bytes).map_err(|problem| vec![Problem::other(problem)])?;
    let count = fs::read_dir(output.join("sources"))
        .map_err(|_| vec![Problem::other("sources/ is missing")])?
        .count();
    if count == 0 {
        Err(vec![Problem::other("sources/ is empty")])
    } else {
        Ok(count)
    }
}

fn two_problems(output: &Path) -> Result<(), Vec<Problem>> {
    let mut problems = Vec::new();
    for file in ["budget.json", "snapshot.md"] {
        if let Err(problem) = gazette::handover::prose(&output.join(file), file) {
            problems.push(Problem::other(problem));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn findings(output: &Path) -> Result<String, Vec<Problem>> {
    gazette::handover::prose(&output.join("findings/edition.md"), "findings/edition.md")
        .map_err(|p| vec![Problem::other(p)])
}

fn standards_inputs(world: &World) -> Inputs {
    let snapshot = world.newsroom.join("snapshot.md");
    fs::write(&snapshot, "A hypothetical edition has no stories.\n").unwrap();
    let edition = world.newsroom.join("edition.json");
    fs::write(
        &edition,
        gazette::json::to_bytes(&json!({
            "date": DATE,
            "stories": {},
            "briefs": {},
            "corrections": {},
            "snapshot": snapshot,
            "statistics": null,
            "changed": [],
        })),
    )
    .unwrap();
    inputs(world).path("edition", &edition)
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
        None,
        budget,
    )
    .unwrap();
    let Handed::Accepted { output, value } = handed else {
        panic!("the budget was not accepted")
    };
    assert_eq!(value, 4);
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
    assert!(prompt.starts_with(&format!("# Charter\n\n{}", craft::CHARTER.trim())));
    assert!(prompt.contains(&format!("# The reader\n\n{}", craft::READER.trim())));
    assert!(prompt.contains("# Yesterday's memo\n\nNone.\n"));
    assert!(
        prompt.contains("Write in the output directory: budget.json, snapshot.md, notebook.md.\n")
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
        None,
        budget,
    )
    .unwrap();
    let Handed::Accepted { output, .. } = handed else {
        panic!("the repair was not accepted")
    };
    assert!(output.ends_with("attempt-2/output"));
    let prompts = world.prompts("observer-1");
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].ends_with(&format!("{REPAIR}\n\nProblem: budget.json is missing\n")));
    assert!(
        prompts[1].contains("Problem: budget.json is missing"),
        "{}",
        prompts[1]
    );
}

#[test]
fn a_repair_lists_every_problem() {
    let world = World::new();
    world.plan(json!({"observer": ["missing", "default"]}));
    let mut day = day(&world);
    run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        None,
        two_problems,
    )
    .unwrap();
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].ends_with(&format!(
            "{REPAIR}\n\nProblems:\n- budget.json is missing\n- snapshot.md is missing\n"
        )),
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
        None,
        budget,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("the task was accepted")
    };
    assert!(problem.contains("budget.json"));
    let recorded = &day.newsroom.active().unwrap().tasks["observer-1"];
    assert!(
        matches!(recorded, TaskResult::Failed { attempt: 2, .. }),
        "{recorded:?}"
    );
}

#[test]
fn a_repair_restates_rules_and_tools_while_the_failure_records_only_the_problems() {
    let world = World::new();
    world.plan(json!({"observer": ["missing", "missing"]}));
    let mut day = day(&world);
    let filing = Filing {
        write: "snapshot.md",
        tools: &[],
        shapes: &[Shape {
            file: "snapshot.md",
            holds: "the snapshot line",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        }],
    };
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &filing,
        None,
        |_| {
            Err::<(), _>(vec![
                filing.broke(Rule::Prose, "snapshot.md is missing"),
                Problem::Tool {
                    tool: "file_budget",
                    text: "budget.json is missing".into(),
                },
            ])
        },
    )
    .unwrap();
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].ends_with(
            "Problems:\n- snapshot.md is missing\n  Rule: The file is nonblank prose.\n- budget.json is missing\n  Filed through the file_budget tool.\n"
        ),
        "{}",
        prompts[1]
    );
    let expected = "snapshot.md is missing\nbudget.json is missing";
    assert!(matches!(handed, Handed::Failed(problem) if problem == expected));
    assert_eq!(
        day.newsroom.active().unwrap().tasks["observer-1"],
        TaskResult::Failed {
            attempt: 2,
            problem: expected.into(),
        }
    );
}

#[test]
fn a_nonzero_exit_is_relaunched_once_without_repair_text() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "default"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        None,
        budget,
    )
    .unwrap();
    assert!(matches!(handed, Handed::Accepted { .. }));
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[1].contains("Problem"), "{}", prompts[1]);
    assert!(!prompts[1].contains(REPAIR), "{}", prompts[1]);
}

#[test]
fn an_interrupted_relaunch_resumes_as_a_relaunch() {
    let world = World::new();
    let mut day = day(&world);
    let attempt = world.newsroom.join(format!("{OBSERVER}/attempt-2"));
    fs::create_dir_all(attempt.join("output")).unwrap();
    fs::write(attempt.join(agent_launch::STDOUT), "").unwrap();
    fs::write(
        attempt.join(agent_launch::EXIT),
        serde_json::to_vec(&agent_launch::ExitFacts {
            code: Some(7),
            signal: None,
            group_killed: false,
            interrupted_by: None,
            stopped_at_limit: false,
            refused: None,
        })
        .unwrap(),
    )
    .unwrap();
    day.newsroom
        .update(|record| {
            record.day.as_mut().unwrap().invocation = Some(Invocation {
                task: "observer-1".to_string(),
                attempt: 2,
                dir: Ref::new(format!("{OBSERVER}/attempt-2")).unwrap(),
                repair: None,
                relaunched: true,
                started: None,
            });
        })
        .unwrap();
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        None,
        budget,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("a second launch failure was not recorded")
    };
    assert!(problem.contains("exited with status 7"), "{problem}");
    assert!(world.prompts("observer-1").is_empty());
}

#[test]
fn a_shift_offered_a_tool_the_newsroom_does_not_name_fails_and_says_which() {
    let world = World::new();
    world.plan(json!({"standards": ["offers-more", "offers-more"]}));
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &standards_inputs(&world),
        &STANDARDS_FILING,
        None,
        findings,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("the shift was let run");
    };
    assert!(problem.contains("the tool SendMessage"), "{problem}");
}

#[test]
fn a_codex_shift_is_not_started_where_apps_is_not_shown_off() {
    let world = World::new();
    fs::write(
        world.state.join(gazette_fakes::harness::CODEX_FEATURES),
        "apps  stable  true\n",
    )
    .unwrap();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Observer,
        "observer-1",
        &inputs(&world),
        &FILING,
        None,
        budget,
    )
    .unwrap();
    let Handed::Failed(problem) = handed else {
        panic!("the shift was let run");
    };
    assert!(problem.contains("the apps feature"), "{problem}");
    assert!(world.prompts("observer-1").is_empty());
}

#[test]
fn a_claude_role_leaves_its_closing_message() {
    let world = World::new();
    let mut day = day(&world);
    let handed = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &standards_inputs(&world),
        &STANDARDS_FILING,
        None,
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
        &standards_inputs(&world),
        &STANDARDS_FILING,
        None,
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
                relaunched: false,
                started: None,
            });
        })
        .unwrap();

    let recovered = run_task(
        &mut day,
        Role::Standards,
        "standards-1",
        &standards_inputs(&world),
        &STANDARDS_FILING,
        None,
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
        None,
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
        None,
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
                relaunched: false,
                started: None,
            });
        })
        .unwrap();

    let handed = run_task(
        &mut day,
        Role::Observer,
        task,
        &inputs(&world),
        &FILING,
        None,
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
        None,
        budget,
    )
    .unwrap();

    assert!(matches!(handed, Handed::Failed(problem) if problem == "already recorded"));
    assert!(!world.newsroom.join(OBSERVER).exists());
}
