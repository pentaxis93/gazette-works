//! Configuration and the checks made before a day is claimed.

mod support;

use std::fs;
use support::{World, stderr};

#[test]
fn unknown_configuration_keys_and_tables_are_refused() {
    let world = World::new();
    let with_key = world.config_text().replace(
        "public_base_url",
        "release_root = \"/var/www/gazette\"\npublic_base_url",
    );
    world.write_config(&with_key);
    let output = world.day("2026-10-15");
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
    let output = world.day("2026-10-15");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("agents"), "{}", stderr(&output));
}

#[test]
fn a_configuration_without_the_craft_is_refused_before_a_day_is_claimed() {
    let world = World::new();
    let text = world.config_text();
    let table = text
        .find("\n[craft]\n")
        .expect("the configuration names a craft");
    world.write_config(&text[..table + 1]);
    let output = world.day("2026-10-15");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("craft.path"),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
}

#[test]
fn a_missing_harness_fails_before_the_day_is_claimed() {
    let world = World::new();
    fs::remove_file(world.bin.join("claude")).unwrap();
    let output = world.day("2026-10-15");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("claude"), "{}", stderr(&output));
    assert!(!world.newsroom.exists());
}

#[test]
fn rad_home_must_hold_the_gazette_identity() {
    let world = World::new();
    gazette_fakes::rad::write_profile(&world.rad_home, support::DID, "Someone");
    let output = world.day("2026-10-15");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("alias"), "{}", stderr(&output));
    gazette_fakes::rad::write_profile(&world.rad_home, "did:key:z6MkAnotherIdentity", "Gazette");
    let output = world.day("2026-10-15");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("did:key:z6MkAnotherIdentity"),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
}

#[test]
fn a_capture_is_refused_unless_the_site_is_a_trial() {
    let world = World::new();
    let capture = world.root().join("capture");
    let output = world.gazette(&[
        "day",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        "2026-10-15",
        "--capture",
        capture.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output)
            .contains("a day from a capture runs only in a trial; set publication.trial = true"),
        "{}",
        stderr(&output)
    );
    assert!(!world.newsroom.exists());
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
