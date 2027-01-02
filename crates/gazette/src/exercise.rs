//! The news conference run on one of the desk exercises in the configured
//! checkout of gazette-craft, with the checkout's charter, reader page and
//! desk skills. An exercise that holds `published.md` gives the desk that
//! page of what Gazette has published; any other exercise gives it a page
//! saying Gazette has published nothing.

use crate::bindings::Bindings;
use crate::collect::Changes;
use crate::config::Config;
use crate::coverage::Coverage;
use crate::craft::Craft;
use crate::day::conference;
use crate::error::{Context, Error, Result};
use crate::handover;
use crate::observe::compare::{Comparison, Gaps, LIMITS, Mode};
use crate::published;
use crate::roles::Role;
use crate::sandbox::Sandbox;
use crate::store::{Ref, Store};
use crate::tasks::{self, Inputs};
use std::fs;
use std::path::Path;

/// Runs the conference on the checkout's desk exercise `exercise`, writing
/// it and the desk's filing into `output`.
pub fn run(
    exercise: &str,
    output: &Path,
    bindings: &Bindings,
    gazette: &Path,
    config: &Config,
) -> Result<u8> {
    let craft = Craft::open(config)?;
    let craft = craft.at(None);
    // The exercise is written into the output, where the confined desk can
    // read it.
    let into = output.join("exercise");
    if fs::symlink_metadata(&into).is_ok() {
        fs::remove_dir_all(&into).context(|| format!("cannot clear {}", into.display()))?;
    }
    let exercise = craft.exercise(exercise, &into)?;
    let exercise = fs::canonicalize(&exercise)
        .context(|| format!("cannot read exercise {}", exercise.display()))?;
    let budget = exercise.join("budget.md");
    let snapshot = exercise.join("snapshot.md");
    handover::prose(&budget, "budget.md").map_err(Error::new)?;
    handover::prose(&snapshot, "snapshot.md").map_err(Error::new)?;
    let page = exercise.join(published::PAGE);
    let page = if fs::symlink_metadata(&page).is_ok() {
        Some(handover::prose(&page, published::PAGE).map_err(Error::new)?)
    } else {
        None
    };

    fs::create_dir_all(output).context(|| format!("cannot create {}", output.display()))?;
    let output =
        fs::canonicalize(output).context(|| format!("cannot resolve {}", output.display()))?;
    let dir = output.join("tasks/desk-conference-exercise/attempt-1");
    fs::create_dir_all(&dir).context(|| format!("cannot create {}", dir.display()))?;
    let handover = dir.join("output");
    fs::create_dir(&handover).context(|| format!("cannot create {}", handover.display()))?;
    let changes = output.join("changes.json");
    let survey = Changes {
        comparison: Comparison {
            mode: Mode::InitialSurvey,
            current: Ref::new("snapshot.md")?,
            previous: None,
            repositories: Vec::new(),
            gaps: Gaps {
                previous: None,
                current: Vec::new(),
            },
            limits: LIMITS.to_string(),
        },
        commits: Default::default(),
        statistics: None,
        notes: Vec::new(),
    };
    fs::write(
        &changes,
        serde_json::to_vec_pretty(&survey)
            .context(|| "cannot serialize exercise changes".to_string())?,
    )
    .context(|| "cannot write exercise changes".to_string())?;
    let published = output.join(published::PAGE);
    let page = match page {
        Some(page) => page,
        None => published::render(&Store::new(&output), &Coverage::default())?,
    };
    fs::write(&published, page)
        .context(|| "cannot write exercise published stories".to_string())?;
    let (charter, reader, skills) = (craft.charter()?, craft.reader()?, craft.skills(Role::Desk)?);
    let inputs = Inputs::default()
        .path("budget", &budget)
        .path("snapshot", &snapshot)
        .path("changes", &changes)
        .path("published stories", &published);
    let prompt = tasks::prompt(
        &charter,
        &reader,
        &skills,
        None,
        &inputs,
        &handover,
        &conference::FILING,
        None,
    );
    let binding = bindings.for_role(Role::Desk)?;
    let facts = tasks::launch_standalone(
        gazette,
        binding,
        Some(&Sandbox::new(
            config,
            &dir,
            &dir,
            crate::bindings::logins_but(&[binding.harness]),
        )?),
        &prompt,
        &dir,
        &output,
        serde_json::json!({"task": "desk-conference-exercise", "role": "desk", "harness": binding.harness}),
    )?;
    if let Some(refused) = &facts.refused {
        return Err(Error::new(format!("the exercise desk: {refused}")));
    }
    match (facts.code, facts.signal) {
        (Some(0), _) => {}
        (Some(code), _) => {
            return Err(Error::new(format!(
                "the exercise desk exited with status {code}"
            )));
        }
        (None, Some(signal)) => {
            return Err(Error::new(format!(
                "the exercise desk was killed by signal {signal}"
            )));
        }
        (None, None) => return Err(Error::new("the exercise desk's exit status is unknown")),
    }
    let slugs = conference::accept(&handover).map_err(|problems| {
        Error::new(
            problems
                .iter()
                .map(|problem| problem.text())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    })?;
    fs::copy(handover.join("front-page.md"), output.join("front-page.md"))
        .context(|| "cannot keep exercise front-page.md".to_string())?;
    if let Some(slug) = &slugs.long_view {
        let name = format!("long-view/{slug}.md");
        fs::create_dir_all(output.join("long-view"))
            .context(|| "cannot create exercise long-view/".to_string())?;
        fs::copy(handover.join(&name), output.join(&name))
            .context(|| format!("cannot keep exercise {name}"))?;
    }
    for (directory, slugs) in [
        ("assignments", slugs.assignments),
        ("budget-stories", slugs.budget_stories),
        ("briefs", slugs.briefs),
    ] {
        fs::create_dir_all(output.join(directory))
            .context(|| format!("cannot create exercise {directory}/"))?;
        for slug in slugs {
            let name = format!("{directory}/{slug}.md");
            fs::copy(handover.join(&name), output.join(&name))
                .context(|| format!("cannot keep exercise {name}"))?;
        }
    }
    Ok(0)
}
