//! Waits for the site to serve a release, then reads every file of it back
//! from the public site over HTTPS.

use super::release::{Manifest, Release, source_urls};
use crate::http;
use crate::json;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

/// How often the site's `release.json` is read while the puller catches up.
const POLL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Await {
    /// The site serves the release.
    Serving,
    /// The site still serves the previous release, or none before the first.
    StillPrevious,
    /// The site serves a release that is neither this one nor the previous one.
    Other(String),
    /// The site's `release.json` could not be read.
    Unreachable(String),
}

/// Reads `/release.json` about once a second until it names `release_id`,
/// for at most `limit`.
pub fn await_release(
    client: &reqwest::blocking::Client,
    base_url: &str,
    release_id: &str,
    previous: Option<&str>,
    limit: Duration,
) -> Await {
    let deadline = Instant::now() + limit;
    loop {
        let waiting = match served(client, base_url) {
            Ok(Some(id)) if id == release_id => return Await::Serving,
            Ok(served) if served.as_deref() == previous => Await::StillPrevious,
            Ok(Some(id)) => return Await::Other(id),
            Ok(None) => Await::Unreachable(format!("{base_url}/release.json is missing")),
            Err(problem) => Await::Unreachable(problem),
        };
        let now = Instant::now();
        if now >= deadline {
            return waiting;
        }
        std::thread::sleep(POLL.min(deadline - now));
    }
}

/// The release the site names, or none when it serves no `release.json`.
fn served(client: &reqwest::blocking::Client, base_url: &str) -> Result<Option<String>, String> {
    let url = format!("{base_url}/release.json");
    let fetched = http::get(client, &url).map_err(|problem| format!("{url}: {problem}"))?;
    match fetched.status {
        404 => Ok(None),
        200 => json::parse::<Manifest>(&fetched.body, &url)
            .map(|manifest| Some(manifest.release_id))
            .map_err(|problem| problem.to_string()),
        status => Err(format!("{url} returned HTTP {status}")),
    }
}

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
    let notebook_page = release.notebook_page();
    let notebook_page = if release.files.contains_key(&notebook_page) {
        &notebook_page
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
            Ok(fetched) if path == notebook_page && source_urls(&fetched.body) != links => {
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
