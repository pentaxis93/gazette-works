//! The guarantee suite's world: the `gazette` binary run on a private `PATH`
//! with a fake at every edge, each test in its own temporary directory.

#![allow(dead_code)]

pub mod craft;
pub mod edition;
pub mod press;

pub use craft::FixtureCraft;

use gazette_fakes::seed::{NODE_ID, Seed};
use gazette_fakes::site::Site;
use gazette_fakes::target::Target;
use gazette_fakes::tls::Authority;
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const GAZETTE: &str = env!("CARGO_BIN_EXE_gazette");
pub const DID: &str = "did:key:z6MkGazetteFixtureIdentity";

pub struct Agent {
    pub socket: PathBuf,
    pub public_key: String,
    child: Child,
    _directory: tempfile::TempDir,
}

impl Agent {
    fn start(root: &Path) -> Self {
        // The socket has a directory of its own, which the roles' confinement
        // hides. It lies in `/tmp` and not under `root`, since a socket's path
        // may hold only 107 bytes and a checkout's is as long as its
        // worktree's name makes it.
        let directory = tempfile::tempdir_in("/tmp").expect("the agent's directory");
        let socket = directory.path().join("sock");
        let child = Command::new("ssh-agent")
            .args(["-D", "-a"])
            .arg(&socket)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("ssh-agent starts");
        let mut agent = Self {
            socket,
            public_key: String::new(),
            child,
            _directory: directory,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !agent.socket.exists() {
            assert!(
                agent
                    .child
                    .try_wait()
                    .expect("the agent can be waited for")
                    .is_none(),
                "ssh-agent exited before creating {}",
                agent.socket.display()
            );
            assert!(
                Instant::now() < deadline,
                "ssh-agent did not create {}",
                agent.socket.display()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let key = root.join("signing-key");
        succeeded(
            &Command::new("ssh-keygen")
                .args([
                    "-q",
                    "-t",
                    "ed25519",
                    "-N",
                    "",
                    "-C",
                    "gazette@weforge.build",
                    "-f",
                ])
                .arg(&key)
                .output()
                .expect("ssh-keygen runs"),
        );
        succeeded(
            &Command::new("ssh-add")
                .arg(&key)
                .env("SSH_AUTH_SOCK", &agent.socket)
                .output()
                .expect("ssh-add runs"),
        );
        agent.public_key = fs::read_to_string(key.with_extension("pub"))
            .expect("the public key is readable")
            .trim()
            .to_string();
        agent
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct World {
    pub dir: tempfile::TempDir,
    pub bin: PathBuf,
    pub state: PathBuf,
    pub rad_home: PathBuf,
    pub newsroom: PathBuf,
    pub config: PathBuf,
    pub seed: Seed,
    pub site: Site,
    pub target: Target,
    pub authority: Authority,
    pub agent: Agent,
    pub record: PathBuf,
    pub craft: FixtureCraft,
}

impl World {
    pub fn new() -> Self {
        // Outside `/tmp`, which each role's confinement replaces, so the fakes
        // keep their state across the confinement.
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory");
        let root = dir.path().to_path_buf();
        let bin = root.join("bin");
        fs::create_dir(&bin).expect("the private bin");
        let fakes = fakes();
        for name in ["codex", "claude", "rad"] {
            std::os::unix::fs::symlink(&fakes, bin.join(name)).expect("a fake on PATH");
        }
        for name in ["git", "ssh-keygen", "ssh-add", "bwrap", "bash"] {
            let program =
                gazette::bindings::find_on_path(name, std::env::var_os("PATH").as_deref())
                    .unwrap_or_else(|| panic!("{name} is installed"));
            std::os::unix::fs::symlink(program, bin.join(name)).expect("a program on PATH");
        }
        let state = root.join("state");
        fs::create_dir(&state).expect("the fake state");
        fs::create_dir(root.join("home")).expect("a home");
        let rad_home = root.join("radicle");
        gazette_fakes::rad::write_profile(&rad_home, DID, "Gazette");
        let agent = Agent::start(&root);
        gazette_fakes::rad::write_ssh_key(&rad_home, &agent.public_key);
        gazette_fakes::rad::set_node_running(&rad_home, true);
        let authority = Authority::create(&root);
        let seed = Seed::start(root.join("seed"));
        let target = Target::start(root.join("target"), &authority);
        let record = root.join("record");
        succeeded(
            &Command::new("git")
                .args(["init", "-b", "main"])
                .arg(&record)
                .output()
                .expect("Git initializes the record"),
        );
        succeeded(
            &Command::new("git")
                .arg("-C")
                .arg(&record)
                .args(["remote", "add", "rad"])
                .arg(&target.record)
                .output()
                .expect("Git registers the node"),
        );
        let craft = FixtureCraft::new(&root.join("default-craft"), &[]);
        let world = Self {
            newsroom: root.join("newsroom"),
            config: root.join("gazette.toml"),
            dir,
            bin,
            state,
            rad_home,
            seed,
            site: Site::start(),
            target,
            authority,
            agent,
            record,
            craft,
        };
        world.write_config(&world.config_text());
        world
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn newsroom_str(&self) -> String {
        self.newsroom.to_string_lossy().into_owned()
    }

    pub fn mirror_repository(&self, rid: &str, files: &[(&str, &str)]) -> String {
        if !self.newsroom.exists() {
            drop(gazette::newsroom::Newsroom::open_or_found(&self.config()).unwrap());
        }
        let bare = self.bare_repository(rid, files);
        let mirror = gazette::pointers::mirror(&self.newsroom, rid);
        fs::create_dir_all(mirror.parent().unwrap()).unwrap();
        fs::rename(bare, &mirror).unwrap();
        mirror.to_string_lossy().into_owned()
    }

    pub fn bare_repository(&self, name: &str, files: &[(&str, &str)]) -> String {
        let bare = self.root().join(format!("{name}.git"));
        let checkout = self.root().join(format!("{name}-work"));
        let git = |args: &[&str], cwd: &Path| {
            let output = Command::new("git")
                .args(args)
                .current_dir(cwd)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .output()
                .unwrap();
            assert!(output.status.success(), "{}", stderr(&output));
        };
        git(
            &[
                "init",
                "--bare",
                "--initial-branch=main",
                bare.to_str().unwrap(),
            ],
            self.root(),
        );
        git(
            &["clone", bare.to_str().unwrap(), checkout.to_str().unwrap()],
            self.root(),
        );
        for (name, text) in files {
            let path = checkout.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        git(&["add", "."], &checkout);
        git(
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.org",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "Record the subject",
            ],
            &checkout,
        );
        git(&["push", "origin", "main"], &checkout);
        bare.to_string_lossy().into_owned()
    }

    pub fn config_text(&self) -> String {
        format!(
            "[seed]\nbase_url = \"{}\"\nsite_url = \"{}\"\nnode_id = \"{NODE_ID}\"\n\n[identity]\nrad_home = \"{}\"\npublic_key = \"{DID}\"\nalias = \"Gazette\"\n\n[newsroom]\npath = \"{}\"\n\n[publication]\npublic_base_url = \"{}\"\ntrial = false\n\n[record]\npath = \"{}\"\nagent = \"{}\"\n\n[craft]\npath = \"{}\"\n",
            self.seed.url(),
            self.site.url(),
            self.rad_home.display(),
            self.newsroom.display(),
            self.target.url(),
            self.record.display(),
            self.agent.socket.display(),
            self.craft.path.display(),
        )
    }

    pub fn write_config_with(&self, trial: bool) {
        self.write_config(
            &self
                .config_text()
                .replace("trial = false", &format!("trial = {trial}")),
        );
    }

    /// Names `craft` as the configured checkout of the craft.
    pub fn with_craft(&self, craft: &FixtureCraft) {
        let text = fs::read_to_string(&self.config).expect("the configuration is readable");
        let mut config: toml::Value = toml::from_str(&text).expect("the configuration parses");
        config.as_table_mut().unwrap().insert(
            "craft".into(),
            toml::Value::Table(toml::Table::from_iter([(
                "path".into(),
                toml::Value::String(craft.path.to_str().expect("a UTF-8 path").into()),
            )])),
        );
        self.write_config(&toml::to_string(&config).expect("the configuration serializes"));
    }

    pub fn write_config(&self, text: &str) {
        fs::write(&self.config, text).expect("the configuration is written");
    }

    pub fn config(&self) -> gazette::config::Config {
        gazette::config::load(&self.config).expect("the world's configuration parses")
    }

    /// The variables a fake needs, for a launch made by library code.
    pub fn fake_env(&self) -> Vec<(OsString, OsString)> {
        vec![
            ("PATH".into(), self.bin.clone().into_os_string()),
            (
                gazette_fakes::STATE.into(),
                self.state.clone().into_os_string(),
            ),
            (
                gazette_fakes::TARGET.into(),
                self.target.root.clone().into_os_string(),
            ),
            (
                gazette_fakes::RECORD.into(),
                self.target.record.clone().into_os_string(),
            ),
        ]
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = self.program(GAZETTE);
        command.args(args);
        command
    }

    /// `program` with the world's private `PATH`, home and fakes, and
    /// nothing else of this process's environment.
    pub fn program(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", self.root().join("home"))
            .env("SSL_CERT_FILE", &self.authority.certificate)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(gazette_fakes::STATE, &self.state)
            .env(gazette_fakes::TARGET, &self.target.root)
            .env(gazette_fakes::RECORD, &self.target.record);
        command
    }

    pub fn gazette(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("gazette runs")
    }

    pub fn config_arg(&self) -> &str {
        self.config.to_str().expect("a UTF-8 path")
    }

    pub fn day(&self, date: &str) -> Output {
        self.gazette(&["day", "--config", self.config_arg(), "--date", date])
    }

    pub fn spawn_day(&self, date: &str) -> Child {
        self.command(&["day", "--config", self.config_arg(), "--date", date])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("gazette starts")
    }

    /// Replaces the fake harness's plan and restarts its launch counts.
    pub fn plan(&self, plan: Value) {
        fs::write(
            self.state.join(gazette_fakes::harness::PLAN),
            plan.to_string(),
        )
        .expect("the plan is written");
        let _ = fs::remove_file(self.state.join("counts.json"));
    }

    fn lines(&self, name: &str) -> Vec<Value> {
        fs::read_to_string(self.state.join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a journal line is JSON"))
            .collect()
    }

    pub fn launches(&self) -> Vec<Value> {
        self.lines(gazette_fakes::harness::JOURNAL)
    }

    /// The tool calls a fake role made in `task`, in order, each with the
    /// tool, its arguments, whether it was refused and its answer.
    pub fn tool_calls(&self, task: &str) -> Vec<Value> {
        self.lines(gazette_fakes::harness::TOOL_CALLS)
            .into_iter()
            .filter(|call| call["task"] == task)
            .collect()
    }

    pub fn tasks(&self) -> Vec<String> {
        self.launches()
            .iter()
            .map(|launch| launch["task"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    pub fn prompts(&self, task: &str) -> Vec<String> {
        self.launches()
            .iter()
            .filter(|launch| launch["task"] == task)
            .map(|launch| launch["prompt"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    pub fn prompt(&self, task: &str) -> String {
        self.prompts(task)
            .pop()
            .unwrap_or_else(|| panic!("{task} was never launched"))
    }

    pub fn correction_prompt(&self) -> String {
        let task = self
            .tasks()
            .into_iter()
            .find(|task| task.starts_with("correction-"))
            .expect("a correction was launched");
        self.prompt(&task)
    }

    pub fn retain_article_with_uncertainty(&self, story: &str, text: &str) {
        let mut article = self.delivered_article(story);
        article["uncertainty"] = Value::String(text.to_string());
        let relative = format!("publications/retained/{story}.json");
        let path = self.newsroom.join(&relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, serde_json::to_vec(&article).unwrap()).unwrap();
        let mut coverage: Value = serde_json::from_slice(&self.read("coverage.json")).unwrap();
        let entry = coverage["stories"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["story_id"] == story)
            .unwrap();
        let current = entry["current"].as_u64().unwrap() as usize;
        entry["versions"][current]["article"] = Value::String(relative);
        fs::write(
            self.newsroom.join("coverage.json"),
            serde_json::to_vec(&coverage).unwrap(),
        )
        .unwrap();
    }

    pub fn delivered_article(&self, story: &str) -> Value {
        let coverage: Value = serde_json::from_slice(&self.read("coverage.json")).unwrap();
        let entry = coverage["stories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["story_id"] == story)
            .unwrap();
        let current = entry["current"].as_u64().unwrap() as usize;
        let article = entry["versions"][current]["article"].as_str().unwrap();
        serde_json::from_slice(&self.read(article)).unwrap()
    }

    pub fn releases(&self) -> usize {
        self.target.releases()
    }

    /// The subjects of a branch in Gazette's record clone, newest first.
    pub fn record_log(&self, branch: &str) -> Vec<String> {
        let reference = format!("refs/heads/{branch}");
        let probe = self.record_git(&["rev-parse", "--verify", "--quiet", &reference]);
        if !probe.status.success() {
            return Vec::new();
        }
        let output = self.record_git(&["log", "--format=%s", &reference]);
        assert!(output.status.success(), "{}", stderr(&output));
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(String::from)
            .collect()
    }

    /// The whole message of a commit in the record clone, without its final newline.
    pub fn message(&self, commit: &str) -> String {
        let output = self.record_git(&["log", "-1", "--format=%B", commit]);
        assert!(output.status.success(), "{}", stderr(&output));
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string()
    }

    /// Points the record clone's `pages` at a commit that holds no release,
    /// which refuses the next delivery before it writes an intent, or
    /// removes that branch again.
    pub fn stray_pages(&self, stray: bool) {
        if !stray {
            let removed = self.record_git(&["update-ref", "-d", "refs/heads/pages"]);
            assert!(removed.status.success(), "{}", stderr(&removed));
            return;
        }
        let tree = self.record_git(&["mktree"]);
        assert!(tree.status.success(), "{}", stderr(&tree));
        let tree = String::from_utf8_lossy(&tree.stdout).trim().to_string();
        let commit = self.record_git(&[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.org",
            "commit-tree",
            &tree,
            "-m",
            "Stray",
        ]);
        assert!(commit.status.success(), "{}", stderr(&commit));
        let commit = String::from_utf8_lossy(&commit.stdout).trim().to_string();
        let moved = self.record_git(&["update-ref", "refs/heads/pages", &commit]);
        assert!(moved.status.success(), "{}", stderr(&moved));
    }

    fn record_git(&self, args: &[&str]) -> Output {
        Command::new(self.bin.join("git"))
            .current_dir(&self.record)
            .args(args)
            .env("PATH", &self.bin)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("Git reads the record clone")
    }

    pub fn main_log(&self) -> Vec<String> {
        self.target.log("main")
    }

    pub fn pages_log(&self) -> Vec<String> {
        self.target.log("pages")
    }

    pub fn verify_commit(&self, sha: &str) -> bool {
        self.verify_commit_in(&self.record, sha)
    }

    /// Whether a commit in `repository` carries Gazette's signature.
    pub fn verify_commit_in(&self, repository: &Path, sha: &str) -> bool {
        let signers = self.root().join("allowed-signers");
        fs::write(
            &signers,
            format!("gazette@weforge.build {}\n", self.agent.public_key),
        )
        .expect("the allowed signer is written");
        Command::new(self.bin.join("git"))
            .current_dir(repository)
            .args(["-c", "gpg.format=ssh", "-c"])
            .arg(format!("gpg.ssh.allowedSignersFile={}", signers.display()))
            .args(["verify-commit", sha])
            .env("PATH", &self.bin)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("Git verifies the commit")
            .status
            .success()
    }

    pub fn record_file(&self, commit: &str, path: &str) -> Vec<u8> {
        self.target
            .show(commit, path)
            .unwrap_or_else(|| panic!("{commit} contains {path}"))
    }

    pub fn read(&self, relative: &str) -> Vec<u8> {
        fs::read(self.newsroom.join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"))
    }

    pub fn record(&self) -> Value {
        serde_json::from_slice(&self.read("record.json")).expect("the record is JSON")
    }

    pub fn result(&self, date: &str) -> Value {
        serde_json::from_slice(&self.read(&format!("days/{date}/result.json")))
            .expect("a day's result is JSON")
    }

    /// The distinct days with published identity figures, in table order.
    pub fn statistics_dates(&self) -> Vec<String> {
        let store = gazette::store::Store::new(&self.newsroom);
        let rows = gazette::statistics::rows::read_table::<gazette::statistics::rows::StateRow>(
            &store, "state",
        )
        .expect("the statistics state rows are readable");
        let mut dates = Vec::new();
        for row in rows {
            if row.metric == "site.identities"
                && row.status == gazette::statistics::rows::Status::Ok
            {
                let day = row.day.to_string();
                if !dates.contains(&day) {
                    dates.push(day);
                }
            }
        }
        dates
    }

    /// Lets every fake agent waiting in `wait` mode continue.
    pub fn release_agents(&self) {
        fs::write(self.state.join(gazette_fakes::harness::RELEASE), "")
            .expect("agents are released");
    }

    pub fn wait_for_state(&self, name: &str) {
        let deadline = Instant::now() + Duration::from_secs(120);
        while !self.state.join(name).exists() {
            assert!(Instant::now() < deadline, "{name} never appeared");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The waiting agent's gate, as the launcher recorded it: its process ID,
    /// which is also its process group's. The fake's own ID belongs to its
    /// confinement's PID namespace and names some other process out here.
    pub fn agent_pid(&self, task: &str) -> i32 {
        assert!(
            self.state.join(format!("{task}.started")).exists(),
            "{task} has not started"
        );
        let record = self.record();
        let invocation = &record["day"]["invocation"];
        assert!(
            invocation["task"]
                .as_str()
                .is_some_and(|name| name.starts_with(task)),
            "the day's invocation is {invocation}, not {task}"
        );
        let dir = invocation["dir"]
            .as_str()
            .expect("the invocation's directory");
        let process: Value = serde_json::from_slice(&self.read(&format!("{dir}/process.json")))
            .expect("the launcher's process record");
        let pid = process["pid"].as_i64().expect("a pid");
        assert_eq!(
            process["pgid"].as_i64(),
            Some(pid),
            "the gate leads its group"
        );
        i32::try_from(pid).expect("a pid")
    }

    pub fn https_client(&self) -> reqwest::blocking::Client {
        let pem = fs::read(&self.authority.certificate).expect("the test certificate");
        reqwest::blocking::Client::builder()
            .add_root_certificate(reqwest::Certificate::from_pem(&pem).expect("a PEM certificate"))
            .build()
            .expect("an HTTPS client")
    }

    /// The day's edges for library tests: this build's `gazette` as the gate,
    /// the fakes on `PATH` and the test certificate trusted.
    pub fn edges(&self) -> gazette::tasks::Edges {
        gazette::tasks::Edges {
            gazette: PathBuf::from(GAZETTE),
            env: self.fake_env(),
            client: gazette::http::client().expect("an HTTP client"),
            publisher: gazette::publish::Publisher {
                paper: gazette::paper::Paper::open_with(&self.config(), self.fake_env())
                    .expect("the paper opens"),
                client: self.https_client(),
                settle: Duration::from_secs(1),
            },
            copy_desk: gazette::day::copy_desk::LIMITS,
        }
    }

    pub fn public(&self, path: &str) -> (u16, Vec<u8>) {
        let response = self
            .https_client()
            .get(format!("{}/{path}", self.target.url()))
            .send()
            .expect("the site answers");
        let status = response.status().as_u16();
        (status, response.bytes().expect("a body").to_vec())
    }

    /// The subjects on the configured checkout's `main`, newest first.
    pub fn craft_log(&self) -> Vec<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.config().craft)
            .args(["log", "--format=%s", "refs/heads/main"])
            .output()
            .expect("git runs");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(String::from)
            .collect()
    }
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn save_record(world: &World, change: impl FnOnce(&mut Value)) {
    let mut record = world.record();
    change(&mut record);
    fs::write(
        world.newsroom.join("record.json"),
        gazette::json::to_bytes(&record),
    )
    .unwrap();
}

pub fn succeeded(output: &Output) -> &Output {
    assert!(
        output.status.success(),
        "gazette failed: {}",
        stderr(output)
    );
    output
}

pub fn kill(pid: i32, signal: &str) {
    assert!(
        pid.abs() > 1,
        "kill {pid} would reach every process or a whole session"
    );
    Command::new("kill")
        .args([signal, "--", &pid.to_string()])
        .status()
        .expect("kill runs");
}

pub fn wait_exit(child: &mut Child, limit: Duration) -> ExitStatus {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().expect("the child can be waited for") {
            return status;
        }
        assert!(Instant::now() < deadline, "gazette did not exit in time");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until `pid` has exited; a zombie awaiting its reaper counts as exited.
pub fn wait_gone(pid: i32) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while agent_launch::start_token(pid).is_some() {
        assert!(Instant::now() < deadline, "process {pid} did not exit");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Builds the `gazette-fakes` binary once per test binary and returns its path.
fn fakes() -> PathBuf {
    static FAKES: OnceLock<PathBuf> = OnceLock::new();
    FAKES
        .get_or_init(|| {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let output = Command::new(env!("CARGO"))
                .args([
                    "build",
                    "--quiet",
                    "-p",
                    "gazette-fakes",
                    "--bin",
                    "gazette-fakes",
                    "--message-format=json",
                ])
                .current_dir(&workspace)
                .output()
                .expect("cargo runs");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter(|message| {
                    message["reason"] == "compiler-artifact"
                        && message["target"]["name"] == "gazette-fakes"
                })
                .find_map(|message| message["executable"].as_str().map(PathBuf::from))
                .expect("cargo reports the fakes executable")
        })
        .clone()
}

/// The candidate of the edition of `date` that the copy desk's marks were
/// sealed beside.
pub fn sealed_candidate(world: &World, date: &str) -> PathBuf {
    let candidates = world.newsroom.join("publications/candidates");
    let mut found: Vec<PathBuf> = fs::read_dir(&candidates)
        .expect("the candidates")
        .map(|entry| entry.expect("a candidate").path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains(date))
                && path.join("marks.json").exists()
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// The sealed marks of the edition of `date`.
pub fn sealed_marks(world: &World, date: &str) -> Value {
    serde_json::from_slice(
        &fs::read(sealed_candidate(world, date).join("marks.json")).expect("the sealed marks"),
    )
    .expect("the sealed marks are JSON")
}

/// A link as the press lays it over its words.
pub fn anchor(link: &Value) -> String {
    let escape = |text: &str| text.replace('&', "&amp;");
    format!(
        r#"<a href="{}">{}</a>"#,
        escape(link["address"].as_str().expect("an address")),
        escape(link["words"].as_str().expect("words"))
    )
}

/// A public page's text, which the site serves.
pub fn page(world: &World, path: &str) -> String {
    let (status, body) = world.public(path);
    assert_eq!(status, 200, "{path}");
    String::from_utf8(body).expect("a page is text")
}
