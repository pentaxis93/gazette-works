//! The confinement every harness runs in. Roles run with their permission
//! checks bypassed as the user the works runs as, so `bwrap` gives each
//! harness a view of the system in which Gazette's Radicle home, the record
//! clone and the signing agent's directory are empty, the newsroom is
//! read-only except for the shift's own invocation directory, the launcher's
//! records in that directory and the checkout of gazette-craft are
//! read-only, and `/tmp` and `/proc` are its own. A role can read and write
//! what its shift needs and cannot sign as Gazette, push to the record, or
//! plant a file the works later acts on. Over `/etc` lie harness settings
//! that refuse the signed-in account's connectors to any harness a role
//! starts itself, the saved logins the shift has no use for are mounted over,
//! and no further user namespace can be made inside to undo either.

use crate::config::Config;
use crate::error::{Context, Error, Result};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program that builds the confinement; it must be on `PATH`.
pub const BWRAP: &str = "bwrap";

/// Set inside every confinement, so an agent a role starts runs inside its
/// role's confinement rather than outside any.
pub const CONFINED: &str = "GAZETTE_CONFINED";

/// The settings each harness reads from `/etc`, which no session there can
/// change. Claude Code merges its file with the host's managed settings.
const HELD_SETTINGS: [(&str, &str); 2] = [
    (
        "claude-code/managed-settings.d/gazette.json",
        "{\"disableClaudeAiConnectors\": true, \"syncClaudeAiPlugins\": false, \"syncClaudeAiSkills\": false}\n",
    ),
    (
        "codex/requirements.toml",
        "[features]\napps = false\nplugins = false\nremote_plugin = false\n",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sandbox {
    /// The newsroom, read-only but for `writable`.
    newsroom: PathBuf,
    writable: PathBuf,
    /// The checkout of gazette-craft, read-only.
    craft: PathBuf,
    /// The launcher's records, which the works reads back.
    protected: Vec<PathBuf>,
    hidden: Vec<PathBuf>,
    /// The folder of settings laid over `/etc`, read-only.
    held: PathBuf,
    /// Saved logins, which the harness cannot open.
    logins: Vec<PathBuf>,
}

impl Sandbox {
    /// The confinement of a harness whose invocation directory is
    /// `invocation`: the newsroom is read-only, `writable` is not, and
    /// everything the configuration names as Gazette's own is hidden, with
    /// the systemd credentials of the running unit. None of `logins` can be
    /// opened.
    pub fn new(
        config: &Config,
        writable: &Path,
        invocation: &Path,
        logins: Vec<PathBuf>,
    ) -> Result<Self> {
        let agent_directory = config.agent.parent().ok_or_else(|| {
            Error::new(format!(
                "the signing agent socket {} needs a directory of its own",
                config.agent.display()
            ))
        })?;
        let mut hidden = vec![
            config.rad_home.clone(),
            config.record.clone(),
            agent_directory.to_path_buf(),
        ];
        hidden.extend(std::env::var_os("CREDENTIALS_DIRECTORY").map(PathBuf::from));
        if config.newsroom.starts_with(writable) {
            return Err(Error::new(format!(
                "the harness's directory {} holds the newsroom {}, which it must not write",
                writable.display(),
                config.newsroom.display()
            )));
        }
        if !invocation.starts_with(writable) {
            return Err(Error::new(format!(
                "the harness's invocation {} must lie inside its directory {}",
                invocation.display(),
                writable.display()
            )));
        }
        for path in &hidden {
            for kept in [&config.newsroom, writable] {
                if kept.starts_with(path) {
                    return Err(Error::new(format!(
                        "{} holds {}; Gazette's identity, record and signing agent must lie outside it",
                        path.display(),
                        kept.display()
                    )));
                }
            }
        }
        Ok(Self {
            newsroom: config.newsroom.clone(),
            writable: writable.to_path_buf(),
            craft: config.craft.clone(),
            protected: [agent_launch::LAUNCH, agent_launch::PROCESS]
                .into_iter()
                .map(|name| invocation.join(name))
                .collect(),
            hidden,
            held: hold(&config.newsroom)?,
            logins,
        })
    }

    /// The confinement of an agent a command such as `interview` starts:
    /// with a configuration, one built from it in which the agent writes
    /// only `writable`; without one, none of its own, which only a role's
    /// confinement, already holding the command, allows.
    pub fn for_agent(
        config: Option<&Config>,
        writable: &Path,
        invocation: &Path,
        logins: Vec<PathBuf>,
    ) -> Result<Option<Self>> {
        match config {
            Some(config) => Self::new(config, writable, invocation, logins).map(Some),
            None if enclosed() => Ok(None),
            None => Err(Error::new(
                "outside a shift, give --config so the agent's confinement hides Gazette's identity, record and signing agent",
            )),
        }
    }

    /// The harness command run inside the confinement, from `cwd`. The
    /// launcher's records exist by the time the gate runs this.
    pub fn wrap(&self, argv: Vec<OsString>, cwd: &Path) -> Vec<OsString> {
        let mut words: Vec<OsString> = [
            BWRAP,
            "--unshare-user",
            "--disable-userns",
            "--unshare-pid",
            "--dev-bind",
            "/",
            "/",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        words.extend([
            "--overlay-src".into(),
            "/etc".into(),
            "--overlay-src".into(),
            self.held.clone().into(),
            "--ro-overlay".into(),
            "/etc".into(),
        ]);
        // A newsroom not yet founded has nothing to protect.
        words.extend(arguments("--ro-bind-try", &self.newsroom, true));
        words.extend(arguments("--bind", &self.writable, true));
        words.extend(arguments("--ro-bind-try", &self.craft, true));
        for path in self.protected.iter().chain([&self.held]) {
            words.extend(arguments("--ro-bind", path, true));
        }
        // Before what is hidden, which may hold a login's file.
        for login in self
            .logins
            .iter()
            .filter_map(|path| path.canonicalize().ok())
        {
            words.extend(["--ro-bind".into(), "/dev/null".into(), login.into()]);
        }
        // An absent path has nothing to hide, and bwrap would create it.
        for path in self.hidden.iter().filter(|path| path.exists()) {
            words.extend(arguments("--tmpfs", path, false));
            words.extend(["--remount-ro".into(), path.into()]);
        }
        words.extend([
            "--unsetenv".into(),
            "SSH_AUTH_SOCK".into(),
            "--unsetenv".into(),
            "CREDENTIALS_DIRECTORY".into(),
            "--setenv".into(),
            CONFINED.into(),
            "1".into(),
            "--chdir".into(),
            cwd.into(),
            "--".into(),
        ]);
        words.extend(argv);
        words
    }
}

/// Whether this process runs inside a confinement: the variable its
/// confinement sets, and bwrap as the PID namespace's first process, which no
/// role can plant outside one.
pub fn enclosed() -> bool {
    std::env::var_os(CONFINED).is_some_and(|value| value == "1")
        && std::fs::read("/proc/1/cmdline").is_ok_and(|line| {
            line.split(|byte| *byte == 0)
                .next()
                .and_then(|program| std::str::from_utf8(program).ok())
                .is_some_and(|program| Path::new(program).file_name() == Some(BWRAP.as_ref()))
        })
}

/// Writes the held settings, where they are missing or differ, each whole at
/// once, and returns their folder. It lies beside `newsroom`, which founding
/// needs missing or empty.
fn hold(newsroom: &Path) -> Result<PathBuf> {
    let mut name = OsString::from(".");
    name.push(newsroom.file_name().unwrap_or_default());
    name.push(".harness-settings");
    let folder = newsroom.with_file_name(name);
    for (name, text) in HELD_SETTINGS {
        let path = folder.join(name);
        if std::fs::read_to_string(&path).is_ok_and(|kept| kept == text) {
            continue;
        }
        let parent = path.parent().expect("a held file lies in a folder");
        let written = std::fs::create_dir_all(parent)
            .and_then(|()| tempfile::NamedTempFile::new_in(parent))
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.persist(&path).map_err(|error| error.error)
            });
        written.context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(folder)
}

fn arguments(option: &str, path: &Path, twice: bool) -> Vec<OsString> {
    let mut words = vec![OsString::from(option), path.into()];
    if twice {
        words.push(path.into());
    }
    words
}

/// Proves that the confinement can be built here, as preflight requires, in
/// a scratch tree under `scratch`, which must lie outside `/tmp` for the
/// hiding to be tested.
pub fn probe(scratch: &Path) -> Result<()> {
    if scratch.starts_with("/tmp") {
        return Err(Error::new(format!(
            "{} lies in /tmp, which each role's confinement replaces; keep the newsroom outside it",
            scratch.display()
        )));
    }
    let directory = tempfile::Builder::new()
        .prefix(".gazette-sandbox-probe-")
        .tempdir_in(scratch)
        .context(|| format!("the sandbox probe's directory in {}", scratch.display()))?;
    let root = directory.path();
    let newsroom = root.join("newsroom");
    let shift = newsroom.join("shift");
    std::fs::create_dir_all(&shift).context(|| "the sandbox probe's directory".into())?;
    for name in [agent_launch::LAUNCH, agent_launch::PROCESS] {
        std::fs::write(shift.join(name), b"{}").context(|| "the sandbox probe's file".into())?;
    }
    let hidden = root.join("radicle");
    std::fs::create_dir_all(&hidden).context(|| "the sandbox probe's directory".into())?;
    std::fs::write(hidden.join("secret"), b"").context(|| "the sandbox probe's file".into())?;
    let agent = root.join("agent");
    std::fs::create_dir_all(&agent).context(|| "the sandbox probe's directory".into())?;
    let config = Config {
        seed: crate::observe::SeedIdentity {
            base_url: String::new(),
            node_id: String::new(),
        },
        site_url: String::new(),
        rad_home: hidden.clone(),
        public_key: String::new(),
        alias: String::new(),
        newsroom: newsroom.clone(),
        public_base_url: String::new(),
        record: root.join("record"),
        agent: agent.join("sock"),
        trial: false,
        craft: root.join("craft"),
    };
    let sandbox = Sandbox::new(&config, &shift, &shift, Vec::new())?;
    // Shell builtins only, so the probe needs nothing on `PATH` but bwrap.
    let script = format!(
        "test -d {hidden} && test ! -e {secret} && true > {shift}/written \
         && ! true 2>/dev/null > {newsroom}/written && ! true 2>/dev/null > {process} \
         && test -r /etc/codex/requirements.toml",
        hidden = quote(&hidden),
        secret = quote(&hidden.join("secret")),
        shift = quote(&shift),
        newsroom = quote(&newsroom),
        process = quote(&shift.join(agent_launch::PROCESS)),
    );
    let argv = sandbox.wrap(vec!["/bin/sh".into(), "-c".into(), script.into()], &shift);
    let output = Command::new(&argv[0])
        .args(&argv[1..])
        .output()
        .context(|| format!("{BWRAP} cannot be started; install bubblewrap on PATH"))?;
    if !output.status.success() || !shift.join("written").exists() {
        return Err(Error::new(format!(
            "{BWRAP} cannot confine a harness here: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(())
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}
