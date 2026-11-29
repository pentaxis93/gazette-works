mod support;

use gazette::copy_desk::{Printed, PrintedArticle};
use gazette::coverage::{Coverage, Story, Version, VersionKind};
use gazette::handover::{Pointer, SourceDescriptor};
use gazette::ids::{Slug, StoryId};
use gazette::json;
use gazette::marks::{ArticleMarks, Link};
use gazette::paper::export::{self, Material, PublicEdition};
use gazette::publish::candidate::{self, Corrected};
use gazette::store::{Ref, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use support::edition::{edition_for, edition_material, material_for, record_for};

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
        (
            gazette::interview::LABEL,
            r#"{"kind":"agent interview, in writing","date":"2026-10-15","asked_by":"reporter","repository":"rad:z4De6Hp2tRvKbzFq85uyybQucNnii","revision":"073780f66789a044eb4235bcf7af883eb87e7c69","harness":"codex","model":"gpt-6-astra","questions":1}"#,
        ),
        ("questions.md", "1. What changed?\n"),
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
        findings: BTreeMap::from([
            (edition.lead.story.clone(), b"lead findings".to_vec()),
            (edition.briefs[0].story.clone(), b"brief findings".to_vec()),
        ]),
        edition_findings: Some(b"snapshot findings".to_vec()),
        // The copy desk linked the lead and left the brief undone.
        printed: Printed {
            articles: BTreeMap::from([(
                edition.lead.story.clone(),
                PrintedArticle {
                    marks: ArticleMarks {
                        links: vec![Link {
                            words: "the project".into(),
                            address: "https://example.org/a".into(),
                            occurrence: None,
                        }],
                    },
                    copy_desk: None,
                },
            )]),
            report: Some("The copy desk report.\n".into()),
            ..Printed::default()
        },
        ..material_for(&store, &edition)
    };
    let tree = export::edition_files(&material).unwrap();
    let descriptor = store.read(&edition.lead.sources[0]).unwrap();
    let descriptor_hash = json::sha256_hex(&descriptor);
    let capture_hash = json::sha256_hex(b"captured\n");
    let source_base = "editions/2026-10-15/a/sources";
    let expected: BTreeSet<String> = [
        "editions/2026-10-15/edition.json",
        "editions/2026-10-15/findings.md",
        "editions/2026-10-15/copy-desk.md",
        "editions/2026-10-15/a/findings.md",
        "editions/2026-10-15/a/marks.json",
        "editions/2026-10-15/a/notebook.json",
        "editions/2026-10-15/briefs/short/findings.md",
        "editions/2026-10-15/briefs/short/notebook.json",
        "editions/2026-10-15/a/interviews/weforge/interview.json",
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
        !["checkout", "agent", "cursor"]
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
    let record: serde_json::Value =
        serde_json::from_slice(&tree[&format!("{source_base}/{descriptor_hash}.json")]).unwrap();
    assert_eq!(record["kind"], "capture");
    assert_eq!(record["file"], capture_hash);
    assert!(record.get("revision").is_none());
    assert_eq!(tree["editions/2026-10-15/a/findings.md"], b"lead findings");
    assert_eq!(
        tree["editions/2026-10-15/findings.md"],
        b"snapshot findings"
    );
    assert_eq!(
        tree["editions/2026-10-15/copy-desk.md"],
        b"The copy desk report.\n"
    );
    assert_eq!(
        tree["editions/2026-10-15/a/marks.json"],
        json::to_bytes(&material.printed.articles[&edition.lead.story].marks)
    );
    assert!(tree.contains_key("editions/2026-10-15/a/interviews/weforge/interview.json"));
    assert!(tree.contains_key("editions/2026-10-15/briefs/short/notebook.json"));
    assert_eq!(
        tree[&format!("{source_base}/{capture_hash}")],
        b"captured\n"
    );
    assert_eq!(
        tree["editions/2026-10-15/a/interviews/weforge/questions.md"],
        b"1. What changed?\n"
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
        findings: BTreeMap::new(),
        edition_findings: None,
        notebooks: BTreeMap::new(),
        printed: Default::default(),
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

/// The files a correction writes onto a record that holds nothing of the
/// corrected story's, on a day the press prints no marks for it.
fn corrected_files(
    store: &Store,
    coverage: &Coverage,
    correction: &Corrected,
    date: &gazette::ids::EditionDate,
    findings: Option<&[u8]>,
) -> gazette::Result<BTreeMap<String, Vec<u8>>> {
    export::correction_files(
        store,
        coverage,
        correction,
        date,
        findings,
        &BTreeMap::new(),
        &Default::default(),
    )
    .map(|correction| correction.files)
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
    let tree = corrected_files(
        &store,
        &coverage,
        &later,
        &"2026-10-17".parse().unwrap(),
        Some(b"correction findings"),
    )
    .unwrap();
    assert_eq!(
        tree,
        BTreeMap::from([
            ("editions/2026-10-15/a/article.json".into(), corrected),
            (
                "editions/2026-10-15/a/corrections/2026-10-17/findings.md".into(),
                b"correction findings".to_vec()
            ),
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
    let tree = corrected_files(
        &store,
        &coverage,
        &correction,
        &"2026-10-16".parse().unwrap(),
        None,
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
fn a_correction_exports_its_new_figure_beside_the_corrected_article() {
    use gazette::article::{Article, Element};

    for brief in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let selection = edition_for(&store, "2026-10-15", "a", None, &["short"]);
        let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
        let (placed, folder, article_name, page) = if brief {
            (
                &edition.briefs[0],
                "editions/2026-10-15/briefs/short",
                "brief.json",
                "editions/2026-10-15/index.html",
            )
        } else {
            (
                &edition.lead,
                "editions/2026-10-15/a",
                "article.json",
                "stories/2026-10-15-a/index.html",
            )
        };
        let original = store.read(&placed.article).unwrap();
        let mut article = Article::parse(&original).unwrap();
        assert!(article.figures().is_empty());
        let png = gazette_fakes::ONE_PIXEL_PNG;
        let digest = json::sha256_hex(&png);
        let asset = Ref::new(format!("evidence/assets/{digest}.png")).unwrap();
        store.write_once(&asset, &png).unwrap();
        store
            .write_once(
                &Ref::new("evidence/assets/unprinted.png").unwrap(),
                b"private",
            )
            .unwrap();
        article.body.push(Element::Figure {
            asset: asset.to_string(),
            alt: "One pixel".into(),
            caption: "A hypothetical figure.".into(),
            citations: vec![placed.sources[0].to_string()],
        });
        let bytes = json::to_bytes(&article);
        let reference = Ref::new("corrected-with-figure.json").unwrap();
        store.write_once(&reference, &bytes).unwrap();
        let correction = Corrected {
            notice_id: "figure".into(),
            story: placed.story.clone(),
            article: reference,
            article_sha256: json::sha256_hex(&bytes),
            sources: placed.sources.clone(),
            notice: "The figure is corrected.\n".into(),
        };
        let coverage = coverage(
            &placed.story,
            vec![version(&placed.article, VersionKind::Article, page)],
        );
        let date = "2026-10-16".parse().unwrap();
        let tree = corrected_files(
            &store,
            &coverage,
            &correction,
            &date,
            Some(b"correction findings"),
        )
        .unwrap();
        assert_eq!(
            tree.get(&format!("{folder}/figures/{digest}.png"))
                .map(Vec::as_slice),
            Some(png.as_slice())
        );
        assert_eq!(tree[&format!("{folder}/{article_name}")], bytes);
        assert_eq!(
            tree[&format!("{folder}/corrections/{date}/{article_name}")],
            original
        );
        assert_eq!(
            tree.keys()
                .filter(|path| path.contains("/figures/"))
                .count(),
            1
        );

        // An imported correction retains its article without adding figures.
        fs::remove_file(store.path(&asset)).unwrap();
        let imported = corrected_files(&store, &coverage, &correction, &date, None).unwrap();
        assert!(
            imported
                .keys()
                .all(|path| !path.contains("/figures/") && !path.ends_with("findings.md"))
        );
        assert_eq!(imported[&format!("{folder}/{article_name}")], bytes);
        assert_eq!(
            imported[&format!("{folder}/corrections/{date}/{article_name}")],
            original
        );
    }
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
    let tree = corrected_files(
        &store,
        &coverage,
        &correction,
        &"2026-10-16".parse().unwrap(),
        Some(b"correction findings"),
    )
    .unwrap();
    let sources = "editions/2026-10-15/a/sources";
    let capture_hash = json::sha256_hex(b"the new capture\n");
    let descriptor_hash = json::sha256_hex(&store.read(&new_source).unwrap());
    assert_eq!(
        tree[&format!("{sources}/{capture_hash}")],
        b"the new capture\n"
    );
    let exported: serde_json::Value =
        serde_json::from_slice(&tree[&format!("{sources}/{descriptor_hash}.json")]).unwrap();
    assert_eq!(exported["kind"], "capture");
    assert_eq!(exported["file"], capture_hash);
    assert_eq!(exported["public_url"], "https://example.org/new-source");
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
            ..material_for(&store, &edition)
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("legacy-story"), "{place}: {error}");
    }
}

#[test]
fn an_interview_label_inspection_failure_stops_the_export() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let interview = output.join("interviews/weforge");
    fs::create_dir_all(&interview).unwrap();
    let marker = interview.join(gazette::interview::LABEL);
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
        ..material_for(&store, &edition)
    });
    fs::set_permissions(&interview, permissions).unwrap();

    assert_eq!(
        inspection
            .expect_err("label inspection must enforce directory permissions; run without root or permission-bypass capabilities")
            .kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let error = result
        .expect_err("an unreadable label must stop the export")
        .to_string();
    assert!(error.contains("cannot inspect"), "{error}");
    assert!(error.contains(marker.to_str().unwrap()), "{error}");
    assert!(error.contains("Permission denied"), "{error}");
}

#[test]
fn nonregular_interview_labels_leave_the_interview_unlabelled() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let directory_marker = output
        .join("interviews/directory")
        .join(gazette::interview::LABEL);
    fs::create_dir_all(&directory_marker).unwrap();
    let linked_interview = output.join("interviews/linked");
    fs::create_dir_all(&linked_interview).unwrap();
    let target = dir.path().join("marker");
    fs::write(&target, "gazette.interview/1\n").unwrap();
    std::os::unix::fs::symlink(&target, linked_interview.join(gazette::interview::LABEL)).unwrap();
    let material = Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(Slug::new("a").unwrap(), vec![output])]),
        imported: false,
        ..material_for(&store, &edition)
    };
    let tree = export::edition_files(&material).unwrap();
    assert!(tree.keys().all(|path| !path.contains("/interviews/")));
    assert!(tree.contains_key("editions/2026-10-15/a/article.json"));
}

#[test]
fn a_pointed_source_enters_as_its_pointer_and_leaves_its_copy_behind() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let (mut edition, articles) = edition_material(&store, "2026-10-15", "a", None, &[]);
    let mut descriptor: SourceDescriptor = store.read_json(&edition.lead.sources[0]).unwrap();
    descriptor.pointer = Some(Pointer::File {
        repository: "rad:z4De6Hp2tRvKbzFq85uyybQucNnii".into(),
        commit: "073780f66789a044eb4235bcf7af883eb87e7c69".into(),
        path: "config/example.toml".into(),
    });
    let reference = Ref::new("evidence/sources/pointer.json").unwrap();
    store.write_json_once(&reference, &descriptor).unwrap();
    edition.lead.sources = vec![reference.clone()];
    let mut article: serde_json::Value =
        serde_json::from_slice(&articles[&edition.lead.slug]).unwrap();
    article["body"][0]["citations"] = serde_json::json!([reference.as_str()]);
    let articles = BTreeMap::from([(edition.lead.slug.clone(), json::to_bytes(&article))]);
    let selection =
        candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let tree = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::new(),
        imported: false,
        ..material_for(&store, &edition)
    })
    .unwrap();
    let sources: Vec<_> = tree
        .iter()
        .filter(|(path, _)| path.contains("/sources/"))
        .collect();
    assert_eq!(sources.len(), 1);
    assert!(sources[0].0.ends_with(".json"));
    let record: serde_json::Value = serde_json::from_slice(sources[0].1).unwrap();
    assert_eq!(
        record,
        serde_json::json!({
            "kind": "file", "public_url": "https://example.org/source",
            "captured_at": "2026-09-27T00:00:00Z", "description": "The source",
            "repository": "rad:z4De6Hp2tRvKbzFq85uyybQucNnii",
            "commit": "073780f66789a044eb4235bcf7af883eb87e7c69", "path": "config/example.toml"
        })
    );
    assert_eq!(
        store.read(&Ref::new(&descriptor.file).unwrap()).unwrap(),
        b"captured\n"
    );
}

#[test]
fn a_figure_enters_under_the_digest_its_asset_path_names() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let (edition, mut articles) = edition_material(&store, "2026-10-15", "a", None, &[]);
    let png = gazette_fakes::ONE_PIXEL_PNG.to_vec();
    let digest = json::sha256_hex(&png);
    let asset = format!("evidence/assets/{digest}.png");
    store.write_once(&Ref::new(&asset).unwrap(), &png).unwrap();
    store
        .write_once(
            &Ref::new("evidence/assets/unprinted.png").unwrap(),
            b"private",
        )
        .unwrap();
    let mut article: serde_json::Value =
        serde_json::from_slice(&articles[&edition.lead.slug]).unwrap();
    article["body"].as_array_mut().unwrap().push(serde_json::json!({
        "type": "figure", "asset": asset, "alt": "One pixel", "caption": "A hypothetical figure.",
        "citations": [edition.lead.sources[0].as_str()]
    }));
    articles.insert(edition.lead.slug.clone(), json::to_bytes(&article));
    let selection =
        candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let tree = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::new(),
        imported: false,
        ..material_for(&store, &edition)
    })
    .unwrap();
    assert_eq!(
        tree[&format!("editions/2026-10-15/a/figures/{digest}.png")],
        png
    );
    assert_eq!(
        tree.keys()
            .filter(|path| path.contains("/figures/"))
            .count(),
        1
    );
    assert_eq!(
        tree["editions/2026-10-15/a/article.json"],
        articles[&edition.lead.slug]
    );
}

#[test]
fn an_unlabelled_interview_and_a_missing_findings_file_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", None, &[]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let output = dir.path().join("reporter/output");
    let interview = output.join("interviews/unlabelled");
    fs::create_dir_all(&interview).unwrap();
    fs::write(
        interview.join(gazette::interview::MARKER),
        "gazette.interview/1\n",
    )
    .unwrap();
    fs::write(interview.join("questions.md"), "1. What changed?\n").unwrap();
    fs::write(interview.join("transcript.md"), "The answer.\n").unwrap();
    let error = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(Slug::new("a").unwrap(), vec![output])]),
        imported: false,
        findings: BTreeMap::new(),
        ..material_for(&store, &edition)
    })
    .unwrap_err()
    .to_string();
    assert_eq!(
        error,
        "the edition's export needs standards' findings for 2026-10-15-a"
    );
    let error = export::edition_files(&Material {
        notebooks: BTreeMap::new(),
        ..material_for(&store, &edition)
    })
    .unwrap_err()
    .to_string();
    assert_eq!(
        error,
        "the edition's export needs a notebook record for 2026-10-15-a"
    );
    let tree = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::from([(
            Slug::new("a").unwrap(),
            vec![interview.parent().unwrap().parent().unwrap().to_path_buf()],
        )]),
        ..material_for(&store, &edition)
    })
    .unwrap();
    assert!(tree.keys().all(|path| !path.contains("/interviews/")));
}

#[test]
fn a_record_folder_finds_stories_and_briefs_without_inventing_a_missing_page() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let selection = edition_for(&store, "2026-10-15", "a", Some("talker"), &["short"]);
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let tree = record_for(&store, &edition);
    for (story, folder, article) in [
        ("2026-10-15-a", "editions/2026-10-15/a", "article.json"),
        (
            "2026-10-15-talker",
            "editions/2026-10-15/talker",
            "article.json",
        ),
        (
            "2026-10-15-short",
            "editions/2026-10-15/briefs/short",
            "brief.json",
        ),
    ] {
        assert_eq!(
            export::record_folder(&tree, &story.parse().unwrap()),
            Some((folder.into(), article))
        );
        let findings = std::str::from_utf8(&tree[&format!("{folder}/findings.md")]).unwrap();
        gazette::findings::Findings::parse(findings).unwrap();
        let notebook: serde_json::Value =
            serde_json::from_slice(&tree[&format!("{folder}/notebook.json")]).unwrap();
        assert!(notebook["roles"].is_object());
        assert_eq!(notebook["works"], gazette::works_revision());
        assert_eq!(notebook["key"], support::DID);
    }
    for story in ["2026-10-15-missing", "legacy-story"] {
        assert_eq!(export::record_folder(&tree, &story.parse().unwrap()), None);
    }
}

/// The record's `edition.json` for an imported edition of `lead`, with the
/// place the closure gives the second story.
fn public_edition(place: impl FnOnce(&mut candidate::Edition)) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let (mut edition, articles) =
        edition_material(&store, "2026-10-15", "a", Some("second"), &["short"]);
    place(&mut edition);
    let selection =
        candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
    let (edition, _) = candidate::load_edition(&store, &selection).unwrap();
    let tree = export::edition_files(&Material {
        store: &store,
        edition: &edition,
        interviews: BTreeMap::new(),
        imported: true,
        findings: BTreeMap::new(),
        edition_findings: None,
        notebooks: BTreeMap::new(),
        printed: Default::default(),
    })
    .unwrap();
    assert!(tree.contains_key("editions/2026-10-15/second/article.json"));
    tree["editions/2026-10-15/edition.json"].clone()
}

#[test]
fn an_edition_json_without_a_long_view_is_unchanged() {
    assert_eq!(
        String::from_utf8(public_edition(|_| {})).unwrap(),
        concat!(
            "{\n",
            "  \"date\": \"2026-10-15\",\n",
            "  \"lead\": {\n    \"story\": \"2026-10-15-a\",\n    \"slug\": \"a\"\n  },\n",
            "  \"talker\": {\n    \"story\": \"2026-10-15-second\",\n    \"slug\": \"second\"\n  },\n",
            "  \"stories\": [],\n",
            "  \"briefs\": [\n    {\n      \"story\": \"2026-10-15-short\",\n      \"slug\": \"short\"\n    }\n  ],\n",
            "  \"corrections\": [],\n",
            "  \"imported\": true\n",
            "}\n",
        )
    );
}

#[test]
fn an_edition_json_with_a_long_view_names_it() {
    let bytes = public_edition(|edition| edition.long_view = edition.talker.take());
    let record: PublicEdition = serde_json::from_slice(&bytes).unwrap();
    assert!(record.talker.is_none());
    assert_eq!(
        record.long_view.unwrap().story.as_str(),
        "2026-10-15-second"
    );
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["talker"], serde_json::Value::Null);
    let earlier: PublicEdition = serde_json::from_slice(&public_edition(|_| {})).unwrap();
    assert!(earlier.long_view.is_none());
}
