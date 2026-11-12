//! The observer's shift: the budget, the snapshot line and the notebook.

use super::{
    Step, Work, complete, day_dir, held_stories, held_story_sources, interview_command,
    last_edition, need, notebook, reporting, statistics_inputs,
};
use crate::budget::{self, Budget, Material};
use crate::coverage::Coverage;
use crate::error::{Context, Result};
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover::{self, SourceDescriptor};
use crate::ids::{EditionDate, StoryId};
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
    shapes: &[
        Shape {
            file: "snapshot.md",
            holds: "one line saying what moved on the forge, then the day's reading",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        },
        Shape {
            file: "notebook.md",
            holds: "the observer's memory: the recorded sources under each budget entry",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        },
        Shape {
            file: "budget.json",
            holds: "the observer's budget",
            skeleton: Skeleton::Prose,
            rules: &[Rule::ToolFiled {
                tool: "file_budget",
                file: "budget.json",
            }],
        },
        Shape {
            file: "sources/<name>.json",
            holds: "the recorded source descriptors",
            skeleton: Skeleton::Prose,
            rules: &[Rule::ToolFiled {
                tool: "record_source",
                file: "sources/<name>.json",
            }],
        },
    ],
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
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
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
    inputs = statistics_inputs(day, inputs)?;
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
    inputs = inputs.text("interview command", interview_command(day, Role::Observer)?);
    let coverage = Coverage::load(&store)?;
    let hosts = tasks::own_hosts(&day.config);
    let material = active.material();
    let date = day.date;
    let handed = run_task(
        day,
        Role::Observer,
        TASK,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Observe,
            story: None,
            long_view: None,
        }),
        |output| accept(output, date, &published::ids(&coverage), &hosts, material),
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
    // The accepted budget stays findable once the day's record is gone,
    // whichever way the day ends.
    store.replace_json(
        &day_dir(&day.date)?.join(crate::world::OBSERVED)?,
        &crate::world::Observed {
            output: output.clone(),
        },
    )?;
    complete(day, &work, Done::Observe { output, sources })
}

fn accept(
    output: &Path,
    date: EditionDate,
    published: &[StoryId],
    hosts: &[String],
    material: Material,
) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, Vec<Problem>> {
    let mut problems = Vec::new();
    for file in ["snapshot.md", "notebook.md"] {
        if let Err(problem) = handover::prose(&output.join(file), file) {
            problems.push(FILING.broke(Rule::Prose, problem));
        }
    }
    let descriptors = budget::descriptors(output);
    let budget = match fs::read(output.join("budget.json")) {
        Ok(bytes) => match Budget::parse(&bytes) {
            Ok(budget) => {
                problems.extend(budget.check(date, published, &descriptors, hosts, material));
                Some(budget)
            }
            Err(problem) => {
                problems.push(Problem::Tool {
                    tool: "file_budget",
                    text: problem,
                });
                None
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            problems.push(Problem::Tool {
                tool: "file_budget",
                text: "budget.json is missing; file it with the file_budget tool".into(),
            });
            None
        }
        Err(error) => {
            problems.push(Problem::Tool {
                tool: "file_budget",
                text: format!("budget.json cannot be read: {error}"),
            });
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
            .map_err(|error| vec![Problem::other(format!("cannot write budget.md: {error}"))])?;
            Ok(sources)
        }
        Ok(_) => Err(problems),
        Err(more) => {
            problems.extend(more);
            Err(problems)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound_filing(output: &Path) {
        let section = FILING.section();
        for name in ["snapshot.md", "notebook.md"] {
            let heading = format!("## {name}\n\n");
            let prose = section
                .split(&heading)
                .nth(1)
                .unwrap()
                .split("\n\nRules:")
                .next()
                .unwrap();
            fs::write(output.join(name), prose).unwrap();
        }
        fs::create_dir(output.join("sources")).unwrap();
        for (name, host) in [("forge", "gazette.example"), ("world", "outside.example")] {
            fs::write(
                output.join(format!("sources/{name}.txt")),
                "A hypothetical release record.",
            )
            .unwrap();
            fs::write(
                output.join(format!("sources/{name}.json")),
                crate::json::to_bytes(&serde_json::json!({
                    "public_url": format!("https://{host}/release"),
                    "captured_at": "2026-10-28T00:00:00Z",
                    "description": "A hypothetical release record",
                    "file": format!("sources/{name}.txt")
                })),
            )
            .unwrap();
        }
        fs::write(output.join("budget.json"), br#"{"entries":[{"slug":"client-arrives","happened":"A hypothetical client shipped.","told":{"kind":"introduction"},"significance":"Agents can use it.","establish":"The release includes an example.","line":"A client opens the service to agents.","sources":["sources/forge.json"]}],"long_view":[{"slug":"client-month","shows":"A hypothetical client's first month.","span":{"from":"2026-10-01","to":"2026-10-28","earlier":[]},"measure":{"forge":"The forge's first client.","world":{"kind":"rests_on","sources":["sources/world.json"]}},"establish":"Its users.","defeat":"An earlier client.","line":"A month of the client.","sources":["sources/forge.json"]}],"world":[{"development":"A hypothetical outside report describes an outage.","sources":["sources/world.json"]}]}"#).unwrap();
    }

    #[test]
    fn every_observer_problem_names_its_rule_or_filing_tool() {
        for (name, bytes) in [
            ("snapshot.md", &b" "[..]),
            ("notebook.md", &b"\xff"[..]),
            ("budget.json", &b"bad json"[..]),
            ("budget.json", &br#"{"entries":[],"world":[]}"#[..]),
            ("sources/forge.json", &b"{}"[..]),
        ] {
            let dir = tempfile::tempdir().unwrap();
            sound_filing(dir.path());
            fs::write(dir.path().join(name), bytes).unwrap();
            let problems = accept(
                dir.path(),
                "2026-10-28".parse().unwrap(),
                &[],
                &["gazette.example".into()],
                budget::Material::Live,
            )
            .unwrap_err();
            assert!(!problems.is_empty());
            for problem in problems {
                match problem {
                    Problem::Rule { rule, .. } => assert!(FILING.states(rule)),
                    Problem::Tool { tool, .. } => assert!(FILING.tools.contains(&tool)),
                    Problem::Other(_) => panic!("{problem:?}"),
                }
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let problems = accept(
            dir.path(),
            "2026-10-28".parse().unwrap(),
            &[],
            &[],
            budget::Material::Live,
        )
        .unwrap_err();
        assert!(matches!(
            problems.as_slice(),
            [
                Problem::Rule {
                    rule: crate::filing::Rule::Prose,
                    ..
                },
                Problem::Rule {
                    rule: crate::filing::Rule::Prose,
                    ..
                },
                Problem::Tool {
                    tool: "file_budget",
                    ..
                }
            ]
        ));
    }

    #[test]
    fn the_observer_states_the_files_it_accepts() {
        assert_eq!(FILING.shapes.len(), 4);
        assert!(FILING.states(crate::filing::Rule::Prose));
        let dir = tempfile::tempdir().unwrap();
        sound_filing(dir.path());
        assert_eq!(
            accept(
                dir.path(),
                "2026-10-28".parse().unwrap(),
                &[],
                &["gazette.example".into()],
                budget::Material::Live
            )
            .unwrap()
            .len(),
            2
        );
        assert!(dir.path().join("budget.md").is_file());
    }
}
