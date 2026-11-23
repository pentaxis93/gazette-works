mod support;

use gazette::collect::Changes;
use gazette::observe::compare::Mode;
use gazette::roles::Role;
use gazette_fakes::harness::value;
use std::fs;
use std::path::Path;
use support::craft::{self, shift_body, technique_body};
use support::{FixtureCraft, World, stderr, succeeded};

#[test]
fn the_desk_exercise_runs_the_conference_on_the_prepared_budget() {
    let world = World::new();
    let out = world.root().join("contenders");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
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
    assert_eq!(launches.len(), 1);
    let launch = &launches[0];
    assert_eq!(launch["task"], "desk-conference-exercise");
    assert_eq!(launch["cwd"], out.to_str().unwrap());
    let prompt = launch["prompt"].as_str().unwrap();
    assert!(prompt.contains("# The reader"));
    assert!(prompt.contains(craft::CHARTER.trim()));
    assert!(prompt.contains(craft::READER.trim()));
    assert!(prompt.contains("# Skills"));
    let desk_shift = shift_body(Role::Desk);
    let desk_technique = technique_body(Role::Desk);
    assert!(prompt.contains(&format!("# Skills\n\n{desk_shift}\n\n{desk_technique}")));
    assert!(prompt.contains("# Yesterday's memo\n\nNone.\n\n# Concrete paths"));
    // The exercise's filing states every rule the conference's acceptance
    // checks.
    for shape in [
        "front-page.md",
        "assignments/<slug>.md",
        "long-view/<slug>.md",
        "briefs/<slug>.md",
    ] {
        assert!(prompt.contains(&format!("\n## {shape}\n")), "{prompt}");
    }
    for rule in [
        "The filename is a valid slug.",
        "Each slug is commissioned only once today.",
        "The edition has a story to lead.",
        "The edition has a long view: long-view/ holds its commission.",
    ] {
        assert!(prompt.contains(&format!("\n- {rule}\n")), "{prompt}");
    }
    for file in ["budget", "snapshot"] {
        assert_eq!(
            Path::new(value(prompt, file).unwrap()),
            out.join(format!("exercise/{file}.md"))
        );
        assert_eq!(
            fs::read_to_string(out.join(format!("exercise/{file}.md"))).unwrap(),
            world
                .craft
                .file(&format!("exercises/desk/contenders/{file}.md"))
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

#[test]
fn the_desk_exercise_refuses_a_failed_or_invalid_handover() {
    let world = World::new();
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
            "contenders",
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
fn a_desk_exercise_that_commissions_no_long_view_is_refused_with_the_rule() {
    let world = World::new();
    world.plan(serde_json::json!({"desk-conference": "no-long-view"}));
    let out = world.root().join("no-long-view");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
        "--output",
        out.to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("the edition needs a long view; commission it in long-view/"),
        "{}",
        stderr(&output)
    );
    for name in ["front-page.md", "assignments", "long-view", "briefs"] {
        assert!(!out.join(name).exists(), "the refusal exposed {name}");
    }
    // The desk read the rule before it filed.
    assert!(
        world
            .prompt("desk-conference-exercise")
            .contains("\n- The edition has a long view: long-view/ holds its commission.\n")
    );
}

#[test]
fn an_exercise_name_the_craft_does_not_hold_is_refused_by_its_directory() {
    let world = World::new();
    let exercise = |name: &str| {
        world.gazette(&[
            "exercise",
            "--exercise",
            name,
            "--output",
            world.root().join("refused").to_str().unwrap(),
            "--config",
            world.config_arg(),
        ])
    };
    for name in ["absent", "../desk"] {
        let output = exercise(name);
        assert!(!output.status.success(), "{name}");
        assert!(
            stderr(&output).contains(&format!(
                "the craft has no desk exercise {name}; name one of exercises/desk/ in {}",
                world.craft.path.display()
            )),
            "{name}: {}",
            stderr(&output)
        );
    }
    world.craft.git(&[
        "rm",
        "--quiet",
        "--",
        "exercises/desk/contenders/snapshot.md",
    ]);
    world.craft.git(&[
        "commit",
        "--quiet",
        "-m",
        "Keep the contenders exercise without its snapshot",
    ]);
    let output = exercise("contenders");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("snapshot.md is missing"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn the_desk_exercise_needs_a_configuration() {
    let world = World::new();
    let out = world.root().join("unconfigured");
    let output = world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
        "--output",
        out.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--config"), "{}", stderr(&output));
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
    assert_eq!(
        fs::read_to_string(out.join("published.md")).unwrap(),
        "# What Gazette has published\n\nGazette has published nothing yet.\n"
    );

    // An exercise that holds a page of what Gazette has published gives the
    // desk that page.
    let page = "# What Gazette has published\n\n## 2026-03-02-fixture-release\n\nThe long view of 2 March 2026: “A hypothetical release”. Its standfirst.\n";
    checkout.commit(
        "exercises/desk/contenders/published.md",
        page,
        "Give the exercise a published page",
    );
    let again = world.root().join("contenders-published");
    succeeded(&world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
        "--output",
        again.to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]));
    let prompt = world.prompt("desk-conference-exercise");
    let path = Path::new(value(&prompt, "published stories").unwrap());
    assert_eq!(path, again.join("published.md"));
    assert_eq!(fs::read_to_string(path).unwrap(), page);

    // An empty page is refused before the desk is launched.
    checkout.commit(
        "exercises/desk/contenders/published.md",
        "",
        "Empty the exercise's published page",
    );
    let empty = world.gazette(&[
        "exercise",
        "--exercise",
        "contenders",
        "--output",
        world.root().join("contenders-empty").to_str().unwrap(),
        "--config",
        world.config_arg(),
    ]);
    assert!(!empty.status.success());
    assert!(
        stderr(&empty).contains("published.md is empty"),
        "{}",
        stderr(&empty)
    );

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
    assert_eq!(world.launches().len(), 2);
}
