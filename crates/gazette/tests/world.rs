mod support;

use support::{DID, World, succeeded};

#[test]
fn the_world_puts_the_fakes_and_git_on_a_private_path() {
    let world = World::new();
    for name in ["codex", "claude", "rad", "git", "ssh-keygen", "ssh-add"] {
        assert!(world.bin.join(name).exists(), "{name}");
    }
    let rad = std::process::Command::new(world.bin.join("rad"))
        .args(["self", "--did"])
        .env("RAD_HOME", &world.rad_home)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&rad.stdout).trim(), DID);
    let help = String::from_utf8(succeeded(&world.gazette(&["--help"])).stdout.clone()).unwrap();
    for command in ["day", "abandon", "inspect", "capture", "render"] {
        assert!(
            help.lines()
                .any(|line| line.trim_start().starts_with(command)),
            "{command}: {help}"
        );
    }
    for retired in ["cycle", "decide"] {
        assert!(
            !help
                .lines()
                .any(|line| line.trim_start().starts_with(retired)),
            "{retired}: {help}"
        );
    }
    assert_eq!(world.config().seed.node_id, gazette_fakes::seed::NODE_ID);
}

#[test]
fn the_world_signs_and_verifies_a_commit_with_its_agent() {
    let world = World::new();
    let signing_key = format!("user.signingkey=key::{}", world.agent.public_key);
    let output = std::process::Command::new(world.bin.join("git"))
        .current_dir(&world.record)
        .args([
            "-c",
            "user.name=Gazette",
            "-c",
            "user.email=gazette@weforge.build",
            "-c",
            "gpg.format=ssh",
            "-c",
            &signing_key,
            "commit",
            "--allow-empty",
            "-S",
            "-m",
            "Record the edition",
        ])
        .env("PATH", &world.bin)
        .env("SSH_AUTH_SOCK", &world.agent.socket)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", support::stderr(&output));
    assert!(world.verify_commit("HEAD"));
    assert_eq!(world.config().record, world.record);
    assert_eq!(world.config().agent, world.agent.socket);
}
