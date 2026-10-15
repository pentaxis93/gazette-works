mod support;

use gazette_fakes::harness::value;
use std::fs;
use std::os::unix::fs::symlink;
use support::{GAZETTE, World, stderr, succeeded};

fn interview(world: &World, repository: &str, name: &str, extra: &[&str]) -> std::process::Output {
    if !world.newsroom.exists() {
        drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    }
    let questions = world.root().join("q.md");
    fs::write(&questions, "What is this?\n").unwrap();
    let output = world.root().join(name);
    let newsroom = world.newsroom_str();
    let mut args = vec![
        "interview",
        "--newsroom",
        &newsroom,
        "--repository",
        repository,
        "--questions",
        questions.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    world.gazette(&args)
}

#[test]
fn an_interview_clones_the_subject_and_keeps_the_transcript() {
    let world = World::new();
    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    let out = world.root().join("interview");
    succeeded(&interview(&world, &bare, "interview", &[]));
    let transcript = fs::read_to_string(out.join("transcript.md")).unwrap();
    assert!(
        transcript.starts_with(&format!("Examined: {bare} at revision ")),
        "{transcript}"
    );
    assert!(transcript.contains("README.md"));
    assert_eq!(
        fs::read_to_string(out.join("checkout/README.md")).unwrap(),
        "A backup tool.\n"
    );
    let launches = world.launches();
    let launch = launches.last().unwrap();
    assert_eq!(launch["task"], "interview");
    let prompt = launch["prompt"].as_str().unwrap();
    assert!(prompt.starts_with("# Interview brief\n\n"));
    assert!(prompt.contains("# Questions\n\nWhat is this?"));
    assert!(!prompt.contains("# Charter"));
    assert!(value(prompt, "checkout").unwrap().ends_with("/checkout"));
    assert_eq!(launch["cwd"], out.join("agent").to_string_lossy().as_ref());
    assert_eq!(
        fs::read(out.join("questions.md")).unwrap(),
        b"What is this?\n"
    );
    assert_eq!(
        value(prompt, "questions").unwrap(),
        out.join("questions.md").to_str().unwrap()
    );
    assert_eq!(
        value(prompt, "examined").unwrap(),
        transcript
            .lines()
            .next()
            .unwrap()
            .strip_prefix("Examined: ")
            .unwrap()
    );
    assert!(out.join(".gazette-interview").is_file());
    assert!(out.join("agent").join(agent_launch::EXIT).is_file());
    assert!(out.join("agent").join(agent_launch::STDOUT).is_file());
}

#[test]
fn a_directory_subject_is_copied_and_a_missing_revision_fails_plainly() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "captured\n").unwrap();
    succeeded(&interview(&world, subject.to_str().unwrap(), "copy", &[]));
    let out = world.root().join("copy");
    let transcript = fs::read_to_string(out.join("transcript.md")).unwrap();
    let prefix = format!("Examined: {} copied at ", subject.display());
    let timestamp = transcript
        .lines()
        .next()
        .unwrap()
        .strip_prefix(&prefix)
        .unwrap();
    time::OffsetDateTime::parse(timestamp, &time::format_description::well_known::Rfc3339).unwrap();
    let prompt = world.prompt("interview");
    assert_eq!(
        value(&prompt, "examined").unwrap(),
        transcript
            .lines()
            .next()
            .unwrap()
            .strip_prefix("Examined: ")
            .unwrap()
    );
    assert!(transcript.contains("notes.txt"));
    assert_eq!(
        fs::read_to_string(out.join("checkout/notes.txt")).unwrap(),
        "captured\n"
    );
    fs::write(out.join("checkout/notes.txt"), "changed copy\n").unwrap();
    assert_eq!(
        fs::read_to_string(subject.join("notes.txt")).unwrap(),
        "captured\n"
    );
    assert_eq!(fs::read_dir(&subject).unwrap().count(), 1);

    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    let output = interview(&world, &bare, "missing-revision", &["--revision", "absent"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("revision absent"),
        "{}",
        stderr(&output)
    );
    assert!(!world.root().join("missing-revision/transcript.md").exists());
    assert_eq!(world.launches().len(), 1);
}

#[test]
fn an_interview_directory_that_cannot_be_copied_fails_without_a_transcript() {
    let world = World::new();
    let subject = world.root().join("unreadable");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "captured\n").unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(subject.join("pipe"))
            .status()
            .unwrap()
            .success()
    );
    let output = interview(&world, subject.to_str().unwrap(), "copy", &[]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot copy"),
        "{}",
        stderr(&output)
    );
    assert!(!world.root().join("copy/transcript.md").exists());
    assert!(world.launches().is_empty());
}

#[test]
fn an_interview_refuses_a_symlink_out_of_the_subject() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(world.root().join("outside.txt"), "outside\n").unwrap();
    symlink("../outside.txt", subject.join("escape")).unwrap();
    let output = interview(&world, subject.to_str().unwrap(), "copy", &[]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("symlink"), "{}", stderr(&output));
    assert!(!world.root().join("copy/transcript.md").exists());
    assert!(world.launches().is_empty());
}

#[test]
fn the_observer_and_the_reporter_receive_the_interview_command() {
    let world = World::new();
    succeeded(&world.day("2026-10-15"));
    let prompt = world.prompt("observer-1");
    let command = value(&prompt, "interview command").unwrap();
    assert!(command.starts_with(&format!("{GAZETTE} interview --newsroom ")));
    assert_eq!(
        value(
            &world.prompt("reporter-client-arrives-1"),
            "interview command"
        ),
        Some(command)
    );
}

#[test]
fn an_interview_agent_failure_or_missing_answer_leaves_no_transcript() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "captured\n").unwrap();
    for (mode, problem) in [
        ("crash", "the interview agent exited with status 7"),
        ("missing", "closing message"),
    ] {
        world.plan(serde_json::json!({"interview": mode}));
        let output = interview(&world, subject.to_str().unwrap(), mode, &[]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(problem), "{}", stderr(&output));
        assert!(!world.root().join(mode).join("transcript.md").exists());
    }
}

#[test]
fn an_interview_keeps_internal_symlinks_inside_the_copy() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir_all(subject.join("nested")).unwrap();
    fs::write(subject.join("nested/notes.txt"), "captured\n").unwrap();
    symlink(subject.join("nested/notes.txt"), subject.join("link.txt")).unwrap();
    succeeded(&interview(&world, subject.to_str().unwrap(), "copy", &[]));
    let link = world.root().join("copy/checkout/link.txt");
    assert_eq!(fs::read_to_string(&link).unwrap(), "captured\n");
    fs::write(link, "changed copy\n").unwrap();
    assert_eq!(
        fs::read_to_string(subject.join("nested/notes.txt")).unwrap(),
        "captured\n"
    );
}

#[test]
fn an_interview_refuses_output_inside_the_subject() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    let output = interview(&world, subject.to_str().unwrap(), "artifact/interview", &[]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("outside the subject"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read_dir(&subject).unwrap().count(), 0);
}

#[test]
fn an_interview_resolves_a_subject_relative_to_a_locked_newsroom() {
    let world = World::new();
    let _newsroom = gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap();
    fs::create_dir(world.newsroom.join("subject")).unwrap();
    fs::write(world.newsroom.join("subject/README.md"), "A tool.\n").unwrap();
    succeeded(&interview(&world, "subject", "copy", &[]));
    assert_eq!(
        fs::read(world.root().join("copy/checkout/README.md")).unwrap(),
        b"A tool.\n"
    );
}

#[test]
fn an_interview_refuses_a_directory_that_is_not_a_newsroom() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    let output = interview(&world, subject.to_str().unwrap(), "copy", &[]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("newsroom"), "{}", stderr(&output));
    assert!(world.launches().is_empty());
}

#[test]
fn an_interview_refuses_a_revision_for_a_directory_subject() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    let output = interview(
        &world,
        subject.to_str().unwrap(),
        "copy",
        &["--revision", "HEAD"],
    );
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("--revision requires a bare repository"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn an_interview_keeps_a_dangling_internal_symlink_as_written() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir_all(subject.join("nested")).unwrap();
    symlink("../missing.txt", subject.join("nested/link")).unwrap();
    succeeded(&interview(&world, subject.to_str().unwrap(), "copy", &[]));
    assert_eq!(
        fs::read_link(world.root().join("copy/checkout/nested/link")).unwrap(),
        std::path::Path::new("../missing.txt")
    );
}

#[test]
fn an_interview_refuses_a_dangling_symlink_outside_the_subject() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    symlink("../missing.txt", subject.join("link")).unwrap();
    let output = interview(&world, subject.to_str().unwrap(), "copy", &[]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("outside the subject"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn questions_already_beside_the_transcript_are_preserved() {
    let world = World::new();
    let _newsroom = gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    let out = world.root().join("copy");
    fs::create_dir(&out).unwrap();
    let questions = out.join("questions.md");
    fs::write(&questions, "  What is this?\n\n").unwrap();
    succeeded(&world.gazette(&[
        "interview",
        "--newsroom",
        &world.newsroom_str(),
        "--repository",
        subject.to_str().unwrap(),
        "--questions",
        questions.to_str().unwrap(),
        "--output",
        out.to_str().unwrap(),
    ]));
    assert_eq!(fs::read(questions).unwrap(), b"  What is this?\n\n");
}
