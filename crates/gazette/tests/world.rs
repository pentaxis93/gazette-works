mod support;

use support::{DID, World, succeeded};

#[test]
fn the_world_puts_the_fakes_and_git_on_a_private_path() {
    let world = World::new();
    for name in ["codex", "claude", "rad", "ssh", "git"] {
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
    assert_eq!(world.config().node_id, gazette_fakes::seed::NODE_ID);
}
