//! The newspaper day runs its shifts in order, from collection to the memo.

mod support;

use gazette_fakes::harness::{
    LONG_VIEW, MEMO, REVISED_STANDFIRST, SECOND_TITLE, TITLE, WORLD_URL, value,
};
use gazette_fakes::seed::RID;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";

#[test]
fn a_day_publishes_when_the_memo_singles_out_its_lead() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["single-out"]}));
    fs::write(
        world.state.join(gazette_fakes::harness::CODEX_FEATURES),
        "apps  stable  false\nmind_reading  under development  true\n",
    )
    .unwrap();
    succeeded(&world.day(DATE));
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published");
    assert_eq!(result["unknown_codex_features"], json!(["mind_reading"]));
    assert_eq!(result["memo"], true);
    assert_eq!(
        fs::read_to_string(world.newsroom.join(format!(
            "days/{DATE}/tasks/readers-editor/attempt-1/output/singled-out/{DATE}-client-arrives.md"
        )))
        .unwrap(),
        "The lead earned the front page; the briefs told whole stories."
    );
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/memo.md")),
        MEMO.as_bytes()
    );
    assert_eq!(
        world
            .tasks()
            .iter()
            .filter(|task| task.as_str() == "readers-editor")
            .count(),
        1
    );
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn text(world: &World, path: &str) -> String {
    let (status, body) = world.public(path);
    assert_eq!(status, 200, "{path}");
    String::from_utf8(body).unwrap()
}

/// The JSON Lines of a statistics table file, one value per line.
fn table(world: &World, relative: &str) -> Vec<Value> {
    fs::read_to_string(world.newsroom.join(relative))
        .unwrap_or_else(|error| panic!("{relative}: {error}"))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Every file under `statistics/` but the cursor, by its path, with its bytes.
fn record_files(world: &World) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                if name != "cursor.json" {
                    files.insert(name.into_owned(), fs::read(&path).unwrap());
                }
            }
        }
    }
    let root = world.newsroom.join("statistics");
    let mut files = BTreeMap::new();
    walk(&root, &root, &mut files);
    files
}

fn feed(world: &World) -> Value {
    serde_json::from_slice(&world.public("feed.json").1).unwrap()
}

#[test]
fn every_page_discloses_once_and_a_particular_stake_prints_with_its_story() {
    let world = World::new();
    world.plan(json!({"writer": ["stake", "default", "default"]}));
    succeeded(&world.day(DATE));
    let standing = "Gazette is WeForge’s own newspaper and a project on the forge it covers.";
    let stake = "Gazette’s own runtime is this story’s subject.";
    let front = text(&world, "index.html");
    assert_eq!(front.matches(standing).count(), 1, "{front}");
    assert_eq!(front.matches(stake).count(), 1, "{front}");
    let archive = text(&world, "editions/index.html");
    assert_eq!(archive.matches(standing).count(), 1, "{archive}");
    let dated = text(&world, &format!("editions/{DATE}/index.html"));
    assert_eq!(dated.matches(standing).count(), 1, "{dated}");
    assert_eq!(dated.matches(stake).count(), 1, "{dated}");
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(lead.matches(standing).count(), 1, "{lead}");
    assert_eq!(lead.matches(stake).count(), 1, "{lead}");
    let second = text(
        &world,
        &format!("stories/{DATE}-registration-delay/index.html"),
    );
    assert_eq!(second.matches(standing).count(), 1, "{second}");
    assert_eq!(
        second.matches(r#"class="disclosure""#).count(),
        1,
        "{second}"
    );
}

#[test]
fn a_day_collects_observes_confers_reports_writes_checks_finishes_presses_and_reviews() {
    let world = World::new();
    world.seed.publish_repository(RID);
    succeeded(&world.day(DATE));
    assert_eq!(
        world.tasks(),
        names(&[
            "observer-1",
            "desk-conference-1",
            "reporter-client-arrives-1",
            "reporter-client-pattern-1",
            "writer-client-arrives-1",
            "writer-client-pattern-1",
            "writer-registration-delay-1",
            "writer-briefs-1",
            "standards-1",
            "desk-finish-1",
            "copy-desk",
            "readers-editor",
        ])
    );
    let result = world.result(DATE);
    assert_eq!(result["outcome"], "published");
    assert_eq!(result["memo"], true);
    let findings = world.newsroom.join(format!(
        "days/{DATE}/tasks/standards-1/attempt-1/output/findings"
    ));
    let mut files: Vec<_> = fs::read_dir(&findings)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "cache-rules.md",
            "client-arrives.md",
            "client-pattern.md",
            "edition.md",
            "registration-delay.md"
        ]
    );
    for name in &files {
        let text = fs::read_to_string(findings.join(name)).unwrap();
        let parsed = gazette::findings::Findings::parse(&text).unwrap();
        if name != "edition.md" {
            assert_eq!(parsed.sources_checked(), Some(1), "{name}");
        }
    }
    assert_eq!(
        Path::new(value(&world.prompt("desk-finish-1"), "standards findings").unwrap()),
        findings
    );
    assert!(result["receipt"].is_string() && result["baseline"].is_string());
    let front = text(&world, "index.html");
    let dated = text(&world, &format!("editions/{DATE}/index.html"));
    assert!(dated.contains("This is the paper of"), "{dated}");
    assert!(!front.contains("This is the paper of"), "{front}");
    assert_eq!(
        front.split("</header>").nth(1),
        dated.split("</header>").nth(1)
    );
    assert!(front.contains(TITLE), "{front}");
    assert!(front.contains("In brief"), "{front}");
    assert!(front.contains("WeForge by the numbers"), "{front}");
    assert!(front.contains("Three repositories, no releases yet."));
    // The long view takes the second place; the day's second event runs
    // under "Also today".
    let long_view = front.find(r#"<p class="label">The long view</p>"#).unwrap();
    let also_today = front.find("Also today").unwrap();
    assert!(long_view < also_today, "{front}");
    assert!(front[also_today..].contains(SECOND_TITLE), "{front}");
    assert!(!front.contains(r#"class="talker""#), "{front}");
    assert!(front.contains(r#"<a href="/editions/">"#), "{front}");
    assert!(text(&world, "editions/index.html").contains(&format!("/editions/{DATE}/")));
    text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    let notebook = text(
        &world,
        &format!("stories/{DATE}-client-arrives/notebook/index.html"),
    );
    assert!(
        notebook.contains(&format!("How “{TITLE}” was reported")),
        "{notebook}"
    );
    let feed = feed(&world);
    assert_eq!(feed["stories"][0]["edition"], DATE);
    assert_eq!(feed["stories"][0]["place"], "lead");
    assert_eq!(
        feed["stories"][0]["url"],
        format!("{}/stories/{DATE}-client-arrives/", world.target.url())
    );
    assert_eq!(feed["editions"][0]["date"], DATE);
    let record = world.record();
    assert!(record["day"].is_null());
    assert_eq!(record["publication"]["status"], "delivered");
    assert_eq!(
        world.main_log(),
        [
            format!("Memo on the edition of {DATE}"),
            format!("Edition of {DATE}")
        ]
    );
    assert_eq!(
        world.record_file("main", &format!("editions/{DATE}/memo.md")),
        MEMO.as_bytes()
    );
    let main = gazette::paper::Paper::open_with(&world.config(), world.fake_env())
        .unwrap()
        .files("main")
        .unwrap();
    let notebook: Value =
        serde_json::from_slice(&main[&format!("editions/{DATE}/client-arrives/notebook.json")])
            .unwrap();
    assert_eq!(
        notebook["roles"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "observer",
            "desk",
            "reporter",
            "writer",
            "standards",
            "copy-desk"
        ]
    );
    assert_eq!(notebook["works"], gazette::works_revision());
    assert_eq!(notebook["key"], support::DID);
    assert_eq!(notebook["memos"], json!([]));
    assert_eq!(
        main[&format!("editions/{DATE}/client-arrives/findings.md")],
        fs::read(findings.join("client-arrives.md")).unwrap()
    );
    assert_eq!(
        main[&format!("editions/{DATE}/findings.md")],
        fs::read(findings.join("edition.md")).unwrap()
    );
    let brief: Value =
        serde_json::from_slice(&main[&format!("editions/{DATE}/briefs/cache-rules/notebook.json")])
            .unwrap();
    assert!(brief["roles"].get("reporter").is_none());
    assert!(world.verify_commit("main"));
    assert_eq!(world.pages_log().len(), 2);
    assert_eq!(record["memo_publication"]["status"], "delivered");
    assert!(
        world
            .newsroom
            .join(format!("days/{DATE}/result.json"))
            .is_file()
    );
    assert!(world.newsroom.join(format!("days/{DATE}/tasks")).is_dir());
    assert!(world.newsroom.join("notebook.md").is_file());
    let collections =
        fs::read_to_string(world.newsroom.join("statistics/collections.jsonl")).unwrap();
    assert_eq!(collections.lines().count(), 1);
    assert!(world.newsroom.join("statistics/codebook.md").is_file());
    assert_eq!(world.statistics_dates(), [DATE]);
    let store = gazette::store::Store::new(&world.newsroom);
    let baseline = gazette::store::Ref::new(result["baseline"].as_str().unwrap()).unwrap();
    let baseline = gazette::observe::read_baseline(&store, &baseline).unwrap();
    let listed: Vec<String> = baseline
        .manifest
        .repositories
        .iter()
        .filter(|(_, repository)| repository.membership.listing)
        .map(|(rid, _)| rid.clone())
        .collect();
    assert_eq!(listed, [RID]);
    let observed: Vec<String> = table(&world, "statistics/ledger/2026-10.jsonl")
        .into_iter()
        .filter(|row| row["kind"] == "repository.observed")
        .map(|row| row["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(observed, listed);
    assert!(observed.iter().all(|id| gazette::observe::valid_rid(id)));
    let state = table(&world, "statistics/state/2026-10.jsonl");
    for metric in gazette::statistics::rows::METRICS {
        assert!(state.iter().any(|row| row["metric"] == metric), "{metric}");
    }
    assert_eq!(world.craft_log(), ["Founding craft"]);
}

#[test]
fn a_day_publishes_when_its_statistics_series_cannot_be_written() {
    let world = World::new();
    drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    let series = format!("days/{DATE}/statistics.jsonl");
    fs::create_dir_all(world.newsroom.join(&series)).unwrap();

    let output = world.day(DATE);
    succeeded(&output);
    assert_eq!(world.result(DATE)["outcome"], "published");
    let stderr = stderr(&output);
    let diagnostics: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("gazette: statistics: "))
        .collect();
    assert_eq!(diagnostics.len(), 1, "{stderr}");
    assert!(diagnostics[0].contains(&series), "{stderr}");
    assert!(value(&world.prompt("observer-1"), "statistics series").is_none());
    let index = world.read(&format!("days/{DATE}/tasks/standards-1/edition.json"));
    let index: Value = serde_json::from_slice(&index).unwrap();
    assert!(index["statistics"].is_null(), "{index}");
}

#[test]
fn a_day_without_published_statistics_publishes_and_records_six_failed_rows() {
    let world = World::new();
    world.site.set_statistics(json!({"invalid": true}));
    let output = world.day(DATE);
    succeeded(&output);
    assert!(
        stderr(&output).contains("gazette: statistics: site: "),
        "{}",
        stderr(&output)
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert!(!text(&world, "index.html").contains("WeForge by the numbers"));
    let failed: Vec<Value> = table(&world, "statistics/state/2026-10.jsonl")
        .into_iter()
        .filter(|row| row["status"] == "failed")
        .collect();
    assert_eq!(failed.len(), 6, "{failed:?}");
    assert!(failed.iter().all(|row| {
        row["value"].is_null() && row["metric"].as_str().unwrap().starts_with("site.")
    }));
    let collection = &table(&world, "statistics/collections.jsonl")[0];
    assert_eq!(collection["sources"]["site"], "failed");
    assert!(
        collection["detail"]
            .as_array()
            .unwrap()
            .iter()
            .any(|detail| detail.as_str().unwrap().starts_with("site: ")),
        "{collection}"
    );
}

#[test]
fn a_second_day_appends_to_the_record_and_changes_no_earlier_line() {
    let world = World::new();
    world.seed.publish_repository(RID);
    succeeded(&world.day(DATE));
    let before = record_files(&world);
    let ledger = "ledger/2026-10.jsonl";
    assert!(!before[ledger].is_empty());
    world.seed.commit(RID);
    succeeded(&world.day(NEXT));
    let after = record_files(&world);
    for (name, bytes) in &before {
        assert!(after[name].starts_with(bytes), "{name} changed");
    }
    assert!(after[ledger].len() > before[ledger].len());
    assert_eq!(table(&world, "statistics/collections.jsonl").len(), 2);
    let dated = text(&world, &format!("editions/{NEXT}/index.html"));
    let snapshot = dated.split(r#"<section class="snapshot">"#).nth(1).unwrap();
    assert!(
        snapshot.contains(&format!(
            r#"Change since <time datetime="{DATE}">October 15, 2026</time>"#
        )),
        "{snapshot}"
    );
}

#[test]
fn a_return_to_the_reporter_reruns_reporting_writing_and_standards_before_a_second_finish() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-reporter", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world.tasks()[10..],
        names(&[
            "reporter-client-arrives-2",
            "writer-client-arrives-2",
            "standards-2",
            "desk-finish-2",
            "copy-desk",
            "readers-editor",
        ])
    );
    let note = value(&world.prompt("reporter-client-arrives-2"), "desk's note")
        .unwrap()
        .to_string();
    assert!(
        note.ends_with("tasks/desk-finish-1/attempt-1/output/finish.md"),
        "{note}"
    );
    let first = value(
        &world.prompt("reporter-client-arrives-2"),
        "first reporting",
    )
    .unwrap()
    .to_string();
    assert!(
        first.ends_with("tasks/reporter-client-arrives-1/attempt-1/output/reporting.md"),
        "{first}"
    );
    let writer = world.prompt("writer-client-arrives-2");
    assert_eq!(value(&writer, "desk's note").unwrap(), note);
    assert!(
        value(&writer, "current article")
            .unwrap()
            .ends_with("tasks/writer-client-arrives-1/attempt-1/output/article.json")
    );
    assert!(
        value(&writer, "reporting")
            .unwrap()
            .ends_with("tasks/reporter-client-arrives-2/attempt-1/output/reporting.md")
    );
    let index = value(&world.prompt("standards-2"), "edition")
        .unwrap()
        .to_string();
    let index: Value = serde_json::from_slice(&fs::read(index).unwrap()).unwrap();
    assert_eq!(index["changed"], json!(["client-arrives"]));
    assert!(
        value(&world.prompt("standards-2"), "first findings")
            .unwrap()
            .ends_with("tasks/standards-1/attempt-1/output/findings")
    );
    assert!(
        value(&world.prompt("desk-finish-2"), "first finishing note")
            .unwrap()
            .ends_with("tasks/desk-finish-1/attempt-1/output/finish.md")
    );
    for task in [
        "reporter-client-arrives-2",
        "writer-client-arrives-2",
        "desk-finish-2",
    ] {
        let prompt = world.prompt(task);
        let published = value(&prompt, "published stories").unwrap();
        assert!(
            published.ends_with(&format!("days/{DATE}/published.md")),
            "{task}: {published}"
        );
    }
    let finish = world.prompt("desk-finish-2");
    let note = value(&finish, "writer's note (client-arrives)").unwrap();
    assert!(
        note.ends_with("tasks/writer-client-arrives-2/attempt-1/output/writing.md"),
        "{note}"
    );
    assert_eq!(
        fs::read_to_string(note).unwrap(),
        "The piece follows its commission.\n"
    );
    let other_note = value(&finish, "writer's note (registration-delay)").unwrap();
    assert!(
        other_note.ends_with("tasks/writer-registration-delay-1/attempt-1/output/writing.md"),
        "{other_note}"
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_return_to_the_writer_and_the_briefs_skips_reporting() {
    for (mode, rerun) in [
        ("return-writer", "writer-client-arrives-2"),
        ("return-briefs", "writer-briefs-2"),
    ] {
        let world = World::new();
        world.plan(json!({"desk-finish": [mode, "default"]}));
        succeeded(&world.day(DATE));
        assert_eq!(
            world.tasks()[10..],
            names(&[
                rerun,
                "standards-2",
                "desk-finish-2",
                "copy-desk",
                "readers-editor"
            ]),
            "{mode}"
        );
        let prompt = world.prompt(rerun);
        let published = value(&prompt, "published stories").unwrap();
        assert!(
            published.ends_with(&format!("days/{DATE}/published.md")),
            "{rerun}: {published}"
        );
        let index = value(&world.prompt("standards-2"), "edition")
            .unwrap()
            .to_string();
        let index: Value = serde_json::from_slice(&fs::read(index).unwrap()).unwrap();
        let changed = if mode == "return-briefs" {
            "briefs"
        } else {
            "client-arrives"
        };
        assert_eq!(index["changed"], json!([changed]), "{mode}");
        assert_eq!(world.result(DATE)["outcome"], "published");
    }
}

#[test]
fn a_new_assignment_from_the_budget_is_reported_and_written_in_the_second_round() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-new-assignment", "default"]}));
    succeeded(&world.day(DATE));
    let tasks = world.tasks();
    for task in ["reporter-late-release-2", "writer-late-release-2"] {
        assert!(tasks.contains(&task.to_string()), "{tasks:?}");
    }
    assert!(
        value(&world.prompt("reporter-late-release-2"), "assignment")
            .unwrap()
            .ends_with("tasks/desk-finish-1/attempt-1/output/assignments/late-release.md")
    );
    assert!(value(&world.prompt("reporter-late-release-2"), "first reporting").is_none());
    let front = text(&world, &format!("editions/{DATE}/index.html"));
    assert!(
        front.contains(&format!("/stories/{DATE}-late-release/")),
        "{front}"
    );
    text(&world, &format!("stories/{DATE}-late-release/index.html"));
}

#[test]
fn the_makeup_promotes_a_brief_to_a_full_story_and_runs_a_story_as_a_brief() {
    let world = World::new();
    world.plan(json!({"desk-finish": "promote-brief"}));
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
    let front = text(&world, "index.html");
    let also_today = front.find("Also today").unwrap();
    let briefs = front.find("In brief").unwrap();
    assert!(also_today < briefs, "{front}");
    assert!(
        front[also_today..briefs].contains("Brief: cache-rules"),
        "{front}"
    );
    assert!(front[briefs..].contains(SECOND_TITLE), "{front}");
    text(&world, &format!("stories/{DATE}-cache-rules/index.html"));
    assert_eq!(
        world
            .public(&format!("stories/{DATE}-registration-delay/index.html"))
            .0,
        404
    );
    let feed = feed(&world);
    let promoted = feed["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| {
            story["url"]
                .as_str()
                .unwrap()
                .ends_with(&format!("/stories/{DATE}-cache-rules/"))
        })
        .unwrap();
    assert_eq!(promoted["place"], "story");
}

#[test]
fn a_brief_the_first_finish_commissions_is_written_with_the_others() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-new-brief", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world.tasks()[10..],
        names(&[
            "writer-briefs-2",
            "standards-2",
            "desk-finish-2",
            "copy-desk",
            "readers-editor"
        ])
    );
    let writer = world.prompt("writer-briefs-2");
    assert!(
        value(&writer, "brief (late-note)")
            .unwrap()
            .ends_with("tasks/desk-finish-1/attempt-1/output/briefs/late-note.md"),
        "{writer}"
    );
    assert!(
        value(&writer, "brief (cache-rules)")
            .unwrap()
            .ends_with("tasks/desk-conference-1/attempt-1/output/briefs/cache-rules.md"),
        "{writer}"
    );
    let index = value(&world.prompt("standards-2"), "edition")
        .unwrap()
        .to_string();
    let index: Value = serde_json::from_slice(&fs::read(index).unwrap()).unwrap();
    assert!(
        index["briefs"]["late-note"]["brief"]
            .as_str()
            .unwrap()
            .ends_with("desk-finish-1/attempt-1/output/briefs/late-note.md")
    );
    let front = text(&world, "index.html");
    assert!(front.contains("Brief: late-note"), "{front}");
    assert!(front.contains("Brief: cache-rules"), "{front}");
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn the_second_briefs_writer_starts_from_the_desks_revision() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["revise-brief", "default"]}));
    succeeded(&world.day(DATE));
    let writer = world.prompt("writer-briefs-2");
    assert!(
        value(&writer, "current brief (cache-rules)")
            .unwrap()
            .ends_with("tasks/desk-finish-1/attempt-1/output/articles/cache-rules/article.json"),
        "{writer}"
    );
    let rewritten: Value = serde_json::from_slice(&world.read(&format!(
        "days/{DATE}/tasks/writer-briefs-2/attempt-1/output/briefs/cache-rules/article.json"
    )))
    .unwrap();
    assert_eq!(rewritten["standfirst"], REVISED_STANDFIRST);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_held_story_returns_to_tomorrows_observer() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["hold-second", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(
        world
            .public(&format!("stories/{DATE}-registration-delay/index.html"))
            .0,
        404
    );
    let held = world
        .newsroom
        .join(format!("days/{DATE}/held/registration-delay"));
    assert!(held.join("budget-story.md").is_file());
    assert!(held.join("article.json").is_file());
    assert!(!held.join("reporting.md").exists());
    let sources = held_sources(&world, &held);
    world.plan(json!({}));
    succeeded(&world.day(NEXT));
    let observer = world.prompt("observer-1");
    assert!(
        value(&observer, "held stories")
            .unwrap()
            .ends_with(&format!("days/{DATE}/held")),
        "{observer}"
    );
    // The story returns with its sources, so its writer and standards can
    // still cite and check them.
    let writer: Vec<String> = serde_json::from_str(
        value(
            &world.prompt("writer-registration-delay-1"),
            "held source descriptors",
        )
        .unwrap(),
    )
    .unwrap();
    let index: Value = serde_json::from_slice(
        &fs::read(value(&world.prompt("standards-1"), "edition").unwrap()).unwrap(),
    )
    .unwrap();
    for source in &sources {
        assert!(writer.contains(source), "{source} is not in {writer:?}");
        assert!(
            index["stories"]["registration-delay"]["sources"]
                .as_array()
                .unwrap()
                .contains(&json!(source)),
            "{source} is not in {index}"
        );
    }
}

/// The descriptors a held story's `sources.json` lists, each a file named by
/// its path within the newsroom, as the absolute paths a prompt gives them.
fn held_sources(world: &World, held: &std::path::Path) -> Vec<String> {
    let sources: Vec<String> =
        serde_json::from_slice(&fs::read(held.join("sources.json")).unwrap()).unwrap();
    assert!(!sources.is_empty());
    sources
        .iter()
        .map(|source| {
            assert!(std::path::Path::new(source).is_relative(), "{source}");
            let path = world.newsroom.join(source);
            assert!(path.is_file(), "{source}");
            path.display().to_string()
        })
        .collect()
}

#[test]
fn a_held_assignment_written_from_the_budget_names_the_reporter_of_its_first_day() {
    let world = World::new();
    world.plan(
        json!({"desk-conference": "two-assignments", "desk-finish": ["hold-second", "default"]}),
    );
    succeeded(&world.day(DATE));
    let roles: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/held/registration-delay/roles.json")),
    )
    .unwrap();
    assert_eq!(
        roles,
        json!({"reporter": {"harness": "codex", "model": "gpt-6-astra"}, "writer": {"harness": "codex", "model": "gpt-6-astra"}})
    );
    world.plan(json!({}));
    let earlier_tasks = world.tasks().len();
    succeeded(&world.day(NEXT));
    assert!(
        !world.tasks()[earlier_tasks..]
            .iter()
            .any(|task| task.starts_with("reporter-registration-delay"))
    );
    let notebook: Value = serde_json::from_slice(&world.record_file(
        "main",
        &format!("editions/{NEXT}/registration-delay/notebook.json"),
    ))
    .unwrap();
    assert_eq!(notebook["roles"]["reporter"], roles["reporter"]);
}

#[test]
fn a_held_assignment_returns_with_its_reporting_and_sources() {
    let world = World::new();
    world.plan(json!({
        "desk-conference": "two-assignments",
        "desk-finish": ["hold-second", "default"]
    }));
    succeeded(&world.day(DATE));
    let held = world
        .newsroom
        .join(format!("days/{DATE}/held/registration-delay"));
    assert!(held.join("assignment.md").is_file());
    assert!(held.join("reporting.md").is_file());
    let sources = held_sources(&world, &held);
    world.plan(json!({"desk-conference": "two-assignments"}));
    succeeded(&world.day(NEXT));
    let writer: Vec<String> = serde_json::from_str(
        value(
            &world.prompt("writer-registration-delay-1"),
            "held source descriptors",
        )
        .unwrap(),
    )
    .unwrap();
    for source in &sources {
        assert!(writer.contains(source), "{source} is not in {writer:?}");
    }
}

#[test]
fn a_folded_story_is_neither_published_nor_held() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["fold-second", "default"]}));
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
    let front = text(&world, "index.html");
    assert!(front.contains(TITLE), "{front}");
    assert!(!front.contains(SECOND_TITLE), "{front}");
    text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(
        world
            .public(&format!("stories/{DATE}-registration-delay/index.html"))
            .0,
        404
    );
    let feed = feed(&world);
    assert!(
        feed["stories"].as_array().unwrap().iter().all(|story| {
            !story["url"]
                .as_str()
                .unwrap()
                .contains("registration-delay")
        }),
        "{feed}"
    );
    assert!(
        !world
            .newsroom
            .join(format!("days/{DATE}/held/registration-delay"))
            .exists()
    );
    world.plan(json!({}));
    succeeded(&world.day(NEXT));
    let observer = world.prompt("observer-1");
    assert!(value(&observer, "held stories").is_none(), "{observer}");
}

#[test]
fn held_work_passes_over_a_failed_day_until_a_day_publishes() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["hold-second", "default"]}));
    succeeded(&world.day(DATE));
    world.plan(json!({"desk-conference": ["no-stories", "no-stories"]}));
    assert_eq!(world.day(NEXT).status.code(), Some(3));
    assert_eq!(world.result(NEXT)["outcome"], "failed");
    let held = format!("days/{DATE}/held");
    for (date, expected) in [("2026-10-17", Some(&held)), ("2026-10-18", None)] {
        world.plan(json!({}));
        let launched = world.launches().len();
        succeeded(&world.day(date));
        let observer = world.launches()[launched..]
            .iter()
            .find(|launch| launch["task"] == "observer-1")
            .unwrap()["prompt"]
            .as_str()
            .unwrap()
            .to_string();
        match expected {
            Some(held) => assert!(
                value(&observer, "held stories")
                    .unwrap()
                    .ends_with(held.as_str()),
                "{date}: {observer}"
            ),
            None => assert!(value(&observer, "held stories").is_none(), "{date}"),
        }
    }
}

#[test]
fn the_desks_revised_article_is_the_one_published() {
    let world = World::new();
    world.plan(json!({"desk-finish": "revise-lead"}));
    succeeded(&world.day(DATE));
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert!(
        lead.contains("The desk sharpened the standfirst."),
        "{lead}"
    );
}

#[test]
fn a_revised_lead_is_read_again_and_published_with_the_closing_findings() {
    let world = World::new();
    world.plan(json!({"desk-finish": "revise-lead"}));
    succeeded(&world.day(DATE));
    assert!(
        world.tasks().contains(&"standards-closing".to_string()),
        "{:?}",
        world.tasks()
    );
    assert!(!world.tasks().contains(&"desk-make-up".to_string()));
    let index: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/tasks/standards-closing/edition.json")),
    )
    .unwrap();
    let prompt = world.prompt("standards-closing");
    assert!(value(&prompt, "edition").is_none(), "{prompt}");
    assert!(
        value(&prompt, "revisions")
            .unwrap()
            .ends_with(&format!("days/{DATE}/tasks/standards-closing/edition.json")),
        "{prompt}"
    );
    assert!(
        prompt.contains(
            "\n  The stories and briefs the finish revised after standards last read them"
        ),
        "{prompt}"
    );
    let read: Vec<&String> = index["stories"].as_object().unwrap().keys().collect();
    assert_eq!(read, ["client-arrives"], "{index}");
    assert!(index["briefs"].as_object().unwrap().is_empty(), "{index}");
    let entry = &index["stories"]["client-arrives"];
    let revised = fs::read_to_string(entry["article"].as_str().unwrap()).unwrap();
    assert!(revised.contains(REVISED_STANDFIRST), "{revised}");
    assert!(
        entry["findings"]
            .as_str()
            .unwrap()
            .ends_with("tasks/standards-1/attempt-1/output/findings/client-arrives.md"),
        "{entry}"
    );
    let closing = String::from_utf8(world.read(&format!(
        "days/{DATE}/tasks/standards-closing/attempt-1/output/findings/client-arrives.md"
    )))
    .unwrap();
    assert!(
        closing.starts_with("**What the records establish.**"),
        "{closing}"
    );
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/findings.md")
        ),
        closing.as_bytes()
    );
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert!(lead.contains(REVISED_STANDFIRST), "{lead}");
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn the_second_round_reads_again_what_the_first_finish_revised_while_returning_work() {
    let world = World::new();
    world.plan(json!({
        "desk-finish": ["revise-lead-return-writer", "default"],
        "standards": ["default", "changed-only"],
    }));
    succeeded(&world.day(DATE));
    let index: Value =
        serde_json::from_slice(&world.read(&format!("days/{DATE}/tasks/standards-2/edition.json")))
            .unwrap();
    assert_eq!(
        index["changed"],
        json!(["client-arrives", "registration-delay"]),
        "{index}"
    );
    let second = world.read(&format!(
        "days/{DATE}/tasks/standards-2/attempt-1/output/findings/client-arrives.md"
    ));
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/findings.md")
        ),
        second
    );
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert!(lead.contains(REVISED_STANDFIRST), "{lead}");
    assert!(!world.tasks().contains(&"standards-closing".to_string()));
}

#[test]
fn a_material_finding_reaches_the_page_only_through_a_revision_the_closing_check_reads() {
    let world = World::new();
    world.plan(json!({
        "standards": ["material", "default"],
        "desk-finish": ["default", "revise-all"],
    }));
    succeeded(&world.day(DATE));
    let repair = &world.prompts("desk-finish-1")[1];
    for slug in ["client-arrives", "registration-delay", "cache-rules"] {
        assert!(
            repair.contains(&format!(
                "makeup.json places \"{slug}\", whose findings list a material finding, without revising it; revise it so the closing check reads the repair, or hold it"
            )),
            "{repair}"
        );
    }
    let index: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/tasks/standards-closing/edition.json")),
    )
    .unwrap();
    assert!(index["stories"]["client-arrives"].is_object(), "{index}");
    assert!(index["briefs"]["cache-rules"].is_object(), "{index}");
    let closing = world.read(&format!(
        "days/{DATE}/tasks/standards-closing/attempt-1/output/findings/client-arrives.md"
    ));
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/findings.md")
        ),
        closing
    );
    let notebook = text(
        &world,
        &format!("stories/{DATE}-client-arrives/notebook/index.html"),
    );
    assert!(
        notebook.contains("Repaired before publication."),
        "{notebook}"
    );
    let lead = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert!(lead.contains(REVISED_STANDFIRST), "{lead}");
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_snapshot_line_with_a_material_finding_leaves_the_front_page() {
    let world = World::new();
    world.plan(json!({"standards": "material-snapshot"}));
    succeeded(&world.day(DATE));
    let front = text(&world, "index.html");
    assert!(front.contains("WeForge by the numbers"), "{front}");
    assert!(
        !front.contains("Three repositories, no releases yet."),
        "{front}"
    );
    assert!(
        world
            .target
            .show("main", &format!("editions/{DATE}/findings.md"))
            .is_none()
    );
    let notebook = text(&world, &format!("editions/{DATE}/notebook/index.html"));
    assert!(!notebook.contains("The snapshot"), "{notebook}");
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_correction_with_a_material_finding_waits_for_a_later_day_with_the_findings() {
    const THIRD: &str = "2026-10-17";
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "default"],
        "standards": ["default", "material-correction", "default"],
    }));
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    let story = format!("stories/{DATE}-client-arrives/index.html");
    let page = text(&world, &story);
    assert!(!page.contains(r#"<aside class="correction">"#), "{page}");
    let front = text(&world, &format!("editions/{NEXT}/index.html"));
    assert!(!front.contains("Corrections"), "{front}");
    assert!(!world.newsroom.join("corrections/resolved").exists());
    let held: Vec<_> = fs::read_dir(world.newsroom.join("corrections/held"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(
        fs::read(&held[0]).unwrap(),
        world.read(&format!(
            "days/{NEXT}/tasks/standards-1/attempt-1/output/findings/{DATE}-client-arrives.md"
        ))
    );
    assert_eq!(world.result(NEXT)["outcome"], "published");

    succeeded(&world.day(THIRD));
    let prompt = world.correction_prompt();
    assert_eq!(
        value(&prompt, "earlier findings").map(Path::new),
        Some(held[0].as_path()),
        "{prompt}"
    );
    let page = text(&world, &story);
    assert!(page.contains(r#"<aside class="correction">"#), "{page}");
    assert!(text(&world, &format!("editions/{THIRD}/index.html")).contains("Corrections"));
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/corrections/{THIRD}/findings.md")
        ),
        world.read(&format!(
            "days/{THIRD}/tasks/standards-1/attempt-1/output/findings/{DATE}-client-arrives.md"
        ))
    );
}

#[test]
fn a_lead_the_closing_check_holds_is_replaced_by_a_make_up_that_publishes_no_revision() {
    let world = World::new();
    world.plan(json!({"desk-finish": "revise-lead", "standards": ["default", "hold-revised"]}));
    succeeded(&world.day(DATE));
    assert!(world.tasks().contains(&"desk-make-up".to_string()));
    let prompt = world.prompt("desk-make-up");
    assert!(
        prompt.contains("File through the tools: make_up."),
        "{prompt}"
    );
    assert!(value(&prompt, "edition").is_none(), "{prompt}");
    assert!(value(&prompt, "revisions").is_some(), "{prompt}");
    assert!(
        world
            .newsroom
            .join(format!("days/{DATE}/held/client-arrives/article.json"))
            .is_file()
    );
    let held: Value = serde_json::from_slice(
        &world.read(&format!("days/{DATE}/held/client-arrives/article.json")),
    )
    .unwrap();
    assert_eq!(held["standfirst"], REVISED_STANDFIRST);
    let edition: Value = serde_json::from_slice(
        &world.record_file("main", &format!("editions/{DATE}/edition.json")),
    )
    .unwrap();
    assert_eq!(edition["lead"]["slug"], "registration-delay");
    assert!(world.public(&format!("/stories/{DATE}-client-arrives/")).0 == 404);
    let record = world.read(&format!(
        "publications/candidates/edition-{DATE}-make-up/edition.json"
    ));
    assert!(!record.is_empty());
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_make_up_that_revises_is_repaired() {
    let world = World::new();
    world.plan(json!({"desk-finish": "revise-lead", "standards": ["default", "hold-revised"], "desk-make-up": ["revise-lead", "default"]}));
    succeeded(&world.day(DATE));
    assert!(world.prompts("desk-make-up")[1].contains(
        "this finish makes up the edition only; the closing check read the text that will be published, so file no revision under articles/"));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_make_up_that_places_a_held_story_is_repaired() {
    let world = World::new();
    world.plan(json!({"desk-finish": "revise-lead", "standards": ["default", "hold-revised"], "desk-make-up": ["make-up-without-held", "default"]}));
    succeeded(&world.day(DATE));
    assert!(
        world.prompts("desk-make-up")[1].contains(
            "makeup.json places \"client-arrives\", which the closing check held; hold it"
        )
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

/// The sealed edition of the day's make-up, as the record holds it.
fn edition_json(world: &World) -> Value {
    serde_json::from_slice(&world.record_file("main", &format!("editions/{DATE}/edition.json")))
        .unwrap()
}

#[test]
fn the_make_up_after_the_closing_check_keeps_the_place_or_holds_its_piece() {
    // The closing check holds the long view the finish revised.
    let closing_holds_the_long_view = |make_up: Value| {
        let world = World::new();
        world.plan(json!({
            "desk-finish": "revise-long-view",
            "standards": ["default", "hold-revised"],
            "desk-make-up": make_up,
        }));
        succeeded(&world.day(DATE));
        assert_eq!(world.result(DATE)["outcome"], "published");
        world
    };
    // Held, the place stays empty.
    let world = closing_holds_the_long_view(json!("default"));
    let edition = edition_json(&world);
    assert!(edition.get("long_view").is_none(), "{edition}");
    assert!(
        world
            .newsroom
            .join(format!("days/{DATE}/held/{LONG_VIEW}"))
            .is_dir()
    );
    assert_eq!(world.prompts("desk-make-up").len(), 1);
    // Run in brief, it is refused by the tool and at acceptance, and the
    // repair holds it.
    let world = closing_holds_the_long_view(json!(["long-view-brief", "default"]));
    let refused = format!(
        "makeup.json leaves the long view's place empty while \"{LONG_VIEW}\" is neither held nor the lead; place a long view or hold it"
    );
    let call = world
        .tool_calls("desk-make-up")
        .into_iter()
        .find(|call| call["tool"] == "make_up")
        .unwrap();
    assert_eq!(call["is_error"], true);
    assert!(call["text"].as_str().unwrap().contains(&refused), "{call}");
    let prompts = world.prompts("desk-make-up");
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains(&refused), "{}", prompts[1]);
    assert!(edition_json(&world).get("long_view").is_none());
    // Another full story may take the place.
    let world = closing_holds_the_long_view(json!("move-into-place"));
    assert_eq!(world.prompts("desk-make-up").len(), 1);
    assert_eq!(
        edition_json(&world)["long_view"]["slug"],
        "registration-delay"
    );
    let front = text(&world, "index.html");
    assert!(
        front.contains(&format!(
            r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/{DATE}-registration-delay/">"#
        )),
        "{front}"
    );
}

#[test]
fn an_empty_place_stays_empty_through_the_make_up() {
    let world = World::new();
    // The finish holds the long view and revises the lead; the closing
    // check holds the lead.
    world.plan(json!({
        "desk-finish": "hold-long-view-revise-lead",
        "standards": ["default", "hold-revised"],
    }));
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert_eq!(world.prompts("desk-finish-1").len(), 1);
    assert_eq!(world.prompts("desk-make-up").len(), 1);
    let edition = edition_json(&world);
    assert_eq!(edition["lead"]["slug"], "registration-delay");
    assert!(edition.get("long_view").is_none(), "{edition}");
    for held in ["client-arrives", LONG_VIEW] {
        assert!(
            world
                .newsroom
                .join(format!("days/{DATE}/held/{held}"))
                .is_dir(),
            "{held}"
        );
    }
}

#[test]
fn a_desk_that_files_a_talker_is_refused_and_repaired() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["talker", "default"]}));
    succeeded(&world.day(DATE));
    let refused = world
        .tool_calls("desk-finish-1")
        .into_iter()
        .find(|call| call["tool"] == "make_up")
        .unwrap();
    assert_eq!(refused["is_error"], true);
    assert_eq!(
        refused["text"],
        "makeup.json places \"registration-delay\" as the talker; the front page has no talker's place, so place it as the long view, among the stories or in brief"
    );
    assert_eq!(world.prompts("desk-finish-1").len(), 2);
    let makeup: Value = serde_json::from_slice(&world.read(&format!(
        "days/{DATE}/tasks/desk-finish-1/attempt-2/output/makeup.json"
    )))
    .unwrap();
    assert!(makeup.get("talker").is_none(), "{makeup}");
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert!(edition_json(&world)["talker"].is_null());
}

#[test]
fn a_second_day_carries_yesterdays_memo_and_the_last_edition() {
    let world = World::new();
    succeeded(&world.day(DATE));
    assert!(
        value(&world.prompt("observer-1"), "last edition").is_none(),
        "the first day has no last edition"
    );
    assert!(
        world
            .prompt("observer-1")
            .contains("# Yesterday's memo\n\nNone.\n")
    );
    let pages = [
        format!("stories/{DATE}-client-arrives/index.html"),
        format!("stories/{DATE}-registration-delay/index.html"),
    ];
    let before: Vec<_> = pages.iter().map(|page| world.public(page)).collect();
    let launched = world.launches().len();
    succeeded(&world.day(NEXT));
    for launch in &world.launches()[launched..] {
        let prompt = launch["prompt"].as_str().unwrap();
        assert!(
            prompt.contains(&format!("# Yesterday's memo\n\n{MEMO}")),
            "{}",
            launch["task"]
        );
    }
    assert!(
        value(&world.prompt("observer-1"), "last edition")
            .unwrap()
            .ends_with(&format!("release/editions/{DATE}/index.html"))
    );
    let feed = feed(&world);
    assert_eq!(feed["editions"][0]["date"], NEXT);
    assert_eq!(feed["editions"][1]["date"], DATE);
    assert_eq!(feed["editions"].as_array().unwrap().len(), 2);
    let after: Vec<_> = pages.iter().map(|page| world.public(page)).collect();
    assert_eq!(before, after);
    assert_eq!(world.result(NEXT)["outcome"], "published");
    assert_eq!(
        world.statistics_dates(),
        [DATE.to_string(), NEXT.to_string()]
    );
}

#[test]
fn a_corrected_story_publishes_with_the_edition_and_its_notice_runs_on_the_front_page() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    let launched = world.launches().len();
    succeeded(&world.day(NEXT));
    let tasks = world.tasks()[launched..].to_vec();
    assert!(tasks[0].starts_with("correction-"), "{tasks:?}");
    assert_eq!(tasks[1], "observer-1");
    let prompt = world.correction_prompt();
    assert!(
        value(&prompt, "published article").is_some()
            && value(&prompt, "correction notice").is_some()
    );
    let corrected = text(&world, &format!("stories/{DATE}-client-arrives/index.html"));
    assert!(
        corrected.contains(r#"<aside class="correction">"#),
        "{corrected}"
    );
    let front = text(&world, &format!("editions/{NEXT}/index.html"));
    assert!(front.contains("Corrections"), "{front}");
    assert!(
        front.contains(&format!("/stories/{DATE}-client-arrives/")),
        "{front}"
    );
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let story = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == format!("{DATE}-client-arrives"))
        .unwrap();
    assert_eq!(story["versions"].as_array().unwrap().len(), 2);
    assert_eq!(story["versions"][1]["kind"], "correction");
    let index: Value =
        serde_json::from_slice(&world.read(&format!("days/{NEXT}/tasks/standards-1/edition.json")))
            .unwrap();
    let entry = index["corrections"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(entry["story"], format!("{DATE}-client-arrives"));
    assert_eq!(
        entry["findings"],
        format!("findings/{DATE}-client-arrives.md")
    );
    assert!(
        world
            .newsroom
            .join(format!(
                "days/{NEXT}/tasks/standards-1/attempt-1/output/findings/{DATE}-client-arrives.md"
            ))
            .is_file()
    );
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/corrections/{NEXT}/findings.md")
        ),
        world.read(&format!(
            "days/{NEXT}/tasks/standards-1/attempt-1/output/findings/{DATE}-client-arrives.md"
        ))
    );
}

#[test]
fn a_completed_day_is_reported_complete_without_running_again() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let launched = world.tasks().len();
    let releases = world.releases();
    succeeded(&world.day(DATE));
    assert_eq!(world.tasks().len(), launched);
    assert_eq!(world.releases(), releases);
}

#[test]
fn a_closed_day_reports_its_outcome_without_rad_or_a_harness() {
    let world = World::new();
    world.plan(json!({"observer": ["crash", "crash"]}));
    assert_eq!(world.day(DATE).status.code(), Some(3));
    world.plan(json!({}));
    succeeded(&world.day(NEXT));
    for name in ["rad", "claude", "codex"] {
        fs::remove_file(world.bin.join(name)).unwrap();
    }
    let failed = world.day(DATE);
    assert_eq!(failed.status.code(), Some(3), "{}", stderr(&failed));
    succeeded(&world.day(NEXT));
}

#[test]
fn a_day_at_or_before_the_latest_closed_day_is_refused() {
    let world = World::new();
    succeeded(&world.day(NEXT));
    let launched = world.tasks().len();
    let front = world.public("index.html");
    let refused = world.day(DATE);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains(&format!("day {DATE} comes at or before day {NEXT}")),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.tasks().len(), launched);
    assert!(world.record()["day"].is_null());
    assert!(!world.newsroom.join(format!("days/{DATE}")).exists());
    assert_eq!(world.public("index.html"), front);
    // The closed day itself still reports its outcome.
    succeeded(&world.day(NEXT));
    assert_eq!(world.tasks().len(), launched);
}

#[test]
fn another_day_waits_for_an_unfinished_one() {
    let world = World::new();
    world.target.refuse_push(true);
    let first = world.day(DATE);
    assert_eq!(first.status.code(), Some(1), "{}", stderr(&first));
    assert!(!world.tasks().contains(&"readers-editor".to_string()));
    let second = world.day(NEXT);
    assert_eq!(second.status.code(), Some(2));
    assert!(
        stderr(&second).contains(&format!("day {DATE} is unfinished")),
        "{}",
        stderr(&second)
    );
    world.target.refuse_push(false);
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_conference_without_a_story_or_a_long_view_or_with_a_bad_slug_is_repaired() {
    for (mode, problem) in [
        ("no-stories", "Problem: the edition needs a story to lead"),
        (
            "no-long-view",
            "Problem: the edition needs a long view; commission it in long-view/\nRule: The edition has a long view: long-view/ holds its commission.",
        ),
        ("bad-slug", "assignments/Bad Slug.md"),
    ] {
        let world = World::new();
        world.plan(json!({"desk-conference": [mode, "default"]}));
        succeeded(&world.day(DATE));
        let prompts = world.prompts("desk-conference-1");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(!prompts[0].contains("Problem:"));
        assert!(prompts[1].contains("Problem: "), "{mode}");
        assert!(prompts[1].contains(problem), "{mode}: {}", prompts[1]);
        assert_eq!(world.result(DATE)["outcome"], "published", "{mode}");
    }
}

#[test]
fn a_makeup_that_misplaces_a_story_is_repaired_and_a_second_round_may_not_return() {
    for mode in ["no-lead", "twice-placed", "unplaced"] {
        let world = World::new();
        world.plan(json!({"desk-finish": [mode, "default"]}));
        succeeded(&world.day(DATE));
        let prompts = world.prompts("desk-finish-1");
        assert_eq!(prompts.len(), 2, "{mode}");
        assert!(
            prompts[1].contains("Problem: ") && prompts[1].contains("makeup.json"),
            "{mode}: {}",
            prompts[1]
        );
        assert_eq!(world.result(DATE)["outcome"], "published", "{mode}");
    }
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-reporter", "returns-again", "default"]}));
    succeeded(&world.day(DATE));
    let prompts = world.prompts("desk-finish-2");
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Problem: the second finish makes up the edition"),
        "{}",
        prompts[1]
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

/// Where `task` was launched among the day's tasks.
fn launched_at(tasks: &[String], task: &str) -> usize {
    tasks
        .iter()
        .position(|launched| launched == task)
        .unwrap_or_else(|| panic!("{task} was never launched: {tasks:?}"))
}

#[test]
fn a_commissioned_long_view_is_reported_and_written_and_reaches_the_finish() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let tasks = world.tasks();
    let reporter = format!("reporter-{LONG_VIEW}-1");
    let writer = format!("writer-{LONG_VIEW}-1");
    // The long view is reported after every assignment and written after
    // every assigned story, before the stories written from the budget.
    for (before, after) in [
        ("reporter-client-arrives-1", reporter.as_str()),
        (reporter.as_str(), "writer-client-arrives-1"),
        ("writer-client-arrives-1", writer.as_str()),
        (writer.as_str(), "writer-registration-delay-1"),
    ] {
        assert!(
            launched_at(&tasks, before) < launched_at(&tasks, after),
            "{before} before {after}: {tasks:?}"
        );
    }
    let commission = format!("long-view/{LONG_VIEW}.md");
    for task in [&reporter, &writer] {
        let prompt = world.prompt(task);
        assert!(
            value(&prompt, "long view commission")
                .unwrap()
                .ends_with(&commission),
            "{prompt}"
        );
        assert_eq!(value(&prompt, "assignment"), None, "{prompt}");
    }
    assert!(value(&world.prompt("reporter-client-arrives-1"), "assignment").is_some());
    let note = value(
        &world.prompt("desk-finish-1"),
        &format!("writer's note ({LONG_VIEW})"),
    )
    .unwrap()
    .to_string();
    assert!(
        note.ends_with(&format!("tasks/{writer}/attempt-1/output/writing.md")),
        "{note}"
    );
    let index: Value = serde_json::from_slice(
        &fs::read(value(&world.prompt("standards-1"), "edition").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        index["stories"][LONG_VIEW]["long_view"]
            .as_str()
            .unwrap()
            .ends_with(&commission),
        "{index}"
    );
    assert_eq!(index["stories"][LONG_VIEW]["assignment"], Value::Null);
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn the_first_finish_can_return_the_long_view_to_reporting() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["return-long-view-reporter", "default"]}));
    succeeded(&world.day(DATE));
    let tasks = world.tasks();
    let first = launched_at(&tasks, "desk-finish-1");
    for task in [
        format!("reporter-{LONG_VIEW}-2"),
        format!("writer-{LONG_VIEW}-2"),
        "standards-2".into(),
        "desk-finish-2".into(),
    ] {
        assert!(launched_at(&tasks, &task) > first, "{task}: {tasks:?}");
    }
    assert!(
        value(
            &world.prompt(&format!("reporter-{LONG_VIEW}-2")),
            "long view commission"
        )
        .is_some()
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

#[test]
fn a_held_long_view_keeps_its_commission_and_reporting_for_the_next_day() {
    let world = World::new();
    world.plan(json!({"desk-finish": ["hold-long-view", "default"]}));
    succeeded(&world.day(DATE));
    let held = world.newsroom.join(format!("days/{DATE}/held/{LONG_VIEW}"));
    assert!(held.join("long-view.md").is_file());
    assert!(!held.join("assignment.md").exists());
    assert!(held.join("reporting.md").is_file());
    assert!(held.join("article.json").is_file());
    held_sources(&world, &held);
    world.plan(json!({}));
    succeeded(&world.day(NEXT));
    for task in ["observer-1", "desk-conference-1"] {
        assert!(
            value(&world.prompt(task), "held stories")
                .unwrap()
                .ends_with(&format!("days/{DATE}/held")),
            "{task}"
        );
    }
}

#[test]
fn a_long_view_placed_by_the_desk_is_sealed_and_recorded() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let sealed: Value = serde_json::from_slice(&world.read(&format!(
        "publications/candidates/edition-{DATE}/edition.json"
    )))
    .unwrap();
    assert_eq!(sealed["long_view"]["slug"], LONG_VIEW, "{sealed}");
    assert!(sealed.get("talker").is_some_and(Value::is_null), "{sealed}");
    let edition: Value = serde_json::from_slice(
        &world.record_file("main", &format!("editions/{DATE}/edition.json")),
    )
    .unwrap();
    assert_eq!(
        edition["long_view"],
        json!({"story": format!("{DATE}-{LONG_VIEW}"), "slug": LONG_VIEW})
    );
    assert_eq!(edition["talker"], Value::Null);
    assert!(
        !world
            .record_file("main", &format!("editions/{DATE}/{LONG_VIEW}/article.json"))
            .is_empty()
    );
    assert_eq!(
        world
            .public(&format!("stories/{DATE}-{LONG_VIEW}/index.html"))
            .0,
        200
    );
    assert_eq!(world.result(DATE)["outcome"], "published");
}

/// A file of the newsroom, as text.
fn newsroom_text(world: &World, relative: &str) -> String {
    fs::read_to_string(world.newsroom.join(relative))
        .unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// The feed's entries for the stories of `date`.
fn feed_entries(world: &World, date: &str) -> Vec<Value> {
    feed(world)["stories"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["edition"] == date)
        .cloned()
        .collect()
}

#[test]
fn a_day_with_a_long_view_publishes_it_and_the_next_day_reads_it_back() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let (status, front) = world.public("index.html");
    assert_eq!(status, 200);
    let front = String::from_utf8(front).unwrap();
    assert!(
        front.contains(&format!(
            r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/{DATE}-{LONG_VIEW}/">"#
        )),
        "{front}"
    );
    assert!(!front.contains(r#"class="talker""#), "{front}");
    let long_view = feed_entries(&world, DATE)
        .into_iter()
        .find(|entry| entry["place"] == "long-view")
        .unwrap();
    assert!(
        long_view["url"]
            .as_str()
            .unwrap()
            .ends_with(&format!("/stories/{DATE}-{LONG_VIEW}/"))
    );

    succeeded(&world.day(NEXT));
    assert_eq!(world.result(NEXT)["outcome"], "published");
    let published = newsroom_text(&world, &format!("days/{NEXT}/published.md"));
    assert!(
        published.contains(&format!(
            "## {DATE}-{LONG_VIEW}\n\nThe long view of October 15, 2026: "
        )),
        "{published}"
    );
    assert!(
        published.contains(&format!(
            "## {DATE}-client-arrives\n\nThe lead of October 15, 2026: "
        )),
        "{published}"
    );
    let reading = newsroom_text(&world, &format!("days/{NEXT}/world.md"));
    assert!(
        reading.contains(&format!("{WORLD_URL}\n\nRead on October 15, 2026.\n")),
        "{reading}"
    );
    assert!(
        reading.contains("- October 15, 2026: Reports this week describe agents registering with services without a person present. It raises a question about first users for client-arrives."),
        "{reading}"
    );
    // Day two's observer follows day one's long view as a published story.
    let budget: Value = serde_json::from_slice(&world.read(&format!(
        "days/{NEXT}/tasks/observer-1/attempt-1/output/budget.json"
    )))
    .unwrap();
    assert!(
        budget["long_view"][0]["span"]["earlier"]
            .as_array()
            .unwrap()
            .contains(&json!(format!("{DATE}-{LONG_VIEW}"))),
        "{budget}"
    );
}
