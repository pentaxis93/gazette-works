use super::{Step, Work, hold};
use crate::error::Result;
use crate::handover;
use crate::record::{Checked, Done, Stage, Written};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};

pub fn run(day: &mut Day, written: Written, round: Round, first_note: Option<Ref>) -> Result<Step> {
    let inputs = Inputs::default()
        .path("page", &day.at(&written.page))
        .path(
            "reporting",
            &day.at(&written.reported.reporting).join("reporting.md"),
        )
        .path("held evidence", &day.root().join("evidence"));
    let task = TaskKind::Standards.round(round);
    let handed = run_task(day, TaskKind::Standards, &task, &inputs, |output| {
        handover::prose(&output.join("findings.md"), "findings.md").map(|_| ())
    })?;
    match handed {
        Handed::Failed(problem) => Ok(hold(Some(written.reported.assigned.observed), problem)),
        Handed::Accepted { output, .. } => {
            let checked = Checked {
                findings: day.reference(&output.join("findings.md"))?,
                written,
            };
            Ok(Step::Done(
                Work::Check(round),
                Done::Check {
                    findings: checked.findings.clone(),
                },
                Stage::Finishing {
                    checked,
                    round,
                    first_note,
                },
            ))
        }
    }
}
