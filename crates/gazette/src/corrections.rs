//! Correction notices the reader's editor issues. Each waits under
//! `corrections/` until a later day's desk corrects the published story and
//! the edition carries the corrected page.

use crate::error::Result;
use crate::ids::{EditionDate, StoryId};
use crate::json;
use crate::publish::Receipted;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingCorrection {
    pub story_id: StoryId,
    pub notice: Ref,
    /// The day whose reader's editor issued the notice.
    pub date: EditionDate,
    #[serde(with = "time::serde::rfc3339")]
    pub queued_at: OffsetDateTime,
    /// The notice's place among the memo's corrections.
    pub position: usize,
}

/// Stores the notice at `corrections/notices/<id>.md` and its pending record
/// at `corrections/<id>.json`. The ID is the first 24 hex of the SHA-256 of the
/// date, the story ID and the notice, so a repeated memo writes the same files.
///
/// A notice for a story that already has a pending notice replaces it: the
/// earlier notice is recorded at `corrections/superseded/<id>.json`, naming
/// its replacement, and is no longer pending. The story is corrected once,
/// from the reader's editor's newer reading of what is wrong.
pub fn queue(
    store: &Store,
    date: &EditionDate,
    story: &StoryId,
    notice: &str,
    queued_at: OffsetDateTime,
    position: usize,
) -> Result<String> {
    let identity = json!({"date": date, "story_id": story, "notice": notice});
    let id = json::sha256_hex(&json::to_bytes(&identity))[..24].to_string();
    let notice_ref = Ref::new(format!("corrections/notices/{id}.md"))?;
    store.write_once(&notice_ref, notice.as_bytes())?;
    let pending = PendingCorrection {
        story_id: story.clone(),
        notice: notice_ref,
        date: *date,
        queued_at,
        position,
    };
    store.write_json_once(&Ref::new(format!("corrections/{id}.json"))?, &pending)?;
    for (earlier, waiting) in self::pending(store)? {
        if earlier != id && waiting.story_id == *story {
            store.write_json_once(
                &Ref::new(format!("corrections/superseded/{earlier}.json"))?,
                &Superseded { by: id.clone() },
            )?;
        }
    }
    Ok(id)
}

/// The notice that replaced a pending notice for the same story.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Superseded {
    pub by: String,
}

/// The queued notice `id`, resolved or not.
pub fn queued(store: &Store, id: &str) -> Result<PendingCorrection> {
    store.read_json(&Ref::new(format!("corrections/{id}.json"))?)
}

/// Pending corrections, oldest first: neither resolved nor superseded.
pub fn pending(store: &Store) -> Result<Vec<(String, PendingCorrection)>> {
    let mut found = Vec::new();
    for name in store.list(&Ref::new("corrections")?)? {
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if store.exists(&Ref::new(format!("corrections/resolved/{id}.json"))?)?
            || store.exists(&Ref::new(format!("corrections/superseded/{id}.json"))?)?
        {
            continue;
        }
        let pending: PendingCorrection =
            store.read_json(&Ref::new(format!("corrections/{name}"))?)?;
        found.push((id.to_string(), pending));
    }
    found.sort_by(|(left_id, left), (right_id, right)| {
        left.queued_at
            .cmp(&right.queued_at)
            .then(left.position.cmp(&right.position))
            .then_with(|| left_id.cmp(right_id))
    });
    Ok(found)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolution {
    pub receipt: Ref,
    pub release: String,
}

/// Records the notice resolved by a verified delivery.
pub fn resolve(store: &Store, id: &str, receipted: &Receipted) -> Result<()> {
    let resolution = Resolution {
        receipt: receipted.receipt.clone(),
        release: receipted.release.clone(),
    };
    store.write_json_once(
        &Ref::new(format!("corrections/resolved/{id}.json"))?,
        &resolution,
    )
}
