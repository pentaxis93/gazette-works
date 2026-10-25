mod support;

use gazette::coverage::{Coverage, Story, Version, VersionKind};
use gazette::handover::SourceDescriptor;
use gazette::ids::{Slug, StoryId};
use gazette::json;
use gazette::paper::export::{self, Material, PublicEdition};
use gazette::publish::candidate::{self, Corrected};
use gazette::store::{Ref, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use support::edition::{edition_for, edition_material};

#[test]
fn an_edition_exports_its_record_articles_sources_interviews_and_statistics_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let (mut edition, mut articles) = edition_material(&store, "2026-10-15", "a", None, &["short"]);
    edition.briefs[0].sources.clear();
    let slug = Slug::new("short").unwrap();
    let mut brief: serde_json::Value = serde_json::from_slice(&articles[&slug]).unwrap();
    brief["body"][0]
        .as_object_mut()
        .unwrap()
        .remove("citations");
    articles.insert(slug, json::to_bytes(&brief));
    let selection =
        candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let interview = output.join("interviews/weforge");
    fs::create_dir_all(interview.join("checkout")).unwrap();
    fs::create_dir_all(interview.join("agent")).unwrap();
    for (name, bytes) in [
        (gazette::interview::MARKER, "gazette.interview/1\n"),
        ("questions.md", "What changed?\n"),
        ("transcript.md", "The answer.\n"),
        ("checkout/private.rs", "private checkout"),
        ("agent/stdout.jsonl", "private transcript"),
        ("notes.md", "private notes"),
    ] {
        fs::write(interview.join(name), bytes).unwrap();
    }
    fs::create_dir_all(output.join("interviews/unmarked")).unwrap();
    fs::write(output.join("interviews/unmarked/questions.md"), "private").unwrap();
    fs::write(output.join("reporting.md"), "private reporting").unwrap();
    for path in [
        "statistics/codebook.md",
        "statistics/collections.jsonl",
        "statistics/ledger/2026-10.jsonl",
        "statistics/state/2026-10.jsonl",
        "statistics/cursor.json",
        "notes.md",
        "killed/article.json",
    ] {
        store
            .write_once(&Ref::new(path).unwrap(), path.as_bytes())
            .unwrap();
    }
    std::os::unix::fs::symlink(
        dir.path().join("notes.md"),
        dir.path().join("statistics/link.md"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("killed"),
        dir.path().join("statistics/linked-directory"),
    )
    .unwrap();
    let material = Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(Slug::new("a").unwrap(), vec![output])]),
        imported: false,
    };
    let tree = export::edition_files(&material).unwrap();
    let descriptor = store.read(&edition.lead.sources[0]).unwrap();
    let descriptor_hash = json::sha256_hex(&descriptor);
    let capture_hash = json::sha256_hex(b"captured\n");
    let source_base = "editions/2026-10-15/a/sources";
    let expected: BTreeSet<String> = [
        "editions/2026-10-15/edition.json",
        "editions/2026-10-15/a/article.json",
        "editions/2026-10-15/a/interviews/weforge/questions.md",
        "editions/2026-10-15/a/interviews/weforge/transcript.md",
        "editions/2026-10-15/briefs/short/brief.json",
        "statistics/codebook.md",
        "statistics/collections.jsonl",
        "statistics/ledger/2026-10.jsonl",
        "statistics/state/2026-10.jsonl",
    ]
    .into_iter()
    .map(String::from)
    .chain([
        format!("{source_base}/{descriptor_hash}.json"),
        format!("{source_base}/{capture_hash}"),
    ])
    .collect();
    assert_eq!(tree.keys().cloned().collect::<BTreeSet<_>>(), expected);
    assert!(tree.keys().all(|key| {
        !["checkout", "agent", "cursor", "findings"]
            .iter()
            .any(|word| key.contains(word))
    }));
    let record_bytes = &tree["editions/2026-10-15/edition.json"];
    let record: PublicEdition = serde_json::from_slice(record_bytes).unwrap();
    assert_eq!(record.date, edition.date);
    assert_eq!(record.lead.story.as_str(), "2026-10-15-a");
    assert_eq!(record.lead.slug.as_str(), "a");
    assert_eq!(record.briefs[0].slug.as_str(), "short");
    assert!(!record.imported);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(record_bytes).unwrap(),
        serde_json::json!({
            "date": "2026-10-15",
            "lead": {"story": "2026-10-15-a", "slug": "a"},
            "talker": null, "stories": [],
            "briefs": [{"story": "2026-10-15-short", "slug": "short"}],
            "corrections": [],
        })
    );
    assert_eq!(
        tree["editions/2026-10-15/a/article.json"],
        store.read(&edition.lead.article).unwrap()
    );
    assert_eq!(
        tree["editions/2026-10-15/briefs/short/brief.json"],
        store.read(&edition.briefs[0].article).unwrap()
    );
    let exported: SourceDescriptor =
        serde_json::from_slice(&tree[&format!("{source_base}/{descriptor_hash}.json")]).unwrap();
    let mut expected: SourceDescriptor = serde_json::from_slice(&descriptor).unwrap();
    expected.file = capture_hash.clone();
    assert_eq!(exported, expected);
    assert_eq!(
        tree[&format!("{source_base}/{descriptor_hash}.json")],
        json::to_bytes(&expected)
    );
    assert_eq!(
        tree[&format!("{source_base}/{capture_hash}")],
        b"captured\n"
    );
    assert_eq!(
        tree["editions/2026-10-15/a/interviews/weforge/questions.md"],
        b"What changed?\n"
    );
    assert_eq!(
        tree["editions/2026-10-15/a/interviews/weforge/transcript.md"],
        b"The answer.\n"
    );
    for (path, bytes) in export::statistics_files(&store).unwrap() {
        assert_eq!(bytes, path.as_bytes());
        assert_eq!(tree[&path], bytes);
    }
}

#[test]
fn an_import_records_every_placement_and_the_correction_notice() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let (mut edition, mut articles) =
        edition_material(&store, "2026-10-15", "a", Some("talker"), &["short"]);
    let slug = Slug::new("other").unwrap();
    articles.insert(slug.clone(), articles[&edition.lead.slug].clone());
    edition.stories.push(candidate::Placed {
        story: "2026-10-15-other".parse().unwrap(),
        slug,
        ..edition.lead.clone()
    });
    edition.corrections.push(Corrected {
        notice_id: "host".into(),
        story: "2026-10-14-old".parse().unwrap(),
        article: Ref::new("unused.json").unwrap(),
        article_sha256: String::new(),
        sources: vec![],
        notice: "The host is corrected.".into(),
    });
    let corrected = BTreeMap::from([("host".into(), articles[&edition.lead.slug].clone())]);
    let selection = candidate::record_edition(&store, &edition, &articles, &corrected).unwrap();
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let tree = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::new(),
        imported: true,
    })
    .unwrap();
    let record: PublicEdition =
        serde_json::from_slice(&tree["editions/2026-10-15/edition.json"]).unwrap();
    assert!(record.imported);
    assert_eq!(record.talker.unwrap().story.as_str(), "2026-10-15-talker");
    assert_eq!(record.stories[0].story.as_str(), "2026-10-15-other");
    assert_eq!(record.corrections[0].notice, "host");
    assert_eq!(record.corrections[0].story.as_str(), "2026-10-14-old");
    for path in [
        "talker/article.json",
        "other/article.json",
        "briefs/short/brief.json",
    ] {
        assert!(tree.contains_key(&format!("editions/2026-10-15/{path}")));
    }
    let held = store.read(&edition.briefs[0].sources[0]).unwrap();
    assert!(tree.contains_key(&format!(
        "editions/2026-10-15/briefs/short/sources/{}.json",
        json::sha256_hex(&held)
    )));
    assert!(tree.keys().all(|path| !path.ends_with("findings.md")));
    assert!(export::statistics_files(&store).unwrap().is_empty());
}

#[test]
fn the_statistics_export_takes_only_the_record_files_the_codebook_names() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let record = [
        "statistics/codebook.md",
        "statistics/collections.jsonl",
        "statistics/ledger/2026-10.jsonl",
        "statistics/state/2026-09.jsonl",
    ];
    for path in record.iter().chain(&[
        "statistics/cursor.json",
        "statistics/notes.md",
        "statistics/ledger/notes.jsonl",
        "statistics/ledger/2026-1.jsonl",
        "statistics/state/2026-10.jsonl.bak",
    ]) {
        store
            .write_once(&Ref::new(*path).unwrap(), path.as_bytes())
            .unwrap();
    }
    for directory in ["statistics", "statistics/ledger", "statistics/state"] {
        fs::write(dir.path().join(directory).join(".tmpabc"), "interrupted").unwrap();
    }
    let tree = export::statistics_files(&store).unwrap();
    assert_eq!(tree.keys().map(String::as_str).collect::<Vec<_>>(), record);
    for (path, bytes) in tree {
        assert_eq!(bytes, path.as_bytes());
    }
}

/// A delivered version of a story, on the page that printed it.
fn version(article: &Ref, kind: VersionKind, page: &str) -> Version {
    Version {
        kind,
        article: article.clone(),
        sources: vec![],
        receipt: Ref::new("publications/delivered/receipt.json").unwrap(),
        release: "release".into(),
        page: page.into(),
    }
}

fn coverage(story: &StoryId, versions: Vec<Version>) -> Coverage {
    Coverage {
        stories: vec![Story {
            story_id: story.clone(),
            current: versions.len() - 1,
            versions,
        }],
    }
}

/// A correction of `story` whose article rewrites the paragraph of `original`.
fn correction(
    store: &Store,
    story: &StoryId,
    original: &Ref,
    name: &str,
    sources: Vec<Ref>,
) -> (Corrected, Vec<u8>) {
    let bytes = String::from_utf8(store.read(original).unwrap())
        .unwrap()
        .replace(
            "A paragraph.",
            format!("A paragraph, corrected in {name}.").as_str(),
        )
        .into_bytes();
    let article = Ref::new(name).unwrap();
    store.write_once(&article, &bytes).unwrap();
    let correction = Corrected {
        notice_id: "paragraph".into(),
        story: story.clone(),
        article,
        article_sha256: json::sha256_hex(&bytes),
        sources,
        notice: "The paragraph is corrected.\n".into(),
    };
    (correction, bytes)
}

#[test]
fn a_correction_replaces_the_article_and_keeps_the_story_as_first_published_beside_the_notice() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let story = &edition.lead.story;
    let (earlier, _) = correction(&store, story, &edition.lead.article, "earlier.json", vec![]);
    let (later, corrected) = correction(&store, story, &edition.lead.article, "later.json", vec![]);
    let page = "stories/2026-10-15-a/index.html";
    let coverage = coverage(
        story,
        vec![
            version(&edition.lead.article, VersionKind::Article, page),
            version(&earlier.article, VersionKind::Correction, page),
        ],
    );
    let tree = export::correction_files(&store, &coverage, &later, &"2026-10-17".parse().unwrap())
        .unwrap();
    assert_eq!(
        tree,
        BTreeMap::from([
            ("editions/2026-10-15/a/article.json".into(), corrected),
            (
                "editions/2026-10-15/a/corrections/2026-10-17/notice.md".into(),
                b"The paragraph is corrected.\n".to_vec()
            ),
            (
                "editions/2026-10-15/a/corrections/2026-10-17/article.json".into(),
                store.read(&edition.lead.article).unwrap()
            ),
        ])
    );
}

#[test]
fn a_corrected_brief_is_filed_in_its_brief_folder() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &["short"]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let brief = &edition.briefs[0];
    let (correction, corrected) = correction(
        &store,
        &brief.story,
        &brief.article,
        "corrected.json",
        vec![],
    );
    let coverage = coverage(
        &brief.story,
        vec![version(
            &brief.article,
            VersionKind::Article,
            "editions/2026-10-15/index.html",
        )],
    );
    let tree = export::correction_files(
        &store,
        &coverage,
        &correction,
        &"2026-10-16".parse().unwrap(),
    )
    .unwrap();
    assert_eq!(
        tree,
        BTreeMap::from([
            (
                "editions/2026-10-15/briefs/short/brief.json".into(),
                corrected
            ),
            (
                "editions/2026-10-15/briefs/short/corrections/2026-10-16/notice.md".into(),
                b"The paragraph is corrected.\n".to_vec()
            ),
            (
                "editions/2026-10-15/briefs/short/corrections/2026-10-16/brief.json".into(),
                store.read(&brief.article).unwrap()
            ),
        ])
    );
}

#[test]
fn a_correction_exports_the_sources_it_cites() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let held = Ref::new("evidence/held/two").unwrap();
    store.write_once(&held, b"the new capture\n").unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/new-source".into(),
        captured_at: "2026-10-16T00:00:00Z".into(),
        description: "The source the correction cites".into(),
        file: held.to_string(),
        pointer: None,
        revision: None,
    };
    let new_source = Ref::new("evidence/sources/two.json").unwrap();
    store.write_json_once(&new_source, &descriptor).unwrap();
    let mut sources = edition.lead.sources.clone();
    sources.push(new_source.clone());
    let (correction, _) = correction(
        &store,
        &edition.lead.story,
        &edition.lead.article,
        "corrected.json",
        sources,
    );
    let coverage = coverage(
        &edition.lead.story,
        vec![version(
            &edition.lead.article,
            VersionKind::Article,
            "stories/2026-10-15-a/index.html",
        )],
    );
    let tree = export::correction_files(
        &store,
        &coverage,
        &correction,
        &"2026-10-16".parse().unwrap(),
    )
    .unwrap();
    let sources = "editions/2026-10-15/a/sources";
    let capture_hash = json::sha256_hex(b"the new capture\n");
    let descriptor_hash = json::sha256_hex(&store.read(&new_source).unwrap());
    assert_eq!(
        tree[&format!("{sources}/{capture_hash}")],
        b"the new capture\n"
    );
    let exported: SourceDescriptor =
        serde_json::from_slice(&tree[&format!("{sources}/{descriptor_hash}.json")]).unwrap();
    assert_eq!(exported.file, capture_hash);
    assert_eq!(exported.public_url, "https://example.org/new-source");
    let held_before = json::sha256_hex(&store.read(&edition.lead.sources[0]).unwrap());
    assert!(tree.contains_key(&format!("{sources}/{held_before}.json")));
    assert_eq!(
        tree.keys()
            .filter(|path| path.starts_with(&format!("{sources}/")))
            .count(),
        4
    );
}

#[test]
fn a_story_without_a_dated_id_cannot_be_placed() {
    let error = export::story_folder(&"legacy-story".parse().unwrap())
        .unwrap_err()
        .to_string();
    assert!(error.contains("legacy-story"), "{error}");
    assert_eq!(
        export::story_folder(&"2026-10-15-a".parse().unwrap()).unwrap(),
        "editions/2026-10-15/a"
    );
}

#[test]
fn a_memo_keeps_its_text_at_the_editions_date() {
    assert_eq!(
        export::memo_file(&"2026-10-15".parse().unwrap(), "# The day\n"),
        (
            "editions/2026-10-15/memo.md".into(),
            b"# The day\n".to_vec()
        )
    );
}

#[test]
fn every_public_story_id_needs_a_date() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", Some("talker"), &["short"]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    for place in ["lead", "talker", "story", "brief", "correction"] {
        let mut edition = edition.clone();
        let legacy = "legacy-story".parse().unwrap();
        match place {
            "lead" => edition.lead.story = legacy,
            "talker" => edition.talker.as_mut().unwrap().story = legacy,
            "story" => edition.stories.push(candidate::Placed {
                story: legacy,
                ..edition.lead.clone()
            }),
            "brief" => edition.briefs[0].story = legacy,
            "correction" => edition.corrections.push(Corrected {
                notice_id: "host".into(),
                story: legacy,
                article: edition.lead.article.clone(),
                article_sha256: edition.lead.article_sha256.clone(),
                sources: vec![],
                notice: "The host is corrected.".into(),
            }),
            _ => unreachable!(),
        }
        let error = export::edition_files(&Material {
            store: &store,
            edition: &edition,
            interviews: BTreeMap::new(),
            imported: false,
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("legacy-story"), "{place}: {error}");
    }
}

#[test]
fn an_interview_marker_inspection_failure_stops_the_export() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let interview = output.join("interviews/weforge");
    fs::create_dir_all(&interview).unwrap();
    let marker = interview.join(gazette::interview::MARKER);
    fs::write(&marker, "gazette.interview/1\n").unwrap();
    fs::write(interview.join("questions.md"), "What changed?\n").unwrap();
    fs::write(interview.join("transcript.md"), "The answer.\n").unwrap();
    let permissions = fs::metadata(&interview).unwrap().permissions();
    fs::set_permissions(&interview, fs::Permissions::from_mode(0o000)).unwrap();
    let inspection = fs::symlink_metadata(&marker);
    let result = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(Slug::new("a").unwrap(), vec![output])]),
        imported: false,
    });
    fs::set_permissions(&interview, permissions).unwrap();

    assert_eq!(
        inspection
            .expect_err("marker inspection must enforce directory permissions; run without root or permission-bypass capabilities")
            .kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let error = result
        .expect_err("an unreadable marker must stop the export")
        .to_string();
    assert!(error.contains("cannot inspect"), "{error}");
    assert!(error.contains(marker.to_str().unwrap()), "{error}");
    assert!(error.contains("Permission denied"), "{error}");
}

#[test]
fn nonregular_interview_markers_leave_the_interview_unmarked() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let directory_marker = output
        .join("interviews/directory")
        .join(gazette::interview::MARKER);
    fs::create_dir_all(&directory_marker).unwrap();
    let linked_interview = output.join("interviews/linked");
    fs::create_dir_all(&linked_interview).unwrap();
    let target = dir.path().join("marker");
    fs::write(&target, "gazette.interview/1\n").unwrap();
    std::os::unix::fs::symlink(&target, linked_interview.join(gazette::interview::MARKER)).unwrap();
    let material = Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(Slug::new("a").unwrap(), vec![output])]),
        imported: false,
    };
    let tree = export::edition_files(&material).unwrap();
    assert!(tree.keys().all(|path| !path.contains("/interviews/")));
    assert!(tree.contains_key("editions/2026-10-15/a/article.json"));
}
