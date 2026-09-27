use super::close;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::CycleId;
use crate::newsroom::Newsroom;
use crate::record::{CycleResult, Outcome, Stage};
use crate::store::Ref;

/// Ends an active cycle before its delivery or review is committed.
pub fn abandon(config: Config, id: CycleId, reason: &str) -> Result<u8> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::new("--reason must say why the cycle is abandoned"));
    }
    let mut newsroom = Newsroom::open(&config.newsroom)?;
    let active = newsroom
        .record()
        .cycle
        .clone()
        .filter(|cycle| cycle.id == id)
        .ok_or_else(|| Error::new(format!("cycle {id} is not active")))?;
    let store = newsroom.store().clone();
    if matches!(
        active.stage,
        Stage::Review {
            outcome: Outcome::Approved,
            ..
        }
    ) {
        return Err(Error::new(
            "run the cycle again to finish recording the delivery before abandoning it",
        ));
    }
    let reviewing = store.exists(&Ref::new(format!("work/{id}/review-outcome.json"))?)?
        || active.tasks.contains_key("readers-editor")
        || active
            .invocation
            .as_ref()
            .is_some_and(|invocation| invocation.task == "readers-editor");
    if reviewing {
        return Err(Error::new(format!(
            "the reader's editor has started reviewing cycle {id}; its outcome stands"
        )));
    }
    if let Some(invocation) = &active.invocation
        && let Some(live) = agent_launch::liveness(&store.path(&invocation.dir))
    {
        return Err(Error::new(format!(
            "a live role prevents abandonment: {live}"
        )));
    }
    if let Some(delivery) = newsroom.record().unresolved_delivery() {
        return Err(Error::new(format!(
            "delivery {} is {}; an unresolved delivery prevents abandonment; run the cycle again to finish recording the delivery",
            delivery.action, delivery.status
        )));
    }
    let delivery_selection = match &active.stage {
        Stage::Delivering { selection, .. } | Stage::CorrectionDelivery { selection, .. } => {
            Some(selection)
        }
        _ => None,
    };
    if delivery_selection.is_some_and(|selection| {
        newsroom
            .record()
            .publication
            .as_ref()
            .is_some_and(|delivery| delivery.selection == *selection)
    }) {
        return Err(Error::new(
            "run the cycle again to finish recording the delivery before abandoning it",
        ));
    }
    let result = CycleResult {
        baseline: active
            .stage
            .observed()
            .map(|observed| observed.baseline.clone()),
        cycle: id,
        outcome: Outcome::Abandoned,
        receipt: None,
        reviewed: false,
        failure: None,
        review_failure: None,
        reason: Some(reason.to_string()),
    };
    close(&mut newsroom, &result)?;
    Ok(0)
}
