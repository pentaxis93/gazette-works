mod support;

use gazette::paper::{Committed, Paper, Push, Tree};
use std::process::Command;
use support::{World, succeeded};

fn tree(path: &str, contents: &str) -> Tree {
    Tree::from([(path.into(), contents.as_bytes().to_vec())])
}

fn at(committed: Committed) -> String {
    match committed {
        Committed::At(sha) => sha,
        Committed::Moved { tip } => panic!("the branch moved to {tip:?}"),
    }
}

fn git(world: &World, args: &[&str]) -> Vec<u8> {
    succeeded(
        &Command::new(world.bin.join("git"))
            .arg("-C")
            .arg(&world.record)
            .args(args)
            .output()
            .unwrap(),
    )
    .stdout
    .clone()
}

/// Every object the clone holds. `git count-objects` would do for a count,
/// but its sizes are disk blocks, which some filesystems settle only seconds
/// after a write.
fn objects(world: &World) -> Vec<u8> {
    git(world, &["cat-file", "--batch-all-objects", "--batch-check"])
}

#[test]
fn a_commit_is_signed_holds_the_whole_tree_and_moves_the_tip_once() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    assert_eq!(paper.path(), world.record);
    assert_eq!(paper.key(), world.agent.public_key);
    assert_eq!(paper.tip("main").unwrap(), None);
    assert!(!paper.has_commit(&"0".repeat(40)).unwrap());

    let first_tree = tree("a.txt", "one");
    let first = at(paper.commit("main", None, &first_tree, "First").unwrap());
    assert_eq!(paper.tip("main").unwrap(), Some(first.clone()));
    assert!(paper.has_commit(&first).unwrap());
    assert_eq!(git(&world, &["log", "-1", "--format=%P", &first]), b"\n");
    assert_eq!(paper.files(&first).unwrap(), first_tree);
    paper.verify(&first).unwrap();
    assert!(world.verify_commit(&first));

    let second_tree = tree("b.txt", "two");
    let second = at(paper
        .commit("main", Some(&first), &second_tree, "Second")
        .unwrap());
    assert_eq!(paper.tip("main").unwrap(), Some(second.clone()));
    assert_eq!(paper.files(&second).unwrap(), second_tree);
    assert_eq!(
        git(&world, &["log", "-1", "--format=%P", &second]),
        format!("{first}\n").into_bytes()
    );
    paper.verify(&second).unwrap();
    assert_eq!(
        git(&world, &["log", "--format=%s", "main"]),
        b"Second\nFirst\n"
    );
}

#[test]
fn a_commit_already_made_on_the_parent_is_adopted_and_a_moved_tip_is_refused() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let t1 = tree("a.txt", "one");
    let t2 = tree("b.txt", "two");
    let t3 = tree("c.txt", "three");
    let first = at(paper.commit("main", None, &t1, "First").unwrap());
    assert_eq!(at(paper.commit("main", None, &t1, "First").unwrap()), first);
    let second = at(paper
        .commit("main", Some(&first), &t2, "Second\n\nThe edition's record.")
        .unwrap());
    assert_eq!(
        at(paper
            .commit("main", Some(&first), &t2, "Second\n\nA retry.")
            .unwrap()),
        second
    );
    for (parent, contents, message) in [
        (Some(first.as_str()), &t3, "Third"),
        (Some(first.as_str()), &t2, "Other"),
        (None, &t1, "First"),
        (None, &t2, "Second"),
    ] {
        assert!(matches!(
            paper.commit("main", parent, contents, message).unwrap(),
            Committed::Moved { tip: Some(tip) } if tip == second
        ));
        assert_eq!(paper.tip("main").unwrap(), Some(second.clone()));
    }
    assert_eq!(git(&world, &["rev-list", "--count", "main"]), b"2\n");
}

#[test]
fn a_signed_tip_with_the_parent_and_subject_is_adopted_whatever_tree_it_holds() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap());
    let earlier = at(paper
        .commit(
            "main",
            Some(&first),
            &tree("README.md", "An earlier text"),
            "Edition of 2026-10-15\n",
        )
        .unwrap());
    assert_eq!(
        at(paper
            .commit(
                "main",
                Some(&first),
                &tree("README.md", "A revised text"),
                "Edition of 2026-10-15\n",
            )
            .unwrap()),
        earlier
    );
    assert_eq!(paper.tip("main").unwrap(), Some(earlier));
    assert_eq!(git(&world, &["rev-list", "--count", "main"]), b"2\n");
}

#[test]
fn an_unsigned_or_foreign_tip_with_the_parent_and_subject_but_another_tree_is_refused() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap());
    let staged = at(paper
        .commit("side", None, &tree("README.md", "A hand's text"), "Side")
        .unwrap());
    let unsigned = String::from_utf8(git(
        &world,
        &[
            "-c",
            "user.name=Hand",
            "-c",
            "user.email=hand@example.invalid",
            "commit-tree",
            "--no-gpg-sign",
            &format!("{staged}^{{tree}}"),
            "-p",
            &first,
            "-m",
            "Edition of 2026-10-15",
        ],
    ))
    .unwrap();
    let unsigned = unsigned.trim().to_string();
    git(
        &world,
        &["update-ref", "refs/heads/main", &unsigned, &first],
    );
    let revised = tree("README.md", "A revised text");
    assert!(matches!(
        paper.commit("main", Some(&first), &revised, "Edition of 2026-10-15\n").unwrap(),
        Committed::Moved { tip: Some(tip) } if tip == unsigned
    ));
    git(
        &world,
        &["update-ref", "refs/heads/main", &first, &unsigned],
    );

    let other = World::new();
    gazette_fakes::rad::write_ssh_key(&world.rad_home, &other.agent.public_key);
    let mut config = world.config();
    config.agent = other.agent.socket.clone();
    let other_paper = Paper::open_with(&config, world.fake_env()).unwrap();
    let foreign = at(other_paper
        .commit(
            "main",
            Some(&first),
            &tree("README.md", "Another signer's text"),
            "Edition of 2026-10-15\n",
        )
        .unwrap());
    assert!(matches!(
        paper.commit("main", Some(&first), &revised, "Edition of 2026-10-15\n").unwrap(),
        Committed::Moved { tip: Some(tip) } if tip == foreign
    ));
    assert_eq!(paper.tip("main").unwrap(), Some(foreign));
}

#[test]
fn a_push_moves_one_branch_at_the_remote_and_reports_a_refusal() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let main = at(paper
        .commit("main", None, &tree("record.json", "{}"), "Record")
        .unwrap());
    let pages = at(paper
        .commit("pages", None, &tree("index.html", "An edition"), "Publish")
        .unwrap());
    assert_eq!(paper.push("main").unwrap(), Push::Pushed);
    assert_eq!(world.target.commits("main"), vec![main]);
    assert!(world.target.commits("pages").is_empty());
    assert_eq!(paper.push("pages").unwrap(), Push::Pushed);
    assert_eq!(world.target.commits("pages"), vec![pages.clone()]);
    assert_eq!(world.target.releases(), 1);

    world.target.refuse_push(true);
    at(paper
        .commit(
            "pages",
            Some(&pages),
            &tree("index.html", "The next edition"),
            "Publish again",
        )
        .unwrap());
    let error = paper.push("pages").unwrap_err().to_string();
    assert!(error.contains("refused the push"), "{error}");
    assert_eq!(world.target.commits("pages"), vec![pages]);
    assert_eq!(world.target.releases(), 1);
}

fn node_git(world: &World, args: &[&str]) -> String {
    let output = Command::new(world.bin.join("git"))
        .arg("-C")
        .arg(&world.target.record)
        .args([
            "-c",
            "user.name=Hand",
            "-c",
            "user.email=hand@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    String::from_utf8(succeeded(&output).stdout.clone())
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn a_push_onto_a_node_branch_that_moved_away_is_rejected_with_the_reason() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap());
    assert_eq!(paper.push("main").unwrap(), Push::Pushed);
    let empty = node_git(&world, &["mktree"]);
    let foreign = node_git(
        &world,
        &["commit-tree", &empty, "-p", &first, "-m", "Foreign"],
    );
    node_git(&world, &["update-ref", "refs/heads/main", &foreign, &first]);
    at(paper
        .commit("main", Some(&first), &tree("b.txt", "two"), "Second")
        .unwrap());
    assert_eq!(
        paper.push("main").unwrap(),
        Push::Rejected("fetch first".into())
    );
    assert_eq!(world.target.commits("main"), [foreign.clone(), first]);

    let side = at(paper
        .commit("side", None, &tree("c.txt", "three"), "Side")
        .unwrap());
    assert_eq!(paper.push("side").unwrap(), Push::Pushed);
    node_git(&world, &["update-ref", "refs/heads/main", &side, &foreign]);
    assert_eq!(
        paper.push("main").unwrap(),
        Push::Rejected("non-fast-forward".into())
    );
    assert_eq!(world.target.commits("main"), [side]);
}

#[test]
fn open_refuses_a_clone_without_the_rad_remote_and_a_key_the_agent_lacks() {
    let world = World::new();
    git(&world, &["remote", "remove", "rad"]);
    let error = Paper::open_with(&world.config(), world.fake_env())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("rad remote"), "{error}");
    git(
        &world,
        &[
            "remote",
            "add",
            "rad",
            world.target.record.to_str().unwrap(),
        ],
    );

    let other = World::new();
    gazette_fakes::rad::write_ssh_key(&world.rad_home, &other.agent.public_key);
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let error = paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap_err()
        .to_string();
    assert!(error.contains("signing"), "{error}");
    assert!(
        error.contains(world.agent.socket.to_str().unwrap()),
        "{error}"
    );
    assert_eq!(paper.tip("main").unwrap(), None);

    gazette_fakes::rad::write_ssh_key(&world.rad_home, &world.agent.public_key);
    let mut config = world.config();
    config.agent = world.root().join("absent-agent");
    let paper = Paper::open_with(&config, world.fake_env()).unwrap();
    let error = paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap_err()
        .to_string();
    assert!(error.contains("signing"), "{error}");
    assert!(error.contains(config.agent.to_str().unwrap()), "{error}");
    assert_eq!(paper.tip("main").unwrap(), None);
}

#[test]
fn verification_trusts_only_the_gazette_key() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let other = World::new();
    gazette_fakes::rad::write_ssh_key(&world.rad_home, &other.agent.public_key);
    let mut config = world.config();
    config.agent = other.agent.socket.clone();
    let other_paper = Paper::open_with(&config, world.fake_env()).unwrap();
    let sha = at(other_paper
        .commit("main", None, &Tree::new(), "Another signer")
        .unwrap());
    other_paper.verify(&sha).unwrap();
    assert!(paper.verify(&sha).is_err());
    assert!(!world.verify_commit(&sha));
}

#[test]
fn create_initializes_a_vacant_clone_and_preserves_an_occupied_path() {
    let world = World::new();
    let mut config = world.config();
    config.record = world.root().join("new-paper");
    let paper = Paper::create_with(&config, world.fake_env()).unwrap();
    assert_eq!(paper.tip("main").unwrap(), None);
    let sha = at(paper.commit("main", None, &Tree::new(), "First").unwrap());
    paper.verify(&sha).unwrap();
    assert!(Paper::create_with(&config, world.fake_env()).is_err());
    assert_eq!(paper.tip("main").unwrap(), Some(sha));
    assert!(Paper::open_with(&config, world.fake_env()).is_err());
}

#[test]
fn whole_trees_preserve_bytes_and_leave_the_checkout_and_index_alone() {
    let world = World::new();
    let mut env = world.fake_env();
    env.push((
        "RAD_HOME".into(),
        world.root().join("wrong-home").into_os_string(),
    ));
    env.push((
        "SSH_AUTH_SOCK".into(),
        world.root().join("wrong-agent").into_os_string(),
    ));
    let paper = Paper::open_with(&world.config(), env).unwrap();
    std::fs::write(world.record.join("draft.txt"), "a working draft").unwrap();
    git(&world, &["add", "draft.txt"]);
    let index = std::fs::read(world.record.join(".git/index")).unwrap();
    let contents = Tree::from([
        ("nested/edition\t1\n.txt".into(), vec![0, 255, b'\n']),
        (".gitignore".into(), b"ignored.txt\n".to_vec()),
        ("ignored.txt".into(), b"included".to_vec()),
    ]);
    let sha = at(paper.commit("main", None, &contents, "First").unwrap());
    assert_eq!(paper.files(&sha).unwrap(), contents);
    assert_eq!(
        std::fs::read(world.record.join("draft.txt")).unwrap(),
        b"a working draft"
    );
    assert_eq!(
        std::fs::read(world.record.join(".git/index")).unwrap(),
        index
    );
    assert!(!world.record.join("ignored.txt").exists());

    let empty = at(paper
        .commit("main", Some(&sha), &Tree::new(), "An empty edition")
        .unwrap());
    assert_eq!(paper.files(&empty).unwrap(), Tree::new());
}

#[test]
fn a_tree_of_many_files_is_written_and_read_back_by_a_fixed_number_of_git_processes() {
    use std::os::unix::fs::PermissionsExt;

    let world = World::new();
    let real_git = world.bin.join("real-git");
    std::fs::rename(world.bin.join("git"), &real_git).unwrap();
    let calls = world.root().join("git-calls");
    let quote =
        |path: &std::path::Path| format!("'{}'", path.to_str().unwrap().replace('\'', "'\"'\"'"));
    std::fs::write(
        world.bin.join("git"),
        format!(
            "#!/bin/sh\necho git >> {}\nexec {} \"$@\"\n",
            quote(&calls),
            quote(&real_git)
        ),
    )
    .unwrap();
    std::fs::set_permissions(
        world.bin.join("git"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let count = || {
        std::fs::read_to_string(&calls)
            .map(|calls| calls.lines().count())
            .unwrap_or(0)
    };
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let mut contents: Tree = (0..500)
        .map(|number| {
            (
                format!("editions/{number:03}/article.json"),
                format!("{{\"story\": {number}}}\n").into_bytes(),
            )
        })
        .collect();
    contents.insert("empty.txt".into(), Vec::new());
    contents.insert(
        "assets/mark.bin".into(),
        (0..=255u8).cycle().take(70_000).collect(),
    );
    contents.insert("assets/mixed.txt".into(), b"line\r\n\0\nend".to_vec());
    contents.insert("assets/copy.txt".into(), b"line\r\n\0\nend".to_vec());
    let before = count();
    let sha = at(paper.commit("main", None, &contents, "Many files").unwrap());
    assert_eq!(paper.files(&sha).unwrap(), contents);
    let processes = count() - before;
    assert!(processes < 20, "{processes} git processes for 504 files");
    paper.verify(&sha).unwrap();
}

#[test]
fn conflicting_tree_paths_are_named_and_refused_without_writing_blobs_or_moving_the_tip() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper.commit("main", None, &Tree::new(), "First").unwrap());
    let before = objects(&world);
    let contents = Tree::from([
        ("a".into(), b"a file".to_vec()),
        ("a-b".into(), b"another file".to_vec()),
        ("a/b".into(), b"a conflicting file".to_vec()),
    ]);
    let error = paper
        .commit("main", Some(&first), &contents, "Second")
        .unwrap_err()
        .to_string();
    assert!(error.contains("a/b"), "{error}");
    assert_eq!(paper.tip("main").unwrap(), Some(first));
    assert_eq!(objects(&world), before);
}

#[test]
fn malformed_tree_paths_are_named_and_refused_without_writing_blobs_or_moving_the_tip() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper.commit("main", None, &Tree::new(), "First").unwrap());
    let before = objects(&world);
    for name in [
        "a//b", "a/", "", "/a", "./a", "a/./b", "a/../b", "a/.git/b", "a\0b",
    ] {
        let contents = Tree::from([
            ("0-valid.txt".into(), b"a fresh blob".to_vec()),
            (name.into(), b"an invalid path".to_vec()),
        ]);
        let error = paper
            .commit("main", Some(&first), &contents, "Second")
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("{name:?}")), "{error}");
        assert_eq!(paper.tip("main").unwrap(), Some(first.clone()));
        assert_eq!(objects(&world), before);
    }
}

#[test]
fn commits_preserve_bytes_with_text_attributes_and_line_ending_configuration() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    git(&world, &["config", "core.autocrlf", "true"]);
    git(&world, &["config", "core.eol", "lf"]);
    std::fs::write(world.record.join(".git/info/attributes"), "* text\n").unwrap();
    let contents = Tree::from([
        (".gitattributes".into(), b"* text\n".to_vec()),
        ("a.txt".into(), b"x\r\n".to_vec()),
    ]);
    let sha = at(paper.commit("main", None, &contents, "First").unwrap());
    assert_eq!(paper.files(&sha).unwrap(), contents);
    assert_eq!(
        at(paper.commit("main", None, &contents, "First").unwrap()),
        sha
    );
    paper.verify(&sha).unwrap();
}

#[test]
fn a_merge_tip_is_refused_even_when_its_first_parent_tree_and_subject_match() {
    let world = World::new();
    let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
    let first = at(paper
        .commit("main", None, &tree("a.txt", "one"), "First")
        .unwrap());
    let contents = tree("b.txt", "two");
    let side = at(paper.commit("side", None, &contents, "Side").unwrap());
    let tree_id =
        String::from_utf8(git(&world, &["rev-parse", &format!("{side}^{{tree}}")])).unwrap();
    let merge = String::from_utf8(git(
        &world,
        &[
            "-c",
            "user.name=Gazette",
            "-c",
            "user.email=gazette@weforge.build",
            "commit-tree",
            tree_id.trim(),
            "-p",
            &first,
            "-p",
            &side,
            "-m",
            "Merge",
        ],
    ))
    .unwrap();
    let merge = merge.trim();
    git(&world, &["update-ref", "refs/heads/main", merge, &first]);
    assert!(matches!(
        paper.commit("main", Some(&first), &contents, "Merge").unwrap(),
        Committed::Moved { tip: Some(tip) } if tip == merge
    ));
    assert_eq!(paper.tip("main").unwrap().as_deref(), Some(merge));
}

#[test]
fn a_ref_change_during_commit_is_adopted_or_reported_without_overwriting_it() {
    use std::os::unix::fs::PermissionsExt;

    for same_commit in [true, false] {
        let world = World::new();
        let paper = Paper::open_with(&world.config(), world.fake_env()).unwrap();
        let first = at(paper
            .commit("main", None, &tree("a.txt", "one"), "First")
            .unwrap());
        let second = at(paper
            .commit("main", Some(&first), &tree("b.txt", "two"), "Second")
            .unwrap());
        git(&world, &["update-ref", "refs/heads/main", &first, &second]);

        let real_git = world.bin.join("real-git");
        std::fs::rename(world.bin.join("git"), &real_git).unwrap();
        let quote = |path: &std::path::Path| {
            format!("'{}'", path.to_str().unwrap().replace('\'', "'\"'\"'"))
        };
        std::fs::write(world.bin.join("git"), format!(
            "#!/bin/sh\nfor arg do\n  if test \"$arg\" = update-ref && test -s \"$PAPER_RACE_READY\"; then\n    {} -C {} update-ref refs/heads/main \"$PAPER_RACE_TIP\" || exit 1\n    : > \"$PAPER_RACE_READY\"\n  fi\ndone\nexec {} \"$@\"\n",
            quote(&real_git), quote(&world.record), quote(&real_git)
        )).unwrap();
        std::fs::set_permissions(
            world.bin.join("git"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let marker = world.root().join("race-ready");
        std::fs::write(&marker, "ready").unwrap();
        let mut env = world.fake_env();
        env.push(("PAPER_RACE_READY".into(), marker.clone().into_os_string()));
        env.push(("PAPER_RACE_TIP".into(), second.clone().into()));
        let racing = Paper::open_with(&world.config(), env).unwrap();
        let (contents, message) = if same_commit {
            (tree("b.txt", "two"), "Second")
        } else {
            (tree("c.txt", "three"), "Third")
        };
        let result = racing
            .commit("main", Some(&first), &contents, message)
            .unwrap();
        if same_commit {
            assert_eq!(at(result), second);
        } else {
            assert!(matches!(result, Committed::Moved { tip: Some(tip) } if tip == second));
        }
        assert_eq!(
            std::fs::read(&marker).unwrap(),
            b"",
            "the ref changed at update-ref"
        );
        assert_eq!(paper.tip("main").unwrap(), Some(second));
        assert_eq!(git(&world, &["rev-list", "--count", "main"]), b"2\n");
    }
}
