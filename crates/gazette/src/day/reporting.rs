//! The reporter's shift: the reporting and its retained sources.

use super::{
    LONG_VIEW_COMMISSION, Step, Work, commission, complete, day_dir, held_story_sources,
    interview_command, need, notebook, statistics_inputs,
};
use crate::bindings::Binding;
use crate::error::Result;
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover::{self, SourceDescriptor};
use crate::ids::{EditionDate, Slug};
use crate::json;
use crate::png_check;
use crate::published;
use crate::record::Done;
use crate::roles::{Role, Round};
use crate::store::{Ref, Store};
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task};
use crate::tools::ShiftKind;
use std::fs;
use std::io;
use std::path::Path;

const FILING: Filing = Filing {
    write: "reporting.md",
    tools: &["record_source"],
    shapes: &[
        Shape {
            file: "reporting.md",
            holds: "the reporter's hand-over to the desk: what the story is, what the record establishes and what it does not",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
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

pub fn run(day: &mut Day, slug: &Slug, round: Round) -> Result<Step> {
    let work = Work::Report {
        story: slug.clone(),
        round,
    };
    let active = day.newsroom.active()?.clone();
    let collected = need(active.collected(), &work, "the collection")?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let (kind, assignment) = need(commission(day, &active, slug), &work, "the assignment")?;
    // A long view's reporter receives it under its own label, so the shift
    // knows which piece it has.
    let label = if kind == LONG_VIEW_COMMISSION {
        kind
    } else {
        "assignment"
    };
    let budget = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
        )
        .path(label, &assignment)
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("budget", &budget.join("budget.md"));
    if notebook(day).is_file() {
        inputs = inputs.path("notebook", &notebook(day));
    }
    inputs = inputs
        .path("capture", &day.at(&collected.baseline))
        .path("changes", &day.at(&collected.changes))
        .path("held evidence", &day.root().join("evidence"))
        .text("interview command", interview_command(day, Role::Reporter)?);
    inputs = statistics_inputs(day, inputs)?;
    // A story held from an earlier day keeps the sources it was held with.
    let mut held = held_story_sources(day)?
        .remove(slug.as_str())
        .unwrap_or_default();
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("desk's note", &day.at(note));
        if let Some(first) = active.reporting(slug, Round::First) {
            inputs = inputs.path("first reporting", &day.at(&first.reporting));
            held = first.sources;
        }
    }
    let task = format!("reporter-{slug}-{}", round.number());
    let newsroom = day.root();
    let binding = day.bindings.interview().clone();
    let interviewing = Interviewing {
        newsroom: &newsroom,
        binding: &binding,
        date: day.date,
    };
    let handed = run_task(
        day,
        Role::Reporter,
        &task,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Report,
            story: None,
            long_view: None,
        }),
        |output| accept(output, &interviewing),
    )?;
    let (output, sources) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let store = day.newsroom.store().clone();
    let sources = retain_sources(&store, sources, held)?;
    let reporting = day.reference(&output.join("reporting.md"))?;
    complete(day, &work, Done::Report { reporting, sources })
}

fn accept(
    output: &Path,
    interviewing: &Interviewing,
) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, Vec<Problem>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("reporting.md"), "reporting.md") {
        problems.push(FILING.broke(Rule::Prose, problem));
    }
    if let Err(more) = accept_interviews(output, interviewing) {
        problems.extend(more);
    }
    match accept_sources(output) {
        Ok(sources) if problems.is_empty() => Ok(sources),
        Ok(_) => Err(problems),
        Err(more) => {
            problems.extend(more);
            Err(problems)
        }
    }
}

/// Keeps each accepted source's capture under `evidence/` and a durable
/// descriptor naming it, adding each descriptor to `held` once.
pub(crate) fn retain_sources(
    store: &Store,
    sources: Vec<(SourceDescriptor, Vec<u8>)>,
    mut held: Vec<Ref>,
) -> Result<Vec<Ref>> {
    for (descriptor, bytes) in sources {
        let digest = json::sha256_hex(&bytes);
        let file = if is_png(&descriptor.file) {
            Ref::new(format!("evidence/assets/{digest}.png"))?
        } else {
            Ref::new(format!("evidence/held/{digest}"))?
        };
        store.write_once(&file, &bytes)?;
        let durable = json::to_bytes(&SourceDescriptor {
            file: file.to_string(),
            ..descriptor
        });
        let reference = Ref::new(format!(
            "evidence/sources/{}.json",
            json::sha256_hex(&durable)
        ))?;
        store.write_once(&reference, &durable)?;
        if !held.contains(&reference) {
            held.push(reference);
        }
    }
    Ok(held)
}

pub(crate) fn is_png(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".png")
}

/// Each `sources/*.json` is a source descriptor whose file exists inside the
/// output and outside any interview, and a `.png` file passes the PNG check.
/// An absent `sources/` is an empty list. Every problem is reported.
pub fn accept_sources(
    output: &Path,
) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, Vec<Problem>> {
    let directory = output.join("sources");
    let mut names = match fs::read_dir(&directory) {
        Ok(entries) => source_names(entries).map_err(|text| {
            vec![Problem::Tool {
                tool: "record_source",
                text,
            }]
        })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match fs::symlink_metadata(&directory) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Vec::new(),
                _ => {
                    return Err(vec![Problem::Tool {
                        tool: "record_source",
                        text: format!("cannot read sources/: {error}"),
                    }]);
                }
            }
        }
        Err(error) => {
            return Err(vec![Problem::Tool {
                tool: "record_source",
                text: format!("cannot read sources/: {error}"),
            }]);
        }
    };
    names.sort();
    let mut sources = Vec::new();
    let mut problems = Vec::new();
    for name in names {
        match accept_source(output, &directory, &name) {
            Ok(source) => sources.push(source),
            Err(text) => problems.push(Problem::Tool {
                tool: "record_source",
                text,
            }),
        }
    }
    if problems.is_empty() {
        Ok(sources)
    } else {
        Err(problems)
    }
}

/// What the works knows of the interviews a reporting shift ran: the
/// newsroom whose mirrors they questioned, the binding every interview runs
/// on and the day they ran within.
pub struct Interviewing<'a> {
    pub newsroom: &'a Path,
    pub binding: &'a Binding,
    pub date: EditionDate,
}

/// Only labelled interviews under `interviews/` may enter the story's record,
/// and only with a label whose every field agrees with what the works knows:
/// the notebook prints the label as Gazette's account of the interview.
pub fn accept_interviews(
    output: &Path,
    interviewing: &Interviewing,
) -> std::result::Result<(), Vec<Problem>> {
    let directory = output.join("interviews");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return match fs::symlink_metadata(&directory) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Ok(()),
                _ => Err(vec![Problem::other(format!(
                    "cannot read interviews/: {error}"
                ))]),
            };
        }
        Err(error) => {
            return Err(vec![Problem::other(format!(
                "cannot read interviews/: {error}"
            ))]);
        }
    };
    let mut problems = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                problems.push(format!("cannot read interviews/: {error}"));
                continue;
            }
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {}
            Ok(_) => continue,
            Err(error) => {
                problems.push(format!("cannot inspect interviews/: {error}"));
                continue;
            }
        }
        let interview = entry.path();
        let name = format!("interviews/{}", entry.file_name().to_string_lossy());
        match fs::read(interview.join(crate::interview::LABEL)) {
            Ok(bytes) => {
                match serde_json::from_slice::<crate::paper::records::InterviewLabel>(&bytes) {
                    Ok(label) => problems.extend(
                        label_problems(&label, &interview, interviewing)
                            .into_iter()
                            .map(|problem| format!("{name}/interview.json: {problem}")),
                    ),
                    Err(error) => problems.push(format!("{name}/interview.json: {error}")),
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if interview.join(crate::interview::MARKER).is_file() {
                    problems.push(format!("{name} has no label, so the story cannot rely on it: only an interview of a repository from the newsroom's mirrors at a revision is labelled; keep research interviews outside interviews/"));
                }
            }
            Err(error) => problems.push(format!("{name}/interview.json: {error}")),
        }
    }
    problems.sort();
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.into_iter().map(Problem::other).collect())
    }
}

/// Each field of an interview's label that disagrees with what the works
/// knows. The interview command writes the label; nothing else may.
fn label_problems(
    label: &crate::paper::records::InterviewLabel,
    interview: &Path,
    interviewing: &Interviewing,
) -> Vec<String> {
    let mut problems = Vec::new();
    if label.asked_by != Role::Reporter {
        problems.push(format!(
            "asked_by names the {}; a story relies only on its reporter's interviews",
            label.asked_by.name()
        ));
    }
    if !handover::valid_repository(&label.repository) {
        problems.push("repository must be rad: followed by base58 characters".into());
    } else if !handover::valid_object_id(&label.revision) {
        problems.push("revision must be 40 lowercase hex characters".into());
    } else {
        let mirror = crate::pointers::mirror(interviewing.newsroom, &label.repository);
        if crate::git::git(
            &mirror,
            &[
                "cat-file",
                "-e",
                "--end-of-options",
                &format!("{}^{{commit}}", label.revision),
            ],
        )
        .is_err()
        {
            problems.push(format!(
                "revision {} is no commit in the newsroom's mirror sources/{}",
                &label.revision[..7],
                label.repository
            ));
        }
    }
    if label.harness != interviewing.binding.harness || label.model != interviewing.binding.model {
        problems.push(format!(
            "the interview ran on {} in {}, not {} in {}",
            interviewing.binding.model,
            interviewing.binding.harness.program(),
            label.model,
            label.harness.program()
        ));
    }
    match fs::read_to_string(interview.join("questions.md")) {
        Ok(text) => {
            let counted = crate::interview::count_questions(&text);
            if label.questions != counted {
                problems.push(format!(
                    "questions says {}; questions.md numbers {counted}",
                    label.questions
                ));
            }
        }
        Err(error) => problems.push(format!("questions.md: {error}")),
    }
    let today = EditionDate::from(time::OffsetDateTime::now_utc().date());
    match label.date.parse::<EditionDate>() {
        Ok(date) if interviewing.date <= date && date <= today => {}
        _ => problems.push(format!(
            "date {} is not a day from {} to {today}, when the interview could have run",
            label.date, interviewing.date
        )),
    }
    problems
}

fn accept_source(
    output: &Path,
    directory: &Path,
    name: &str,
) -> std::result::Result<(SourceDescriptor, Vec<u8>), String> {
    let bytes =
        fs::read(directory.join(name)).map_err(|error| format!("sources/{name}: {error}"))?;
    let descriptor =
        SourceDescriptor::parse(&bytes).map_err(|problem| format!("sources/{name}: {problem}"))?;
    let file = output.join(&descriptor.file);
    let meta = fs::symlink_metadata(&file)
        .map_err(|_| format!("sources/{name} names {}, which is missing", descriptor.file))?;
    if !meta.is_file() {
        return Err(format!(
            "sources/{name} names {}, which is not a regular file",
            descriptor.file
        ));
    }
    let resolved =
        fs::canonicalize(&file).map_err(|error| format!("{}: {error}", descriptor.file))?;
    if resolved
        .ancestors()
        .skip(1)
        .any(|directory| directory.join(crate::interview::MARKER).is_file())
    {
        return Err(format!(
            "sources/{name}: interview material cannot be a source descriptor; capture the underlying record instead"
        ));
    }
    let captured = fs::read(&file).map_err(|error| format!("{}: {error}", descriptor.file))?;
    if is_png(&descriptor.file) {
        png_check::check(&captured).map_err(|problem| format!("{}: {problem}", descriptor.file))?;
    }
    Ok((descriptor, captured))
}

fn source_names(
    entries: impl Iterator<Item = io::Result<fs::DirEntry>>,
) -> std::result::Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read sources/: {error}"))?;
        let kind = entry
            .file_type()
            .map_err(|error| format!("cannot inspect sources/: {error}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "a source file name is not UTF-8".to_string())?;
        if kind.is_file() && name.ends_with(".json") {
            names.push(name);
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reporter_states_the_files_it_accepts() {
        assert_eq!(FILING.shapes.len(), 2);
        assert!(FILING.states(crate::filing::Rule::Prose));
        let dir = tempfile::tempdir().unwrap();
        let section = FILING.section();
        let prose = section
            .split("## reporting.md\n\n")
            .nth(1)
            .unwrap()
            .split("\n\nRules:")
            .next()
            .unwrap();
        fs::write(dir.path().join("reporting.md"), prose).unwrap();
        let binding = binding();
        let interviewing = Interviewing {
            newsroom: dir.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        assert!(accept(dir.path(), &interviewing).unwrap().is_empty());
    }

    #[test]
    fn every_reporting_problem_names_its_rule_or_filing_tool() {
        let dir = tempfile::tempdir().unwrap();
        let binding = binding();
        let interviewing = Interviewing {
            newsroom: dir.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        fs::create_dir(dir.path().join("sources")).unwrap();
        fs::write(dir.path().join("sources/a.json"), "{}").unwrap();
        for bytes in [None, Some(&b" "[..]), Some(&b"\xff"[..])] {
            if let Some(bytes) = bytes {
                fs::write(dir.path().join("reporting.md"), bytes).unwrap();
            }
            let problems = accept(dir.path(), &interviewing).unwrap_err();
            assert!(matches!(
                problems.as_slice(),
                [
                    Problem::Rule {
                        rule: crate::filing::Rule::Prose,
                        ..
                    },
                    Problem::Tool {
                        tool: "record_source",
                        ..
                    }
                ]
            ));
            for problem in problems {
                match problem {
                    Problem::Rule { rule, .. } => assert!(FILING.states(rule)),
                    Problem::Tool { tool, .. } => assert!(FILING.tools.contains(&tool)),
                    Problem::Other(_) => panic!("{problem:?}"),
                }
            }
        }
    }

    fn interview_texts(problems: Vec<Problem>) -> Vec<String> {
        problems
            .into_iter()
            .map(|problem| {
                assert!(matches!(problem, Problem::Other(_)), "{problem:?}");
                problem.text().to_string()
            })
            .collect()
    }

    fn source_texts(problems: Vec<Problem>) -> Vec<String> {
        problems
            .into_iter()
            .map(|problem| {
                let Problem::Tool { tool, .. } = &problem else {
                    panic!("{problem:?}")
                };
                assert!(FILING.tools.contains(tool), "{problem:?}");
                assert_eq!(*tool, "record_source");
                problem.text().to_string()
            })
            .collect()
    }

    fn binding() -> Binding {
        Binding {
            harness: crate::bindings::Harness::Codex,
            model: "gpt-6-astra".into(),
            effort: crate::bindings::Effort::High,
        }
    }

    fn label(revision: &str) -> serde_json::Value {
        serde_json::json!({
            "kind": "agent interview, in writing",
            "date": "2026-10-25",
            "asked_by": "reporter",
            "repository": "rad:zMirror",
            "revision": revision,
            "harness": "codex",
            "model": "gpt-6-astra",
            "questions": 2
        })
    }

    #[test]
    fn an_unlabelled_interview_cannot_be_named_as_relied_on() {
        let (newsroom, commit) = crate::test_support::mirror_with_file("README.md");
        let binding = binding();
        let interviewing = Interviewing {
            newsroom: newsroom.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        let dir = tempfile::tempdir().unwrap();
        let interview = dir.path().join("interviews/notes");
        fs::create_dir_all(&interview).unwrap();
        fs::write(
            interview.join(crate::interview::MARKER),
            "gazette.interview/1\n",
        )
        .unwrap();
        assert_eq!(
            accept_interviews(dir.path(), &interviewing)
                .map_err(interview_texts)
                .unwrap_err(),
            [
                "interviews/notes has no label, so the story cannot rely on it: only an interview of a repository from the newsroom's mirrors at a revision is labelled; keep research interviews outside interviews/"
            ]
        );
        fs::write(interview.join("interview.json"), "{}").unwrap();
        assert!(
            accept_interviews(dir.path(), &interviewing)
                .map_err(interview_texts)
                .unwrap_err()[0]
                .starts_with("interviews/notes/interview.json: ")
        );
        fs::write(
            interview.join("questions.md"),
            "1. What is it?\n2. Who uses it?\n",
        )
        .unwrap();
        fs::write(interview.join("interview.json"), label(&commit).to_string()).unwrap();
        assert_eq!(
            accept_interviews(dir.path(), &interviewing).map_err(interview_texts),
            Ok(())
        );
    }

    #[test]
    fn a_label_says_only_what_the_works_knows_of_the_interview() {
        let (newsroom, commit) = crate::test_support::mirror_with_file("README.md");
        let binding = binding();
        let interviewing = Interviewing {
            newsroom: newsroom.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        let dir = tempfile::tempdir().unwrap();
        let interview = dir.path().join("interviews/notes");
        fs::create_dir_all(&interview).unwrap();
        fs::write(interview.join("questions.md"), "1. What is it?\n").unwrap();
        let mut forged = label("abc");
        forged["asked_by"] = "observer".into();
        forged["repository"] = "rad:zAbsent".into();
        forged["model"] = "another-model".into();
        forged["date"] = "2026-10-24".into();
        fs::write(interview.join("interview.json"), forged.to_string()).unwrap();
        let problems = accept_interviews(dir.path(), &interviewing)
            .map_err(interview_texts)
            .unwrap_err();
        let today = EditionDate::from(time::OffsetDateTime::now_utc().date());
        assert_eq!(
            problems,
            [
                "interviews/notes/interview.json: asked_by names the observer; a story relies only on its reporter's interviews".to_string(),
                format!("interviews/notes/interview.json: date 2026-10-24 is not a day from 2026-10-25 to {today}, when the interview could have run"),
                "interviews/notes/interview.json: questions says 2; questions.md numbers 1".into(),
                "interviews/notes/interview.json: revision must be 40 lowercase hex characters".into(),
                "interviews/notes/interview.json: the interview ran on gpt-6-astra in codex, not another-model in codex".into(),
            ]
        );
        let mut elsewhere = label(&"0".repeat(40));
        elsewhere["questions"] = 1.into();
        fs::write(interview.join("interview.json"), elsewhere.to_string()).unwrap();
        assert_eq!(
            accept_interviews(dir.path(), &interviewing)
                .map_err(interview_texts)
                .unwrap_err(),
            [
                "interviews/notes/interview.json: revision 0000000 is no commit in the newsroom's mirror sources/rad:zMirror"
            ]
        );
        let mut honest = label(&commit);
        honest["questions"] = 1.into();
        fs::write(interview.join("interview.json"), honest.to_string()).unwrap();
        assert_eq!(
            accept_interviews(dir.path(), &interviewing).map_err(interview_texts),
            Ok(())
        );
    }

    #[test]
    fn every_label_is_parsed_even_without_an_interview_marker() {
        let binding = binding();
        let dir = tempfile::tempdir().unwrap();
        let interviewing = Interviewing {
            newsroom: dir.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        for name in ["a", "b"] {
            let interview = dir.path().join("interviews").join(name);
            fs::create_dir_all(&interview).unwrap();
            fs::write(interview.join("interview.json"), "{}").unwrap();
        }
        let problems = accept_interviews(dir.path(), &interviewing)
            .map_err(interview_texts)
            .unwrap_err();
        assert_eq!(problems.len(), 2);
        assert!(problems[0].starts_with("interviews/a/interview.json: "));
        assert!(problems[1].starts_with("interviews/b/interview.json: "));
    }

    #[test]
    fn interviews_outside_the_record_need_no_label() {
        let binding = binding();
        let dir = tempfile::tempdir().unwrap();
        let interviewing = Interviewing {
            newsroom: dir.path(),
            binding: &binding,
            date: "2026-10-25".parse().unwrap(),
        };
        let research = dir.path().join("research/notes");
        fs::create_dir_all(&research).unwrap();
        fs::write(
            research.join(crate::interview::MARKER),
            "gazette.interview/1\n",
        )
        .unwrap();
        assert!(
            accept_interviews(dir.path(), &interviewing)
                .map_err(interview_texts)
                .is_ok()
        );
    }

    #[test]
    fn a_png_capture_is_recognized_whatever_the_case_of_its_suffix() {
        assert!(is_png("sources/chart.PNG"));
        assert!(is_png("sources/chart.png"));
        assert!(!is_png("sources/chart.png.txt"));
    }

    #[test]
    fn an_uppercase_png_capture_must_pass_the_png_check() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        fs::create_dir(output.join("sources")).unwrap();
        fs::write(output.join("sources/chart.PNG"), b"not a png").unwrap();
        let descriptor = r#"{"public_url":"https://example.org/c","captured_at":"t","description":"d","file":"sources/chart.PNG"}"#;
        fs::write(output.join("sources/chart.json"), descriptor).unwrap();
        assert!(accept_sources(output).map_err(source_texts).unwrap_err()[0].contains("not a PNG"));
    }

    #[test]
    fn every_bad_descriptor_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        fs::create_dir(output.join("sources")).unwrap();
        fs::write(output.join("sources/a.json"), "{}").unwrap();
        fs::write(
            output.join("sources/b.json"),
            r#"{"public_url":"https://example.org/b","captured_at":"t","description":"d","file":"sources/missing.txt"}"#,
        )
        .unwrap();
        let problems = accept_sources(output).map_err(source_texts).unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("sources/a.json: "), "{problems:?}");
        assert!(
            problems[1].contains("sources/missing.txt, which is missing"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_failed_source_directory_entry_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("source.json"), "{}").unwrap();
        let entry = fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap();
        let entries = [
            Ok(entry),
            Err(io::Error::other("the source listing failed")),
        ];
        let problem = source_names(entries.into_iter()).unwrap_err();
        assert!(problem.contains("the source listing failed"), "{problem}");
    }

    #[test]
    fn a_dangling_sources_directory_is_not_an_empty_source_list() {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("missing", dir.path().join("sources")).unwrap();
        let problems = accept_sources(dir.path())
            .map_err(source_texts)
            .unwrap_err();
        assert!(problems[0].contains("sources/"), "{problems:?}");
    }

    #[test]
    fn an_absent_sources_directory_is_an_empty_source_list() {
        let dir = tempfile::tempdir().unwrap();
        assert!(accept_sources(dir.path()).unwrap().is_empty());
    }
}
