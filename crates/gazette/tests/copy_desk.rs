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
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;
use support::{
    World, anchor, craft, kill, page, save_record, stderr, succeeded, wait_exit, wait_gone,
};

const DATE: &str = "2026-10-15";
const TASK: &str = "copy-desk";
const LEAD: &str = "2026-10-15-client-arrives";
const NEXT: &str = "2026-10-16";

fn copy_desk_launches(world: &World) -> usize {
    world
        .tasks()
        .iter()
        .filter(|task| task.as_str() == TASK)
        .count()
}

/// The day's edition candidate, the one beside the sealed marks.
fn sealed_candidate(world: &World) -> PathBuf {
    support::sealed_candidate(world, DATE)
}

/// The sealed marks file of the day's edition.
fn sealed_marks(world: &World) -> Value {
    support::sealed_marks(world, DATE)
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
    crash_during(world, TASK)
}

/// Kills the command while `task` waits in `wait` mode, leaving its group
/// alive, and returns the agent's process group.
fn crash_during(world: &World, task: &str) -> i32 {
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state(&format!("{task}.started"));
    let agent = world.agent_pid(task);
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

/// Each article the sealed edition places, with its folder in the record
/// and the name of its article file there.
fn placed(edition: &Value) -> Vec<(Value, String, &'static str)> {
    let date = edition["date"].as_str().unwrap();
    let slug = |placed: &Value| placed["slug"].as_str().unwrap().to_string();
    let mut placed = Vec::new();
    for place in ["lead", "talker", "long_view"] {
        if edition[place].is_object() {
            let story = &edition[place];
            placed.push((
                story.clone(),
                format!("editions/{date}/{}", slug(story)),
                "article.json",
            ));
        }
    }
    for story in edition["stories"].as_array().unwrap() {
        placed.push((
            story.clone(),
            format!("editions/{date}/{}", slug(story)),
            "article.json",
        ));
    }
    for brief in edition["briefs"].as_array().unwrap() {
        placed.push((
            brief.clone(),
            format!("editions/{date}/briefs/{}", slug(brief)),
            "brief.json",
        ));
    }
    placed
}

#[test]
fn a_linked_edition_reaches_the_site_the_record_and_the_readers_editor() {
    let world = World::new();
    world.plan(json!({"copy-desk": "links"}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    let marks = sealed_marks(&world);
    let articles = marks["articles"].as_object().unwrap();
    let edition: Value =
        serde_json::from_slice(&fs::read(sealed_candidate(&world).join("edition.json")).unwrap())
            .unwrap();
    let placed = placed(&edition);
    assert_eq!(articles.len(), placed.len(), "{marks}");
    // The lead runs in full on its own page, the front page and the dated
    // page; every article is told whole on the dated page.
    let story = page(&world, &format!("stories/{LEAD}/index.html"));
    let front = page(&world, "index.html");
    let dated = page(&world, &format!("editions/{DATE}/index.html"));
    let lead = articles[LEAD]["links"].as_array().unwrap();
    assert!(!lead.is_empty(), "{marks}");
    for link in lead {
        assert!(story.contains(&anchor(link)), "{link}\n{story}");
        assert!(front.contains(&anchor(link)), "{link}\n{front}");
    }
    let mut linked = 0;
    for (article, folder, name) in &placed {
        let key = article["story"].as_str().unwrap();
        // The record holds the article the finish sealed, and beside it the
        // marks the press printed.
        assert_eq!(
            gazette::json::sha256_hex(&world.record_file("main", &format!("{folder}/{name}"))),
            article["article_sha256"].as_str().unwrap(),
            "{folder}"
        );
        let filed: Value =
            serde_json::from_slice(&world.record_file("main", &format!("{folder}/marks.json")))
                .unwrap();
        assert_eq!(filed, articles[key], "{key}");
        for link in filed["links"].as_array().unwrap() {
            assert!(dated.contains(&anchor(link)), "{link}\n{dated}");
            linked += 1;
        }
    }
    assert!(linked > lead.len(), "only the lead was linked: {marks}");
    // The report beside the edition in the record is the page the reader's
    // editor was handed.
    let report = world
        .newsroom
        .join(format!("days/{DATE}/copy-desk-report.md"));
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/copy-desk.md")),
        fs::read(&report).unwrap()
    );
    let prompt = world.prompt("readers-editor");
    assert!(
        prompt.contains(&format!("- copy desk report: {}", report.display())),
        "{prompt}"
    );
}

#[test]
fn every_way_the_copy_desk_fails_publishes_the_edition() {
    let cases = [
        (json!("crash"), Some("exited with status 7")),
        (json!("missing"), Some("failed after its repair")),
        (json!("no-tools"), Some("the tool server did not start")),
        (
            json!(["one-article", "one-article"]),
            Some("failed after its repair"),
        ),
        (json!("outside-address"), Some("failed after its repair")),
        (json!("past-the-tool"), None),
        (
            json!(["cut-short", "cut-short"]),
            Some("failed after its repair"),
        ),
    ];
    for (mode, undone) in cases {
        let world = World::new();
        world.plan(json!({"copy-desk": mode}));
        let output = world.day(DATE);
        assert_eq!(output.status.code(), Some(0), "{mode}: {}", stderr(&output));
        let result = published(&world);
        match undone {
            Some(words) => {
                let reason = reason(&result);
                assert!(reason.contains(words), "{mode}: {reason}");
                assert!(
                    stderr(&output).contains(&format!("gazette: the copy desk: {reason}\n")),
                    "{mode}: {}",
                    stderr(&output)
                );
            }
            None => assert!(result.get("copy_desk").is_none(), "{mode}: {result}"),
        }
        // Whatever the copy desk left, the edition published and its memo
        // was delivered.
        assert_eq!(world.public(&format!("stories/{LEAD}/index.html")).0, 200);
        assert_eq!(world.prompts("readers-editor").len(), 1, "{mode}");
    }
}

#[test]
fn a_published_day_prints_its_copy_desk_line_on_every_rerun() {
    let world = World::new();
    world.plan(json!({"copy-desk": "crash"}));
    let first = succeeded(&world.day(DATE)).clone();
    let line = format!("gazette: the copy desk: {}\n", reason(&published(&world)));
    for output in [first, world.day(DATE), world.day(DATE)] {
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            stderr(&output).matches(&line).count(),
            1,
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(copy_desk_launches(&world), 2);
    assert_eq!(world.prompts("readers-editor").len(), 1);
}

#[test]
fn a_day_interrupted_in_the_copy_desks_shift_resumes_it() {
    let world = World::new();
    world.plan(json!({"copy-desk": ["wait", "links"]}));
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state(&format!("{TASK}.started"));
    let agent = world.agent_pid(TASK);
    kill(i32::try_from(coordinator.id()).unwrap(), "-TERM");
    assert_eq!(
        wait_exit(&mut coordinator, Duration::from_secs(20)).code(),
        Some(2)
    );
    let mut message = String::new();
    coordinator
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut message)
        .unwrap();
    assert!(message.contains("signal 15"), "{message}");
    wait_gone(agent);
    assert!(
        world.record()["day"]["done"].get(TASK).is_none(),
        "{}",
        world.record()
    );
    // The rerun is inside the step's thirty minutes: the shift runs again,
    // in a fresh attempt, and the day publishes linked.
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    let prompts = world.prompts(TASK);
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("/attempt-1/output"), "{}", prompts[0]);
    assert!(prompts[1].contains("/attempt-2/output"), "{}", prompts[1]);
    assert!(!prompts[1].contains(REPAIR), "{}", prompts[1]);
    let lead = &sealed_marks(&world)["articles"][LEAD]["links"];
    assert_eq!(lead.as_array().unwrap().len(), 1, "{lead}");
    let story = page(&world, &format!("stories/{LEAD}/index.html"));
    assert!(story.contains(&anchor(&lead[0])), "{story}");
}

/// A capture of the seed alone, as a day collected before the site was
/// captured, or one whose site could not be captured, leaves it.
fn capture_without_a_site(world: &World) -> PathBuf {
    world.seed.publish_repository(gazette_fakes::seed::RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let client = gazette::http::client().unwrap();
    let baseline = gazette::observe::capture(&config.seed, newsroom.store(), &client).unwrap();
    let output = world.root().join("capture");
    gazette::collect::export(newsroom.store(), &baseline, None, &output).unwrap();
    output
}

/// Removes `fields` from the JSON file at `relative` in the newsroom.
fn without(world: &World, relative: &str, fields: &[&str]) {
    let mut value: Value = serde_json::from_slice(&world.read(relative)).unwrap();
    for field in fields {
        value.as_object_mut().unwrap().remove(*field);
    }
    fs::write(
        world.newsroom.join(relative),
        gazette::json::to_bytes(&value),
    )
    .unwrap();
}

#[test]
fn a_newsroom_written_before_the_copy_desk_runs_its_next_day() {
    let world = World::new();
    world.write_config_with(true);
    // The earlier build's day had no copy desk. Its shift is stopped here
    // and the step recorded with nothing sealed, so the press prints none
    // of it, as the earlier press printed none.
    world.plan(json!({"copy-desk": "wait", "readers-editor": "wait"}));
    let agent = crash_during(&world, TASK);
    kill(-agent, "-KILL");
    wait_gone(agent);
    for dir in ["copy-desk", "tasks/copy-desk"] {
        fs::remove_dir_all(world.newsroom.join(format!("days/{DATE}/{dir}"))).unwrap();
    }
    save_record(&world, |record| {
        let day = record["day"].as_object_mut().unwrap();
        day.insert("invocation".into(), Value::Null);
        day.remove("copy_desk_started");
        day["done"][TASK] = json!({"work": "copy_desk"});
    });
    // The earlier build stopped in the reader's editor's shift, after its
    // press: its record holds the press's outcome and its intent, neither
    // with any field this build adds.
    let agent = crash_during(&world, "readers-editor");
    kill(-agent, "-KILL");
    wait_gone(agent);
    save_record(&world, |record| {
        let done = record["day"]["done"].as_object_mut().unwrap();
        done.remove(TASK);
        assert!(
            done["press"].get("unprinted").is_none(),
            "{}",
            done["press"]
        );
    });
    let intent = world.record()["publication"]["intent"]
        .as_str()
        .unwrap()
        .to_string();
    without(&world, &intent, &["printed"]);
    let folder = format!("editions/{DATE}/client-arrives");
    let notebook: Value =
        serde_json::from_slice(&world.record_file("main", &format!("{folder}/notebook.json")))
            .unwrap();
    assert!(notebook["roles"].get(TASK).is_none(), "{notebook}");
    assert!(
        world
            .target
            .show("main", &format!("{folder}/marks.json"))
            .is_none()
    );

    // This build closes the earlier day with its memo and launches no copy
    // desk for it.
    world.plan(json!({"copy-desk": "links"}));
    succeeded(&world.day(DATE));
    let result = published(&world);
    assert!(result.get("copy_desk").is_none(), "{result}");
    assert_eq!(copy_desk_launches(&world), 1);
    assert_eq!(world.prompts("readers-editor").len(), 2);
    let dated = world.public(&format!("editions/{DATE}/index.html")).1;
    let story = world.public(&format!("stories/{LEAD}/index.html")).1;
    let edition = world.record_file("main", &format!("editions/{DATE}/edition.json"));

    // The next day runs from a capture with no site and publishes linked.
    let capture = capture_without_a_site(&world);
    succeeded(&world.gazette(&[
        "day",
        "--config",
        world.config_arg(),
        "--date",
        NEXT,
        "--capture",
        capture.to_str().unwrap(),
    ]));
    let next = world.result(NEXT);
    assert_eq!(next["outcome"], "published", "{next}");
    assert_eq!(next["memo"], true, "{next}");
    assert!(next.get("copy_desk").is_none(), "{next}");
    let lead =
        &support::sealed_marks(&world, NEXT)["articles"][format!("{NEXT}-client-arrives")]["links"];
    assert_eq!(lead.as_array().unwrap().len(), 1, "{lead}");
    let page = page(&world, &format!("stories/{NEXT}-client-arrives/index.html"));
    assert!(page.contains(&anchor(&lead[0])), "{page}");
    // The earlier day's pages and its edition are carried forward unchanged.
    assert_eq!(
        world.public(&format!("editions/{DATE}/index.html")).1,
        dated
    );
    assert_eq!(world.public(&format!("stories/{LEAD}/index.html")).1, story);
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/edition.json")),
        edition
    );
}
