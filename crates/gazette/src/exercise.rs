//! The news conference run on a prepared budget with the desk's skills: those
//! of the configured checkout of the craft, else the founding skills the
//! binary carries.

use crate::bindings::Bindings;
use crate::collect::Changes;
use crate::config::Config;
use crate::coverage::Coverage;
use crate::craft::{Craft, Skill};
use crate::day::conference;
use crate::doctrine;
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

/// Runs the conference on `exercise`: a prepared budget's directory, or with
/// a configured checkout of the craft, the name of one of its desk exercises.
pub fn run(
    exercise: &Path,
    output: &Path,
    bindings: &Bindings,
    gazette: &Path,
    config: Option<&Config>,
) -> Result<u8> {
    let craft = config
        .map(|config| Craft::open(config, &config.newsroom))
        .transpose()?
        .filter(Craft::is_checkout);
    let craft = craft.as_ref().map(|craft| craft.at(None));
    // The checkout's exercise is written into the output, where the
    // confined desk can read it.
    let prepared = match &craft {
        Some(craft) => {
            let into = output.join("exercise");
            if fs::symlink_metadata(&into).is_ok() {
                fs::remove_dir_all(&into).context(|| format!("cannot clear {}", into.display()))?;
            }
            craft.exercise(exercise.to_str().unwrap_or_default(), &into)?
        }
        None => None,
    };
    let exercise = prepared.unwrap_or_else(|| exercise.to_path_buf());
    let exercise = fs::canonicalize(&exercise)
        .context(|| format!("cannot read exercise {}", exercise.display()))?;
    let budget = exercise.join("budget.md");
    let snapshot = exercise.join("snapshot.md");
    handover::prose(&budget, "budget.md").map_err(Error::new)?;
    handover::prose(&snapshot, "snapshot.md").map_err(Error::new)?;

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
    fs::write(
        &published,
        published::render(&Store::new(&output), &Coverage::default())?,
    )
    .context(|| "cannot write exercise published stories".to_string())?;
    let (charter, reader, skills) = match &craft {
        Some(craft) => (craft.charter()?, craft.reader()?, craft.skills(Role::Desk)?),
        None => (
            doctrine::CHARTER.to_string(),
            doctrine::READER.to_string(),
            doctrine::SKILLS
                .iter()
                .filter(|(role, _, _)| *role == Role::Desk)
                .map(|(_, name, text)| Skill {
                    name: name.to_string(),
                    description: doctrine::skill_description(text).to_string(),
                    path: Path::new("skills/desk").join(name).join("SKILL.md"),
                    text: text.to_string(),
                })
                .collect(),
        ),
    };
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
    let binding = bindings.for_role(Role::Desk);
    let facts = tasks::launch_standalone(
        gazette,
        binding,
        Sandbox::for_agent(config, &dir, &dir)?.as_ref(),
        &prompt,
        &dir,
        &output,
        serde_json::json!({"task": "desk-conference-exercise", "role": "desk", "harness": binding.harness}),
    )?;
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
