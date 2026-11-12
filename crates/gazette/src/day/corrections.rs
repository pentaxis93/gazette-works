//! The desk corrects a published story a pending notice names; the corrected
//! page publishes with the day's edition. A correction that fails after its
//! repair leaves the day running and its notice pending for the next day.

use super::{Step, Work, complete, held_sources};
use crate::article::Article;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover;
use crate::ids::StoryId;
use crate::record::{Done, correction_task};
use crate::render;
use crate::roles::Role;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task};
use crate::tools::ShiftKind;
use std::fs;
use std::path::Path;

const FILING: Filing = Filing {
    write: "notice.md",
    tools: &["file_article"],
    shapes: &[
        Shape {
            file: "notice.md",
            holds: "what the story said, what is right and that Gazette has corrected it, in plain sentences readers will read under the headline",
            skeleton: Skeleton::Notice,
            rules: &[Rule::Prose],
        },
        Shape {
            file: "article.json",
            holds: "the corrected article",
            skeleton: Skeleton::Prose,
            rules: &[Rule::ToolFiled {
                tool: "file_article",
                file: "article.json",
            }],
        },
    ],
};

pub fn run(day: &mut Day, notice: &str) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let pending = corrections::pending(&store)?
        .into_iter()
        .find(|(id, _)| id == notice)
        .map(|(_, pending)| pending)
        .ok_or_else(|| Error::new(format!("correction {notice} is not pending")))?;
    let version = Coverage::load(&store)?
        .current(&pending.story_id)
        .cloned()
        .ok_or_else(|| {
            Error::new(format!(
                "correction {notice} names {}, which has no delivered version",
                pending.story_id
            ))
        })?;
    let bytes = fs::read(day.at(&version.article))
        .context(|| "cannot read the published article".to_string())?;
    let (_, uncertainty) = Article::parse_retained(&bytes).map_err(Error::new)?;
    let task = correction_task(notice);
    let story = pending.story_id.clone();
    let mut inputs = Inputs::default()
        .path("correction notice", &day.at(&pending.notice))
        .path("published article", &day.at(&version.article))
        .text(
            "held source descriptors",
            held_sources(day, &version.sources),
        );
    if let Some(text) = uncertainty {
        inputs = inputs.text("earlier uncertainty", text);
    }
    let held = corrections::held_findings(notice)?;
    if store.exists(&held)? {
        inputs = inputs.path("earlier findings", &day.at(&held));
    }
    let base_url = day.config.public_base_url.clone();
    let accepted = story.clone();
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Correct,
            story: Some(story.clone()),
            long_view: None,
        }),
        |output| accept(output, &store, &accepted, &base_url),
    )?;
    let (output, public_notice) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let bytes = fs::read(output.join("article.json"))
        .context(|| "cannot read the corrected article".to_string())?;
    let sources = Article::parse(&bytes)
        .map_err(Error::new)?
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect::<Result<Vec<_>>>()?;
    complete(
        day,
        &Work::Correct(notice.to_string()),
        Done::Correct {
            article: day.reference(&output.join("article.json"))?,
            sources,
            notice: public_notice.trim().to_string(),
        },
    )
}

fn accept(
    output: &Path,
    store: &Store,
    accepted: &StoryId,
    base_url: &str,
) -> std::result::Result<String, Vec<Problem>> {
    let mut problems = Vec::new();
    let notice = match handover::prose(&output.join("notice.md"), "notice.md") {
        Ok(notice) => Some(notice),
        Err(problem) => {
            problems.push(FILING.broke(Rule::Prose, problem));
            None
        }
    };
    let article = match fs::read(output.join("article.json")) {
        Ok(bytes) => Article::parse(&bytes).map(Some).unwrap_or_else(|problem| {
            problems.push(Problem::Tool {
                tool: "file_article",
                text: problem,
            });
            None
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            problems.push(Problem::Tool {
                tool: "file_article",
                text: "article.json is missing; file it with the file_article tool".into(),
            });
            None
        }
        Err(error) => {
            problems.push(Problem::Tool {
                tool: "file_article",
                text: format!("article.json cannot be read: {error}"),
            });
            None
        }
    };
    if let Some(article) = &article {
        problems.extend(
            super::finishing::pointer_problems(store, accepted.as_str(), article, "file_article")
                .into_iter()
                .map(|problem| {
                    let cause = problem
                        .text()
                        .strip_suffix("; hold the story or return it to reporting")
                        .unwrap_or(problem.text());
                    Problem::Tool {
                        tool: "file_article",
                        text: format!("{cause}; cite a source that resolves"),
                    }
                }),
        );
    }
    if let (Some(notice), Some(_)) = (&notice, &article)
        && let Err(problem) = render::render_to_directory(
            store,
            &output.join("article.json"),
            accepted,
            &output.join("preview"),
            base_url,
            Some(notice),
        )
    {
        problems.push(Problem::Tool {
            tool: "file_article",
            text: problem,
        });
    }
    match notice {
        Some(notice) if problems.is_empty() => Ok(notice),
        _ => Err(problems),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filing::{Skeleton, skeleton};

    const ARTICLE: &str = r#"{"title":"The guide","standfirst":"A hypothetical guide.","body":[{"type":"paragraph","text":"The guide describes the service."}]}"#;

    #[test]
    fn every_correction_problem_names_its_rule_or_file_article() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::store::Store::new(dir.path());
        let output = dir.path().join("correction");
        fs::create_dir_all(&output).unwrap();
        let story = "2026-10-16-client-arrives".parse().unwrap();
        for (notice, article) in [
            (None, None),
            (Some(" "), Some(ARTICLE)),
            (Some("A correction."), Some("{}")),
        ] {
            for name in ["notice.md", "article.json"] {
                let _ = fs::remove_file(output.join(name));
            }
            if let Some(text) = notice {
                fs::write(output.join("notice.md"), text).unwrap();
            }
            if let Some(text) = article {
                fs::write(output.join("article.json"), text).unwrap();
            }
            let problems =
                accept(&output, &store, &story, "https://gazette.example.org").unwrap_err();
            assert!(!problems.is_empty());
            for problem in problems {
                match problem {
                    Problem::Rule { rule, .. } => assert!(FILING.states(rule)),
                    Problem::Tool { tool, .. } => assert_eq!(tool, "file_article"),
                    Problem::Other(_) => panic!("{problem:?}"),
                }
            }
        }
        let section = FILING.section();
        let rendered = section
            .split("```\n")
            .nth(1)
            .unwrap()
            .split("\n```")
            .next()
            .unwrap();
        fs::write(
            output.join("notice.md"),
            rendered
                .replace("<date>", "16 October")
                .replace("<what it said>", "the service was open")
                .replace("<What is right>", "The service opens tomorrow"),
        )
        .unwrap();
        fs::write(output.join("article.json"), ARTICLE).unwrap();
        assert!(accept(&output, &store, &story, "https://gazette.example.org").is_ok());
    }

    #[test]
    fn correction_evidence_problems_name_file_article() {
        use crate::handover::{Pointer, SourceDescriptor};
        let (dir, commit) = crate::test_support::mirror_with_file("README.md");
        let store = Store::new(dir.path());
        let output = dir.path().join("correction");
        fs::create_dir(&output).unwrap();
        let story = "2026-10-16-client-arrives".parse().unwrap();
        fs::write(output.join("notice.md"), "Gazette has corrected the story.").unwrap();
        fs::create_dir(output.join("article.json")).unwrap();
        let problems = accept(&output, &store, &story, "https://gazette.example.org").unwrap_err();
        assert!(
            matches!(
                problems.as_slice(),
                [Problem::Tool {
                    tool: "file_article",
                    ..
                }]
            ),
            "{problems:?}"
        );
        fs::remove_dir(output.join("article.json")).unwrap();
        let cited = ARTICLE.replace(
            r#""text":"The guide describes the service.""#,
            r#""text":"The guide describes the service.","citations":["evidence/sources/x.json"]"#,
        );
        fs::write(output.join("article.json"), &cited).unwrap();
        let problems = accept(&output, &store, &story, "https://gazette.example.org").unwrap_err();
        // Both the source lookup and the preview need the missing descriptor.
        assert_eq!(problems.len(), 2, "{problems:?}");
        for problem in problems {
            assert!(
                matches!(
                    problem,
                    Problem::Tool {
                        tool: "file_article",
                        ..
                    }
                ),
                "{problem:?}"
            );
        }
        store
            .write_once(&Ref::new("evidence/held/guide").unwrap(), b"text\n")
            .unwrap();
        store
            .write_json_once(
                &Ref::new("evidence/sources/x.json").unwrap(),
                &SourceDescriptor {
                    public_url: "https://example.org/guide".into(),
                    captured_at: "2026-10-25T00:00:00Z".into(),
                    description: "The hypothetical guide".into(),
                    file: "evidence/held/guide".into(),
                    revision: None,
                    pointer: Some(Pointer::File {
                        repository: "rad:zMirror".into(),
                        commit,
                        path: "docs/guide.md".into(),
                    }),
                },
            )
            .unwrap();
        let problems = accept(&output, &store, &story, "https://gazette.example.org").unwrap_err();
        assert!(!problems.is_empty());
        for problem in problems {
            assert!(
                matches!(
                    problem,
                    Problem::Tool {
                        tool: "file_article",
                        ..
                    }
                ),
                "{problem:?}"
            );
            assert!(
                problem.text().ends_with("; cite a source that resolves"),
                "{problem:?}"
            );
        }
    }

    #[test]
    fn the_correction_states_the_notice_readers_will_read() {
        assert!(FILING.shapes.iter().any(|shape| shape.file == "notice.md"));
        assert_eq!(
            skeleton(Skeleton::Notice),
            "A Gazette story on <date> said <what it said>. <What is right>. Gazette has corrected the story."
        );
    }
}
