//! The immutable record of what the editor approved for readers.

use crate::article::Article;
use crate::collect::Statistics;
use crate::coverage::VersionKind;
use crate::error::{Error, Result};
use crate::ids::{CycleId, EditionDate, Slug, StoryId};
use crate::json;
use crate::record::Sealed;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub story: StoryId,
    pub kind: VersionKind,
    pub article: Ref,
    pub article_sha256: String,
    /// The held source descriptors the article cites.
    pub sources: Vec<Ref>,
    /// A correction's public notice.
    pub notice: Option<String>,
}

/// `story-<first 20 hex of sha256(cycle)>`.
pub fn story_name(cycle: &CycleId) -> String {
    format!(
        "story-{}",
        &json::sha256_hex(cycle.as_str().as_bytes())[..20]
    )
}

/// `correction-<id>-<first 20 hex of sha256(cycle)>`.
pub fn correction_name(id: &str, cycle: &CycleId) -> String {
    format!(
        "correction-{id}-{}",
        &json::sha256_hex(cycle.as_str().as_bytes())[..20]
    )
}

/// Writes `publications/candidates/<name>/article.json` and `candidate.json`
/// and returns the candidate's reference.
pub fn record(
    store: &Store,
    name: &str,
    story: StoryId,
    kind: VersionKind,
    article: &[u8],
    sources: Vec<Ref>,
    notice: Option<String>,
) -> Result<Ref> {
    let article = Article::parse(article).map_err(Error::new)?;
    let article = json::to_bytes(&article);
    let base = Ref::new(format!("publications/candidates/{name}"))?;
    let article_ref = base.join("article.json")?;
    store.write_once(&article_ref, &article)?;
    let candidate = Candidate {
        story,
        kind,
        article: article_ref,
        article_sha256: json::sha256_hex(&article),
        sources,
        notice,
    };
    let reference = base.join("candidate.json")?;
    store.write_json_once(&reference, &candidate)?;
    Ok(reference)
}

/// The candidate and the SHA-256 of its stored bytes, after checking that its
/// article and sources are intact.
pub fn load(store: &Store, selection: &Ref) -> Result<(Candidate, String)> {
    let bytes = store.read(selection)?;
    let candidate = validate(store, selection, &bytes)?;
    Ok((candidate, json::sha256_hex(&bytes)))
}

/// Parses a candidate's bytes and checks the article and every held source.
fn validate(store: &Store, selection: &Ref, bytes: &[u8]) -> Result<Candidate> {
    let candidate: Candidate = json::parse(bytes, selection.as_str()).map_err(Error::new)?;
    if json::sha256_hex(&store.read(&candidate.article)?) != candidate.article_sha256 {
        return Err(Error::new(format!("the article of {selection} changed")));
    }
    for source in &candidate.sources {
        store.read(source)?;
    }
    Ok(candidate)
}

/// The candidate at `selection` with the SHA-256 of its `candidate.json`, as
/// an outcome records it.
pub fn sealed(store: &Store, selection: &Ref) -> Result<Sealed> {
    let (_, sha256) = load(store, selection)?;
    Ok(Sealed {
        reference: selection.clone(),
        sha256,
    })
}

/// The candidate an outcome recorded, after checking that `candidate.json`
/// still has the SHA-256 the outcome holds and that its article is intact.
pub fn verify(store: &Store, sealed: &Sealed) -> Result<Candidate> {
    let bytes = store.read(&sealed.reference)?;
    if json::sha256_hex(&bytes) != sealed.sha256 {
        return Err(Error::new(format!(
            "{} changed after it was recorded",
            sealed.reference
        )));
    }
    validate(store, &sealed.reference, &bytes)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    pub slug: Slug,
    pub story: StoryId,
    pub article: Ref,
    pub article_sha256: String,
    pub sources: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corrected {
    pub notice_id: String,
    pub story: StoryId,
    pub article: Ref,
    pub article_sha256: String,
    pub sources: Vec<Ref>,
    pub notice: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub line: String,
    pub current: Statistics,
    pub previous: Option<(EditionDate, Statistics)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edition {
    pub date: EditionDate,
    pub lead: Placed,
    pub talker: Option<Placed>,
    pub stories: Vec<Placed>,
    pub briefs: Vec<Placed>,
    pub snapshot: Option<Snapshot>,
    pub corrections: Vec<Corrected>,
}

impl Edition {
    /// Each permanent story address belongs to one place in the edition.
    pub fn validate(&self) -> Result<()> {
        let places = std::iter::once((&self.lead.story, "lead".to_string()))
            .chain(self.talker.iter().map(|p| (&p.story, "talker".into())))
            .chain(
                self.stories
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (&p.story, format!("stories[{i}]"))),
            )
            .chain(
                self.corrections
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (&c.story, format!("corrections[{i}]"))),
            );
        let mut seen = BTreeMap::new();
        for (story, place) in places {
            if let Some(first) = seen.insert(story, place.clone()) {
                return Err(Error::new(format!(
                    "story {story} appears in both {first} and {place}"
                )));
            }
        }
        Ok(())
    }
}

/// Stores the approved articles in canonical form and seals their references
/// and hashes into the dated edition.
pub fn record_edition(
    store: &Store,
    edition: &Edition,
    articles: &BTreeMap<Slug, Vec<u8>>,
    corrected: &BTreeMap<String, Vec<u8>>,
) -> Result<Ref> {
    edition.validate()?;
    let base = Ref::new(format!("publications/candidates/edition-{}", edition.date))?;
    let mut edition = edition.clone();
    for placed in std::iter::once(&mut edition.lead)
        .chain(edition.talker.iter_mut())
        .chain(&mut edition.stories)
        .chain(&mut edition.briefs)
    {
        let bytes = articles
            .get(&placed.slug)
            .ok_or_else(|| Error::new(format!("the article for {} is missing", placed.slug)))?;
        let reference = base.join(&format!("articles/{}.json", placed.slug))?;
        placed.article_sha256 = record_article(store, &reference, bytes)?;
        placed.article = reference;
    }
    for correction in &mut edition.corrections {
        let bytes = corrected.get(&correction.notice_id).ok_or_else(|| {
            Error::new(format!(
                "the corrected article for {} is missing",
                correction.notice_id
            ))
        })?;
        let reference = base.join(&format!("corrections/{}.json", correction.notice_id))?;
        correction.article_sha256 = record_article(store, &reference, bytes)?;
        correction.article = reference;
    }
    let selection = base.join("edition.json")?;
    store.write_json_once(&selection, &edition)?;
    Ok(selection)
}

fn record_article(store: &Store, reference: &Ref, bytes: &[u8]) -> Result<String> {
    let article = Article::parse(bytes).map_err(Error::new)?;
    let bytes = json::to_bytes(&article);
    store.write_once(reference, &bytes)?;
    Ok(json::sha256_hex(&bytes))
}

pub fn load_edition(store: &Store, selection: &Ref) -> Result<(Edition, String)> {
    let bytes = store.read(selection)?;
    let edition = validate_edition(store, selection, &bytes)?;
    Ok((edition, json::sha256_hex(&bytes)))
}

fn validate_edition(store: &Store, selection: &Ref, bytes: &[u8]) -> Result<Edition> {
    let edition: Edition = json::parse(bytes, selection.as_str()).map_err(Error::new)?;
    edition.validate()?;
    let articles = std::iter::once(&edition.lead)
        .chain(edition.talker.iter())
        .chain(&edition.stories)
        .chain(&edition.briefs)
        .map(|placed| (&placed.article, &placed.article_sha256, &placed.sources))
        .chain(
            edition
                .corrections
                .iter()
                .map(|c| (&c.article, &c.article_sha256, &c.sources)),
        );
    for (article, sha256, sources) in articles {
        if json::sha256_hex(&store.read(article)?) != *sha256 {
            return Err(Error::new(format!(
                "the article {article} of {selection} changed"
            )));
        }
        for source in sources {
            store.read(source)?;
        }
    }
    Ok(edition)
}

pub fn sealed_edition(store: &Store, selection: &Ref) -> Result<Sealed> {
    let (_, sha256) = load_edition(store, selection)?;
    Ok(Sealed {
        reference: selection.clone(),
        sha256,
    })
}

pub fn verify_edition(store: &Store, sealed: &Sealed) -> Result<Edition> {
    let bytes = store.read(&sealed.reference)?;
    if json::sha256_hex(&bytes) != sealed.sha256 {
        return Err(Error::new(format!(
            "{} changed after it was recorded",
            sealed.reference
        )));
    }
    validate_edition(store, &sealed.reference, &bytes)
}
