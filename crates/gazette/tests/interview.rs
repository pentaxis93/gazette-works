mod support;

use gazette::sandbox::Sandbox;
use gazette_fakes::harness::value;
use std::fs;
use std::os::unix::fs::symlink;
use support::{FixtureCraft, GAZETTE, World, craft, stderr, succeeded};

fn interview(world: &World, repository: &str, name: &str, extra: &[&str]) -> std::process::Output {
    interview_with(world, repository, name, "1. What is this?\n", extra)
}

fn interview_with(
    world: &World,
    repository: &str,
    name: &str,
    text: &str,
    extra: &[&str],
) -> std::process::Output {
    if !world.newsroom.exists() {
        drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    }
    let questions = world.root().join("q.md");
    fs::write(&questions, text).unwrap();
    let output = world.root().join(name);
    let newsroom = world.newsroom_str();
    let mut args = vec![
        "interview",
        "--asked-by",
        "reporter",
        "--newsroom",
        &newsroom,
        "--repository",
        repository,
        "--questions",
        questions.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--config",
        world.config_arg(),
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
    assert!(prompt.contains("# Questions\n\n1. What is this?"));
    assert!(!prompt.contains("# Charter"));
    assert!(value(prompt, "checkout").unwrap().ends_with("/checkout"));
    assert_eq!(launch["cwd"], out.join("agent").to_string_lossy().as_ref());
    assert_eq!(
        fs::read(out.join("questions.md")).unwrap(),
        b"1. What is this?\n"
    );
    assert_eq!(
        value(prompt, "questions").unwrap(),
        out.join("questions.md").to_str().unwrap()
    );
    let examined = value(prompt, "examined").unwrap();
    assert!(examined.starts_with(&format!("{bare} at revision ")));
    assert!(out.join(".gazette-interview").is_file());
    assert!(out.join("agent").join(agent_launch::EXIT).is_file());
    assert!(out.join("agent").join(agent_launch::STDOUT).is_file());
}

#[test]
fn an_interview_keeps_only_the_requested_revision_of_a_bare_subject() {
    let world = World::new();
    let bare = world.bare_repository("subject", &[("README.md", "The first version.\n")]);
    let source = std::path::Path::new(&bare);
    let git = gazette::git::git;
    let work = world.root().join("subject-work");
    fs::write(work.join("README.md"), "The requested version.\n").unwrap();
    git(&work, &["commit", "-qam", "Revise the subject"]).unwrap();
    let revision = String::from_utf8(git(&work, &["rev-parse", "HEAD"]).unwrap()).unwrap();
    let revision = revision.trim();
    fs::write(work.join("README.md"), "The next version.\n").unwrap();
    git(&work, &["commit", "-qam", "Revise the subject again"]).unwrap();
    git(&work, &["push", "-q", "origin", "main"]).unwrap();
    let newer = String::from_utf8(git(source, &["rev-parse", "HEAD"]).unwrap()).unwrap();

    succeeded(&interview(
        &world,
        &bare,
        "interview",
        &["--revision", revision],
    ));

    let checkout = world.root().join("interview/checkout");
    assert_eq!(
        fs::read_to_string(checkout.join("README.md")).unwrap(),
        "The requested version.\n"
    );
    assert_eq!(
        git(&checkout, &["rev-list", "--count", "HEAD"]).unwrap(),
        b"1\n"
    );
    assert!(git(&checkout, &["cat-file", "-e", newer.trim()]).is_err());
    fs::rename(source, world.root().join("unavailable.git")).unwrap();
    git(&checkout, &["fsck", "--full"]).unwrap();
    assert_eq!(
        git(&checkout, &["rev-parse", "HEAD"]).unwrap(),
        format!("{revision}\n").as_bytes()
    );
}

#[test]
fn an_interview_without_a_configuration_or_brief_is_refused_before_copying() {
    let world = World::new();
    drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    let questions = world.root().join("q.md");
    fs::write(&questions, "1. What is this?\n").unwrap();
    let out = world.root().join("interview");
    let output = world.gazette(&[
        "interview",
        "--asked-by",
        "reporter",
        "--newsroom",
        &world.newsroom_str(),
        "--repository",
        &bare,
        "--questions",
        questions.to_str().unwrap(),
        "--output",
        out.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output)
            .contains("the interview reads its brief from the craft; give --config or --brief"),
        "{}",
        stderr(&output)
    );
    assert!(!out.join("checkout").exists());
    assert!(world.launches().is_empty());
}

#[test]
fn an_interview_configured_with_a_craft_checkout_reads_its_brief_from_it() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    succeeded(&interview(&world, &bare, "interview", &[]));
    let prompt = world.prompt("interview");
    assert!(
        prompt.starts_with(&format!(
            "# Interview brief\n\n{}\n\n# Questions",
            checkout.file("interview.md").trim()
        )),
        "{prompt}"
    );
}

#[test]
fn an_interview_started_in_a_configured_shift_reads_the_checkouts_brief() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    let revised = "Answer as the revised fixture brief asks: name each file you opened.\n";
    checkout.commit("interview.md", revised, "Revise the interview brief");
    world.with_craft(&checkout);
    succeeded(&world.day("2026-10-15"));
    let command = value(&world.prompt("observer-1"), "interview command")
        .unwrap()
        .to_string();
    assert!(!command.contains("--config"), "{command}");

    // The observer runs the command it was handed inside its shift's
    // confinement, as a role does.
    let shift = world.root().join("shift");
    fs::create_dir(&shift).unwrap();
    for name in [agent_launch::LAUNCH, agent_launch::PROCESS] {
        fs::write(shift.join(name), b"{}").unwrap();
    }
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "captured\n").unwrap();
    fs::write(shift.join("q.md"), "1. What is this?\n").unwrap();
    let script = format!(
        "{command} --repository '{}' --questions '{}' --output '{}'",
        subject.display(),
        shift.join("q.md").display(),
        shift.join("interview").display(),
    );
    let sandbox = Sandbox::new(&world.config(), &shift, &shift, Vec::new()).unwrap();
    let argv = sandbox.wrap(vec!["/bin/sh".into(), "-c".into(), script.into()], &shift);
    succeeded(
        &world
            .program(&argv[0])
            .args(&argv[1..])
            .output()
            .expect("the confinement runs"),
    );
    let prompt = world.prompt("interview");
    assert!(
        prompt.starts_with(&format!(
            "# Interview brief\n\n{}\n\n# Questions",
            revised.trim()
        )),
        "{prompt}"
    );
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
    let prompt = world.prompt("interview");
    let prefix = format!("{} copied at ", subject.display());
    let timestamp = value(&prompt, "examined")
        .unwrap()
        .strip_prefix(&prefix)
        .unwrap();
    time::OffsetDateTime::parse(timestamp, &time::format_description::well_known::Rfc3339).unwrap();
    assert!(!out.join("interview.json").exists());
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
    let brief = world.newsroom.join("days/2026-10-15/interview-brief.md");
    assert!(command.starts_with(&format!("{GAZETTE} interview --newsroom ")));
    assert!(
        command.ends_with(&format!("--asked-by observer --brief {}", brief.display())),
        "{command}"
    );
    assert_eq!(fs::read_to_string(&brief).unwrap(), craft::INTERVIEW);
    let reporter = world.prompt("reporter-client-arrives-1");
    assert!(
        value(&reporter, "interview command")
            .unwrap()
            .ends_with(&format!("--asked-by reporter --brief {}", brief.display()))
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
    fs::write(&questions, "1. What is this?\n\n").unwrap();
    succeeded(&world.gazette(&[
        "interview",
        "--asked-by",
        "reporter",
        "--newsroom",
        &world.newsroom_str(),
        "--repository",
        subject.to_str().unwrap(),
        "--questions",
        questions.to_str().unwrap(),
        "--output",
        out.to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]));
    assert_eq!(fs::read(questions).unwrap(), b"1. What is this?\n\n");
}

#[test]
fn an_interview_resolves_each_link_through_the_links_it_passes() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir_all(subject.join("a/b/c")).unwrap();
    fs::write(world.root().join("outside.txt"), "outside\n").unwrap();
    symlink("../../..", subject.join("a/b/c/k")).unwrap();
    symlink("a/b/c/k/../outside.txt", subject.join("escape")).unwrap();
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
fn an_interview_keeps_a_link_that_reaches_inside_through_a_symlinked_parent() {
    let world = World::new();
    let real = world.root().join("var-home-real");
    fs::create_dir_all(real.join("artifact/nested")).unwrap();
    let home = world.root().join("home-link");
    symlink("var-home-real", &home).unwrap();
    fs::write(real.join("artifact/nested/notes.txt"), "captured\n").unwrap();
    symlink(
        home.join("artifact/nested/notes.txt"),
        real.join("artifact/link.txt"),
    )
    .unwrap();
    symlink("k/notes.txt", real.join("artifact/relative.txt")).unwrap();
    symlink("nested", real.join("artifact/k")).unwrap();
    succeeded(&interview(
        &world,
        home.join("artifact").to_str().unwrap(),
        "copy",
        &[],
    ));
    let checkout = world.root().join("copy/checkout");
    for name in ["link.txt", "relative.txt"] {
        assert_eq!(
            fs::read_to_string(checkout.join(name)).unwrap(),
            "captured\n",
            "{name}"
        );
        let target = fs::canonicalize(checkout.join(name)).unwrap();
        assert!(
            target.starts_with(fs::canonicalize(&checkout).unwrap()),
            "{name}: {}",
            target.display()
        );
    }
    assert_eq!(
        fs::read_link(checkout.join("relative.txt")).unwrap(),
        std::path::Path::new("k/notes.txt")
    );
}

#[test]
fn an_interview_refuses_a_bare_subject_whose_committed_link_leaves_the_checkout() {
    let world = World::new();
    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    let work = world.root().join("subject-work");
    symlink("../../outside.txt", work.join("escape")).unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.org",
            ])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&work)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", stderr(&output));
    };
    git(&["add", "escape"]);
    git(&["commit", "-q", "-m", "Link outside"]);
    git(&["push", "-q", "origin", "main"]);
    let output = interview(&world, &bare, "linked", &[]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("outside the subject"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn an_interview_writes_its_files_beside_links_without_writing_through_them() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "captured\n").unwrap();
    for linked in ["symlink", "hard-link"] {
        let out = world.root().join(linked);
        fs::create_dir(&out).unwrap();
        let questions = world.root().join("q.md");
        let victim = world.root().join(format!("{linked}-victim.md"));
        fs::write(&victim, "Keep me.\n").unwrap();
        if linked == "symlink" {
            symlink(&questions, out.join("questions.md")).unwrap();
            symlink(&victim, out.join("transcript.md")).unwrap();
        } else {
            fs::write(&questions, "1. What is this?\n").unwrap();
            fs::hard_link(&questions, out.join("questions.md")).unwrap();
            fs::hard_link(&victim, out.join("transcript.md")).unwrap();
        }
        succeeded(&interview(&world, subject.to_str().unwrap(), linked, &[]));
        assert_eq!(
            fs::read(&questions).unwrap(),
            b"1. What is this?\n",
            "{linked}"
        );
        assert_eq!(
            fs::read(out.join("questions.md")).unwrap(),
            b"1. What is this?\n",
            "{linked}"
        );
        assert_eq!(fs::read(&victim).unwrap(), b"Keep me.\n", "{linked}");
        for name in ["questions.md", "transcript.md"] {
            assert!(
                fs::symlink_metadata(out.join(name)).unwrap().is_file(),
                "{linked}: {name}"
            );
        }
        assert!(
            fs::read_to_string(out.join("transcript.md"))
                .unwrap()
                .contains("notes.txt"),
            "{linked}"
        );
    }
}

#[test]
fn an_interview_of_a_mirror_at_a_revision_is_labelled() {
    let world = World::new();
    let subject = world.mirror_repository("rad:zFixture", &[("README.md", "readme")]);
    let output = interview_with(
        &world,
        &subject,
        "fixture",
        "1. What is it?\n2. Who is it for?\n   It runs on.\nNot a question.\n",
        &[],
    );
    succeeded(&output);
    let directory = world.root().join("fixture");
    let label: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("interview.json")).unwrap()).unwrap();
    assert_eq!(label["kind"], "agent interview, in writing");
    assert_eq!(label["asked_by"], "reporter");
    assert_eq!(label["repository"], "rad:zFixture");
    assert_eq!(label["questions"], 2);
    assert_eq!(label["harness"], "codex");
    assert_eq!(
        label["model"],
        gazette::bindings::Bindings::compiled()
            .unwrap()
            .interview()
            .model
    );
    let revision = std::process::Command::new("git")
        .arg("-C")
        .arg(directory.join("checkout"))
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(revision.status.success());
    assert_eq!(
        label["revision"],
        String::from_utf8(revision.stdout).unwrap().trim()
    );
    assert_eq!(
        label["date"],
        time::OffsetDateTime::now_utc().date().to_string()
    );
    let transcript = fs::read_to_string(directory.join("transcript.md")).unwrap();
    assert!(!transcript.starts_with("Examined:"), "{transcript}");
}

#[test]
fn a_directory_interview_has_no_label_and_unnumbered_questions_are_refused() {
    let world = World::new();
    let bare = world.bare_repository("subject", &[("README.md", "A backup tool.\n")]);
    succeeded(&interview(&world, &bare, "outside", &[]));
    assert!(!world.root().join("outside/interview.json").exists());
    let refused = interview_with(&world, &bare, "unnumbered", "What is it?\n", &[]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(stderr(&refused).contains(
        "the questions file numbers no question; begin each at the margin with its number and a full stop, as in 1. What is it?"));
    assert!(!world.root().join("unnumbered/transcript.md").exists());
    assert!(!world.root().join("unnumbered/checkout").exists());
    assert_eq!(world.launches().len(), 1);
}

#[test]
fn question_numbers_start_at_the_margin_and_use_ascii_digits() {
    assert_eq!(
        gazette::interview::count_questions(
            "1. First\n12.Second\n0. Third\n 3. Indented\n４. Unicode\n4) Other\n. None\n5 text\n123.\n"
        ),
        4
    );
    assert_eq!(gazette::interview::count_questions(""), 0);
}

#[test]
fn only_bare_radicle_repositories_directly_in_the_mirrors_are_labelled() {
    let world = World::new();
    let unnamed = world.mirror_repository("subject", &[("README.md", "readme")]);
    succeeded(&interview(&world, &unnamed, "unnamed", &[]));
    assert!(!world.root().join("unnamed/interview.json").exists());
    let directory = world.newsroom.join("sources/rad:zDirectory");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("README.md"), "readme").unwrap();
    succeeded(&interview(
        &world,
        directory.to_str().unwrap(),
        "directory",
        &[],
    ));
    assert!(!world.root().join("directory/interview.json").exists());
    let bare = world.bare_repository("outside", &[("README.md", "readme")]);
    let linked = world.newsroom.join("sources/rad:zLinked");
    symlink(bare, &linked).unwrap();
    succeeded(&interview(&world, linked.to_str().unwrap(), "linked", &[]));
    assert!(!world.root().join("linked/interview.json").exists());
}

#[test]
fn reusing_an_output_clears_its_label_without_changing_link_targets() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    fs::write(subject.join("notes.txt"), "Research notes.\n").unwrap();
    let previous_label = br#"{"kind":"agent interview, in writing","date":"2026-10-25","asked_by":"reporter","repository":"rad:zFixture","revision":"abc","harness":"codex","model":"gpt-6-astra","questions":2}"#;
    for kind in ["file", "symlink", "hard-link"] {
        let name = format!("interviews/{kind}");
        let output = world.root().join(&name);
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join(".gazette-interview"), "gazette.interview/1\n").unwrap();
        fs::write(
            output.join("questions.md"),
            "1. Earlier question.\n2. Another question.\n",
        )
        .unwrap();
        fs::write(output.join("transcript.md"), "Earlier answer.\n").unwrap();
        let label = output.join("interview.json");
        let target = world.root().join(format!("{kind}-label.json"));
        if kind == "file" {
            fs::write(&label, previous_label).unwrap();
        } else {
            fs::write(&target, previous_label).unwrap();
            if kind == "symlink" {
                symlink(&target, &label).unwrap();
            } else {
                fs::hard_link(&target, &label).unwrap();
            }
        }
        succeeded(&interview(&world, subject.to_str().unwrap(), &name, &[]));
        assert_eq!(
            fs::symlink_metadata(&label).unwrap_err().kind(),
            std::io::ErrorKind::NotFound,
            "{kind}"
        );
        assert_eq!(
            fs::read(output.join("questions.md")).unwrap(),
            b"1. What is this?\n"
        );
        assert!(
            fs::read_to_string(output.join("transcript.md"))
                .unwrap()
                .contains("notes.txt")
        );
        if kind != "file" {
            assert_eq!(fs::read(&target).unwrap(), previous_label, "{kind}");
        }
    }
}

#[test]
fn a_label_that_cannot_be_removed_refuses_reuse_before_replacing_content() {
    let world = World::new();
    let subject = world.root().join("artifact");
    fs::create_dir(&subject).unwrap();
    let output = world.root().join("interviews/notes");
    let label = output.join("interview.json");
    fs::create_dir_all(&label).unwrap();
    fs::write(label.join("keep.txt"), "Keep me.\n").unwrap();
    fs::write(output.join("questions.md"), "1. Earlier question.\n").unwrap();
    fs::write(output.join("transcript.md"), "Earlier answer.\n").unwrap();
    let refused = interview(&world, subject.to_str().unwrap(), "interviews/notes", &[]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        stderr(&refused).contains("cannot remove the interview label"),
        "{}",
        stderr(&refused)
    );
    assert_eq!(
        fs::read(output.join("questions.md")).unwrap(),
        b"1. Earlier question.\n"
    );
    assert_eq!(
        fs::read(output.join("transcript.md")).unwrap(),
        b"Earlier answer.\n"
    );
    assert_eq!(fs::read(label.join("keep.txt")).unwrap(), b"Keep me.\n");
    assert!(!output.join("checkout").exists());
    assert!(world.launches().is_empty());
}
