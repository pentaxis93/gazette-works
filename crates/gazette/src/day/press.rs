//! The press: it publishes the sealed edition, reads it back and records it.
//! No role runs it.

use super::{Step, Work, complete, need};
use crate::corrections;
use crate::error::Result;
use crate::paper::export::Material;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::tasks::Day;
use std::collections::BTreeMap;

/// Publishes the edition the makeup sealed. Delivery reads the sealed
/// edition alone; a release already published is recognised and read back.
pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Press;
    let active = day.newsroom.active()?.clone();
    let sealed = need(active.edition().cloned(), &work, "the sealed edition")?;
    let store = day.newsroom.store().clone();
    let edition = candidate::verify_edition(&store, &sealed)?;
    // Each full story's interviews are those of its latest reporting.
    let interviews = std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.stories)
        .filter_map(|placed| {
            let reporting = active.latest_reporting(&placed.slug)?;
            let output = store.path(&reporting.reporting).parent()?.to_path_buf();
            Some((placed.slug.clone(), vec![output]))
        })
        .collect::<BTreeMap<_, _>>();
    let material = Material {
        store: &store,
        edition: &edition,
        interviews,
        imported: false,
    };
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        edition.date,
        &material,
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
