mod support;

use gazette::article::Article;
use gazette::config::Config;
use gazette::coverage::{Coverage, VersionKind};
use gazette::handover::SourceDescriptor;
use gazette::ids::{EditionDate, Slug, StoryId};
use gazette::newsroom::Newsroom;
use gazette::publish::host::Host;
use gazette::publish::release::{self, Build, Feed, Release};
use gazette::publish::{self, DeliveryResult, Publisher, candidate};
use gazette::record::DeliveryStatus;
use gazette::store::{Ref, Store};
use serde_json::json;
use std::collections::BTreeMap;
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

fn edition_for(
    store: &Store,
    date: &str,
    lead: &str,
    talker: Option<&str>,
    briefs: &[&str],
) -> Ref {
    let (edition, articles) = edition_material(store, date, lead, talker, briefs);
    candidate::record_edition(store, &edition, &articles, &BTreeMap::new()).unwrap()
}

fn edition_material(
    store: &Store,
    date: &str,
    lead: &str,
    talker: Option<&str>,
    briefs: &[&str],
) -> (candidate::Edition, BTreeMap<Slug, Vec<u8>>) {
    let date: EditionDate = date.parse().unwrap();
    let source = hold_source(store);
    let mut articles = BTreeMap::new();
    let mut placed = |name: &str| {
        let slug = Slug::new(name).unwrap();
        articles.insert(slug.clone(), serde_json::to_vec_pretty(&json!({
            "title":format!("Story {name}"), "standfirst":format!("About {name}."),
            "body":[{"type":"paragraph","text":"A paragraph.","citations":[source.as_str()]}], "disclosure":"Disclosed."
        })).unwrap());
        candidate::Placed {
            story: StoryId::of(&date, &slug),
            slug,
            article: Ref::new("unrecorded.json").unwrap(),
            article_sha256: String::new(),
            sources: vec![source.clone()],
        }
    };
    let edition = candidate::Edition {
        date,
        lead: placed(lead),
        talker: talker.map(&mut placed),
        stories: vec![],
        briefs: briefs.iter().map(|s| placed(s)).collect(),
        snapshot: None,
        corrections: vec![],
    };
    (edition, articles)
}

fn edition_built(store: &Store, selection: &Ref, previous: Option<&Release>) -> Release {
    let (edition, sha) = candidate::load_edition(store, selection).unwrap();
    release::build_edition(&release::EditionBuild {
        store,
        edition: &edition,
        selection_sha256: &sha,
        previous,
        base_url: "https://gazette.example.invalid",
    })
    .unwrap()
}

fn edition_correction(edition: &mut candidate::Edition, story: &str) -> BTreeMap<String, Vec<u8>> {
    let article = json!({"title":"Corrected title", "standfirst":"Corrected standfirst.", "body":[{"type":"paragraph","text":"Corrected paragraph."}], "disclosure":"Disclosed."});
    edition.corrections.push(candidate::Corrected {
        notice_id: "host".into(),
        story: story.parse().unwrap(),
        article: Ref::new("unrecorded.json").unwrap(),
        article_sha256: String::new(),
        sources: vec![],
        notice: "The page misnamed the host.".into(),
    });
    BTreeMap::from([("host".into(), serde_json::to_vec_pretty(&article).unwrap())])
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
    assert_eq!(release::archive(&first), release::archive(&again));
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
        "stories/2026-10-14-one/sources/index.html",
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
fn a_correction_in_an_edition_keeps_the_first_date_and_replaces_only_its_page() {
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
    for (path, bytes) in &first.files {
        if ![
            "index.html",
            "feed.json",
            "release.json",
            "editions/index.html",
            "stories/2026-10-14-one/index.html",
            "stories/2026-10-14-one/sources/index.html",
        ]
        .contains(&path.as_str())
        {
            assert_eq!(&second.files[path], bytes, "{path}");
        }
    }
    assert!(
        release::source_urls(&second.files["stories/2026-10-14-one/sources/index.html"]).is_empty()
    );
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
    let result = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        date!(2026 - 10 - 16),
    )
    .unwrap();
    let DeliveryResult::Delivered(receipted) = result else {
        panic!("{result:?}")
    };
    let receipt: publish::Receipt = desk.newsroom.store().read_json(&receipted.receipt).unwrap();
    assert_eq!(
        receipt.public.edition_url.as_deref(),
        Some(format!("{}/editions/2026-10-15/", desk.config.public_base_url).as_str())
    );
    assert_eq!(receipt.public.source_urls, ["https://example.org/source"]);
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
        "stories/2026-10-15-client-arrives/sources/index.html",
    ] {
        assert_eq!(desk.world.public(path).0, 200, "{path}");
    }
    assert_eq!(
        desk.world.public("index.html").1,
        desk.world.public("editions/2026-10-15/index.html").1
    );
    assert_eq!(
        desk.newsroom.record().last_receipt.as_ref(),
        Some(&receipted.receipt)
    );
    assert_eq!(
        publish::deliver(
            &mut desk.newsroom,
            &desk.config,
            &desk.publisher,
            &selection,
            date!(2026 - 10 - 17)
        )
        .unwrap(),
        DeliveryResult::Delivered(receipted)
    );
    assert_eq!(desk.world.activations(), 1);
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
    };
    publish::record_edition_coverage(store, &selection, &receipted).unwrap();
    publish::record_edition_coverage(store, &selection, &receipted).unwrap();
    let coverage = Coverage::load(store).unwrap();
    assert_eq!(coverage.stories.len(), 4);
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
fn an_article_release_after_an_edition_keeps_the_edition_archive_index() {
    let desk = desk();
    let store = desk.newsroom.store();
    let edition = edition_built(
        store,
        &edition_for(store, "2026-10-15", "lead", None, &[]),
        None,
    );
    let article = built(
        store,
        &candidate_for(store, "later", VersionKind::Article, None),
        Some(&edition),
        date!(2026 - 10 - 16),
    );
    assert_eq!(
        article.files.get("editions/index.html"),
        edition.files.get("editions/index.html")
    );
    assert_eq!(feed(&article).editions, feed(&edition).editions);
}
