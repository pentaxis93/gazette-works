//! Reads every file of a release back from the public site over HTTPS.

use super::release::{Release, source_urls};
use crate::http;
use time::OffsetDateTime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readback {
    Verified(OffsetDateTime),
    /// The site serves different or missing bytes.
    Mismatch(String),
    /// The readback could not be completed.
    Unverifiable(String),
}

pub fn readback(client: &reqwest::blocking::Client, base_url: &str, release: &Release) -> Readback {
    let links = release.source_urls();
    for (path, bytes) in &release.files {
        let url = format!("{base_url}/{path}");
        match http::get(client, &url) {
            Err(problem) => return Readback::Unverifiable(format!("{url}: {problem}")),
            Ok(fetched) if fetched.status == 404 => {
                return Readback::Mismatch(format!("{url} is missing"));
            }
            Ok(fetched) if fetched.status != 200 => {
                return Readback::Unverifiable(format!("{url} returned HTTP {}", fetched.status));
            }
            Ok(fetched) if fetched.body != *bytes => {
                return Readback::Mismatch(format!("{url} serves different bytes"));
            }
            Ok(fetched) => {
                if *path == release.manifest.article && source_urls(&fetched.body) != links {
                    return Readback::Mismatch(format!("{url} links different sources"));
                }
            }
        }
    }
    Readback::Verified(OffsetDateTime::now_utc())
}
