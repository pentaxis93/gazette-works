//! Hand-overs: the prompt, the saved inputs, the attempts and their acceptance.

use crate::bindings::{self, Binding, Bindings, CLAUDE_TOOLS_CONFIG, Harness, ToolServer};
use crate::config::Config;
use crate::craft::{self, Craft};
use crate::error::{Context, Error, Result};
use crate::filing::Problem;
use crate::http;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::json;
use crate::newsroom::Newsroom;
use crate::publish::Publisher;
use crate::record::{Invocation, TaskResult};
use crate::roles::Role;
use crate::sandbox::Sandbox;
use crate::store::Ref;
use crate::tools::{self, ShiftKind, ToolContext};
use agent_launch::{ExitFacts, Interrupt, LaunchSpec};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

/// What the day reaches beyond the newsroom.
pub struct Edges {
    /// This executable: the agent gate, the tool server and the render
    /// command roles run.
    pub gazette: PathBuf,
    /// Variables added to each harness's environment.
    pub env: Vec<(OsString, OsString)>,
    /// The client for the seed.
    pub client: reqwest::blocking::Client,
    pub publisher: Publisher,
    /// How long the copy desk's step may run and each of its attempts.
    pub copy_desk: StepLimits,
}

impl Edges {
    pub fn production(config: &Config) -> Result<Self> {
        Ok(Self {
            gazette: std::env::current_exe()
                .context(|| "cannot find the running gazette binary".to_string())?,
            env: Vec::new(),
            client: http::client()?,
            publisher: Publisher::new(config)?,
            copy_desk: crate::day::copy_desk::LIMITS,
        })
    }
}

/// How long a step may run, counted from its first launch, and each attempt
/// inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepLimits {
    pub step: Duration,
    pub attempt: Duration,
}

/// What a role is asked once in a repair: rebuild the hand-over in the new
/// output directory.
pub const REPAIR: &str = "Recreate the complete hand-over in the newly listed output directory, fixing this problem. Your previous attempt's files are not copied there. This is the one repair; keep the choices allowed for the same shift and keep every write inside the new output directory.";

/// What the runtime records when a shift ran without its tool server.
pub const SERVER_MISSING: &str = "the tool server did not start for this shift";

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

pub use crate::filing::Filing;

/// The shift a tool server serves, for the hand-overs it files.
#[derive(Clone, Debug)]
pub struct ToolShift {
    pub kind: ShiftKind,
    /// The story an article is rendered as, for a writer or a correction.
    pub story: Option<StoryId>,
    /// For a finish, the story the long view's place belongs to, which the
    /// makeup may leave the place empty only by holding or leading with.
    pub long_view: Option<Slug>,
}

/// Limits on a task's attempts: how long each attempt may run, and the time
/// by which the task ends. An attempt runs for its own limit or until the
/// task ends, whichever comes first, and none starts once the task has
/// ended.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub attempt: Duration,
    pub ends: OffsetDateTime,
}

impl Limits {
    /// How long an attempt launched now may run, or `None` once the task
    /// has ended.
    fn remaining(&self, now: OffsetDateTime) -> Option<Duration> {
        let left = Duration::try_from(self.ends - now).ok()?;
        (!left.is_zero()).then(|| left.min(self.attempt))
    }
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
    repair: Option<&[String]>,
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
        .map(|input| {
            let mut line = format!("- {}: {}", input.label, input.value);
            if let Some(sentence) = crate::day::introductions::introduce(&input.label) {
                line.push_str(&format!("\n  {sentence}"));
            }
            line
        })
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
        filing.section().trim_end().to_string(),
    ];
    if let Some(problems) = repair {
        sections.push(REPAIR.to_string());
        sections.push(match problems {
            [problem] => format!("Problem: {problem}"),
            problems => format!(
                "Problems:\n{}",
                problems
                    .iter()
                    .map(|problem| format!("- {}", problem.replace('\n', "\n  ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        });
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

/// What the attempts so far allow: the one repair, once, and one relaunch of
/// each prompt whose harness never finished. `relaunched` says whether the
/// current prompt, the first or the repair, has had its relaunch.
#[derive(Clone, Debug, Default)]
struct Retry {
    repair: Option<Vec<String>>,
    relaunched: bool,
}

/// Runs one hand-over to acceptance or recorded failure.
pub fn run_task<T>(
    day: &mut Day,
    role: Role,
    task: &str,
    inputs: &Inputs,
    filing: &Filing,
    tools: Option<ToolShift>,
    accept: impl Fn(&Path) -> std::result::Result<T, Vec<Problem>>,
) -> Result<Handed<T>> {
    run_task_prepared(day, role, task, inputs, filing, tools, |_| Ok(()), accept)
}

/// Runs one hand-over like [`run_task`], calling `prepare` before each
/// attempt is launched. By then no earlier attempt of the task is live, so
/// `prepare` may rewrite what the attempt reads.
#[allow(clippy::too_many_arguments)]
pub fn run_task_prepared<T>(
    day: &mut Day,
    role: Role,
    task: &str,
    inputs: &Inputs,
    filing: &Filing,
    tools: Option<ToolShift>,
    prepare: impl Fn(&Day) -> Result<()>,
    accept: impl Fn(&Path) -> std::result::Result<T, Vec<Problem>>,
) -> Result<Handed<T>> {
    run_task_within(
        day, role, task, inputs, filing, tools, prepare, None, accept,
    )
}

/// Runs one hand-over like [`run_task`] within `limits`. Each attempt is
/// stopped at its limit and counts as one whose harness never finished, and
/// no attempt starts once the task has ended, which is an error.
#[allow(clippy::too_many_arguments)]
pub fn run_task_limited<T>(
    day: &mut Day,
    role: Role,
    task: &str,
    inputs: &Inputs,
    filing: &Filing,
    tools: Option<ToolShift>,
    limits: Limits,
    accept: impl Fn(&Path) -> std::result::Result<T, Vec<Problem>>,
) -> Result<Handed<T>> {
    run_task_within(
        day,
        role,
        task,
        inputs,
        filing,
        tools,
        |_| Ok(()),
        Some(limits),
        accept,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_task_within<T>(
    day: &mut Day,
    role: Role,
    task: &str,
    inputs: &Inputs,
    filing: &Filing,
    tools: Option<ToolShift>,
    prepare: impl Fn(&Day) -> Result<()>,
    limits: Option<Limits>,
    accept: impl Fn(&Path) -> std::result::Result<T, Vec<Problem>>,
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
                let value = accept(&output).map_err(|problems| {
                    Error::new(format!(
                        "{task} was accepted, but its output no longer passes: {}",
                        problems
                            .iter()
                            .map(Problem::text)
                            .collect::<Vec<_>>()
                            .join("; ")
                    ))
                })?;
                Ok(Handed::Accepted { output, value })
            }
            TaskResult::Failed { problem, .. } => Ok(Handed::Failed(problem.clone())),
        };
    }
    let harness = day.bindings.for_role(role)?.harness;
    let had_tools = tools.is_some();
    let mut attempt = 0;
    let mut retry = Retry::default();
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
        retry = Retry {
            repair: invocation.repair.clone(),
            relaunched: invocation.relaunched,
        };
        let settled: Option<ExitFacts> = read_left(&dir.join(agent_launch::EXIT))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        if let Some(facts) = settled.filter(|facts| facts.interrupted_by.is_none()) {
            if harness == Harness::Claude {
                copy_last_result(&dir)?;
            }
            let judged = judge(&facts, &dir, had_tools, harness, &accept);
            let output = dir.join("output");
            let settled = Settled {
                task,
                task_dir: &task_dir,
                attempt,
                had_tools,
            };
            if let Some(handed) = conclude(day, &settled, &mut retry, output, judged)? {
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
        let limit = match limits {
            Some(limits) => Some(limits.remaining(OffsetDateTime::now_utc()).ok_or_else(|| {
                Error::new(format!(
                    "{task}'s time ran out before attempt {attempt} could start"
                ))
            })?),
            None => None,
        };
        prepare(day)?;
        let (dir, facts) = launch_attempt(
            day,
            Launch {
                role,
                task,
                task_dir: &task_dir,
                attempt,
                retry: &retry,
                inputs,
                filing,
                tools: tools.as_ref(),
                limit,
            },
        )?;
        let judged = judge(&facts, &dir, had_tools, harness, &accept);
        let output = dir.join("output");
        let settled = Settled {
            task,
            task_dir: &task_dir,
            attempt,
            had_tools,
        };
        if let Some(handed) = conclude(day, &settled, &mut retry, output, judged)? {
            return Ok(handed);
        }
    }
}

/// How one settled attempt came back.
enum Judged<T> {
    /// The hand-over passed its acceptance.
    Accepted(T),
    /// The harness finished, and the hand-over has these problems.
    Unacceptable(Vec<Problem>),
    /// The harness never finished, so the role never did its work.
    LaunchFailed(String),
    /// The harness finished, but the shift ran without its tools.
    ServerMissing(String),
}

/// The attempt being concluded.
struct Settled<'a> {
    task: &'a str,
    task_dir: &'a Ref,
    attempt: u32,
    had_tools: bool,
}

/// Settles a judged return: accepted, failed, or kept for the one repair or
/// the one relaunch, in which case `None` asks for another attempt.
fn conclude<T>(
    day: &mut Day,
    settled: &Settled,
    retry: &mut Retry,
    output: PathBuf,
    judged: Judged<T>,
) -> Result<Option<Handed<T>>> {
    let task = settled.task;
    let fail = |day: &mut Day, problem: String| -> Result<Option<Handed<T>>> {
        settle(
            day,
            task,
            TaskResult::Failed {
                attempt: settled.attempt,
                problem: problem.clone(),
            },
        )?;
        Ok(Some(Handed::Failed(problem)))
    };
    match judged {
        Judged::Accepted(value) => {
            let reference = day.reference(&output)?;
            settle(day, task, TaskResult::Accepted { output: reference })?;
            Ok(Some(Handed::Accepted { output, value }))
        }
        Judged::ServerMissing(problem) => fail(day, problem),
        Judged::LaunchFailed(problem) => {
            if !retry.relaunched {
                retry.relaunched = true;
                return Ok(None);
            }
            let mut problem = problem;
            if settled.had_tools
                && !(1..=settled.attempt).any(|number| {
                    settled
                        .task_dir
                        .join(&format!("attempt-{number}"))
                        .is_ok_and(|dir| tools::started(&day.at(&dir)))
                })
            {
                problem.push_str("; the tool server was never initialized");
            }
            fail(day, problem)
        }
        Judged::Unacceptable(problems) => {
            if retry.repair.is_none() {
                retry.repair = Some(problems.iter().map(Problem::restated).collect());
                retry.relaunched = false;
                return Ok(None);
            }
            fail(
                day,
                problems
                    .iter()
                    .map(Problem::text)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
    }
}

/// Whether a settled attempt's return is usable.
fn judge<T>(
    facts: &ExitFacts,
    dir: &Path,
    had_tools: bool,
    harness: Harness,
    accept: &impl Fn(&Path) -> std::result::Result<T, Vec<Problem>>,
) -> Judged<T> {
    if facts.stopped_at_limit {
        return Judged::LaunchFailed("the agent was stopped at its time limit".to_string());
    }
    if let Some(refused) = &facts.refused {
        return Judged::LaunchFailed(refused.clone());
    }
    match (facts.code, facts.signal) {
        (Some(0), _) => {
            if had_tools {
                if harness == Harness::Claude
                    && let Some(problem) = claude_server_failed(dir)
                {
                    return Judged::ServerMissing(problem);
                }
                if !tools::started(dir) {
                    return Judged::ServerMissing(unstarted(dir));
                }
            }
            match accept(&dir.join("output")) {
                Ok(value) => Judged::Accepted(value),
                Err(problems) => Judged::Unacceptable(problems),
            }
        }
        (Some(code), _) => Judged::LaunchFailed(format!("the agent exited with status {code}")),
        (None, Some(signal)) => {
            Judged::LaunchFailed(format!("the agent was killed by signal {signal}"))
        }
        (None, None) => Judged::LaunchFailed("the agent's exit status is unknown".to_string()),
    }
}

/// Why a shift's tool log holds no `initialize`: the server never started,
/// or, when a tool answer in the harness's stream names the failure, it ran
/// and could not write its log.
fn unstarted(dir: &Path) -> String {
    let stream = read_left(&dir.join(agent_launch::STDOUT)).unwrap_or_default();
    match stream.find(tools::LOG_FAILURE) {
        Some(start) => {
            let failure = &stream[start..];
            let end = failure.find(['"', '\\', '\n']).unwrap_or(failure.len());
            format!(
                "the tool server ran but could not write its log: {}",
                &failure[..end]
            )
        }
        None => SERVER_MISSING.to_string(),
    }
}

/// What Claude Code's first event says about the shift's tool server, when
/// it reports the server failed. A server still starting is no failure: the
/// tool log then decides whether the server ever initialized.
pub fn claude_server_failed(dir: &Path) -> Option<String> {
    let stream = read_left(&dir.join(agent_launch::STDOUT)).ok()?;
    let init = stream
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "system" && event["subtype"] == "init")?;
    if let Some(servers) = init["mcp_servers"].as_array()
        && let Some(gazette) = servers.iter().find(|server| server["name"] == "gazette")
        && let Some(status) = gazette["status"].as_str()
        && !matches!(status, "connected" | "pending")
    {
        return Some(format!(
            "{SERVER_MISSING}; the harness reports gazette as {status}"
        ));
    }
    let errors: Vec<&serde_json::Value> = init["mcp_server_errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|error| names_gazette(error))
        .collect();
    if !errors.is_empty() {
        return Some(format!(
            "{SERVER_MISSING}; the harness reports {}",
            serde_json::Value::Array(errors.into_iter().cloned().collect())
        ));
    }
    None
}

/// Whether a server error Claude Code reports is the gazette server's: an
/// object naming it, or text in which it is a word.
fn names_gazette(error: &serde_json::Value) -> bool {
    match error {
        serde_json::Value::String(text) => text
            .split(|character: char| {
                !character.is_alphanumeric() && character != '-' && character != '_'
            })
            .any(|word| word == "gazette"),
        serde_json::Value::Object(fields) => ["name", "server", "serverName"]
            .iter()
            .any(|key| fields.get(*key).is_some_and(|name| name == "gazette")),
        _ => false,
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
    retry: &'a Retry,
    inputs: &'a Inputs,
    filing: &'a Filing,
    tools: Option<&'a ToolShift>,
    /// How long the attempt may run, for a task with limits.
    limit: Option<Duration>,
}

/// The hosts whose addresses belong to the seed, the site and the publication.
pub fn own_hosts(config: &Config) -> Vec<String> {
    [
        &config.seed.base_url,
        &config.site_url,
        &config.public_base_url,
    ]
    .into_iter()
    .filter_map(|address| reqwest::Url::parse(address).ok())
    .filter_map(|url| url.host_str().map(str::to_ascii_lowercase))
    .collect()
}

/// Launches an attempt and returns its invocation directory and exit facts.
fn launch_attempt(day: &mut Day, launch: Launch) -> Result<(PathBuf, ExitFacts)> {
    let Launch {
        role,
        task,
        task_dir,
        attempt,
        retry,
        inputs,
        filing,
        tools,
        limit,
    } = launch;
    let store = day.newsroom.store().clone();
    let dir_ref = task_dir.join(&format!("attempt-{attempt}"))?;
    let dir = store.path(&dir_ref);
    if dir.exists() {
        fs::remove_dir_all(&dir).context(|| format!("cannot clear {}", dir.display()))?;
    }
    let output = dir.join("output");
    fs::create_dir_all(&output).context(|| format!("cannot create {}", output.display()))?;
    let craft = Craft::open(&day.config)?;
    let revision = day.newsroom.active()?.craft.clone();
    let craft = craft.at(revision.as_deref());
    let charter = craft.charter()?;
    let reader = craft.reader()?;
    let skills = craft.skills(role)?;
    let memo = craft.memo_before(&day.edges.publisher.paper, &day.date)?;
    fs::write(
        dir.join("prompt.txt"),
        prompt(
            &charter,
            &reader,
            &skills,
            memo.as_deref(),
            inputs,
            &output,
            filing,
            retry.repair.as_deref(),
        ),
    )
    .context(|| format!("cannot write the prompt for {task}"))?;
    let binding = day.bindings.for_role(role)?.clone();
    let server = match tools {
        Some(shift) => {
            let active = day.newsroom.active()?;
            let context = ToolContext {
                shift: shift.kind,
                tools: filing.tools.iter().map(|name| name.to_string()).collect(),
                newsroom: store.root().to_path_buf(),
                output: output.clone(),
                base_url: day.config.public_base_url.clone(),
                hosts: own_hosts(&day.config),
                material: active.material(),
                date: day.date,
                story: shift.story.clone(),
                long_view: shift.long_view.clone(),
                stories: active.stories(),
                briefs: active.briefs(),
                assignments: active.assignments(),
                edition: (shift.kind == ShiftKind::CopyDesk)
                    .then(|| active.edition().cloned())
                    .flatten(),
                published: if shift.kind == ShiftKind::CopyDesk {
                    crate::copy_desk::published_editions(
                        &store,
                        day.newsroom.record().last_receipt.as_ref(),
                    )?
                } else {
                    Vec::new()
                },
            };
            fs::write(dir.join(tools::CONTEXT), json::to_bytes(&context))
                .context(|| format!("cannot write the tool context for {task}"))?;
            let server = ToolServer::for_invocation(&day.edges.gazette, store.root(), &dir);
            if binding.harness == Harness::Claude {
                fs::write(
                    dir.join(CLAUDE_TOOLS_CONFIG),
                    json::to_bytes(&server.claude_config()),
                )
                .context(|| format!("cannot write the tool configuration for {task}"))?;
            }
            Some(server)
        }
        None => None,
    };
    day.newsroom.update(|record| {
        if let Some(active) = record.day.as_mut() {
            active.invocation = Some(Invocation {
                task: task.to_string(),
                attempt,
                dir: dir_ref.clone(),
                repair: retry.repair.clone(),
                relaunched: retry.relaunched,
                started: limit.map(|_| OffsetDateTime::now_utc()),
            });
        }
    })?;
    let logins = day.bindings.hidden_logins(role)?;
    let sandbox = Sandbox::new(&day.config, &dir, &dir, logins)?;
    let mut spec = launch_spec(
        &day.edges.gazette,
        &binding,
        Some(&sandbox),
        &dir,
        store.root(),
        serde_json::json!({
            "role": role.name(),
            "task": task,
            "harness": binding.harness,
            "model": binding.model,
            "effort": binding.effort,
        }),
        server.as_ref(),
    );
    spec.env = harness_env(&binding, day.edges.env.clone());
    spec.limit = limit;
    let (facts, unknown) = launch_bound(spec, &binding, server.as_ref(), &day.interrupt)
        .map_err(|error| Error::new(format!("{task}: {error}")))?;
    if !unknown.is_empty() {
        day.newsroom.update(|record| {
            if let Some(active) = record.day.as_mut() {
                active.unknown_codex_features.extend(unknown);
            }
        })?;
    }
    Ok((dir, facts))
}

/// Launches an agent with its own prompt and working directory through the
/// gate, confined by `sandbox`, or by the confinement this process already
/// runs in when that is `None`.
pub fn launch_standalone(
    gazette: &Path,
    binding: &Binding,
    sandbox: Option<&Sandbox>,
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
    let (facts, _) = launch_bound(
        launch_spec(gazette, binding, sandbox, dir, cwd, facts, None),
        binding,
        None,
        &interrupt,
    )?;
    Ok(facts)
}

fn launch_spec(
    gazette: &Path,
    binding: &Binding,
    sandbox: Option<&Sandbox>,
    dir: &Path,
    cwd: &Path,
    facts: serde_json::Value,
    tools: Option<&ToolServer>,
) -> LaunchSpec {
    LaunchSpec {
        gate: gazette.to_path_buf(),
        argv: match sandbox {
            Some(sandbox) => sandbox.wrap(binding.argv(dir, tools), cwd),
            None => binding.argv(dir, tools),
        },
        cwd: cwd.to_path_buf(),
        env: harness_env(binding, Vec::new()),
        stdin: dir.join("prompt.txt"),
        dir: dir.to_path_buf(),
        facts,
        settle_grace: agent_launch::SETTLE_GRACE,
        limit: None,
        admit: binding.admit(),
        refuse: None,
    }
}

/// `env` with what the bound harness needs beside it, found on the `PATH`
/// the harness will have: `env`'s own, else this process's.
fn harness_env(binding: &Binding, mut env: Vec<(OsString, OsString)>) -> Vec<(OsString, OsString)> {
    let path = env
        .iter()
        .rev()
        .find(|(key, _)| key == "PATH")
        .map(|(_, value)| value.clone())
        .or_else(|| std::env::var_os("PATH"));
    env.extend(binding.env(path.as_deref()));
    env
}

/// How long Codex may take to show its features or its servers.
const SHOW_LIMIT: Duration = Duration::from_secs(60);

/// Runs a command that only shows something of a harness, keeps its answer in
/// `into` and returns it.
fn show(
    argv: &[OsString],
    env: &[(OsString, OsString)],
    cwd: &Path,
    into: &Path,
) -> std::result::Result<String, String> {
    let asked = argv[..3].join(std::ffi::OsStr::new(" "));
    let failed = |problem: String| format!("`{}` {problem}", asked.to_string_lossy());
    let answer = fs::File::create(into).map_err(|error| failed(error.to_string()))?;
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .envs(env.iter().map(|(key, value)| (key, value)))
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(answer)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| failed(error.to_string()))?;
    let deadline = Instant::now() + SHOW_LIMIT;
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| failed(error.to_string()))?
        {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failed("did not answer in time".into()));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if !status.success() {
        return Err(failed(format!("ended with {status}")));
    }
    read_left(into).map_err(|error| failed(error.to_string()))
}

/// What refuses a Codex launch, read from what Codex shows under the launch's
/// overrides, environment and directory, and the features shown on that the
/// works does not know.
fn codex_refused(
    spec: &LaunchSpec,
    binding: &Binding,
    tools: Option<&ToolServer>,
) -> (Option<String>, Vec<String>) {
    let ask = |words: &[&str], file: &str| {
        let argv = binding.codex_show_argv(words, tools);
        show(&argv, &spec.env, &spec.cwd, &spec.dir.join(file))
    };
    let features = ask(&["features", "list"], "codex-features.txt");
    let servers = ask(&["mcp", "list", "--json"], "codex-servers.json");
    let unknown = features
        .as_deref()
        .map(bindings::unknown_codex_features)
        .unwrap_or_default();
    let refused = match (features, servers) {
        (Ok(features), Ok(servers)) => bindings::codex_refusal(&features, &servers),
        (Err(problem), _) | (_, Err(problem)) => Some(format!(
            "the harness did not show what it would offer: {problem}"
        )),
    };
    (refused, unknown)
}

fn launch_bound(
    mut spec: LaunchSpec,
    binding: &Binding,
    tools: Option<&ToolServer>,
    interrupt: &Interrupt,
) -> Result<(ExitFacts, Vec<String>)> {
    let mut unknown = Vec::new();
    if binding.harness == Harness::Codex {
        (spec.refuse, unknown) = codex_refused(&spec, binding, tools);
    }
    let facts =
        agent_launch::launch(&spec, interrupt).map_err(|error| Error::new(error.to_string()))?;
    if binding.harness == Harness::Claude {
        copy_last_result(&spec.dir)?;
    }
    Ok((facts, unknown))
}

/// Reads the closing message recorded by the selected harness.
pub fn last_message(dir: &Path, harness: Harness) -> Result<Option<String>> {
    if harness == Harness::Codex {
        return match read_left(&dir.join("last-message.txt")) {
            Ok(message) => Ok(Some(message)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::new(format!(
                "cannot read the closing message: {error}"
            ))),
        };
    }
    let stream = read_left(&dir.join(agent_launch::STDOUT))
        .context(|| format!("cannot read {}", dir.join(agent_launch::STDOUT).display()))?;
    Ok(stream
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "result" && event["result"].is_string())
        .and_then(|event| event["result"].as_str().map(String::from)))
}

/// Reads a file in an invocation directory, where the agent writes, only as
/// a regular file: a link or a pipe it left there is refused, not followed
/// or waited on.
pub(crate) fn read_left(path: &Path) -> std::io::Result<String> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(std::io::Error::other(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    fs::read_to_string(path)
}

/// Keeps a `claude` role's closing message beside its invocation. Whatever
/// the agent left at that name is removed and the file made anew, so a link
/// it left is never written through.
fn copy_last_result(dir: &Path) -> Result<()> {
    if let Some(message) = last_message(dir, Harness::Claude)? {
        let path = dir.join("last-message.txt");
        match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(Error::new(format!(
                    "cannot keep the closing message: {error}"
                )));
            }
            _ => {}
        }
        fs::File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, message.as_bytes()))
            .context(|| "cannot keep the closing message".to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        Duration, Limits, OffsetDateTime, SERVER_MISSING, claude_server_failed, copy_last_result,
        unstarted,
    };
    use std::fs;

    #[test]
    fn an_attempt_runs_for_its_own_limit_or_what_is_left_of_the_tasks_time() {
        let now = OffsetDateTime::now_utc();
        let limits = Limits {
            attempt: Duration::from_secs(600),
            ends: now + Duration::from_secs(1800),
        };
        assert_eq!(limits.remaining(now), Some(Duration::from_secs(600)));
        let late = now + Duration::from_secs(1500);
        assert_eq!(limits.remaining(late), Some(Duration::from_secs(300)));
        assert_eq!(limits.remaining(now + Duration::from_secs(1800)), None);
        assert_eq!(limits.remaining(now + Duration::from_secs(1900)), None);
    }

    #[test]
    fn the_seed_site_and_publication_supply_gazettes_own_hosts() {
        let config = crate::config::Config {
            seed: crate::observe::SeedIdentity {
                base_url: "https://SEED.example.org:8443/api".into(),
                node_id: "node".into(),
            },
            site_url: "https://SITE.example.org/projects".into(),
            public_base_url: "https://GAZETTE.example.org".into(),
            rad_home: "/radicle".into(),
            public_key: "key".into(),
            alias: "Gazette".into(),
            newsroom: "/newsroom".into(),
            record: "/record".into(),
            agent: "/agent.sock".into(),
            trial: true,
            craft: "/craft".into(),
        };
        assert_eq!(
            super::own_hosts(&config),
            [
                "seed.example.org",
                "site.example.org",
                "gazette.example.org"
            ]
        );
    }

    #[test]
    fn a_server_that_could_not_write_its_log_is_told_from_one_never_started() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unstarted(dir.path()), SERVER_MISSING);
        fs::write(
            dir.path().join(agent_launch::STDOUT),
            r#"{"type":"user","content":"Filed.\ncannot write the tool log /n/tools.jsonl: No space left on device"}"#,
        )
        .unwrap();
        let problem = unstarted(dir.path());
        assert!(problem.contains("could not write its log"), "{problem}");
        assert!(problem.contains("No space left on device"), "{problem}");
    }

    #[test]
    fn an_unreadable_claude_stream_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(agent_launch::STDOUT)).unwrap();

        let error = copy_last_result(dir.path()).unwrap_err();

        assert!(error.to_string().contains("stdout.jsonl"), "{error}");
    }

    #[test]
    fn a_link_left_at_the_closing_message_is_replaced_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let sealed = dir.path().join("sealed.json");
        fs::write(&sealed, "sealed\n").unwrap();
        let invocation = dir.path().join("invocation");
        fs::create_dir(&invocation).unwrap();
        fs::write(
            invocation.join(agent_launch::STDOUT),
            "{\"type\":\"result\",\"result\":\"done\"}\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(&sealed, invocation.join("last-message.txt")).unwrap();
        copy_last_result(&invocation).unwrap();
        assert_eq!(fs::read_to_string(&sealed).unwrap(), "sealed\n");
        let kept = invocation.join("last-message.txt");
        assert!(
            !fs::symlink_metadata(&kept)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(kept).unwrap(), "done");
    }

    #[test]
    fn a_pipe_left_at_the_stream_is_refused_without_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let status = std::process::Command::new("mkfifo")
            .arg(dir.path().join(agent_launch::STDOUT))
            .status()
            .unwrap();
        assert!(status.success());
        let error = copy_last_result(dir.path()).unwrap_err();
        assert!(error.to_string().contains("not a regular file"), "{error}");
        assert_eq!(claude_server_failed(dir.path()), None);
    }

    #[test]
    fn a_claude_init_event_naming_a_failed_server_is_detected() {
        let dir = tempfile::tempdir().unwrap();
        let stream = dir.path().join(agent_launch::STDOUT);
        fs::write(
            &stream,
            r#"{"type":"system","subtype":"init","mcp_servers":[{"name":"gazette","status":"failed"}]}
{"type":"result","result":"done"}
"#,
        )
        .unwrap();
        let problem = claude_server_failed(dir.path()).unwrap();
        assert!(problem.contains("gazette as failed"), "{problem}");
        fs::write(
            &stream,
            r#"{"type":"system","subtype":"init","mcp_servers":[{"name":"gazette","status":"connected"}]}"#,
        )
        .unwrap();
        assert_eq!(claude_server_failed(dir.path()), None);
        fs::write(
            &stream,
            r#"{"type":"system","subtype":"init","mcp_server_errors":["gazette: connection closed"]}"#,
        )
        .unwrap();
        assert!(claude_server_failed(dir.path()).is_some());
        fs::write(&stream, r#"{"type":"system","subtype":"init"}"#).unwrap();
        assert_eq!(claude_server_failed(dir.path()), None);
    }

    #[test]
    fn only_a_failure_of_the_gazette_server_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let stream = dir.path().join(agent_launch::STDOUT);
        for (init, failed) in [
            (
                r#"{"type":"system","subtype":"init","mcp_servers":[{"name":"gazette","status":"pending"}]}"#,
                false,
            ),
            (
                r#"{"type":"system","subtype":"init","mcp_servers":[{"name":"other","status":"failed"},{"name":"gazette","status":"connected"}]}"#,
                false,
            ),
            (
                r#"{"type":"system","subtype":"init","mcp_server_errors":["other: connection closed"]}"#,
                false,
            ),
            (
                r#"{"type":"system","subtype":"init","mcp_server_errors":[{"name":"other","error":"closed"}]}"#,
                false,
            ),
            (
                r#"{"type":"system","subtype":"init","mcp_server_errors":[{"name":"gazette","error":"closed"}]}"#,
                true,
            ),
            (
                r#"{"type":"system","subtype":"init","mcp_server_errors":["MCP server \"gazette\" failed to start"]}"#,
                true,
            ),
        ] {
            fs::write(&stream, init).unwrap();
            assert_eq!(claude_server_failed(dir.path()).is_some(), failed, "{init}");
        }
    }
}
