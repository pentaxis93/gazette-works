use super::{Step, Work, complete, need};
use crate::error::Result;
use crate::handover;
use crate::record::Done;
use crate::roles::{Round, TaskKind};
use crate::tasks::{Day, Handed, Inputs, run_task};

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Check(round);
    let cycle = day.newsroom.active()?.clone();
    let written = need(cycle.written(round), &work, "the draft")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let inputs = Inputs::default()
        .path("page", &day.at(&written.page))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .path("held evidence", &day.root().join("evidence"));
    let task = TaskKind::Standards.round(round);
    let handed = run_task(day, TaskKind::Standards, &task, &inputs, |output| {
        handover::prose(&output.join("findings.md"), "findings.md").map(|_| ())
    })?;
    match handed {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted { output, .. } => {
            let findings = day.reference(&output.join("findings.md"))?;
            complete(day, &work, Done::Check { findings })
        }
    }
}
