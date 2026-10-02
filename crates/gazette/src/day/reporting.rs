use super::{Step, Work, hold};
use crate::error::{Context, Result};
use crate::handover::{self, SourceDescriptor};
use crate::json;
use crate::png_check;
use crate::record::{Assigned, Done, Reported, SendBack, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use std::io;
use std::path::Path;

pub fn run(
    day: &mut Day,
    mut assigned: Assigned,
    round: Round,
    send_back: Option<SendBack>,
) -> Result<Step> {
    let root = day.root();
    let mut inputs = Inputs::default()
        .path("assignment", &day.at(&assigned.assignment))
        .path("meeting account", &day.at(&assigned.meeting))
        .path("observation", &day.at(&assigned.observed.baseline))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"))
        .path("held evidence", &root.join("evidence"));
    if let Some(send_back) = &send_back {
        inputs = inputs.path("editor's finishing send-back", &day.at(&send_back.note));
    }
    let task = TaskKind::ReporterReport.round(round);
    let (output, sources) = match run_task(day, TaskKind::ReporterReport, &task, &inputs, accept)? {
        Handed::Failed(problem) => return Ok(hold(Some(assigned.observed), problem)),
        Handed::Accepted { output, value } => (output, value),
    };
    let store = day.newsroom.store().clone();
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
        if !assigned.held_sources.contains(&reference) {
            assigned.held_sources.push(reference);
        }
    }
    let beat = fs::read(output.join("beat.md")).context(|| "cannot read beat.md".to_string())?;
    store.replace(&Ref::new("beats/beat.md")?, &beat)?;
    let reported = Reported {
        assigned,
        reporting: day.reference(&output)?,
    };
    Ok(Step::Done(
        Work::Report(round),
        Done::Report {
            reporting: reported.reporting.clone(),
            held_sources: reported.assigned.held_sources.clone(),
        },
        Stage::Writing {
            reported,
            round,
            send_back,
        },
    ))
}

pub(crate) fn is_png(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".png")
}

/// `reporting.md` and `beat.md` are prose; each `sources/*.json` is a source
/// descriptor whose file exists, and a `.png` file passes the PNG check.
fn accept(output: &Path) -> std::result::Result<Vec<(SourceDescriptor, Vec<u8>)>, String> {
    handover::prose(&output.join("reporting.md"), "reporting.md")?;
    handover::prose(&output.join("beat.md"), "beat.md")?;
    let directory = output.join("sources");
    let mut names = match fs::read_dir(&directory) {
        Ok(entries) => source_names(entries)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match fs::symlink_metadata(&directory) {
                Err(absent) if absent.kind() == io::ErrorKind::NotFound => Vec::new(),
                _ => return Err(format!("cannot read sources/: {error}")),
            }
        }
        Err(error) => return Err(format!("cannot read sources/: {error}")),
    };
    names.sort();
    let mut sources = Vec::new();
    for name in names {
        let bytes =
            fs::read(directory.join(&name)).map_err(|error| format!("sources/{name}: {error}"))?;
        let descriptor = SourceDescriptor::parse(&bytes)
            .map_err(|problem| format!("sources/{name}: {problem}"))?;
        let file = output.join(&descriptor.file);
        let meta = fs::symlink_metadata(&file)
            .map_err(|_| format!("sources/{name} names {}, which is missing", descriptor.file))?;
        if !meta.is_file() {
            return Err(format!(
                "sources/{name} names {}, which is not a regular file",
                descriptor.file
            ));
        }
        let captured = fs::read(&file).map_err(|error| format!("{}: {error}", descriptor.file))?;
        if is_png(&descriptor.file) {
            png_check::check(&captured)
                .map_err(|problem| format!("{}: {problem}", descriptor.file))?;
        }
        sources.push((descriptor, captured));
    }
    Ok(sources)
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
        fs::write(output.join("reporting.md"), "Reported.\n").unwrap();
        fs::write(output.join("beat.md"), "Remembered.\n").unwrap();
        fs::create_dir(output.join("sources")).unwrap();
        fs::write(output.join("sources/chart.PNG"), b"not a png").unwrap();
        let descriptor = r#"{"public_url":"https://example.org/c","captured_at":"t","description":"d","file":"sources/chart.PNG"}"#;
        fs::write(output.join("sources/chart.json"), descriptor).unwrap();
        assert!(accept(output).unwrap_err().contains("not a PNG"));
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
        fs::write(dir.path().join("reporting.md"), "Reported.\n").unwrap();
        fs::write(dir.path().join("beat.md"), "Remembered.\n").unwrap();
        std::os::unix::fs::symlink("missing", dir.path().join("sources")).unwrap();
        let problem = accept(dir.path()).unwrap_err();
        assert!(problem.contains("sources/"), "{problem}");
    }

    #[test]
    fn an_absent_sources_directory_is_an_empty_source_list() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("reporting.md"), "Reported.\n").unwrap();
        fs::write(dir.path().join("beat.md"), "Remembered.\n").unwrap();
        assert!(accept(dir.path()).unwrap().is_empty());
    }
}
