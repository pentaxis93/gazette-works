//! The observer's shift: the budget, the snapshot line and the notebook.

use super::{
    Step, Work, complete, held_stories, held_story_sources, interview_command, last_edition, need,
    notebook, reporting,
};
use crate::collect::SERIES;
use crate::error::{Context, Result};
use crate::handover;
use crate::record::Done;
use crate::roles::Role;
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task, saved_inputs};
use crate::tools::ShiftKind;
use std::fs;

const TASK: &str = "observer-1";
const FILING: Filing = Filing {
    write: "budget.md, snapshot.md, notebook.md",
    tools: &["record_source"],
};

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Observe;
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let store = day.newsroom.store().clone();
    let mut inputs = Inputs::default()
        .path("capture", &day.at(&collected.baseline))
        .path("changes", &day.at(&collected.changes));
    if let Some(site) = &collected.site {
        let site = day.at(site);
        inputs = inputs.path("site", site.parent().unwrap_or(&site));
    }
    let series = Ref::new(SERIES)?;
    if store.exists(&series)? {
        inputs = inputs.path("statistics series", &day.at(&series));
    }
    // The shift replaces the notebook, so whether there was one is fixed at
    // the first launch.
    let had_notebook = match saved_inputs(day, TASK)? {
        Some(saved) => saved.get("notebook").is_some(),
        None => notebook(day).is_file(),
    };
    if had_notebook {
        inputs = inputs.path("notebook", &notebook(day));
    }
    if let Some(page) = last_edition(day)? {
        inputs = inputs.path("last edition", &page);
    }
    if let Some(held) = held_stories(day)? {
        inputs = inputs.path("held stories", &held);
    }
    inputs = inputs.text("interview command", interview_command(day));
    let handed = run_task(
        day,
        Role::Observer,
        TASK,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Observe,
            story: None,
        }),
        |output| {
            let mut problems = Vec::new();
            for file in ["budget.md", "snapshot.md", "notebook.md"] {
                if let Err(problem) = handover::prose(&output.join(file), file) {
                    problems.push(problem);
                }
            }
            match reporting::accept_sources(output) {
                Ok(sources) if problems.is_empty() => Ok(sources),
                Ok(_) => Err(problems),
                Err(more) => {
                    problems.extend(more);
                    Err(problems)
                }
            }
        },
    )?;
    let (output, sources) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    // The sources of the stories held for today stay held with them.
    let mut held = Vec::new();
    for source in held_story_sources(day)?.into_values().flatten() {
        if !held.contains(&source) {
            held.push(source);
        }
    }
    let sources = reporting::retain_sources(&store, sources, held)?;
    let kept = fs::read(output.join("notebook.md")).context(|| "cannot read notebook.md".into())?;
    store.replace(&Ref::new("notebook.md")?, &kept)?;
    let output = day.reference(&output)?;
    complete(day, &work, Done::Observe { output, sources })
}
