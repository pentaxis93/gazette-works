//! Hand-overs: the prompt, the saved inputs, the attempts and their acceptance.

use crate::bindings::{Binding, Bindings, Harness};
use crate::config::Config;
use crate::craft;
use crate::doctrine::{self, Shape};
use crate::error::{Context, Error, Result};
use crate::http;
use crate::ids::EditionDate;
use crate::newsroom::Newsroom;
use crate::publish::Publisher;
use crate::record::{Invocation, TaskResult};
use crate::roles::Role;
use crate::store::Ref;
use agent_launch::{ExitFacts, Interrupt, LaunchSpec};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// What the day reaches beyond the newsroom.
pub struct Edges {
    /// This executable: the agent gate, and the render command roles run.
    pub gazette: PathBuf,
    /// Variables added to each harness's environment.
    pub env: Vec<(OsString, OsString)>,
    /// The client for the seed.
    pub client: reqwest::blocking::Client,
    pub publisher: Publisher,
}

impl Edges {
    pub fn production(config: &Config) -> Result<Self> {
        Ok(Self {
            gazette: std::env::current_exe()
                .context(|| "cannot find the running gazette binary".to_string())?,
            env: Vec::new(),
            client: http::client()?,
            publisher: Publisher::new(config)?,
        })
    }
}

/// What a role is asked once in a repair: rebuild the hand-over in the new
/// output directory.
pub const REPAIR: &str = "Recreate the complete hand-over in the newly listed output directory, fixing this problem. Your previous attempt's files are not copied there. This is the one repair; keep the choices allowed for the same shift and keep every write inside the new output directory.";

/// One newspaper day in progress.
pub struct Day {
    pub date: EditionDate,
    pub newsroom: Newsroom,
    pub config: Config,
    pub bindings: Bindings,
    pub edges: Edges,
    pub interrupt: Interrupt,
}

impl Day {
    pub fn root(&self) -> PathBuf {
        self.newsroom.root().to_path_buf()
    }

    pub fn at(&self, reference: &Ref) -> PathBuf {
        self.newsroom.store().path(reference)
    }

    pub fn reference(&self, path: &Path) -> Result<Ref> {
        self.newsroom.store().reference(path)
    }
}

/// A task's concrete inputs, in prompt order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs(Vec<Input>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub label: String,
    pub value: String,
}

impl Inputs {
    #[must_use]
    pub fn path(self, label: &str, path: &Path) -> Self {
        self.text(label, path.display().to_string())
    }

    #[must_use]
    pub fn text(mut self, label: &str, value: impl Into<String>) -> Self {
        self.0.push(Input {
            label: label.to_string(),
            value: value.into(),
        });
        self
    }

    pub fn get(&self, label: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|input| input.label == label)
            .map(|input| input.value.as_str())
    }
}

pub enum Handed<T> {
    Accepted { output: PathBuf, value: T },
    Failed(String),
}

/// What a shift files: the files and directories to write in the output
/// directory, and the shapes the runtime parses from them.
#[derive(Clone, Copy, Debug)]
pub struct Filing {
    pub write: &'static str,
    pub shapes: &'static [Shape],
}

/// The whole of a role's invocation: the charter, the reader page, the role's
/// skills in full, yesterday's memo and the shift's concrete paths.
#[allow(clippy::too_many_arguments)]
pub fn prompt(
    charter: &str,
    reader: &str,
    skills: &[craft::Skill],
    memo: Option<&str>,
    inputs: &Inputs,
    output: &Path,
    filing: &Filing,
    repair: Option<&str>,
) -> String {
    let skills = if skills.is_empty() {
        "None.".to_string()
    } else {
        skills
            .iter()
            .map(|skill| skill.text.trim())
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let mut paths: Vec<String> = inputs
        .0
        .iter()
        .map(|input| format!("- {}: {}", input.label, input.value))
        .collect();
    paths.push(format!("- output directory: {}", output.display()));
    let mut sections = vec![
        format!("# Charter\n\n{}", charter.trim()),
        format!("# The reader\n\n{}", reader.trim()),
        format!("# Skills\n\n{skills}"),
        format!(
            "# Yesterday's memo\n\n{}",
            memo.map(str::trim)
                .filter(|memo| !memo.is_empty())
                .unwrap_or("None.")
        ),
        format!("# Concrete paths\n\n{}", paths.join("\n")),
        format!("Write in the output directory: {}", filing.write),
    ];
    sections.extend(
        filing
            .shapes
            .iter()
            .map(|shape| doctrine::shape(*shape).trim().to_string()),
    );
    if let Some(problem) = repair {
        sections.push(REPAIR.to_string());
        sections.push(format!("Problem: {problem}"));
    }
    let mut prompt = sections.join("\n\n");
    prompt.push('\n');
    prompt
}

/// The inputs a task saved at its first launch, when it has been launched.
pub fn saved_inputs(day: &Day, task: &str) -> Result<Option<Inputs>> {
    let reference = task_dir(&day.date, task)?.join("inputs.json")?;
    let store = day.newsroom.store();
    if store.exists(&reference)? {
        Ok(Some(store.read_json(&reference)?))
    } else {
        Ok(None)
    }
}

/// `days/<date>/tasks/<task>`.
pub fn task_dir(date: &EditionDate, task: &str) -> Result<Ref> {
    Ref::new(format!("days/{date}/tasks/{task}"))
}

/// Runs one hand-over to acceptance or recorded failure.
pub fn run_task<T>(
    day: &mut Day,
    role: Role,
    task: &str,
    inputs: &Inputs,
    filing: &Filing,
    accept: impl Fn(&Path) -> std::result::Result<T, String>,
) -> Result<Handed<T>> {
    let active = day.newsroom.active()?.clone();
    let store = day.newsroom.store().clone();
    let task_dir = task_dir(&day.date, task)?;
    let inputs_ref = task_dir.join("inputs.json")?;
    let inputs_exist = store.exists(&inputs_ref)?;
    if inputs_exist {
        let saved: Inputs = store.read_json(&inputs_ref)?;
        if saved != *inputs {
            return Err(Error::new(format!(
                "the inputs of {task} changed after it was first launched"
            )));
        }
    }
    if let Some(result) = active.tasks.get(task) {
        return match result {
            TaskResult::Accepted { output } => {
                let output = store.path(output);
                let value = accept(&output).map_err(|problem| {
                    Error::new(format!(
                        "{task} was accepted, but its output no longer passes: {problem}"
                    ))
                })?;
                Ok(Handed::Accepted { output, value })
            }
            TaskResult::Failed { problem, .. } => Ok(Handed::Failed(problem.clone())),
        };
    }
    let (mut attempt, mut repair) = (0, None::<String>);
    if let Some(invocation) = active.invocation.clone() {
        if invocation.task != task {
            return Err(Error::new(format!(
                "{} is unresolved, so {task} cannot start",
                invocation.task
            )));
        }
        let dir = store.path(&invocation.dir);
        if let Some(live) = agent_launch::liveness(&dir) {
            return Err(Error::new(format!(
                "{task}: {live}; run the day again once it has finished"
            )));
        }
        attempt = invocation.attempt;
        repair = invocation.repair.clone();
        let settled: Option<ExitFacts> = fs::read(dir.join(agent_launch::EXIT))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        if let Some(facts) = settled.filter(|facts| facts.interrupted_by.is_none()) {
            if day.bindings.for_role(role).harness == Harness::Claude {
                copy_last_result(&dir)?;
            }
            let output = dir.join("output");
            let judged = judge(&facts, &output, &accept);
            if let Some(handed) = conclude(day, task, attempt, &mut repair, output, judged)? {
                return Ok(handed);
            }
        }
        // An attempt that died without exit facts, or that the coordinator's
        // own signal stopped, is rerun from the same inputs in the next
        // attempt directory; the repair it carried stays with it.
    }
    if !inputs_exist {
        store.replace_json(&inputs_ref, inputs)?;
    }
    loop {
        attempt += 1;
        let (output, facts) = launch_attempt(
            day,
            Launch {
                role,
                task,
                task_dir: &task_dir,
                attempt,
                repair: repair.as_deref(),
                inputs,
                filing,
            },
        )?;
        let judged = judge(&facts, &output, &accept);
        if let Some(handed) = conclude(day, task, attempt, &mut repair, output, judged)? {
            return Ok(handed);
        }
    }
}

/// Settles a judged return: accepted, or failed when it was already the
/// repair; otherwise keeps its problem for the one repair and returns `None`.
fn conclude<T>(
    day: &mut Day,
    task: &str,
    attempt: u32,
    repair: &mut Option<String>,
    output: PathBuf,
    judged: std::result::Result<T, String>,
) -> Result<Option<Handed<T>>> {
    match judged {
        Ok(value) => {
            let reference = day.reference(&output)?;
            settle(day, task, TaskResult::Accepted { output: reference })?;
            Ok(Some(Handed::Accepted { output, value }))
        }
        Err(problem) if repair.is_some() => {
            settle(
                day,
                task,
                TaskResult::Failed {
                    attempt,
                    problem: problem.clone(),
                },
            )?;
            Ok(Some(Handed::Failed(problem)))
        }
        Err(problem) => {
            *repair = Some(problem);
            Ok(None)
        }
    }
}

/// Whether a settled attempt's return is usable.
fn judge<T>(
    facts: &ExitFacts,
    output: &Path,
    accept: &impl Fn(&Path) -> std::result::Result<T, String>,
) -> std::result::Result<T, String> {
    match (facts.code, facts.signal) {
        (Some(0), _) => accept(output),
        (Some(code), _) => Err(format!("the agent exited with status {code}")),
        (None, Some(signal)) => Err(format!("the agent was killed by signal {signal}")),
        (None, None) => Err("the agent's exit status is unknown".to_string()),
    }
}

fn settle(day: &mut Day, task: &str, result: TaskResult) -> Result<()> {
    day.newsroom.update(|record| {
        if let Some(active) = record.day.as_mut() {
            active.invocation = None;
            active.tasks.insert(task.to_string(), result);
        }
    })
}

/// One attempt of a task.
struct Launch<'a> {
    role: Role,
    task: &'a str,
    task_dir: &'a Ref,
    attempt: u32,
    repair: Option<&'a str>,
    inputs: &'a Inputs,
    filing: &'a Filing,
}

fn launch_attempt(day: &mut Day, launch: Launch) -> Result<(PathBuf, ExitFacts)> {
    let Launch {
        role,
        task,
        task_dir,
        attempt,
        repair,
        inputs,
        filing,
    } = launch;
    let store = day.newsroom.store().clone();
    let dir_ref = task_dir.join(&format!("attempt-{attempt}"))?;
    let dir = store.path(&dir_ref);
    if dir.exists() {
        fs::remove_dir_all(&dir).context(|| format!("cannot clear {}", dir.display()))?;
    }
    let output = dir.join("output");
    fs::create_dir_all(&output).context(|| format!("cannot create {}", output.display()))?;
    let mut prompt_inputs = inputs.clone();
    if attempt > 1 {
        let first = store.path(&task_dir.join("attempt-1/output")?);
        // A render command names files in the first attempt's output; the
        // repair renders into its own.
        let escape = |path: &Path| format!("{}/", path.display()).replace('\'', "'\\''");
        let (previous, current) = (escape(&first), escape(&output));
        for command in prompt_inputs
            .0
            .iter_mut()
            .filter(|input| input.label.starts_with("render command"))
        {
            command.value = command.value.replace(&previous, &current);
        }
    }
    let reader = craft::reader(store.root())?;
    let skills = craft::skills(store.root(), role)?;
    let memo = craft::memo_before(store.root(), &day.date)?;
    fs::write(
        dir.join("prompt.txt"),
        prompt(
            doctrine::CHARTER,
            &reader,
            &skills,
            memo.as_deref(),
            &prompt_inputs,
            &output,
            filing,
            repair,
        ),
    )
    .context(|| format!("cannot write the prompt for {task}"))?;
    day.newsroom.update(|record| {
        if let Some(active) = record.day.as_mut() {
            active.invocation = Some(Invocation {
                task: task.to_string(),
                attempt,
                dir: dir_ref.clone(),
                repair: repair.map(String::from),
            });
        }
    })?;
    let binding = day.bindings.for_role(role).clone();
    let mut spec = launch_spec(
        &day.edges.gazette,
        &binding,
        &dir,
        store.root(),
        serde_json::json!({
            "role": role.name(),
            "task": task,
            "harness": binding.harness,
            "model": binding.model,
            "effort": binding.effort,
        }),
    );
    spec.env = day.edges.env.clone();
    let facts = launch_bound(&spec, &binding, &day.interrupt)
        .map_err(|error| Error::new(format!("{task}: {error}")))?;
    Ok((output, facts))
}

/// Launches an agent with its own prompt and working directory through the gate.
pub fn launch_standalone(
    gazette: &Path,
    binding: &Binding,
    prompt: &str,
    dir: &Path,
    cwd: &Path,
    facts: serde_json::Value,
) -> Result<ExitFacts> {
    fs::create_dir_all(dir).context(|| format!("cannot create {}", dir.display()))?;
    fs::write(dir.join("prompt.txt"), prompt)
        .context(|| format!("cannot write the prompt in {}", dir.display()))?;
    let interrupt =
        Interrupt::register().context(|| "cannot register agent interrupts".to_string())?;
    launch_bound(
        &launch_spec(gazette, binding, dir, cwd, facts),
        binding,
        &interrupt,
    )
}

fn launch_spec(
    gazette: &Path,
    binding: &Binding,
    dir: &Path,
    cwd: &Path,
    facts: serde_json::Value,
) -> LaunchSpec {
    LaunchSpec {
        gate: gazette.to_path_buf(),
        argv: binding.argv(dir, None),
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
        stdin: dir.join("prompt.txt"),
        dir: dir.to_path_buf(),
        facts,
        settle_grace: agent_launch::SETTLE_GRACE,
    }
}

fn launch_bound(spec: &LaunchSpec, binding: &Binding, interrupt: &Interrupt) -> Result<ExitFacts> {
    let facts =
        agent_launch::launch(spec, interrupt).map_err(|error| Error::new(error.to_string()))?;
    if binding.harness == Harness::Claude {
        copy_last_result(&spec.dir)?;
    }
    Ok(facts)
}

/// Reads the closing message recorded by the selected harness.
pub fn last_message(dir: &Path, harness: Harness) -> Result<Option<String>> {
    if harness == Harness::Codex {
        return match fs::read_to_string(dir.join("last-message.txt")) {
            Ok(message) => Ok(Some(message)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::new(format!(
                "cannot read the closing message: {error}"
            ))),
        };
    }
    let stream = fs::read_to_string(dir.join(agent_launch::STDOUT))
        .context(|| format!("cannot read {}", dir.join(agent_launch::STDOUT).display()))?;
    Ok(stream
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "result" && event["result"].is_string())
        .and_then(|event| event["result"].as_str().map(String::from)))
}

/// Keeps a `claude` role's closing message beside its invocation.
fn copy_last_result(dir: &Path) -> Result<()> {
    if let Some(message) = last_message(dir, Harness::Claude)? {
        fs::write(dir.join("last-message.txt"), message)
            .context(|| "cannot keep the closing message".to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::copy_last_result;
    use std::fs;

    #[test]
    fn an_unreadable_claude_stream_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(agent_launch::STDOUT)).unwrap();

        let error = copy_last_result(dir.path()).unwrap_err();

        assert!(error.to_string().contains("stdout.jsonl"), "{error}");
    }
}
