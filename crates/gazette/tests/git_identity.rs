use gazette::git::{git, git_with};
use gazette_fakes::seed::{RID, Seed};
use std::ffi::OsStr;
use std::process::Command;

/// Runs `test` alone in a child process that carries a foreign identity and
/// no global or system git configuration; true only inside that child.
fn in_foreign_environment(test: &str) -> bool {
    if std::env::var("GAZETTE_IDENTITY_TEST").as_deref() == Ok(test) {
        return true;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("GAZETTE_IDENTITY_TEST", test)
        .env("GIT_AUTHOR_NAME", "Foreign Author")
        .env("GIT_AUTHOR_EMAIL", "author@example.invalid")
        .env("GIT_COMMITTER_NAME", "Foreign Committer")
        .env("GIT_COMMITTER_EMAIL", "committer@example.invalid")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("running 1 test\n"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

#[test]
fn gazette_commits_use_gazettes_identity_under_a_foreign_environment() {
    if !in_foreign_environment("gazette_commits_use_gazettes_identity_under_a_foreign_environment")
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]).unwrap();
    git(
        dir.path(),
        &["commit", "-q", "--allow-empty", "-m", "Founding craft"],
    )
    .unwrap();
    let identity = git(dir.path(), &["show", "-s", "--format=%an%n%ae%n%cn%n%ce"]).unwrap();
    assert_eq!(
        String::from_utf8(identity).unwrap(),
        "Gazette\ngazette@weforge.build\nGazette\ngazette@weforge.build\n"
    );
}

#[test]
fn git_with_applies_the_callers_environment_after_its_identity() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]).unwrap();
    git_with(
        dir.path(),
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "Record a contribution",
        ],
        &[
            ("GIT_AUTHOR_NAME", OsStr::new("Contributor")),
            (
                "GIT_AUTHOR_EMAIL",
                OsStr::new("contributor@example.invalid"),
            ),
            ("GIT_AUTHOR_DATE", OsStr::new("2026-10-22T00:00:00Z")),
            ("GIT_COMMITTER_NAME", OsStr::new("Editor")),
            ("GIT_COMMITTER_EMAIL", OsStr::new("editor@example.invalid")),
            ("GIT_COMMITTER_DATE", OsStr::new("2026-10-22T01:00:00Z")),
        ],
        None,
    )
    .unwrap();
    let identity = git(
        dir.path(),
        &["show", "-s", "--format=%an%n%ae%n%at%n%cn%n%ce%n%ct"],
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(identity).unwrap(),
        "Contributor\ncontributor@example.invalid\n1792627200\n\
         Editor\neditor@example.invalid\n1792630800\n"
    );
}

#[test]
fn seed_commits_use_the_fixture_identity_under_a_foreign_environment() {
    if !in_foreign_environment("seed_commits_use_the_fixture_identity_under_a_foreign_environment")
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let seed = Seed::start(dir.path().join("seed"));
    let first = seed.publish_repository(RID);
    let second = seed.commit(RID);
    let bare = dir.path().join("seed").join(format!("{RID}.git"));
    for head in [first, second] {
        let identity = git(&bare, &["show", "-s", "--format=%an%n%ae%n%cn%n%ce", &head]).unwrap();
        assert_eq!(
            String::from_utf8(identity).unwrap(),
            "Fixture\nfixture@example.invalid\nFixture\nfixture@example.invalid\n"
        );
    }
}
