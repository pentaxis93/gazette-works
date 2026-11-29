mod support;

use gazette::paper::export::PublicEdition;
use gazette::paper::{Paper, Tree};
use gazette::publish::{Intent, Receipt};
use serde_json::{Value, json};
use std::fs;
use std::process::Output;
use support::{World, save_record, stderr, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";
const THIRD: &str = "2026-10-17";
const IMPORT: &str = "Import the editions of 2026-10-15 to 2026-10-16 as published";

fn import(world: &World) -> Output {
    world.gazette(&["import", "--config", world.config.to_str().unwrap()])
}

fn cutover(world: &World) {
    fs::remove_dir_all(&world.record).unwrap();
    world.target.reset_record();
}

fn two_days() -> World {
    let world = World::new();
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    world
}

#[test]
fn the_import_creates_the_clone_commits_the_delivered_editions_and_registers_the_paper() {
    let world = two_days();
    let receipt: Value =
        serde_json::from_slice(&world.read(world.record()["last_receipt"].as_str().unwrap()))
            .unwrap();
    let release = world.newsroom.join(format!(
        "publications/{}/release",
        receipt["action"].as_str().unwrap()
    ));
    let manifest: Value =
        serde_json::from_slice(&fs::read(release.join("release.json")).unwrap()).unwrap();
    let files: Vec<_> = manifest["files"]
        .as_object()
        .unwrap()
        .keys()
        .chain(std::iter::once(&"release.json".to_string()))
        .map(|path| (path.clone(), fs::read(release.join(path)).unwrap()))
        .collect();
    let index = world.public("index.html").1;
    cutover(&world);
    let output = import(&world);
    succeeded(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.lines().any(|line| line.starts_with("main ")),
        "{stdout}"
    );
    assert!(
        stdout.lines().any(|line| line.starts_with("pages ")),
        "{stdout}"
    );
    assert!(stdout.contains("rad:zFakeGazetteRecord"));
    assert_eq!(world.main_log(), [IMPORT]);
    assert_eq!(
        world.target.log("pages"),
        ["Release the import of the editions of 2026-10-15 to 2026-10-16"]
    );
    assert_eq!(world.target.commits("main").len(), 1);
    assert_eq!(world.target.commits("pages").len(), 1);
    let main = &world.target.commits("main")[0];
    let pages = &world.target.commits("pages")[0];
    assert!(world.verify_commit(main));
    assert!(world.verify_commit(pages));
    let readme = String::from_utf8(world.record_file(main, "README.md")).unwrap();
    assert!(readme.contains("2026-10-16 were published before this record"));
    assert!(
        readme.contains(&format!("The site at {} is built", world.target.url())),
        "{readme}"
    );
    for placeholder in ["<public base url>", "<last imported date>"] {
        assert!(!readme.contains(placeholder), "{readme}");
    }
    for date in [DATE, NEXT] {
        let edition: PublicEdition = serde_json::from_slice(
            &world.record_file(main, &format!("editions/{date}/edition.json")),
        )
        .unwrap();
        assert!(edition.imported);
    }
    assert_eq!(
        world.record_file(main, &format!("editions/{NEXT}/memo.md")),
        gazette_fakes::harness::MEMO.as_bytes()
    );
    assert!(world.target.show(main, "statistics/codebook.md").is_some());
    assert_eq!(world.record_file(pages, "index.html"), index);
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let record = paper.files(main).unwrap();
    assert!(record.keys().all(|path| {
        ![
            "notebook.json",
            "findings.md",
            "interview.json",
            "marks.json",
            "copy-desk.md",
        ]
        .iter()
        .any(|name| path.ends_with(name))
    }));
    for schema in ["source", "interview", "notebook", "marks"] {
        assert!(record.contains_key(&format!("schemas/{schema}.schema.json")));
    }
    assert_eq!(
        paper.files(pages).unwrap(),
        files.into_iter().collect::<Tree>()
    );
    let calls: Vec<Value> = fs::read_to_string(world.state.join("rad.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(calls.iter().any(|call| {
        let words = call["words"].as_array().unwrap();
        words.first() == Some(&json!("init"))
            && words
                .windows(2)
                .any(|pair| pair == [json!("--name"), json!("gazette")])
            && words
                .windows(2)
                .any(|pair| pair == [json!("--default-branch"), json!("main")])
            && words.contains(&json!("--public"))
    }));
    assert!(calls.iter().any(|call| {
        let words = call["words"].as_array().unwrap();
        words.starts_with(&[json!("id"), json!("update")]) && words.contains(&json!("--payload"))
    }));
    let receipt: Receipt =
        serde_json::from_slice(&world.read(world.record()["last_receipt"].as_str().unwrap()))
            .unwrap();
    assert_eq!(&receipt.main_commit, main);
    assert_eq!(receipt.pages_commit.as_ref(), Some(pages));
    let intent: Intent = serde_json::from_slice(&world.read(receipt.intent.as_str())).unwrap();
    assert_eq!(intent.steps.main.as_ref(), Some(main));
    assert_eq!(&intent.steps.pages.unwrap().commit, pages);
    assert_eq!(
        intent.steps.pushed.into_iter().collect::<Vec<_>>(),
        ["main", "pages"]
    );
}

#[test]
fn an_import_of_one_edition_names_the_edition_in_both_subjects() {
    let world = World::new();
    succeeded(&world.day(DATE));
    cutover(&world);
    succeeded(&import(&world));
    assert_eq!(
        world.main_log(),
        ["Import the edition of 2026-10-15 as published"]
    );
    assert_eq!(
        world.target.log("pages"),
        ["Release the import of the edition of 2026-10-15"]
    );
}

#[test]
fn memos_kept_only_in_a_private_craft_are_not_imported() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["missing-memo", "missing-memo"]}));
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["memo"], false);
    let memos = world.newsroom.join("craft/memos");
    fs::create_dir_all(&memos).unwrap();
    fs::write(
        memos.join(format!("{DATE}.md")),
        "A hypothetical memo kept only in a private craft.\n",
    )
    .unwrap();
    cutover(&world);
    succeeded(&import(&world));
    assert_eq!(
        world.main_log(),
        ["Import the edition of 2026-10-15 as published"]
    );
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let record = paper.files("main").unwrap();
    assert!(
        record
            .keys()
            .any(|path| path.starts_with(&format!("editions/{DATE}/"))),
        "{:?}",
        record.keys().collect::<Vec<_>>()
    );
    assert!(!record.contains_key(&format!("editions/{DATE}/memo.md")));
}

const FOUNDING: &str = "Found the record of the paper";
const IMPORTED_PARAGRAPH: &str = "were published before this record existed";

fn rad_calls(world: &World) -> Vec<Vec<Value>> {
    fs::read_to_string(world.state.join("rad.jsonl"))
        .unwrap()
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["words"]
                .as_array()
                .unwrap()
                .clone()
        })
        .collect()
}

fn init_words(world: &World) -> Vec<Value> {
    rad_calls(world)
        .into_iter()
        .find(|words| words.first() == Some(&json!("init")))
        .expect("the import registered the repository")
}

#[test]
fn the_import_founds_an_empty_record_for_a_newsroom_that_published_nothing() {
    let world = World::new();
    cutover(&world);
    let output = import(&world);
    succeeded(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.lines().any(|line| line.starts_with("main ")),
        "{stdout}"
    );
    assert_eq!(world.main_log(), [FOUNDING]);
    let main = world.target.commits("main")[0].clone();
    assert!(world.verify_commit(&main));
    assert!(world.target.commits("pages").is_empty());
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let founded = paper.files(&main).unwrap();
    assert!(
        founded.keys().all(|path| path == "README.md"
            || path.starts_with("statistics/")
            || path.starts_with("schemas/")),
        "{:?}",
        founded.keys().collect::<Vec<_>>()
    );
    assert!(founded.contains_key("statistics/codebook.md"));
    for schema in ["source", "interview", "notebook", "marks"] {
        assert!(founded.contains_key(&format!("schemas/{schema}.schema.json")));
    }
    let readme = String::from_utf8(founded["README.md"].clone()).unwrap();
    assert!(!readme.contains(IMPORTED_PARAGRAPH), "{readme}");
    assert!(
        readme.contains(&format!("The site at {} is built", world.target.url())),
        "{readme}"
    );
    assert!(
        !readme.contains("<public base url>") && !readme.contains("<last imported date>"),
        "{readme}"
    );
    let init = init_words(&world);
    assert!(init.contains(&json!("--public")), "{init:?}");
    assert!(!init.contains(&json!("--private")), "{init:?}");
    assert!(
        rad_calls(&world)
            .iter()
            .any(|words| words.starts_with(&[json!("id"), json!("update")]))
    );
    assert_eq!(world.record()["last_receipt"], Value::Null);

    let rerun = import(&world);
    succeeded(&rerun);
    assert!(
        String::from_utf8_lossy(&rerun.stdout).contains("the record of the paper exists"),
        "{}",
        String::from_utf8_lossy(&rerun.stdout)
    );
    assert_eq!(world.target.commits("main"), std::slice::from_ref(&main));
    assert_eq!(init_calls(&world), 1);

    succeeded(&world.day(DATE));
    assert_eq!(
        world.main_log(),
        [
            "Memo on the edition of 2026-10-15",
            "Edition of 2026-10-15",
            FOUNDING
        ]
    );
    assert_eq!(world.target.commits("pages").len(), 2);
    let edition = &world.target.commits("main")[1];
    assert_eq!(
        world.record_file(edition, "README.md"),
        founded["README.md"]
    );
}

#[test]
fn every_edition_commit_writes_the_readme_and_a_memo_leaves_it() {
    let world = World::new();
    succeeded(&world.day(DATE));
    assert_eq!(
        world.main_log(),
        ["Memo on the edition of 2026-10-15", "Edition of 2026-10-15"]
    );
    let commits = world.target.commits("main");
    let readme = String::from_utf8(world.record_file(&commits[1], "README.md")).unwrap();
    assert_eq!(
        readme,
        gazette::paper::export::readme(&world.target.url(), None)
    );
    assert_eq!(
        world.record_file(&commits[0], "README.md"),
        readme.as_bytes()
    );
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let tree = paper.files(&commits[1]).unwrap();
    for schema in ["source", "interview", "notebook", "marks"] {
        assert!(tree.contains_key(&format!("schemas/{schema}.schema.json")));
    }
}

#[test]
fn a_rerun_after_a_founding_refuses_a_record_path_that_moved() {
    let world = World::new();
    cutover(&world);
    succeeded(&import(&world));
    let elsewhere = world.root().join("elsewhere");
    world.write_config(&world.config_text().replace(
        &format!("path = \"{}\"", world.record.display()),
        &format!("path = \"{}\"", elsewhere.display()),
    ));
    let output = import(&world);
    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(
        message.contains(&world.record.display().to_string())
            && message.contains(&elsewhere.display().to_string()),
        "{message}"
    );
    assert!(!message.contains("exists"), "{message}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("exists"));
    assert_eq!(world.target.commits("main").len(), 1);
    assert!(!elsewhere.exists());
}

#[test]
fn a_trial_founds_its_record_privately() {
    let world = World::new();
    world.write_config_with(true);
    cutover(&world);
    succeeded(&import(&world));
    assert_eq!(world.main_log(), [FOUNDING]);
    let init = init_words(&world);
    assert!(init.contains(&json!("--private")), "{init:?}");
    assert!(!init.contains(&json!("--public")), "{init:?}");
}

#[test]
fn a_rerun_after_a_completed_import_and_a_later_edition_reports_the_record() {
    let world = two_days();
    cutover(&world);
    succeeded(&import(&world));
    succeeded(&world.day(THIRD));
    let main = world.target.commits("main");
    let pages = world.target.commits("pages");
    let rerun = import(&world);
    succeeded(&rerun);
    let stdout = String::from_utf8_lossy(&rerun.stdout);
    assert!(
        stdout.contains("the record of the paper exists"),
        "{stdout}"
    );
    assert_eq!(world.target.commits("main"), main);
    assert_eq!(world.target.commits("pages"), pages);
    assert_eq!(init_calls(&world), 1);
}

#[test]
fn the_import_refuses_a_clone_that_exists_and_coverage_without_a_receipt() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let output = import(&world);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("is not empty; the import creates the clone"),
        "{}",
        stderr(&output)
    );
    assert_eq!(world.target.commits("pages").len(), 2);
    cutover(&world);
    save_record(&world, |record| record["last_receipt"] = Value::Null);
    let output = import(&world);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("no delivery receipt"),
        "{}",
        stderr(&output)
    );
    assert!(!world.record.exists());
}

fn receipt_before_the_record(world: &World) {
    let path = world.record()["last_receipt"].as_str().unwrap().to_string();
    let mut receipt: Value = serde_json::from_slice(&world.read(&path)).unwrap();
    let release = world.newsroom.join(format!(
        "publications/{}/release",
        receipt["action"].as_str().unwrap()
    ));
    let manifest_path = release.join("release.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest.as_object_mut().unwrap().remove("size_bytes");
    for name in ["404.html", "_headers", "_redirects"] {
        manifest["files"].as_object_mut().unwrap().remove(name);
        fs::remove_file(release.join(name)).unwrap();
    }
    let page = format!("stories/{DATE}-client-arrives/index.html");
    let html = fs::read_to_string(release.join(&page)).unwrap().replace(
        &gazette::look::head_links().into_string(),
        r#"<link rel="stylesheet" href="/site-before-record.css">"#,
    );
    fs::write(release.join(&page), &html).unwrap();
    manifest["files"][&page] = json!(gazette::json::sha256_hex(html.as_bytes()));
    fs::write(
        release.join("site-before-record.css"),
        "body { color: black; }\n",
    )
    .unwrap();
    manifest["files"]["site-before-record.css"] =
        json!(gazette::json::sha256_hex(b"body { color: black; }\n"));
    let bytes = gazette::json::to_bytes(&manifest);
    fs::write(manifest_path, &bytes).unwrap();
    receipt["manifest_sha256"] = json!(gazette::json::sha256_hex(&bytes));
    let intent = receipt["intent"].as_str().unwrap().to_string();
    receipt["intent"] =
        json!({"ref": intent, "sha256": gazette::json::sha256_hex(&world.read(&intent))});
    for field in ["kind", "main_commit", "pages_commit"] {
        receipt.as_object_mut().unwrap().remove(field);
    }
    fs::write(world.newsroom.join(path), gazette::json::to_bytes(&receipt)).unwrap();
}

#[test]
fn the_next_edition_after_the_import_builds_on_the_imported_pages() {
    let world = two_days();
    receipt_before_the_record(&world);
    cutover(&world);
    succeeded(&import(&world));
    let imported = world.target.commits("main")[0].clone();
    let receipt: Receipt =
        serde_json::from_slice(&world.read(world.record()["last_receipt"].as_str().unwrap()))
            .unwrap();
    assert_eq!(receipt.main_commit, imported);
    assert_eq!(
        receipt.pages_commit,
        Some(world.target.commits("pages")[0].clone())
    );
    let pages = &world.target.commits("pages")[0];
    for name in ["404.html", "_headers", "_redirects"] {
        assert!(world.target.show(pages, name).is_none());
    }
    let manifest: Value =
        serde_json::from_slice(&world.record_file(pages, "release.json")).unwrap();
    assert!(manifest.get("size_bytes").is_none());
    let size: usize = manifest["files"]
        .as_object()
        .unwrap()
        .keys()
        .map(|path| world.record_file(pages, path).len())
        .sum();
    assert!(
        world
            .message(pages)
            .contains(&format!("Size: {size} bytes"))
    );
    succeeded(&world.day(THIRD));
    assert_eq!(
        world.main_log(),
        [
            "Memo on the edition of 2026-10-17",
            "Edition of 2026-10-17",
            IMPORT
        ]
    );
    assert_eq!(world.target.commits("pages").len(), 3);
    let edition = &world.target.commits("main")[1];
    let readme = world.record_file(edition, "README.md");
    assert_eq!(readme, world.record_file(&imported, "README.md"));
    assert!(
        String::from_utf8(readme)
            .unwrap()
            .contains(&format!("{NEXT} {IMPORTED_PARAGRAPH}")),
    );
    let (status, page) = world.public(&format!("stories/{DATE}-client-arrives/index.html"));
    assert_eq!(status, 200);
    let html = String::from_utf8(page).unwrap();
    assert!(html.contains(&gazette::look::head_links().into_string()));
    assert!(!html.contains("site-before-record.css"));
    assert!(
        world
            .target
            .show("pages", "site-before-record.css")
            .is_none()
    );
    for name in ["404.html", "_headers", "_redirects"] {
        assert!(world.target.show("pages", name).is_some());
    }
}

#[test]
fn an_active_day_or_unresolved_delivery_refuses_before_creating_the_clone() {
    let world = two_days();
    cutover(&world);
    save_record(&world, |record| {
        record["day"] = json!({
            "date": THIRD, "capture": null, "invocation": null, "tasks": {}, "done": {}
        })
    });
    let output = import(&world);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("active"), "{}", stderr(&output));
    assert!(!world.record.exists());
    save_record(&world, |record| {
        record["day"] = Value::Null;
        record["publication"]["status"] = json!("pending");
    });
    let output = import(&world);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("unresolved"),
        "{}",
        stderr(&output)
    );
    assert!(!world.record.exists());
}

#[test]
fn the_import_keeps_corrections_and_the_latest_available_interviews_and_no_findings() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    let first: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let article = first["stories"][0]["versions"][0]["article"]
        .as_str()
        .unwrap();
    let original = world.read(article);
    succeeded(&world.day(NEXT));
    for (round, attempt, text) in [
        (2, 9, "earlier round"),
        (10, 2, "earlier attempt"),
        (10, 10, "retained interview"),
    ] {
        let output = world.newsroom.join(format!("days/{DATE}/tasks/reporter-client-arrives-{round}/attempt-{attempt}/output/interviews/subject"));
        fs::create_dir_all(&output).unwrap();
        fs::write(
            output.join(gazette::interview::MARKER),
            "gazette.interview/1\n",
        )
        .unwrap();
        fs::write(output.join("questions.md"), "What did you find?\n").unwrap();
        fs::write(output.join("transcript.md"), text).unwrap();
    }
    for (round, attempt, text) in [
        (2, 9, "earlier findings"),
        (10, 2, "earlier attempt"),
        (10, 10, "retained findings"),
    ] {
        let output = world.newsroom.join(format!(
            "days/{DATE}/tasks/standards-{round}/attempt-{attempt}/output"
        ));
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("findings.md"), text).unwrap();
    }
    // An attempt with no material does not hide the one that retained it.
    fs::create_dir_all(world.newsroom.join(format!(
        "days/{DATE}/tasks/reporter-client-arrives-11/attempt-1/output"
    )))
    .unwrap();
    fs::create_dir_all(
        world
            .newsroom
            .join(format!("days/{DATE}/tasks/standards-11/attempt-1/output")),
    )
    .unwrap();
    fs::remove_dir_all(world.newsroom.join(format!("days/{NEXT}/tasks"))).unwrap();
    let memo = world.record()["memo_publication"].clone();
    fs::remove_dir_all(
        world
            .newsroom
            .join(format!("publications/{}", memo["action"].as_str().unwrap())),
    )
    .unwrap();
    cutover(&world);
    fs::create_dir(&world.record).unwrap();
    succeeded(&import(&world));
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/interviews/subject/transcript.md")
        ),
        b"retained interview"
    );
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/corrections/{NEXT}/article.json")
        ),
        original
    );
    assert_eq!(
        world.record_file(
            "main",
            &format!("editions/{DATE}/client-arrives/corrections/{NEXT}/notice.md")
        ),
        gazette_fakes::harness::PUBLIC_NOTICE.trim().as_bytes()
    );
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let record = paper.files("main").unwrap();
    assert!(record.keys().all(|path| !path.ends_with("findings.md")));
    assert!(
        world
            .target
            .show("main", &format!("editions/{NEXT}/memo.md"))
            .is_none()
    );
}

#[test]
fn a_story_corrected_twice_keeps_the_story_as_first_published_beside_each_notice() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "correct", "default"],
        "correction": ["changed-standfirst", "changed-standfirst-again"]
    }));
    succeeded(&world.day(DATE));
    let first: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let original = world.read(
        first["stories"][0]["versions"][0]["article"]
            .as_str()
            .unwrap(),
    );
    succeeded(&world.day(NEXT));
    succeeded(&world.day(THIRD));
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let story = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == format!("{DATE}-client-arrives").as_str())
        .unwrap();
    let corrections: Vec<_> = story["versions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|version| version["kind"] == "correction")
        .map(|version| world.read(version["article"].as_str().unwrap()))
        .collect();
    assert_eq!(corrections.len(), 2);
    assert!(corrections.iter().all(|correction| *correction != original));
    assert_ne!(corrections[0], corrections[1]);
    cutover(&world);
    succeeded(&import(&world));
    let folder = format!("editions/{DATE}/client-arrives");
    for date in [NEXT, THIRD] {
        assert_eq!(
            world.record_file("main", &format!("{folder}/corrections/{date}/article.json")),
            original,
            "{date}"
        );
    }
    assert_eq!(
        world.record_file("main", &format!("{folder}/article.json")),
        corrections[1]
    );
}

fn import_progress(world: &World) -> Value {
    serde_json::from_slice(&world.read("publications/import/intent.json")).unwrap()
}

fn init_calls(world: &World) -> usize {
    fs::read_to_string(world.state.join("rad.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|call| call["words"][0] == "init")
        .count()
}

fn assert_import_finished(world: &World) {
    assert_eq!(world.target.commits("main").len(), 1);
    assert_eq!(world.target.commits("pages").len(), 1);
    assert_eq!(init_calls(world), 1);
    let receipt: Receipt =
        serde_json::from_slice(&world.read(world.record()["last_receipt"].as_str().unwrap()))
            .unwrap();
    assert_eq!(receipt.main_commit, world.target.commits("main")[0]);
    assert_eq!(
        receipt.pages_commit,
        Some(world.target.commits("pages")[0].clone())
    );
    let progress = import_progress(world);
    assert_eq!(progress["steps"]["clone_created"], true);
    assert_eq!(progress["steps"]["registered"], "rad:zFakeGazetteRecord");
    assert_eq!(progress["steps"]["rule_set"], true);
    assert_eq!(progress["steps"]["pages_pushed"], true);
    assert_eq!(progress["steps"]["receipt"], world.record()["last_receipt"]);
}

#[test]
fn an_import_resumes_a_refused_pages_push_without_registering_another_repository() {
    let world = two_days();
    receipt_before_the_record(&world);
    cutover(&world);
    world.target.refuse_push(true);
    let failed = import(&world);
    assert_eq!(failed.status.code(), Some(2));
    assert!(
        stderr(&failed).contains("push pages"),
        "{}",
        stderr(&failed)
    );
    assert!(
        stderr(&failed).contains("rerun gazette import to resume"),
        "{}",
        stderr(&failed)
    );
    assert_eq!(world.target.commits("main").len(), 1);
    assert!(world.target.commits("pages").is_empty());
    let progress = import_progress(&world);
    assert_eq!(progress["editions"]["first"], DATE);
    assert_eq!(progress["editions"]["last"], NEXT);
    assert_eq!(progress["steps"]["registered"], "rad:zFakeGazetteRecord");
    assert_eq!(progress["steps"]["rule_set"], true);
    assert_eq!(progress["steps"]["pages_pushed"], false);
    world.target.refuse_push(false);
    succeeded(&import(&world));
    assert_import_finished(&world);
    let receipt = world.record()["last_receipt"].clone();
    succeeded(&import(&world));
    assert_eq!(world.record()["last_receipt"], receipt);
    assert_import_finished(&world);
}

#[test]
fn an_import_resumes_before_registration_and_adopts_its_unrecorded_commit() {
    use std::os::unix::fs::PermissionsExt;
    let world = two_days();
    cutover(&world);
    let real_git = world.bin.join("real-git");
    fs::rename(world.bin.join("git"), &real_git).unwrap();
    fs::write(world.bin.join("git"), format!(
        "#!/bin/sh\nfor word do\n  if test \"$word\" = verify-commit; then echo 'fixture refused verification' >&2; exit 1; fi\ndone\nexec '{}' \"$@\"\n",
        real_git.display(),
    )).unwrap();
    fs::set_permissions(world.bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let failed = import(&world);
    assert_eq!(failed.status.code(), Some(2));
    assert!(
        stderr(&failed).contains("verify main"),
        "{}",
        stderr(&failed)
    );
    assert!(
        stderr(&failed).contains("rerun gazette import to resume"),
        "{}",
        stderr(&failed)
    );
    assert_eq!(init_calls(&world), 0);
    let mut progress = import_progress(&world);
    assert_eq!(progress["steps"]["clone_created"], true);
    let commit = progress["steps"]["main"].clone();
    assert!(commit.is_string());
    // The ref can move before the journal records the commit.
    progress["steps"]["main"] = Value::Null;
    fs::write(
        world.newsroom.join("publications/import/intent.json"),
        gazette::json::to_bytes(&progress),
    )
    .unwrap();
    fs::remove_file(world.bin.join("git")).unwrap();
    fs::rename(&real_git, world.bin.join("git")).unwrap();
    succeeded(&import(&world));
    assert_import_finished(&world);
    assert_eq!(world.target.commits("main")[0], commit.as_str().unwrap());
}

/// Runs git in the record clone, signing with Gazette's key.
fn signing_git(world: &World, args: &[&str], env: &[(&str, &std::path::Path)]) -> String {
    let output = std::process::Command::new(world.bin.join("git"))
        .current_dir(&world.record)
        .args([
            "-c",
            "user.name=Gazette",
            "-c",
            "user.email=gazette@weforge.build",
            "-c",
            "gpg.format=ssh",
            "-c",
            &format!("user.signingkey=key::{}", world.agent.public_key),
        ])
        .args(args)
        .env("SSH_AUTH_SOCK", &world.agent.socket)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

#[test]
fn an_import_adopts_the_commit_an_earlier_works_made_before_its_journal_recorded_it() {
    use std::os::unix::fs::PermissionsExt;
    let world = two_days();
    cutover(&world);
    let real_git = world.bin.join("real-git");
    fs::rename(world.bin.join("git"), &real_git).unwrap();
    fs::write(world.bin.join("git"), format!(
        "#!/bin/sh\nfor word do\n  if test \"$word\" = verify-commit; then echo 'fixture refused verification' >&2; exit 1; fi\ndone\nexec '{}' \"$@\"\n",
        real_git.display(),
    )).unwrap();
    fs::set_permissions(world.bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let failed = import(&world);
    assert!(
        stderr(&failed).contains("verify main"),
        "{}",
        stderr(&failed)
    );
    fs::remove_file(world.bin.join("git")).unwrap();
    fs::rename(&real_git, world.bin.join("git")).unwrap();
    let mut progress = import_progress(&world);
    let made = progress["steps"]["main"].as_str().unwrap().to_string();
    // The earlier works wrote another README into the commit it made, and
    // the ref moved before the journal recorded it.
    let index = world.root().join("earlier-index");
    let env = [("GIT_INDEX_FILE", index.as_path())];
    signing_git(&world, &["read-tree", &made], &env);
    let text = world.root().join("earlier-readme");
    fs::write(&text, "# Gazette\n\nAn earlier text.\n").unwrap();
    let blob = signing_git(&world, &["hash-object", "-w", text.to_str().unwrap()], &[]);
    signing_git(
        &world,
        &[
            "update-index",
            "--cacheinfo",
            &format!("100644,{blob},README.md"),
        ],
        &env,
    );
    let tree = signing_git(&world, &["write-tree"], &env);
    let earlier = signing_git(&world, &["commit-tree", "-S", &tree, "-m", IMPORT], &[]);
    signing_git(
        &world,
        &["update-ref", "refs/heads/main", &earlier, &made],
        &[],
    );
    progress["steps"]["main"] = Value::Null;
    fs::write(
        world.newsroom.join("publications/import/intent.json"),
        gazette::json::to_bytes(&progress),
    )
    .unwrap();
    succeeded(&import(&world));
    assert_import_finished(&world);
    assert_eq!(world.target.commits("main"), std::slice::from_ref(&earlier));
    assert_eq!(
        world.record_file(&earlier, "README.md"),
        b"# Gazette\n\nAn earlier text.\n"
    );
}

#[test]
fn an_import_adopts_a_registration_and_pages_commit_not_saved_in_its_journal() {
    let world = two_days();
    cutover(&world);
    world.target.refuse_push(true);
    let failed = import(&world);
    assert_eq!(failed.status.code(), Some(2));
    let mut progress = import_progress(&world);
    let pages = progress["steps"]["pages"].clone();
    assert!(pages.is_string());
    progress["steps"]["registered"] = Value::Null;
    progress["steps"]["pages"] = Value::Null;
    fs::write(
        world.newsroom.join("publications/import/intent.json"),
        gazette::json::to_bytes(&progress),
    )
    .unwrap();
    world.target.refuse_push(false);
    succeeded(&import(&world));
    assert_import_finished(&world);
    assert_eq!(world.target.commits("pages")[0], pages.as_str().unwrap());
}

#[test]
fn a_resumed_import_refuses_a_tip_that_disagrees_with_its_recorded_commit() {
    let world = two_days();
    cutover(&world);
    world.target.refuse_push(true);
    let failed = import(&world);
    assert_eq!(failed.status.code(), Some(2));
    world.stray_pages(true);
    world.target.refuse_push(false);
    let failed = import(&world);
    assert_eq!(failed.status.code(), Some(2));
    assert!(
        stderr(&failed).contains("pages tip disagrees with the import intent"),
        "{}",
        stderr(&failed)
    );
    assert_eq!(init_calls(&world), 1);
    assert!(world.target.commits("pages").is_empty());
}

#[test]
fn the_import_looks_for_interviews_only_for_full_stories() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let output = world.newsroom.join(format!(
        "days/{DATE}/tasks/reporter-cache-rules-1/attempt-1/output"
    ));
    fs::create_dir_all(&output).unwrap();
    fs::write(
        output.join("interviews"),
        "A brief has no reporting output.\n",
    )
    .unwrap();
    cutover(&world);
    succeeded(&import(&world));
    assert!(
        world
            .target
            .show(
                "main",
                &format!("editions/{DATE}/briefs/cache-rules/brief.json")
            )
            .is_some()
    );
}
