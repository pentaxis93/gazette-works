//! Launches one agent process and recovers knowledge of it after a crash.
//!
//! A harness runs only after its process ID, process group and OS start token
//! are saved in the invocation directory. The launcher starts a gate program in
//! a new process group; the gate waits on a pipe and executes the harness only
//! after the launcher has saved `process.json` and written `release\n`. If the
//! launcher dies first, its end of the pipe closes and the gate exits 111
//! without running the harness.

mod gate;
mod sys;

pub use gate::gate_main;
pub use sys::start_token;

use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const GATE_COMMAND: &str = "__agent-gate";
pub const LAUNCH: &str = "launch.json";
pub const PROCESS: &str = "process.json";
pub const EXIT: &str = "exit.json";
pub const STDOUT: &str = "stdout.jsonl";
pub const STDERR: &str = "stderr.log";
/// How long the agent's group may take to empty after its leader exits.
pub const SETTLE_GRACE: Duration = Duration::from_secs(10);
const SIGNALLED_GRACE: Duration = Duration::from_secs(5);
const ESCALATION_WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

/// One agent launch.
pub struct LaunchSpec {
    /// The program that runs [`gate_main`] when its first argument is `__agent-gate`.
    pub gate: PathBuf,
    /// The harness command; `argv[0]` is found on `PATH`.
    pub argv: Vec<OsString>,
    pub cwd: PathBuf,
    /// Variables added to the inherited environment; a `PATH` here also
    /// decides where `argv[0]` is found.
    pub env: Vec<(OsString, OsString)>,
    /// The file given to the harness as standard input.
    pub stdin: PathBuf,
    /// The invocation directory, which must exist.
    pub dir: PathBuf,
    /// The caller's facts, saved in `launch.json`.
    pub facts: serde_json::Value,
    /// How long the group may take to empty after its leader exits.
    pub settle_grace: Duration,
    /// How long the agent may run once released. At the limit its group is
    /// stopped as on an interrupt, and the exit facts say so.
    pub limit: Option<Duration>,
    /// Reads the agent's output for what it was offered: `None` until the
    /// output says, then an error naming what it may not have. The group is
    /// stopped on that error and the exit facts keep it, as they do when an
    /// agent exits cleanly without ever saying.
    pub admit: Option<Admit>,
    /// A reason not to start the agent. Nothing runs, and the launch and its
    /// exit facts are recorded with the reason.
    pub refuse: Option<String>,
}

/// See [`LaunchSpec::admit`].
pub type Admit = fn(&str) -> Option<Result<(), String>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitFacts {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub group_killed: bool,
    pub interrupted_by: Option<i32>,
    /// Whether the launcher stopped the agent at its limit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped_at_limit: bool,
    /// Why the launcher refused to start the agent, or what its check of the
    /// agent's output refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Process {
    pid: i32,
    pgid: i32,
    start_token: String,
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("{0} is not an executable on PATH")]
    NotFound(String),
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("agent gate {0} exited before its identity could be saved")]
    GateLost(i32),
    #[error("agent process group {0} is still running after SIGTERM and SIGKILL")]
    GroupSurvived(i32),
    #[error("received signal {0}; the agent's process group was terminated")]
    Interrupted(i32),
}

fn io_error(context: impl Into<String>) -> impl FnOnce(io::Error) -> LaunchError {
    let context = context.into();
    move |source| LaunchError::Io { context, source }
}

/// SIGTERM and SIGINT as the coordinator sees them. Register once for the
/// coordinator's whole command and pass it to every launch: dropping a
/// registration does not restore the signal's default action, so one made for
/// each launch would leave the coordinator deaf to signals between launches.
pub struct Interrupt {
    received: Arc<AtomicUsize>,
    registrations: Vec<signal_hook::SigId>,
}

impl Interrupt {
    /// An interrupt that only [`Interrupt::trigger`] sets.
    pub fn new() -> Self {
        Self {
            received: Arc::new(AtomicUsize::new(0)),
            registrations: Vec::new(),
        }
    }

    /// Records SIGTERM and SIGINT for as long as the value lives. While it
    /// lives, those signals no longer end the process by themselves.
    pub fn register() -> io::Result<Self> {
        let mut interrupt = Self::new();
        for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
            let value = usize::try_from(signal).expect("signal numbers are positive");
            let id =
                signal_hook::flag::register_usize(signal, Arc::clone(&interrupt.received), value)?;
            interrupt.registrations.push(id);
        }
        Ok(interrupt)
    }

    pub fn trigger(&self, signal: i32) {
        let value = usize::try_from(signal).expect("signal numbers are positive");
        self.received.store(value, Ordering::SeqCst);
    }

    pub fn received(&self) -> Option<i32> {
        match self.received.load(Ordering::SeqCst) {
            0 => None,
            value => Some(i32::try_from(value).expect("a stored signal number fits in i32")),
        }
    }
}

impl Default for Interrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Interrupt {
    fn drop(&mut self) {
        for id in self.registrations.drain(..) {
            signal_hook::low_level::unregister(id);
        }
    }
}

/// Runs one agent to completion and returns its saved exit facts.
pub fn launch(spec: &LaunchSpec, interrupt: &Interrupt) -> Result<ExitFacts, LaunchError> {
    let path = spec
        .env
        .iter()
        .rev()
        .find(|(key, _)| key == "PATH")
        .map(|(_, value)| value.clone())
        .or_else(|| std::env::var_os("PATH"));
    let program = spec
        .argv
        .first()
        .ok_or_else(|| LaunchError::NotFound(String::new()))?;
    let resolved = find_on_path(program, path.as_deref(), &spec.cwd)
        .ok_or_else(|| LaunchError::NotFound(program.to_string_lossy().into_owned()))?;
    let mut argv = spec.argv.clone();
    argv[0] = resolved.into_os_string();
    write_json(
        &spec.dir.join(LAUNCH),
        &serde_json::json!({
            "argv": argv.iter().map(|word| word.to_string_lossy()).collect::<Vec<_>>(),
            "cwd": spec.cwd.to_string_lossy(),
            "facts": spec.facts,
        }),
    )?;

    if let Some(reason) = &spec.refuse {
        for name in [STDOUT, STDERR] {
            File::create(spec.dir.join(name)).map_err(io_error(format!("cannot create {name}")))?;
        }
        let facts = ExitFacts {
            code: None,
            signal: None,
            group_killed: false,
            interrupted_by: None,
            stopped_at_limit: false,
            refused: Some(reason.clone()),
        };
        write_json(&spec.dir.join(EXIT), &facts)?;
        return Ok(facts);
    }

    let (reader, writer) = sys::pipe().map_err(io_error("cannot create the release pipe"))?;
    let stdin = File::open(&spec.stdin)
        .map_err(io_error(format!("cannot open {}", spec.stdin.display())))?;
    let stdout =
        File::create(spec.dir.join(STDOUT)).map_err(io_error("cannot create stdout.jsonl"))?;
    // Opened before the agent runs, so that the check reads the file its
    // output goes to, whatever the agent later puts at that path.
    let mut heard =
        File::open(spec.dir.join(STDOUT)).map_err(io_error("cannot open stdout.jsonl"))?;
    let stderr =
        File::create(spec.dir.join(STDERR)).map_err(io_error("cannot create stderr.log"))?;
    let mut command = Command::new(&spec.gate);
    command
        .arg(GATE_COMMAND)
        .arg(reader.as_raw_fd().to_string())
        .arg("--")
        .args(&argv)
        .current_dir(&spec.cwd)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .stdin(stdin)
        .stdout(stdout)
        .stderr(stderr)
        .process_group(0);
    sys::inherit(&mut command, reader.as_raw_fd());
    let mut child = command
        .spawn()
        .map_err(io_error(format!("cannot start {}", spec.gate.display())))?;
    drop(reader);

    let pid = i32::try_from(child.id()).expect("process IDs fit in i32");
    let Some(token) = start_token(pid) else {
        let _ = sys::signal_group(pid, libc::SIGKILL);
        let _ = child.wait();
        return Err(LaunchError::GateLost(pid));
    };
    if let Err(error) = write_json(
        &spec.dir.join(PROCESS),
        &Process {
            pid,
            pgid: pid,
            start_token: token,
        },
    ) {
        drop(writer);
        child.wait().map_err(io_error(
            "cannot reap the gated agent after saving process facts failed",
        ))?;
        return Err(error);
    }

    let mut interrupted = interrupt.received();
    let mut writer = File::from(writer);
    if interrupted.is_none() {
        // A gate that already died leaves a broken pipe; the wait reports it.
        let _ = writer.write_all(b"release\n");
    }
    drop(writer);

    // An unreleased gate exits 111 on its own once the pipe closes.
    let mut signalled = interrupted.is_some();
    let mut kill_deadline = None;
    let mut group_killed = false;
    let limit = spec.limit.map(|limit| Instant::now() + limit);
    let mut stopped_at_limit = false;
    let mut verdict = None;
    let mut said = Vec::new();
    let mut admit = |check: Admit| {
        // A failed read leaves what was heard, and an agent that has not
        // said enough is refused when it exits.
        let _ = heard.read_to_end(&mut said);
        check(&String::from_utf8_lossy(&said))
    };
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(io_error("cannot wait for the agent"))?
        {
            break status;
        }
        if let Some(signal) = interrupt.received() {
            interrupted = Some(signal);
            if !signalled {
                let _ = sys::signal_group(pid, libc::SIGTERM);
                signalled = true;
                kill_deadline = Some(Instant::now() + SIGNALLED_GRACE);
            }
        }
        if !signalled && limit.is_some_and(|limit| Instant::now() >= limit) {
            let _ = sys::signal_group(pid, libc::SIGTERM);
            signalled = true;
            stopped_at_limit = true;
            kill_deadline = Some(Instant::now() + SIGNALLED_GRACE);
        }
        if !signalled && verdict.is_none() {
            verdict = spec.admit.and_then(&mut admit);
            if matches!(verdict, Some(Err(_))) {
                let _ = sys::signal_group(pid, libc::SIGTERM);
                signalled = true;
                kill_deadline = Some(Instant::now() + SIGNALLED_GRACE);
            }
        }
        if kill_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            let _ = sys::signal_group(pid, libc::SIGKILL);
            group_killed = true;
            kill_deadline = None;
        }
        std::thread::sleep(POLL);
    };
    let grace = if interrupted.is_some() || stopped_at_limit {
        SIGNALLED_GRACE
    } else {
        spec.settle_grace
    };
    let group_killed = settle_group(pid, grace)? || group_killed;
    // An agent can say and exit between two looks, or exit without saying.
    let refused = spec.admit.and_then(|check| {
        verdict
            .take()
            .or_else(|| admit(check))
            .unwrap_or_else(|| {
                if status.success() {
                    Err("the agent never said what it was offered".to_string())
                } else {
                    Ok(())
                }
            })
            .err()
    });
    let facts = ExitFacts {
        code: status.code(),
        signal: status.signal(),
        group_killed,
        interrupted_by: interrupted,
        stopped_at_limit,
        refused,
    };
    write_json(&spec.dir.join(EXIT), &facts)?;
    match interrupted {
        Some(signal) => Err(LaunchError::Interrupted(signal)),
        None => Ok(facts),
    }
}

/// Describes a still-running process of the invocation in `dir`, or `None`
/// when it has settled. A saved pid counts only while it has the saved start
/// token, so a reused pid never counts; members left in the process group
/// after the leader exits count too.
pub fn liveness(dir: &Path) -> Option<String> {
    let process: Process = serde_json::from_slice(&std::fs::read(dir.join(PROCESS)).ok()?).ok()?;
    match start_token(process.pid) {
        Some(token) if token == process.start_token => {
            Some(format!("agent pid {} is still running", process.pid))
        }
        None if sys::group_present(process.pgid) => Some(format!(
            "agent process group {} still has running members",
            process.pgid
        )),
        _ => None,
    }
}

/// Stops the still-running process of an invocation in `dir`, because it has
/// passed its limit: its group is sent SIGTERM, then SIGKILL, as on an
/// interrupt. A saved pid is stopped only while it has the saved start
/// token, so a reused pid is never signalled; members left in the group
/// after the leader exits are stopped too. Where no exit facts are saved,
/// facts saying the agent was stopped at its limit are saved. Returns
/// whether anything was running.
pub fn stop(dir: &Path) -> Result<bool, LaunchError> {
    let Some(bytes) = std::fs::read(dir.join(PROCESS)).ok() else {
        return Ok(false);
    };
    let Ok(process) = serde_json::from_slice::<Process>(&bytes) else {
        return Ok(false);
    };
    let running = match start_token(process.pid) {
        Some(token) => token == process.start_token,
        None => sys::group_present(process.pgid),
    };
    if !running || process.pgid <= 1 {
        return Ok(false);
    }
    let _ = sys::signal_group(process.pgid, libc::SIGTERM);
    let mut group_killed = false;
    if !wait_until_empty(process.pgid, SIGNALLED_GRACE) {
        let _ = sys::signal_group(process.pgid, libc::SIGKILL);
        group_killed = true;
        if !wait_until_empty(process.pgid, ESCALATION_WAIT) {
            return Err(LaunchError::GroupSurvived(process.pgid));
        }
    }
    if !dir.join(EXIT).exists() {
        write_json(
            &dir.join(EXIT),
            &ExitFacts {
                code: None,
                signal: Some(if group_killed {
                    libc::SIGKILL
                } else {
                    libc::SIGTERM
                }),
                group_killed,
                interrupted_by: None,
                stopped_at_limit: true,
                refused: None,
            },
        )?;
    }
    Ok(true)
}

/// Waits for the group to empty, then escalates to SIGTERM and SIGKILL.
/// Returns whether termination was needed.
fn settle_group(pgid: i32, grace: Duration) -> Result<bool, LaunchError> {
    if wait_until_empty(pgid, grace) {
        return Ok(false);
    }
    for signal in [libc::SIGTERM, libc::SIGKILL] {
        let _ = sys::signal_group(pgid, signal);
        if wait_until_empty(pgid, ESCALATION_WAIT) {
            return Ok(true);
        }
    }
    Err(LaunchError::GroupSurvived(pgid))
}

fn wait_until_empty(pgid: i32, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if !sys::group_present(pgid) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

fn find_on_path(program: &OsStr, path: Option<&OsStr>, cwd: &Path) -> Option<PathBuf> {
    let executable = |candidate: PathBuf| {
        let candidate = if candidate.is_absolute() {
            candidate
        } else {
            let base = if cwd.is_absolute() {
                cwd.to_path_buf()
            } else {
                std::env::current_dir().ok()?.join(cwd)
            };
            base.join(candidate)
        };
        candidate
            .metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            .then_some(candidate)
    };
    if Path::new(program).components().count() > 1 {
        let candidate = PathBuf::from(program);
        return executable(candidate);
    }
    std::env::split_paths(path?)
        .map(|directory| directory.join(program))
        .find_map(executable)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), LaunchError> {
    let temporary = path.with_extension("json.tmp");
    let mut bytes = serde_json::to_vec_pretty(value).expect("launch facts serialize");
    bytes.push(b'\n');
    // The agent writes in its invocation directory, so whatever it left at
    // the temporary name, a symlink among them, is removed and the file made
    // anew there rather than followed.
    match std::fs::remove_file(&temporary) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(io_error(format!("cannot clear {}", temporary.display()))(
                error,
            ));
        }
        _ => {}
    }
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(io_error(format!("cannot create {}", temporary.display())))?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_error(format!("cannot write {}", temporary.display())))?;
    std::fs::rename(&temporary, path).map_err(io_error(format!("cannot save {}", path.display())))
}
