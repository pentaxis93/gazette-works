mod support;

use gazette::article::Article;
use gazette::config::Config;
use gazette::coverage::{Coverage, VersionKind};
use gazette::handover::SourceDescriptor;
use gazette::newsroom::Newsroom;
use gazette::publish::host::Host;
use gazette::publish::release::{self, Build, Feed, Release};
use gazette::publish::{self, DeliveryResult, Publisher, candidate};
use gazette::record::DeliveryStatus;
use gazette::store::{Ref, Store};
use serde_json::json;
use std::fs;
use support::World;
use time::Date;
use time::macros::date;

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
        host: Host::with_program(
            world.bin.join("ssh"),
            &config.ssh_destination,
            world.fake_env(),
        ),
        client: world.https_client(),
    };
    Desk {
        world,
        config,
        newsroom,
        publisher,
    }
}

fn hold_source(store: &Store) -> Ref {
    let held = Ref::new("evidence/held/one").unwrap();
    store.write_once(&held, b"captured\n").unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/source".into(),
        captured_at: "2026-09-27T00:00:00Z".into(),
        description: "The source".into(),
        file: held.to_string(),
        revision: None,
    };
    let reference = Ref::new("evidence/sources/one.json").unwrap();
    store.write_json_once(&reference, &descriptor).unwrap();
    reference
}

fn candidate_for(store: &Store, story: &str, kind: VersionKind, notice: Option<&str>) -> Ref {
    let source = hold_source(store);
    let article = json!({
        "title": format!("Story {story}"),
        "standfirst": format!("About {story}."),
        "body": [{"type": "paragraph", "text": "A paragraph.", "citations": [source.as_str()]}],
        "disclosure": "Disclosed."
    });
    let name = match kind {
        VersionKind::Article => format!("story-{story}"),
        VersionKind::Correction => format!("correction-{story}"),
    };
    candidate::record(
        store,
        &name,
        story.parse().unwrap(),
        kind,
        article.to_string().as_bytes(),
        vec![source],
        notice.map(String::from),
    )
    .unwrap()
}

#[test]
fn candidate_articles_are_stored_in_the_canonical_json_form() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = candidate_for(store, "canonical", VersionKind::Article, None);
    let (candidate, _) = candidate::load(store, &selection).unwrap();
    let bytes = store.read(&candidate.article).unwrap();
    let article = Article::parse(&bytes).unwrap();
    assert_eq!(bytes, gazette::json::to_bytes(&article));
}

fn built(store: &Store, selection: &Ref, previous: Option<&Release>, today: Date) -> Release {
    let (candidate, sha) = candidate::load(store, selection).unwrap();
    release::build(&Build {
        store,
        candidate: &candidate,
        selection_sha256: &sha,
        previous,
        base_url: "https://gazette.example.invalid",
        today,
    })
    .unwrap()
}

fn feed(release: &Release) -> Feed {
    serde_json::from_slice(&release.files["feed.json"]).unwrap()
}

#[test]
fn release_construction_is_deterministic() {
    let desk = desk();
    let store = desk.newsroom.store();
    let selection = candidate_for(store, "a", VersionKind::Article, None);
    let first = built(store, &selection, None, date!(2026 - 10 - 01));
    let again = built(store, &selection, None, date!(2026 - 10 - 01));
    assert_eq!(first.id, again.id);
    assert_eq!(first.files, again.files);
    assert!(first.id.starts_with("release-"));
    for path in [
        "index.html",
        "feed.json",
        "release.json",
        "stories/a/index.html",
        "stories/a/sources/index.html",
    ] {
        assert!(first.files.contains_key(path), "{path}");
    }
    assert!(!first.manifest.files.contains_key("release.json"));
    assert_eq!(feed(&first).stories[0].published, "2026-10-01");
    assert_eq!(
        feed(&first).stories[0].url,
        "https://gazette.example.invalid/stories/a/"
    );
    assert_eq!(release::archive(&first), release::archive(&again));
    let bytes = release::archive(&first);
    let mut archive = tar::Archive::new(bytes.as_slice());
    let entries: Vec<(String, u32, u64)> = archive
        .entries()
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.path().unwrap().to_string_lossy().into_owned(),
                entry.header().mode().unwrap(),
                entry.header().mtime().unwrap(),
            )
        })
        .collect();
    let mut sorted = entries.clone();
    sorted.sort();
    assert_eq!(entries, sorted);
    assert!(
        entries
            .iter()
            .all(|(_, mode, mtime)| *mode == 0o644 && *mtime == 0)
    );
}

#[test]
fn a_later_release_carries_earlier_pages_and_orders_the_feed_newest_first() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = built(
        store,
        &candidate_for(store, "a", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
    let second = built(
        store,
        &candidate_for(store, "b", VersionKind::Article, None),
        Some(&first),
        date!(2026 - 10 - 02),
    );
    assert_eq!(
        second.files["stories/a/index.html"],
        first.files["stories/a/index.html"]
    );
    assert_eq!(first.sources_page(), "stories/a/sources/index.html");
    assert_eq!(
        second.files["stories/a/sources/index.html"],
        first.files["stories/a/sources/index.html"]
    );
    assert_eq!(first.source_urls(), ["https://example.org/source"]);
    assert_eq!(second.source_urls(), ["https://example.org/source"]);
    let urls: Vec<String> = feed(&second)
        .stories
        .into_iter()
        .map(|story| story.url)
        .collect();
    assert_eq!(
        urls,
        [
            "https://gazette.example.invalid/stories/b/",
            "https://gazette.example.invalid/stories/a/"
        ]
    );
    assert_eq!(
        second.manifest.previous_release.as_deref(),
        Some(first.id.as_str())
    );
    let home = String::from_utf8(second.files["index.html"].clone()).unwrap();
    assert!(home.find("Story b").unwrap() < home.find("Story a").unwrap());
}

#[test]
fn a_correction_keeps_the_first_date_and_replaces_its_page() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = built(
        store,
        &candidate_for(store, "a", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
    let correction = candidate_for(
        store,
        "a",
        VersionKind::Correction,
        Some("The page misnamed the host."),
    );
    let corrected = built(store, &correction, Some(&first), date!(2026 - 10 - 05));
    let page = String::from_utf8(corrected.files["stories/a/index.html"].clone()).unwrap();
    assert!(page.contains("The page misnamed the host."));
    assert!(page.contains(r#"datetime="2026-10-01""#));
    let stories = feed(&corrected).stories;
    assert_eq!(stories.len(), 1);
    assert_eq!(stories[0].published, "2026-10-01");
}

#[test]
fn a_new_page_that_would_overwrite_a_different_preserved_file_is_refused() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut first = built(
        store,
        &candidate_for(store, "a", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
    let stylesheet = gazette::render::stylesheet_name();
    first
        .files
        .insert(stylesheet, b"another stylesheet".to_vec());
    let (candidate, sha) = candidate::load(
        store,
        &candidate_for(store, "b", VersionKind::Article, None),
    )
    .unwrap();
    let error = release::build(&Build {
        store,
        candidate: &candidate,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://gazette.example.invalid",
        today: date!(2026 - 10 - 02),
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("overwrite"), "{error}");
}

#[test]
fn an_ordinary_article_cannot_replace_an_existing_story_page() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first_selection = candidate_for(store, "same", VersionKind::Article, None);
    let first = built(store, &first_selection, None, date!(2026 - 10 - 01));
    let source = hold_source(store);
    let changed_article = json!({
        "title": "A different article",
        "standfirst": "A different standfirst.",
        "body": [{"type": "paragraph", "text": "A different paragraph.", "citations": [source.as_str()]}],
        "disclosure": "Disclosed."
    });
    let second_selection = candidate::record(
        store,
        "story-same-again",
        "same".parse().unwrap(),
        VersionKind::Article,
        changed_article.to_string().as_bytes(),
        vec![source],
        None,
    )
    .unwrap();
    let (candidate, sha) = candidate::load(store, &second_selection).unwrap();
    let error = release::build(&Build {
        store,
        candidate: &candidate,
        selection_sha256: &sha,
        previous: Some(&first),
        base_url: "https://gazette.example.invalid",
        today: date!(2026 - 10 - 02),
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("overwrite"), "{error}");
}

#[test]
fn a_release_manifest_must_name_a_file_it_contains_as_its_article() {
    let desk = desk();
    let store = desk.newsroom.store();
    let release = built(
        store,
        &candidate_for(store, "missing", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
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
fn the_first_delivery_reaches_an_empty_target_and_is_read_back() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    let DeliveryResult::Delivered(receipted) = result else {
        panic!("{result:?}")
    };
    let current = fs::read_link(desk.world.target.root.join("current")).unwrap();
    assert_eq!(
        current.file_name().unwrap().to_string_lossy(),
        receipted.release
    );
    let (status, page) = desk.world.public("stories/a/index.html");
    assert_eq!(status, 200);
    assert!(String::from_utf8(page).unwrap().contains("Story a"));
    let (status, sources) = desk.world.public("stories/a/sources/index.html");
    assert_eq!(status, 200);
    assert_eq!(
        release::source_urls(&sources),
        ["https://example.org/source"]
    );
    let record = desk.newsroom.record();
    assert_eq!(record.last_receipt.as_ref(), Some(&receipted.receipt));
    assert_eq!(
        record.publication.as_ref().unwrap().status,
        DeliveryStatus::Delivered
    );
    let receipt: serde_json::Value = desk.newsroom.store().read_json(&receipted.receipt).unwrap();
    assert!(receipt["verified_at"].is_string());
    assert_eq!(
        receipt["public"]["source_urls"],
        json!(release::source_urls(&sources))
    );
    publish::record_coverage(desk.newsroom.store(), &selection, &receipted).unwrap();
    let coverage = Coverage::load(desk.newsroom.store()).unwrap();
    assert_eq!(
        coverage.current(&"a".parse().unwrap()).unwrap().release,
        receipted.release
    );
}

#[test]
fn a_first_delivery_refuses_a_target_that_is_not_empty() {
    let mut desk = desk();
    fs::create_dir_all(desk.world.target.root.join("releases/release-old")).unwrap();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let error = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("empty"), "{error}");
    assert_eq!(desk.newsroom.record().publication, None);
    assert_eq!(desk.world.activations(), 0);
}

#[test]
fn an_in_flight_target_records_nothing() {
    let mut desk = desk();
    desk.world.faults(json!({"in_flight": true}));
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    assert_eq!(result, DeliveryResult::InFlight);
    assert_eq!(desk.newsroom.record().publication, None);
}

#[test]
fn a_readback_mismatch_blocks_the_delivery() {
    let mut desk = desk();
    desk.world.target.fault(
        "stories/a/index.html",
        gazette_fakes::target::Fault::Bytes(b"tampered".to_vec()),
    );
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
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
fn a_sources_page_with_changed_links_blocks_the_delivery() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let release = built(
        desk.newsroom.store(),
        &selection,
        None,
        date!(2026 - 10 - 01),
    );
    let sources = String::from_utf8(release.files["stories/a/sources/index.html"].clone()).unwrap();
    let changed = sources.replace(
        "https://example.org/source",
        "https://example.org/different",
    );
    desk.world.target.fault(
        "stories/a/sources/index.html",
        gazette_fakes::target::Fault::Bytes(changed.into_bytes()),
    );
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    assert!(
        matches!(result, DeliveryResult::Blocked(ref reason) if reason.contains("sources/index.html") && reason.contains("links different sources")),
        "{result:?}"
    );
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Blocked
    );
    assert_eq!(desk.newsroom.record().last_receipt, None);
}

#[test]
fn an_unverifiable_readback_leaves_the_delivery_uncertain() {
    let mut desk = desk();
    desk.world.target.fault(
        "stories/a/index.html",
        gazette_fakes::target::Fault::Failure,
    );
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    assert!(matches!(result, DeliveryResult::Uncertain(_)), "{result:?}");
    assert_eq!(
        desk.newsroom.record().publication.as_ref().unwrap().status,
        DeliveryStatus::Uncertain
    );
}

#[test]
fn a_second_delivery_names_its_predecessor() {
    let mut desk = desk();
    let a = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let DeliveryResult::Delivered(first) = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &a,
        date!(2026 - 10 - 01),
    )
    .unwrap() else {
        panic!("the first delivery did not complete")
    };
    let first_page = desk.world.public("stories/a/index.html");
    let first_sources = desk.world.public("stories/a/sources/index.html");
    assert_eq!(first_sources.0, 200);
    let b = candidate_for(desk.newsroom.store(), "b", VersionKind::Article, None);
    let DeliveryResult::Delivered(second) = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &b,
        date!(2026 - 10 - 02),
    )
    .unwrap() else {
        panic!("the second delivery did not complete")
    };
    let manifest: serde_json::Value =
        serde_json::from_slice(&desk.world.public("release.json").1).unwrap();
    assert_eq!(manifest["release_id"], second.release.as_str());
    assert_eq!(manifest["previous_release"], first.release.as_str());
    assert_eq!(desk.world.public("stories/a/index.html"), first_page);
    assert_eq!(
        desk.world.public("stories/a/sources/index.html"),
        first_sources
    );
    let receipt: serde_json::Value = desk.newsroom.store().read_json(&second.receipt).unwrap();
    let (status, sources) = desk.world.public("stories/b/sources/index.html");
    assert_eq!(status, 200);
    assert_eq!(
        release::source_urls(&sources),
        ["https://example.org/source"]
    );
    assert_eq!(
        receipt["public"]["source_urls"],
        json!(release::source_urls(&sources))
    );
    assert_eq!(desk.world.activations(), 2);
}

#[test]
fn a_delivery_resumed_on_a_later_day_reuses_its_prepared_release() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    desk.world.faults(json!({"in_flight": true}));
    let waiting = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    assert_eq!(waiting, DeliveryResult::InFlight);
    desk.world.faults(json!({}));
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 03),
    )
    .unwrap();
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    let feed: Feed = serde_json::from_slice(&desk.world.public("feed.json").1).unwrap();
    assert_eq!(feed.stories[0].published, "2026-10-01");
}

#[test]
fn a_recorded_delivery_returns_its_receipt_without_another_upload() {
    let mut desk = desk();
    let selection = candidate_for(desk.newsroom.store(), "a", VersionKind::Article, None);
    let first = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    let again = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 01),
    )
    .unwrap();
    assert_eq!(first, again);
    assert_eq!(desk.world.activations(), 1);
}

#[test]
fn a_retained_release_keeps_its_story_and_its_embedded_sources() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut retained = built(
        store,
        &candidate_for(store, "a", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
    let page = br#"<html><body><h1>Story a</h1><h2>Sources</h2><a class="source" href="https://example.org/retained">Retained source</a><h2>Uncertainty</h2><p>U</p></body></html>"#.to_vec();
    retained
        .files
        .insert("stories/a/index.html".into(), page.clone());
    retained.files.remove("stories/a/sources/index.html");
    retained
        .manifest
        .files
        .remove("stories/a/sources/index.html");
    retained.manifest.files.insert(
        "stories/a/index.html".into(),
        gazette::json::sha256_hex(&page),
    );
    retained.files.insert(
        "release.json".into(),
        gazette::json::to_bytes(&retained.manifest),
    );
    let retained = Release::from_files(retained.files).unwrap();
    assert_eq!(retained.source_urls(), ["https://example.org/retained"]);
    let second = built(
        store,
        &candidate_for(store, "b", VersionKind::Article, None),
        Some(&retained),
        date!(2026 - 10 - 02),
    );
    assert_eq!(second.files["stories/a/index.html"], page);
    assert!(!second.files.contains_key("stories/a/sources/index.html"));
    assert_eq!(second.source_urls(), ["https://example.org/source"]);
}

#[test]
fn a_correction_updates_its_sources_page() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = built(
        store,
        &candidate_for(store, "a", VersionKind::Article, None),
        None,
        date!(2026 - 10 - 01),
    );
    let article = json!({
        "title": "Corrected title", "standfirst": "S",
        "body": [{"type": "paragraph", "text": "Corrected."}],
        "disclosure": "D"
    });
    let selection = candidate::record(
        store,
        "corrected-sources",
        "a".parse().unwrap(),
        VersionKind::Correction,
        article.to_string().as_bytes(),
        vec![],
        Some("The source did not establish the claim.".into()),
    )
    .unwrap();
    let corrected = built(store, &selection, Some(&first), date!(2026 - 10 - 05));
    assert!(corrected.source_urls().is_empty());
    let sources =
        String::from_utf8(corrected.files["stories/a/sources/index.html"].clone()).unwrap();
    assert!(sources.contains("Sources for Corrected title"));
    assert!(!sources.contains("https://example.org/source"));
}
