//! The confinement a harness runs in, built outside `/tmp` so that what it
//! hides is there to be hidden.

use gazette::config::Config;
use gazette::sandbox::{self, CONFINED, Sandbox};
use std::fs;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Place {
    _dir: tempfile::TempDir,
    root: PathBuf,
    config: Config,
    shift: PathBuf,
}

/// A newsroom with a shift's invocation directory, and Gazette's key, record
/// and live agent socket beside it, as a guest lays them out.
fn place() -> Place {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path().to_path_buf();
    let newsroom = root.join("newsroom");
    let shift = newsroom.join("days/2026-10-24/tasks/desk-conference-1/attempt-1");
    fs::create_dir_all(&shift).unwrap();
    for name in [agent_launch::LAUNCH, agent_launch::PROCESS] {
        fs::write(shift.join(name), b"{\"pid\":1}").unwrap();
    }
    fs::create_dir_all(newsroom.join("craft/.git")).unwrap();
    let rad_home = root.join("radicle");
    fs::create_dir_all(rad_home.join("keys")).unwrap();
    fs::write(rad_home.join("keys/radicle"), b"secret").unwrap();
    let record = root.join("record");
    fs::create_dir_all(record.join(".git")).unwrap();
    let agent = root.join("agent/agent.sock");
    fs::create_dir_all(agent.parent().unwrap()).unwrap();
    let config = Config {
        seed_url: "https://seed.example.invalid".into(),
        node_id: "z6Mkseed".into(),
        site_url: "https://site.example.invalid".into(),
        rad_home,
        public_key: "did:key:z6Mkgazette".into(),
        alias: "Gazette".into(),
        newsroom,
        public_base_url: "https://gazette.example.invalid".into(),
        record,
        agent,
        trial: false,
        craft: None,
    };
    Place {
        _dir: dir,
        root,
        config,
        shift,
    }
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

fn confined(sandbox: &Sandbox, cwd: &Path, script: &str) -> Output {
    let argv = sandbox.wrap(vec!["sh".into(), "-c".into(), script.into()], cwd);
    Command::new(&argv[0]).args(&argv[1..]).output().unwrap()
}

fn assert_ran(output: &Output) {
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_shift_sees_no_key_record_or_agent_and_writes_only_its_own_files() {
    let place = place();
    let _listener = UnixListener::bind(&place.config.agent).unwrap();
    let newsroom = &place.config.newsroom;
    let sandbox = Sandbox::new(&place.config, &place.shift, &place.shift).unwrap();

    let output = confined(
        &sandbox,
        newsroom,
        &format!(
            "test -d {rad_home} && test ! -e {key} && test ! -e {git} && test ! -e {agent} \
             && touch {shift}/output && ! touch {newsroom}/planted 2>/dev/null \
             && ! touch {craft}/config 2>/dev/null && ! touch {rad_home}/planted 2>/dev/null \
             && ! sh -c 'echo forged > {process}' 2>/dev/null && ! rm -f {process} 2>/dev/null \
             && test \"$(pwd)\" = {newsroom} && test -z \"$SSH_AUTH_SOCK\" \
             && test \"${CONFINED}\" = 1",
            rad_home = quote(&place.config.rad_home),
            key = quote(&place.config.rad_home.join("keys/radicle")),
            git = quote(&place.config.record.join(".git")),
            agent = quote(&place.config.agent),
            shift = quote(&place.shift),
            newsroom = quote(newsroom),
            craft = quote(&newsroom.join("craft/.git")),
            process = quote(&place.shift.join(agent_launch::PROCESS)),
        ),
    );

    assert_ran(&output);
    assert!(place.shift.join("output").exists());
    assert!(!newsroom.join("planted").exists());
    assert_eq!(
        fs::read(place.shift.join(agent_launch::PROCESS)).unwrap(),
        b"{\"pid\":1}"
    );
    assert_eq!(
        fs::read(place.config.rad_home.join("keys/radicle")).unwrap(),
        b"secret"
    );
}

#[test]
fn a_shift_cannot_reach_the_key_through_another_process_or_lift_what_hides_it() {
    let place = place();
    let sandbox = Sandbox::new(&place.config, &place.shift, &place.shift).unwrap();
    let key = place.config.rad_home.join("keys/radicle");

    let output = confined(
        &sandbox,
        &place.shift,
        &format!(
            "test ! -e /proc/{outside} && ! cat /proc/*/root{key} 2>/dev/null \
             && ! umount {rad_home} 2>/dev/null \
             && unshare -Urm sh -c 'umount {rad_home} 2>/dev/null; test ! -e {quoted}' \
             && test ! -e {quoted}",
            outside = std::process::id(),
            key = key.display(),
            quoted = quote(&key),
            rad_home = quote(&place.config.rad_home),
        ),
    );

    assert_ran(&output);
}

#[test]
fn a_configured_craft_checkout_is_read_only_to_a_shift() {
    let place = place();
    let checkout = place.root.join("gazette-craft");
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join("charter.md"), b"# Charter\n").unwrap();
    let config = Config {
        craft: Some(checkout.clone()),
        ..place.config.clone()
    };
    let sandbox = Sandbox::new(&config, &place.shift, &place.shift).unwrap();

    let output = confined(
        &sandbox,
        &place.shift,
        &format!(
            "test -r {charter} && ! touch {git}/config 2>/dev/null \
             && ! sh -c 'echo planted >> {charter}' 2>/dev/null",
            charter = quote(&checkout.join("charter.md")),
            git = quote(&checkout.join(".git")),
        ),
    );

    assert_ran(&output);
    assert!(!checkout.join(".git/config").exists());
    assert_eq!(
        fs::read(checkout.join("charter.md")).unwrap(),
        b"# Charter\n"
    );
}

#[test]
fn a_hidden_path_that_holds_the_newsroom_is_refused() {
    let place = place();
    let config = Config {
        rad_home: place.root.clone(),
        ..place.config.clone()
    };
    let error = Sandbox::new(&config, &place.shift, &place.shift)
        .unwrap_err()
        .to_string();

    assert!(error.contains("must lie outside it"), "{error}");
}

#[test]
fn an_agent_started_outside_a_shift_needs_the_configuration() {
    let place = place();
    let output = place.root.join("interview");
    let error = Sandbox::for_agent(None, &output, &output.join("agent"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("give --config"), "{error}");

    let agent = output.join("agent");
    fs::create_dir_all(&agent).unwrap();
    for name in [agent_launch::LAUNCH, agent_launch::PROCESS] {
        fs::write(agent.join(name), b"{}").unwrap();
    }
    let sandbox = Sandbox::for_agent(Some(&place.config), &output, &agent)
        .unwrap()
        .expect("a configured agent is confined wherever it is started");
    let newsroom = &place.config.newsroom;
    let ran = confined(
        &sandbox,
        &agent,
        &format!(
            "touch {output}/answer && ! sh -c 'echo planted >> {craft}/config' 2>/dev/null \
             && test ! -e {key}",
            output = quote(&output),
            craft = quote(&newsroom.join("craft/.git")),
            key = quote(&place.config.rad_home.join("keys/radicle")),
        ),
    );
    assert_ran(&ran);
    assert!(output.join("answer").exists());
    assert!(!newsroom.join("craft/.git/config").exists());
}

#[test]
fn a_directory_that_holds_the_newsroom_is_not_writable_to_an_agent() {
    let place = place();
    let error = Sandbox::new(&place.config, &place.root, &place.root.join("agent-run"))
        .unwrap_err()
        .to_string();

    assert!(error.contains("which it must not write"), "{error}");
}

#[test]
fn the_probe_passes_where_bubblewrap_can_confine() {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    sandbox::probe(scratch.path()).unwrap();
}
