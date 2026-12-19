//! The node, signing agent and paper must be ready before a day is claimed.

mod support;

use std::fs;
use std::process::Output;
use support::{World, stderr};

const DATE: &str = "2026-10-15";
const OTHER_KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOtherKeyOtherKeyOtherKeyOtherKeyOtherKe gazette";

fn refused(world: &World, output: &Output) {
    assert_eq!(output.status.code(), Some(2), "{}", stderr(output));
    assert!(world.launches().is_empty());
    let record = world.newsroom.join("record.json");
    if record.exists() {
        let record: serde_json::Value = serde_json::from_slice(&fs::read(record).unwrap()).unwrap();
        assert!(record["day"].is_null(), "{record}");
    }
    assert!(!world.newsroom.join("days").join(DATE).exists());
}

#[test]
fn a_stopped_node_is_refused_before_a_day_is_claimed() {
    let world = World::new();
    gazette_fakes::rad::set_node_running(&world.rad_home, false);
    let output = world.day(DATE);
    let message = stderr(&output);
    assert!(message.contains("Node is stopped"), "{message}");
    assert!(message.contains(world.rad_home.to_str().unwrap()));
    refused(&world, &output);
}

#[test]
fn a_node_that_recovers_after_failed_probes_passes_its_check() {
    let world = World::new();
    gazette_fakes::rad::set_node_status_failures(&world.rad_home, &["timeout", "stopped"]);
    let missing_agent = world.root().join("absent.sock");
    world.write_config(&world.config_text().replace(
        world.agent.socket.to_str().unwrap(),
        missing_agent.to_str().unwrap(),
    ));

    let output = world.day(DATE);
    assert!(
        stderr(&output).contains("signing agent socket"),
        "{}",
        stderr(&output)
    );
    refused(&world, &output);
}

#[test]
fn a_node_that_keeps_timing_out_is_refused_with_its_reason() {
    let world = World::new();
    gazette_fakes::rad::set_node_status_failures(&world.rad_home, &["timeout"; 3]);

    let output = world.day(DATE);
    let message = stderr(&output);
    assert!(message.contains("after 3 attempts"), "{message}");
    assert!(
        message.contains("timed out reading from control socket"),
        "{message}"
    );
    refused(&world, &output);
}

#[test]
fn a_stopped_report_does_not_hide_an_earlier_timeout() {
    let world = World::new();
    gazette_fakes::rad::set_node_status_failures(
        &world.rad_home,
        &["timeout", "stopped", "stopped"],
    );

    let output = world.day(DATE);
    let message = stderr(&output);
    assert!(
        message.contains("timed out reading from control socket"),
        "{message}"
    );
    assert!(message.contains("Node is stopped"), "{message}");
    refused(&world, &output);
}

#[test]
fn an_agent_without_gazettes_key_is_refused_naming_the_key() {
    let world = World::new();
    gazette_fakes::rad::write_ssh_key(&world.rad_home, OTHER_KEY);
    let output = world.day(DATE);
    assert!(
        stderr(&output).contains("does not hold Gazette's key"),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains(OTHER_KEY));
    refused(&world, &output);
}

#[test]
fn a_missing_agent_socket_is_refused_naming_the_path() {
    let world = World::new();
    let socket = world.root().join("absent.sock");
    world.write_config(&world.config_text().replace(
        world.agent.socket.to_str().unwrap(),
        socket.to_str().unwrap(),
    ));
    let output = world.day(DATE);
    assert!(
        stderr(&output).contains(socket.to_str().unwrap()),
        "{}",
        stderr(&output)
    );
    refused(&world, &output);
}

#[test]
fn an_agent_that_cannot_be_reached_is_refused_naming_the_path() {
    for name in ["agent.sock".to_string(), "s".repeat(120)] {
        let world = World::new();
        let socket = world.root().join(name);
        fs::write(&socket, "not a socket").unwrap();
        world.write_config(&world.config_text().replace(
            world.agent.socket.to_str().unwrap(),
            socket.to_str().unwrap(),
        ));
        let output = world.day(DATE);
        assert!(
            stderr(&output).contains(&format!(
                "cannot reach the signing agent at {}: ",
                socket.display()
            )),
            "{}",
            stderr(&output)
        );
        assert!(
            !stderr(&output).contains("does not hold"),
            "{}",
            stderr(&output)
        );
        refused(&world, &output);
    }
}

#[test]
fn a_missing_record_clone_is_refused_before_a_day_is_claimed() {
    let world = World::new();
    fs::remove_dir_all(&world.record).unwrap();
    let output = world.day(DATE);
    assert!(
        stderr(&output).contains(world.record.to_str().unwrap()),
        "{}",
        stderr(&output)
    );
    refused(&world, &output);
}

#[test]
fn a_signing_key_with_a_different_comment_passes_the_agent_check() {
    let world = World::new();
    let mut fields = world.agent.public_key.split_whitespace();
    let key = format!(
        "{} {} Gazette",
        fields.next().unwrap(),
        fields.next().unwrap()
    );
    gazette_fakes::rad::write_ssh_key(&world.rad_home, &key);
    fs::remove_file(world.bin.join("claude")).unwrap();
    let output = world.day(DATE);
    assert!(stderr(&output).contains("claude"), "{}", stderr(&output));
    refused(&world, &output);
}
