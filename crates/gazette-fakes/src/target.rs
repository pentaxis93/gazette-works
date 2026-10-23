//! The public site: pulls the `pages` branch and serves `current` over HTTPS, with
//! faults that serve different bytes, nothing, or an error.

use crate::http::{Request, Response, Server};
use crate::tls::Authority;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

pub enum Fault {
    Bytes(Vec<u8>),
    Missing,
    Failure,
}

pub struct Target {
    server: Server,
    faults: Arc<Mutex<BTreeMap<String, Fault>>>,
    /// The release root served by the site.
    pub root: PathBuf,
    pub record: PathBuf,
    pull: String,
}

impl Target {
    pub fn start(root: PathBuf, authority: &Authority) -> Self {
        fs::create_dir_all(&root).expect("the release root is created");
        let record = root.join("record.git");
        checked(
            Command::new("git")
                .args(["init", "--bare", "-b", "main"])
                .arg(&record),
        );
        let path = quote(&std::env::var("PATH").expect("the test process has a PATH"));
        let root_word = quote(root.to_str().expect("a UTF-8 release root"));
        let pull = format!(
            "PATH={path}\nexport PATH\nroot={root_word}\nsha=$(git rev-parse refs/heads/pages)\nmkdir -p \"$root/releases/$sha\"\ngit archive \"$sha\" | tar -x -C \"$root/releases/$sha\"\nln -sfn \"releases/$sha\" \"$root/.current-pull\"\nmv -Tf \"$root/.current-pull\" \"$root/current\"\n"
        );
        hook(
            &record,
            "pre-receive",
            &format!(
                "#!/bin/sh\nPATH={path}\nexport PATH\nif test -e {root_word}/refuse-push && test \"$GAZETTE_FAKE_REGISTERING\" != 1; then\n  echo 'the fake node refused the push' >&2\n  exit 1\nfi\n"
            ),
        );
        hook(
            &record,
            "post-update",
            &format!(
                "#!/bin/sh\nset -e\nPATH={path}\nexport PATH\nif test -e {root_word}/hold-pull; then exit 0; fi\nfor ref do\n  if test \"$ref\" = refs/heads/pages; then\n{pull}  fi\ndone\n"
            ),
        );
        let faults: Arc<Mutex<BTreeMap<String, Fault>>> = Arc::new(Mutex::new(BTreeMap::new()));
        let (served, shared) = (root.clone(), Arc::clone(&faults));
        let server = Server::start(
            Some(Arc::clone(&authority.config)),
            Arc::new(move |request: &Request| {
                let path = request.path.trim_start_matches('/');
                match shared.lock().expect("faults").get(path) {
                    Some(Fault::Bytes(bytes)) => return Response::ok(bytes.clone()),
                    Some(Fault::Missing) => return Response::status(404),
                    Some(Fault::Failure) => return Response::status(500),
                    None => {}
                }
                match fs::read(served.join("current").join(path)) {
                    Ok(bytes) => Response::ok(bytes),
                    Err(_) => Response::status(404),
                }
            }),
        );
        Self {
            server,
            faults,
            root,
            record,
            pull,
        }
    }

    pub fn refuse_push(&self, refuse: bool) {
        self.marker("refuse-push", refuse);
    }

    pub fn reset_record(&self) {
        let hooks: Vec<_> = ["pre-receive", "post-update"]
            .into_iter()
            .map(|name| {
                let script = fs::read_to_string(self.record.join("hooks").join(name))
                    .expect("the target hook is readable");
                (name, script)
            })
            .collect();
        fs::remove_dir_all(&self.record).expect("the record is removed");
        checked(
            Command::new("git")
                .args(["init", "--bare", "-b", "main"])
                .arg(&self.record),
        );
        for (name, script) in hooks {
            hook(&self.record, name, &script);
        }
    }

    pub fn hold_pull(&self, hold: bool) {
        self.marker("hold-pull", hold);
    }

    fn marker(&self, name: &str, present: bool) {
        let path = self.root.join(name);
        if present {
            fs::write(path, "").expect("the marker is written");
        } else if path.exists() {
            fs::remove_file(path).expect("the marker is removed");
        }
    }

    pub fn pull(&self) {
        checked(
            Command::new("sh")
                .args(["-ec", &self.pull])
                .current_dir(&self.record),
        );
    }

    pub fn commits(&self, branch: &str) -> Vec<String> {
        self.lines(branch, &["rev-list"])
    }

    pub fn releases(&self) -> usize {
        self.commits("pages").len()
    }

    pub fn show(&self, commit: &str, path: &str) -> Option<Vec<u8>> {
        let output = self.git(&["show", &format!("{commit}:{path}")]);
        output.status.success().then_some(output.stdout)
    }

    pub fn log(&self, branch: &str) -> Vec<String> {
        self.lines(branch, &["log", "--format=%s"])
    }

    fn lines(&self, branch: &str, args: &[&str]) -> Vec<String> {
        let reference = format!("refs/heads/{branch}");
        let probe_args = ["rev-parse", "--verify", "--quiet", &reference];
        let probe = self.git(&probe_args);
        if probe.status.code() == Some(1) && probe.stderr.is_empty() {
            return Vec::new();
        }
        assert!(
            probe.status.success(),
            "git -C {} {}: {}",
            self.record.display(),
            probe_args.join(" "),
            String::from_utf8_lossy(&probe.stderr)
        );
        let mut args = args.to_vec();
        args.push(&reference);
        let output = self.git(&args);
        assert!(
            output.status.success(),
            "git -C {} {}: {}",
            self.record.display(),
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .expect("Git writes UTF-8")
            .lines()
            .map(String::from)
            .collect()
    }

    fn git(&self, args: &[&str]) -> Output {
        let mut command = Command::new("git");
        command.arg("-C").arg(&self.record).args(args);
        command
            .output()
            .unwrap_or_else(|error| panic!("{command:?}: {error}"))
    }

    pub fn url(&self) -> String {
        format!("https://localhost:{}", self.server.port())
    }

    pub fn fault(&self, path: &str, fault: Fault) {
        self.faults
            .lock()
            .expect("faults")
            .insert(path.to_string(), fault);
    }

    pub fn clear(&self) {
        self.faults.lock().expect("faults").clear();
    }
}

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\"'\"'"))
}

fn hook(record: &Path, name: &str, script: &str) {
    let path = record.join("hooks").join(name);
    fs::write(&path, script).expect("the hook is written");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("the hook is executable");
}

fn checked(command: &mut Command) {
    let output = command.output().expect("the command runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
