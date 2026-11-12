mod support;

use gazette_fakes::harness::{DEPARTURE, OUTSIDE_BUDGET, TITLE, value};
use serde_json::{Value, json};
use std::fs;
use support::{World, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";

#[test]
fn the_observer_files_the_budget_through_its_tool_and_the_desk_reads_the_rendering() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let filed = calls
        .iter()
        .find(|call| call["tool"] == "file_budget")
        .unwrap();
    assert_eq!(filed["is_error"], false);
    assert_eq!(filed["text"], "filed budget.json and rendered budget.md");
    let output = format!("days/{DATE}/tasks/observer-1/attempt-1/output");
    let budget = String::from_utf8(world.read(&format!("{output}/budget.md"))).unwrap();
    assert!(
        budget.starts_with("# Budget\n\n## client-arrives\n\nA downloadable client arrives.\n"),
        "{budget}"
    );
    assert!(budget.contains("Gazette has not told its readers about this before."));
    assert!(budget.contains("## The world"));
    let page = value(&world.prompt("desk-conference-1"), "published stories")
        .unwrap()
        .to_string();
    assert!(
        page.ends_with(&format!("days/{DATE}/published.md")),
        "{page}"
    );
    assert_eq!(
        fs::read_to_string(&page).unwrap(),
        "# What Gazette has published\n\nGazette has published nothing yet.\n"
    );
    assert!(value(&world.prompt("desk-conference-1"), "delivered coverage").is_none());
    assert!(value(&world.prompt("readers-editor"), "delivered coverage").is_some());
    for task in [
        "observer-1",
        "reporter-client-arrives-1",
        "writer-client-arrives-1",
        "writer-registration-delay-1",
        "writer-briefs-1",
        "desk-finish-1",
        "readers-editor",
    ] {
        assert!(
            value(&world.prompt(task), "published stories").is_some(),
            "{task}"
        );
    }
    assert!(world.prompt("observer-1").contains("- published stories: "));
    assert!(
        world
            .prompt("observer-1")
            .contains("\n  Every story and brief Gazette has published")
    );
}

#[test]
fn a_second_day_reads_the_published_record_and_files_follow_ups() {
    let world = World::new();
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    let page =
        fs::read_to_string(world.newsroom.join(format!("days/{NEXT}/published.md"))).unwrap();
    assert!(
        page.contains(&format!(
            "## {DATE}-client-arrives\n\nThe lead of October 15, 2026: “{TITLE}”."
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!("## {DATE}-cache-rules\n\nA brief published on")),
        "{page}"
    );
    let budget: Value = serde_json::from_slice(&world.read(&format!(
        "days/{NEXT}/tasks/observer-1/attempt-1/output/budget.json"
    )))
    .unwrap();
    assert_eq!(
        budget["entries"][0]["told"],
        json!({"kind": "follow_up", "earlier": [format!("{DATE}-client-arrives")]})
    );
    let rendered = String::from_utf8(world.read(&format!(
        "days/{NEXT}/tasks/observer-1/attempt-1/output/budget.md"
    )))
    .unwrap();
    assert!(
        rendered.contains(&format!(
            "Gazette has told readers about this in {DATE}-client-arrives."
        )),
        "{rendered}"
    );
}

#[test]
fn the_writers_note_reaches_the_finish_and_stays_off_the_page() {
    let world = World::new();
    world.plan(json!({"writer": "departs"}));
    succeeded(&world.day(DATE));
    let note = value(
        &world.prompt("desk-finish-1"),
        "writer's note (client-arrives)",
    )
    .unwrap()
    .to_string();
    assert!(
        note.ends_with("tasks/writer-client-arrives-1/attempt-1/output/writing.md"),
        "{note}"
    );
    assert_eq!(fs::read_to_string(&note).unwrap(), DEPARTURE);
    assert!(
        world
            .prompt("desk-finish-1")
            .contains("\n  The writer's note to the desk")
    );
    let (status, body) = world.public(&format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(status, 200);
    assert!(!String::from_utf8(body).unwrap().contains(DEPARTURE));
}

#[test]
fn acceptance_renders_a_budget_filed_by_hand() {
    let world = World::new();
    world.plan(json!({"observer": "by-hand"}));
    succeeded(&world.day(DATE));
    assert!(world.tool_calls("observer-1").is_empty());
    let budget = value(&world.prompt("desk-conference-1"), "budget")
        .unwrap()
        .to_string();
    let rendered = fs::read_to_string(budget).unwrap();
    assert!(
        rendered.starts_with("# Budget\n\n## client-arrives\n\nA downloadable client arrives.\n"),
        "{rendered}"
    );
    assert!(rendered.contains("## The world"), "{rendered}");
    assert!(
        rendered.contains("an outside report (https://world.invalid/report)"),
        "{rendered}"
    );
}

#[test]
fn a_missing_budget_names_its_tool_beside_the_missing_prose() {
    let world = World::new();
    world.plan(json!({"observer": ["missing", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    for problem in [
        "budget.json is missing; file it with the file_budget tool",
        "snapshot.md is missing",
        "notebook.md is missing",
    ] {
        assert!(prompts[1].contains(problem), "{}", prompts[1]);
    }
}

#[test]
fn a_refused_budget_lists_every_problem_and_the_repair_names_the_tool() {
    let world = World::new();
    world.plan(json!({"observer": ["refused-budget", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let refused = calls
        .iter()
        .find(|call| call["tool"] == "file_budget")
        .unwrap();
    assert_eq!(refused["is_error"], true);
    let text = refused["text"].as_str().unwrap();
    for problem in [
        "entry \"client-arrives\": happened must be nonblank text",
        "nothing has been published, so entry \"client-arrives\" cannot follow up or overturn an earlier story",
        "entry \"client-arrives\" names no sources",
        "the budget has no world items",
    ] {
        assert!(text.contains(problem), "{text}");
    }
    assert!(
        world.prompts("observer-1")[1]
            .contains("budget.json is missing; file it with the file_budget tool")
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_budget_with_no_long_view_candidate_is_refused_and_repaired() {
    let world = World::new();
    world.plan(json!({"observer": ["no-candidate", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let refused = calls
        .iter()
        .find(|call| call["tool"] == "file_budget")
        .unwrap();
    assert_eq!(refused["is_error"], true);
    assert_eq!(refused["text"], "the budget has no long-view candidates");
    assert_eq!(world.prompts("observer-1").len(), 2);
    let budget: Value = serde_json::from_slice(&world.read(&format!(
        "days/{DATE}/tasks/observer-1/attempt-2/output/budget.json"
    )))
    .unwrap();
    assert_eq!(budget["long_view"].as_array().unwrap().len(), 1);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_story_with_no_source_on_the_forge_is_refused_by_the_tool() {
    let world = World::new();
    world.plan(json!({"observer": "off-forge-story"}));
    succeeded(&world.day(DATE));
    let calls: Vec<Value> = world
        .tool_calls("observer-1")
        .into_iter()
        .filter(|call| call["tool"] == "file_budget")
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["is_error"], true);
    let text = calls[0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("entry \"client-arrives\" has no source on the forge ("),
        "{text}"
    );
    assert!(text.ends_with("; record the source on the forge the story rests on, and file a report from outside the forge under the world"), "{text}");
    assert_eq!(calls[1]["is_error"], false);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn an_introduction_of_a_published_slug_is_refused_by_the_tool() {
    let world = World::new();
    succeeded(&world.day(DATE));
    world.plan(json!({"observer": "introduction-again"}));
    succeeded(&world.day(NEXT));
    let calls: Vec<Value> = world
        .tool_calls("observer-1")
        .into_iter()
        .filter(|call| call["tool"] == "file_budget")
        .collect();
    let refused = calls.iter().find(|call| call["is_error"] == true).unwrap();
    assert!(refused["text"].as_str().unwrap().contains(&format!("entry \"client-arrives\" is an introduction, but Gazette published {DATE}-client-arrives")), "{refused}");
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_hand_edited_budget_is_rerendered_at_acceptance() {
    let world = World::new();
    world.plan(json!({"observer": "edit-budget-md"}));
    succeeded(&world.day(DATE));
    let budget = String::from_utf8(world.read(&format!(
        "days/{DATE}/tasks/observer-1/attempt-1/output/budget.md"
    )))
    .unwrap();
    assert!(budget.starts_with("# Budget\n"), "{budget}");
}

#[test]
fn acceptance_replaces_a_linked_budget_and_leaves_its_target_alone() {
    let world = World::new();
    world.plan(json!({"observer": "link-budget-md"}));
    succeeded(&world.day(DATE));
    assert_eq!(
        fs::read_to_string(world.state.join(OUTSIDE_BUDGET)).unwrap(),
        "outside\n"
    );
    let budget = world.newsroom.join(format!(
        "days/{DATE}/tasks/observer-1/attempt-1/output/budget.md"
    ));
    assert!(fs::symlink_metadata(&budget).unwrap().is_file());
    assert!(
        fs::read_to_string(&budget)
            .unwrap()
            .starts_with("# Budget\n")
    );
}

fn skills(prompt: &str) -> &str {
    let after = prompt.split("# Skills\n\n").nth(1).unwrap_or("");
    after.split("# Yesterday's memo").next().unwrap_or("")
}

#[test]
fn the_observers_skills_name_both_tools_and_the_world() {
    let world = World::new();
    world.craft.commit(
        "skills/observer-notice/SKILL.md",
        "---\nname: observer-notice\ndescription: Read when a fixture candidate needs reporting.\n---\n\n# Read the world\n\nUse record_source to retain evidence for standing candidates, then file_budget to bring their news to the desk.\n",
        "Give the observer a reporting technique",
    );
    succeeded(&world.day(DATE));
    let observer = world.prompt("observer-1");
    for word in [
        "file_budget",
        "record_source",
        "# Read the world",
        "standing candidates",
    ] {
        assert!(
            skills(&observer).contains(word),
            "the observer's skills lack {word}"
        );
    }
    let desk = world.prompt("desk-conference-1");
    assert!(!skills(&desk).is_empty());
    assert!(!skills(&desk).contains("file_budget"));
}

#[test]
fn the_writers_skills_name_the_note_and_the_desks_the_hypothesis() {
    let world = World::new();
    world.craft.commit(
        "skills/writer-notice/SKILL.md",
        "---\nname: writer-notice\ndescription: Read when a fixture story needs a writing note.\n---\n\n# The writing note\n\nExplain in writing.md what the evidence lets the story say.\n",
        "Give the writer a note technique",
    );
    world.craft.commit(
        "skills/desk-notice/SKILL.md",
        "---\nname: desk-notice\ndescription: Read when the fixture budget needs a hypothesis.\n---\n\n# The desk's hypothesis\n\nRead what Gazette has published before choosing what to pursue. A quiet day’s best true news is on the forge.\n",
        "Give the desk a conference technique",
    );
    succeeded(&world.day(DATE));
    let writer = world.prompt("writer-client-arrives-1");
    assert!(
        skills(&writer).contains("writing.md"),
        "the writer's skills lack writing.md"
    );
    let desk = world.prompt("desk-conference-1");
    for word in [
        "published",
        "hypothesis",
        "A quiet day’s best true news is on the forge.",
    ] {
        assert!(
            skills(&desk).contains(word),
            "the desk's skills lack {word}"
        );
    }
}

#[test]
fn the_writers_skills_say_what_it_is() {
    let world = World::new();
    world.craft.commit(
        "skills/writer-notice/SKILL.md",
        "---\nname: writer-notice\ndescription: Read when a fixture story needs a concrete explanation.\n---\n\n# Say what it is\n\nName what the hypothetical release does and who can use it.\n",
        "Give the writer an explanation technique",
    );
    succeeded(&world.day(DATE));
    let writer = world.prompt("writer-client-arrives-1");
    assert!(
        skills(&writer).contains("# Say what it is"),
        "the writer's skills lack the explanation technique"
    );
    let standards = world.prompt("standards-1");
    assert!(!skills(&standards).contains("# Say what it is"));
}

#[test]
fn the_desk_reads_the_long_view_candidates_the_observer_files() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("observer-1");
    let filed = calls
        .iter()
        .find(|call| call["tool"] == "file_budget")
        .unwrap();
    assert_eq!(filed["is_error"], false, "{filed}");
    let budget = value(&world.prompt("desk-conference-1"), "budget")
        .unwrap()
        .to_string();
    let budget = fs::read_to_string(budget).unwrap();
    let candidate = budget.find("## Long view: client-pattern").unwrap();
    assert!(candidate < budget.find("## The world").unwrap(), "{budget}");
    assert!(budget.contains("It follows no earlier Gazette story."));
}
