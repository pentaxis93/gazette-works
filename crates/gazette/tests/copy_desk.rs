//! The copy desk's shift: what it reads, what it files, its one repair and
//! relaunch, its time limits, and every way it can fail without stopping the
//! press.

mod support;

use gazette::bindings::Bindings;
use gazette::newsroom::Newsroom;
use gazette::record::ActiveDay;
use gazette::roles::Role;
use gazette::tasks::{Day, REPAIR, StepLimits};
use gazette_fakes::harness::{COPY_DESK_NOTE, OUTSIDE_ADDRESS};
use serde_json::{Value, json};
use std::fs;
use std::time::Duration;
use support::{World, craft, kill, save_record, stderr, succeeded, wait_exit, wait_gone};

const DATE: &str = "2026-10-15";
const TASK: &str = "copy-desk";
const LEAD: &str = "2026-10-15-client-arrives";

fn copy_desk_launches(world: &World) -> usize {
    world
        .tasks()
        .iter()
        .filter(|task| task.as_str() == TASK)
        .count()
}

/// The day's edition candidate, the one beside the sealed marks.
fn sealed_candidate(world: &World) -> std::path::PathBuf {
    let candidates = world.newsroom.join("publications/candidates");
    let mut found = Vec::new();
    for entry in fs::read_dir(&candidates).unwrap() {
        let path = entry.unwrap().path();
        if path.join("marks.json").exists() {
            found.push(path);
        }
    }
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// The sealed marks file of the day's edition.
fn sealed_marks(world: &World) -> Value {
    serde_json::from_slice(&fs::read(sealed_candidate(world).join("marks.json")).unwrap()).unwrap()
}

fn settled(world: &World) -> Value {
    serde_json::from_slice(&world.read(&format!("days/{DATE}/copy-desk/settled.json"))).unwrap()
}

fn published(world: &World) -> Value {
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published", "{result}");
    assert_eq!(result["memo"], true, "{result}");
    result
}

fn reason(result: &Value) -> String {
    result["copy_desk"]
        .as_str()
        .unwrap_or_else(|| panic!("the result names nothing the copy desk left undone: {result}"))
        .to_string()
}

/// Runs the day in this process, as the command runs it, with the copy
/// desk's limits given, past the copy desk's step; the command then closes
/// the day. The memo's push of the craft reaches for `rad` on this process's
/// own `PATH`, which holds no fake, so the command finishes what follows.
fn run_within(world: &World, limits: StepLimits) {
    let mut day = day_within(world, limits);
    let ran = gazette::day::run(&mut day);
    drop(day);
    let record = world.record();
    assert!(
        record["day"].is_null() || record["day"]["done"]["copy-desk"].is_object(),
        "the day stopped before the copy desk's step was recorded: {ran:?}"
    );
    succeeded(&world.day(DATE));
}

/// A day in this process, as the command runs it, with the copy desk's
/// limits given.
fn day_within(world: &World, limits: StepLimits) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.day = Some(ActiveDay::new(DATE.parse().unwrap(), None, None)))
        .unwrap();
    let mut edges = world.edges();
    edges.copy_desk = limits;
    Day {
        date: DATE.parse().unwrap(),
        newsroom,
        config,
        bindings: Bindings::compiled().unwrap(),
        edges,
        interrupt: agent_launch::Interrupt::new(),
    }
}

#[test]
fn the_copy_desk_files_marks_for_every_article_and_the_day_publishes() {
    let world = World::new();
    world.plan(json!({"copy-desk": "links"}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    assert_eq!(copy_desk_launches(&world), 1);
    let calls = world.tool_calls(TASK);
    assert!(!calls.is_empty());
    assert!(
        calls.iter().all(|call| call["is_error"] == false),
        "{calls:#?}"
    );
    let marks = sealed_marks(&world);
    let articles = marks["articles"].as_object().unwrap();
    assert_eq!(articles.len(), calls.len());
    let lead = &articles[LEAD]["links"];
    assert_eq!(lead.as_array().unwrap().len(), 1, "{marks}");
    assert_eq!(
        fs::read_to_string(
            world
                .newsroom
                .join(format!("days/{DATE}/tasks/{TASK}/attempt-1/output/note.md"))
        )
        .unwrap(),
        COPY_DESK_NOTE
    );
    assert_eq!(settled(&world)["undone"], json!([]));
    // The press printed the fake's link on the lead's published page.
    let link = &lead[0];
    let escape = |text: &str| text.replace('&', "&amp;");
    let (status, page) = world.public(&format!("stories/{LEAD}/index.html"));
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(
        page.contains(&format!(
            r#"<a href="{}">{}</a>"#,
            escape(link["address"].as_str().unwrap()),
            escape(link["words"].as_str().unwrap())
        )),
        "{link}\n{page}"
    );
    // The lead in the candidate is still the article the finish sealed.
    let edition: Value =
        serde_json::from_slice(&fs::read(sealed_candidate(&world).join("edition.json")).unwrap())
            .unwrap();
    let article = world.read(edition["lead"]["article"].as_str().unwrap());
    assert_eq!(
        gazette::json::sha256_hex(&article),
        edition["lead"]["article_sha256"].as_str().unwrap()
    );
    // The reader's editor received the copy desk report, which lists each
    // link the fake filed.
    let prompt = world.prompt("readers-editor");
    let report = world
        .newsroom
        .join(format!("days/{DATE}/copy-desk-report.md"));
    assert!(
        prompt.contains(&format!("- copy desk report: {}", report.display())),
        "{prompt}"
    );
    let report = fs::read_to_string(report).unwrap();
    for links in articles.values() {
        for link in links["links"].as_array().unwrap() {
            assert!(
                report.contains(&format!(
                    "- “{}” leads to ",
                    link["words"].as_str().unwrap()
                )),
                "{link}\n{report}"
            );
        }
    }
}

#[test]
fn the_copy_desk_reads_its_skills_its_pages_and_file_marks_in_its_prompt() {
    let world = World::new();
    world.plan(json!({"copy-desk": "links"}));
    succeeded(&world.day(DATE));
    let prompt = world.prompt(TASK);
    assert!(
        prompt.contains(&craft::shift_body(Role::CopyDesk)),
        "{prompt}"
    );
    assert!(
        prompt.contains(&craft::technique_body(Role::CopyDesk)),
        "{prompt}"
    );
    assert!(!prompt.contains(&craft::shift_body(Role::Desk)), "{prompt}");
    assert!(
        prompt.contains(&format!("- article ({LEAD}): ")),
        "{prompt}"
    );
    assert!(prompt.contains("- Gazette's own pages: "), "{prompt}");
    let filing = &prompt[prompt.find("# Filing").expect("a filing section")..];
    assert!(filing.contains("file_marks"), "{filing}");
    for other in [
        "record_source",
        "file_budget",
        "file_article",
        "file_brief",
        "revise_article",
        "make_up",
        "return_work",
    ] {
        assert!(!filing.contains(other), "{other}: {filing}");
    }
    let page = gazette_fakes::harness::value(&prompt, &format!("article ({LEAD})")).unwrap();
    assert!(
        fs::read_to_string(page)
            .unwrap()
            .starts_with(&format!("# {LEAD}\n"))
    );
}

#[test]
fn an_incomplete_filing_gets_one_repair_naming_the_unfiled_articles() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["one-article", "links"]}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    let prompts = world.prompts(TASK);
    assert_eq!(prompts.len(), 2);
    assert!(!prompts[0].contains(REPAIR));
    assert!(prompts[1].contains(REPAIR), "{}", prompts[1]);
    assert!(
        prompts[1].contains("has no filing that can be read"),
        "{}",
        prompts[1]
    );
    assert!(
        !prompts[1].contains(&format!("{LEAD} has no filing")),
        "{}",
        prompts[1]
    );
}

#[test]
fn a_filing_cut_short_gets_the_repair_naming_its_article() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["cut-short", "links"]}));
    succeeded(&world.day(DATE));
    published(&world);
    let prompts = world.prompts(TASK);
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains(&format!("{LEAD} has no filing that can be read")),
        "{}",
        prompts[1]
    );
    assert_eq!(settled(&world)["filed"][LEAD]["attempt"], 2);
}

#[test]
fn a_copy_desk_that_crashes_twice_leaves_the_day_published_and_its_reason_in_the_result() {
    let world = World::new();
    world.plan(json!({"copy-desk": "crash"}));
    let output = succeeded(&world.day(DATE)).clone();
    let result = published(&world);
    let reason = reason(&result);
    assert!(reason.contains("exited with status 7"), "{reason}");
    assert_eq!(copy_desk_launches(&world), 2);
    assert_eq!(sealed_marks(&world)["articles"], json!({}));
    assert!(
        stderr(&output).contains(&format!("gazette: the copy desk: {reason}")),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_copy_desk_still_incomplete_after_its_repair_prints_what_it_filed() {
    let world = World::new();
    world.plan(json!({"copy-desk": "one-article"}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    let reason = reason(&result);
    assert!(reason.contains("failed after its repair"), "{reason}");
    assert!(reason.contains("no readable filing for"), "{reason}");
    let marks = sealed_marks(&world);
    let articles = marks["articles"].as_object().unwrap();
    assert_eq!(articles.keys().collect::<Vec<_>>(), [LEAD]);
}

#[test]
fn a_copy_desk_without_its_tool_server_leaves_the_day_published() {
    let world = World::new();
    world.plan(json!({"copy-desk": "no-tools"}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    let reason = reason(&result);
    assert!(reason.contains("the tool server did not start"), "{reason}");
    assert_eq!(copy_desk_launches(&world), 1);
}

#[test]
fn a_craft_without_the_copy_desks_skill_publishes_unlinked_and_launches_nothing() {
    let world = World::new();
    world
        .craft
        .git(&["rm", "--quiet", "-r", "skills/copy-desk"]);
    world
        .craft
        .git(&["commit", "--quiet", "-m", "Remove the copy desk's shift"]);
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert_eq!(
        reason(&result).split("; ").next(),
        Some("the craft holds no copy desk skill")
    );
    assert_eq!(copy_desk_launches(&world), 0);
    assert_eq!(sealed_marks(&world)["articles"], json!({}));
}

#[test]
fn a_copy_desk_whose_harness_is_not_installed_publishes_unlinked() {
    let world = World::new();
    world.plan(json!({"desk-finish": "wait"}));
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state("desk-finish-1.started");
    // The copy desk is bound to Claude Code; standards and the reader's
    // editor are too, so the harness goes missing after standards' read and
    // returns for the memo.
    let claude = world.bin.join("claude");
    let target = fs::read_link(&claude).unwrap();
    fs::remove_file(&claude).unwrap();
    world.release_agents();
    let status = wait_exit(&mut coordinator, Duration::from_secs(120));
    std::os::unix::fs::symlink(&target, &claude).unwrap();
    if !status.success() {
        succeeded(&world.day(DATE));
    }
    // The reader's editor found no harness either; the day published.
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published", "{result}");
    assert_eq!(
        reason(&result).split("; ").next(),
        Some("claude, bound to the copy desk, is not an executable on PATH")
    );
    assert_eq!(copy_desk_launches(&world), 0);
}

#[test]
fn an_attempt_that_hangs_is_stopped_at_its_limit_and_relaunched_once() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["hang", "links"]}));
    run_within(
        &world,
        StepLimits {
            step: Duration::from_secs(120),
            attempt: Duration::from_secs(3),
        },
    );
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    assert_eq!(copy_desk_launches(&world), 2);
    let exit: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/tasks/{TASK}/attempt-1/exit.json")),
    )
    .unwrap();
    assert_eq!(exit["stopped_at_limit"], true, "{exit}");
    assert_eq!(
        sealed_marks(&world)["articles"][LEAD]["links"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_step_past_its_time_settles_with_what_stands() {
    let world = World::new();
    world.plan(json!({"copy-desk": "hang"}));
    run_within(
        &world,
        StepLimits {
            step: Duration::from_secs(6),
            attempt: Duration::from_secs(3),
        },
    );
    let result = published(&world);
    let reason = reason(&result);
    assert!(reason.contains("time"), "{reason}");
    assert_eq!(sealed_marks(&world)["articles"], json!({}));
}

/// Kills the command while the copy desk waits in `wait` mode, leaving its
/// group alive, and returns the agent's process group.
fn crash_during_the_copy_desk(world: &World) -> i32 {
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state(&format!("{TASK}.started"));
    let agent = world.agent_pid(TASK);
    kill(i32::try_from(coordinator.id()).unwrap(), "-KILL");
    assert!(!wait_exit(&mut coordinator, Duration::from_secs(10)).success());
    agent
}

/// Moves a saved time on the active day back by `minutes`.
fn earlier(value: &mut Value, minutes: i64) {
    let time = time::OffsetDateTime::parse(
        value.as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    *value = json!(
        (time - time::Duration::minutes(minutes))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    );
}

#[test]
fn a_rerun_stops_an_attempt_past_its_own_limit_inside_the_steps_time() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["wait", "links"]}));
    let agent = crash_during_the_copy_desk(&world);
    save_record(&world, |record| {
        earlier(&mut record["day"]["invocation"]["started"], 11);
        earlier(&mut record["day"]["copy_desk_started"], 11);
    });
    succeeded(&world.day(DATE));
    wait_gone(agent);
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    assert_eq!(copy_desk_launches(&world), 2);
    let exit: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/tasks/{TASK}/attempt-1/exit.json")),
    )
    .unwrap();
    assert_eq!(exit["stopped_at_limit"], true, "{exit}");
}

#[test]
fn a_rerun_past_the_steps_time_stops_the_surviving_copy_desk_and_publishes() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["wait", "links"]}));
    let agent = crash_during_the_copy_desk(&world);
    save_record(&world, |record| {
        earlier(&mut record["day"]["copy_desk_started"], 31);
    });
    succeeded(&world.day(DATE));
    wait_gone(agent);
    let result = published(&world);
    assert!(reason(&result).contains("30 minutes"), "{result}");
    assert_eq!(copy_desk_launches(&world), 1);
}

#[test]
fn a_filing_written_past_the_tool_is_dropped_when_the_step_settles() {
    let world = World::new();
    world.plan(json!({"copy-desk": "past-the-tool"}));
    succeeded(&world.day(DATE));
    published(&world);
    let settled = settled(&world);
    let dropped = &settled["filed"][LEAD]["dropped"];
    assert_eq!(dropped.as_array().unwrap().len(), 1, "{settled}");
    assert_eq!(dropped[0]["link"]["address"], OUTSIDE_ADDRESS);
    assert_eq!(dropped[0]["check"], "outside-the-set");
    assert_eq!(sealed_marks(&world)["articles"][LEAD]["links"], json!([]));
}

#[test]
fn a_second_attempt_cut_short_never_displaces_the_firsts_filing() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["links-crash", "cut-short", "cut-short"]}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(
        reason(&result).contains("failed after its repair"),
        "{result}"
    );
    assert_eq!(copy_desk_launches(&world), 3);
    assert_eq!(settled(&world)["filed"][LEAD]["attempt"], 1);
    assert_eq!(
        sealed_marks(&world)["articles"][LEAD]["links"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
