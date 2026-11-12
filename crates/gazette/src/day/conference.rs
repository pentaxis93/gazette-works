//! The desk's news conference: the front page and the day's commissions.

use super::{Step, Work, complete, day_dir, held_stories, last_edition, need};
use crate::error::Result;
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover;
use crate::ids::Slug;
use crate::published;
use crate::record::Done;
use crate::roles::Role;
use crate::tasks::{Day, Filing, Handed, Inputs, run_task};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

pub(crate) const COMMISSION_RULES: &[Rule] = &[
    Rule::Prose,
    Rule::Slug,
    Rule::CommissionedOnce,
    Rule::LeadsTheEdition,
];

const LONG_VIEW_RULES: &[Rule] = &[
    Rule::Prose,
    Rule::Slug,
    Rule::CommissionedOnce,
    Rule::OneLongView,
    Rule::HasALongView,
];

pub(crate) const FILING: Filing = Filing {
    write: "front-page.md, assignments/<slug>.md, long-view/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md",
    tools: &[],
    shapes: &[
        Shape {
            file: "front-page.md",
            holds: "the desk's answers for each contender and the page it proposes",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        },
        Shape {
            file: "assignments/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
        Shape {
            file: "long-view/<slug>.md",
            holds: "the long view's commission, reported and then written: what the piece would show, what it rests on and what the reporter must establish",
            skeleton: Skeleton::Prose,
            rules: LONG_VIEW_RULES,
        },
        Shape {
            file: "budget-stories/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
        Shape {
            file: "briefs/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
    ],
};

/// The slugs the conference commissioned, each sorted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slugs {
    pub assignments: Vec<Slug>,
    pub long_view: Option<Slug>,
    pub budget_stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
}

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Conference;
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let output = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path("budget", &output.join("budget.md"))
        .path("snapshot", &output.join("snapshot.md"))
        .path("changes", &day.at(&collected.changes));
    if let Some(page) = last_edition(day)? {
        inputs = inputs.path("last edition", &page);
    }
    if let Some(held) = held_stories(day)? {
        inputs = inputs.path("held stories", &held);
    }
    inputs = inputs
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
        );
    let handed = run_task(
        day,
        Role::Desk,
        "desk-conference-1",
        &inputs,
        &FILING,
        None,
        accept,
    )?;
    let (output, slugs) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let output = day.reference(&output)?;
    complete(
        day,
        &work,
        Done::Conference {
            output,
            assignments: slugs.assignments,
            long_view: slugs.long_view,
            budget_stories: slugs.budget_stories,
            briefs: slugs.briefs,
        },
    )
}

/// `front-page.md` is prose; every `.md` under `assignments/`, `long-view/`,
/// `budget-stories/` and `briefs/` is prose named for a slug used once;
/// `long-view/` holds exactly one; the edition has at least one assignment or
/// budget story to lead, which the long view is not. Every problem is named.
pub fn accept(output: &Path) -> std::result::Result<Slugs, Vec<Problem>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("front-page.md"), "front-page.md") {
        problems.push(FILING.broke(Rule::Prose, problem));
    }
    let mut places: BTreeMap<Slug, &str> = BTreeMap::new();
    let mut found = Vec::new();
    for directory in ["assignments", "long-view", "budget-stories", "briefs"] {
        let slugs = match commissions(output, directory, &FILING) {
            Ok(slugs) => slugs,
            Err(more) => {
                problems.extend(more);
                Vec::new()
            }
        };
        for slug in &slugs {
            if let Some(first) = places.insert(slug.clone(), directory) {
                problems.push(FILING.broke(
                    Rule::CommissionedOnce,
                    format!("\"{slug}\" is commissioned in both {first}/ and {directory}/"),
                ));
            }
        }
        found.push(slugs);
    }
    let briefs = found.pop().unwrap_or_default();
    let budget_stories = found.pop().unwrap_or_default();
    let long_views = found.pop().unwrap_or_default();
    let assignments = found.pop().unwrap_or_default();
    if long_views.len() > 1 {
        problems.push(FILING.broke(
            Rule::OneLongView,
            format!(
                "long-view/ commissions {} pieces ({}); the edition has one long view",
                long_views.len(),
                long_views
                    .iter()
                    .map(Slug::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let readable = problems.is_empty();
    if readable && assignments.is_empty() && budget_stories.is_empty() {
        problems.push(FILING.broke(Rule::LeadsTheEdition, "the edition needs a story to lead"));
    }
    if readable && long_views.is_empty() {
        problems.push(FILING.broke(
            Rule::HasALongView,
            "the edition needs a long view; commission it in long-view/",
        ));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Slugs {
        assignments,
        long_view: long_views.into_iter().next(),
        budget_stories,
        briefs,
    })
}

/// The sorted slugs of the prose `.md` files in `directory`, which may be absent.
pub(crate) fn commissions(
    output: &Path,
    directory: &str,
    filing: &Filing,
) -> std::result::Result<Vec<Slug>, Vec<Problem>> {
    let path = output.join(directory);
    let entries = match fs::read_dir(&path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return match fs::symlink_metadata(&path) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
                _ => Err(vec![Problem::other(format!(
                    "cannot read {directory}/: {error}"
                ))]),
            };
        }
        Err(error) => {
            return Err(vec![Problem::other(format!(
                "cannot read {directory}/: {error}"
            ))]);
        }
    };
    let mut slugs = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| vec![Problem::other(format!("cannot read {directory}/: {error}"))])?;
        let name = entry.file_name().into_string().map_err(|_| {
            vec![filing.broke(
                Rule::Slug,
                format!("a file name in {directory}/ is not UTF-8"),
            )]
        })?;
        let Some(stem) = name.strip_suffix(".md") else {
            continue;
        };
        let label = format!("{directory}/{name}");
        let slug = Slug::new(stem)
            .map_err(|problem| vec![filing.broke(Rule::Slug, format!("{label}: {problem}"))])?;
        handover::prose(&entry.path(), &label)
            .map_err(|problem| vec![filing.broke(Rule::Prose, problem)])?;
        slugs.push(slug);
    }
    slugs.sort();
    Ok(slugs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(output: &Path, name: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "Commissioned.\n").unwrap();
    }

    fn texts(problems: Vec<Problem>) -> Vec<String> {
        problems
            .into_iter()
            .map(|problem| {
                let Problem::Rule { rule, .. } = &problem else {
                    panic!("{problem:?}");
                };
                assert!(FILING.states(*rule), "{problem:?}");
                problem.text().to_string()
            })
            .collect()
    }

    #[test]
    fn every_conference_problem_states_its_rule_or_an_io_failure() {
        use std::os::unix::ffi::OsStrExt;
        for (name, bytes, rule) in [
            ("front-page.md", &b" "[..], Rule::Prose),
            ("assignments/Bad Slug.md", &b"A commission."[..], Rule::Slug),
            ("briefs/cache-rules.md", &b" "[..], Rule::Prose),
            ("briefs/cache-rules.md", &b"\xff"[..], Rule::Prose),
        ] {
            let dir = tempfile::tempdir().unwrap();
            write(dir.path(), "front-page.md");
            write(dir.path(), "assignments/client-arrives.md");
            write(dir.path(), "long-view/client-pattern.md");
            write(dir.path(), name);
            fs::write(dir.path().join(name), bytes).unwrap();
            let problems = accept(dir.path()).unwrap_err();
            assert!(
                matches!(problems.as_slice(), [Problem::Rule { rule: found, .. }] if *found == rule),
                "{problems:?}"
            );
            texts(problems);
        }
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "front-page.md");
        write(dir.path(), "assignments/client-arrives.md");
        write(dir.path(), "long-view/client-pattern.md");
        fs::write(
            dir.path()
                .join("assignments")
                .join(std::ffi::OsStr::from_bytes(b"\xff.md")),
            "Commission.",
        )
        .unwrap();
        assert!(matches!(
            accept(dir.path()).unwrap_err().as_slice(),
            [Problem::Rule {
                rule: Rule::Slug,
                ..
            }]
        ));
        fs::remove_dir_all(dir.path().join("assignments")).unwrap();
        fs::write(dir.path().join("assignments"), "Not a directory.").unwrap();
        assert!(matches!(
            accept(dir.path()).unwrap_err().as_slice(),
            [Problem::Other(_)]
        ));
    }

    #[test]
    fn the_conference_states_the_files_it_accepts() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(FILING.shapes.len(), 5);
        let section = FILING.section();
        for shape in FILING.shapes {
            let heading = format!("## {}\n\n", shape.file);
            let prose = section
                .split(&heading)
                .nth(1)
                .unwrap()
                .split("\n\nRules:")
                .next()
                .unwrap();
            let name = shape.file.replace("<slug>", "client-arrives");
            write(dir.path(), &name);
            fs::write(dir.path().join(name), prose).unwrap();
        }
        // Each commission uses a different slug in an edition.
        fs::rename(
            dir.path().join("budget-stories/client-arrives.md"),
            dir.path().join("budget-stories/registration-delay.md"),
        )
        .unwrap();
        fs::rename(
            dir.path().join("briefs/client-arrives.md"),
            dir.path().join("briefs/cache-rules.md"),
        )
        .unwrap();
        fs::rename(
            dir.path().join("long-view/client-arrives.md"),
            dir.path().join("long-view/client-pattern.md"),
        )
        .unwrap();
        assert!(accept(dir.path()).is_ok());
    }

    #[test]
    fn a_conference_names_every_problem_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "assignments/Bad Slug.md");
        write(output, "briefs/cache-rules.md");
        write(output, "budget-stories/cache-rules.md");
        let typed = accept(output).unwrap_err();
        assert!(
            matches!(
                typed.as_slice(),
                [
                    Problem::Rule {
                        rule: Rule::Prose,
                        ..
                    },
                    Problem::Rule {
                        rule: Rule::Slug,
                        ..
                    },
                    Problem::Rule {
                        rule: Rule::CommissionedOnce,
                        ..
                    }
                ]
            ),
            "{typed:?}"
        );
        let problems = texts(typed);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!(problems[0], "front-page.md is missing");
        assert!(
            problems[1].starts_with("assignments/Bad Slug.md: slug"),
            "{problems:?}"
        );
        assert_eq!(
            problems[2],
            "\"cache-rules\" is commissioned in both budget-stories/ and briefs/"
        );
    }

    #[test]
    fn a_conference_files_a_front_page_and_commissions_by_slug() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        assert_eq!(
            texts(accept(output).unwrap_err()),
            ["front-page.md is missing"]
        );
        write(output, "front-page.md");
        assert_eq!(
            accept(output).unwrap_err(),
            [
                Problem::Rule {
                    rule: Rule::LeadsTheEdition,
                    text: "the edition needs a story to lead".into()
                },
                Problem::Rule {
                    rule: Rule::HasALongView,
                    text: "the edition needs a long view; commission it in long-view/".into()
                }
            ]
        );
        write(output, "long-view/client-pattern.md");
        write(output, "briefs/cache-rules.md");
        write(output, "assignments/late-release.md");
        write(output, "assignments/client-arrives.md");
        write(output, "budget-stories/registration-delay.md");
        write(output, "assignments/notes.txt");
        let slugs = accept(output).unwrap();
        assert_eq!(
            slugs.assignments,
            ["client-arrives", "late-release"].map(|s| Slug::new(s).unwrap())
        );
        assert_eq!(
            slugs.budget_stories,
            [Slug::new("registration-delay").unwrap()]
        );
        assert_eq!(slugs.briefs, [Slug::new("cache-rules").unwrap()]);
        write(output, "briefs/client-arrives.md");
        assert_eq!(
            texts(accept(output).unwrap_err()),
            ["\"client-arrives\" is commissioned in both assignments/ and briefs/"]
        );
        fs::remove_file(output.join("briefs/client-arrives.md")).unwrap();
        write(output, "assignments/Bad Slug.md");
        assert!(
            texts(accept(output).unwrap_err())[0]
                .starts_with("assignments/Bad Slug.md: slug \"Bad Slug\"")
        );
        fs::remove_file(output.join("assignments/Bad Slug.md")).unwrap();
        fs::write(output.join("briefs/empty.md"), " \n").unwrap();
        assert_eq!(
            texts(accept(output).unwrap_err()),
            ["briefs/empty.md is empty"]
        );
    }

    #[test]
    fn a_long_view_commission_is_accepted_beside_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "front-page.md");
        write(output, "assignments/client-arrives.md");
        write(output, "budget-stories/registration-delay.md");
        write(output, "briefs/cache-rules.md");
        write(output, "long-view/client-pattern.md");
        let slugs = accept(output).unwrap();
        assert_eq!(slugs.long_view, Some(Slug::new("client-pattern").unwrap()));
        assert_eq!(slugs.assignments, [Slug::new("client-arrives").unwrap()]);
    }

    #[test]
    fn a_conference_that_commissions_no_long_view_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "front-page.md");
        write(output, "assignments/client-arrives.md");
        write(output, "budget-stories/registration-delay.md");
        write(output, "briefs/cache-rules.md");
        let problems = accept(output).unwrap_err();
        assert_eq!(
            problems,
            [Problem::Rule {
                rule: Rule::HasALongView,
                text: "the edition needs a long view; commission it in long-view/".into()
            }]
        );
        assert_eq!(
            problems[0].restated(),
            "the edition needs a long view; commission it in long-view/\nRule: The edition has a long view: long-view/ holds its commission."
        );
        fs::create_dir(output.join("long-view")).unwrap();
        fs::write(output.join("long-view/notes.txt"), "Not a commission.\n").unwrap();
        assert_eq!(accept(output).unwrap_err(), problems);
    }

    #[test]
    fn a_second_long_view_commission_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "front-page.md");
        write(output, "assignments/client-arrives.md");
        write(output, "long-view/client-pattern.md");
        write(output, "long-view/release-rhythm.md");
        assert_eq!(
            accept(output).unwrap_err(),
            [Problem::Rule {
                rule: Rule::OneLongView,
                text: "long-view/ commissions 2 pieces (client-pattern, release-rhythm); the edition has one long view".into()
            }]
        );
    }

    #[test]
    fn a_slug_commissioned_as_a_long_view_and_an_assignment_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "front-page.md");
        write(output, "assignments/client-arrives.md");
        write(output, "long-view/client-arrives.md");
        assert_eq!(
            texts(accept(output).unwrap_err()),
            ["\"client-arrives\" is commissioned in both assignments/ and long-view/"]
        );
    }

    #[test]
    fn a_long_view_alone_does_not_lead_the_edition() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "front-page.md");
        write(output, "long-view/client-pattern.md");
        write(output, "briefs/cache-rules.md");
        assert_eq!(
            accept(output).unwrap_err(),
            [Problem::Rule {
                rule: Rule::LeadsTheEdition,
                text: "the edition needs a story to lead".into()
            }]
        );
    }
}
