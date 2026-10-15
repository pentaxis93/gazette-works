//! The press: it publishes the sealed edition, reads it back and records it.
//! No role runs it.

use super::{Step, Work, complete, need};
use crate::corrections;
use crate::error::Result;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::tasks::Day;

/// Publishes the edition the makeup sealed. Delivery reads the sealed
/// edition alone; a release already published is recognised and read back.
pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Press;
    let active = day.newsroom.active()?.clone();
    let sealed = need(active.edition().cloned(), &work, "the sealed edition")?;
    let edition = candidate::verify_edition(day.newsroom.store(), &sealed)?;
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        edition.date,
    )? {
        DeliveryResult::Delivered(receipted) => {
            let store = day.newsroom.store();
            publish::record_edition_coverage(store, &sealed.reference, &receipted)?;
            for correction in &edition.corrections {
                corrections::resolve(store, &correction.notice_id, &receipted)?;
            }
            complete(
                day,
                &work,
                Done::Press {
                    receipt: receipted.receipt,
                },
            )
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
