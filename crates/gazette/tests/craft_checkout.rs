//! A newsroom run from a configured checkout of the craft, laid out as a
//! plugin, and a newsroom with its own private craft left alone beside it.

mod support;

use gazette::roles::Role;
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
    assert_eq!(
        checkout.log(),
        [format!("File the memo for {DATE}"), "Founding craft".into()]
    );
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
    assert_eq!(
        checkout.log(),
        [format!("File the memo for {DATE}"), "Founding craft".into()]
    );
}
