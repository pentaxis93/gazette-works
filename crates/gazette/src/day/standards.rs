use super::{Step, Work, complete, need};
use crate::article::Article;
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::record::Done;
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Check(round);
    let cycle = day.newsroom.active()?.clone();
    let written = need(cycle.written(round), &work, "the draft")?;
    let reporting = need(cycle.latest_reporting(), &work, "the reporting")?;
    let task = TaskKind::Standards.round(round);
    let bytes = fs::read(day.at(&written.article))
        .context(|| "cannot read the writer's article".to_string())?;
    let article = Article::parse(&bytes).map_err(Error::new)?;
    let top = Ref::new(format!("work/{}/tasks/{task}/top.md", cycle.id))?;
    day.newsroom
        .store()
        .replace(&top, article.top().as_bytes())?;
    let inputs = Inputs::default()
        .path("top of the page", &day.at(&top))
        .path("page", &day.at(&written.page))
        .path(
            "reporting",
            &day.at(&reporting.reporting).join("reporting.md"),
        )
        .path("held evidence", &day.root().join("evidence"));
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
