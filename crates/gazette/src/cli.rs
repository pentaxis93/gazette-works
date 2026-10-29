//! The `gazette` commands.

use crate::config;
use crate::error::{Context, Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::json;
use crate::record::DayResult;
use crate::render;
use crate::roles::Role;
use crate::store::{Ref, Store};
use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "gazette",
    about = "Gazette's newsroom runtime",
    version = crate::works_revision()
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create the paper's record from the delivered editions.
    Import {
        #[arg(long)]
        config: PathBuf,
    },
    /// Retain the seed and site, or export a stored observation.
    #[command(group(clap::ArgGroup::new("capture_source").args(["seed_url", "newsroom"]).required(true)))]
    Capture {
        #[arg(long, requires_all = ["node_id", "site_url"], conflicts_with_all = ["newsroom", "baseline"])]
        seed_url: Option<String>,
        #[arg(long, requires = "seed_url", conflicts_with_all = ["newsroom", "baseline"])]
        node_id: Option<String>,
        #[arg(long, requires = "seed_url", conflicts_with_all = ["newsroom", "baseline"])]
        site_url: Option<String>,
        #[arg(long, requires = "baseline", conflicts_with_all = ["seed_url", "node_id", "site_url"])]
        newsroom: Option<PathBuf>,
        #[arg(long, requires = "newsroom")]
        baseline: Option<String>,
        #[arg(long)]
        output: PathBuf,
    },
    /// Run or resume the newspaper day for a date.
    Day {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        date: EditionDate,
        /// A retained capture to collect from instead of the live seed;
        /// requires `publication.trial = true`.
        #[arg(long)]
        capture: Option<PathBuf>,
    },
    /// End an active day that has no live role and no unresolved delivery.
    Abandon {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        date: EditionDate,
        #[arg(long)]
        reason: String,
    },
    /// Print the newsroom record, or a finished day's result.
    Inspect {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        date: Option<EditionDate>,
    },
    /// Ask questions of a repository or artifact and keep the transcript.
    Interview {
        #[arg(long, value_parser = parse_role)]
        asked_by: Role,
        #[arg(long)]
        newsroom: PathBuf,
        #[arg(long)]
        repository: PathBuf,
        #[arg(long)]
        revision: Option<String>,
        #[arg(long)]
        questions: PathBuf,
        #[arg(long)]
        output: PathBuf,
        /// The configuration whose identity, record and signing agent the
        /// interview hides; required outside a shift.
        #[arg(long)]
        config: Option<PathBuf>,
        /// The interview brief a shift hands in from its craft.
        #[arg(long)]
        brief: Option<PathBuf>,
    },
    /// Run the news conference on one of the craft's desk exercises.
    Exercise {
        /// The name of one of the desk exercises under exercises/desk/ in
        /// the configured checkout of gazette-craft.
        #[arg(long)]
        exercise: String,
        #[arg(long)]
        output: PathBuf,
        /// The configuration naming the checkout, and the identity, record
        /// and signing agent the exercise's confinement hides.
        #[arg(long)]
        config: PathBuf,
    },
    /// Serve one shift's hand-over tools to its harness over standard input
    /// and output.
    Tools {
        #[arg(long)]
        newsroom: PathBuf,
        #[arg(long)]
        invocation: PathBuf,
    },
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
        Command::Import { config } => crate::paper::import::run(&config::load(&config)?),
        Command::Capture {
            seed_url,
            node_id,
            site_url,
            newsroom,
            baseline,
            output,
        } => {
            match (seed_url, node_id, site_url, newsroom, baseline) {
                (Some(seed_url), Some(node_id), Some(site_url), None, None) => {
                    let temporary =
                        tempfile::tempdir().context(|| "cannot create capture store".into())?;
                    std::fs::create_dir(temporary.path().join("sources"))
                        .context(|| "cannot create capture sources".into())?;
                    let config = config::Config {
                        seed_url: config::http_url(&seed_url, "--seed-url")?,
                        node_id,
                        site_url: config::http_url(&site_url, "--site-url")?,
                        rad_home: temporary.path().join("radicle"),
                        public_key: String::new(),
                        alias: String::new(),
                        newsroom: temporary.path().to_path_buf(),
                        public_base_url: String::new(),
                        record: temporary.path().join("record"),
                        agent: temporary.path().join("agent"),
                        trial: false,
                        craft: temporary.path().join("craft"),
                    };
                    let store = Store::new(temporary.path());
                    let client = crate::http::client()?;
                    let baseline = crate::observe::capture(&config, &store, &client)?;
                    let captured = crate::observe::read_baseline(&store, &baseline)?;
                    if !captured.manifest.usable {
                        return Err(Error::new(
                            captured
                                .manifest
                                .blocker
                                .unwrap_or_else(|| "the seed observation is unusable".into()),
                        ));
                    }
                    let site = crate::collect::capture_site(
                        &client,
                        &config.site_url,
                        &store,
                        &Ref::new("capture")?,
                    )?;
                    crate::collect::export(&store, &baseline, Some(&site), &output)?;
                }
                (None, None, None, Some(newsroom), Some(baseline)) => {
                    crate::collect::export(
                        &Store::new(newsroom),
                        &Ref::new(format!("baselines/{baseline}.json"))?,
                        None,
                        &output,
                    )?;
                }
                _ => {
                    return Err(Error::new(
                        "capture needs either --seed-url, --node-id and --site-url, or --newsroom and --baseline",
                    ));
                }
            }
            Ok(0)
        }
        Command::Day {
            config,
            date,
            capture,
        } => crate::day::run_day(config::load(&config)?, date, capture),
        Command::Abandon {
            config,
            date,
            reason,
        } => crate::day::abandon(config::load(&config)?, date, &reason),
        Command::Inspect { config, date } => inspect(&config::load(&config)?, date.as_ref()),
        Command::Interview {
            asked_by,
            newsroom,
            repository,
            revision,
            questions,
            output,
            config,
            brief,
        } => crate::interview::run(
            &crate::interview::Request {
                asked_by,
                newsroom,
                repository,
                revision,
                questions,
                output,
                config: config.as_deref().map(config::load).transpose()?,
                brief,
            },
            &crate::bindings::Bindings::compiled()?,
            &std::env::current_exe()
                .context(|| "cannot find the running gazette binary".to_string())?,
        ),
        Command::Exercise {
            exercise,
            output,
            config,
        } => crate::exercise::run(
            &exercise,
            &output,
            &crate::bindings::Bindings::compiled()?,
            &std::env::current_exe()
                .context(|| "cannot find the running gazette binary".to_string())?,
            &config::load(&config)?,
        ),
        Command::Tools {
            newsroom,
            invocation,
        } => crate::tools::run(newsroom, invocation),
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

fn inspect(config: &crate::config::Config, date: Option<&EditionDate>) -> Result<u8> {
    if crate::newsroom::vacant(&config.newsroom)? {
        if date.is_some() {
            return Err(Error::new(format!(
                "no newsroom exists at {}; gazette day founds one",
                config.newsroom.display()
            )));
        }
        print!(
            "{}",
            String::from_utf8(json::to_bytes(&crate::record::Record::default()))
                .expect("JSON is UTF-8")
        );
        return Ok(0);
    }
    let record = crate::newsroom::read_record(&config.newsroom)?;
    let bytes = match date {
        None => json::to_bytes(&record),
        Some(date) => {
            let reference = Ref::new(format!("days/{date}/result.json"))?;
            let bytes = Store::new(&config.newsroom)
                .read_if_present(&reference)?
                .ok_or_else(|| Error::new(format!("no result exists for the day {date}")))?;
            let _: DayResult = json::parse(&bytes, reference.as_str()).map_err(Error::new)?;
            bytes
        }
    };
    print!(
        "{}",
        String::from_utf8(bytes).expect("validated JSON is UTF-8")
    );
    Ok(0)
}

fn parse_role(name: &str) -> std::result::Result<Role, String> {
    Role::parse(name).ok_or_else(|| format!("{name} is not a Gazette role"))
}
