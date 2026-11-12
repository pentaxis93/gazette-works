//! Delivery through the binary: the release, its readback and its statuses.

mod support;

use gazette_fakes::harness::TITLE;
use gazette_fakes::target::Fault;
use serde_json::Value;
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";

fn page() -> String {
    format!("stories/{DATE}-client-arrives/index.html")
}

#[test]
fn the_first_delivery_publishes_the_edition_the_feed_and_the_manifest() {
    let world = World::new();
    succeeded(&world.day(DATE));
    let feed: Value = serde_json::from_slice(&world.public("feed.json").1).unwrap();
    assert_eq!(
        feed["stories"][0]["url"],
        format!("{}/stories/{DATE}-client-arrives/", world.target.url())
    );
    assert_eq!(feed["stories"][0]["published"], DATE);
    let manifest: Value = serde_json::from_slice(&world.public("release.json").1).unwrap();
    assert_eq!(manifest["article"], page());
    assert_eq!(manifest["edition"], DATE);
    assert_eq!(world.public(&format!("editions/{DATE}/index.html")).0, 200);
    let receipt = world.record()["last_receipt"].as_str().unwrap().to_string();
    let receipt: Value = serde_json::from_slice(&world.read(&receipt)).unwrap();
    assert_eq!(receipt["release_id"], manifest["previous_release"]);
    assert_eq!(
        receipt["public"]["edition_url"],
        format!("{}/editions/{DATE}/", world.target.url())
    );
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let world = World::new();
    world
        .target
        .fault(&page(), Fault::Bytes(b"tampered".to_vec()));
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("blocked"), "{}", stderr(&output));
    let record = world.record();
    assert_eq!(record["publication"]["status"], "blocked");
    assert_eq!(
        record["day"]["done"]["finish-1"]["decision"]["decision"],
        "makeup"
    );
    assert!(record["day"]["done"].get("press").is_none());
    assert!(!world.tasks().contains(&"readers-editor".to_string()));
}

/// Runs the day until Gazette's node refuses the press's push, then lets the
/// node accept pushes again.
fn stop_before_delivery(world: &World) {
    world.target.refuse_push(true);
    let output = world.day(DATE);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains("pending"), "{}", stderr(&output));
    world.target.refuse_push(false);
}

fn candidate(world: &World) -> std::path::PathBuf {
    let record = world.record();
    let reference = record["day"]["done"]["finish-1"]["decision"]["candidate"]["ref"]
        .as_str()
        .unwrap();
    world.newsroom.join(reference)
}

#[test]
fn an_unresolved_delivery_exits_1_once_per_command_without_a_second_release() {
    let world = World::new();
    world
        .target
        .fault(&page(), Fault::Bytes(b"tampered".to_vec()));
    for _ in 0..2 {
        let output = world.day(DATE);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert_eq!(stderr(&output).matches("gazette:").count(), 1);
        assert_eq!(world.releases(), 1);
        assert_eq!(world.main_log(), [format!("Edition of {DATE}")]);
    }
}

#[test]
fn an_article_replaced_after_its_makeup_does_not_reach_the_page() {
    let world = World::new();
    stop_before_delivery(&world);
    let returned = world.newsroom.join(format!(
        "days/{DATE}/tasks/writer-client-arrives-1/attempt-1/output/article.json"
    ));
    let text = std::fs::read_to_string(&returned).unwrap();
    assert!(text.contains(TITLE));
    std::fs::write(&returned, text.replace(TITLE, "A title nobody approved.")).unwrap();

    succeeded(&world.day(DATE));
    let page = String::from_utf8(world.public(&page()).1).unwrap();
    assert!(page.contains(TITLE), "{page}");
    assert!(!page.contains("A title nobody approved."), "{page}");
}

#[test]
fn a_replaced_sealed_article_is_refused_before_it_reaches_the_target() {
    let world = World::new();
    stop_before_delivery(&world);
    let article = candidate(&world)
        .with_file_name("articles")
        .join("client-arrives.json");
    let text = std::fs::read_to_string(&article).unwrap();
    std::fs::write(&article, text.replace(TITLE, "A title nobody approved.")).unwrap();

    let refused = world.day(DATE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("the article publications/candidates/"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.releases(), 0);
    assert!(world.main_log().is_empty());
    assert_eq!(world.record()["publication"]["status"], "pending");
}

#[test]
fn a_replaced_edition_is_refused_before_it_reaches_the_target() {
    let world = World::new();
    stop_before_delivery(&world);
    let path = candidate(&world);
    assert!(path.ends_with(format!("edition-{DATE}/edition.json")));
    let mut changed: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    changed["long_view"] = Value::Null;
    std::fs::write(&path, gazette::json::to_bytes(&changed)).unwrap();

    let refused = world.day(DATE);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("edition.json changed after it was recorded"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.releases(), 0);
    assert!(world.main_log().is_empty());
    assert_eq!(world.record()["publication"]["status"], "pending");
}
