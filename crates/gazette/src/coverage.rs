//! What the paper has told its readers: each delivered story and its versions.

use crate::error::Result;
use crate::ids::StoryId;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};

pub const COVERAGE: &str = "coverage.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Article,
    Correction,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub stories: Vec<Story>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub story_id: StoryId,
    /// The index of the version readers now see.
    pub current: usize,
    pub versions: Vec<Version>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub kind: VersionKind,
    /// The candidate's approved article.
    pub article: Ref,
    pub sources: Vec<Ref>,
    pub receipt: Ref,
    pub release: String,
    pub page: String,
}

impl Coverage {
    pub fn load(store: &Store) -> Result<Self> {
        store.read_json(&Ref::new(COVERAGE)?)
    }

    pub fn save(&self, store: &Store) -> Result<()> {
        store.replace_json(&Ref::new(COVERAGE)?, self)
    }

    pub fn current(&self, story: &StoryId) -> Option<&Version> {
        let entry = self.stories.iter().find(|entry| &entry.story_id == story)?;
        entry.versions.get(entry.current)
    }

    /// Adds a delivered version and marks it current; a receipt already
    /// recorded only becomes current again.
    pub fn record(&mut self, story: &StoryId, version: Version) {
        let index = match self
            .stories
            .iter()
            .position(|entry| &entry.story_id == story)
        {
            Some(index) => index,
            None => {
                self.stories.push(Story {
                    story_id: story.clone(),
                    current: 0,
                    versions: Vec::new(),
                });
                self.stories.len() - 1
            }
        };
        let entry = &mut self.stories[index];
        if let Some(position) = entry
            .versions
            .iter()
            .position(|known| known.receipt == version.receipt)
        {
            entry.current = position;
            return;
        }
        entry.versions.push(version);
        entry.current = entry.versions.len() - 1;
    }
}
