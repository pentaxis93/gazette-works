//! The operator's configuration: the seed, the Gazette identity, the newsroom,
//! the site's origin, the record clone and the checkout of gazette-craft the
//! newsroom reads its craft from. Unknown tables and keys are refused.

use crate::error::{Context, Error, Result};
use crate::observe::SeedIdentity;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub seed: SeedIdentity,
    pub site_url: String,
    pub rad_home: PathBuf,
    pub public_key: String,
    pub alias: String,
    pub newsroom: PathBuf,
    pub public_base_url: String,
    pub record: PathBuf,
    pub agent: PathBuf,
    pub trial: bool,
    /// The checkout of gazette-craft the newsroom reads its craft from.
    pub craft: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    seed: RawSeed,
    identity: RawIdentity,
    newsroom: RawNewsroom,
    publication: RawPublication,
    record: RawRecord,
    /// Read as optional so that a configuration without the table is
    /// refused by the key it lacks.
    craft: Option<RawCraft>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSeed {
    base_url: String,
    node_id: String,
    site_url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIdentity {
    rad_home: PathBuf,
    public_key: String,
    alias: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNewsroom {
    path: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPublication {
    public_base_url: String,
    trial: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRecord {
    path: PathBuf,
    agent: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCraft {
    path: PathBuf,
}

pub fn load(path: &Path) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .context(|| format!("configuration {} cannot be read", path.display()))?;
    parse(&text).map_err(|error| Error::new(format!("configuration {}: {error}", path.display())))
}

pub fn parse(text: &str) -> Result<Config> {
    let raw: Raw = toml::from_str(text).map_err(|error| Error::new(error.message().to_string()))?;
    let craft = raw.craft.ok_or_else(|| {
        Error::new("craft.path must be the absolute path of a checkout of gazette-craft")
    })?;
    Ok(Config {
        seed: SeedIdentity {
            base_url: http_url(&raw.seed.base_url, "seed.base_url")?,
            node_id: nonblank(raw.seed.node_id, "seed.node_id")?,
        },
        site_url: http_url(&raw.seed.site_url, "seed.site_url")?,
        trial: raw.publication.trial.unwrap_or(false),
        rad_home: absolute(raw.identity.rad_home, "identity.rad_home")?,
        public_key: nonblank(raw.identity.public_key, "identity.public_key")?,
        alias: nonblank(raw.identity.alias, "identity.alias")?,
        newsroom: absolute(raw.newsroom.path, "newsroom.path")?,
        public_base_url: https_origin(
            &raw.publication.public_base_url,
            "publication.public_base_url",
        )?,
        record: absolute(raw.record.path, "record.path")?,
        agent: absolute(raw.record.agent, "record.agent")?,
        craft: absolute(craft.path, "craft.path")?,
    })
}

fn nonblank(value: String, key: &str) -> Result<String> {
    if value.trim().is_empty() {
        return Err(Error::new(format!("{key} must be a non-empty string")));
    }
    Ok(value)
}

fn absolute(value: PathBuf, key: &str) -> Result<PathBuf> {
    if !value.is_absolute() {
        return Err(Error::new(format!("{key} must be an absolute path")));
    }
    Ok(value)
}

pub(crate) fn http_url(value: &str, key: &str) -> Result<String> {
    let url = reqwest::Url::parse(value)
        .map_err(|_| Error::new(format!("{key} must be an HTTP or HTTPS URL")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::new(format!("{key} must be an HTTP or HTTPS URL")));
    }
    Ok(value.trim_end_matches('/').to_string())
}

/// An HTTPS origin with no path, query, fragment or credentials, returned
/// without a trailing slash.
pub fn https_origin(value: &str, key: &str) -> Result<String> {
    let refuse = || {
        Error::new(format!(
            "{key} must be an HTTPS origin such as https://gazette.example"
        ))
    };
    let url = reqwest::Url::parse(value).map_err(|_| refuse())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(refuse());
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
[seed]
base_url = "https://seed.example.invalid/"
site_url = "https://weforge.example.invalid/"
node_id = "z6MkReplaceWithExpectedSeedNode"

[identity]
rad_home = "/srv/gazette/radicle"
public_key = "did:key:z6MkReplaceWithGazettePublicKey"
alias = "Gazette"

[newsroom]
path = "/srv/gazette/newsroom"

[publication]
public_base_url = "https://gazette.example.invalid"
trial = false

[record]
path = "/srv/gazette/record"
agent = "/run/gazette/agent.sock"

[craft]
path = "/srv/gazette/craft"
"#;

    fn with(from: &str, to: &str) -> String {
        assert!(VALID.contains(from), "{from}");
        VALID.replace(from, to)
    }

    #[test]
    fn a_complete_configuration_parses_and_normalizes_its_urls() {
        let config = parse(VALID).unwrap();
        assert_eq!(config.seed.base_url, "https://seed.example.invalid");
        assert_eq!(config.public_base_url, "https://gazette.example.invalid");
        assert_eq!(config.newsroom, PathBuf::from("/srv/gazette/newsroom"));
    }

    #[test]
    fn the_record_names_its_clone_and_its_signing_agent() {
        let config = parse(VALID).unwrap();
        assert_eq!(config.record, PathBuf::from("/srv/gazette/record"));
        assert_eq!(config.agent, PathBuf::from("/run/gazette/agent.sock"));
    }

    #[test]
    fn record_paths_must_be_absolute_and_unknown_publication_keys_are_refused() {
        let relative = with("/run/gazette/agent.sock", "agent.sock");
        assert!(
            parse(&relative)
                .unwrap_err()
                .to_string()
                .contains("record.agent")
        );
        let unknown = with("trial = false", "trial = false\nssh_destination = \"x@y\"");
        assert!(
            parse(&unknown)
                .unwrap_err()
                .to_string()
                .contains("ssh_destination")
        );
    }

    #[test]
    fn the_craft_table_is_required_and_its_path_absolute() {
        let missing = with("\n[craft]\npath = \"/srv/gazette/craft\"\n", "\n");
        assert!(
            parse(&missing)
                .unwrap_err()
                .to_string()
                .contains("craft.path")
        );
        let relative = with("\"/srv/gazette/craft\"", "\"relative\"");
        assert!(
            parse(&relative)
                .unwrap_err()
                .to_string()
                .contains("craft.path")
        );
        let unknown = with(
            "path = \"/srv/gazette/craft\"",
            "path = \"/srv/gazette/craft\"\nbranch = \"main\"",
        );
        assert!(parse(&unknown).unwrap_err().to_string().contains("branch"));
        assert_eq!(
            parse(VALID).unwrap().craft,
            PathBuf::from("/srv/gazette/craft")
        );
    }

    #[test]
    fn the_example_configuration_parses() {
        parse(include_str!("../../../config/gazette.example.toml")).unwrap();
    }

    #[test]
    fn unknown_keys_and_tables_are_refused() {
        let key = with(
            "public_base_url =",
            "release_root = \"/var/www\"\npublic_base_url =",
        );
        assert!(
            parse(&key)
                .unwrap_err()
                .to_string()
                .contains("release_root")
        );
        let table = format!("{VALID}\n[agents]\nreporter = \"x\"\n");
        assert!(parse(&table).unwrap_err().to_string().contains("agents"));
    }

    #[test]
    fn missing_keys_are_refused() {
        let missing = with("alias = \"Gazette\"\n", "");
        assert!(parse(&missing).unwrap_err().to_string().contains("alias"));
    }

    #[test]
    fn paths_must_be_absolute() {
        let relative = with("/srv/gazette/newsroom", "newsroom");
        assert!(
            parse(&relative)
                .unwrap_err()
                .to_string()
                .contains("newsroom.path")
        );
    }

    #[test]
    fn the_public_base_url_is_an_https_origin() {
        for bad in [
            "http://gazette.example.invalid",
            "https://gazette.example.invalid/news",
            "https://gazette.example.invalid/?x=1",
            "https://gazette.example.invalid/#top",
            "https://user:secret@gazette.example.invalid",
            "gazette.example.invalid",
        ] {
            let text = with("https://gazette.example.invalid", bad);
            assert!(parse(&text).is_err(), "{bad}");
        }
        let port = with("https://gazette.example.invalid", "https://localhost:8443");
        assert_eq!(
            parse(&port).unwrap().public_base_url,
            "https://localhost:8443"
        );
    }
}
