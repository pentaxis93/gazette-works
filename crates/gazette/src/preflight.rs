//! The Gazette identity, running node, unlocked signing key, bound harnesses
//! and the confinement they run in.

use crate::bindings::Bindings;
use crate::config::Config;
use crate::error::{Context, Error, Result};
use std::process::Command;

pub fn check(config: &Config, bindings: &Bindings) -> Result<()> {
    identity(config)?;
    node(config)?;
    agent(config)?;
    bindings.require_harnesses(std::env::var_os("PATH").as_deref())?;
    let scratch = config
        .newsroom
        .parent()
        .ok_or_else(|| Error::new("the newsroom path needs a parent directory"))?;
    crate::sandbox::probe(scratch)
}

fn node(config: &Config) -> Result<()> {
    let output = crate::git::rad()
        .args(["node", "status"])
        .env("RAD_HOME", &config.rad_home)
        .output()
        .context(|| "rad cannot be started; install it on PATH".to_string())?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "rad node status failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    if !String::from_utf8_lossy(&output.stdout).contains("Node is running") {
        return Err(Error::new(format!(
            "Gazette's node is not running under RAD_HOME {}; start it",
            config.rad_home.display()
        )));
    }
    Ok(())
}

fn agent(config: &Config) -> Result<()> {
    if !config.agent.exists() {
        return Err(Error::new(format!(
            "the signing agent socket {} does not exist",
            config.agent.display()
        )));
    }
    let key = rad(config, "--ssh-key")?;
    let output = Command::new("ssh-add")
        .arg("-L")
        .env("SSH_AUTH_SOCK", &config.agent)
        .output()
        .context(|| "ssh-add cannot be started; install it on PATH".to_string())?;
    // ssh-add exits 1 when the agent holds no keys and 2 when it cannot be reached.
    if output.status.code() == Some(2) {
        return Err(Error::new(format!(
            "cannot reach the signing agent at {}: {}",
            config.agent.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let mut fields = key.split_whitespace();
    let expected = (fields.next(), fields.next());
    let holds_key = expected.0.is_some()
        && expected.1.is_some()
        && String::from_utf8_lossy(&output.stdout).lines().any(|line| {
            let mut fields = line.split_whitespace();
            (fields.next(), fields.next()) == expected
        });
    if !output.status.success() || !holds_key {
        return Err(Error::new(format!(
            "the signing agent at {} does not hold Gazette's key {key}",
            config.agent.display()
        )));
    }
    Ok(())
}

fn identity(config: &Config) -> Result<()> {
    if !config.rad_home.is_dir() {
        return Err(Error::new(format!(
            "RAD_HOME {} does not exist",
            config.rad_home.display()
        )));
    }
    let did = rad(config, "--did")?;
    if did != config.public_key {
        return Err(Error::new(format!(
            "RAD_HOME {} holds {did}, not the configured {}",
            config.rad_home.display(),
            config.public_key
        )));
    }
    let alias = rad(config, "--alias")?;
    if alias != "Gazette" || alias != config.alias {
        return Err(Error::new(format!(
            "the identity in RAD_HOME has the alias {alias:?}; Gazette's identity and identity.alias must both be Gazette"
        )));
    }
    Ok(())
}

fn rad(config: &Config, flag: &str) -> Result<String> {
    let output = crate::git::rad()
        .args(["self", flag])
        .env("RAD_HOME", &config.rad_home)
        .output()
        .context(|| "rad cannot be started; install it on PATH".to_string())?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "rad self {flag} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
