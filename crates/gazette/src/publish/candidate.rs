//! The sealed edition: what the desk made up for readers, with every article
//! stored in canonical form and tied to its hash.

use crate::article::Article;
use crate::collect::Statistics;
use crate::error::{Error, Result};
use crate::ids::{EditionDate, Slug, StoryId};
use crate::json;
use crate::record::Sealed;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_view: Option<Placed>,
    pub stories: Vec<Placed>,
    pub briefs: Vec<Placed>,
    pub snapshot: Option<Snapshot>,
    pub corrections: Vec<Corrected>,
}

/// The place of a story or brief on the front page of its edition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Lead,
    /// The long view's place in an edition made before the long view.
    Talker,
    LongView,
    AlsoToday,
    Brief,
}

impl Edition {
    /// Every story and brief the edition prints, in reading order, each with
    /// its place.
    pub fn placed(&self) -> impl Iterator<Item = (&Placed, Place)> {
        std::iter::once((&self.lead, Place::Lead))
            .chain(self.talker.iter().map(|placed| (placed, Place::Talker)))
            .chain(
                self.long_view
                    .iter()
                    .map(|placed| (placed, Place::LongView)),
            )
            .chain(self.stories.iter().map(|placed| (placed, Place::AlsoToday)))
            .chain(self.briefs.iter().map(|placed| (placed, Place::Brief)))
    }

    /// The stories with a page of their own: every one but the briefs,
    /// which live on the edition's dated page.
    pub fn full_stories(&self) -> impl Iterator<Item = &Placed> {
        self.placed()
            .filter(|(_, place)| *place != Place::Brief)
            .map(|(placed, _)| placed)
    }

    /// Each story and brief belongs to one place in the edition, its
    /// corrections included, and the talker and the long view, which are one
    /// place on the page, are not both filled.
    pub fn validate(&self) -> Result<()> {
        if let (Some(talker), Some(long_view)) = (&self.talker, &self.long_view) {
            return Err(Error::new(format!(
                "the edition places {} as the talker and {} as the long view; they are one place on the page",
                talker.story, long_view.story
            )));
        }
        let places = self
            .placed()
            .map(|(placed, place)| {
                let place = match place {
                    Place::Lead => "lead",
                    Place::Talker => "talker",
                    Place::LongView => "long_view",
                    Place::AlsoToday => "stories",
                    Place::Brief => "briefs",
                };
                (&placed.story, place)
            })
            .chain(
                self.corrections
                    .iter()
                    .map(|correction| (&correction.story, "corrections")),
            );
        let mut seen = BTreeMap::new();
        for (story, place) in places {
            if let Some(first) = seen.insert(story, place) {
                return Err(Error::new(format!(
                    "{story} is placed twice, in {first} and in {place}"
                )));
            }
        }
        Ok(())
    }
}

/// Stores the approved articles in canonical form and seals their references
/// and hashes into the dated edition, under `edition-<date>`.
pub fn record_edition(
    store: &Store,
    edition: &Edition,
    articles: &BTreeMap<Slug, Vec<u8>>,
    corrected: &BTreeMap<String, Vec<u8>>,
) -> Result<Ref> {
    record_edition_named(
        store,
        &format!("edition-{}", edition.date),
        edition,
        articles,
        corrected,
    )
}

/// Records the edition as [`record_edition`] does, under
/// `publications/candidates/<name>/`, so a later makeup of the same day
/// seals its own candidate beside the earlier one.
pub fn record_edition_named(
    store: &Store,
    name: &str,
    edition: &Edition,
    articles: &BTreeMap<Slug, Vec<u8>>,
    corrected: &BTreeMap<String, Vec<u8>>,
) -> Result<Ref> {
    edition.validate()?;
    let base = Ref::new(format!("publications/candidates/{name}"))?;
    let mut edition = edition.clone();
    for placed in std::iter::once(&mut edition.lead)
        .chain(edition.talker.iter_mut())
        .chain(edition.long_view.iter_mut())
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
    let articles = edition
        .placed()
        .map(|(placed, _)| (&placed.article, &placed.article_sha256, &placed.sources))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edition_sealed_without_a_long_view_parses() {
        let placed = |slug: &str| {
            format!(
                r#"{{"slug":"{slug}","story":"2026-10-15-{slug}","article":"publications/candidates/edition-2026-10-15/articles/{slug}.json","article_sha256":"00","sources":[]}}"#
            )
        };
        let earlier = format!(
            r#"{{"date":"2026-10-15","lead":{},"talker":{},"stories":[],"briefs":[{}],"snapshot":null,"corrections":[]}}"#,
            placed("client-arrives"),
            placed("registration-delay"),
            placed("cache-rules"),
        );
        let edition: Edition = json::parse(earlier.as_bytes(), "edition.json").unwrap();
        assert_eq!(edition.long_view, None);
        assert_eq!(
            edition.talker.as_ref().map(|placed| placed.slug.as_str()),
            Some("registration-delay")
        );
        edition.validate().unwrap();
        assert_eq!(serde_json::to_string(&edition).unwrap(), earlier);

        let mut edition = edition;
        edition.long_view = edition.talker.take();
        edition.validate().unwrap();
        let printed = Edition {
            stories: vec![Placed {
                story: "2026-10-15-quiet-note".parse().unwrap(),
                ..edition.lead.clone()
            }],
            ..edition.clone()
        };
        let places: Vec<_> = printed
            .placed()
            .map(|(placed, place)| (placed.story.as_str(), place))
            .collect();
        assert_eq!(
            places,
            [
                ("2026-10-15-client-arrives", Place::Lead),
                ("2026-10-15-registration-delay", Place::LongView),
                ("2026-10-15-quiet-note", Place::AlsoToday),
                ("2026-10-15-cache-rules", Place::Brief),
            ]
        );
        let full: Vec<_> = printed.full_stories().map(|placed| &placed.story).collect();
        assert_eq!(full.len(), 3);
        assert!(!full.contains(&&printed.briefs[0].story));
        assert_eq!(
            serde_json::to_value(&edition).unwrap()["long_view"]["slug"],
            "registration-delay"
        );
        let mut both = edition.clone();
        both.talker = Some(both.lead.clone());
        both.lead = both.briefs[0].clone();
        both.briefs.clear();
        assert_eq!(
            both.validate().unwrap_err().to_string(),
            "the edition places 2026-10-15-client-arrives as the talker and 2026-10-15-registration-delay as the long view; they are one place on the page"
        );
        edition.stories.push(edition.lead.clone());
        edition.lead = edition.long_view.clone().unwrap();
        assert_eq!(
            edition.validate().unwrap_err().to_string(),
            "2026-10-15-registration-delay is placed twice, in lead and in long_view"
        );
    }
}
