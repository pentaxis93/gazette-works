use super::{Step, Work, hold};
use crate::error::Result;
use crate::handover;
use crate::record::{Done, Observed, Pitches, Stage};
use crate::roles::{Round, TaskKind};
use crate::store::Ref;
use crate::tasks::{Day, Handed, Inputs, run_task};
use std::fs;
use std::io;
use std::path::Path;

pub fn run(
    day: &mut Day,
    observed: Observed,
    round: Round,
    challenge: Option<Ref>,
) -> Result<Step> {
    let root = day.root();
    let mut inputs = Inputs::default()
        .path("observation", &day.at(&observed.baseline))
        .path("observation comparison", &day.at(&observed.comparison))
        .path("beat notes", &root.join("beats"))
        .path("delivered coverage", &root.join("coverage.json"));
    if let Some(challenge) = &challenge {
        inputs = inputs.path("editor's challenge", &day.at(challenge));
    }
    let task = TaskKind::ReporterPitch.round(round);
    match run_task(day, TaskKind::ReporterPitch, &task, &inputs, accept)? {
        Handed::Failed(problem) => Ok(hold(Some(observed), problem)),
        Handed::Accepted {
            output,
            value: files,
        } => {
            let pitches = Pitches {
                output: day.reference(&output)?,
                files,
            };
            Ok(Step::Done(
                Work::Pitch(round),
                Done::Pitch {
                    output: pitches.output.clone(),
                    files: pitches.files.clone(),
                },
                Stage::Meeting {
                    observed,
                    round,
                    pitches,
                    first_note: challenge,
                },
            ))
        }
    }
}

/// `recommendation.md` and at least one `pitches/*.md`, each nonblank UTF-8.
fn accept(output: &Path) -> std::result::Result<Vec<String>, String> {
    handover::prose(&output.join("recommendation.md"), "recommendation.md")?;
    let entries = fs::read_dir(output.join("pitches")).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            "pitches/ is missing".to_string()
        } else {
            format!("cannot read pitches/: {error}")
        }
    })?;
    pitch_files(entries)
}

fn pitch_files(
    entries: impl Iterator<Item = io::Result<fs::DirEntry>>,
) -> std::result::Result<Vec<String>, String> {
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read pitches/: {error}"))?;
        let Ok(name) = entry.file_name().into_string() else {
            return Err("a pitch file name is not UTF-8".into());
        };
        if name.ends_with(".md") {
            handover::prose(&entry.path(), &format!("pitches/{name}"))?;
            files.push(name);
        }
    }
    if files.is_empty() {
        return Err("pitches/ holds no .md pitch".into());
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_pitch_directory_entry_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("pitch.md"), "A pitch.\n").unwrap();
        let entry = fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap();
        let entries = [Ok(entry), Err(io::Error::other("the pitch listing failed"))];
        let problem = pitch_files(entries.into_iter()).unwrap_err();
        assert!(problem.contains("the pitch listing failed"), "{problem}");
    }

    #[test]
    fn an_unreadable_pitch_directory_reports_its_read_error() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let pitches = dir.path().join("pitches");
        fs::create_dir(&pitches).unwrap();
        fs::write(dir.path().join("recommendation.md"), "Recommend a pitch.\n").unwrap();
        fs::set_permissions(&pitches, fs::Permissions::from_mode(0o000)).unwrap();
        let problem = accept(dir.path()).unwrap_err();
        fs::set_permissions(&pitches, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(problem.contains("cannot read pitches/"), "{problem}");
    }
}
