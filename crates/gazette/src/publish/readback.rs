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
    let sources_page = release.sources_page();
    let sources_page = if release.files.contains_key(&sources_page) {
        &sources_page
    } else {
        &release.manifest.article
    };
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
            Ok(fetched) if path == sources_page && source_urls(&fetched.body) != links => {
                return Readback::Mismatch(format!("{url} links different sources"));
            }
            Ok(fetched) if fetched.body != *bytes => {
                return Readback::Mismatch(format!("{url} serves different bytes"));
            }
            Ok(_) => {}
        }
    }
    Readback::Verified(OffsetDateTime::now_utc())
}
