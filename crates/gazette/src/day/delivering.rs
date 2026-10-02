use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::publish::{self, DeliveryResult, candidate};
use crate::record::Done;
use crate::tasks::Day;
use time::OffsetDateTime;

/// Delivers the approved story. Delivery reads the sealed candidate alone.
pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Deliver;
    let sealed = need(
        day.newsroom.active()?.approved().cloned(),
        &work,
        "the approved story",
    )?;
    candidate::verify(day.newsroom.store(), &sealed)?;
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        &sealed.reference,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), &sealed.reference, &receipted)?;
            complete(
                day,
                &work,
                Done::Deliver {
                    receipt: receipted.receipt,
                },
            )
        }
        other => Ok(Step::Waiting(other.describe())),
    }
}
