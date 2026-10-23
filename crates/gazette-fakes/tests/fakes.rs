use gazette_fakes::seed::{NODE_ID, RID, Seed};
use gazette_fakes::target::{Fault, Target};
use gazette_fakes::tls::Authority;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FAKES: &str = env!("CARGO_BIN_EXE_gazette-fakes");

fn as_program(dir: &Path, name: &str) -> PathBuf {
    let link = dir.join(name);
    if !link.exists() {
        std::os::unix::fs::symlink(FAKES, &link).unwrap();
    }
    link
}

fn run(program: &Path, args: &[&str], env: &[(&str, &Path)], stdin: &[u8]) -> (i32, String) {
    let (code, stdout, _) = run_detailed(program, args, env, stdin);
    (code, stdout)
}

fn run_detailed(
    program: &Path,
    args: &[&str],
    env: &[(&str, &Path)],
    stdin: &[u8],
) -> (i32, String, String) {
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().map(|(key, value)| (*key, *value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn commit(repo: &Path, text: &str) -> String {
    fs::write(repo.join("index.html"), text).unwrap();
    git(repo, &["add", "index.html"]);
    git(
        repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.org",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            text,
        ],
    );
    git(repo, &["rev-parse", "HEAD"])
}

#[test]
fn the_fake_rad_answers_self_node_status_and_init() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("radicle");
    gazette_fakes::rad::write_profile(&home, "did:key:z6MkFixture", "Gazette");
    gazette_fakes::rad::write_ssh_key(&home, "ssh-ed25519 AAAAFixture");
    gazette_fakes::rad::set_node_running(&home, false);
    let rad = as_program(dir.path(), "rad");
    let record = dir.path().join("record.git");
    git(
        dir.path(),
        &["init", "--bare", "-b", "main", record.to_str().unwrap()],
    );
    let env = [
        ("RAD_HOME", home.as_path()),
        (gazette_fakes::STATE, dir.path()),
        (gazette_fakes::RECORD, record.as_path()),
    ];
    assert_eq!(
        run(&rad, &["node", "status"], &env, b""),
        (
            0,
            "Node is stopped.\nTo start it, run `rad node start`.\n".into()
        )
    );
    gazette_fakes::rad::set_node_running(&home, true);
    assert_eq!(
        run(&rad, &["node", "status"], &env, b""),
        (
            0,
            "✓ Node is running with Node ID did:key:z6MkFixture.\n".into()
        )
    );
    assert_eq!(
        run(&rad, &["self", "--ssh-key"], &env, b""),
        (0, "ssh-ed25519 AAAAFixture\n".into())
    );
    let repo = dir.path().join("clone");
    git(dir.path(), &["init", "-b", "main", repo.to_str().unwrap()]);
    let head = commit(&repo, "one");
    let args = [
        "init",
        "--name",
        "gazette",
        "--description",
        "x",
        "--default-branch",
        "main",
        "--public",
        "--no-confirm",
    ];
    let output = Command::new(&rad)
        .args(args)
        .current_dir(&repo)
        .envs(env)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("rad:zFakeGazetteRecord"));
    assert_eq!(
        git(&repo, &["remote", "get-url", "rad"]),
        record.to_str().unwrap()
    );
    assert_eq!(git(&record, &["rev-parse", "main"]), head);
    let update = [
        "id",
        "update",
        "--no-confirm",
        "--title",
        "Gazette",
        "--description",
        "x",
        "--payload",
        "xyz.radicle.project",
        "rules",
        "{}",
    ];
    assert_eq!(run(&rad, &update, &env, b""), (0, String::new()));
    let calls: Vec<Value> = fs::read_to_string(dir.path().join("rad.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        calls
            .iter()
            .map(|call| call["words"].clone())
            .collect::<Vec<_>>(),
        vec![
            json!(["node", "status"]),
            json!(["node", "status"]),
            json!(["self", "--ssh-key"]),
            json!(args),
            json!(update)
        ]
    );
}

#[test]
fn the_fake_target_serves_the_pushed_pages_branch_and_can_hold_or_refuse() {
    let dir = tempfile::tempdir().unwrap();
    let authority = Authority::create(dir.path());
    let target = Target::start(dir.path().join("target with 'quotes'"), &authority);
    let certificate =
        reqwest::Certificate::from_pem(&fs::read(&authority.certificate).unwrap()).unwrap();
    let client = reqwest::blocking::Client::builder()
        .add_root_certificate(certificate)
        .build()
        .unwrap();
    let get = || {
        client
            .get(format!("{}/index.html", target.url()))
            .send()
            .unwrap()
            .bytes()
            .unwrap()
            .to_vec()
    };
    let repo = dir.path().join("clone");
    git(dir.path(), &["init", "-b", "pages", repo.to_str().unwrap()]);
    git(
        &repo,
        &["remote", "add", "rad", target.record.to_str().unwrap()],
    );
    assert_eq!(target.releases(), 0);
    assert!(target.log("pages").is_empty());
    assert!(target.commits("main").is_empty());
    assert!(target.log("main").is_empty());
    let one = commit(&repo, "one");
    git(&repo, &["push", "rad", "pages"]);
    assert_eq!(target.releases(), 1);
    assert_eq!(get(), b"one");
    target.hold_pull(true);
    let two = commit(&repo, "two");
    // Hooks inherit a private PATH from Gazette's pusher.
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let git_path = Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    std::os::unix::fs::symlink(
        String::from_utf8(git_path.stdout).unwrap().trim(),
        bin.join("git"),
    )
    .unwrap();
    let output = Command::new(bin.join("git"))
        .current_dir(&repo)
        .args(["push", "rad", "pages"])
        .env("PATH", &bin)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(get(), b"one");
    target.pull();
    assert_eq!(get(), b"two");
    assert_eq!(target.commits("pages"), vec![two.clone(), one.clone()]);
    assert_eq!(target.log("pages"), vec!["two", "one"]);
    assert_eq!(target.show(&one, "index.html"), Some(b"one".to_vec()));
    assert_eq!(target.show(&two, "absent"), None);
    assert_eq!(target.releases(), 2);
    target.hold_pull(false);
    target.refuse_push(true);
    commit(&repo, "three");
    let output = Command::new("git")
        .current_dir(&repo)
        .args(["push", "rad", "pages"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refused the push"));
    assert_eq!(target.releases(), 2);
    target.refuse_push(false);
    let output = Command::new(bin.join("git"))
        .current_dir(&repo)
        .args(["push", "rad", "pages"])
        .env("PATH", &bin)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(get(), b"three");
}

#[test]
#[should_panic(expected = "cannot change to")]
fn a_broken_fake_record_panics_when_counting_releases() {
    let dir = tempfile::tempdir().unwrap();
    let authority = Authority::create(dir.path());
    let target = Target::start(dir.path().join("target"), &authority);
    fs::remove_dir_all(&target.record).unwrap();
    target.releases();
}

#[test]
#[should_panic(expected = "bad object refs/heads/pages")]
fn an_unreadable_fake_branch_panics_when_reading_history() {
    let dir = tempfile::tempdir().unwrap();
    let authority = Authority::create(dir.path());
    let target = Target::start(dir.path().join("target"), &authority);
    fs::write(
        target.record.join("refs/heads/pages"),
        "1111111111111111111111111111111111111111\n",
    )
    .unwrap();
    target.commits("pages");
}

#[test]
fn the_fake_rad_reports_the_profile_in_rad_home() {
    let dir = tempfile::tempdir().unwrap();
    gazette_fakes::rad::write_profile(dir.path(), "did:key:z6MkFixture", "Gazette");
    let rad = as_program(dir.path(), "rad");
    assert_eq!(
        run(&rad, &["self", "--did"], &[("RAD_HOME", dir.path())], b""),
        (0, "did:key:z6MkFixture\n".into())
    );
    assert_eq!(
        run(&rad, &["self", "--alias"], &[("RAD_HOME", dir.path())], b""),
        (0, "Gazette\n".into())
    );
}

#[test]
fn the_fake_harness_follows_its_plan_and_journals_each_launch() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    fs::create_dir_all(&state).unwrap();
    let output = dir
        .path()
        .join("days/2026-10-15/tasks/observer-1/attempt-1/output");
    let published = dir.path().join("published.md");
    fs::write(
        &published,
        "# What Gazette has published\n\nGazette has published nothing yet.\n",
    )
    .unwrap();
    let prompt = format!(
        "# Charter\n\nx\n\n# Concrete paths\n\n- published stories: {}\n- output directory: {}\n",
        published.display(),
        output.display()
    );
    let codex = as_program(dir.path(), "codex");
    let last = dir.path().join("last-message.txt");
    let args = ["exec", "--output-last-message", last.to_str().unwrap()];
    let (code, _) = run(
        &codex,
        &args,
        &[("GAZETTE_FAKE_STATE", state.as_path())],
        prompt.as_bytes(),
    );
    assert_eq!(code, 0);
    for file in [
        "budget.json",
        "snapshot.md",
        "notebook.md",
        "sources/source.txt.json",
        "sources/world.txt.json",
    ] {
        assert!(output.join(file).is_file(), "{file}");
    }
    let budget: Value =
        serde_json::from_slice(&fs::read(output.join("budget.json")).unwrap()).unwrap();
    assert_eq!(
        budget["entries"][0]["told"],
        json!({"kind": "introduction"})
    );
    fs::write(&published, "# What Gazette has published\n\n## 2026-10-13-client-arrives\n\nAn earlier hypothetical story.\n\n## 2026-10-14-client-arrives\n\nA later hypothetical story.\n").unwrap();
    assert!(fs::read_to_string(&last).unwrap().contains("observer-1"));
    let journal: Value = serde_json::from_str(
        fs::read_to_string(state.join("journal.jsonl"))
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(journal["task"], "observer-1");
    assert_eq!(journal["program"], "codex");
    fs::write(
        state.join("plan.json"),
        json!({"observer": ["crash", "default"]}).to_string(),
    )
    .unwrap();
    let claude = as_program(dir.path(), "claude");
    let (code, _) = run(
        &claude,
        &[],
        &[("GAZETTE_FAKE_STATE", state.as_path())],
        prompt.as_bytes(),
    );
    assert_eq!(
        code, 0,
        "the plan's list is consumed in launch order after the first default launch"
    );
    let budget: Value =
        serde_json::from_slice(&fs::read(output.join("budget.json")).unwrap()).unwrap();
    assert_eq!(
        budget["entries"][0]["told"],
        json!({"kind": "follow_up", "earlier": ["2026-10-13-client-arrives", "2026-10-14-client-arrives"]})
    );
    let (code, out) = run(
        &claude,
        &[],
        &[("GAZETTE_FAKE_STATE", state.as_path())],
        prompt.as_bytes(),
    );
    assert_eq!(code, 0);
    assert!(out.lines().last().unwrap().contains("\"type\":\"result\""));
}

#[test]
fn the_fake_seed_serves_its_api_and_a_repository_over_dumb_http() {
    let dir = tempfile::tempdir().unwrap();
    let seed = Seed::start(dir.path().join("seed"));
    let get_json = |url: String| -> Value {
        serde_json::from_slice(&reqwest::blocking::get(url).unwrap().bytes().unwrap()).unwrap()
    };
    let node = get_json(format!("{}/api/v1/node", seed.url()));
    assert_eq!(node["id"], NODE_ID);
    let head = seed.publish_repository(RID);
    let clone = dir.path().join("clone");
    let status = Command::new("git")
        .args(["clone", "-q", &format!("{}/{RID}.git", seed.url())])
        .arg(&clone)
        .status()
        .unwrap();
    assert!(status.success());
    let cloned = Command::new("git")
        .arg("-C")
        .arg(&clone)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&cloned.stdout).trim(), head);
    let listing = get_json(format!(
        "{}/api/v1/repos?show=all&perPage=100&page=0",
        seed.url()
    ));
    assert_eq!(listing[0]["refs"]["refs"]["refs/heads/main"], head.as_str());
}

#[test]
fn the_fake_site_serves_the_current_release_over_https_with_faults() {
    let dir = tempfile::tempdir().unwrap();
    let authority = Authority::create(dir.path());
    let root = dir.path().join("target");
    fs::create_dir_all(root.join("releases/r1")).unwrap();
    fs::write(root.join("releases/r1/index.html"), "home\n").unwrap();
    std::os::unix::fs::symlink("releases/r1", root.join("current")).unwrap();
    let target = Target::start(root, &authority);
    let certificate =
        reqwest::Certificate::from_pem(&fs::read(&authority.certificate).unwrap()).unwrap();
    let client = reqwest::blocking::Client::builder()
        .add_root_certificate(certificate)
        .build()
        .unwrap();
    let get = |path: &str| {
        let response = client
            .get(format!("{}/{path}", target.url()))
            .send()
            .unwrap();
        (response.status().as_u16(), response.text().unwrap())
    };
    assert_eq!(get("index.html"), (200, "home\n".into()));
    assert_eq!(get("absent.html").0, 404);
    target.fault("index.html", Fault::Bytes(b"tampered".to_vec()));
    assert_eq!(get("index.html"), (200, "tampered".into()));
    target.fault("index.html", Fault::Failure);
    assert_eq!(get("index.html").0, 500);
    target.clear();
    assert_eq!(get("index.html").0, 200);
}

#[test]
fn the_fake_harness_reports_journal_and_counter_write_failures() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    fs::create_dir_all(state.join("journal.jsonl")).unwrap();
    let output = dir
        .path()
        .join("days/2026-10-15/tasks/observer-1/attempt-1/output");
    let prompt = format!(
        "# Charter\n\n# Concrete paths\n\n- output directory: {}\n",
        output.display()
    );
    let codex = as_program(dir.path(), "codex");
    let env = [("GAZETTE_FAKE_STATE", state.as_path())];

    let (code, _, stderr) = run_detailed(&codex, &[], &env, prompt.as_bytes());
    assert_ne!(code, 0, "a launch without a journal must fail");
    assert!(stderr.contains("journal.jsonl"), "{stderr}");

    fs::remove_dir(state.join("journal.jsonl")).unwrap();
    fs::create_dir(state.join("counts.json")).unwrap();
    let (code, _, stderr) = run_detailed(&codex, &[], &env, prompt.as_bytes());
    assert_ne!(
        code, 0,
        "a launch without an updated plan counter must fail"
    );
    assert!(stderr.contains("counts.json"), "{stderr}");
}
