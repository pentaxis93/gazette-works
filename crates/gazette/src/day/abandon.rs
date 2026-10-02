use super::{Work, close};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::CycleId;
use crate::newsroom::Newsroom;
use crate::record::{CycleResult, Done, Outcome};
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
    let waiting =
        || Error::new("run the cycle again to finish recording the delivery before abandoning it");
    if active.done.contains_key(&Work::Deliver.name()) {
        return Err(waiting());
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
    // A candidate this cycle sealed whose verified delivery the cycle has not
    // yet recorded: the approved story, or a correction still unresolved.
    let mut undelivered: Vec<&Ref> = active
        .approved()
        .map(|sealed| &sealed.reference)
        .into_iter()
        .collect();
    for (name, done) in &active.done {
        if let (Some(Work::Correct(notice)), Done::Correct { candidate }) =
            (Work::parse(name), done)
            && !store.exists(&Ref::new(format!("corrections/resolved/{notice}.json"))?)?
        {
            undelivered.push(&candidate.reference);
        }
    }
    if newsroom
        .record()
        .publication
        .as_ref()
        .is_some_and(|delivery| undelivered.contains(&&delivery.selection))
    {
        return Err(waiting());
    }
    let result = CycleResult {
        baseline: active.observed().map(|observed| observed.baseline),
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
