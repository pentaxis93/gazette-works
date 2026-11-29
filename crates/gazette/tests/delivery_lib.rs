mod support;

use gazette::article::Article;
use gazette::bindings::Harness;
use gazette::config::Config;
use gazette::coverage::{Coverage, VersionKind};
use gazette::error::Result;
use gazette::ids::{EditionDate, Slug, StoryId};
use gazette::newsroom::Newsroom;
use gazette::paper::Tree;
use gazette::paper::export::Material;
use gazette::paper::records::{Launched, MemoEntry, NotebookRecord};
use gazette::paper::{Committed, Paper};
use gazette::publish::release::{self, Feed, Release};
use gazette::publish::{self, DeliveryResult, Intent, MemoMaterial, Publisher, candidate};
use gazette::record::DeliveryStatus;
use gazette::render::notebook::{Links, RecordAt};
use gazette::store::{Ref, Store};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::Duration;
use support::World;
use support::edition::{edition_for, edition_material, record_for};

struct Desk {
    world: World,
    config: Config,
    newsroom: Newsroom,
    publisher: Publisher,
}

fn desk() -> Desk {
    let world = World::new();
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let publisher = Publisher {
        paper: Paper::open_with(&config, world.fake_env()).expect("the paper opens"),
        client: world.https_client(),
        settle: Duration::from_secs(1),
    };
    Desk {
        world,
        config,
        newsroom,
        publisher,
    }
}

fn day(date: &str) -> EditionDate {
    date.parse().unwrap()
}

fn feed(release: &Release) -> Feed {
    serde_json::from_slice(&release.files["feed.json"]).unwrap()
}

const LEAD: &str = "stories/2026-10-15-a/index.html";
const LEAD_SOURCES: &str = "stories/2026-10-15-a/sources/index.html";

/// The edition of 2026-10-15 led by story `a`.
fn first_edition(store: &Store) -> Ref {
    edition_for(store, "2026-10-15", "a", None, &[])
}

/// Delivers the sealed edition with the export material of a candidate that
/// holds no interviews.
fn try_deliver(desk: &mut Desk, selection: &Ref, date: &str) -> Result<DeliveryResult> {
    let store = desk.newsroom.store().clone();
    let (edition, _) = candidate::load_edition(&store, selection)?;
    let material = Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::new(),
        imported: false,
        ..support::edition::material_for(&store, &edition)
    };
    publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        selection,
        day(date),
        &material,
    )
}

fn deliver(desk: &mut Desk, selection: &Ref, date: &str) -> DeliveryResult {
    try_deliver(desk, selection, date).unwrap()
}

fn intent(desk: &Desk) -> Intent {
    let delivery = desk.newsroom.record().publication.clone().unwrap();
    desk.newsroom.store().read_json(&delivery.intent).unwrap()
}

fn save_intent(desk: &Desk, intent: &Intent) {
    let delivery = desk.newsroom.record().publication.clone().unwrap();
    desk.newsroom
        .store()
        .replace_json(&delivery.intent, intent)
        .unwrap();
}

fn actions(desk: &Desk) -> Vec<String> {
    let Ok(entries) = fs::read_dir(desk.world.newsroom.join("publications")) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("action-"))
        .collect()
}

fn pending(result: &DeliveryResult, words: &str) {
    assert!(
        matches!(result, DeliveryResult::Pending(reason) if reason.contains(words)),
        "{result:?}"
    );
}

#[test]
fn a_release_carries_the_pages_conventions_at_its_root_and_measures_itself() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut first = edition_built(store, &first_edition(store), None);
    assert!(first.id.starts_with("release-"));
    for path in [
        "index.html",
        "404.html",
        "_headers",
        "_redirects",
        "feed.json",
        "release.json",
        LEAD,
    ] {
        assert!(first.files.contains_key(path), "{path}");
    }
    assert!(!first.manifest.files.contains_key("release.json"));
    assert_eq!(
        first.files["_headers"],
        b"/feed.json\n  Access-Control-Allow-Origin: *\n"
    );
    assert_eq!(
        first.files["_redirects"],
        b"# Every address Gazette has published still serves.\n"
    );
    let manifest: serde_json::Value = serde_json::from_slice(&first.files["release.json"]).unwrap();
    let size: u64 = first
        .manifest
        .files
        .keys()
        .map(|path| first.files[path].len() as u64)
        .sum();
    assert_eq!(first.manifest.size_bytes, size);
    assert_eq!(manifest["size_bytes"], size);
    for path in ["404.html", "_headers", "_redirects"] {
        assert!(first.manifest.files.contains_key(path), "{path}");
        first
            .files
            .insert(path.into(), b"an earlier convention".to_vec());
    }
    let second = edition_built(
        store,
        &edition_for(store, "2026-10-16", "two", None, &[]),
        Some(&first),
    );
    assert_eq!(
        second
            .files
            .keys()
            .filter(|path| *path == "404.html")
            .count(),
        1
    );
    let page = std::str::from_utf8(&second.files["404.html"]).unwrap();
    assert!(
        page.contains(&gazette::look::head_links().into_string()),
        "{page}"
    );
    assert!(
        page.contains("Gazette has no page at this address."),
        "{page}"
    );
    assert_eq!(
        second.files["_headers"],
        b"/feed.json\n  Access-Control-Allow-Origin: *\n"
    );
    assert_eq!(
        second.files["_redirects"],
        b"# Every address Gazette has published still serves.\n"
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&second.files["release.json"]).unwrap();
    let size: u64 = second
        .manifest
        .files
        .keys()
        .map(|path| second.files[path].len() as u64)
        .sum();
    assert_eq!(second.manifest.size_bytes, size);
    assert_eq!(manifest["size_bytes"], size);
    Release::from_files(second.files).unwrap();
}

#[test]
fn a_stored_release_without_a_size_can_be_read() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut release = edition_built(store, &first_edition(store), None);
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&release.files["release.json"]).unwrap();
    manifest.as_object_mut().unwrap().remove("size_bytes");
    release.files.insert(
        "release.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let restored = Release::from_files(release.files).unwrap();
    assert_eq!(restored.manifest.size_bytes, 0);
    assert_eq!(restored.page(), LEAD);
}

#[test]
fn a_release_carries_every_page_on_the_current_look_and_retires_the_previous_one() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", None, &[]),
        None,
    );
    let links = gazette::look::head_links().into_string();
    let old = r#"<link rel="preload" href="/fonts/old-0.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-0.css">"#;
    first
        .files
        .insert("site-0.css".into(), b"an earlier look".to_vec());
    first
        .files
        .insert("fonts/old-0.woff2".into(), b"wOF2".to_vec());
    let page = "stories/2026-10-14-one/index.html";
    let aged = String::from_utf8(first.files[page].clone())
        .unwrap()
        .replace(&links, old);
    assert!(aged.contains("/site-0.css"));
    first.files.insert(page.into(), aged.into_bytes());
    let second = edition_built(
        store,
        &edition_for(store, "2026-10-15", "two", None, &[]),
        Some(&first),
    );
    assert!(!second.files.contains_key("site-0.css"));
    assert!(!second.files.contains_key("fonts/old-0.woff2"));
    for path in gazette::look::look().files.keys() {
        assert!(second.files.contains_key(path), "{path}");
    }
    for (path, bytes) in &second.files {
        if path.ends_with(".html") {
            let html = String::from_utf8(bytes.clone()).unwrap();
            assert_eq!(html.matches(&links).count(), 1, "{path}");
            assert!(!html.contains("site-0.css"), "{path}");
        }
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&second.files["release.json"]).unwrap();
    assert!(manifest["files"].get("site-0.css").is_none());
}

#[test]
fn a_release_manifest_must_name_a_file_it_contains_as_its_article() {
    let desk = desk();
    let store = desk.newsroom.store();
    let release = edition_built(store, &first_edition(store), None);
    let mut files = release.files;
    let mut manifest: serde_json::Value = serde_json::from_slice(&files["release.json"]).unwrap();
    manifest["article"] = json!("stories/absent/index.html");
    files.insert(
        "release.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let error = Release::from_files(files).unwrap_err().to_string();
    assert!(error.contains("article"), "{error}");
}

#[test]
fn an_edition_for_another_date_is_refused_before_the_target_is_touched() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    let error = try_deliver(&mut desk, &selection, "2026-10-16")
        .unwrap_err()
        .to_string();
    assert!(error.contains("not of 2026-10-16"), "{error}");
    assert_eq!(desk.newsroom.record().publication, None);
    assert_eq!(desk.world.releases(), 0);
    assert!(desk.world.record_log("main").is_empty());
}

#[test]
fn a_first_delivery_commits_the_edition_and_its_release_pushes_both_and_reads_back() {
    let mut desk = desk();
    let store = desk.newsroom.store().clone();
    store
        .write_once(
            &Ref::new("statistics/collections.jsonl").unwrap(),
            b"{\"day\":\"2026-10-15\"}\n",
        )
        .unwrap();
    let selection = first_edition(&store);
    let DeliveryResult::Delivered(receipted) = deliver(&mut desk, &selection, "2026-10-15") else {
        panic!("the first delivery did not complete")
    };
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-15"]);
    assert_eq!(
        desk.world.pages_log(),
        ["Release the edition of 2026-10-15"]
    );
    assert_eq!(desk.world.releases(), 1);
    let main = desk.world.target.commits("main").remove(0);
    let pages = desk.world.target.commits("pages").remove(0);
    let message = desk.world.message(&pages);
    assert!(
        message.contains(&format!("\n\nEdition: {main}\n")),
        "{message}"
    );
    assert!(message.contains("\nWorks: "), "{message}");
    assert!(message.contains("\nSize: "), "{message}");
    assert!(!message.contains("Correction: "), "{message}");
    assert!(desk.world.verify_commit(&main));
    assert!(desk.world.verify_commit(&pages));
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    assert_eq!(
        desk.world
            .record_file(&main, "editions/2026-10-15/a/article.json"),
        store.read(&edition.lead.article).unwrap()
    );
    assert_eq!(
        desk.world
            .record_file(&main, "statistics/collections.jsonl"),
        b"{\"day\":\"2026-10-15\"}\n"
    );
    assert!(!desk.world.record_file(&pages, "404.html").is_empty());
    assert_eq!(
        desk.world.record_file(&pages, LEAD),
        desk.world.public(LEAD).1
    );
    let receipt: publish::Receipt = store.read_json(&receipted.receipt).unwrap();
    assert_eq!(receipt.main_commit, main);
    assert_eq!(receipt.pages_commit.as_deref(), Some(pages.as_str()));
    assert_eq!(
        receipt.release_id.as_deref(),
        Some(receipted.release.as_str())
    );
    assert_eq!(
        intent(&desk).steps.pushed,
        BTreeSet::from(["main".to_string(), "pages".to_string()])
    );
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Delivered
    );
}

#[test]
fn a_second_delivery_builds_on_the_pages_tip_and_names_its_parent() {
    let mut desk = desk();
    let a = first_edition(desk.newsroom.store());
    let DeliveryResult::Delivered(first) = deliver(&mut desk, &a, "2026-10-15") else {
        panic!("the first delivery did not complete")
    };
    let first_main = desk.world.target.commits("main").remove(0);
    let first_action = intent(&desk).action;
    let first_page = desk.world.public(LEAD);
    let first_notebook = desk
        .world
        .public("stories/2026-10-15-a/notebook/index.html");
    assert_eq!(first_notebook.0, 200);
    assert!(String::from_utf8_lossy(&first_notebook.1).contains("https://example.org/source"));
    let first_sources = desk.world.public(LEAD_SOURCES);
    assert_eq!(first_sources.0, 404);
    let b = edition_for(desk.newsroom.store(), "2026-10-16", "b", None, &[]);
    let DeliveryResult::Delivered(second) = deliver(&mut desk, &b, "2026-10-16") else {
        panic!("the second delivery did not complete")
    };
    assert_eq!(desk.world.target.commits("main").len(), 2);
    assert_eq!(desk.world.releases(), 2);
    let second_intent = intent(&desk);
    assert_eq!(second_intent.parent.as_deref(), Some(first_main.as_str()));
    assert_ne!(second_intent.action, first_action);
    let pages = desk.world.target.commits("pages").remove(0);
    let carried = String::from_utf8(desk.world.record_file(&pages, LEAD)).unwrap();
    assert!(
        carried.contains(&gazette::look::head_links().into_string()),
        "{carried}"
    );
    let main = desk.world.target.commits("main").remove(0);
    assert!(
        !desk
            .world
            .record_file(&main, "editions/2026-10-15/a/article.json")
            .is_empty()
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&desk.world.public("release.json").1).unwrap();
    assert_eq!(manifest["release_id"], second.release.as_str());
    assert_eq!(manifest["previous_release"], first.release.as_str());
    assert_eq!(desk.world.public(LEAD), first_page);
    assert_eq!(desk.world.public(LEAD_SOURCES), first_sources);
    assert_eq!(
        desk.world
            .public("stories/2026-10-15-a/notebook/index.html"),
        first_notebook
    );
    assert_eq!(
        desk.world
            .public("stories/2026-10-16-b/sources/index.html")
            .0,
        404
    );
    let (_, page) = desk.world.public("stories/2026-10-16-b/index.html");
    let page = String::from_utf8(page).unwrap();
    assert!(
        page.contains("1 source · no interviews · checked by standards"),
        "{page}"
    );
}

#[test]
fn corrections_commit_before_the_edition_in_the_days_order() {
    let mut desk = desk();
    let store = desk.newsroom.store().clone();
    let first = edition_for(&store, "2026-10-14", "one", Some("two"), &[]);
    let DeliveryResult::Delivered(receipted) = deliver(&mut desk, &first, "2026-10-14") else {
        panic!("the first delivery did not complete")
    };
    publish::record_edition_coverage(&store, &first, &receipted).unwrap();
    let (printed, _) = candidate::load_edition(&store, &first).unwrap();
    let (mut edition, articles) = edition_material(&store, "2026-10-15", "three", None, &[]);
    let mut corrected = edition_correction_named(
        &mut edition,
        "2026-10-14-one",
        "host",
        "The page misnamed the host. It is the seed.",
    );
    corrected.extend(edition_correction_named(
        &mut edition,
        "2026-10-14-two",
        "date",
        "The page gave the wrong date.",
    ));
    let selection = candidate::record_edition(&store, &edition, &articles, &corrected).unwrap();
    let DeliveryResult::Delivered(_) = deliver(&mut desk, &selection, "2026-10-15") else {
        panic!("the corrected delivery did not complete")
    };
    assert_eq!(
        desk.world.main_log(),
        [
            "Edition of 2026-10-15",
            "Correct 2026-10-14-two",
            "Correct 2026-10-14-one",
            "Edition of 2026-10-14",
        ]
    );
    let commits = desk.world.target.commits("main");
    assert_eq!(
        desk.world.message(&commits[2]),
        "Correct 2026-10-14-one\n\nThe page misnamed the host."
    );
    let pages = desk.world.target.commits("pages").remove(0);
    let message = desk.world.message(&pages);
    assert_eq!(message.matches("\nCorrection: ").count(), 2, "{message}");
    assert!(
        message.contains(&format!(
            "\nEdition: {}\nCorrection: {}\nCorrection: {}\n",
            commits[0], commits[2], commits[1]
        )),
        "{message}"
    );
    let (sealed, _) = candidate::load_edition(&store, &selection).unwrap();
    let tip = &commits[0];
    assert_eq!(
        desk.world.record_file(
            tip,
            "editions/2026-10-14/one/corrections/2026-10-15/notice.md"
        ),
        b"The page misnamed the host. It is the seed."
    );
    assert_eq!(
        desk.world.record_file(
            tip,
            "editions/2026-10-14/one/corrections/2026-10-15/article.json"
        ),
        store.read(&printed.lead.article).unwrap()
    );
    assert_eq!(
        desk.world
            .record_file(tip, "editions/2026-10-14/one/article.json"),
        store.read(&sealed.corrections[0].article).unwrap()
    );
    assert_eq!(
        desk.world
            .record_file(&commits[2], "editions/2026-10-14/two/article.json"),
        store
            .read(&printed.talker.as_ref().unwrap().article)
            .unwrap()
    );
    let steps = intent(&desk).steps;
    assert_eq!(steps.corrections["host"], commits[2]);
    assert_eq!(steps.corrections["date"], commits[1]);
}

#[test]
fn a_refused_push_leaves_the_commits_and_the_next_run_pushes_them() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    pending(&result, "refused the push");
    assert_eq!(desk.world.record_log("main"), ["Edition of 2026-10-15"]);
    assert!(desk.world.target.commits("main").is_empty());
    assert_eq!(desk.world.releases(), 0);
    let recorded = intent(&desk);
    assert!(recorded.steps.main.is_some());
    assert!(recorded.steps.pages.is_some());
    assert!(recorded.steps.pushed.is_empty());
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Pending
    );
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-15"]);
    assert_eq!(
        desk.world.target.commits("main"),
        [recorded.steps.main.unwrap()]
    );
    assert_eq!(desk.world.releases(), 1);
}

#[test]
fn a_push_the_node_rejects_because_its_branch_moved_away_blocks_the_delivery() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let node = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&desk.world.target.record)
            .args([
                "-c",
                "user.name=Hand",
                "-c",
                "user.email=hand@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    };
    let empty = node(&["mktree"]);
    let foreign = node(&["commit-tree", &empty, "-m", "Foreign"]);
    node(&["update-ref", "refs/heads/main", &foreign]);
    desk.world.target.refuse_push(false);
    let main = intent(&desk).steps.main.unwrap();
    for _ in 0..2 {
        let result = deliver(&mut desk, &selection, "2026-10-15");
        assert!(
            matches!(&result, DeliveryResult::Blocked(reason)
                if reason.contains(&format!("the node refused main at {main} (fetch first)"))
                    && reason.contains("moved away from the record's")),
            "{result:?}"
        );
        assert_eq!(
            desk.newsroom.record().publication.as_ref().unwrap().status,
            DeliveryStatus::Blocked
        );
    }
    assert_eq!(desk.world.target.commits("main"), [foreign]);
    assert!(intent(&desk).steps.pushed.is_empty());
    assert_eq!(desk.world.releases(), 0);
}

#[test]
fn a_lagging_puller_leaves_the_delivery_pending_until_it_serves_the_release() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.hold_pull(true);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    pending(&result, "still serves");
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Pending
    );
    assert_eq!(desk.world.releases(), 1);
    assert_eq!(desk.newsroom.record().last_receipt, None);
    desk.world.target.hold_pull(false);
    desk.world.target.pull();
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert_eq!(desk.world.releases(), 1);
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-15"]);
}

#[test]
fn an_edition_commit_made_before_the_intent_recorded_it_is_adopted() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let mut recorded = intent(&desk);
    let main = recorded.steps.main.take().unwrap();
    let pages = recorded.steps.pages.take().unwrap().commit;
    save_intent(&desk, &recorded);
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-15"]);
    assert_eq!(
        desk.world.target.commits("main"),
        std::slice::from_ref(&main)
    );
    assert_eq!(
        desk.world.target.commits("pages"),
        std::slice::from_ref(&pages)
    );
    let steps = intent(&desk).steps;
    assert_eq!(steps.main, Some(main));
    assert_eq!(steps.pages.unwrap().commit, pages);
}

#[test]
fn an_edition_commit_an_earlier_works_made_before_the_intent_recorded_it_is_adopted() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let paper = &desk.publisher.paper;
    let mut files = paper.files(&paper.tip("main").unwrap().unwrap()).unwrap();
    files.insert(
        "README.md".into(),
        b"# Gazette\n\nAn earlier text.\n".to_vec(),
    );
    for branch in ["refs/heads/main", "refs/heads/pages"] {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(paper.path())
            .args(["update-ref", "-d", branch])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let Committed::At(earlier) = paper
        .commit("main", None, &files, "Edition of 2026-10-15\n")
        .unwrap()
    else {
        panic!("the earlier edition commit was not made")
    };
    // The earlier works stopped after its edition commit, before recording
    // it, so it stored no release.
    let mut recorded = intent(&desk);
    recorded.steps.main = None;
    recorded.steps.pages = None;
    save_intent(&desk, &recorded);
    fs::remove_dir_all(
        desk.world
            .newsroom
            .join(format!("publications/{}/release", recorded.action)),
    )
    .unwrap();
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert_eq!(
        desk.world.target.commits("main"),
        std::slice::from_ref(&earlier)
    );
    assert_eq!(intent(&desk).steps.main, Some(earlier));
    assert_eq!(desk.world.releases(), 1);
}

#[test]
fn a_release_commit_that_does_not_verify_blocks_before_its_push() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let pages = intent(&desk).steps.pages.unwrap().commit;
    let clone = desk.publisher.paper.path().to_path_buf();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&clone)
            .args([
                "-c",
                "user.name=Hand",
                "-c",
                "user.email=hand@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    };
    let message = git(&["log", "-1", "--format=%B", &pages]);
    let unsigned = git(&[
        "commit-tree",
        "--no-gpg-sign",
        "-m",
        &message,
        &format!("{pages}^{{tree}}"),
    ]);
    git(&["update-ref", "refs/heads/pages", &unsigned, &pages]);
    let mut recorded = intent(&desk);
    recorded.steps.pages.as_mut().unwrap().commit = unsigned.clone();
    save_intent(&desk, &recorded);
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(
        matches!(&result, DeliveryResult::Blocked(reason)
            if reason.contains(&format!("the release commit {unsigned} does not verify"))),
        "{result:?}"
    );
    assert!(desk.world.main_log().is_empty());
    assert_eq!(desk.world.releases(), 0);
}

#[test]
fn a_record_moved_outside_the_works_blocks_before_any_commit() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let paper = &desk.publisher.paper;
    let tip = paper.tip("main").unwrap().unwrap();
    let mut files = paper.files(&tip).unwrap();
    files.insert("stray.md".into(), b"An edit made by hand.\n".to_vec());
    let Committed::At(stray) = paper
        .commit("main", Some(tip.as_str()), &files, "Stray")
        .unwrap()
    else {
        panic!("the stray commit was not made")
    };
    let mut recorded = intent(&desk);
    recorded.steps.main = None;
    save_intent(&desk, &recorded);
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(
        matches!(&result, DeliveryResult::Blocked(reason)
            if reason.contains(&format!("main is at {stray}"))
                && reason.contains("moved outside the works")),
        "{result:?}"
    );
    assert_eq!(
        desk.world.record_log("main"),
        ["Stray", "Edition of 2026-10-15"]
    );
    assert!(desk.world.main_log().is_empty());
    assert_eq!(desk.world.releases(), 0);
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Blocked
    );
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let mut desk = desk();
    desk.world.target.fault(
        LEAD,
        gazette_fakes::target::Fault::Bytes(b"tampered".to_vec()),
    );
    let selection = first_edition(desk.newsroom.store());
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(
        matches!(result, DeliveryResult::Blocked(ref reason) if reason.contains("different bytes")),
        "{result:?}"
    );
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Blocked
    );
    assert_eq!(desk.newsroom.record().last_receipt, None);
}

#[test]
fn a_notebook_with_changed_source_links_blocks_the_delivery() {
    let mut desk = desk();
    desk.world.target.hold_pull(true);
    let selection = first_edition(desk.newsroom.store());
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "the site still serves",
    );
    let notebook_path = "stories/2026-10-15-a/notebook/index.html";
    let pages = intent(&desk).steps.pages.unwrap().commit;
    let notebook = String::from_utf8(desk.world.record_file(&pages, notebook_path)).unwrap();
    assert!(
        notebook.contains("https://example.org/source"),
        "{notebook}"
    );
    let changed = notebook.replace(
        "https://example.org/source",
        "https://example.org/different",
    );
    desk.world.target.fault(
        notebook_path,
        gazette_fakes::target::Fault::Bytes(changed.into_bytes()),
    );
    desk.world.target.hold_pull(false);
    desk.world.target.pull();
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(
        matches!(result, DeliveryResult::Blocked(ref reason) if reason.contains("notebook/index.html") && reason.contains("links different sources")),
        "{result:?}"
    );
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Blocked
    );
    assert_eq!(desk.newsroom.record().last_receipt, None);
    assert!(
        !desk
            .world
            .newsroom
            .join(format!(
                "publications/{}/receipt.json",
                intent(&desk).action
            ))
            .exists()
    );
}

#[test]
fn an_unverifiable_readback_leaves_the_delivery_uncertain() {
    let mut desk = desk();
    desk.world
        .target
        .fault(LEAD, gazette_fakes::target::Fault::Failure);
    let selection = first_edition(desk.newsroom.store());
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Uncertain(_)), "{result:?}");
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Uncertain
    );
}

#[test]
fn an_edition_dated_at_or_before_the_published_one_is_refused() {
    let mut desk = desk();
    let b = edition_for(desk.newsroom.store(), "2026-10-16", "b", None, &[]);
    let DeliveryResult::Delivered(_) = deliver(&mut desk, &b, "2026-10-16") else {
        panic!("the first delivery did not complete")
    };
    let front = desk.world.public("index.html");
    let a = first_edition(desk.newsroom.store());
    let error = try_deliver(&mut desk, &a, "2026-10-15")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(
            "the edition of 2026-10-15 comes at or before the published edition of 2026-10-16"
        ),
        "{error}"
    );
    assert_eq!(desk.world.public("index.html"), front);
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-16"]);
}

#[test]
fn a_resumed_delivery_reuses_its_prepared_release() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    // Without its signing agent the paper cannot make the edition commit, so
    // the run stops after writing its intent and before `steps.main`.
    let mut unsigned = desk.config.clone();
    unsigned.agent = desk.world.root().join("no-agent");
    let signing = std::mem::replace(
        &mut desk.publisher.paper,
        Paper::open_with(&unsigned, desk.world.fake_env()).expect("the paper opens"),
    );
    let error = try_deliver(&mut desk, &selection, "2026-10-15")
        .unwrap_err()
        .to_string();
    assert!(error.contains("signing the paper"), "{error}");
    desk.publisher.paper = signing;
    let prepared = actions(&desk);
    assert_eq!(prepared.len(), 1);
    assert_eq!(intent(&desk).steps.main, None);
    let directory = desk
        .world
        .newsroom
        .join(format!("publications/{}/release", prepared[0]));
    assert!(!directory.exists());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    assert!(intent(&desk).steps.main.is_some());
    let release = directory.join("release.json");
    let manifest = fs::read(&release).unwrap();
    desk.world.target.refuse_push(false);
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert_eq!(actions(&desk), prepared);
    assert_eq!(fs::read(&release).unwrap(), manifest);
    assert_eq!(desk.world.public("release.json").1, manifest);
    let feed: Feed = serde_json::from_slice(&desk.world.public("feed.json").1).unwrap();
    assert_eq!(feed.stories[0].published, "2026-10-15");
}

#[test]
fn a_delivery_stopped_after_its_edition_commit_rebuilds_the_same_release_from_that_commit() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let mut recorded = intent(&desk);
    let action = recorded.action.clone();
    let stored = fs::read_dir(
        desk.world
            .newsroom
            .join(format!("publications/{action}/release")),
    )
    .unwrap()
    .count();
    assert!(stored > 0);
    recorded.steps.pages = None; // as if the run stopped before the pages commit
    save_intent(&desk, &recorded);
    desk.world.target.refuse_push(false);
    assert!(matches!(
        deliver(&mut desk, &selection, "2026-10-15"),
        DeliveryResult::Delivered(_)
    ));
    assert_eq!(desk.world.pages_log().len(), 1);
}

#[test]
fn a_recorded_delivery_returns_its_receipt_without_another_commit() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    let first = deliver(&mut desk, &selection, "2026-10-15");
    let again = deliver(&mut desk, &selection, "2026-10-15");
    assert_eq!(first, again);
    assert_eq!(desk.world.releases(), 1);
    assert_eq!(desk.world.main_log(), ["Edition of 2026-10-15"]);
    assert_eq!(desk.world.record_log("main"), ["Edition of 2026-10-15"]);
}

#[test]
fn a_changed_intent_field_is_refused_before_the_sequence_resumes() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.target.refuse_push(true);
    pending(
        &deliver(&mut desk, &selection, "2026-10-15"),
        "refused the push",
    );
    let mut recorded = intent(&desk);
    recorded.parent = recorded.steps.main.clone();
    save_intent(&desk, &recorded);
    desk.world.target.refuse_push(false);
    let error = try_deliver(&mut desk, &selection, "2026-10-15")
        .unwrap_err()
        .to_string();
    assert!(error.contains("intent field parent"), "{error}");
    assert!(desk.world.main_log().is_empty());
    assert_eq!(desk.world.record_log("main"), ["Edition of 2026-10-15"]);
}

#[test]
fn a_pages_tip_that_disagrees_with_its_manifest_is_refused() {
    let mut desk = desk();
    let store = desk.newsroom.store().clone();
    let mut earlier = edition_built(
        &store,
        &edition_for(&store, "2026-10-14", "one", None, &[]),
        None,
    );
    earlier.files.insert(
        "index.html".into(),
        b"a page the manifest does not list".to_vec(),
    );
    let Committed::At(_) = desk
        .publisher
        .paper
        .commit(
            "pages",
            None,
            &earlier.files,
            "Release the edition of 2026-10-14",
        )
        .unwrap()
    else {
        panic!("the pages commit was not made")
    };
    let selection = first_edition(&store);
    let error = try_deliver(&mut desk, &selection, "2026-10-15")
        .unwrap_err()
        .to_string();
    assert!(error.contains("index.html"), "{error}");
    assert_eq!(desk.newsroom.record().publication, None);
    assert!(actions(&desk).is_empty());
    assert!(desk.world.record_log("main").is_empty());
}

#[test]
fn a_retained_release_keeps_its_story_and_its_embedded_sources() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut retained = edition_built(store, &first_edition(store), None);
    let page = br#"<html><body><h1>Story a</h1><h2>Sources</h2><a class="source" href="https://example.org/retained">Retained source</a><h2>Uncertainty</h2><p>U</p></body></html>"#.to_vec();
    retained.files.insert(LEAD.into(), page.clone());
    retained.files.remove(LEAD_SOURCES);
    retained.manifest.files.remove(LEAD_SOURCES);
    retained
        .manifest
        .files
        .insert(LEAD.into(), gazette::json::sha256_hex(&page));
    retained.files.insert(
        "release.json".into(),
        gazette::json::to_bytes(&retained.manifest),
    );
    let retained = Release::from_files(retained.files).unwrap();
    assert_eq!(retained.source_urls(), ["https://example.org/retained"]);
    let second = edition_built(
        store,
        &edition_for(store, "2026-10-16", "b", None, &[]),
        Some(&retained),
    );
    assert_eq!(second.files[LEAD], page);
    assert!(!second.files.contains_key(LEAD_SOURCES));
}

const COMMIT_ONE: &str = "1111111111111111111111111111111111111111";
const COMMIT_TWO: &str = "2222222222222222222222222222222222222222";

fn edition_of(store: &Store, date: &str, lead: &str) -> candidate::Edition {
    let selection = edition_for(store, date, lead, None, &[]);
    candidate::load_edition(store, &selection).unwrap().0
}

fn build(
    store: &Store,
    edition: &candidate::Edition,
    previous: Option<&Release>,
    before: &Tree,
    files: &Tree,
    commit: &str,
) -> Release {
    release::build_edition(&release::EditionBuild {
        store,
        edition,
        selection_sha256: COMMIT_ONE,
        previous,
        base_url: "https://gazette.example.invalid",
        record: &RecordAt {
            before,
            files,
            commit,
            links: &Unrecorded::new().links,
            craft: None,
        },
        printed: &Default::default(),
    })
    .unwrap()
}

#[test]
fn a_release_builds_each_notebook_the_previous_release_lacks_and_carries_the_rest() {
    let desk = desk();
    let store = desk.newsroom.store().clone();
    let first_edition = edition_of(&store, "2026-10-15", "a");
    let first_tree = record_for(&store, &first_edition);
    let first = build(
        &store,
        &first_edition,
        None,
        &Tree::new(),
        &first_tree,
        COMMIT_ONE,
    );
    let notebook = "stories/2026-10-15-a/notebook/index.html";
    assert!(first.files.contains_key(notebook));
    let mut lacking = first.clone();
    lacking.files.remove(notebook);
    let second_edition = edition_of(&store, "2026-10-16", "b");
    let mut second_tree = first_tree.clone();
    second_tree.extend(record_for(&store, &second_edition));
    let backfilled = build(
        &store,
        &second_edition,
        Some(&lacking),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    assert!(String::from_utf8_lossy(&backfilled.files[notebook]).contains(COMMIT_TWO));
    let carried = build(
        &store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    assert_eq!(carried.files[notebook], first.files[notebook]);
    assert_eq!(
        carried,
        build(
            &store,
            &second_edition,
            Some(&first),
            &first_tree,
            &second_tree,
            COMMIT_TWO
        )
    );
    Release::from_files(carried.files).unwrap();
}

#[test]
fn a_story_folder_without_records_gets_a_notebook_that_says_so() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first_edition = edition_of(store, "2026-10-15", "a");
    let first_tree = record_for(store, &first_edition);
    let mut earlier = first_tree.clone();
    earlier.remove("editions/2026-10-15/a/notebook.json");
    earlier.remove("editions/2026-10-15/a/findings.md");
    let release = build(
        store,
        &first_edition,
        None,
        &Tree::new(),
        &earlier,
        COMMIT_ONE,
    );
    let notebook = "stories/2026-10-15-a/notebook/index.html";
    let page = String::from_utf8_lossy(&release.files[notebook]).into_owned();
    assert!(page.contains("Published before the notebook."), "{page}");
    let story =
        String::from_utf8_lossy(&release.files["stories/2026-10-15-a/index.html"]).into_owned();
    assert!(
        story.contains("href=\"/stories/2026-10-15-a/notebook/\""),
        "{story}"
    );
}

#[test]
fn a_correction_rebuilds_its_storys_notebook_and_footer_counts() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first_edition = edition_of(store, "2026-10-15", "a");
    let mut first_tree = record_for(store, &first_edition);
    let source = first_tree
        .iter()
        .find(|(path, _)| path.contains("/sources/") && path.ends_with(".json"))
        .unwrap()
        .1
        .clone();
    first_tree.insert(
        "editions/2026-10-15/a/sources/two.json".into(),
        source.clone(),
    );
    let first = build(
        store,
        &first_edition,
        None,
        &Tree::new(),
        &first_tree,
        COMMIT_ONE,
    );
    let (mut second_edition, articles) = edition_material(store, "2026-10-16", "b", None, &[]);
    let corrected = edition_correction_named(
        &mut second_edition,
        "2026-10-15-a",
        "material",
        "Gazette corrected the material statement.",
    );
    let selection =
        candidate::record_edition(store, &second_edition, &articles, &corrected).unwrap();
    let (second_edition, _) = candidate::load_edition(store, &selection).unwrap();
    let mut second_tree = first_tree.clone();
    second_tree.extend(record_for(store, &second_edition));
    let folder = "editions/2026-10-15/a";
    for (name, bytes) in [
        (
            "notice.md",
            second_edition.corrections[0].notice.as_bytes().to_vec(),
        ),
        (
            "article.json",
            first_tree[&format!("{folder}/article.json")].clone(),
        ),
        (
            "findings.md",
            gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
        ),
    ] {
        second_tree.insert(format!("{folder}/corrections/2026-10-16/{name}"), bytes);
    }
    second_tree.insert(
        format!("{folder}/article.json"),
        store.read(&second_edition.corrections[0].article).unwrap(),
    );
    second_tree.insert(format!("{folder}/sources/three.json"), source);
    let release = build(
        store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    let notebook = "stories/2026-10-15-a/notebook/index.html";
    let page = String::from_utf8_lossy(&release.files[notebook]).into_owned();
    assert!(
        page.contains("October 16, 2026. Gazette corrected the material statement. "),
        "{page}"
    );
    assert!(page.contains(">The page as first published</a>"), "{page}");
    assert!(page.contains(COMMIT_TWO), "{page}");
    let story =
        String::from_utf8_lossy(&release.files["stories/2026-10-15-a/index.html"]).into_owned();
    assert!(story.contains("· 3 sources ·"), "{story}");
}

#[test]
fn edition_notebooks_and_memos_are_backfilled_once_and_changed_folders_rebuild() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = edition_for(store, "2026-10-15", "a", None, &["brief"]);
    let (first_edition, _) = candidate::load_edition(store, &selection).unwrap();
    let mut first_tree = record_for(store, &first_edition);
    first_tree.insert(
        "editions/2026-10-15/memo.md".into(),
        gazette_fakes::harness::MEMO.as_bytes().to_vec(),
    );
    let first = build(
        store,
        &first_edition,
        None,
        &Tree::new(),
        &first_tree,
        COMMIT_ONE,
    );
    let edition_notebook = "editions/2026-10-15/notebook/index.html";
    let memo = "editions/2026-10-15/memo/index.html";
    assert!(first.files.contains_key(edition_notebook));
    assert!(first.files.contains_key(memo));
    assert!(
        !first
            .files
            .contains_key("stories/2026-10-15-brief/notebook/index.html")
    );
    let second_edition = edition_of(store, "2026-10-16", "b");
    let mut second_tree = first_tree.clone();
    second_tree.extend(record_for(store, &second_edition));
    let carried = build(
        store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    for path in [edition_notebook, memo] {
        assert_eq!(carried.files[path], first.files[path], "{path}");
    }
    assert!(
        !carried
            .files
            .contains_key("editions/2026-10-16/notebook/index.html")
    );
    let mut lacking = first.clone();
    lacking.files.remove(edition_notebook);
    lacking.files.remove(memo);
    let backfilled = build(
        store,
        &second_edition,
        Some(&lacking),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    for path in [edition_notebook, memo] {
        assert!(
            String::from_utf8_lossy(&backfilled.files[path]).contains(COMMIT_TWO),
            "{path}"
        );
    }
    // A removed record changes the brief folder, too.
    second_tree.remove("editions/2026-10-15/briefs/brief/findings.md");
    let changed = build(
        store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    let page = String::from_utf8_lossy(&changed.files[edition_notebook]);
    assert!(page.contains(COMMIT_TWO), "{page}");
    assert_eq!(changed.files[memo], first.files[memo]);
    assert_eq!(changed.files[LEAD], first.files[LEAD]);
    // An edition with findings and no briefs still has a notebook.
    second_tree.insert(
        "editions/2026-10-16/findings.md".into(),
        gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
    );
    let findings_only = build(
        store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    assert!(
        findings_only
            .files
            .contains_key("editions/2026-10-16/notebook/index.html")
    );
}

/// An empty record at a commit no delivery made, for a release built
/// without a delivery.
struct Unrecorded {
    files: Tree,
    commit: String,
    links: Links,
}

impl Unrecorded {
    fn new() -> Self {
        Self {
            files: Tree::new(),
            commit: "0".repeat(40),
            links: Links::new(
                "https://explorer.example.invalid",
                "https://seed.example.invalid",
                "rad:zGazette",
            )
            .unwrap(),
        }
    }

    fn at(&self) -> RecordAt<'_> {
        RecordAt {
            before: &self.files,
            files: &self.files,
            commit: &self.commit,
            links: &self.links,
            craft: None,
        }
    }
}

fn edition_built(store: &Store, selection: &Ref, previous: Option<&Release>) -> Release {
    let (edition, sha) = candidate::load_edition(store, selection).unwrap();
    release::build_edition(&release::EditionBuild {
        store,
        edition: &edition,
        selection_sha256: &sha,
        previous,
        base_url: "https://gazette.example.invalid",
        record: &Unrecorded::new().at(),
        printed: &Default::default(),
    })
    .unwrap()
}

#[test]
fn story_footers_count_the_edition_records_including_corrected_folders() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "old", None, &[]),
        None,
    );
    let (mut edition, mut articles) =
        edition_material(store, "2026-10-15", "lead", Some("talker"), &[]);
    let slug = Slug::new("extra").unwrap();
    articles.insert(slug.clone(), articles[&edition.lead.slug].clone());
    edition.stories.push(candidate::Placed {
        story: StoryId::of(&edition.date, &slug),
        slug,
        ..edition.lead.clone()
    });
    let corrected = edition_correction(&mut edition, "2026-10-14-old");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let (edition, sha) = candidate::load_edition(store, &selection).unwrap();
    let mut record = Unrecorded::new();
    record.files = record_for(store, &edition);
    let source = record
        .files
        .iter()
        .find(|(path, _)| path.contains("/sources/") && path.ends_with(".json"))
        .unwrap()
        .1
        .clone();
    for folder in [
        "editions/2026-10-15/lead",
        "editions/2026-10-15/talker",
        "editions/2026-10-15/extra",
        "editions/2026-10-14/old",
    ] {
        let article = if folder.ends_with("/old") {
            store.read(&edition.corrections[0].article).unwrap()
        } else {
            record.files[&format!("{folder}/article.json")].clone()
        };
        record
            .files
            .insert(format!("{folder}/article.json"), article);
        if folder.ends_with("/old") {
            record
                .files
                .insert(format!("{folder}/sources/one.json"), source.clone());
        }
        record
            .files
            .insert(format!("{folder}/sources/two.json"), source.clone());
        record.files.insert(
            format!("{folder}/interviews/reporter/transcript.md"),
            b"Answer.".to_vec(),
        );
    }
    record
        .files
        .insert("editions/2026-10-14/old/sources/three.json".into(), source);
    let release = release::build_edition(&release::EditionBuild {
        store,
        edition: &edition,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://gazette.example.invalid",
        record: &record.at(),
        printed: &Default::default(),
    })
    .unwrap();
    for (story, count) in [
        ("2026-10-15-lead", 2),
        ("2026-10-15-talker", 2),
        ("2026-10-15-extra", 2),
        ("2026-10-14-old", 3),
    ] {
        let page =
            std::str::from_utf8(&release.files[&format!("stories/{story}/index.html")]).unwrap();
        assert!(page.contains(&format!(r#"<p class="notebook"><a href="/stories/{story}/notebook/">How this story was reported</a> · {count} sources · 1 interview · checked by standards</p>"#)), "{page}");
        assert!(
            !release
                .files
                .contains_key(&format!("stories/{story}/sources/index.html"))
        );
    }
}

fn edition_correction(edition: &mut candidate::Edition, story: &str) -> BTreeMap<String, Vec<u8>> {
    edition_correction_named(edition, story, "host", "The page misnamed the host.")
}

fn edition_correction_named(
    edition: &mut candidate::Edition,
    story: &str,
    notice_id: &str,
    notice: &str,
) -> BTreeMap<String, Vec<u8>> {
    let article = json!({"title":"Corrected title", "standfirst":"Corrected standfirst.", "body":[{"type":"paragraph","text":"Corrected paragraph."}], "disclosure":"Disclosed."});
    edition.corrections.push(candidate::Corrected {
        notice_id: notice_id.into(),
        story: story.parse().unwrap(),
        article: Ref::new("unrecorded.json").unwrap(),
        article_sha256: String::new(),
        sources: vec![],
        notice: notice.into(),
    });
    BTreeMap::from([(
        notice_id.into(),
        serde_json::to_vec_pretty(&article).unwrap(),
    )])
}

#[test]
fn an_edition_refuses_conflicting_story_addresses_on_every_publication_path() {
    let mut failures = Vec::new();
    for (first, second) in [
        ("lead", "talker"),
        ("lead", "stories[0]"),
        ("talker", "stories[0]"),
        ("stories[0]", "stories[1]"),
        ("lead", "corrections[0]"),
        ("talker", "corrections[0]"),
        ("stories[0]", "corrections[0]"),
        ("corrections[0]", "corrections[1]"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let store = &Store::new(dir.path());
        let previous = edition_built(
            store,
            &edition_for(store, "2026-10-14", "old", None, &[]),
            None,
        );
        let (mut edition, mut articles) =
            edition_material(store, "2026-10-15", "lead", Some("talker"), &["brief"]);
        for name in ["one", "two"] {
            let slug = Slug::new(name).unwrap();
            articles.insert(slug.clone(), articles[&edition.lead.slug].clone());
            edition.stories.push(candidate::Placed {
                story: StoryId::of(&edition.date, &slug),
                slug,
                ..edition.lead.clone()
            });
        }
        let mut corrected = edition_correction(&mut edition, "2026-10-14-old");
        edition.corrections.push(candidate::Corrected {
            notice_id: "second".into(),
            story: "2026-10-13-another".parse().unwrap(),
            ..edition.corrections[0].clone()
        });
        corrected.insert("second".into(), corrected["host"].clone());
        let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
        let (mut edition, _) = candidate::load_edition(store, &selection).unwrap();
        let story = if second == "corrections[0]" {
            let story = edition.corrections[0].story.clone();
            match first {
                "lead" => edition.lead.story = story.clone(),
                "talker" => edition.talker.as_mut().unwrap().story = story.clone(),
                "stories[0]" => edition.stories[0].story = story.clone(),
                _ => unreachable!(),
            }
            story
        } else {
            match first {
                "lead" => edition.lead.story.clone(),
                "talker" => edition.talker.as_ref().unwrap().story.clone(),
                "stories[0]" => edition.stories[0].story.clone(),
                "corrections[0]" => edition.corrections[0].story.clone(),
                _ => unreachable!(),
            }
        };
        match second {
            "talker" => edition.talker.as_mut().unwrap().story = story.clone(),
            "stories[0]" => edition.stories[0].story = story.clone(),
            "stories[1]" => edition.stories[1].story = story.clone(),
            "corrections[0]" => edition.corrections[0].story = story.clone(),
            "corrections[1]" => edition.corrections[1].story = story.clone(),
            _ => unreachable!(),
        }
        let recorded = candidate::record_edition(store, &edition, &articles, &corrected);
        store.replace_json(&selection, &edition).unwrap();
        let sha256 = gazette::json::sha256_hex(&store.read(&selection).unwrap());
        let sealed = gazette::record::Sealed {
            reference: selection.clone(),
            sha256: sha256.clone(),
        };
        let results = [
            ("record", recorded.map(|_| ())),
            (
                "load",
                candidate::load_edition(store, &selection).map(|_| ()),
            ),
            (
                "verify",
                candidate::verify_edition(store, &sealed).map(|_| ()),
            ),
            (
                "build",
                release::build_edition(&release::EditionBuild {
                    store,
                    edition: &edition,
                    selection_sha256: &sha256,
                    previous: Some(&previous),
                    base_url: "https://gazette.example.invalid",
                    record: &Unrecorded::new().at(),
                    printed: &Default::default(),
                })
                .map(|_| ()),
            ),
        ];
        failures.extend(results.into_iter().filter_map(|(path, result)| {
            match result {
                Err(error)
                    if [story.as_str(), first, second]
                        .iter()
                        .all(|part| error.to_string().contains(part)) =>
                {
                    None
                }
                other => Some(format!("{first} and {second}, {path}: {other:?}")),
            }
        }));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn an_edition_release_is_deterministic() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = edition_for(
        store,
        "2026-10-15",
        "client-arrives",
        Some("registration-delay"),
        &["cache-rules"],
    );
    assert_eq!(
        selection.as_str(),
        "publications/candidates/edition-2026-10-15/edition.json"
    );
    let sealed = candidate::sealed_edition(store, &selection).unwrap();
    let edition = candidate::verify_edition(store, &sealed).unwrap();
    assert_eq!(
        edition.lead.article.as_str(),
        "publications/candidates/edition-2026-10-15/articles/client-arrives.json"
    );
    let article_bytes = store.read(&edition.lead.article).unwrap();
    assert_eq!(
        article_bytes,
        gazette::json::to_bytes(&Article::parse(&article_bytes).unwrap())
    );
    assert_eq!(
        edition.lead.article_sha256,
        gazette::json::sha256_hex(&article_bytes)
    );
    let first = edition_built(store, &selection, None);
    let again = edition_built(store, &selection, None);
    assert_eq!(first, again);
    assert_eq!(Release::from_files(first.files.clone()).unwrap(), first);
    assert_eq!(first.manifest.edition.as_deref(), Some("2026-10-15"));
    assert_eq!(first.page(), "stories/2026-10-15-client-arrives/index.html");
    assert!(
        !first
            .files
            .contains_key("stories/2026-10-15-cache-rules/index.html")
    );
}

#[test]
fn a_later_edition_carries_earlier_pages_and_lists_editions_newest_first() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", None, &[]),
        None,
    );
    let second = edition_built(
        store,
        &edition_for(store, "2026-10-15", "two", Some("talker"), &[]),
        Some(&first),
    );
    for path in [
        "stories/2026-10-14-one/index.html",
        "editions/2026-10-14/index.html",
    ] {
        assert_eq!(second.files[path], first.files[path], "{path}");
    }
    let feed = feed(&second);
    assert_eq!(
        feed.editions
            .iter()
            .map(|e| e.date.as_str())
            .collect::<Vec<_>>(),
        ["2026-10-15", "2026-10-14"]
    );
    assert_eq!(
        feed.editions[0].url,
        "https://gazette.example.invalid/editions/2026-10-15/"
    );
    for (name, place, date) in [
        ("two", "lead", "2026-10-15"),
        ("talker", "talker", "2026-10-15"),
        ("one", "lead", "2026-10-14"),
    ] {
        let entry = feed
            .stories
            .iter()
            .find(|e| e.url.ends_with(&format!("-{name}/")))
            .unwrap();
        assert_eq!(entry.edition.as_deref(), Some(date));
        assert_eq!(entry.place.as_deref(), Some(place));
        assert_eq!(entry.published, date);
    }
    let archive = String::from_utf8(second.files["editions/index.html"].clone()).unwrap();
    assert!(
        archive.find("/editions/2026-10-15/").unwrap()
            < archive.find("/editions/2026-10-14/").unwrap()
    );
}

#[test]
fn a_correction_keeps_the_first_date_and_reaches_the_edition_that_printed_it() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", Some("kept"), &[]),
        None,
    );
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let corrected = edition_correction(&mut edition, "2026-10-14-one");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let second = edition_built(store, &selection, Some(&first));
    let page =
        String::from_utf8(second.files["stories/2026-10-14-one/index.html"].clone()).unwrap();
    assert!(page.contains("The page misnamed the host."));
    assert!(page.contains("datetime=\"2026-10-14\""));
    assert!(page.contains("Corrected title"));
    let second_feed = feed(&second);
    let entry = second_feed
        .stories
        .iter()
        .find(|e| e.url.ends_with("/2026-10-14-one/"))
        .unwrap();
    assert_eq!(entry.published, "2026-10-14");
    assert_eq!(entry.edition.as_deref(), Some("2026-10-14"));
    assert_eq!(entry.place.as_deref(), Some("lead"));
    assert_eq!(entry.title, "Corrected title");
    let dated = String::from_utf8(second.files["editions/2026-10-14/index.html"].clone()).unwrap();
    assert!(dated.contains("Corrected title"), "{dated}");
    assert!(dated.contains("Corrected paragraph."), "{dated}");
    assert!(
        dated.contains(r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-15">October 15, 2026</time></h2><p>The page misnamed the host.</p></aside>"#),
        "{dated}"
    );
    assert!(!dated.contains("Story one"), "{dated}");
    let printed = std::str::from_utf8(&first.files["editions/2026-10-14/index.html"]).unwrap();
    let start = printed.find(r#"<article class="talker">"#).unwrap();
    let end = start + printed[start..].find("</article>").unwrap() + "</article>".len();
    assert!(dated.contains(&printed[start..end]), "{dated}");
    for (path, bytes) in &first.files {
        if ![
            "index.html",
            "feed.json",
            "release.json",
            "editions/index.html",
            "editions/2026-10-14/index.html",
            "stories/2026-10-14-one/index.html",
        ]
        .contains(&path.as_str())
        {
            assert_eq!(&second.files[path], bytes, "{path}");
        }
    }
    assert!(
        !second
            .files
            .contains_key("stories/2026-10-14-one/sources/index.html")
    );
    Release::from_files(second.files.clone()).unwrap();
}

#[test]
fn a_correction_follows_its_story_path_across_base_urls() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", None, &[]),
        None,
    );
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let corrected = edition_correction(&mut edition, "2026-10-14-one");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let (edition, sha) = candidate::load_edition(store, &selection).unwrap();
    let second = release::build_edition(&release::EditionBuild {
        store,
        edition: &edition,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://other.example.invalid",
        record: &Unrecorded::new().at(),
        printed: &Default::default(),
    })
    .unwrap();
    let dated = std::str::from_utf8(&second.files["editions/2026-10-14/index.html"]).unwrap();
    assert!(dated.contains("The page misnamed the host."), "{dated}");
    assert!(dated.contains("Corrected paragraph."), "{dated}");
    let page = std::str::from_utf8(&second.files["stories/2026-10-14-one/index.html"]).unwrap();
    assert!(page.contains(r#"datetime="2026-10-14""#), "{page}");
    let feed = feed(&second);
    let entries = feed
        .stories
        .iter()
        .filter(|entry| entry.url.ends_with("/stories/2026-10-14-one/"))
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = entries[0];
    assert_eq!(entry.published, "2026-10-14");
    assert_eq!(entry.edition.as_deref(), Some("2026-10-14"));
    assert_eq!(entry.place.as_deref(), Some("lead"));
    assert_eq!(entry.title, "Corrected title");
    assert_eq!(
        entry.url,
        "https://other.example.invalid/stories/2026-10-14-one/"
    );
}

#[test]
fn two_corrections_reach_their_blocks_on_one_dated_page() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", Some("talker"), &[]),
        None,
    );
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let mut corrected = edition_correction(&mut edition, "2026-10-14-one");
    corrected.extend(edition_correction_named(
        &mut edition,
        "2026-10-14-talker",
        "date",
        "The page gave the wrong date.",
    ));
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let second = edition_built(store, &selection, Some(&first));
    let dated = std::str::from_utf8(&second.files["editions/2026-10-14/index.html"]).unwrap();
    for (class, story, notice) in [
        ("lead", "2026-10-14-one", "The page misnamed the host."),
        (
            "talker",
            "2026-10-14-talker",
            "The page gave the wrong date.",
        ),
    ] {
        let start = dated
            .find(&format!(r#"<article class="{class}">"#))
            .unwrap();
        let block = dated[start..].split_once("</article>").unwrap().0;
        assert!(
            block.contains(&format!(r#"href="/stories/{story}/""#)),
            "{block}"
        );
        assert!(block.contains("Corrected paragraph."), "{block}");
        assert!(
            block.contains(&format!(
                r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-15">October 15, 2026</time></h2><p>{notice}</p></aside>"#
            )),
            "{block}"
        );
        assert_eq!(block.matches(r#"<aside class="correction">"#).count(), 1);
    }
    assert_eq!(dated.matches(r#"<aside class="correction">"#).count(), 2);
    Release::from_files(second.files).unwrap();
}

#[test]
fn successive_releases_carry_only_the_latest_notice_for_a_story() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", None, &[]),
        None,
    );
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let corrected = edition_correction(&mut edition, "2026-10-14-one");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let second = edition_built(store, &selection, Some(&first));
    let (mut edition, articles) = edition_material(store, "2026-10-16", "three", None, &[]);
    let corrected = edition_correction_named(
        &mut edition,
        "2026-10-14-one",
        "date",
        "The page gave the wrong date.",
    );
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let third = edition_built(store, &selection, Some(&second));
    for path in [
        "editions/2026-10-14/index.html",
        "stories/2026-10-14-one/index.html",
    ] {
        let page = std::str::from_utf8(&third.files[path]).unwrap();
        assert_eq!(page.matches(r#"<aside class="correction">"#).count(), 1);
        assert!(page.contains("The page gave the wrong date."), "{page}");
        assert!(!page.contains("The page misnamed the host."), "{page}");
        assert!(page.contains("Corrected paragraph."), "{page}");
        assert!(page.contains(r#"datetime="2026-10-14""#), "{page}");
    }
    let feed = feed(&third);
    let entry = feed
        .stories
        .iter()
        .find(|entry| entry.url.ends_with("/stories/2026-10-14-one/"))
        .unwrap();
    assert_eq!(entry.published, "2026-10-14");
    assert_eq!(entry.edition.as_deref(), Some("2026-10-14"));
    Release::from_files(third.files).unwrap();
}

#[test]
fn a_correction_the_dated_page_cannot_carry_is_refused() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", Some("kept"), &[]),
        None,
    );
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let corrected = edition_correction(&mut edition, "2026-10-14-one");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let (edition, sha) = candidate::load_edition(store, &selection).unwrap();
    for page in [
        None,
        Some(b"<!DOCTYPE html><html><body></body></html>\n".to_vec()),
    ] {
        let mut carried = first.clone();
        let path = "editions/2026-10-14/index.html";
        if let Some(page) = page {
            carried.files.insert(path.into(), page);
        } else {
            carried.files.remove(path);
        }
        let error = release::build_edition(&release::EditionBuild {
            store,
            edition: &edition,
            selection_sha256: &sha,
            previous: Some(&carried),
            base_url: "https://gazette.example.invalid",
            record: &Unrecorded::new().at(),
            printed: &Default::default(),
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("2026-10-14-one"), "{error}");
        assert!(error.contains("on 2026-10-14"), "{error}");
    }
}

#[test]
fn a_new_story_page_that_would_overwrite_a_carried_page_is_refused() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", None, &[]),
        None,
    );
    let selection = edition_for(store, "2026-10-15", "two", None, &[]);
    let (mut edition, sha) = candidate::load_edition(store, &selection).unwrap();
    edition.lead.story = "2026-10-14-one".parse().unwrap();
    let error = release::build_edition(&release::EditionBuild {
        store,
        edition: &edition,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://gazette.example.invalid",
        record: &Unrecorded::new().at(),
        printed: &Default::default(),
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("overwrite"), "{error}");
}

#[test]
fn an_edition_delivery_reaches_an_empty_target_and_is_read_back() {
    let mut desk = desk();
    let selection = edition_for(
        desk.newsroom.store(),
        "2026-10-15",
        "client-arrives",
        Some("registration-delay"),
        &["cache-rules"],
    );
    let result = deliver(&mut desk, &selection, "2026-10-15");
    let DeliveryResult::Delivered(receipted) = result else {
        panic!("{result:?}")
    };
    let receipt: publish::Receipt = desk.newsroom.store().read_json(&receipted.receipt).unwrap();
    assert_eq!(
        receipt.public.edition_url.as_deref(),
        Some(format!("{}/editions/2026-10-15/", desk.config.public_base_url).as_str())
    );
    assert_eq!(
        receipt.public.article_url,
        format!(
            "{}/stories/2026-10-15-client-arrives/index.html",
            desk.config.public_base_url
        )
    );
    for path in [
        "index.html",
        "editions/2026-10-15/index.html",
        "editions/index.html",
        "stories/2026-10-15-registration-delay/index.html",
    ] {
        assert_eq!(desk.world.public(path).0, 200, "{path}");
    }
    let dated = String::from_utf8(desk.world.public("editions/2026-10-15/index.html").1).unwrap();
    let front = String::from_utf8(desk.world.public("index.html").1).unwrap();
    assert!(dated.contains("This is the paper of"), "{dated}");
    assert!(!front.contains("This is the paper of"), "{front}");
    assert_eq!(
        desk.newsroom.record().last_receipt.as_ref(),
        Some(&receipted.receipt)
    );
    assert_eq!(
        deliver(&mut desk, &selection, "2026-10-15"),
        DeliveryResult::Delivered(receipted)
    );
    assert_eq!(desk.world.releases(), 1);
}

#[test]
fn edition_coverage_records_every_story_under_one_receipt() {
    let desk = desk();
    let store = desk.newsroom.store();
    let (mut edition, mut articles) =
        edition_material(store, "2026-10-15", "lead", Some("talker"), &["brief"]);
    let slug = Slug::new("other").unwrap();
    let story = candidate::Placed {
        slug: slug.clone(),
        story: StoryId::of(&edition.date, &slug),
        ..edition.lead.clone()
    };
    articles.insert(slug, articles[&edition.lead.slug].clone());
    edition.stories.push(story);
    let corrected = edition_correction(&mut edition, "2026-10-14-old");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let (edition, _) = candidate::load_edition(store, &selection).unwrap();
    let correction = &edition.corrections[0];
    assert_eq!(
        correction.article.as_str(),
        "publications/candidates/edition-2026-10-15/corrections/host.json"
    );
    let bytes = store.read(&correction.article).unwrap();
    assert_eq!(
        bytes,
        gazette::json::to_bytes(&Article::parse(&bytes).unwrap())
    );
    assert_eq!(correction.article_sha256, gazette::json::sha256_hex(&bytes));
    let release = edition_built(store, &selection, None);
    let feed = feed(&release);
    let entry = feed
        .stories
        .iter()
        .find(|entry| entry.url.ends_with("/2026-10-15-other/"))
        .unwrap();
    assert_eq!(entry.place.as_deref(), Some("story"));
    assert_eq!(entry.edition.as_deref(), Some("2026-10-15"));
    assert!(
        String::from_utf8(release.files["index.html"].clone())
            .unwrap()
            .contains("<section class=\"stories\"><h2>Also today</h2>")
    );
    let receipted = publish::Receipted {
        receipt: Ref::new("publications/action-test/receipt.json").unwrap(),
        release: "release-test".into(),
        page: "stories/2026-10-15-lead/index.html".into(),
        printed: Default::default(),
    };
    publish::record_edition_coverage(store, &selection, &receipted).unwrap();
    publish::record_edition_coverage(store, &selection, &receipted).unwrap();
    let coverage = Coverage::load(store).unwrap();
    assert_eq!(coverage.stories.len(), 5);
    let brief = coverage.current(&edition.briefs[0].story).unwrap();
    assert_eq!(brief.kind, VersionKind::Article);
    assert_eq!(brief.article, edition.briefs[0].article);
    assert_eq!(brief.page, "editions/2026-10-15/index.html");
    for placed in std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(&edition.stories)
    {
        let version = coverage.current(&placed.story).unwrap();
        assert_eq!(version.kind, VersionKind::Article);
        assert_eq!(version.article, placed.article);
        assert_eq!(version.sources, placed.sources);
        assert_eq!(version.receipt, receipted.receipt);
        assert_eq!(version.release, receipted.release);
        assert_eq!(version.page, format!("stories/{}/index.html", placed.story));
    }
    let correction = &edition.corrections[0];
    let version = coverage.current(&correction.story).unwrap();
    assert_eq!(version.kind, VersionKind::Correction);
    assert_eq!(version.article, correction.article);
    assert_eq!(version.sources, correction.sources);
    assert_eq!(version.receipt, receipted.receipt);
    assert_eq!(version.release, receipted.release);
    assert_eq!(version.page, "stories/2026-10-14-old/index.html");
    assert!(
        coverage
            .stories
            .iter()
            .all(|story| story.versions.len() == 1)
    );
}

#[test]
fn an_edition_checks_every_article_source_and_the_sealed_selection() {
    let desk = desk();
    let store = desk.newsroom.store();
    let (mut edition, articles) =
        edition_material(store, "2026-10-15", "lead", Some("talker"), &["brief"]);
    let corrected = edition_correction(&mut edition, "2026-10-14-old");
    let source = Ref::new("evidence/correction.json").unwrap();
    store
        .write_once(&source, b"held correction source")
        .unwrap();
    edition.corrections[0].sources.push(source.clone());
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    assert_eq!(
        candidate::record_edition(store, &edition, &articles, &corrected).unwrap(),
        selection
    );
    let sealed = candidate::sealed_edition(store, &selection).unwrap();
    let (edition, _) = candidate::load_edition(store, &selection).unwrap();
    for placed in std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(&edition.briefs)
    {
        let bytes = store.read(&placed.article).unwrap();
        store.replace(&placed.article, b"changed").unwrap();
        assert!(
            candidate::load_edition(store, &selection)
                .unwrap_err()
                .to_string()
                .contains("changed")
        );
        store.replace(&placed.article, &bytes).unwrap();
    }
    let correction = &edition.corrections[0];
    let bytes = store.read(&correction.article).unwrap();
    store.replace(&correction.article, b"changed").unwrap();
    assert!(
        candidate::load_edition(store, &selection)
            .unwrap_err()
            .to_string()
            .contains("changed")
    );
    store.replace(&correction.article, &bytes).unwrap();
    fs::remove_file(store.path(&source)).unwrap();
    assert!(candidate::load_edition(store, &selection).is_err());
    store
        .write_once(&source, b"held correction source")
        .unwrap();
    let source = &edition.lead.sources[0];
    let source_bytes = store.read(source).unwrap();
    fs::remove_file(store.path(source)).unwrap();
    assert!(candidate::load_edition(store, &selection).is_err());
    store.write_once(source, &source_bytes).unwrap();
    let mut changed = edition;
    changed.snapshot = Some(candidate::Snapshot {
        line: "Changed".into(),
        current: gazette::collect::Statistics {
            generated_at: "now".into(),
            identities: 0,
            repositories: 0,
            issues: 0,
            commits: 0,
            patches: 0,
            releases: 0,
        },
        previous: None,
    });
    store.replace_json(&selection, &changed).unwrap();
    assert!(
        candidate::verify_edition(store, &sealed)
            .unwrap_err()
            .to_string()
            .contains("changed after")
    );
}

#[test]
fn a_corrected_brief_is_reprinted_on_its_dated_page_and_stays_out_of_the_feed() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first_selection = edition_for(store, "2026-10-14", "one", None, &["short"]);
    let first = edition_built(store, &first_selection, None);
    let receipted = publish::Receipted {
        receipt: Ref::new("publications/action-first/receipt.json").unwrap(),
        release: first.id.clone(),
        page: "stories/2026-10-14-one/index.html".into(),
        printed: Default::default(),
    };
    publish::record_edition_coverage(store, &first_selection, &receipted).unwrap();
    let story: StoryId = "2026-10-14-short".parse().unwrap();
    let printed = Coverage::load(store)
        .unwrap()
        .current(&story)
        .unwrap()
        .clone();
    assert_eq!(printed.page, "editions/2026-10-14/index.html");
    let (mut edition, articles) = edition_material(store, "2026-10-15", "two", None, &[]);
    let corrected = edition_correction(&mut edition, "2026-10-14-short");
    let selection = candidate::record_edition(store, &edition, &articles, &corrected).unwrap();
    let second = edition_built(store, &selection, Some(&first));
    let dated = String::from_utf8(second.files["editions/2026-10-14/index.html"].clone()).unwrap();
    let start = dated
        .find(r#"<article class="brief" id="2026-10-14-short">"#)
        .unwrap();
    let block = dated[start..].split_once("</article>").unwrap().0;
    assert!(block.contains("<h3>Corrected title</h3>"), "{block}");
    assert!(block.contains("Corrected paragraph."), "{block}");
    assert!(
        block.contains(r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-15">October 15, 2026</time></h2><p>The page misnamed the host.</p></aside>"#),
        "{block}"
    );
    assert!(!dated.contains("Story short"), "{dated}");
    assert!(
        !second
            .files
            .keys()
            .any(|path| path.starts_with("stories/2026-10-14-short/"))
    );
    assert!(
        !feed(&second)
            .stories
            .iter()
            .any(|entry| entry.url.contains("2026-10-14-short"))
    );
    let front = String::from_utf8(second.files["index.html"].clone()).unwrap();
    assert!(
        front.contains(
            r#"<a href="/editions/2026-10-14/#2026-10-14-short">Read the corrected brief</a>"#
        ),
        "{front}"
    );
    Release::from_files(second.files.clone()).unwrap();
    let receipted = publish::Receipted {
        receipt: Ref::new("publications/action-second/receipt.json").unwrap(),
        release: second.id.clone(),
        page: "stories/2026-10-15-two/index.html".into(),
        printed: Default::default(),
    };
    publish::record_edition_coverage(store, &selection, &receipted).unwrap();
    let version = Coverage::load(store)
        .unwrap()
        .current(&story)
        .unwrap()
        .clone();
    assert_eq!(version.kind, VersionKind::Correction);
    assert_eq!(version.page, "editions/2026-10-14/index.html");
}

/// Delivers an edition led by story `a` on each date, in order.
fn deliver_editions(desk: &mut Desk, dates: &[&str]) {
    for date in dates {
        let selection = edition_for(desk.newsroom.store(), date, "a", None, &[]);
        let result = deliver(desk, &selection, date);
        assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    }
}

/// Delivers an edition led by story `a` as one imported from before the
/// notebook: its folders hold no findings and no notebook record.
fn deliver_before_the_notebook(desk: &mut Desk, date: &str) {
    let store = desk.newsroom.store().clone();
    let selection = edition_for(&store, date, "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let material = Material {
        imported: true,
        ..support::edition::material_for(&store, &edition)
    };
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        day(date),
        &material,
    )
    .unwrap();
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
}

/// Stores the memo on the newest delivered edition at days/<date>/memo.md.
fn write_memo(desk: &Desk, text: &str) -> Ref {
    let store = desk.newsroom.store();
    let selection = desk
        .newsroom
        .record()
        .publication
        .clone()
        .unwrap()
        .selection;
    let (edition, _) = candidate::load_edition(store, &selection).unwrap();
    let memo = Ref::new(format!("days/{}/memo.md", edition.date)).unwrap();
    store.write_once(&memo, text.as_bytes()).unwrap();
    memo
}

/// The memo at days/<date>/memo.md, filed by the reader's editor on Claude,
/// singling out each story with its passage.
fn memo_material<'a>(memo: &'a Ref, passages: &[(&str, &str)]) -> MemoMaterial<'a> {
    let date = memo
        .as_str()
        .strip_prefix("days/")
        .and_then(|rest| rest.strip_suffix("/memo.md"))
        .unwrap();
    MemoMaterial {
        date: day(date),
        memo,
        launched: claude(),
        singled_out: passages
            .iter()
            .map(|(id, passage)| (story(id), passage.to_string()))
            .collect(),
    }
}

fn deliver_memo(desk: &mut Desk, material: &MemoMaterial) -> DeliveryResult {
    publish::deliver_memo(&mut desk.newsroom, &desk.config, &desk.publisher, material).unwrap()
}

fn claude() -> Launched {
    Launched {
        harness: Harness::Claude,
        model: "claude-opus-5-5".into(),
    }
}

fn story(id: &str) -> StoryId {
    id.parse().unwrap()
}

#[test]
fn a_memo_appends_its_passage_to_each_story_it_singles_out_whichever_edition() {
    let mut desk = desk();
    deliver_editions(&mut desk, &["2026-10-15", "2026-10-16"]);
    let memo = write_memo(&desk, "The lead told it.\n\nThe follow-up held.\n");
    let material = MemoMaterial {
        date: day("2026-10-16"),
        memo: &memo,
        launched: claude(),
        singled_out: BTreeMap::from([
            (story("2026-10-15-a"), "The follow-up held.".into()),
            (story("2026-10-16-a"), "The lead told it.".into()),
        ]),
    };
    assert!(matches!(
        publish::deliver_memo(&mut desk.newsroom, &desk.config, &desk.publisher, &material)
            .unwrap(),
        DeliveryResult::Delivered(_)
    ));
    let record: NotebookRecord = serde_json::from_slice(
        &desk
            .world
            .record_file("main", "editions/2026-10-15/a/notebook.json"),
    )
    .unwrap();
    assert_eq!(
        record.memos,
        [MemoEntry {
            edition: day("2026-10-16"),
            harness: Harness::Claude,
            model: "claude-opus-5-5".into(),
            passage: "The follow-up held.".into()
        }]
    );
    assert!(
        desk.world
            .public("editions/2026-10-16/memo/index.html")
            .1
            .starts_with(b"<!DOCTYPE html>")
    );
    let notebook = String::from_utf8(
        desk.world
            .public("stories/2026-10-15-a/notebook/index.html")
            .1,
    )
    .unwrap();
    assert!(
        notebook.contains("<blockquote><p>The follow-up held.</p></blockquote>"),
        "{notebook}"
    );
    assert_eq!(
        desk.world.pages_log()[0],
        "Release the memo on the edition of 2026-10-16"
    );
}

#[test]
fn a_memo_on_a_story_published_before_the_notebook_writes_a_record_of_memos_alone() {
    let mut desk = desk();
    deliver_before_the_notebook(&mut desk, "2026-10-15");
    deliver_editions(&mut desk, &["2026-10-16"]);
    let path = "editions/2026-10-15/a/notebook.json";
    assert_eq!(desk.world.target.show("main", path), None);
    let memo = write_memo(&desk, "The lead told it.\n\nThe follow-up held.\n");
    let material = memo_material(
        &memo,
        &[
            ("2026-10-15-a", "The follow-up held."),
            ("2026-10-16-a", "The lead told it."),
        ],
    );
    assert!(matches!(
        deliver_memo(&mut desk, &material),
        DeliveryResult::Delivered(_)
    ));
    let value: serde_json::Value =
        serde_json::from_slice(&desk.world.record_file("main", path)).unwrap();
    assert_eq!(
        value.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["memos"]
    );
    let notebook = String::from_utf8(
        desk.world
            .public("stories/2026-10-15-a/notebook/index.html")
            .1,
    )
    .unwrap();
    assert!(notebook.contains("<blockquote><p>The follow-up held.</p></blockquote>"));
    assert!(
        notebook[notebook.find("id=\"newsroom\"").unwrap()..]
            .contains("Published before the notebook.")
    );
}

#[test]
fn a_memo_delivery_stopped_after_each_step_ends_with_one_memo_commit_one_pages_commit_and_one_receipt()
 {
    let mut desk = desk();
    deliver_editions(&mut desk, &["2026-10-15"]);
    let memo = write_memo(&desk, "The lead told it.\n");
    let material = memo_material(&memo, &[("2026-10-15-a", "The lead told it.")]);
    desk.world.target.refuse_push(true);
    pending(&deliver_memo(&mut desk, &material), "refused the push");
    desk.world.target.refuse_push(false);
    desk.world.target.hold_pull(true);
    pending(&deliver_memo(&mut desk, &material), "still serves");
    desk.world.target.hold_pull(false);
    desk.world.target.pull();
    assert!(matches!(
        deliver_memo(&mut desk, &material),
        DeliveryResult::Delivered(_)
    ));
    assert_eq!(
        desk.world
            .main_log()
            .iter()
            .filter(|subject| subject.starts_with("Memo on the edition of"))
            .count(),
        1
    );
    assert_eq!(
        desk.world
            .pages_log()
            .iter()
            .filter(|subject| subject.starts_with("Release the memo"))
            .count(),
        1
    );
    let action = desk
        .newsroom
        .record()
        .memo_publication
        .clone()
        .unwrap()
        .action;
    assert!(
        desk.world
            .newsroom
            .join(format!("publications/{action}/receipt.json"))
            .is_file()
    );
}

#[test]
fn a_memo_release_after_a_look_change_carries_the_current_look_and_relinks_its_pages() {
    let desk = desk();
    let store = desk.newsroom.store();
    let edition = edition_of(store, "2026-10-15", "a");
    let before = record_for(store, &edition);
    let mut previous = build(store, &edition, None, &Tree::new(), &before, COMMIT_ONE);
    // The edition's release was built by a works with another look.
    let links = gazette::look::head_links().into_string();
    let old = r#"<link rel="preload" href="/fonts/old-0.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-0.css">"#;
    previous
        .files
        .retain(|path, _| !gazette::look::is_look_file(path));
    previous
        .files
        .insert("site-0.css".into(), b"an earlier look".to_vec());
    previous
        .files
        .insert("fonts/old-0.woff2".into(), b"wOF2".to_vec());
    for (path, bytes) in previous.files.iter_mut() {
        if path.ends_with(".html") {
            let page = String::from_utf8(bytes.clone()).unwrap();
            assert!(page.contains(&links), "{path}");
            *bytes = page.replace(&links, old).into_bytes();
        }
    }
    let mut after = before.clone();
    after.insert(
        "editions/2026-10-15/memo.md".into(),
        b"The lead told it.\n".to_vec(),
    );
    let unrecorded = Unrecorded::new();
    let record = RecordAt {
        before: &before,
        files: &after,
        commit: COMMIT_TWO,
        links: &unrecorded.links,
        craft: None,
    };
    let build_memo = || {
        release::build_memo(&release::MemoBuild {
            previous: &previous,
            record: &record,
            date: day("2026-10-15"),
            singled_out: &[story("2026-10-15-a")],
            selection_sha256: "memo",
        })
        .unwrap()
    };
    let memo = build_memo();
    assert_eq!(build_memo(), memo);
    assert!(!memo.files.contains_key("site-0.css"));
    assert!(!memo.files.contains_key("fonts/old-0.woff2"));
    for (path, bytes) in &gazette::look::look().files {
        assert_eq!(memo.files.get(path), Some(bytes), "{path}");
    }
    for path in [
        "editions/2026-10-15/memo/index.html",
        "stories/2026-10-15-a/notebook/index.html",
        "stories/2026-10-15-a/index.html",
        "editions/2026-10-15/index.html",
        "index.html",
    ] {
        assert!(memo.files.contains_key(path), "{path}");
    }
    for (path, bytes) in &memo.files {
        if path.ends_with(".html") {
            let html = String::from_utf8(bytes.clone()).unwrap();
            assert_eq!(html.matches(&links).count(), 1, "{path}");
            assert!(!html.contains("site-0.css"), "{path}");
        }
    }
    assert_eq!(memo.manifest.article, previous.manifest.article);
    assert_eq!(memo.manifest.edition.as_deref(), Some("2026-10-15"));
    Release::from_files(memo.files.clone()).unwrap();
}

#[test]
fn a_memo_release_builds_each_notebook_the_previous_release_lacks() {
    let desk = desk();
    let store = desk.newsroom.store();
    let older_edition = edition_of(store, "2026-10-14", "old");
    let older_tree = record_for(store, &older_edition);
    let older = build(
        store,
        &older_edition,
        None,
        &Tree::new(),
        &older_tree,
        COMMIT_ONE,
    );
    let edition = edition_of(store, "2026-10-15", "a");
    let mut before = older_tree.clone();
    before.extend(record_for(store, &edition));
    let mut previous = build(
        store,
        &edition,
        Some(&older),
        &older_tree,
        &before,
        COMMIT_TWO,
    );
    // The previous release came from a works that built no notebook for the
    // earlier story, though its carried page now leads to one.
    let unrelated = "stories/2026-10-14-old/notebook/index.html";
    assert!(previous.files.remove(unrelated).is_some());
    let mut after = before.clone();
    after.insert(
        "editions/2026-10-15/memo.md".into(),
        b"The lead told it.\n".to_vec(),
    );
    let unrecorded = Unrecorded::new();
    let memo = release::build_memo(&release::MemoBuild {
        previous: &previous,
        record: &RecordAt {
            before: &before,
            files: &after,
            commit: "3333333333333333333333333333333333333333",
            links: &unrecorded.links,
            craft: None,
        },
        date: day("2026-10-15"),
        singled_out: &[story("2026-10-15-a")],
        selection_sha256: "memo",
    })
    .unwrap();
    let page = String::from_utf8(memo.files["stories/2026-10-14-old/index.html"].clone()).unwrap();
    assert!(
        page.contains(r#"href="/stories/2026-10-14-old/notebook/""#),
        "{page}"
    );
    let notebook = String::from_utf8(memo.files[unrelated].clone()).unwrap();
    assert!(notebook.contains("Story old"), "{notebook}");
    Release::from_files(memo.files.clone()).unwrap();
}

#[test]
fn a_memo_on_an_earlier_editions_brief_stores_its_passage_and_refreshes_that_edition_notebook() {
    let mut desk = desk();
    let selection = edition_for(desk.newsroom.store(), "2026-10-15", "a", None, &["short"]);
    assert!(matches!(
        deliver(&mut desk, &selection, "2026-10-15"),
        DeliveryResult::Delivered(_)
    ));
    deliver_editions(&mut desk, &["2026-10-16"]);
    let memo = write_memo(&desk, "The brief held up.\n");
    let material = memo_material(&memo, &[("2026-10-15-short", "The brief held up.")]);
    assert!(matches!(
        deliver_memo(&mut desk, &material),
        DeliveryResult::Delivered(_)
    ));
    let record: NotebookRecord = serde_json::from_slice(
        &desk
            .world
            .record_file("main", "editions/2026-10-15/briefs/short/notebook.json"),
    )
    .unwrap();
    assert!(record.roles.is_some());
    assert_eq!(
        record.memos,
        [MemoEntry {
            edition: day("2026-10-16"),
            harness: Harness::Claude,
            model: "claude-opus-5-5".into(),
            passage: "The brief held up.".into()
        }]
    );
    let notebook = String::from_utf8(
        desk.world
            .public("editions/2026-10-15/notebook/index.html")
            .1,
    )
    .unwrap();
    let brief = &notebook[notebook
        .find(r#"<article class="brief" id="2026-10-15-short">"#)
        .unwrap()..];
    assert!(
        brief.contains("<blockquote><p>The brief held up.</p></blockquote>"),
        "{notebook}"
    );
    assert!(brief.contains("/editions/2026-10-16/memo/"), "{notebook}");
}

/// The sealed edition of `date` led by `lead`, with `long_view` in the long
/// view's place.
fn long_view_edition(store: &Store, date: &str, lead: &str, long_view: &str) -> Ref {
    let (mut edition, articles) = edition_material(store, date, lead, Some(long_view), &[]);
    edition.long_view = edition.talker.take();
    candidate::record_edition(store, &edition, &articles, &BTreeMap::new()).unwrap()
}

#[test]
fn the_feed_gives_a_long_view_the_place_long_view() {
    let desk = desk();
    let store = desk.newsroom.store();
    let release = edition_built(
        store,
        &long_view_edition(store, "2026-10-15", "two", "pattern"),
        None,
    );
    let feed = feed(&release);
    for (name, place) in [("two", "lead"), ("pattern", "long-view")] {
        let entry = feed
            .stories
            .iter()
            .find(|e| e.url.ends_with(&format!("-{name}/")))
            .unwrap();
        assert_eq!(entry.place.as_deref(), Some(place), "{name}");
        assert_eq!(entry.edition.as_deref(), Some("2026-10-15"));
    }
    // The long view's story has the pages a full story has.
    let pages = |story: &str| {
        let prefix = format!("stories/{story}/");
        release
            .files
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix).map(String::from))
            .collect::<Vec<_>>()
    };
    assert!(pages("2026-10-15-pattern").contains(&"index.html".to_string()));
    assert_eq!(pages("2026-10-15-pattern"), pages("2026-10-15-two"));
    let front = std::str::from_utf8(&release.files["index.html"]).unwrap();
    assert!(
        front.contains(r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/2026-10-15-pattern/">Story pattern</a></h2>"#),
        "{front}"
    );
}

#[test]
fn an_earlier_edition_with_a_talker_is_carried_forward_unchanged() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(
        store,
        &edition_for(store, "2026-10-14", "one", Some("talker"), &[]),
        None,
    );
    let second = edition_built(
        store,
        &long_view_edition(store, "2026-10-15", "two", "pattern"),
        Some(&first),
    );
    for (path, bytes) in &first.files {
        if ![
            "index.html",
            "feed.json",
            "release.json",
            "editions/index.html",
        ]
        .contains(&path.as_str())
        {
            assert_eq!(&second.files[path], bytes, "{path}");
        }
    }
    let dated = std::str::from_utf8(&second.files["editions/2026-10-14/index.html"]).unwrap();
    assert!(dated.contains(r#"<article class="talker">"#), "{dated}");
    assert!(!dated.contains("The long view"), "{dated}");
    let feed = feed(&second);
    let talker = feed
        .stories
        .iter()
        .find(|e| e.url.ends_with("/2026-10-14-talker/"))
        .unwrap();
    assert_eq!(talker.place.as_deref(), Some("talker"));
}

#[test]
fn a_corrected_talker_is_reprinted_as_the_talker_it_was() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = edition_for(store, "2026-10-15", "one", Some("talker"), &[]);
    let first_edition = candidate::load_edition(store, &selection).unwrap().0;
    let first_tree = record_for(store, &first_edition);
    let first = build(
        store,
        &first_edition,
        None,
        &Tree::new(),
        &first_tree,
        COMMIT_ONE,
    );
    // A later edition, with a long view, corrects the earlier talker.
    let (mut second_edition, articles) =
        edition_material(store, "2026-10-16", "two", Some("pattern"), &[]);
    second_edition.long_view = second_edition.talker.take();
    let corrected = edition_correction_named(
        &mut second_edition,
        "2026-10-15-talker",
        "talker",
        "Gazette corrected the talker.",
    );
    let selection =
        candidate::record_edition(store, &second_edition, &articles, &corrected).unwrap();
    let (second_edition, _) = candidate::load_edition(store, &selection).unwrap();
    let mut second_tree = first_tree.clone();
    second_tree.extend(record_for(store, &second_edition));
    let folder = "editions/2026-10-15/talker";
    for (name, bytes) in [
        (
            "notice.md",
            second_edition.corrections[0].notice.as_bytes().to_vec(),
        ),
        (
            "article.json",
            first_tree[&format!("{folder}/article.json")].clone(),
        ),
        (
            "findings.md",
            gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
        ),
    ] {
        second_tree.insert(format!("{folder}/corrections/2026-10-16/{name}"), bytes);
    }
    second_tree.insert(
        format!("{folder}/article.json"),
        store.read(&second_edition.corrections[0].article).unwrap(),
    );
    let release = build(
        store,
        &second_edition,
        Some(&first),
        &first_tree,
        &second_tree,
        COMMIT_TWO,
    );
    let dated = std::str::from_utf8(&release.files["editions/2026-10-15/index.html"]).unwrap();
    let start = dated
        .find(r#"<article class="talker">"#)
        .unwrap_or_else(|| panic!("{dated}"));
    let block = &dated[start..start + dated[start..].find("</article>").unwrap()];
    assert!(
        block.starts_with(r#"<article class="talker"><h2><a href="/stories/2026-10-15-talker/">Corrected title</a></h2>"#),
        "{block}"
    );
    assert!(block.contains("Gazette corrected the talker."), "{block}");
    assert!(!block.contains("The long view"), "{block}");
    let talker = feed(&release)
        .stories
        .into_iter()
        .find(|entry| entry.url.ends_with("/2026-10-15-talker/"))
        .unwrap();
    assert_eq!(talker.place.as_deref(), Some("talker"));
}

/// A newsroom whose one edition, of 2026-10-15, the earlier build made with
/// a talker: delivered, and its coverage recorded as that build's press
/// recorded it.
fn written_with_a_talker() -> World {
    let mut desk = desk();
    let selection = edition_for(
        desk.newsroom.store(),
        "2026-10-15",
        "one",
        Some("talker"),
        &[],
    );
    let DeliveryResult::Delivered(receipted) = deliver(&mut desk, &selection, "2026-10-15") else {
        panic!("the earlier edition was not delivered")
    };
    publish::record_edition_coverage(desk.newsroom.store(), &selection, &receipted).unwrap();
    desk.world
}

#[test]
fn a_talker_corrected_on_a_later_day_is_reprinted_as_the_talker() {
    let world = written_with_a_talker();
    // The memo shift of 2026-10-16 asks for a correction of the earlier
    // talker; the day of 2026-10-17 makes it.
    world.plan(json!({"readers-editor": ["correct-story:talker", "default"]}));
    support::succeeded(&world.day("2026-10-16"));
    support::succeeded(&world.day("2026-10-17"));
    assert_eq!(world.result("2026-10-17")["outcome"], "published");
    let dated = String::from_utf8(world.public("editions/2026-10-15/index.html").1).unwrap();
    let start = dated
        .find(r#"<article class="talker">"#)
        .unwrap_or_else(|| panic!("{dated}"));
    let block = &dated[start..start + dated[start..].find("</article>").unwrap()];
    assert!(
        block.starts_with(r#"<article class="talker"><h2><a href="/stories/2026-10-15-talker/">"#),
        "{block}"
    );
    assert!(
        block.contains(&format!(
            r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-17">October 17, 2026</time></h2><p>{}</p></aside>"#,
            gazette_fakes::harness::PUBLIC_NOTICE.trim()
        )),
        "{block}"
    );
    assert!(!block.contains("The long view"), "{block}");
    let feed: serde_json::Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    let talker = feed["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| {
            entry["url"]
                .as_str()
                .unwrap()
                .ends_with("/2026-10-15-talker/")
        })
        .unwrap();
    assert_eq!(talker["place"], "talker");
}

#[test]
fn a_newsroom_written_with_a_talker_runs_its_next_day_on_this_build() {
    let world = written_with_a_talker();
    let dated = world.public("editions/2026-10-15/index.html").1;
    let edition = world.record_file("main", "editions/2026-10-15/edition.json");
    assert!(
        String::from_utf8_lossy(&dated).contains(r#"<article class="talker">"#),
        "{}",
        String::from_utf8_lossy(&dated)
    );
    let entries = |world: &World| -> Vec<serde_json::Value> {
        let feed: serde_json::Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
        feed["stories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry["edition"] == "2026-10-15")
            .cloned()
            .collect()
    };
    let earlier = entries(&world);
    assert!(earlier.iter().any(|entry| entry["place"] == "talker"));

    support::succeeded(&world.day("2026-10-16"));
    assert_eq!(world.result("2026-10-16")["outcome"], "published");
    assert_eq!(world.public("editions/2026-10-15/index.html").1, dated);
    assert_eq!(
        world.record_file("main", "editions/2026-10-15/edition.json"),
        edition
    );
    assert_eq!(entries(&world), earlier);
    let published =
        fs::read_to_string(world.newsroom.join("days/2026-10-16/published.md")).unwrap();
    assert!(
        published.contains("## 2026-10-15-talker\n\nThe talker of October 15, 2026: "),
        "{published}"
    );
    let front = String::from_utf8(world.public("index.html").1).unwrap();
    assert!(
        front.contains(r#"<p class="label">The long view</p>"#),
        "{front}"
    );
}
