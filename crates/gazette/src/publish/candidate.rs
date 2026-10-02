//! The immutable record of what the editor approved for readers.

use crate::article::Article;
use crate::coverage::VersionKind;
use crate::error::{Error, Result};
use crate::ids::{CycleId, StoryId};
use crate::json;
use crate::record::Sealed;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};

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
