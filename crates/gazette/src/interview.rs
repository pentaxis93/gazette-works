//! Questions put to a copy of a subject, with the answer kept as a transcript.

use crate::bindings::Bindings;
use crate::craft::Craft;
use crate::error::{Context, Error, Result};
use crate::paper::records::{InterviewKind, InterviewLabel};
use crate::roles::Role;
use crate::sandbox::Sandbox;
use crate::{git, newsroom, tasks};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub const MARKER: &str = ".gazette-interview";
pub const LABEL: &str = "interview.json";

/// Questions begin at the margin with ASCII digits and a full stop.
pub fn count_questions(text: &str) -> u32 {
    text.lines()
        .filter(|line| {
            let digits = line.bytes().take_while(u8::is_ascii_digit).count();
            digits > 0 && line.as_bytes().get(digits) == Some(&b'.')
        })
        .count() as u32
}

pub struct Request {
    pub newsroom: PathBuf,
    pub asked_by: Role,
    pub repository: PathBuf,
    pub revision: Option<String>,
    pub questions: PathBuf,
    pub output: PathBuf,
    /// The configuration whose identity, record and agent a confinement
    /// started outside a shift hides.
    pub config: Option<crate::config::Config>,
    /// The interview brief a shift hands in from its craft.
    pub brief: Option<PathBuf>,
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
    let question_count = count_questions(&questions);
    if question_count == 0 {
        return Err(Error::new(
            "the questions file numbers no question; begin each at the margin with its number and a full stop, as in 1. What is it?",
        ));
    }
    // A shift hands in its craft's brief; one started by hand with a
    // configuration reads the configured checkout's.
    let brief = match (&request.brief, &request.config) {
        (Some(brief), _) => fs::read_to_string(brief)
            .context(|| format!("cannot read the interview brief {}", brief.display()))?,
        (None, Some(config)) => Craft::open(config)?.at(None).interview_brief()?,
        (None, None) => {
            return Err(Error::new(
                "the interview reads its brief from the craft; give --config or --brief",
            ));
        }
    };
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
    // The old label must not describe new questions or a new answer.
    if let Err(error) = fs::remove_file(output.join(LABEL))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(Error::new(format!(
            "cannot remove the interview label: {error}"
        )));
    }
    replace_file(&output, MARKER, b"gazette.interview/1\n")
        .context(|| "cannot mark the interview output".to_string())?;
    let retained_questions = output.join("questions.md");
    let question_bytes = fs::read(&request.questions)
        .context(|| format!("cannot read questions {}", request.questions.display()))?;
    replace_file(&output, "questions.md", &question_bytes)
        .context(|| "cannot keep the interview questions".to_string())?;
    let checkout = output.join("checkout");
    let examined = if let Some(sha) = revision.as_deref() {
        git::git(
            &output,
            &[
                "clone",
                "--quiet",
                "--no-local",
                "--depth=1",
                &format!("--revision={sha}"),
                &repository.to_string_lossy(),
                &checkout.to_string_lossy(),
            ],
        )
        .context(|| format!("cannot clone {}", repository.display()))?;
        check_links(
            &fs::canonicalize(&checkout)
                .context(|| format!("cannot resolve {}", checkout.display()))?,
        )?;
        format!("{} at revision {sha}", repository.display())
    } else {
        copy_directory(&repository, &checkout, &repository, &checkout)
            .context(|| format!("cannot copy {}", repository.display()))?;
        let copied_at = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .context(|| "cannot format the copy time".to_string())?;
        format!("{} copied at {copied_at}", repository.display())
    };
    let prompt = format!(
        "# Interview brief\n\n{}\n\n# Questions\n\n{}\n\n# Concrete paths\n\n- checkout: {}\n- questions: {}\n- examined: {}\n- output directory: {}\n",
        brief.trim(),
        questions.trim(),
        checkout.display(),
        retained_questions.display(),
        examined,
        output.display(),
    );
    // The agent starts beside the checkout and not in it, so that its harness
    // does not load the subject's AGENTS.md or CLAUDE.md as instructions.
    let agent = output.join("agent");
    let binding = bindings.interview();
    // A role's interview runs in the role's confinement; one started by hand
    // with a configuration writes only its own output.
    let logins = crate::bindings::logins_but(&[binding.harness]);
    let sandbox = Sandbox::for_agent(request.config.as_ref(), &output, &agent, logins)?;
    let facts = tasks::launch_standalone(
        gazette,
        binding,
        sandbox.as_ref(),
        &prompt,
        &agent,
        &agent,
        serde_json::json!({"task": "interview", "harness": binding.harness}),
    )?;
    if let Some(refused) = &facts.refused {
        return Err(Error::new(format!("the interview agent: {refused}")));
    }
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
    replace_file(&output, "transcript.md", message.as_bytes())
        .context(|| "cannot write the interview transcript".to_string())?;
    if let Some(revision) = revision {
        let newsroom = fs::canonicalize(&request.newsroom)
            .context(|| "cannot resolve the newsroom".to_string())?;
        if repository.parent() == Some(newsroom.join("sources").as_path())
            && let Some(name) = repository.file_name().and_then(|name| name.to_str())
            && name.starts_with("rad:")
        {
            let label = InterviewLabel {
                kind: InterviewKind::AgentInWriting,
                date: OffsetDateTime::now_utc().date().to_string(),
                asked_by: request.asked_by,
                repository: name.to_string(),
                revision,
                harness: binding.harness,
                model: binding.model.clone(),
                questions: question_count,
            };
            replace_file(&output, LABEL, &crate::json::to_bytes(&label))
                .context(|| "cannot write the interview label".to_string())?;
        }
    }
    Ok(0)
}

/// Writes `name` in `directory` through a new file renamed into place, so a
/// link already standing at that name is replaced rather than written through.
fn replace_file(directory: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    staged.write_all(bytes)?;
    staged.persist(directory.join(name))?;
    Ok(())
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
            let (link, resolved) = inside_link(&source, root)?;
            // A relative link whose every step stays inside the subject reaches
            // the same file in the copy; any other link names its copy there.
            let copied_target = if link.is_relative() && resolved.inside {
                link
            } else {
                checkout.join(
                    resolved
                        .path
                        .strip_prefix(root)
                        .expect("an inside link is under the root"),
                )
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

/// Refuses a checkout holding a link that leads outside it.
fn check_links(directory: &Path) -> Result<()> {
    fn walk(directory: &Path, root: &Path) -> Result<()> {
        let entries =
            fs::read_dir(directory).context(|| format!("cannot read {}", directory.display()))?;
        for entry in entries {
            let entry = entry.context(|| format!("cannot read {}", directory.display()))?;
            let kind = entry
                .file_type()
                .context(|| format!("cannot inspect {}", entry.path().display()))?;
            if kind.is_symlink() {
                inside_link(&entry.path(), root)?;
            } else if kind.is_dir() && entry.file_name() != ".git" {
                walk(&entry.path(), root)?;
            }
        }
        Ok(())
    }
    walk(directory, directory)
}

/// The symlink at `source` and where it leads, refused unless that is inside
/// `root`. `source` lies in a directory free of symlinks under `root`.
fn inside_link(source: &Path, root: &Path) -> Result<(PathBuf, Resolved)> {
    let link =
        fs::read_link(source).context(|| format!("cannot read symlink {}", source.display()))?;
    let parent = source.parent().expect("a listed entry has a parent");
    let resolved = resolve(parent, &link, root, &mut 0)?;
    if !resolved.path.starts_with(root) {
        return Err(Error::new(format!(
            "symlink {} points outside the subject",
            source.display()
        )));
    }
    Ok((link, resolved))
}

/// Where a link leads, resolved step by step through the real filesystem.
struct Resolved {
    path: PathBuf,
    /// Every step of the walk stayed under the root.
    inside: bool,
}

/// Follows `link` from the real directory `directory` the way the kernel
/// does: each named component that is itself a symlink is followed before
/// the next `..`. Past a missing component the rest is read as written.
fn resolve(directory: &Path, link: &Path, root: &Path, hops: &mut usize) -> Result<Resolved> {
    let mut path = if link.is_absolute() {
        PathBuf::from("/")
    } else {
        directory.to_path_buf()
    };
    let mut inside = path.starts_with(root);
    let mut missing = false;
    for component in link.components() {
        match component {
            Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            Component::Normal(name) => {
                path.push(name);
                if !missing {
                    match fs::symlink_metadata(&path) {
                        Ok(meta) if meta.file_type().is_symlink() => {
                            *hops += 1;
                            if *hops > 40 {
                                return Err(Error::new(format!(
                                    "symlink {} passes through too many links",
                                    path.display()
                                )));
                            }
                            let target = fs::read_link(&path)
                                .context(|| format!("cannot read symlink {}", path.display()))?;
                            let parent = path.parent().unwrap_or(Path::new("/")).to_path_buf();
                            let followed = resolve(&parent, &target, root, hops)?;
                            inside &= followed.inside;
                            missing = fs::symlink_metadata(&followed.path).is_err();
                            path = followed.path;
                        }
                        Ok(_) => {}
                        Err(_) => missing = true,
                    }
                }
            }
        }
        inside &= path.starts_with(root);
    }
    Ok(Resolved { path, inside })
}
