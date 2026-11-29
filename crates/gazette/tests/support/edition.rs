//! Candidates and held sources shared by publication tests.

use gazette::handover::SourceDescriptor;
use gazette::ids::{EditionDate, Slug, StoryId};
use gazette::publish::candidate;
use gazette::store::{Ref, Store};
use serde_json::json;
use std::collections::BTreeMap;

pub fn hold_source(store: &Store) -> Ref {
    let held = Ref::new("evidence/held/one").unwrap();
    store.write_once(&held, b"captured\n").unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/source".into(),
        captured_at: "2026-09-27T00:00:00Z".into(),
        description: "The source".into(),
        file: held.to_string(),
        pointer: None,
        revision: None,
    };
    let reference = Ref::new(format!(
        "evidence/sources/{}.json",
        gazette::json::sha256_hex(&gazette::json::to_bytes(&descriptor))
    ))
    .unwrap();
    store.write_json_once(&reference, &descriptor).unwrap();
    reference
}

pub fn edition_for(
    store: &Store,
    date: &str,
    lead: &str,
    talker: Option<&str>,
    briefs: &[&str],
) -> Ref {
    let (edition, articles) = edition_material(store, date, lead, talker, briefs);
    candidate::record_edition(store, &edition, &articles, &BTreeMap::new()).unwrap()
}

pub fn edition_material(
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
        long_view: None,
        stories: vec![],
        briefs: briefs.iter().map(|s| placed(s)).collect(),
        snapshot: None,
        corrections: vec![],
    };
    (edition, articles)
}

/// The findings and launch records of every placement in an edition.
pub fn material_for<'a>(
    store: &'a Store,
    edition: &'a candidate::Edition,
) -> gazette::paper::export::Material<'a> {
    use gazette::bindings::Harness;
    use gazette::paper::records::{Launched, NotebookRecord};
    use gazette::roles::Role;

    let placements = std::iter::once((&edition.lead, false))
        .chain(edition.talker.iter().map(|placed| (placed, false)))
        .chain(edition.long_view.iter().map(|placed| (placed, false)))
        .chain(edition.stories.iter().map(|placed| (placed, false)))
        .chain(edition.briefs.iter().map(|placed| (placed, true)));
    let mut findings = BTreeMap::new();
    let mut notebooks = BTreeMap::new();
    for (placed, brief) in placements {
        findings.insert(
            placed.story.clone(),
            gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
        );
        let roles = [
            Role::Observer,
            Role::Desk,
            Role::Reporter,
            Role::Writer,
            Role::Standards,
        ]
        .into_iter()
        .filter(|role| !brief || *role != Role::Reporter)
        .map(|role| {
            (
                role,
                Launched {
                    harness: Harness::Codex,
                    model: "gpt-6-astra".into(),
                },
            )
        })
        .collect();
        notebooks.insert(
            placed.story.clone(),
            NotebookRecord {
                roles: Some(roles),
                works: Some(gazette::works_revision().into()),
                craft: None,
                key: Some(super::DID.into()),
                memos: vec![],
            },
        );
    }
    for correction in &edition.corrections {
        findings.insert(
            correction.story.clone(),
            gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
        );
    }
    gazette::paper::export::Material {
        store,
        edition,
        interviews: BTreeMap::new(),
        imported: false,
        findings,
        edition_findings: edition
            .snapshot
            .as_ref()
            .map(|_| gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec()),
        notebooks,
        printed: Default::default(),
    }
}

/// The public record of an edition with shaped findings and launch records.
pub fn record_for(store: &Store, edition: &candidate::Edition) -> gazette::paper::Tree {
    gazette::paper::export::edition_files(&material_for(store, edition)).unwrap()
}
