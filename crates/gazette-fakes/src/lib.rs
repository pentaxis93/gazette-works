//! Test doubles for Gazette's edges. The `gazette-fakes` binary plays `codex`,
//! `claude`, `rad` and `ssh` according to the name it is run as; the library
//! serves the seed and the public site in process.

pub mod harness;
pub mod host;
pub mod http;
pub mod rad;
pub mod seed;
pub mod site;
pub mod target;
pub mod tls;
pub mod tools;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Names the directory where fakes read plans and faults and write journals.
pub const STATE: &str = "GAZETTE_FAKE_STATE";
/// Names the fake publication host's release root.
pub const TARGET: &str = "GAZETTE_FAKE_TARGET";

/// A valid one-pixel greyscale-and-alpha PNG.
pub const ONE_PIXEL_PNG: [u8; 68] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xb5, 0x1c, 0x0c,
    0x02, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0xf8, 0x0f, 0x00,
    0x01, 0x05, 0x01, 0x01, 0x27, 0x18, 0xe3, 0x66, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
    0xae, 0x42, 0x60, 0x82,
];

pub(crate) fn state_dir() -> Option<PathBuf> {
    std::env::var_os(STATE).map(PathBuf::from)
}

pub(crate) fn append_line(path: &Path, value: &serde_json::Value) -> std::io::Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{value}")
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
