//! The press: it publishes the sealed edition, reads it back and records it.
//! No role runs it.

use super::standards::{SNAPSHOT_FINDINGS, entering_findings};
use super::{Step, Work, complete, launched::story_roles, need};
use crate::copy_desk;
use crate::corrections;
use crate::error::Result;
use crate::paper::export::Material;
use crate::paper::records::NotebookRecord;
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
    // What the press prints of the copy desk's work is settled here, before
    // the delivery; a delivery already begun prints what its intent holds.
    let printed = copy_desk::printed(&store, &active, &edition);
    // Each full story's interviews are those of its latest reporting.
    let interviews = std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.long_view)
        .chain(&edition.stories)
        .filter_map(|placed| {
            let reporting = active.latest_reporting(&placed.slug)?;
            let output = store.path(&reporting.reporting).parent()?.to_path_buf();
            Some((placed.slug.clone(), vec![output]))
        })
        .collect::<BTreeMap<_, _>>();
    let findings_for = |name: &str| -> Result<Vec<u8>> {
        let path = need(
            entering_findings(day, &active, name),
            &work,
            &format!("standards' findings for {name}"),
        )?;
        store.read(&day.reference(&path)?)
    };
    let mut findings = BTreeMap::new();
    let mut notebooks = BTreeMap::new();
    for (placed, brief) in std::iter::once((&edition.lead, false))
        .chain(edition.talker.iter().map(|placed| (placed, false)))
        .chain(edition.long_view.iter().map(|placed| (placed, false)))
        .chain(edition.stories.iter().map(|placed| (placed, false)))
        .chain(edition.briefs.iter().map(|placed| (placed, true)))
    {
        findings.insert(placed.story.clone(), findings_for(placed.slug.as_str())?);
        notebooks.insert(
            placed.story.clone(),
            NotebookRecord {
                roles: Some(story_roles(day, &active, &placed.slug, brief)?),
                works: Some(crate::works_revision().into()),
                craft: active.craft.clone(),
                key: Some(day.config.public_key.clone()),
                memos: vec![],
            },
        );
    }
    for correction in &edition.corrections {
        findings.insert(
            correction.story.clone(),
            findings_for(correction.story.as_str())?,
        );
    }
    // Standards' findings on the snapshot line enter with the line they read.
    let edition_findings = edition
        .snapshot
        .as_ref()
        .filter(|snapshot| !snapshot.line.is_empty())
        .map(|_| findings_for(SNAPSHOT_FINDINGS))
        .transpose()?;
    let material = Material {
        store: &store,
        edition: &edition,
        interviews,
        imported: false,
        findings,
        edition_findings,
        notebooks,
        printed,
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
                    unprinted: (!receipted.printed.unprinted.is_empty())
                        .then(|| receipted.printed.unprinted.join("; ")),
                    receipt: receipted.receipt,
                },
            )
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
