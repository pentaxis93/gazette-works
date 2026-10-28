//! A newsroom run from a configured checkout of the craft, laid out as a
//! plugin, and a newsroom with its own private craft left alone beside it.

mod support;

use gazette::craft::Craft;
use gazette::paper::{Paper, Tree};
use gazette::roles::Role;
use gazette_fakes::harness::MEMO;
use serde_json::json;
use std::fs;
use std::process::Command;
use support::{FixtureCraft, World, craft, stderr, succeeded};

const DATE: &str = "2026-10-15";

fn body(text: &str) -> &str {
    gazette::doctrine::skill_frontmatter(text)
        .expect("a fixture skill opens with frontmatter")
        .2
        .trim()
}

fn private_craft(world: &World, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(world.newsroom.join("craft"))
        .args(args)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "{}", stderr(&output));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_configured_checkout_supplies_charter_reader_and_skills_in_the_plugin_layout() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    succeeded(&world.day(DATE));

    let prompt = world.prompt("observer-1");
    assert!(
        prompt.starts_with(&format!(
            "# Charter\n\n{}\n\n# The reader\n\n{}\n\n",
            checkout.file("charter.md").trim(),
            checkout.file("reader.md").trim()
        )),
        "{prompt}"
    );
    let shift = checkout.file("skills/observer/SKILL.md");
    let technique = checkout.file("skills/observer-notice/SKILL.md");
    assert!(
        prompt.contains(&format!(
            "# Skills\n\n{}\n\n{}\n\n# Yesterday's memo",
            body(&shift),
            body(&technique)
        )),
        "{prompt}"
    );
    let skills =
        &prompt[prompt.find("# Skills").unwrap()..prompt.find("# Yesterday's memo").unwrap()];
    assert!(!skills.contains("---"), "{skills}");
    assert!(!skills.contains("description:"), "{skills}");
    assert!(
        !prompt.contains(body(&craft::shift(Role::Desk).1)),
        "{prompt}"
    );
    let editor = world.prompt("readers-editor");
    assert!(
        editor.contains(&format!(
            "- craft repository: {}\n",
            checkout.path.display()
        )),
        "{editor}"
    );
    assert!(
        editor.contains(
            "---\nname: <role>-<name>, or <role> for the shift skill\ndescription: <one sentence"
        ),
        "{editor}"
    );
    assert!(!world.newsroom.join("craft").exists());
    assert_eq!(checkout.log(), ["Founding craft"]);
}

#[test]
fn a_checkout_skill_without_a_description_fails_the_shift_naming_the_file() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    checkout.commit(
        "skills/observer-notice/SKILL.md",
        "---\nname: observer-notice\n---\n\n# Notice\n\nNotice what moved.\n",
        "Drop the notice skill's description",
    );
    world.with_craft(&checkout);

    let output = world.day(DATE);

    assert!(!output.status.success());
    assert!(
        stderr(&output)
            .contains("skills/observer-notice/SKILL.md has no description in its frontmatter"),
        "{}",
        stderr(&output)
    );
    assert!(world.launches().is_empty());
}

#[test]
fn a_newsroom_with_a_private_craft_leaves_it_untouched_once_a_checkout_is_configured() {
    let world = World::new();
    drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    assert_eq!(world.craft_log(), ["Founding craft"]);
    let head = private_craft(&world, &["rev-parse", "refs/heads/main"]);
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);

    succeeded(&world.day(DATE));

    assert!(world.prompt("observer-1").starts_with(&format!(
        "# Charter\n\n{}",
        checkout.file("charter.md").trim()
    )));
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert_eq!(
        private_craft(&world, &["rev-parse", "refs/heads/main"]),
        head
    );
    assert_eq!(
        private_craft(&world, &["status", "--porcelain", "--ignored"]),
        ""
    );
    assert_eq!(checkout.log(), ["Founding craft"]);
}

#[test]
fn with_a_checkout_the_memo_is_published_to_the_record_and_never_committed_to_the_craft() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);

    succeeded(&world.day(DATE));

    assert_eq!(
        world.record_file("main", "editions/2026-10-15/memo.md"),
        MEMO.as_bytes()
    );
    assert_eq!(checkout.log(), ["Founding craft"]);
    assert!(!checkout.path.join("memos").exists());
    assert_eq!(world.public("editions/2026-10-15/memo/index.html").0, 200);

    let launched = world.launches().len();
    succeeded(&world.day("2026-10-16"));

    for launch in &world.launches()[launched..] {
        assert!(
            launch["prompt"]
                .as_str()
                .unwrap()
                .contains(&format!("# Yesterday's memo\n\n{}\n\n", MEMO.trim())),
            "{}",
            launch["task"]
        );
    }
    assert_eq!(checkout.log(), ["Founding craft"]);
    assert!(!checkout.path.join("memos").exists());
}

#[test]
fn a_record_without_a_previous_memo_gives_every_prompt_none() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": ["missing-memo", "missing-memo"]}));

    succeeded(&world.day(DATE));

    assert_eq!(world.result(DATE)["memo"], false);
    assert!(
        world
            .target
            .show("main", "editions/2026-10-15/memo.md")
            .is_none()
    );
    // A checkout's old memo files cannot substitute for the record.
    checkout.commit(
        "memos/2026-10-15.md",
        "A hypothetical stale memo.\n",
        "Keep an old memo",
    );
    world.plan(json!({}));
    succeeded(&world.day("2026-10-16"));

    let launches = world.launches();
    assert!(!launches.is_empty());
    for launch in launches {
        let prompt = launch["prompt"].as_str().unwrap();
        assert!(
            prompt.contains("# Yesterday's memo\n\nNone.\n\n"),
            "{prompt}"
        );
    }
}

#[test]
fn a_checkout_import_uses_retained_memos_when_the_prior_remote_is_unavailable() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    succeeded(&world.day(DATE));
    world.plan(json!({"readers-editor": ["missing-memo", "missing-memo"]}));
    succeeded(&world.day("2026-10-16"));
    assert_eq!(world.result("2026-10-16")["memo"], false);
    for date in [DATE, "2026-10-16"] {
        checkout.commit(
            &format!("memos/{date}.md"),
            "A hypothetical stale memo.\n",
            "Keep an old memo",
        );
        let output = world.newsroom.join(format!(
            "days/{date}/tasks/readers-editor/attempt-99/output"
        ));
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("memo.md"), "A hypothetical unaccepted memo.\n").unwrap();
    }

    let destination =
        gazette_fakes::target::Target::start(world.root().join("import-target"), &world.authority);
    let config = fs::read_to_string(&world.config)
        .unwrap()
        .replace(&world.target.url(), &destination.url());
    world.write_config(&config);
    fs::remove_dir_all(&world.record).unwrap();
    fs::remove_dir_all(&world.target.record).unwrap();

    succeeded(
        &world
            .command(&["import", "--config", world.config.to_str().unwrap()])
            .env(gazette_fakes::RECORD, &destination.record)
            .output()
            .unwrap(),
    );

    assert_eq!(
        destination
            .show("main", "editions/2026-10-15/memo.md")
            .unwrap(),
        MEMO.as_bytes()
    );
    assert!(
        destination
            .show("main", "editions/2026-10-16/memo.md")
            .is_none()
    );
    assert!(!world.target.record.exists());
    assert!(!world.newsroom.join("craft").exists());
}

#[test]
fn a_checkout_import_refuses_a_delivered_memo_whose_retained_bytes_changed() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    succeeded(&world.day(DATE));
    let memo = world.record()["memo_publication"]["selection"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(
        world.newsroom.join(memo),
        "A hypothetical replacement memo.\n",
    )
    .unwrap();
    fs::remove_dir_all(&world.record).unwrap();
    world.target.reset_record();

    let output = world.gazette(&["import", "--config", world.config.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(
        stderr(&output)
            .contains("the delivered memo on 2026-10-15 no longer matches its recorded hash"),
        "{}",
        stderr(&output)
    );
    assert!(!world.record.exists());
}

#[test]
fn a_checkout_reads_the_latest_record_memo_strictly_before_the_date() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    checkout.commit(
        "memos/2026-10-14.md",
        "A hypothetical stale memo.\n",
        "Keep an old memo",
    );
    world.with_craft(&checkout);
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let tree: Tree = [
        (
            "editions/2026-10-12/memo.md",
            "An earlier hypothetical memo.\n",
        ),
        (
            "editions/2026-10-14/memo.md",
            "The latest hypothetical memo.\n",
        ),
        (
            "editions/2026-10-15/memo.md",
            "Today's hypothetical memo.\n",
        ),
        (
            "editions/2026-10-20/memo.md",
            "A future hypothetical memo.\n",
        ),
        (
            "editions/not-a-date/memo.md",
            "An undated hypothetical memo.\n",
        ),
        (
            "editions/2026-10-14/extra/memo.md",
            "A misplaced hypothetical memo.\n",
        ),
    ]
    .into_iter()
    .map(|(path, text)| (path.into(), text.as_bytes().to_vec()))
    .collect();
    paper
        .commit("main", None, &tree, "Record hypothetical memos")
        .unwrap();
    paper
        .commit(
            "pages",
            None,
            &Tree::from([(
                "editions/2026-10-14/memo.md".into(),
                b"A hypothetical memo on pages.\n".to_vec(),
            )]),
            "Release a hypothetical memo",
        )
        .unwrap();
    let craft = Craft::open(&world.config(), &world.newsroom).unwrap();
    for (date, expected) in [
        ("2026-10-12", None),
        ("2026-10-14", Some("An earlier hypothetical memo.\n")),
        ("2026-10-15", Some("The latest hypothetical memo.\n")),
        ("2026-10-19", Some("Today's hypothetical memo.\n")),
    ] {
        assert_eq!(
            craft
                .at(Some("HEAD~1"))
                .memo_before(&paper, &date.parse().unwrap())
                .unwrap()
                .as_deref(),
            expected,
            "{date}"
        );
    }
    assert_eq!(
        paper
            .file_at("absent", "editions/2026-10-14/memo.md")
            .unwrap(),
        None
    );
    assert_eq!(
        paper
            .file_at("main", "editions/2026-10-13/memo.md")
            .unwrap(),
        None
    );
    assert_eq!(
        paper
            .file_at("main", "editions/2026-10-14/memo.md")
            .unwrap(),
        Some(b"The latest hypothetical memo.\n".to_vec())
    );
}

/// The craft revision the day's lead story's notebook names.
fn notebook_craft(world: &World, date: &str) -> serde_json::Value {
    let main = Paper::open_with(&world.config(), world.fake_env())
        .unwrap()
        .files("main")
        .unwrap();
    let notebook: serde_json::Value =
        serde_json::from_slice(&main[&format!("editions/{date}/client-arrives/notebook.json")])
            .unwrap();
    notebook["craft"].clone()
}

const REVISED_CHARTER: &str = "# A revised fixture charter\n\nGazette reports the fixture forge.\n";

const REVISED_DESK: &str = "---\nname: desk\ndescription: Read at the start of every desk shift on the fixture forge.\n---\n\n# The desk's revised fixture shift\n\nLead with the change a reader following the fixture forge would stop for.\n";

#[test]
fn a_day_on_a_checkout_records_the_craft_revision_and_the_notebook_names_it() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    let head = checkout.head();

    succeeded(&world.day(DATE));

    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert!(world.result(DATE).get("craft_note").is_none());
    let (status, page) = world.public(&format!(
        "stories/{DATE}-client-arrives/notebook/index.html"
    ));
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(
        page.contains(&format!(
            " · gazette-craft <a href=\"{}/nodes/",
            world.site.url()
        )),
        "{page}"
    );
    assert!(
        page.contains(&format!(
            "/{}/commits/{head}\">{}</a>",
            gazette_fakes::rad::CRAFT_RID,
            &head[..7]
        )),
        "{page}"
    );
}

#[test]
fn a_developer_merge_based_on_gazettes_main_is_adopted_at_day_start() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );

    succeeded(&world.day(DATE));

    assert_eq!(
        checkout.log(),
        ["Revise the desk's shift skill", "Founding craft"]
    );
    assert_eq!(notebook_craft(&world, DATE), checkout.head().as_str());
    assert!(
        world
            .prompt("desk-conference-1")
            .contains(body(REVISED_DESK)),
        "{}",
        world.prompt("desk-conference-1")
    );
    assert_eq!(
        fs::read_to_string(checkout.path.join("skills/desk/SKILL.md")).unwrap(),
        REVISED_DESK
    );
}

#[test]
fn of_two_developer_heads_on_one_line_the_day_start_adopts_the_newer() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    world.with_craft(&checkout);
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    // Ana's main holds babbie's patch and one of her own on top of it.
    let ana = checkout.git(&["remote", "get-url", "ana"]);
    checkout.git(&["fetch", "--quiet", "babbie"]);
    checkout.git(&[
        "push",
        "--quiet",
        ana.trim(),
        "refs/remotes/babbie/main:refs/heads/main",
    ]);
    checkout.developer_commit("ana", "charter.md", REVISED_CHARTER, "Revise the charter");

    succeeded(&world.day(DATE));

    assert_eq!(
        checkout.log(),
        [
            "Revise the charter",
            "Revise the desk's shift skill",
            "Founding craft"
        ]
    );
    assert_eq!(notebook_craft(&world, DATE), checkout.head().as_str());
    assert!(world.result(DATE).get("craft_note").is_none());
}

#[test]
fn developer_heads_that_diverged_from_each_other_leave_main_where_it_is_at_day_start() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    world.with_craft(&checkout);
    let head = checkout.head();
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    checkout.developer_commit("ana", "charter.md", REVISED_CHARTER, "Revise the charter");

    succeeded(&world.day(DATE));

    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert!(
        !world
            .prompt("desk-conference-1")
            .contains(body(REVISED_DESK))
    );
    assert!(!world.prompt("observer-1").contains(REVISED_CHARTER.trim()));
}

#[test]
fn a_developer_head_that_diverges_from_gazettes_main_waits_for_the_memo_shift() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    // Gazette's own commit, which never reached the network.
    checkout.commit(
        "skills/writer/SKILL.md",
        "---\nname: writer\ndescription: Read at the start of every writer shift on the fixture forge.\n---\n\n# The writer's learned fixture shift\n\nOpen on the person the change reaches.\n",
        "Revise the writer's shift skill",
    );
    let gazette = checkout.head();
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );

    succeeded(&world.day(DATE));

    assert_eq!(
        checkout.log(),
        ["Revise the writer's shift skill", "Founding craft"]
    );
    assert_eq!(notebook_craft(&world, DATE), gazette.as_str());
    assert!(
        !world
            .prompt("desk-conference-1")
            .contains(body(REVISED_DESK))
    );
    assert!(world.result(DATE).get("craft_note").is_none());
}

/// Runs git in the checkout as a person would, where it stops on a
/// conflict.
fn stopped_on_a_conflict(checkout: &FixtureCraft, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(&checkout.path)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.org",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(!output.status.success(), "git {} succeeded", args.join(" "));
}

#[test]
fn a_checkout_left_mid_rebase_is_healed_at_day_start() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    // A rebase that stopped on a conflict: HEAD detached, the rebase's
    // state in .git, a conflicted file and a stray one in the worktree.
    checkout.git(&["checkout", "--quiet", "-b", "revision"]);
    checkout.commit("charter.md", "# A revised charter\n", "Revise the charter");
    checkout.git(&["checkout", "--quiet", "main"]);
    checkout.commit("charter.md", "# Another charter\n", "Rewrite the charter");
    let head = checkout.head();
    checkout.git(&["checkout", "--quiet", "revision"]);
    stopped_on_a_conflict(&checkout, &["rebase", "--quiet", "main"]);
    assert!(checkout.path.join(".git/rebase-merge").is_dir());
    fs::write(checkout.path.join("stray.md"), "Left by a crashed shift.\n").unwrap();

    succeeded(&world.day(DATE));

    assert!(!checkout.path.join(".git/rebase-merge").exists());
    assert_eq!(
        checkout.git(&["symbolic-ref", "HEAD"]).trim(),
        "refs/heads/main"
    );
    assert_eq!(checkout.git(&["status", "--porcelain", "--ignored"]), "");
    assert_eq!(checkout.head(), head);
    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert!(
        world
            .prompt("observer-1")
            .starts_with("# Charter\n\n# Another charter\n\n")
    );
}

#[test]
fn a_checkout_left_mid_merge_is_healed_at_day_start() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &[]);
    world.with_craft(&checkout);
    // A merge that stopped on a conflict: the merge's state in .git, a
    // conflicted file and a stray one in the worktree.
    checkout.git(&["checkout", "--quiet", "-b", "revision"]);
    checkout.commit("charter.md", "# A revised charter\n", "Revise the charter");
    checkout.git(&["checkout", "--quiet", "main"]);
    checkout.commit("charter.md", "# Another charter\n", "Rewrite the charter");
    let head = checkout.head();
    stopped_on_a_conflict(&checkout, &["merge", "--quiet", "--no-edit", "revision"]);
    assert!(checkout.path.join(".git/MERGE_HEAD").exists());
    fs::write(checkout.path.join("stray.md"), "Left by a crashed shift.\n").unwrap();

    succeeded(&world.day(DATE));

    assert!(!checkout.path.join(".git/MERGE_HEAD").exists());
    assert_eq!(checkout.git(&["status", "--porcelain", "--ignored"]), "");
    assert_eq!(checkout.head(), head);
    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert!(
        world
            .prompt("observer-1")
            .starts_with("# Charter\n\n# Another charter\n\n")
    );
}

/// A checkout whose `ana` remote already holds a developer head descending
/// from main, fetched before the day, and main's commit: a fetch that fails
/// must not adopt it.
fn checkout_with_a_fetched_developer_head(world: &World) -> (FixtureCraft, String) {
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    world.with_craft(&checkout);
    let head = checkout.head();
    checkout.developer_commit(
        "ana",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    checkout.git(&["fetch", "--quiet", "ana"]);
    (checkout, head)
}

#[test]
fn a_fetch_that_fails_runs_the_day_on_the_current_main_and_says_so() {
    let world = World::new();
    let (checkout, head) = checkout_with_a_fetched_developer_head(&world);
    let nowhere = world.root().join("nowhere");
    checkout.git(&["remote", "set-url", "babbie", nowhere.to_str().unwrap()]);

    succeeded(&world.day(DATE));

    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(note.contains("fetching the delegates failed"), "{note}");
    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert_eq!(checkout.head(), head);
}

#[test]
fn a_sync_that_fails_runs_the_day_on_the_current_main_and_says_so() {
    let world = World::new();
    let (checkout, head) = checkout_with_a_fetched_developer_head(&world);
    gazette_fakes::rad::set_sync_failing(&world.rad_home, true);

    succeeded(&world.day(DATE));

    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(note.contains("rad sync --fetch failed"), "{note}");
    assert!(!note.contains("fetching the delegates failed"), "{note}");
    assert_eq!(notebook_craft(&world, DATE), head.as_str());
    assert_eq!(checkout.head(), head);
}
