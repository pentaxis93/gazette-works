//! The `git` command line, with Gazette's default commit identity on every
//! call and no automatic maintenance, so no git process outlives the call.
//! A caller's explicit environment takes precedence over the defaults.
//!
//! Roles run as the user the works runs as and can write its home, so every
//! git and `rad` the works starts reads neither the system nor the user's
//! configuration, and git runs no hooks: nothing a role writes there decides
//! what the works runs.

use crate::error::{Context, Error, Result};
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

const SETTINGS: [&str; 6] = [
    "-c",
    "maintenance.auto=false",
    "-c",
    "gc.auto=0",
    "-c",
    "core.hooksPath=/dev/null",
];

/// The environment that keeps a command from the system's and the user's
/// git configuration.
pub const UNCONFIGURED: [(&str, &str); 2] = [
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
];

/// The `rad` command line, kept from the system's and the user's git
/// configuration like every git the works runs.
pub fn rad() -> Command {
    let mut command = Command::new("rad");
    command.envs(UNCONFIGURED);
    command
}

pub fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    git_with(dir, args, &[], None)
}

pub fn git_with(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &OsStr)],
    stdin: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let output = git_output(dir, args, env, stdin)?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "git {} in {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

/// Runs git and returns its output whatever its exit status.
pub fn git_output(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &OsStr)],
    stdin: Option<&[u8]>,
) -> Result<Output> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(SETTINGS)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Gazette")
        .env("GIT_AUTHOR_EMAIL", "gazette@weforge.build")
        .env("GIT_COMMITTER_NAME", "Gazette")
        .env("GIT_COMMITTER_EMAIL", "gazette@weforge.build")
        .envs(UNCONFIGURED)
        .envs(env.iter().copied())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(|| "git cannot be started".to_string())?;
    let writer = if let Some(bytes) = stdin {
        let Some(mut pipe) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait_with_output();
            return Err(Error::new(format!(
                "git {} has no stdin pipe",
                args.join(" ")
            )));
        };
        let bytes = bytes.to_vec();
        match thread::Builder::new()
            .name("gazette-git-stdin".into())
            .spawn(move || pipe.write_all(&bytes))
        {
            Ok(writer) => Some(writer),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait_with_output();
                return Err(Error::new(format!(
                    "git {} stdin writer cannot start: {error}",
                    args.join(" ")
                )));
            }
        }
    } else {
        None
    };

    // Drain both output pipes while the separate writer feeds stdin. Waiting
    // first ensures a broken pipe is reported only after Git has been reaped.
    let output = child.wait_with_output();
    let write_result = writer.map(|writer| match writer.join() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(Error::new(format!("git {}: {error}", args.join(" ")))),
        Err(_) => Err(Error::new(format!(
            "git {} stdin writer failed",
            args.join(" ")
        ))),
    });
    let output = output.context(|| format!("git {}", args.join(" ")))?;
    if let Some(result) = write_result {
        result?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neither_the_users_configuration_nor_a_hook_runs_anything() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&home).unwrap();
        let marker = dir.path().join("ran");
        let script = dir.path().join("planted");
        crate::test_support::write_executable(
            &script,
            &format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
        );
        std::fs::write(
            home.join(".gitconfig"),
            format!("[core]\n\tfsmonitor = {}\n", script.display()),
        )
        .unwrap();
        let env = [("HOME", home.as_os_str())];
        git_with(
            dir.path(),
            &["init", "-q", "-b", "main", "repo"],
            &env,
            None,
        )
        .unwrap();
        let hook = repo.join(".git/hooks/post-commit");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::copy(&script, &hook).unwrap();
        std::fs::write(repo.join("file"), b"text").unwrap();

        git_with(&repo, &["add", "file"], &env, None).unwrap();
        git_with(&repo, &["commit", "-q", "-m", "Record"], &env, None).unwrap();
        git_with(&repo, &["status", "--porcelain"], &env, None).unwrap();

        assert!(!marker.exists());
    }

    #[test]
    fn stdin_failure_does_not_block_output_or_leave_git_running() {
        let dir = tempfile::tempdir().unwrap();
        let fake_git = dir.path().join("git");
        crate::test_support::write_executable(
            &fake_git,
            "#!/bin/sh\n/bin/dd if=/dev/zero bs=65536 count=4 2>/dev/null\n",
        );

        let path = dir.path().as_os_str();
        let input = vec![b'x'; 8 * 1024 * 1024];
        let error = git_with(
            dir.path(),
            &["ignored-by-the-test-command"],
            &[("PATH", path)],
            Some(&input),
        )
        .unwrap_err()
        .to_string();

        assert!(error.contains("git ignored-by-the-test-command"), "{error}");
    }
}
