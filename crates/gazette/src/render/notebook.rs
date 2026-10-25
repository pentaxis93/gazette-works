//! What a notebook page is rendered from: the record on `main` at one commit,
//! and the addresses where a reader opens that record's files.

use crate::paper::Tree;

/// Where the record's files open for a reader: the explorer's page for the
/// repository on Gazette's seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Links {
    /// The repository's ID, beginning `rad:`.
    pub repository: String,
    /// The explorer's page for the repository.
    pub explorer: String,
}

impl Links {
    /// The explorer at `site_url` showing `repository` as the seed at
    /// `seed_url` serves it.
    pub fn new(site_url: &str, seed_url: &str, repository: &str) -> Result<Links, String> {
        let seed = reqwest::Url::parse(seed_url)
            .map_err(|_| format!("the seed address {seed_url} is not a URL"))?;
        let host = seed
            .host_str()
            .ok_or_else(|| format!("the seed address {seed_url} names no host"))?;
        let node = match seed.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_string(),
        };
        Ok(Links {
            repository: repository.to_string(),
            explorer: format!(
                "{}/nodes/{node}/{repository}",
                site_url.trim_end_matches('/')
            ),
        })
    }

    /// The explorer's page for the file at `path` as of `commit`.
    pub fn file(&self, commit: &str, path: &str) -> String {
        format!("{}/tree/{commit}/{path}", self.explorer)
    }
}

/// The record a release renders from.
#[derive(Clone, Copy, Debug)]
pub struct RecordAt<'a> {
    /// `main` at the delivery's parent, before anything the delivery commits.
    pub before: &'a Tree,
    /// `main` at `commit`.
    pub files: &'a Tree,
    /// The commit on `main` the release publishes.
    pub commit: &'a str,
    pub links: &'a Links,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_at_its_commit_on_the_seeds_explorer_page() {
        let links = Links::new(
            "https://explorer.example.invalid/",
            "https://seed.example.invalid/",
            "rad:zGazette",
        )
        .unwrap();
        assert_eq!(
            links.explorer,
            "https://explorer.example.invalid/nodes/seed.example.invalid/rad:zGazette"
        );
        assert_eq!(
            links.file("0123abc", "stories/2026-10-15-a/findings.md"),
            "https://explorer.example.invalid/nodes/seed.example.invalid/rad:zGazette/tree/0123abc/stories/2026-10-15-a/findings.md"
        );
    }

    #[test]
    fn a_seed_on_its_own_port_keeps_the_port() {
        let links = Links::new(
            "https://explorer.example.invalid",
            "http://127.0.0.1:8777",
            "rad:zGazette",
        )
        .unwrap();
        assert_eq!(
            links.explorer,
            "https://explorer.example.invalid/nodes/127.0.0.1:8777/rad:zGazette"
        );
    }

    #[test]
    fn a_seed_address_without_a_host_is_refused() {
        assert!(Links::new("https://explorer.example.invalid", "seed", "rad:z").is_err());
    }
}
