//! The reporter's shift: the reporting and its retained sources.

use super::{
    Step, Work, commission, complete, day_dir, held_story_sources, interview_command, need,
    notebook,
};
use crate::error::Result;
use crate::handover::{self, SourceDescriptor};
use crate::ids::Slug;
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
    let (_, assignment) = need(commission(day, &active, slug), &work, "the assignment")?;
    let budget = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path("assignment", &assignment)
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
        .text("interview command", interview_command(day));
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
    let handed = run_task(
        day,
        Role::Reporter,
        &task,
        &inputs,
        &FILING,
        Some(ToolShift {
            kind: ShiftKind::Report,
            story: None,
        }),
        |output| {
            let mut problems = Vec::new();
            if let Err(problem) = handover::prose(&output.join("reporting.md"), "reporting.md") {
                problems.push(problem);
            }
            match accept_sources(output) {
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
    let store = day.newsroom.store().clone();
    let sources = retain_sources(&store, sources, held)?;
    let reporting = day.reference(&output.join("reporting.md"))?;
    complete(day, &work, Done::Report { reporting, sources })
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
) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, Vec<String>> {
    let directory = output.join("sources");
    let mut names = match fs::read_dir(&directory) {
        Ok(entries) => source_names(entries).map_err(|problem| vec![problem])?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match fs::symlink_metadata(&directory) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Vec::new(),
                _ => return Err(vec![format!("cannot read sources/: {error}")]),
            }
        }
        Err(error) => return Err(vec![format!("cannot read sources/: {error}")]),
    };
    names.sort();
    let mut sources = Vec::new();
    let mut problems = Vec::new();
    for name in names {
        match accept_source(output, &directory, &name) {
            Ok(source) => sources.push(source),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(sources)
    } else {
        Err(problems)
    }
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
        assert!(accept_sources(output).unwrap_err()[0].contains("not a PNG"));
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
        let problems = accept_sources(output).unwrap_err();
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
        let problems = accept_sources(dir.path()).unwrap_err();
        assert!(problems[0].contains("sources/"), "{problems:?}");
    }

    #[test]
    fn an_absent_sources_directory_is_an_empty_source_list() {
        let dir = tempfile::tempdir().unwrap();
        assert!(accept_sources(dir.path()).unwrap().is_empty());
    }
}
