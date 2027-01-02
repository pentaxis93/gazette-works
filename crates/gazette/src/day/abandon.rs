use super::{close, day_dir};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::ids::EditionDate;
use crate::newsroom::Newsroom;
use crate::record::{DayResult, MEMO_TASK, Outcome};

/// Ends an active day before its edition is published or its memo begun.
pub fn abandon(config: Config, date: EditionDate, reason: &str) -> Result<u8> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::new("--reason must say why the day is abandoned"));
    }
    let mut newsroom = Newsroom::open(&config.newsroom)?;
    let active = newsroom
        .record()
        .day
        .clone()
        .filter(|day| day.date == date)
        .ok_or_else(|| Error::new(format!("day {date} is not active")))?;
    let store = newsroom.store().clone();
    let waiting =
        || Error::new("run the day again to finish recording the edition before abandoning it");
    if let Some(delivery) = newsroom.record().unresolved_delivery() {
        return Err(Error::new(format!(
            "delivery {} is {}; an unresolved delivery prevents abandonment; run the day again to finish recording the delivery",
            delivery.action, delivery.status
        )));
    }
    if active.pressed().is_some() {
        return Err(waiting());
    }
    let reviewing = store.exists(&day_dir(&date)?.join("memo-outcome.json")?)?
        || active.tasks.contains_key(MEMO_TASK)
        || active
            .invocation
            .as_ref()
            .is_some_and(|invocation| invocation.task == MEMO_TASK);
    if reviewing {
        return Err(Error::new(format!(
            "the reader's editor has started reading the edition of {date}; its memo stands"
        )));
    }
    if let Some(invocation) = &active.invocation
        && let Some(live) = agent_launch::liveness(&store.path(&invocation.dir))
    {
        return Err(Error::new(format!(
            "a live role prevents abandonment: {live}"
        )));
    }
    if let (Some(sealed), Some(delivery)) = (active.edition(), &newsroom.record().publication)
        && delivery.selection == sealed.reference
    {
        return Err(waiting());
    }
    let result = DayResult {
        date,
        outcome: Outcome::Abandoned,
        baseline: active.collected().map(|collected| collected.baseline),
        receipt: None,
        memo: false,
        failure: None,
        memo_failure: None,
        correction_failures: active.correction_failures(),
        reason: Some(reason.to_string()),
        craft_note: active.craft_note.clone(),
        craft: None,
        copy_desk: None,
        unknown_codex_features: active.unknown_codex_features.iter().cloned().collect(),
    };
    close(&mut newsroom, &result)?;
    Ok(0)
}
