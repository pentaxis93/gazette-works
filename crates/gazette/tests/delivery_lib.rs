mod support;

use gazette::article::Article;
use gazette::config::Config;
use gazette::coverage::{Coverage, VersionKind};
use gazette::handover::SourceDescriptor;
use gazette::ids::{EditionDate, Slug, StoryId};
use gazette::newsroom::Newsroom;
use gazette::publish::host::Host;
use gazette::publish::release::{self, Feed, Release};
use gazette::publish::{self, DeliveryResult, Publisher, candidate};
use gazette::record::DeliveryStatus;
use gazette::store::{Ref, Store};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use support::World;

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
            "gazette@record.invalid",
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

fn day(date: &str) -> EditionDate {
    date.parse().unwrap()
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

fn feed(release: &Release) -> Feed {
    serde_json::from_slice(&release.files["feed.json"]).unwrap()
}

const LEAD: &str = "stories/2026-10-15-a/index.html";
const LEAD_SOURCES: &str = "stories/2026-10-15-a/sources/index.html";

/// The edition of 2026-10-15 led by story `a`.
fn first_edition(store: &Store) -> Ref {
    edition_for(store, "2026-10-15", "a", None, &[])
}

fn deliver(desk: &mut Desk, selection: &Ref, date: &str) -> DeliveryResult {
    publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        selection,
        day(date),
    )
    .unwrap()
}

#[test]
fn a_release_archive_is_sorted_and_timeless() {
    let desk = desk();
    let store = desk.newsroom.store();
    let first = edition_built(store, &first_edition(store), None);
    assert!(first.id.starts_with("release-"));
    for path in [
        "index.html",
        "feed.json",
        "release.json",
        LEAD,
        LEAD_SOURCES,
    ] {
        assert!(first.files.contains_key(path), "{path}");
    }
    assert!(!first.manifest.files.contains_key("release.json"));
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
    let error = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        day("2026-10-16"),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("not of 2026-10-16"), "{error}");
    assert_eq!(desk.newsroom.record().publication, None);
    assert_eq!(desk.world.activations(), 0);
}

#[test]
fn a_first_delivery_refuses_a_target_that_is_not_empty() {
    let mut desk = desk();
    fs::create_dir_all(desk.world.target.root.join("releases/release-old")).unwrap();
    let selection = first_edition(desk.newsroom.store());
    let error = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &selection,
        day("2026-10-15"),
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
    let selection = first_edition(desk.newsroom.store());
    assert_eq!(
        deliver(&mut desk, &selection, "2026-10-15"),
        DeliveryResult::InFlight
    );
    assert_eq!(desk.newsroom.record().publication, None);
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
fn a_sources_page_with_changed_links_blocks_the_delivery() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    let release = edition_built(desk.newsroom.store(), &selection, None);
    let sources = String::from_utf8(release.files[LEAD_SOURCES].clone()).unwrap();
    let changed = sources.replace(
        "https://example.org/source",
        "https://example.org/different",
    );
    desk.world.target.fault(
        LEAD_SOURCES,
        gazette_fakes::target::Fault::Bytes(changed.into_bytes()),
    );
    let result = deliver(&mut desk, &selection, "2026-10-15");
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
    let error = publish::deliver(
        &mut desk.newsroom,
        &desk.config,
        &desk.publisher,
        &a,
        day("2026-10-15"),
    )
    .err()
    .unwrap()
    .to_string();
    assert!(
        error.contains(
            "the edition of 2026-10-15 comes at or before the published edition of 2026-10-16"
        ),
        "{error}"
    );
    assert_eq!(desk.world.public("index.html"), front);
}

#[test]
fn a_second_delivery_names_its_predecessor() {
    let mut desk = desk();
    let a = first_edition(desk.newsroom.store());
    let DeliveryResult::Delivered(first) = deliver(&mut desk, &a, "2026-10-15") else {
        panic!("the first delivery did not complete")
    };
    let first_page = desk.world.public(LEAD);
    let first_sources = desk.world.public(LEAD_SOURCES);
    assert_eq!(first_sources.0, 200);
    let b = edition_for(desk.newsroom.store(), "2026-10-16", "b", None, &[]);
    let DeliveryResult::Delivered(second) = deliver(&mut desk, &b, "2026-10-16") else {
        panic!("the second delivery did not complete")
    };
    let manifest: serde_json::Value =
        serde_json::from_slice(&desk.world.public("release.json").1).unwrap();
    assert_eq!(manifest["release_id"], second.release.as_str());
    assert_eq!(manifest["previous_release"], first.release.as_str());
    assert_eq!(desk.world.public(LEAD), first_page);
    assert_eq!(desk.world.public(LEAD_SOURCES), first_sources);
    let receipt: serde_json::Value = desk.newsroom.store().read_json(&second.receipt).unwrap();
    let (status, sources) = desk.world.public("stories/2026-10-16-b/sources/index.html");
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
fn a_resumed_delivery_reuses_its_prepared_release() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    desk.world.faults(json!({"in_flight": true}));
    assert_eq!(
        deliver(&mut desk, &selection, "2026-10-15"),
        DeliveryResult::InFlight
    );
    let prepared: Vec<_> = fs::read_dir(desk.world.newsroom.join("publications"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with("action-"))
        .collect();
    assert_eq!(prepared.len(), 1);
    desk.world.faults(json!({}));
    let result = deliver(&mut desk, &selection, "2026-10-15");
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    let feed: Feed = serde_json::from_slice(&desk.world.public("feed.json").1).unwrap();
    assert_eq!(feed.stories[0].published, "2026-10-15");
}

#[test]
fn a_recorded_delivery_returns_its_receipt_without_another_upload() {
    let mut desk = desk();
    let selection = first_edition(desk.newsroom.store());
    let first = deliver(&mut desk, &selection, "2026-10-15");
    let again = deliver(&mut desk, &selection, "2026-10-15");
    assert_eq!(first, again);
    assert_eq!(desk.world.activations(), 1);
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
    assert_eq!(second.source_urls(), ["https://example.org/source"]);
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
        day("2026-10-15"),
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
    let dated = String::from_utf8(desk.world.public("editions/2026-10-15/index.html").1).unwrap();
    let front = String::from_utf8(desk.world.public("index.html").1).unwrap();
    assert!(dated.contains("This is the paper of"), "{dated}");
    assert!(!front.contains("This is the paper of"), "{front}");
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
            day("2026-10-15")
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
