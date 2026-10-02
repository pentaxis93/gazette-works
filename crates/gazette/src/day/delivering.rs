use super::{Step, Work};
use crate::error::Result;
use crate::publish::{self, DeliveryResult};
use crate::record::{Checked, Done, Outcome, Stage};
use crate::store::Ref;
use crate::tasks::Day;
use time::OffsetDateTime;

pub fn run(day: &mut Day, checked: Checked, selection: &Ref) -> Result<Step> {
    let today = OffsetDateTime::now_utc().date();
    match publish::deliver(
        &mut day.newsroom,
        &day.config,
        &day.edges.publisher,
        selection,
        today,
    )? {
        DeliveryResult::Delivered(receipted) => {
            publish::record_coverage(day.newsroom.store(), selection, &receipted)?;
            Ok(Step::Done(
                Work::Deliver,
                Done::Deliver {
                    receipt: receipted.receipt,
                },
                Stage::Review {
                    outcome: Outcome::Approved,
                    observed: Some(checked.written.reported.assigned.observed),
                    failure: None,
                },
            ))
        }
        other => {
            eprintln!("gazette: {}", other.describe());
            Ok(Step::Stop(1))
        }
    }
}
