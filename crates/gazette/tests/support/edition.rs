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
    let reference = Ref::new("evidence/sources/one.json").unwrap();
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
        stories: vec![],
        briefs: briefs.iter().map(|s| placed(s)).collect(),
        snapshot: None,
        corrections: vec![],
    };
    (edition, articles)
}
