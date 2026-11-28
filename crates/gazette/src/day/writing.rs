//! The writer's shifts: one article per story, and the day's briefs.

use super::{
    Step, Work, commission, complete, current_brief, current_story, day_dir, held_sources, need,
    notebook,
};
use crate::article::Article;
use crate::error::Result;
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::published;
use crate::record::Done;
use crate::render;
use crate::roles::{Role, Round};
use crate::store::Store;
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task};
use crate::tools::ShiftKind;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const STORY: Filing = Filing {
    write: "writing.md",
    tools: &["file_article"],
    shapes: &[
        Shape {
            file: "writing.md",
            holds: "the writer's note to the desk: where the piece departs from its commission and why",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        },
        Shape {
            file: "article.json",
            holds: "the story for publication",
            skeleton: Skeleton::Prose,
            rules: &[Rule::ToolFiled {
                tool: "file_article",
                file: "article.json",
            }],
        },
    ],
};

const BRIEFS: Filing = Filing {
    write: "",
    tools: &["file_brief"],
    shapes: &[Shape {
        file: "briefs/<slug>/article.json",
        holds: "one of the day's briefs",
        skeleton: Skeleton::Prose,
        rules: &[Rule::ToolFiled {
            tool: "file_brief",
            file: "briefs/<slug>/article.json",
        }],
    }],
};

pub fn run(day: &mut Day, slug: &Slug, round: Round) -> Result<Step> {
    let work = Work::Write {
        story: slug.clone(),
        round,
    };
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let (label, commissioned) = need(commission(day, &active, slug), &work, "the commission")?;
    let story = StoryId::of(&day.date, slug);
    let task = format!("writer-{slug}-{}", round.number());
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
        )
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path(label, &commissioned);
    let sources = match active.latest_reporting(slug) {
        Some(reporting) => {
            inputs = inputs.path("reporting", &day.at(&reporting.reporting));
            reporting.sources
        }
        None => {
            inputs = inputs.path("budget", &day.at(&observed.output).join("budget.md"));
            if notebook(day).is_file() {
                inputs = inputs.path("notebook", &notebook(day));
            }
            observed.sources
        }
    };
    inputs = inputs.text("held source descriptors", held_sources(day, &sources));
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("desk's note", &day.at(note));
        if let Some((article, page)) = current_story(day, &active, slug) {
            inputs = inputs
                .path("current article", &article)
                .path("current page", &page);
        }
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let accepted = story.clone();
    let handed = run_task(
        day,
        Role::Writer,
        &task,
        &inputs,
        &STORY,
        Some(ToolShift {
            kind: ShiftKind::Write,
            story: Some(story.clone()),
            long_view: None,
        }),
        |output| accept_story(&store, output, &accepted, &base_url),
    )?;
    let output = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, .. } => output,
    };
    let done = Done::Write {
        article: day.reference(&output.join("article.json"))?,
        page: day.reference(&output.join("preview").join(render::page_path(&story)))?,
    };
    complete(day, &work, done)
}

fn accept_story(
    store: &Store,
    output: &Path,
    story: &StoryId,
    base_url: &str,
) -> std::result::Result<(), Vec<Problem>> {
    let mut problems = Vec::new();
    if let Err(problem) = render_article(store, output, story, base_url, "file_article") {
        problems.push(Problem::Tool {
            tool: "file_article",
            text: problem,
        });
    }
    if let Err(problem) = handover::prose(&output.join("writing.md"), "writing.md") {
        problems.push(STORY.broke(Rule::Prose, problem));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// `article.json` in `directory` parses and renders into `preview/` beside it.
/// A missing article names the tool that files it.
pub(crate) fn render_article(
    store: &Store,
    directory: &Path,
    story: &StoryId,
    base_url: &str,
    tool: &str,
) -> std::result::Result<(), String> {
    let path = directory.join("article.json");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "article.json is missing; file it with the {tool} tool"
            ));
        }
        Err(error) => return Err(format!("article.json cannot be read: {error}")),
    };
    Article::parse(&bytes)?;
    render::render_to_directory(
        store,
        &path,
        story,
        &directory.join("preview"),
        base_url,
        None,
    )?;
    Ok(())
}

/// The article at `path` parses, and renders in memory with every citation
/// and figure it names. A missing article names the tool that files it.
pub(crate) fn check_brief(
    store: &Store,
    path: &Path,
    label: &str,
    story: &StoryId,
    base_url: &str,
    tool: &str,
) -> std::result::Result<(), String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("{label} is missing; file it with the {tool} tool"));
        }
        Err(error) => return Err(format!("{label} cannot be read: {error}")),
    };
    let article = Article::parse(&bytes).map_err(|problem| format!("{label}: {problem}"))?;
    render::render(
        store,
        &article,
        story,
        base_url,
        None,
        None,
        render::Footer::Preview,
        render::Links::default(),
    )
    .map_err(|problem| format!("{label}: {problem}"))?;
    Ok(())
}

pub fn run_briefs(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::WriteBriefs(round);
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let briefs = active.briefs();
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
        )
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("budget", &day.at(&observed.output).join("budget.md"))
        .text(
            "held source descriptors",
            held_sources(day, &observed.sources),
        );
    for slug in &briefs {
        let (_, commissioned) = need(commission(day, &active, slug), &work, "the brief")?;
        inputs = inputs.path(&format!("brief ({slug})"), &commissioned);
    }
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("desk's note", &day.at(note));
        for slug in &briefs {
            if let Some(current) = current_brief(day, &active, slug) {
                inputs = inputs.path(&format!("current brief ({slug})"), &current);
            }
        }
    }
    let store = day.newsroom.store().clone();
    let base_url = day.config.public_base_url.clone();
    let date = day.date;
    let task = format!("writer-briefs-{}", round.number());
    let accepted = briefs.clone();
    let handed = run_task(
        day,
        Role::Writer,
        &task,
        &inputs,
        &BRIEFS,
        Some(ToolShift {
            kind: ShiftKind::WriteBriefs,
            story: None,
            long_view: None,
        }),
        |output| accept_briefs(&store, output, &accepted, &date, &base_url),
    )?;
    let output = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, .. } => output,
    };
    let mut articles = BTreeMap::new();
    for slug in &briefs {
        let path = output
            .join("briefs")
            .join(slug.as_str())
            .join("article.json");
        articles.insert(slug.clone(), day.reference(&path)?);
    }
    complete(day, &work, Done::WriteBriefs { articles })
}

fn accept_briefs(
    store: &Store,
    output: &Path,
    briefs: &[Slug],
    date: &EditionDate,
    base_url: &str,
) -> std::result::Result<(), Vec<Problem>> {
    let problems: Vec<Problem> = briefs
        .iter()
        .filter_map(|slug| {
            let label = format!("briefs/{slug}/article.json");
            check_brief(
                store,
                &output.join(&label),
                &label,
                &StoryId::of(date, slug),
                base_url,
                "file_brief",
            )
            .err()
            .map(|text| Problem::Tool {
                tool: "file_brief",
                text,
            })
        })
        .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARTICLE: &str = r#"{"title":"The guide","standfirst":"A hypothetical guide.","body":[{"type":"paragraph","text":"The guide describes the service."}]}"#;

    #[test]
    fn a_blank_writers_note_breaks_the_prose_rule() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        fs::write(dir.path().join("article.json"), ARTICLE).unwrap();
        fs::write(dir.path().join("writing.md"), " \n").unwrap();
        let problems = accept_story(
            &store,
            dir.path(),
            &"2026-10-28-client-arrives".parse().unwrap(),
            "https://gazette.example",
        )
        .unwrap_err();
        assert!(matches!(
            problems.as_slice(),
            [Problem::Rule {
                rule: crate::filing::Rule::Prose,
                ..
            }]
        ));
        assert_eq!(problems[0].text(), "writing.md is empty");
    }

    #[test]
    fn every_writer_problem_names_its_rule_or_filing_tool() {
        const MISSING_SOURCE: &[u8] = br#"{"title":"Guide","standfirst":"A hypothetical guide.","body":[{"type":"paragraph","text":"A claim.","citations":["evidence/sources/missing.json"]}]}"#;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        let story = "2026-10-28-client-arrives".parse().unwrap();
        for bytes in [None, Some(&b"bad json"[..]), Some(MISSING_SOURCE)] {
            if let Some(bytes) = bytes {
                fs::write(dir.path().join("article.json"), bytes).unwrap();
            }
            let problems =
                accept_story(&store, dir.path(), &story, "https://gazette.example").unwrap_err();
            assert!(matches!(
                problems.as_slice(),
                [
                    Problem::Tool {
                        tool: "file_article",
                        ..
                    },
                    Problem::Rule {
                        rule: crate::filing::Rule::Prose,
                        ..
                    }
                ]
            ));
            for problem in problems {
                match problem {
                    Problem::Rule { rule, .. } => assert!(STORY.states(rule)),
                    Problem::Tool { tool, .. } => assert!(STORY.tools.contains(&tool)),
                    Problem::Other(_) => panic!("{problem:?}"),
                }
            }
            let brief = dir.path().join("briefs/cache-rules");
            fs::create_dir_all(&brief).unwrap();
            if let Some(bytes) = bytes {
                fs::write(brief.join("article.json"), bytes).unwrap();
            }
            let problems = accept_briefs(
                &store,
                dir.path(),
                &[Slug::new("cache-rules").unwrap()],
                &"2026-10-28".parse().unwrap(),
                "https://gazette.example",
            )
            .unwrap_err();
            assert!(matches!(
                problems.as_slice(),
                [Problem::Tool {
                    tool: "file_brief",
                    ..
                }]
            ));
            assert!(BRIEFS.tools.contains(&"file_brief"));
        }
    }

    #[test]
    fn the_writer_states_the_files_it_accepts() {
        assert_eq!(STORY.shapes.len(), 2);
        assert_eq!(BRIEFS.shapes.len(), 1);
        assert!(STORY.states(crate::filing::Rule::Prose));
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        let story = "2026-10-28-client-arrives".parse().unwrap();
        let section = STORY.section();
        let prose = section
            .split("## writing.md\n\n")
            .nth(1)
            .unwrap()
            .split("\n\nRules:")
            .next()
            .unwrap();
        fs::write(dir.path().join("writing.md"), prose).unwrap();
        fs::write(dir.path().join("article.json"), ARTICLE).unwrap();
        assert!(accept_story(&store, dir.path(), &story, "https://gazette.example").is_ok());
        assert!(
            dir.path()
                .join("preview")
                .join(render::page_path(&story))
                .is_file()
        );
        let brief = dir.path().join("briefs/cache-rules");
        fs::create_dir_all(&brief).unwrap();
        fs::write(brief.join("article.json"), ARTICLE).unwrap();
        assert!(
            accept_briefs(
                &store,
                dir.path(),
                &[Slug::new("cache-rules").unwrap()],
                &"2026-10-28".parse().unwrap(),
                "https://gazette.example"
            )
            .is_ok()
        );
    }
}
