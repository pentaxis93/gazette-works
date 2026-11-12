//! Filing the observer's budget and rendering the desk's copy after every check passes.

use super::{Problems, ToolContext, store, write_output};
use crate::budget::{self, Budget};
use crate::coverage::Coverage;
use crate::{json, published};
use std::{fs, io};

/// Checks the budget against the published record and recorded sources,
/// then replaces the filing and the desk's rendered copy.
pub fn file_budget(context: &ToolContext, budget: Budget) -> Result<String, Problems> {
    let coverage = Coverage::load(&store(context)).map_err(|error| vec![error.to_string()])?;
    let published = published::ids(&coverage);
    let descriptors = budget::descriptors(&context.output);
    let problems = budget.check(
        context.date,
        &published,
        &descriptors,
        &context.hosts,
        context.material,
    );
    if !problems.is_empty() {
        return Err(problems
            .into_iter()
            .map(|problem| problem.text().to_string())
            .collect());
    }
    let page = context.output.join("budget.md");
    let previous = match fs::read(&page) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(vec![format!(
                "cannot read budget.md before filing: {error}"
            )]);
        }
    };
    write_output(context, "budget.md", budget.render(&descriptors).as_bytes())?;
    if let Err(mut problems) = write_output(context, "budget.json", &json::to_bytes(&budget)) {
        let restored = match previous {
            Some(bytes) => write_output(context, "budget.md", &bytes),
            None => fs::remove_file(&page).map_err(|error| {
                vec![format!(
                    "cannot remove budget.md after filing failed: {error}"
                )]
            }),
        };
        if let Err(errors) = restored {
            problems.extend(errors);
        }
        return Err(problems);
    }
    Ok("filed budget.json and rendered budget.md".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{Budget, Candidate, Entry, Measure, Span, Told, WorldItem, WorldMeasure};
    use crate::coverage::{Coverage, Story};
    use crate::ids::{EditionDate, Slug};
    use crate::tools::args::RecordSource;
    use crate::tools::test_support::context;
    use crate::tools::{ShiftKind, ToolContext, sources, store};
    use std::fs;

    fn observe() -> (tempfile::TempDir, ToolContext) {
        let (dir, context) = context(ShiftKind::Observe);
        Coverage::default().save(&store(&context)).unwrap();
        fs::create_dir_all(context.output.join("sources")).unwrap();
        for (name, url) in [
            ("a", "https://source.invalid/a"),
            ("inside", "https://gazette.example.org/x"),
        ] {
            let file = format!("sources/{name}.txt");
            fs::write(
                context.output.join(&file),
                format!("Hypothetical {name} report.\n"),
            )
            .unwrap();
            sources::record_source(
                &context,
                RecordSource {
                    public_url: url.into(),
                    description: format!("Hypothetical {name} report"),
                    file,
                    object: None,
                },
            )
            .unwrap();
        }
        (dir, context)
    }

    // Hypothetical reporting used to exercise the observer's filing.
    fn sound_budget() -> Budget {
        // The test context's date.
        let date: EditionDate = "2026-10-16".parse().unwrap();
        Budget {
            entries: vec![Entry {
                slug: Slug::new("client-arrives").unwrap(),
                happened: "A client shipped on October 16.".into(),
                told: Told::Introduction,
                significance: "Agents can now use the service.".into(),
                establish: "The release includes a working example.".into(),
                line: "A new client opens the service to agents.".into(),
                sources: vec!["sources/inside.txt.json".into()],
            }],
            long_view: vec![Candidate {
                slug: Slug::new("client-week").unwrap(),
                shows: "The client's first week brought two pauses.".into(),
                span: Span {
                    from: date,
                    to: date,
                    earlier: vec![],
                },
                measure: Measure {
                    forge: "Two pauses in a week; none before.".into(),
                    world: WorldMeasure::NoneFound {
                        searched: "Two trade indexes, on October 16, for comparable clients."
                            .into(),
                    },
                },
                establish: "The status history.".into(),
                defeat: "A pause the history omits.".into(),
                line: "The client's first week brought two pauses.".into(),
                sources: vec!["sources/inside.txt.json".into()],
            }],
            world: vec![WorldItem {
                development: "An outside report describes a client outage.".into(),
                bears_on: Some("It raises a reliability question for client-arrives.".into()),
                sources: vec!["sources/a.txt.json".into()],
            }],
        }
    }

    #[test]
    fn a_sound_filing_writes_both_files() {
        let (_dir, context) = observe();
        let budget = sound_budget();
        assert_eq!(
            file_budget(&context, budget.clone()).unwrap(),
            "filed budget.json and rendered budget.md"
        );
        assert_eq!(
            Budget::parse(&fs::read(context.output.join("budget.json")).unwrap()).unwrap(),
            budget
        );
        let page = fs::read_to_string(context.output.join("budget.md")).unwrap();
        assert!(page.starts_with("# Budget\n\n## client-arrives\n\n"));
        assert!(page.contains("Hypothetical a report (https://source.invalid/a)"));
    }

    #[test]
    fn a_filing_with_a_candidate_writes_both_files() {
        let (_dir, context) = observe();
        let mut budget = sound_budget();
        file_budget(&context, budget.clone()).unwrap();
        assert_eq!(
            Budget::parse(&fs::read(context.output.join("budget.json")).unwrap()).unwrap(),
            budget
        );
        let page = fs::read_to_string(context.output.join("budget.md")).unwrap();
        assert!(
            page.contains(
                "## Long view: client-week\n\nThe client's first week brought two pauses.\n\n"
            ),
            "{page}"
        );
        budget.long_view[0].span.to = context.date.date().next_day().unwrap().into();
        let problems = file_budget(&context, budget).unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("after the edition's date"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_filing_with_no_candidate_is_refused_and_writes_nothing() {
        let (_dir, context) = observe();
        let mut budget = sound_budget();
        budget.long_view.clear();
        assert_eq!(
            file_budget(&context, budget).unwrap_err(),
            ["the budget has no long-view candidates"]
        );
        assert!(!context.output.join("budget.json").exists());
        assert!(!context.output.join("budget.md").exists());
    }

    #[test]
    fn a_refused_filing_lists_every_problem_and_writes_nothing() {
        let (_dir, context) = observe();
        let mut budget = sound_budget();
        budget.entries[0].happened.clear();
        budget.entries[0].significance.clear();
        budget.entries[0].sources = vec!["sources/missing.json".into()];
        budget.world[0].sources = vec!["sources/inside.txt.json".into()];
        assert_eq!(
            file_budget(&context, budget).unwrap_err(),
            [
                "entry \"client-arrives\": happened must be nonblank text",
                "entry \"client-arrives\": significance must be nonblank text",
                "entry \"client-arrives\" names sources/missing.json, which is not a recorded source descriptor; record it with record_source",
                "entry \"client-arrives\" has no source on the forge (gazette.example.org); record the source on the forge the story rests on, and file a report from outside the forge under the world",
                "world item 1 has no source outside Gazette's own hosts (gazette.example.org); record the outside report it rests on",
            ]
        );
        assert!(!context.output.join("budget.json").exists());
        assert!(!context.output.join("budget.md").exists());
    }

    #[test]
    fn a_second_filing_replaces_the_first() {
        let (_dir, context) = observe();
        let mut first = sound_budget();
        let mut extra = first.entries[0].clone();
        extra.slug = Slug::new("registration-delay").unwrap();
        first.entries.push(extra);
        file_budget(&context, first.clone()).unwrap();
        let mut second = sound_budget();
        second.entries[0].line = "The client now accepts agent registrations.".into();
        second.world[0].development = "An outside report describes restored access.".into();
        file_budget(&context, second.clone()).unwrap();
        assert_eq!(
            Budget::parse(&fs::read(context.output.join("budget.json")).unwrap()).unwrap(),
            second
        );
        let page = fs::read_to_string(context.output.join("budget.md")).unwrap();
        assert!(!page.contains("## registration-delay"));
        assert!(!page.contains(&first.entries[0].line));
        assert!(!page.contains(&first.world[0].development));
        assert!(page.contains(&second.entries[0].line));
        assert!(page.contains(&second.world[0].development));
    }

    #[test]
    fn a_markdown_write_failure_leaves_no_initial_filing() {
        let (_dir, context) = observe();
        let page = context.output.join("budget.md");
        fs::write(&page, b"The desk's existing notes.\n").unwrap();
        let mut permissions = fs::metadata(&page).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&page, permissions).unwrap();

        let problems = file_budget(&context, sound_budget()).unwrap_err();

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("cannot write budget.md:"));
        assert!(!context.output.join("budget.json").exists());
        assert_eq!(fs::read(&page).unwrap(), b"The desk's existing notes.\n");
    }

    #[test]
    fn a_markdown_write_failure_preserves_the_previous_filing() {
        let (_dir, context) = observe();
        file_budget(&context, sound_budget()).unwrap();
        let before =
            ["budget.json", "budget.md"].map(|name| fs::read(context.output.join(name)).unwrap());
        let page = context.output.join("budget.md");
        let mut permissions = fs::metadata(&page).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&page, permissions).unwrap();
        let mut replacement = sound_budget();
        replacement.entries[0].line = "The client now accepts agent registrations.".into();

        let problems = file_budget(&context, replacement).unwrap_err();

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("cannot write budget.md:"));
        assert_eq!(
            ["budget.json", "budget.md"].map(|name| fs::read(context.output.join(name)).unwrap()),
            before
        );
    }

    #[test]
    fn a_json_write_failure_removes_the_initial_desk_copy() {
        let (_dir, context) = observe();
        let filing = context.output.join("budget.json");
        fs::write(&filing, b"").unwrap();
        let mut permissions = fs::metadata(&filing).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&filing, permissions).unwrap();

        let problems = file_budget(&context, sound_budget()).unwrap_err();

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("cannot write budget.json:"));
        assert!(!context.output.join("budget.md").exists());
        assert!(fs::read(&filing).unwrap().is_empty());
    }

    #[test]
    fn a_json_write_failure_restores_the_previous_desk_copy() {
        let (_dir, context) = observe();
        file_budget(&context, sound_budget()).unwrap();
        let before = ["budget.json", "budget.md"]
            .map(|name| fs::read_to_string(context.output.join(name)).unwrap());
        let filing = context.output.join("budget.json");
        let mut permissions = fs::metadata(&filing).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&filing, permissions).unwrap();
        let mut replacement = sound_budget();
        replacement.entries[0].line = "The client now accepts agent registrations.".into();

        let problems = file_budget(&context, replacement).unwrap_err();

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("cannot write budget.json:"));
        assert_eq!(
            ["budget.json", "budget.md"]
                .map(|name| fs::read_to_string(context.output.join(name)).unwrap()),
            before
        );
    }

    #[test]
    fn the_published_record_decides_what_a_follow_up_may_name() {
        let (_dir, context) = observe();
        let id = "2026-10-15-client-arrives".parse().unwrap();
        Coverage {
            stories: vec![Story {
                story_id: id,
                current: 0,
                versions: vec![],
            }],
        }
        .save(&store(&context))
        .unwrap();
        let mut budget = sound_budget();
        assert_eq!(
            file_budget(&context, budget.clone()).unwrap_err(),
            [
                "entry \"client-arrives\" is an introduction, but Gazette published 2026-10-15-client-arrives"
            ]
        );
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["2026-10-15-client-arrives".parse().unwrap()],
        };
        assert!(file_budget(&context, budget.clone()).is_ok());
        let before =
            ["budget.json", "budget.md"].map(|name| fs::read(context.output.join(name)).unwrap());
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["2026-10-15-unpublished".parse().unwrap()],
        };
        assert_eq!(
            file_budget(&context, budget).unwrap_err(),
            [
                "entry \"client-arrives\" follows up 2026-10-15-unpublished, which Gazette has not published"
            ]
        );
        assert_eq!(
            ["budget.json", "budget.md"].map(|name| fs::read(context.output.join(name)).unwrap()),
            before
        );
    }

    #[test]
    fn an_unreadable_published_record_refuses_the_filing() {
        let (_dir, context) = observe();
        fs::write(context.newsroom.join("coverage.json"), b"not json").unwrap();
        for missing in [false, true] {
            if missing {
                fs::remove_file(context.newsroom.join("coverage.json")).unwrap();
            }
            let problems = file_budget(&context, sound_budget()).unwrap_err();
            assert!(problems.join("\n").contains("coverage.json"));
            assert!(!context.output.join("budget.json").exists());
            assert!(!context.output.join("budget.md").exists());
        }
    }
}
