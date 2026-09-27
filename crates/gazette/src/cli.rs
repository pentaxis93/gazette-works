//! The `gazette` commands.

use crate::config;
use crate::error::{Error, Result};
use crate::ids::StoryId;
use crate::json;
use crate::render;
use crate::store::Store;
use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "gazette", about = "Gazette's newsroom runtime")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render one article into a preview directory and print its file hashes.
    Render {
        #[arg(long)]
        newsroom: PathBuf,
        #[arg(long)]
        article: PathBuf,
        #[arg(long)]
        story: StoryId,
        #[arg(long)]
        output: PathBuf,
        #[arg(long = "base-url")]
        base_url: String,
    },
}

/// Runs one command and returns its exit status.
pub fn run(cli: Cli) -> Result<u8> {
    match cli.command {
        Command::Render {
            newsroom,
            article,
            story,
            output,
            base_url,
        } => {
            let base_url = config::https_origin(&base_url, "--base-url")?;
            let rendered = render::render_to_directory(
                &Store::new(newsroom),
                &article,
                &story,
                &output,
                &base_url,
                None,
            )
            .map_err(Error::new)?;
            let hashes: BTreeMap<&str, String> = rendered
                .files
                .iter()
                .map(|(path, bytes)| (path.as_str(), json::sha256_hex(bytes)))
                .collect();
            print!(
                "{}",
                String::from_utf8(json::to_bytes(&hashes)).expect("JSON is UTF-8")
            );
            Ok(0)
        }
    }
}
