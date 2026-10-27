//! The observer's shift: the budget, the snapshot line and the notebook.

use super::{
    Step, Work, complete, day_dir, held_stories, held_story_sources, interview_command,
    last_edition, need, notebook, reporting,
};
use crate::budget::{self, Budget};
use crate::coverage::Coverage;
use crate::error::{Context, Result};
use crate::filing::Problem;
use crate::handover;
use crate::published;
use crate::record::Done;
use crate::roles::Role;
use crate::statistics::DAY_SERIES;
use crate::store::Ref;
use crate::tasks::{self, Day, Filing, Handed, Inputs, ToolShift, run_task, saved_inputs};
use crate::tools::{ShiftKind, sources};
use std::fs;
use std::path::Path;

const TASK: &str = "observer-1";
const FILING: Filing = Filing {
    write: "snapshot.md, notebook.md",
    tools: &["record_source", "file_budget"],
    shapes: &[],
};

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Observe;
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let store = day.newsroom.store().clone();
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path("capture", &day.at(&collected.baseline))
        .path("changes", &day.at(&collected.changes));
    if let Some(site) = &collected.site {
        let site = day.at(site);
        inputs = inputs.path("site", site.parent().unwrap_or(&site));
    }
    let series = day_dir(&day.date)?.join(DAY_SERIES)?;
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
    inputs = inputs.text("interview command", interview_command(day, Role::Observer));
    let coverage = Coverage::load(&store)?;
    let hosts = tasks::own_hosts(&day.config);
    let material = active.material();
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
            for file in ["snapshot.md", "notebook.md"] {
                if let Err(problem) = handover::prose(&output.join(file), file) {
                    problems.push(problem);
                }
            }
            let descriptors = budget::descriptors(output);
            let budget = match fs::read(output.join("budget.json")) {
                Ok(bytes) => match Budget::parse(&bytes) {
                    Ok(budget) => {
                        problems.extend(budget.check(
                            &published::ids(&coverage),
                            &descriptors,
                            &hosts,
                            material,
                        ));
                        Some(budget)
                    }
                    Err(problem) => {
                        problems.push(problem);
                        None
                    }
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    problems
                        .push("budget.json is missing; file it with the file_budget tool".into());
                    None
                }
                Err(error) => {
                    problems.push(format!("budget.json cannot be read: {error}"));
                    None
                }
            };
            match reporting::accept_sources(output) {
                Ok(sources) if problems.is_empty() => {
                    let budget = budget.expect("an accepted budget parsed");
                    sources::replace_in(
                        output,
                        Path::new("budget.md"),
                        budget.render(&descriptors).as_bytes(),
                    )
                    .map_err(|error| {
                        vec![Problem::other(format!("cannot write budget.md: {error}"))]
                    })?;
                    Ok(sources)
                }
                Ok(_) => Err(problems.into_iter().map(Problem::other).collect()),
                Err(more) => {
                    problems.extend(more);
                    Err(problems.into_iter().map(Problem::other).collect())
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
