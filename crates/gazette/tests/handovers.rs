//! Every role receives the charter, its craft, skills, its hand-over and concrete paths.

mod support;

use gazette::doctrine;
use gazette::roles::{Role, TaskKind};
use gazette_fakes::harness::{TITLE, value};
use serde_json::json;
use std::fs;
use support::{GAZETTE, World, succeeded};

const CYCLE: &str = "2026-10-01";

#[test]
fn standards_receives_the_top_of_the_page_before_anything_else() {
    let world = World::new();
    world.plan(json!({"standards": "wait"}));
    let mut coordinator = world.spawn_cycle(CYCLE);
    world.wait_for_state("standards-1.started");
    let prompt = world.prompt("standards-1");
    let paths = prompt.split("# Concrete paths").nth(1).unwrap();
    assert!(
        paths.trim_start().starts_with("- top of the page: "),
        "{paths}"
    );
    let path = value(&prompt, "top of the page").unwrap();
    assert_eq!(
        std::path::Path::new(path),
        world
            .newsroom
            .join(format!("work/{CYCLE}/tasks/standards-1/top.md"))
    );
    let top = fs::read_to_string(path).unwrap();
    assert!(top.starts_with(&format!("# {TITLE}\n\n")));
    assert_eq!(
        top,
        format!(
            "# {TITLE}\n\nA trial export leaves the reasons for code changes on the old host.\n\nIn this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind.\n"
        )
    );
    world.release_agents();
    assert!(coordinator.wait().unwrap().success());
}

#[test]
fn a_prompt_without_skills_says_none() {
    let prompt = gazette::tasks::prompt(
        "# Reporter\n\nFind the story.",
        &[],
        TaskKind::ReporterPitch,
        &gazette::tasks::Inputs::default(),
        std::path::Path::new("output"),
        None,
    );
    assert!(prompt.contains("# Skills\n\nNone.\n\n# Hand-over"));
}

#[test]
fn a_prompt_carries_charter_craft_hand_over_and_paths_in_order() {
    let world = World::new();
    succeeded(&world.cycle(CYCLE));
    let prompt = world.prompt("reporter-pitch-1");
    assert!(prompt.starts_with(&format!("# Charter\n\n{}\n\n", doctrine::CHARTER.trim())));
    let parts = [
        "# Current reporter craft",
        doctrine::craft(Role::Reporter).trim(),
        "# Skills",
        "- interview: ",
        "# Hand-over",
        doctrine::handover(TaskKind::ReporterPitch).trim(),
        "# Concrete paths",
        "- observation: ",
        "- observation comparison: ",
        "- beat notes: ",
        "- delivered coverage: ",
        "- output directory: ",
    ];
    let positions: Vec<usize> = parts
        .iter()
        .map(|part| prompt.find(part).unwrap_or_else(|| panic!("{part}")))
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{positions:?}"
    );
    assert!(
        prompt
            .lines()
            .find(|line| line.starts_with("- interview: "))
            .unwrap()
            .ends_with("craft/skills/interview/SKILL.md")
    );
    assert!(
        prompt
            .trim_end()
            .lines()
            .last()
            .unwrap()
            .ends_with("tasks/reporter-pitch-1/attempt-1/output")
    );
    assert!(
        world
            .prompt("standards-1")
            .contains("# Current standards craft")
    );
    assert!(
        world
            .prompt("readers-editor")
            .contains("# Current readers-editor craft")
    );
    let command = value(&world.prompt("writer-1"), "render command")
        .unwrap()
        .to_string();
    assert!(
        command.starts_with(&format!("{GAZETTE} render --newsroom ")),
        "{command}"
    );
    assert!(command.contains(&format!("--story {CYCLE} ")));
}

#[test]
fn a_repair_carries_its_problem() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "default"]}));
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("writer-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains(doctrine::REPAIR.trim()));
    assert!(
        prompts[1].contains("Problem: ") && prompts[1].contains("evidence/sources/missing.json"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}

#[test]
fn a_second_unusable_return_holds_the_cycle() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "bad-citation"]}));
    succeeded(&world.cycle(CYCLE));
    let result = world.result(CYCLE);
    assert_eq!(result["outcome"], "hold");
    assert!(result["failure"].as_str().unwrap().contains("missing.json"));
    let tasks = world.tasks();
    assert!(!tasks.iter().any(|task| task.starts_with("editor-finish")));
    assert_eq!(tasks.last().unwrap(), "readers-editor");
}

#[test]
fn a_nonzero_exit_is_repaired() {
    let world = World::new();
    world.plan(json!({"reporter-pitch": ["crash", "default"]}));
    succeeded(&world.cycle(CYCLE));
    assert!(
        world
            .prompt("reporter-pitch-1")
            .contains("Problem: the agent exited with status 7")
    );
}

#[test]
fn each_malformed_article_receives_its_repair() {
    for mode in [
        "bad-type",
        "bad-paragraph",
        "bad-list",
        "bad-comparison",
        "bad-figure",
        "unknown-field",
        "uncertainty-field",
    ] {
        let world = World::new();
        world.plan(json!({"writer": [mode, "default"]}));
        succeeded(&world.cycle(CYCLE));
        let prompts = world.prompts("writer-1");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(prompts[1].contains("Problem: "), "{mode}");
    }
}

#[test]
fn the_render_command_quotes_a_newsroom_path_with_spaces() {
    let world = World::new();
    let spaced = world.root().join("news room");
    let text = world.config_text().replace(
        &world.newsroom.display().to_string(),
        &spaced.display().to_string(),
    );
    world.write_config(&text);
    succeeded(&world.cycle(CYCLE));
    let command = value(&world.prompt("writer-1"), "render command")
        .unwrap()
        .to_string();
    assert!(
        command.contains(&format!("--newsroom '{}' ", spaced.display())),
        "{command}"
    );
    assert!(
        command.contains(&format!(
            "--article '{}/work/{CYCLE}/tasks/writer-1/attempt-1/output/article.json' ",
            spaced.display()
        )),
        "{command}"
    );
    assert!(
        command.contains(&format!(
            "--output '{}/work/{CYCLE}/tasks/writer-1/attempt-1/output/preview' ",
            spaced.display()
        )),
        "{command}"
    );
}

#[test]
fn a_repaired_render_command_names_the_current_output() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "default"]}));
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("writer-1");
    assert_eq!(prompts.len(), 2);
    let command = value(&prompts[1], "render command").unwrap();
    let output = world
        .newsroom
        .join(format!("work/{CYCLE}/tasks/writer-1/attempt-2/output"));
    assert!(
        command.contains(&format!(
            "--article {} ",
            output.join("article.json").display()
        )),
        "{command}"
    );
    assert!(
        command.contains(&format!("--output {} ", output.join("preview").display())),
        "{command}"
    );
}

#[test]
fn a_source_beneath_an_interview_directory_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"reporter-report": ["interview-source", "default"]}));
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("reporter-report-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("interview material cannot be a source descriptor"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
    for entry in fs::read_dir(world.newsroom.join("evidence/held")).unwrap() {
        assert_ne!(fs::read(entry.unwrap().path()).unwrap(), b"An answer.\n");
    }
}

#[test]
fn a_finishing_article_with_uncertainty_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"editor-finish": ["uncertainty-field", "default"]}));
    succeeded(&world.cycle(CYCLE));
    let prompts = world.prompts("editor-finish-1");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("unknown field `uncertainty`"));
    assert_eq!(world.result(CYCLE)["outcome"], "approved");
}
