//! Every role receives the charter, the reader page, its skills, yesterday's
//! memo and the concrete paths of its shift.

mod support;

use gazette::roles::Role;
use gazette_fakes::harness::{TITLE, value};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use support::craft::{self, shift_body, technique_body};
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";

fn in_order(prompt: &str, parts: &[&str]) {
    let positions: Vec<usize> = parts
        .iter()
        .map(|part| {
            prompt
                .find(part)
                .unwrap_or_else(|| panic!("{part:?} is missing from\n{prompt}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{positions:?}"
    );
}

#[test]
fn a_prompt_carries_charter_reader_skills_memo_and_paths_in_order() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let prompt = world.prompt("observer-1");
    assert!(prompt.starts_with(&format!("# Charter\n\n{}\n\n", craft::CHARTER.trim())));
    in_order(
        &prompt,
        &[
            "# Charter",
            craft::CHARTER.trim(),
            "# The reader",
            craft::READER.trim(),
            "# Skills",
            shift_body(Role::Observer).trim(),
            technique_body(Role::Observer).trim(),
            "# Yesterday's memo",
            "None.",
            "# Concrete paths",
            "- capture: ",
            "- output directory: ",
            "# Filing",
            "Write in the output directory: ",
        ],
    );
    assert!(prompt.contains("\n# Filing\n\nWrite in the output directory: snapshot.md, notebook.md. File through the tools: record_source, file_budget.\n"));
    assert!(!prompt.contains("# Hand-over"));
    assert!(!prompt.contains("# Current"));
    // A structured input is introduced under its path; a prose input is not.
    let lines: Vec<&str> = prompt.lines().collect();
    let capture = lines
        .iter()
        .position(|line| line.starts_with("- capture: "))
        .unwrap();
    assert!(
        lines[capture + 1].starts_with("  The seed as Gazette retained it today"),
        "{}",
        lines[capture + 1]
    );
    let reporter = world.prompt("reporter-client-arrives-1");
    let reporter_lines: Vec<&str> = reporter.lines().collect();
    let assignment = reporter_lines
        .iter()
        .position(|line| line.starts_with("- assignment: "))
        .unwrap();
    assert!(
        !reporter_lines[assignment + 1].starts_with("  "),
        "{}",
        reporter_lines[assignment + 1]
    );
    assert!(reporter.contains("- held evidence: "));
    assert!(reporter.contains("\n  The newsroom's retained sources"));
    assert!(!prompt.contains(shift_body(Role::Desk).trim()));
    let output = value(&prompt, "output directory").unwrap();
    assert!(
        output.ends_with(&format!("days/{DATE}/tasks/observer-1/attempt-1/output")),
        "{output}"
    );
    assert!(
        world
            .prompt("readers-editor")
            .contains(shift_body(Role::ReadersEditor).trim())
    );
    let launched: Value = serde_json::from_slice(
        &fs::read(world.newsroom.join(format!(
            "days/{DATE}/tasks/observer-1/attempt-1/launch.json"
        )))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(launched["facts"]["role"], "observer");
    assert_eq!(launched["facts"]["task"], "observer-1");
}

#[test]
fn the_filing_line_names_each_shifts_tools() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-writer", "default"]}));
    succeeded(&world.day(DATE));
    let first = world.prompt("desk-finish-1");
    assert!(
        first.contains(
            "Write in the output directory: finish.md, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md. File through the tools: revise_article, make_up, return_work.\n"
        ),
        "{first}"
    );
    let second = world.prompt("desk-finish-2");
    assert!(
        second.contains(
            "Write in the output directory: finish.md. File through the tools: revise_article, make_up.\n"
        ),
        "{second}"
    );
    assert!(world.prompt("writer-client-arrives-1").contains(
        "Write in the output directory: writing.md. File through the tools: file_article.\n"
    ));
    let briefs = world.prompt("writer-briefs-1");
    assert!(briefs.contains("\n\nFile through the tools: file_brief.\n"));
    assert!(!briefs.contains("Write in the output directory"));
    assert!(world.prompt("observer-1").contains(
        "Write in the output directory: snapshot.md, notebook.md. File through the tools: record_source, file_budget.\n"
    ));
    assert!(world.prompt("reporter-client-arrives-1").contains(
        "Write in the output directory: reporting.md. File through the tools: record_source.\n"
    ));
    let standards = world.prompt("standards-1");
    assert!(standards.contains("Write in the output directory: findings/<slug>.md, findings/<story-id>.md, findings/edition.md.\n"));
    assert!(!standards.contains("File through the tools"));
    for task in world.tasks() {
        let prompt = world.prompt(&task);
        assert!(
            !prompt.contains("\"citations\""),
            "{task} describes a field"
        );
        assert!(value(&prompt, "render command").is_none(), "{task}");
    }
}

#[test]
fn no_prompt_describes_a_field() {
    let world = World::new();
    succeeded(&world.day(DATE));
    for task in world.tasks() {
        let prompt = world.prompt(&task);
        for word in [
            "captured_at",
            "public_url",
            "\"citations\"",
            "\"standfirst\"",
            "sources/<name>.json",
            "supplied shape",
            "supplied article shape",
            "makeup.json",
            "returns.json",
            "article.json",
            "bears_on",
            "follow_up",
            "budget.json",
            "\"entries\"",
            "source_ref",
            "\"disclosure\"",
        ] {
            let skills = prompt.split("# Yesterday's memo").next().unwrap_or("");
            assert!(!skills.contains(word), "{task}'s skills say {word}");
        }
    }
}

#[test]
fn a_missing_hand_over_names_its_tool() {
    let world = World::new();
    world.plan(json!({"writer": ["missing", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("writer-client-arrives-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("article.json is missing; file it with the file_article tool"),
        "{}",
        prompts[1]
    );
    assert!(
        prompts[1].contains("writing.md is missing"),
        "{}",
        prompts[1]
    );
}

#[test]
fn a_finish_filing_neither_decision_is_told_both_tools() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["commission-unfiled", "commission-only", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("desk-finish-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains(
            "Problem: the finish files neither makeup.json nor returns.json; make up the edition with the make_up tool, or return work with the return_work tool"
        ),
        "{}",
        prompts[1]
    );
    assert!(
        world
            .tasks()
            .contains(&"reporter-late-release-2".to_string()),
        "{:?}",
        world.tasks()
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn the_implied_returns_of_new_commissions_are_added_at_acceptance() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["commission-only", "default"]}));
    succeeded(&world.day(DATE));
    let returns: Value = serde_json::from_slice(&world.read(&format!(
        "days/{DATE}/tasks/desk-finish-1/attempt-1/output/returns.json"
    )))
    .unwrap();
    assert_eq!(returns["returns"], json!([]));
    assert!(
        world
            .tasks()
            .contains(&"reporter-late-release-2".to_string()),
        "{:?}",
        world.tasks()
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn standards_receives_the_edition_index_and_each_storys_top() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let prompt = world.prompt("standards-1");
    let paths = prompt.split("# Concrete paths").nth(1).unwrap();
    assert!(paths.trim_start().starts_with("- edition: "), "{paths}");
    let introduction = paths
        .lines()
        .skip_while(|line| !line.starts_with("- edition: "))
        .nth(1)
        .unwrap();
    assert!(
        introduction.starts_with("  The day's edition as JSON")
            && introduction.contains("the findings file standards files for it"),
        "{introduction}"
    );
    let index = value(&prompt, "edition").unwrap();
    assert!(
        index.ends_with(&format!("days/{DATE}/tasks/standards-1/edition.json")),
        "{index}"
    );
    let index: Value = serde_json::from_slice(&fs::read(index).unwrap()).unwrap();
    assert_eq!(index["date"], DATE);
    let lead = &index["stories"]["client-arrives"];
    assert_eq!(lead["findings"], "findings/client-arrives.md");
    let top = fs::read_to_string(lead["top"].as_str().unwrap()).unwrap();
    assert_eq!(
        top,
        format!(
            "# {TITLE}\n\nA trial export leaves the reasons for code changes on the old host.\n\nIn this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind.\n"
        )
    );
    assert!(
        lead["reporting"]
            .as_str()
            .unwrap()
            .ends_with("reporter-client-arrives-1/attempt-1/output/reporting.md")
    );
    assert!(
        lead["assignment"]
            .as_str()
            .unwrap()
            .ends_with("assignments/client-arrives.md")
    );
    assert!(lead["budget_story"].is_null());
    assert!(Path::new(lead["page"].as_str().unwrap()).is_file());
    assert_eq!(lead["sources"].as_array().unwrap().len(), 1);
    let budget = &index["stories"]["registration-delay"];
    assert_eq!(budget["findings"], "findings/registration-delay.md");
    assert!(budget["reporting"].is_null());
    assert!(
        budget["budget_story"]
            .as_str()
            .unwrap()
            .ends_with("budget-stories/registration-delay.md")
    );
    assert!(
        budget["sources"][0]
            .as_str()
            .unwrap()
            .contains("evidence/sources/")
    );
    let brief = &index["briefs"]["cache-rules"];
    assert_eq!(brief["findings"], "findings/cache-rules.md");
    assert!(
        brief["brief"]
            .as_str()
            .unwrap()
            .ends_with("briefs/cache-rules.md")
    );
    assert!(Path::new(brief["article"].as_str().unwrap()).is_file());
    assert!(index["snapshot"].as_str().unwrap().ends_with("snapshot.md"));
    assert!(
        index["statistics"]
            .as_str()
            .unwrap()
            .ends_with("statistics.jsonl")
    );
    assert_eq!(index["corrections"], json!({}));
    assert_eq!(
        index["changed"],
        json!([
            "client-arrives",
            "client-pattern",
            "registration-delay",
            "briefs"
        ])
    );
    assert!(value(&prompt, "first findings").is_none());
    assert!(
        value(&prompt, "held evidence")
            .unwrap()
            .ends_with("evidence")
    );
}

#[test]
fn a_repair_carries_its_problem() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("writer-client-arrives-1");
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[0].contains("Problem:"));
    assert!(prompts[1].contains(gazette::tasks::REPAIR));
    assert!(
        prompts[1].contains("Problem: ") && prompts[1].contains("evidence/sources/missing.json"),
        "{}",
        prompts[1]
    );
    assert!(prompts[1].trim_end().ends_with(
        "evidence/sources/missing.json is missing\nFiled through the file_article tool."
    ));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_nonzero_exit_is_relaunched_once_without_repair_text() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("observer-1");
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0], prompts[1].replace("attempt-2", "attempt-1"));
    assert!(!prompts[1].contains("Problem"), "{}", prompts[1]);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_repair_whose_harness_failed_is_relaunched_with_the_same_repair() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "crash", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("writer-client-arrives-1");
    assert_eq!(prompts.len(), 3);
    assert!(prompts[1].contains("evidence/sources/missing.json is missing"));
    assert_eq!(prompts[1], prompts[2].replace("attempt-3", "attempt-2"));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_relaunch_that_files_unacceptably_receives_a_repair_that_may_be_relaunched() {
    let world = World::new();
    world.plan(json!({"writer": ["crash", "bad-citation", "crash", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("writer-client-arrives-1");
    assert_eq!(prompts.len(), 4);
    assert!(!prompts[1].contains("Problem"), "{}", prompts[1]);
    assert!(prompts[2].contains("evidence/sources/missing.json is missing"));
    assert_eq!(prompts[2], prompts[3].replace("attempt-4", "attempt-3"));
    assert_eq!(world.result(DATE)["outcome"], "published");
    let world = World::new();
    world.plan(json!({"writer": ["crash", "bad-citation", "crash", "crash"]}));
    assert_eq!(world.day(DATE).status.code(), Some(3));
    assert_eq!(world.prompts("writer-client-arrives-1").len(), 4);
}

#[test]
fn two_launch_failures_fail_the_day_with_the_failed_exit_code() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "crash"]}));
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "failed");
    assert!(
        result["failure"]
            .as_str()
            .unwrap()
            .starts_with("the agent exited with status 7"),
        "{result}"
    );
    assert_eq!(world.prompts("observer-1").len(), 2);
    assert_eq!(world.day(DATE).status.code(), Some(3));
}

#[test]
fn a_second_unusable_return_fails_the_day() {
    let world = World::new();
    world.plan(json!({"writer": ["bad-citation", "bad-citation"]}));
    assert_eq!(world.day(DATE).status.code(), Some(3));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "failed");
    assert_eq!(result["memo"], false);
    assert!(result["receipt"].is_null());
    assert!(result["failure"].as_str().unwrap().contains("missing.json"));
    let tasks = world.tasks();
    assert!(!tasks.contains(&"readers-editor".to_string()), "{tasks:?}");
    assert_eq!(tasks.last().unwrap(), "writer-client-arrives-1");
    assert_eq!(world.releases(), 0);
    assert!(world.record()["day"].is_null());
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
        succeeded(&world.day(DATE));
        let prompts = world.prompts("writer-client-arrives-1");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(prompts[1].contains("Problem: "), "{mode}");
    }
}

#[test]
fn a_filing_through_the_tools_is_accepted_and_logged() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("reporter-client-arrives-1");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["tool"], "record_source");
    assert_eq!(calls[0]["is_error"], false);
    assert!(
        calls[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("recorded retained public source as sources/source.txt.json"),
        "{}",
        calls[0]
    );
    let log = world.newsroom.join(format!(
        "days/{DATE}/tasks/reporter-client-arrives-1/attempt-1/tools.jsonl"
    ));
    assert!(fs::read_to_string(log).unwrap().contains("\"initialize\""));
    let writer = world.tool_calls("writer-client-arrives-1");
    assert_eq!(writer[0]["tool"], "file_article");
    assert!(
        writer[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("filed article.json; preview at ")
    );
    let finish = world.tool_calls("desk-finish-1");
    assert_eq!(finish.last().unwrap()["tool"], "make_up");
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_refused_filing_lists_two_problems_and_files_nothing() {
    let world = World::new();
    world.plan(json!({"writer": ["refused-article", "default"]}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("writer-client-arrives-1");
    assert_eq!(calls[0]["is_error"], true);
    let text = calls[0]["text"].as_str().unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(text.contains("title"), "{text}");
    assert!(text.contains("missing.json"), "{text}");
    assert!(
        world.prompts("writer-client-arrives-1")[1]
            .contains("article.json is missing; file it with the file_article tool")
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn an_accepted_filing_names_the_work_still_owed() {
    let world = World::new();
    world
        .plan(json!({"desk-conference": "two-briefs", "writer-briefs": ["owed-brief", "default"]}));
    succeeded(&world.day(DATE));
    // One call in the first attempt, two in the repair.
    let calls = world.tool_calls("writer-briefs-1");
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!(calls[0]["is_error"], false);
    assert_eq!(
        calls[0]["text"],
        "filed briefs/cache-notes/article.json\nbriefs still to file: cache-rules"
    );
    assert_eq!(calls[2]["text"], "filed briefs/cache-rules/article.json");
    assert!(
        world.prompts("writer-briefs-1")[1].contains(
            "briefs/cache-rules/article.json is missing; file it with the file_brief tool"
        )
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_server_that_never_started_fails_the_day() {
    let world = World::new();
    world.plan(json!({"observer": "no-tools"}));
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(3), "{}", stderr(&output));
    assert_eq!(
        world.result(DATE)["failure"],
        "the tool server did not start for this shift; the harness reports gazette as failed"
    );
    assert_eq!(world.prompts("observer-1").len(), 1);
    let world = World::new();
    world.plan(json!({"standards": "no-tools"}));
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_source_copied_from_outside_the_output_is_retained() {
    let world = World::new();
    world.plan(json!({"reporter": "outside-source"}));
    succeeded(&world.day(DATE));
    let output = world.newsroom.join(format!(
        "days/{DATE}/tasks/reporter-client-arrives-1/attempt-1/output"
    ));
    assert!(output.join("sources/files/source.txt").is_file());
    let calls = world.tool_calls("reporter-client-arrives-1");
    assert!(
        calls[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("recorded retained public source as sources/files--source.txt.json"),
        "{}",
        calls[0]
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn the_later_finish_filing_supersedes_the_earlier() {
    let world = World::new();
    world.plan(json!({"desk-finish": "two-filings"}));
    succeeded(&world.day(DATE));
    let calls = world.tool_calls("desk-finish-1");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["tool"], "return_work");
    assert_eq!(calls[1]["tool"], "make_up");
    assert!(
        calls[1]["text"]
            .as_str()
            .unwrap()
            .contains("withdrew returns.json")
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert!(!world.tasks().iter().any(|task| task.ends_with("-2")));
}

#[test]
fn a_newsroom_path_with_spaces_reaches_the_tool_server() {
    let world = World::new();
    let spaced = world.root().join("news room");
    let text = world.config_text().replace(
        &world.newsroom.display().to_string(),
        &spaced.display().to_string(),
    );
    world.write_config(&text);
    succeeded(&world.day(DATE));
    let context: Value = serde_json::from_slice(
        &fs::read(spaced.join(format!(
            "days/{DATE}/tasks/writer-client-arrives-1/attempt-1/tools.json"
        )))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(context["newsroom"], spaced.display().to_string());
    assert_eq!(context["shift"], "write");
    assert_eq!(context["story"], format!("{DATE}-client-arrives"));
    assert_eq!(context["tools"], json!(["file_article"]));
}

#[test]
fn a_source_beneath_an_interview_directory_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"reporter": ["interview-source", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("reporter-client-arrives-1");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("interview material cannot be a source descriptor"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
    for entry in fs::read_dir(world.newsroom.join("evidence/held")).unwrap() {
        assert_ne!(fs::read(entry.unwrap().path()).unwrap(), b"An answer.\n");
    }
}

/// The skills part of a prompt, before yesterday's memo and the paths.
fn skills_of(prompt: &str) -> &str {
    prompt.split("# Yesterday's memo").next().unwrap_or("")
}

/// The filing part of a prompt, which the works states after the paths.
fn filing_of(prompt: &str) -> &str {
    prompt
        .split_once("\n# Filing\n")
        .map_or("", |(_, filing)| filing)
}

#[test]
fn the_filing_section_tells_each_role_the_shape_the_works_checks() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let standards = world.prompt("standards-1");
    for shape in [
        "## findings/<slug>.md",
        "**Checked by.** Standards, against N sources",
    ] {
        assert!(filing_of(&standards).contains(shape), "{standards}");
        assert!(!skills_of(&standards).contains(shape), "{standards}");
    }
    let readers_editor = world.prompt("readers-editor");
    assert!(
        filing_of(&readers_editor).contains("The passage appears in memo.md word for word"),
        "{readers_editor}"
    );
    let reporter = world.prompt("reporter-client-arrives-1");
    assert!(
        skills_of(&reporter).contains(technique_body(Role::Reporter).trim()),
        "{reporter}"
    );
}

#[test]
fn standards_receives_what_gazette_has_published() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["revise-lead", "default"]}));
    succeeded(&world.day(DATE));
    for task in ["standards-1", "standards-closing"] {
        let prompt = world.prompt(task);
        let page = value(&prompt, "published stories").unwrap_or_else(|| panic!("{task}"));
        assert!(
            page.ends_with(&format!("days/{DATE}/published.md")),
            "{task}: {page}"
        );
        assert!(
            prompt.contains("the place it ran in on the front page of its date"),
            "{task}"
        );
    }
    let next = "2026-10-16";
    world.plan(json!({}));
    succeeded(&world.day(next));
    let page =
        fs::read_to_string(value(&world.prompt("standards-1"), "published stories").unwrap())
            .unwrap();
    assert!(
        page.contains(&format!(
            "## {DATE}-client-arrives\n\nThe lead of October 15, 2026: “{TITLE}”."
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "## {DATE}-client-pattern\n\nThe long view of October 15, 2026: "
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "## {DATE}-registration-delay\n\nA story under “Also today” on October 15, 2026: "
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "## {DATE}-cache-rules\n\nA brief published on October 15, 2026: "
        )),
        "{page}"
    );
}

#[test]
fn the_world_page_reaches_the_roles_the_design_names() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["revise-lead", "default"]}));
    succeeded(&world.day(DATE));
    let page = format!("days/{DATE}/world.md");
    for task in [
        "observer-1",
        "desk-conference-1",
        "reporter-client-arrives-1",
        "writer-client-arrives-1",
        "writer-briefs-1",
        "standards-1",
        "standards-closing",
        "readers-editor",
    ] {
        let prompt = world.prompt(task);
        let reading = value(&prompt, "world reading").unwrap_or_else(|| panic!("{task}"));
        assert!(reading.ends_with(&page), "{task}: {reading}");
        assert!(
            prompt.contains("What Gazette's earlier budgets read of the world"),
            "{task}"
        );
    }
    assert_eq!(
        fs::read_to_string(world.newsroom.join(&page)).unwrap(),
        "# What Gazette has read of the world\n\nGazette has read nothing of the world yet.\n"
    );
    // The observer's accepted output is recorded in the day folder, so the
    // budget stays findable however the day ends.
    let observed: Value = serde_json::from_slice(
        &fs::read(world.newsroom.join(format!("days/{DATE}/observed.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(
        observed,
        json!({"output": format!("days/{DATE}/tasks/observer-1/attempt-1/output")})
    );
    for task in ["desk-finish-1", "desk-make-up"] {
        if world.tasks().iter().any(|launched| launched == task) {
            assert_eq!(value(&world.prompt(task), "world reading"), None, "{task}");
        }
    }
    assert_eq!(value(&world.prompt("desk-finish-1"), "world reading"), None);
}

#[test]
fn the_statistics_record_and_its_counts_reach_the_observer_reporters_and_standards() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["revise-lead", "default"]}));
    succeeded(&world.day(DATE));
    let counts = format!("days/{DATE}/counts.md");
    for task in [
        "observer-1",
        "reporter-client-arrives-1",
        "standards-1",
        "standards-closing",
    ] {
        let prompt = world.prompt(task);
        let record = value(&prompt, "statistics record").unwrap_or_else(|| panic!("{task}"));
        assert_eq!(
            Path::new(record),
            world.newsroom.join("statistics"),
            "{task}"
        );
        let page = value(&prompt, "statistics counts").unwrap_or_else(|| panic!("{task}"));
        assert!(page.ends_with(&counts), "{task}: {page}");
        assert!(
            prompt.contains("its codebook.md describes every file"),
            "{task}"
        );
        assert!(
            prompt.contains("compiled from the statistics record at collection"),
            "{task}"
        );
    }
    assert!(value(&world.prompt("observer-1"), "statistics series").is_some());
    for task in [
        "desk-conference-1",
        "writer-client-arrives-1",
        "desk-finish-1",
        "readers-editor",
    ] {
        assert_eq!(
            value(&world.prompt(task), "statistics counts"),
            None,
            "{task}"
        );
    }
    let page = fs::read_to_string(world.newsroom.join(&counts)).unwrap();
    assert!(
        page.starts_with("# Counts from the statistics record\n\n"),
        "{page}"
    );
    assert!(page.contains("## Levels\n\n"), "{page}");
    assert!(!page.contains("could not write them"), "{page}");

    // A ledger file that cannot be read is named, and the day goes on.
    let month = world.newsroom.join("statistics/ledger/2026-09.jsonl");
    fs::create_dir_all(month.parent().unwrap()).unwrap();
    fs::write(&month, b"not a row\n").unwrap();
    let next = "2026-10-16";
    world.plan(json!({}));
    succeeded(&world.day(next));
    assert_eq!(world.result(next)["outcome"], "published");
    let page = fs::read_to_string(world.newsroom.join(format!("days/{next}/counts.md"))).unwrap();
    assert!(
        page.contains("The record's file statistics/ledger/2026-09.jsonl ("),
        "{page}"
    );
}
