//! Configuration and the checks made before a cycle claims its ID.

mod support;

use std::fs;
use support::{World, stderr};

#[test]
fn unknown_configuration_keys_and_tables_are_refused() {
    let world = World::new();
    let with_key = world.config_text().replace(
        "ssh_destination",
        "release_root = \"/var/www/gazette\"\nssh_destination",
    );
    world.write_config(&with_key);
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("release_root"),
        "{}",
        stderr(&output)
    );
    world.write_config(&format!(
        "{}\n[agents]\nreporter = \"advanced\"\n",
        world.config_text()
    ));
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("agents"), "{}", stderr(&output));
}

#[test]
fn a_missing_harness_fails_before_the_cycle_is_claimed() {
    let world = World::new();
    fs::remove_file(world.bin.join("claude")).unwrap();
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("claude"), "{}", stderr(&output));
    assert!(!world.newsroom.exists());
}

#[test]
fn rad_home_must_hold_the_gazette_identity() {
    let world = World::new();
    gazette_fakes::rad::write_profile(&world.rad_home, support::DID, "Someone");
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("alias"), "{}", stderr(&output));
    gazette_fakes::rad::write_profile(&world.rad_home, "did:key:z6MkAnotherIdentity", "Gazette");
    let output = world.cycle("2026-10-01");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("did:key:z6MkAnotherIdentity"),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
}

#[test]
fn a_cycle_id_outside_the_pattern_is_refused() {
    let world = World::new();
    let output = world.cycle("../escape");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).starts_with("gazette: "),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("../escape"), "{}", stderr(&output));
    assert!(stderr(&output).contains("cycle ID"), "{}", stderr(&output));
}

#[test]
fn the_site_url_and_trial_flag_are_read() {
    let world = World::new();
    let text = world
        .config_text()
        .replace(&world.site.url(), "https://weforge.example.invalid/");
    let config = gazette::config::parse(&text.replace("trial = false\n", "")).unwrap();
    assert_eq!(config.site_url, "https://weforge.example.invalid");
    assert!(!config.trial);
    world.write_config_with(true);
    assert!(world.config().trial);
    let missing = text
        .lines()
        .filter(|line| !line.starts_with("site_url"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        gazette::config::parse(&missing)
            .unwrap_err()
            .to_string()
            .contains("site_url")
    );
}
