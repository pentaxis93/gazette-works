//! The blocking HTTP client for the seed and the public site. HTTPS trusts the
//! system's roots, or the file named by `SSL_CERT_FILE`.

use crate::error::{Context, Result};
use std::time::Duration;

pub struct Fetched {
    pub status: u16,
    /// The media type the server named, lowercased, without parameters.
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .context(|| "the HTTP client cannot be built".to_string())
}

pub fn get(client: &reqwest::blocking::Client, url: &str) -> std::result::Result<Fetched, String> {
    let response = client.get(url).send().map_err(|error| error.to_string())?;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    let body = response
        .bytes()
        .map_err(|error| error.to_string())?
        .to_vec();
    Ok(Fetched {
        status,
        content_type,
        body,
    })
}
