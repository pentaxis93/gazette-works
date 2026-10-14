//! Questions put to a copy of a subject, with the answer kept as a transcript.

use crate::bindings::Bindings;
use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::{git, newsroom, tasks};
use std::fs;
use std::path::{Component, Path, PathBuf};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub const MARKER: &str = ".gazette-interview";

pub struct Request {
    pub newsroom: PathBuf,
    pub repository: PathBuf,
    pub revision: Option<String>,
    pub questions: PathBuf,
    pub output: PathBuf,
}

pub fn run(request: &Request, bindings: &Bindings, gazette: &Path) -> Result<u8> {
    newsroom::read_record(&request.newsroom)?;
    let subject = request.newsroom.join(&request.repository);
    let repository = fs::canonicalize(&subject)
        .context(|| format!("cannot read subject {}", subject.display()))?;
    let output = output_path(
        &std::path::absolute(&request.output)
            .context(|| "cannot resolve the interview output directory".to_string())?,
    )?;
    if output.starts_with(&repository) {
        return Err(Error::new(
            "the interview output must be outside the subject",
        ));
    }
    let questions = fs::read_to_string(&request.questions)
        .context(|| format!("cannot read questions {}", request.questions.display()))?;
    let bare = git::git(&repository, &["rev-parse", "--is-bare-repository"])
        .is_ok_and(|bytes| bytes == b"true\n");
    let revision = if bare {
        let revision = request.revision.as_deref().unwrap_or("HEAD");
        let sha = git::git(
            &repository,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{revision}^{{commit}}"),
            ],
        )
        .map_err(|_| {
            Error::new(format!(
                "revision {revision} is not in {}",
                repository.display()
            ))
        })?;
        Some(String::from_utf8_lossy(&sha).trim().to_string())
    } else {
        if request.revision.is_some() {
            return Err(Error::new(
                "--revision requires a bare repository; a directory is copied as it stands",
            ));
        }
        None
    };
    fs::create_dir_all(&output).context(|| format!("cannot create {}", output.display()))?;
    fs::write(output.join(MARKER), "gazette.interview/1\n")
        .context(|| "cannot mark the interview output".to_string())?;
    let retained_questions = output.join("questions.md");
    let questions_path = fs::canonicalize(&request.questions)
        .context(|| format!("cannot resolve questions {}", request.questions.display()))?;
    if questions_path != retained_questions {
        fs::copy(&questions_path, &retained_questions)
            .context(|| "cannot keep the interview questions".to_string())?;
    }
    let checkout = output.join("checkout");
    let examined = if let Some(sha) = revision {
        git::git(
            &output,
            &[
                "clone",
                "--quiet",
                "--no-checkout",
                &repository.to_string_lossy(),
                &checkout.to_string_lossy(),
            ],
        )
        .context(|| format!("cannot clone {}", repository.display()))?;
        git::git(&checkout, &["checkout", "--quiet", &sha])?;
        format!("Examined: {} at revision {sha}\n\n", repository.display())
    } else {
        copy_directory(&repository, &checkout, &repository, &checkout)
            .context(|| format!("cannot copy {}", repository.display()))?;
        let copied_at = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .context(|| "cannot format the copy time".to_string())?;
        format!(
            "Examined: {} copied at {copied_at}\n\n",
            repository.display()
        )
    };
    let prompt = format!(
        "# Interview brief\n\n{}\n\n# Questions\n\n{}\n\n# Concrete paths\n\n- checkout: {}\n- questions: {}\n- examined: {}\n- output directory: {}\n",
        doctrine::INTERVIEW_BRIEF.trim(),
        questions.trim(),
        checkout.display(),
        retained_questions.display(),
        examined.trim().strip_prefix("Examined: ").unwrap(),
        output.display(),
    );
    let agent = output.join("agent");
    let binding = bindings.interview();
    let facts = tasks::launch_standalone(
        gazette,
        binding,
        &prompt,
        &agent,
        &agent,
        serde_json::json!({"task": "interview", "harness": binding.harness}),
    )?;
    match (facts.code, facts.signal) {
        (Some(0), _) => {}
        (Some(code), _) => {
            return Err(Error::new(format!(
                "the interview agent exited with status {code}"
            )));
        }
        (None, Some(signal)) => {
            return Err(Error::new(format!(
                "the interview agent was killed by signal {signal}"
            )));
        }
        (None, None) => return Err(Error::new("the interview agent's exit status is unknown")),
    }
    let message = tasks::last_message(&agent, binding.harness)?
        .filter(|message| !message.trim().is_empty())
        .ok_or_else(|| Error::new("the interview agent returned no closing message"))?;
    fs::write(output.join("transcript.md"), format!("{examined}{message}"))
        .context(|| "cannot write the interview transcript".to_string())?;
    Ok(0)
}

fn output_path(path: &Path) -> Result<PathBuf> {
    match fs::canonicalize(path) {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .ok_or_else(|| Error::new("the output needs a parent directory"))?;
            let name = path
                .file_name()
                .ok_or_else(|| Error::new("the output needs a directory name"))?;
            Ok(output_path(parent)?.join(name))
        }
        Err(error) => Err(Error::new(format!(
            "cannot resolve {}: {error}",
            path.display()
        ))),
    }
}

fn copy_directory(source: &Path, destination: &Path, root: &Path, checkout: &Path) -> Result<()> {
    fs::create_dir(destination).context(|| format!("cannot create {}", destination.display()))?;
    let entries = fs::read_dir(source).context(|| format!("cannot read {}", source.display()))?;
    for entry in entries {
        let entry = entry.context(|| format!("cannot read {}", source.display()))?;
        let source = entry.path();
        let destination = destination.join(entry.file_name());
        let kind = entry
            .file_type()
            .context(|| format!("cannot inspect {}", source.display()))?;
        if kind.is_symlink() {
            let link = fs::read_link(&source)
                .context(|| format!("cannot read symlink {}", source.display()))?;
            let target = lexical_path(&source.parent().unwrap().join(&link));
            let outside = || {
                Error::new(format!(
                    "symlink {} points outside the subject",
                    source.display()
                ))
            };
            let relative = target.strip_prefix(root).map_err(|_| outside())?;
            let resolved = output_path(&target)?;
            let resolved_relative = resolved.strip_prefix(root).map_err(|_| outside())?;
            let copied_target = if target.exists() {
                checkout.join(resolved_relative)
            } else if link.is_absolute() {
                checkout.join(relative)
            } else {
                link
            };
            std::os::unix::fs::symlink(copied_target, &destination)
                .context(|| format!("cannot copy symlink {}", source.display()))?;
        } else if kind.is_dir() {
            copy_directory(&source, &destination, root, checkout)?;
        } else if kind.is_file() {
            fs::copy(&source, &destination)
                .context(|| format!("cannot copy {}", source.display()))?;
        } else {
            return Err(Error::new(format!(
                "cannot copy special file {}",
                source.display()
            )));
        }
    }
    Ok(())
}

fn lexical_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normalized.pop();
            }
            Component::CurDir => {}
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}
