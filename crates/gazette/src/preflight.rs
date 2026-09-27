//! What a cycle checks before it claims its ID: the Gazette identity in
//! `RAD_HOME` and every bound harness on `PATH`.

use crate::bindings::Bindings;
use crate::config::Config;
use crate::error::{Context, Error, Result};
use std::process::Command;

pub fn check(config: &Config, bindings: &Bindings) -> Result<()> {
    identity(config)?;
    bindings.require_harnesses(std::env::var_os("PATH").as_deref())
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
    let output = Command::new("rad")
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
