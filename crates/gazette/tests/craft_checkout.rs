//! A newsroom run from its configured checkout of gazette-craft, laid out as
//! a plugin, with a private craft left in the newsroom never touched.

mod support;

use gazette::craft::Craft;
use gazette::paper::{Paper, Tree};
use gazette::roles::Role;
use gazette_fakes::harness::{LEARNED_PLUGIN_SKILL, MEMO};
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

#[test]
fn the_checkout_supplies_charter_reader_and_skills_in_the_plugin_layout() {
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
fn a_private_craft_left_in_the_newsroom_is_never_read_or_written() {
    let world = World::new();
    drop(gazette::newsroom::Newsroom::open_or_found(&world.config()).unwrap());
    let reader = "# A private reader\n\nA reader page the newsroom kept in a craft of its own.\n";
    let memo = "A private memo on the edition of 2026-10-14.\n";
    let private = FixtureCraft {
        path: world.newsroom.join("craft"),
    };
    fs::create_dir(&private.path).unwrap();
    private.git(&["init", "--quiet", "-b", "main"]);
    fs::write(private.path.join("reader.md"), reader).unwrap();
    fs::create_dir(private.path.join("memos")).unwrap();
    fs::write(private.path.join("memos/2026-10-14.md"), memo).unwrap();
    private.git(&["add", "--all"]);
    private.git(&["commit", "--quiet", "-m", "Keep a private craft"]);
    let tree = private.git(&["ls-tree", "-r", "refs/heads/main"]);

    succeeded(&world.day(DATE));
    succeeded(&world.day("2026-10-16"));

    assert_eq!(private.log(), ["Keep a private craft"]);
    assert_eq!(private.git(&["ls-tree", "-r", "refs/heads/main"]), tree);
    assert_eq!(private.git(&["status", "--porcelain", "--ignored"]), "");
    assert_eq!(
        fs::read_to_string(private.path.join("reader.md")).unwrap(),
        reader
    );
    assert_eq!(
        fs::read_to_string(private.path.join("memos/2026-10-14.md")).unwrap(),
        memo
    );
    let launches = world.launches();
    assert!(!launches.is_empty());
    for launch in &launches {
        let prompt = launch["prompt"].as_str().unwrap();
        assert!(!prompt.contains(reader.trim()), "{}", launch["task"]);
        assert!(!prompt.contains(memo.trim()), "{}", launch["task"]);
    }
}

#[test]
fn the_memo_is_published_to_the_record_and_never_committed_to_the_craft() {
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
    let craft = Craft::open(&world.config()).unwrap();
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
    let developer = checkout.git(&["ls-remote", "babbie", "refs/heads/main"]);
    let developer = developer.split_whitespace().next().unwrap().to_string();

    succeeded(&world.day(DATE));

    assert_eq!(notebook_craft(&world, DATE), gazette.as_str());
    assert!(
        !world
            .prompt("desk-conference-1")
            .contains(body(REVISED_DESK))
    );
    assert!(world.result(DATE).get("craft_note").is_none());
    // The memo shift merged the developer's head into Gazette's main, so
    // the commit the notebook names stays on it, on the node too.
    let head = checkout.head();
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(checkout.parents(&head), [gazette.clone(), developer]);
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(checkout.node_head(), head);
    assert!(checkout.node_reaches(&gazette));
    assert_eq!(checkout.file("skills/desk/SKILL.md"), REVISED_DESK);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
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

const NOTICE_REVISION: &str = "Revise the observer's notice skill";

/// Each `rad` command the works ran, as its words.
fn rad_calls(world: &World) -> Vec<Vec<String>> {
    fs::read_to_string(world.state.join("rad.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let call: serde_json::Value = serde_json::from_str(line).unwrap();
            call["words"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| word.as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}

/// Runs `world`'s days as a trial on `checkout`.
fn trial_on(world: &World, checkout: &FixtureCraft) {
    world.write_config_with(true);
    world.with_craft(checkout);
}

/// Asserts that nothing reached the network: the node holds the refs it held
/// `before`, and no `rad sync --announce` ran.
fn wrote_nothing(world: &World, checkout: &FixtureCraft, before: &str) {
    assert_eq!(checkout.node_refs(), before);
    let calls = rad_calls(world);
    assert!(
        !calls
            .iter()
            .any(|words| words.iter().any(|word| word == "--announce")),
        "{calls:?}"
    );
}

/// Runs a day whose reader's editor waits until `meanwhile` has run.
fn day_with_a_developer_merge_meanwhile(world: &World, date: &str, meanwhile: impl FnOnce()) {
    let coordinator = world.spawn_day(date);
    world.wait_for_state("readers-editor.started");
    meanwhile();
    world.release_agents();
    let finished = coordinator.wait_with_output().unwrap();
    assert!(finished.status.success(), "{}", stderr(&finished));
}

#[test]
fn a_skill_revision_on_a_checkout_is_signed_pushed_and_announced() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));

    succeeded(&world.day(DATE));

    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(
        checkout.file("skills/observer-notice/SKILL.md"),
        LEARNED_PLUGIN_SKILL
    );
    let head = checkout.head();
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%an <%ae>", &head])
            .trim(),
        "Gazette <gazette@weforge.build>"
    );
    assert_eq!(
        checkout.node_log("main"),
        [NOTICE_REVISION, "Founding craft"]
    );
    assert_eq!(checkout.node_head(), head);
    let calls = rad_calls(&world);
    let announced = calls
        .iter()
        .position(|words| words == &["sync", "--announce", "--timeout", "60s"])
        .expect("the push is announced");
    assert!(
        calls[..announced]
            .iter()
            .filter(|words| words[0] == "sync")
            .count()
            >= 2,
        "the memo shift fetches before it pushes: {calls:?}"
    );
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
}

#[test]
fn a_developer_merge_during_the_day_is_merged_into_gazettes_main_before_the_push() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let charter = "# A revised fixture charter\n\nGazette reports the fixture forge.\n";

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit("babbie", "charter.md", charter, "Revise the charter")
    });

    let head = checkout.head();
    let parents = checkout.parents(&head);
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%s", &parents[0]])
            .trim(),
        NOTICE_REVISION
    );
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%s", &parents[1]])
            .trim(),
        "Revise the charter"
    );
    assert!(world.verify_commit_in(&checkout.path, &parents[0]));
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(checkout.node_head(), head);
    assert_eq!(checkout.file("charter.md"), charter);
    assert_eq!(
        checkout.file("skills/observer-notice/SKILL.md"),
        LEARNED_PLUGIN_SKILL
    );
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
}

#[test]
fn a_developer_merge_onto_gazettes_pushed_tip_and_a_revision_push_as_a_fast_forward() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    succeeded(&world.day(DATE));
    let first = checkout.node_head();
    // The developer's merge also becomes the network's canonical head, which
    // is what the `rad` remote fetches.
    checkout.developer_merge(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );

    world.plan(json!({"readers-editor": "revise-reader"}));
    succeeded(&world.day("2026-10-16"));

    let head = checkout.head();
    assert_eq!(
        checkout.log(),
        [
            "Revise the reader page",
            "Revise the desk's shift skill",
            NOTICE_REVISION,
            "Founding craft"
        ]
    );
    assert_eq!(checkout.node_head(), head);
    assert!(checkout.node_reaches(&first));
    assert_eq!(
        world.result("2026-10-16")["craft"],
        json!({"pushed": {"revision": head}})
    );
    assert!(world.result("2026-10-16").get("craft_note").is_none());
}

#[test]
fn a_revision_that_conflicts_with_the_developers_waits_on_a_branch_for_the_next_memo_shift() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let developers = "---\nname: observer-notice\ndescription: Read when something on the fixture forge looks new.\n---\n\n# Notice\n\nThe observer notices what a developer moved.\n";

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit(
            "babbie",
            "skills/observer-notice/SKILL.md",
            developers,
            "Revise the observer's notice skill by hand",
        )
    });

    let tip = checkout.git(&["rev-parse", "refs/remotes/babbie/main"]);
    let tip = tip.trim().to_string();
    let branch = format!("unmerged/{DATE}");
    let kept = checkout.git(&["rev-parse", &format!("refs/heads/{branch}")]);
    let kept = kept.trim().to_string();
    let head = checkout.head();
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"unmerged": {"branch": branch, "revision": head}})
    );
    // The developers' side won the conflicting hunk and Gazette's revised
    // description stands, in a merge that keeps Gazette's revision in
    // main's history.
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(checkout.parents(&head), [kept.clone(), tip]);
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert!(world.verify_commit_in(&checkout.path, &kept));
    assert_eq!(
        checkout.file("skills/observer-notice/SKILL.md"),
        developers.replace("fixture forge", "forge")
    );
    assert_eq!(checkout.node_head(), head);
    assert_eq!(
        checkout.node_log(&branch),
        [NOTICE_REVISION, "Founding craft"]
    );

    world.plan(json!({}));
    succeeded(&world.day("2026-10-16"));

    let diff = world
        .newsroom
        .join("days/2026-10-16/unmerged-revision.diff");
    let prompt = world.prompt("readers-editor");
    assert!(
        prompt.contains(&format!("- unmerged revision: {}\n", diff.display())),
        "{prompt}"
    );
    let diff = fs::read_to_string(diff).unwrap();
    assert!(diff.contains("+A learned noticing lesson."), "{diff}");
    assert!(
        diff.contains("-The observer notices what a developer moved."),
        "{diff}"
    );
    assert!(!diff.contains("charter.md"), "{diff}");
    assert!(
        checkout
            .git(&["for-each-ref", "refs/heads/unmerged/"])
            .is_empty()
    );
    assert!(checkout.node_log(&branch).is_empty());
    assert_eq!(checkout.head(), head);
    assert_eq!(
        world.result("2026-10-16")["craft"],
        json!({"pushed": {"revision": head}})
    );
}

#[test]
fn a_skill_the_developers_removed_while_gazette_revised_it_takes_the_developers_tree() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_remove(
            "babbie",
            "skills/observer-notice/SKILL.md",
            "Remove the observer's notice skill",
        )
    });

    let tip = checkout.git(&["rev-parse", "refs/remotes/babbie/main"]);
    let tip = tip.trim().to_string();
    let branch = format!("unmerged/{DATE}");
    let kept = checkout.git(&["rev-parse", &format!("refs/heads/{branch}")]);
    let kept = kept.trim().to_string();
    let head = checkout.head();
    // A skill one side removed and the other revised has no hunk for either
    // side to win, so the merge takes the developers' tree whole and keeps
    // Gazette's revision in main's history and on the branch.
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(checkout.parents(&head), [kept, tip.clone()]);
    assert_eq!(
        checkout.git(&["rev-parse", &format!("{head}^{{tree}}")]),
        checkout.git(&["rev-parse", &format!("{tip}^{{tree}}")])
    );
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(checkout.node_head(), head);
    assert_eq!(
        checkout.node_log(&branch),
        [NOTICE_REVISION, "Founding craft"]
    );
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"unmerged": {"branch": branch, "revision": head}})
    );
}

#[test]
fn a_push_interrupted_after_its_merge_resumes_without_applying_the_revision_again() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let developers = "---\nname: observer-notice\ndescription: Read when something on the fixture forge looks new.\n---\n\n# Notice\n\nThe observer notices what a developer moved.\n";
    let mut coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    checkout.developer_commit(
        "babbie",
        "skills/observer-notice/SKILL.md",
        developers,
        "Revise the observer's notice skill by hand",
    );
    gazette_fakes::rad::set_announce_held(&world.rad_home, true);
    world.release_agents();
    // The day dies once main holds the merge the conflict made.
    world.wait_for_state("announce.started");
    coordinator.kill().unwrap();
    coordinator.wait().unwrap();
    gazette_fakes::rad::set_announce_held(&world.rad_home, false);
    let merged = checkout.head();

    succeeded(&world.day(DATE));

    assert_eq!(checkout.head(), merged);
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(
        checkout.file("skills/observer-notice/SKILL.md"),
        developers.replace("fixture forge", "forge")
    );
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"unmerged": {"branch": format!("unmerged/{DATE}"), "revision": merged}})
    );
}

#[test]
fn a_refused_push_keeps_the_commit_on_main_and_the_next_memo_push_carries_both() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    checkout.refuse_push(true);

    succeeded(&world.day(DATE));

    let first = checkout.head();
    let refused = world.result(DATE)["craft"]["refused"].clone();
    assert_eq!(refused["revision"], first.as_str());
    assert!(
        refused["reason"]
            .as_str()
            .unwrap()
            .contains("pre-receive hook declined"),
        "{refused}"
    );
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(checkout.node_log("main"), ["Founding craft"]);

    checkout.refuse_push(false);
    world.plan(json!({"readers-editor": "revise-reader"}));
    succeeded(&world.day("2026-10-16"));

    let second = checkout.head();
    assert_eq!(
        checkout.node_log("main"),
        ["Revise the reader page", NOTICE_REVISION, "Founding craft"]
    );
    assert_eq!(checkout.node_head(), second);
    assert!(world.verify_commit_in(&checkout.path, &first));
    assert!(world.verify_commit_in(&checkout.path, &second));
    assert_eq!(
        world.result("2026-10-16")["craft"],
        json!({"pushed": {"revision": second}})
    );
}

#[test]
fn developers_who_diverged_among_themselves_leave_the_push_on_gazettes_line() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    checkout.developer_commit(
        "ana",
        "charter.md",
        "# A revised fixture charter\n\nGazette reports the fixture forge.\n",
        "Revise the charter",
    );

    succeeded(&world.day(DATE));

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(checkout.node_head(), head);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"diverged": {"revision": head}})
    );
}

#[test]
fn a_developer_on_a_commit_gazette_holds_leaves_another_developers_work_to_be_merged() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    // The day's start adopts babbie's merge onto Gazette's main.
    checkout.developer_merge(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    let charter = "# A revised fixture charter\n\nGazette reports the fixture forge.\n";

    // Ana's patch is based on the founding commit, older than the day's main.
    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit("ana", "charter.md", charter, "Revise the charter")
    });

    let ana = checkout.git(&["rev-parse", "refs/remotes/ana/main"]);
    let head = checkout.head();
    let parents = checkout.parents(&head);
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(parents[1], ana.trim());
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%s", &parents[0]])
            .trim(),
        NOTICE_REVISION
    );
    assert_eq!(checkout.file("charter.md"), charter);
    assert_eq!(checkout.file("skills/desk/SKILL.md"), REVISED_DESK);
    assert_eq!(checkout.node_head(), head);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
}

#[test]
fn a_memo_shift_whose_fetch_fails_pushes_gazettes_main_and_leaves_the_merge_to_the_next() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let nowhere = world.root().join("nowhere");

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit(
            "babbie",
            "charter.md",
            "# A revised fixture charter\n",
            "Revise the charter",
        );
        checkout.git(&["remote", "set-url", "babbie", nowhere.to_str().unwrap()]);
    });

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(checkout.node_head(), head);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        note.starts_with(
            "the memo shift's push of the craft checkout: fetching failed, so the developers' craft is merged at a later memo shift: fetching the delegates failed"
        ),
        "{note}"
    );
}

#[test]
fn a_developer_head_git_cannot_merge_leaves_main_on_gazettes_line_and_pushes_it() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    // A developer head that shares no commit with Gazette's main.
    let unrelated = checkout.git(&[
        "commit-tree",
        "refs/heads/main^{tree}",
        "-m",
        "Start the craft again",
    ]);
    let babbie = checkout.git(&["remote", "get-url", "babbie"]);
    checkout.git(&[
        "push",
        "--quiet",
        "--force",
        babbie.trim(),
        &format!("{}:refs/heads/main", unrelated.trim()),
    ]);

    succeeded(&world.day(DATE));

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(checkout.node_head(), head);
    assert!(
        checkout
            .git(&["for-each-ref", "refs/heads/unmerged/"])
            .is_empty()
    );
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"pushed": {"revision": head}})
    );
    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        note.contains("merging the developers' craft at")
            && note.contains("refusing to merge unrelated histories"),
        "{note}"
    );
}

#[test]
fn an_unmerged_branch_the_node_never_received_is_dropped_after_the_next_memo_shift() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    world.with_craft(&checkout);
    // A revision kept from a conflict whose push of the branch did not land.
    let branch = "unmerged/2026-10-14";
    checkout.git(&["branch", branch, "refs/heads/main"]);
    checkout.git(&["switch", "--quiet", branch]);
    checkout.commit(
        "skills/observer-notice/SKILL.md",
        "---\nname: observer-notice\ndescription: Read when something on the fixture forge looks new.\n---\n\n# Notice\n\nThe observer notices what the forge kept.\n",
        "Revise the observer's notice skill",
    );
    checkout.git(&["switch", "--quiet", "main"]);
    assert!(checkout.node_log(branch).is_empty());

    succeeded(&world.day(DATE));

    assert!(
        world
            .prompt("readers-editor")
            .contains("- unmerged revision: ")
    );
    assert!(
        checkout
            .git(&["for-each-ref", "refs/heads/unmerged/"])
            .is_empty()
    );
    assert!(world.result(DATE).get("craft_note").is_none());

    succeeded(&world.day("2026-10-16"));

    assert!(
        !world
            .prompt("readers-editor")
            .contains("- unmerged revision: ")
    );
}

#[test]
fn a_trial_keeps_its_revision_in_the_checkout_and_writes_nothing_to_the_network() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));

    succeeded(&world.day(DATE));

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"revision": head}})
    );
    assert!(world.result(DATE).get("craft_note").is_none());
    wrote_nothing(&world, &checkout, &before);
}

#[test]
fn a_trial_merges_the_developers_craft_in_its_checkout_and_writes_nothing_to_the_network() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let charter = "# A revised fixture charter\n\nGazette reports the fixture forge.\n";

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit("babbie", "charter.md", charter, "Revise the charter")
    });

    let head = checkout.head();
    let parents = checkout.parents(&head);
    assert_eq!(checkout.log()[0], "Merge the developers' craft");
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%s", &parents[0]])
            .trim(),
        NOTICE_REVISION
    );
    assert_eq!(
        checkout
            .git(&["log", "-1", "--format=%s", &parents[1]])
            .trim(),
        "Revise the charter"
    );
    assert!(world.verify_commit_in(&checkout.path, &head));
    assert_eq!(checkout.file("charter.md"), charter);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"revision": head}})
    );
    wrote_nothing(&world, &checkout, &before);
}

#[test]
fn a_trial_conflict_keeps_gazettes_head_on_a_branch_in_the_checkout_alone() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let developers = "---\nname: observer-notice\ndescription: Read when something on the fixture forge looks new.\n---\n\n# Notice\n\nThe observer notices what a developer moved.\n";

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit(
            "babbie",
            "skills/observer-notice/SKILL.md",
            developers,
            "Revise the observer's notice skill by hand",
        )
    });

    let branch = format!("unmerged/{DATE}");
    let kept = checkout.git(&["rev-parse", &format!("refs/heads/{branch}")]);
    let kept = kept.trim().to_string();
    let head = checkout.head();
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"branch": branch, "revision": head}})
    );
    assert_eq!(checkout.parents(&head)[0], kept);
    assert!(checkout.node_log(&branch).is_empty());
    wrote_nothing(&world, &checkout, &before);

    // The node holds a copy under the same name, so a deletion on the
    // network would show.
    checkout.git(&["push", "--quiet", "rad", &format!("refs/heads/{branch}")]);
    let before = checkout.node_refs();
    world.plan(json!({}));
    succeeded(&world.day("2026-10-16"));

    let diff = world
        .newsroom
        .join("days/2026-10-16/unmerged-revision.diff");
    let prompt = world.prompt("readers-editor");
    assert!(
        prompt.contains(&format!("- unmerged revision: {}\n", diff.display())),
        "{prompt}"
    );
    assert!(
        checkout
            .git(&["for-each-ref", "refs/heads/unmerged/"])
            .is_empty()
    );
    assert_eq!(
        checkout.node_log(&branch),
        [NOTICE_REVISION, "Founding craft"]
    );
    assert_eq!(
        world.result("2026-10-16")["craft"],
        json!({"kept": {"revision": head}})
    );
    wrote_nothing(&world, &checkout, &before);
}

#[test]
fn developers_who_diverged_in_a_trial_leave_main_kept_on_gazettes_line() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie", "ana"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    checkout.developer_commit(
        "babbie",
        "skills/desk/SKILL.md",
        REVISED_DESK,
        "Revise the desk's shift skill",
    );
    checkout.developer_commit(
        "ana",
        "charter.md",
        "# A revised fixture charter\n\nGazette reports the fixture forge.\n",
        "Revise the charter",
    );

    succeeded(&world.day(DATE));

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"revision": head}})
    );
    assert!(world.result(DATE).get("craft_note").is_none());
    wrote_nothing(&world, &checkout, &before);
}

#[test]
fn a_trial_memo_shift_whose_fetch_fails_keeps_gazettes_main_and_says_so() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "wait-revise-plugin-skill"}));
    let nowhere = world.root().join("nowhere");

    day_with_a_developer_merge_meanwhile(&world, DATE, || {
        checkout.developer_commit(
            "babbie",
            "charter.md",
            "# A revised fixture charter\n",
            "Revise the charter",
        );
        checkout.git(&["remote", "set-url", "babbie", nowhere.to_str().unwrap()]);
    });

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"revision": head}})
    );
    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        note.starts_with(
            "the memo shift's reconciliation of the craft checkout: fetching failed, so the developers' craft is merged at a later memo shift: fetching the delegates failed"
        ),
        "{note}"
    );
    assert!(!note.contains("push"), "{note}");
    wrote_nothing(&world, &checkout, &before);
}

#[test]
fn a_trial_developer_head_git_cannot_merge_keeps_main_on_gazettes_line() {
    let world = World::new();
    let checkout = FixtureCraft::new(world.root(), &["babbie"]);
    trial_on(&world, &checkout);
    let before = checkout.node_refs();
    world.plan(json!({"readers-editor": "revise-plugin-skill"}));
    // A developer head that shares no commit with Gazette's main.
    let unrelated = checkout.git(&[
        "commit-tree",
        "refs/heads/main^{tree}",
        "-m",
        "Start the craft again",
    ]);
    let babbie = checkout.git(&["remote", "get-url", "babbie"]);
    checkout.git(&[
        "push",
        "--quiet",
        "--force",
        babbie.trim(),
        &format!("{}:refs/heads/main", unrelated.trim()),
    ]);

    succeeded(&world.day(DATE));

    let head = checkout.head();
    assert_eq!(checkout.log(), [NOTICE_REVISION, "Founding craft"]);
    assert!(
        checkout
            .git(&["for-each-ref", "refs/heads/unmerged/"])
            .is_empty()
    );
    assert_eq!(
        world.result(DATE)["craft"],
        json!({"kept": {"revision": head}})
    );
    let note = world.result(DATE)["craft_note"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        note.contains("merging the developers' craft at")
            && note.contains("refusing to merge unrelated histories"),
        "{note}"
    );
    wrote_nothing(&world, &checkout, &before);
}
