//! The publication host: `ssh <destination> gazette-publish inspect|activate`.

use crate::error::{Context, Error, Result};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const HOST_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct Host {
    program: OsString,
    destination: String,
    env: Vec<(OsString, OsString)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    InFlight,
    Target {
        initialized: bool,
        current: Option<String>,
        releases: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activation {
    InFlight,
    Reported,
    Refused(String),
    /// No report arrived; the activation may or may not have happened.
    Unanswered(String),
}

/// The host's report; fields Gazette does not use are ignored.
#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    in_flight: bool,
    initialized: Option<bool>,
    current: Option<String>,
    releases: Option<Vec<String>>,
    error: Option<String>,
}

struct Answer {
    status: Option<ExitStatus>,
    stdout: Vec<u8>,
    stderr: String,
}

impl Host {
    pub fn new(destination: &str) -> Self {
        Self::with_program("ssh", destination, Vec::new())
    }

    /// A host reached through `program`, with `env` added to its environment.
    pub fn with_program(
        program: impl Into<OsString>,
        destination: &str,
        env: Vec<(OsString, OsString)>,
    ) -> Self {
        Self {
            program: program.into(),
            destination: destination.to_string(),
            env,
        }
    }

    pub fn inspect(&self) -> Result<Inspection> {
        let answer = self.call(&["inspect"], &[])?;
        let Some(status) = answer.status else {
            return Err(Error::new(
                "the publication host did not answer inspect within 30 seconds",
            ));
        };
        let report: Report = serde_json::from_slice(&answer.stdout).map_err(|_| {
            Error::new(format!(
                "the publication host gave no inspect report ({status}): {}",
                answer.stderr
            ))
        })?;
        if report.in_flight {
            return Ok(Inspection::InFlight);
        }
        if !status.success() {
            return Err(Error::new(format!(
                "the publication host refused inspect: {}",
                report.error.unwrap_or(answer.stderr)
            )));
        }
        let (Some(initialized), Some(mut releases)) = (report.initialized, report.releases) else {
            return Err(Error::new(
                "the publication host's inspect report lacks initialized or releases",
            ));
        };
        if releases.iter().any(|release| !release_id(release))
            || report
                .current
                .as_deref()
                .is_some_and(|current| !release_id(current))
        {
            return Err(Error::new(
                "the publication host reported an invalid release ID",
            ));
        }
        releases.sort();
        if releases.iter().collect::<BTreeSet<_>>().len() != releases.len() {
            return Err(Error::new("the publication host reported a release twice"));
        }
        if report
            .current
            .as_ref()
            .is_some_and(|current| !releases.contains(current))
        {
            return Err(Error::new(
                "the publication host's current release is not in its inventory",
            ));
        }
        Ok(Inspection::Target {
            initialized,
            current: report.current,
            releases,
        })
    }

    pub fn activate(
        &self,
        release: &str,
        expect: Option<&str>,
        archive: &[u8],
    ) -> Result<Activation> {
        let mut words = vec!["activate", "--release-id", release];
        match expect {
            None => words.push("--expect-none"),
            Some(current) => words.extend(["--expect-current", current]),
        }
        let answer = self.call(&words, archive)?;
        let Some(status) = answer.status else {
            return Ok(Activation::Unanswered(
                "the publication host did not answer within 30 seconds".into(),
            ));
        };
        Ok(match serde_json::from_slice::<Report>(&answer.stdout) {
            Err(_) => Activation::Unanswered(format!(
                "the publication host sent no report ({status}): {}",
                answer.stderr
            )),
            Ok(report) if report.in_flight => Activation::InFlight,
            Ok(_) if status.success() => Activation::Reported,
            Ok(report) => Activation::Refused(report.error.unwrap_or(answer.stderr)),
        })
    }

    fn call(&self, words: &[&str], stdin: &[u8]) -> Result<Answer> {
        self.call_with_limit(words, stdin, HOST_LIMIT)
    }

    fn call_with_limit(&self, words: &[&str], stdin: &[u8], limit: Duration) -> Result<Answer> {
        let mut child = Command::new(&self.program)
            .arg(&self.destination)
            .arg("gazette-publish")
            .args(words)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context(|| format!("{} cannot be started", self.program.to_string_lossy()))?;
        let deadline = Instant::now() + limit;
        let mut input = child.stdin.take().expect("stdin is piped");
        let bytes = stdin.to_vec();
        let (writer_tx, writer_rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = input.write_all(&bytes);
            let _ = writer_tx.send(());
        });
        let mut output = child.stdout.take().expect("stdout is piped");
        let (output_tx, output_rx) = mpsc::channel();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = output.read_to_end(&mut bytes);
            let _ = output_tx.send(bytes);
        });
        let mut errors = child.stderr.take().expect("stderr is piped");
        let (error_tx, error_rx) = mpsc::channel();
        thread::spawn(move || {
            let mut text = String::new();
            let _ = errors.read_to_string(&mut text);
            let _ = error_tx.send(text);
        });

        let mut status = None;
        let mut output = None;
        let mut error = None;
        let mut writer_done = false;
        while Instant::now() < deadline {
            if status.is_none() {
                status = child
                    .try_wait()
                    .context(|| "cannot wait for ssh".to_string())?;
            }
            if output.is_none() {
                output = output_rx.try_recv().ok();
            }
            if error.is_none() {
                error = error_rx.try_recv().ok();
            }
            if !writer_done {
                writer_done = writer_rx.try_recv().is_ok();
            }
            if status.is_some() && output.is_some() && error.is_some() && writer_done {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if status.is_none() {
            let _ = child.kill();
            status = child.wait().ok();
        }
        let complete = status.is_some() && output.is_some() && error.is_some() && writer_done;
        let stdout = output.unwrap_or_default();
        let stderr = error.unwrap_or_default().trim().to_string();
        Ok(Answer {
            status: complete.then_some(status).flatten(),
            stdout,
            stderr,
        })
    }
}

fn release_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_collection_obeys_the_host_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("ssh");
        crate::test_support::write_executable(
            &program,
            "#!/bin/sh\n(sleep 2) &\nprintf '{\\\"initialized\\\":true,\\\"releases\\\":[]}'\nexit 0\n",
        );
        let host = Host::with_program(&program, "target", Vec::new());

        let started = Instant::now();
        let answer = host
            .call_with_limit(&["inspect"], &[], Duration::from_millis(100))
            .unwrap();

        assert!(answer.status.is_none());
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
