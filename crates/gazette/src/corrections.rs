//! Correction notices the reader's editor issues. Each waits under
//! `corrections/` until the next cycle's editor corrects the published story.

use crate::error::Result;
use crate::ids::{CycleId, StoryId};
use crate::json;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingCorrection {
    pub story_id: StoryId,
    pub notice: Ref,
    pub cycle: CycleId,
    #[serde(with = "time::serde::rfc3339")]
    pub queued_at: OffsetDateTime,
    /// The notice's place among the review's corrections.
    pub position: usize,
}

/// Stores the notice at `corrections/notices/<id>.md` and its pending record
/// at `corrections/<id>.json`. The ID is the first 24 hex of the SHA-256 of the
/// cycle, the story ID and the notice, so a repeated review writes the same files.
pub fn queue(
    store: &Store,
    cycle: &CycleId,
    story: &StoryId,
    notice: &str,
    queued_at: OffsetDateTime,
    position: usize,
) -> Result<String> {
    let identity = json!({"cycle": cycle, "story_id": story, "notice": notice});
    let id = json::sha256_hex(&json::to_bytes(&identity))[..24].to_string();
    let notice_ref = Ref::new(format!("corrections/notices/{id}.md"))?;
    store.write_once(&notice_ref, notice.as_bytes())?;
    let pending = PendingCorrection {
        story_id: story.clone(),
        notice: notice_ref,
        cycle: cycle.clone(),
        queued_at,
        position,
    };
    store.write_json_once(&Ref::new(format!("corrections/{id}.json"))?, &pending)?;
    Ok(id)
}
