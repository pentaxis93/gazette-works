mod support;

use gazette::collect::Changes;
use gazette::observe::compare::Mode;
use gazette_fakes::harness::value;
use std::fs;
use std::path::Path;
use support::{FixtureCraft, World, stderr, succeeded};

#[test]
fn the_desk_exercise_runs_the_conference_on_the_prepared_budget() {
    let world = World::new();
    for (index, name) in ["contenders", "silent-forge"].into_iter().enumerate() {
        let out = world.root().join(name);
        let exercise = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../gazette/exercises/desk")
            .join(name)
            .canonicalize()
            .unwrap();
        let output = world.gazette(&[
            "exercise",
            "--exercise",
            exercise.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
            "--config",
            world.config_arg(),
        ]);
        succeeded(&output);
        assert!(
            fs::read_to_string(out.join("front-page.md"))
                .unwrap()
                .contains("\n## Front page\n")
        );
        let launches = world.launches();
        assert_eq!(launches.len(), index + 1);
        let launch = &launches[index];
        assert_eq!(launch["task"], "desk-conference-exercise");
        assert_eq!(launch["cwd"], out.to_str().unwrap());
        let prompt = launch["prompt"].as_str().unwrap();
        assert!(prompt.contains("# The reader"));
        assert!(prompt.contains(gazette::doctrine::READER.trim()));
        assert!(prompt.contains("# Skills"));
        for (_, _, skill) in gazette::doctrine::SKILLS
            .iter()
            .filter(|(role, _, _)| *role == gazette::roles::Role::Desk)
        {
            assert!(prompt.contains(skill.trim()));
        }
        let desk_shift = gazette::doctrine::SKILLS
            .iter()
            .find(|(role, name, _)| *role == gazette::roles::Role::Desk && *name == "shift")
            .unwrap()
            .2;
        assert!(prompt.contains(&format!("# Skills\n\n{}", desk_shift.trim())));
        assert!(prompt.contains("# Yesterday's memo\n\nNone.\n\n# Concrete paths"));
        // The exercise's filing states every rule the conference's acceptance
        // checks.
        for shape in ["front-page.md", "assignments/<slug>.md", "briefs/<slug>.md"] {
            assert!(prompt.contains(&format!("\n## {shape}\n")), "{prompt}");
        }
        for rule in [
            "The filename is a valid slug.",
            "Each slug is commissioned only once today.",
            "The edition has a story to lead.",
        ] {
            assert!(prompt.contains(&format!("\n- {rule}\n")), "{prompt}");
        }
        for file in ["budget", "snapshot"] {
            assert_eq!(
                Path::new(value(prompt, file).unwrap()),
                exercise.join(format!("{file}.md"))
            );
        }
        let changes_path = Path::new(value(prompt, "changes").unwrap());
        assert_eq!(changes_path, out.join("changes.json"));
        let changes: Changes = serde_json::from_slice(&fs::read(changes_path).unwrap()).unwrap();
        assert_eq!(changes.comparison.mode, Mode::InitialSurvey);
        assert!(changes.comparison.previous.is_none());
        assert!(changes.commits.is_empty());
        assert!(changes.statistics.is_none());
        let published_path = Path::new(value(prompt, "published stories").unwrap());
        assert_eq!(published_path, out.join("published.md"));
        assert_eq!(
            fs::read_to_string(published_path).unwrap(),
            "# What Gazette has published\n\nGazette has published nothing yet.\n"
        );
        assert_eq!(value(prompt, "delivered coverage"), None);
        assert!(!out.join("coverage.json").exists());

        // Every commissioned file reaches the reader beside the accepted front page.
        let handover = Path::new(value(prompt, "output directory").unwrap());
        for directory in ["assignments", "budget-stories", "briefs"] {
            let copies = out.join(directory);
            assert!(copies.is_dir());
            let entries: Vec<_> = fs::read_dir(handover.join(directory))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert!(!entries.is_empty());
            assert_eq!(fs::read_dir(&copies).unwrap().count(), entries.len());
            for entry in entries {
                assert_eq!(
                    fs::read(copies.join(entry.file_name())).unwrap(),
                    fs::read(entry.path()).unwrap()
                );
            }
        }
        assert_eq!(
            fs::read(out.join("front-page.md")).unwrap(),
            fs::read(handover.join("front-page.md")).unwrap()
        );
    }
}

#[test]
fn the_desk_exercise_refuses_a_failed_or_invalid_handover() {
    let world = World::new();
    let exercise =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk/contenders");
    for (mode, problem) in [
        ("crash", "exited with status 7"),
        ("missing", "front-page.md is missing"),
        ("no-stories", "the edition needs a story to lead"),
        ("bad-slug", "assignments/Bad Slug.md: slug"),
    ] {
        world.plan(serde_json::json!({"desk-conference": mode}));
        let out = world.root().join(mode);
        let output = world.gazette(&[
            "exercise",
            "--exercise",
            exercise.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
            "--config",
            world.config_arg(),
        ]);
        assert!(!output.status.success(), "{mode} succeeded");
        assert!(
            stderr(&output).contains(problem),
            "{mode}: {}",
            stderr(&output)
        );
        for name in ["front-page.md", "assignments", "budget-stories", "briefs"] {
            assert!(!out.join(name).exists(), "{mode} exposed {name}");
        }
    }
}

#[test]
fn the_desk_exercise_requires_the_budget_and_snapshot_before_launching() {
    let world = World::new();
    let exercise = world.root().join("prepared");
    fs::create_dir(&exercise).unwrap();
    for missing in ["budget.md", "snapshot.md"] {
        let out = world.root().join(missing);
        let output = world.gazette(&[
            "exercise",
            "--exercise",
            exercise.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
            "--config",
            world.config_arg(),
        ]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(&format!("{missing} is missing")));
        assert!(world.launches().is_empty());
        fs::write(exercise.join(missing), "Prepared hypothetical material.\n").unwrap();
    }
}

#[test]
fn the_exercises_parent_directory_is_not_an_exercise() {
    let world = World::new();
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/desk");
    let out = world.root().join("parent");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        parent.to_str().unwrap(),
        "--output",
        out.to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("budget.md is missing"));
    assert!(world.launches().is_empty());
}

#[test]
fn outside_a_shift_the_exercise_needs_the_configuration_its_confinement_hides() {
    let world = World::new();
    let exercise = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../gazette/exercises/desk/contenders")
        .canonicalize()
        .unwrap();
    let out = world.root().join("unconfined");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        exercise.to_str().unwrap(),
        "--output",
        out.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("give --config"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn with_a_craft_checkout_the_exercise_runs_a_desk_exercise_it_names() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    let out = world.root().join("contenders");
    succeeded(&world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
        "--output",
        out.to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]));
    let prompt = world.prompt("desk-conference-exercise");
    assert!(
        prompt.starts_with(&format!(
            "# Charter\n\n{}\n\n# The reader\n\n{}\n\n# Skills\n\n# The desk's fixture shift",
            checkout.file("charter.md").trim(),
            checkout.file("reader.md").trim()
        )),
        "{prompt}"
    );
    for file in ["budget", "snapshot"] {
        let path = Path::new(value(&prompt, file).unwrap());
        assert_eq!(path, out.join(format!("exercise/{file}.md")));
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            checkout.file(&format!("exercises/desk/contenders/{file}.md"))
        );
    }
    assert!(out.join("front-page.md").exists());

    let missing = world.gazette(&[
        "exercise",
        "--exercise",
        "absent",
        "--output",
        world.root().join("absent").to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]);
    assert!(!missing.status.success());
    assert!(
        stderr(&missing).contains("the craft has no desk exercise absent"),
        "{}",
        stderr(&missing)
    );
    assert_eq!(world.launches().len(), 1);
}
