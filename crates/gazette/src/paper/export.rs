//! The public record an edition contributes to the paper.

use super::Tree;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::handover::SourceDescriptor;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::interview;
use crate::json;
use crate::publish::candidate::{Corrected, Edition, Placed};
use crate::statistics;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The front-page record a stranger reads: editions/<date>/edition.json.
#[derive(Debug, Serialize, Deserialize)]
pub struct PublicEdition {
    pub date: EditionDate,
    pub lead: PublicPlaced,
    pub talker: Option<PublicPlaced>,
    pub stories: Vec<PublicPlaced>,
    pub briefs: Vec<PublicPlaced>,
    pub corrections: Vec<PublicCorrection>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicPlaced {
    pub story: StoryId,
    pub slug: Slug,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicCorrection {
    pub notice: String,
    pub story: StoryId,
}

impl From<&Placed> for PublicPlaced {
    fn from(placed: &Placed) -> Self {
        Self {
            story: placed.story.clone(),
            slug: placed.slug.clone(),
        }
    }
}

/// What the newsroom hands the export for one edition.
pub struct Material<'a> {
    pub store: &'a Store,
    pub edition: &'a Edition,
    /// Per slug, the reporter output directories whose interviews/ the story relied on.
    pub interviews: BTreeMap<Slug, Vec<PathBuf>>,
    pub imported: bool,
}

/// Every file the edition adds or replaces on main, keyed by record path.
pub fn edition_files(material: &Material<'_>) -> Result<Tree> {
    let edition = material.edition;
    edition.validate()?;
    for correction in &edition.corrections {
        story_folder(&correction.story)?;
    }
    let public = PublicEdition {
        date: edition.date,
        lead: (&edition.lead).into(),
        talker: edition.talker.as_ref().map(Into::into),
        stories: edition.stories.iter().map(Into::into).collect(),
        briefs: edition.briefs.iter().map(Into::into).collect(),
        corrections: edition
            .corrections
            .iter()
            .map(|correction| PublicCorrection {
                notice: correction.notice_id.clone(),
                story: correction.story.clone(),
            })
            .collect(),
        imported: material.imported,
    };
    let mut tree = statistics_files(material.store)?;
    let base = format!("editions/{}", edition.date);
    tree.insert(format!("{base}/edition.json"), json::to_bytes(&public));
    for placed in std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.stories)
    {
        let folder = story_folder(&placed.story)?;
        placed_files(material, placed, &folder, "article.json", &mut tree)?;
    }
    for placed in &edition.briefs {
        story_folder(&placed.story)?;
        let folder = format!("{base}/briefs/{}", placed.slug);
        placed_files(material, placed, &folder, "brief.json", &mut tree)?;
    }
    Ok(tree)
}

fn placed_files(
    material: &Material<'_>,
    placed: &Placed,
    folder: &str,
    article_name: &str,
    tree: &mut Tree,
) -> Result<()> {
    insert(
        tree,
        format!("{folder}/{article_name}"),
        material.store.read(&placed.article)?,
    )?;
    source_files(material.store, &placed.sources, folder, tree)?;
    if let Some(outputs) = material.interviews.get(&placed.slug) {
        for output in outputs {
            let directory = output.join("interviews");
            let Some(entries) = read_directory(&directory)? else {
                continue;
            };
            for entry in entries {
                let entry = entry.context(|| format!("cannot read {}", directory.display()))?;
                let kind = entry
                    .file_type()
                    .context(|| format!("cannot inspect {}", entry.path().display()))?;
                if !kind.is_dir() {
                    continue;
                }
                let interview = entry.path();
                let marker = interview.join(interview::MARKER);
                match fs::symlink_metadata(&marker) {
                    Ok(meta) if meta.is_file() => {}
                    Ok(_) => continue,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        return Err(Error::new(format!(
                            "cannot inspect {}: {error}",
                            marker.display()
                        )));
                    }
                }
                let name = entry.file_name().into_string().map_err(|_| {
                    Error::new(format!(
                        "{} is not a UTF-8 interview name",
                        interview.display()
                    ))
                })?;
                Ref::new(&name)?;
                for file in ["questions.md", "transcript.md"] {
                    insert(
                        tree,
                        format!("{folder}/interviews/{name}/{file}"),
                        read_file(&interview.join(file))?,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Each cited source's record under `folder/sources/`, its file field naming
/// the held capture by hash, with the capture beside it.
fn source_files(store: &Store, sources: &[Ref], folder: &str, tree: &mut Tree) -> Result<()> {
    for reference in sources {
        let bytes = store.read(reference)?;
        let mut descriptor = SourceDescriptor::parse(&bytes).map_err(Error::new)?;
        let capture = store.read(&Ref::new(&descriptor.file)?)?;
        descriptor.file = json::sha256_hex(&capture);
        insert(
            tree,
            format!("{folder}/sources/{}", descriptor.file),
            capture,
        )?;
        insert(
            tree,
            format!("{folder}/sources/{}.json", json::sha256_hex(&bytes)),
            json::to_bytes(&descriptor),
        )?;
    }
    Ok(())
}

/// The statistics record as the codebook names it: the codebook, the
/// collections file and the monthly ledger and state tables, each a regular
/// file. Every other file under statistics/ stays in the newsroom.
pub fn statistics_files(store: &Store) -> Result<Tree> {
    let mut tree = Tree::new();
    let directory = Ref::new(statistics::DIR)?;
    for name in store.list(&directory)? {
        let reference = directory.join(&name)?;
        if [statistics::CODEBOOK_FILE, statistics::COLLECTIONS].contains(&reference.as_str()) {
            tree.insert(reference.to_string(), store.read(&reference)?);
        }
    }
    for table in ["ledger", "state"] {
        let directory = directory.join(table)?;
        for name in store.list(&directory)? {
            if is_month_file(&name) {
                let reference = directory.join(&name)?;
                tree.insert(reference.to_string(), store.read(&reference)?);
            }
        }
    }
    Ok(tree)
}

/// A monthly table's file name: `YYYY-MM.jsonl`.
fn is_month_file(name: &str) -> bool {
    name.strip_suffix(".jsonl").is_some_and(|month| {
        let bytes = month.as_bytes();
        bytes.len() == 7
            && bytes[4] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
    })
}

/// The memo of an edition: editions/<date>/memo.md.
pub fn memo_file(date: &EditionDate, text: &str) -> (String, Vec<u8>) {
    (format!("editions/{date}/memo.md"), text.as_bytes().to_vec())
}

/// What a correction published on `date` files in the corrected story's or
/// brief's folder: the corrected article in place of the published one, the
/// sources it cites, and under corrections/<date>/ the notice and the article
/// as first published. A brief is a story whose page is the dated edition
/// page that printed it.
pub fn correction_files(
    store: &Store,
    coverage: &Coverage,
    correction: &Corrected,
    date: &EditionDate,
) -> Result<Tree> {
    let story = &correction.story;
    let first = coverage
        .stories
        .iter()
        .find(|known| known.story_id == *story)
        .and_then(|known| known.versions.first())
        .ok_or_else(|| Error::new(format!("story {story} has no published version to correct")))?;
    let brief = coverage
        .current(story)
        .is_some_and(|version| version.page.starts_with("editions/"));
    let (folder, article_name) = if brief {
        let (edition, slug) = dated(story)?;
        (format!("editions/{edition}/briefs/{slug}"), "brief.json")
    } else {
        (story_folder(story)?, "article.json")
    };
    let notice_folder = format!("{folder}/corrections/{date}");
    let mut tree = BTreeMap::from([
        (
            format!("{folder}/{article_name}"),
            store.read(&correction.article)?,
        ),
        (
            format!("{notice_folder}/notice.md"),
            correction.notice.as_bytes().to_vec(),
        ),
        (
            format!("{notice_folder}/{article_name}"),
            store.read(&first.article)?,
        ),
    ]);
    source_files(store, &correction.sources, &folder, &mut tree)?;
    Ok(tree)
}

/// The story folder of a story id: editions/<date>/<slug>.
pub fn story_folder(story: &StoryId) -> Result<String> {
    let (date, slug) = dated(story)?;
    Ok(format!("editions/{date}/{slug}"))
}

fn dated(story: &StoryId) -> Result<(EditionDate, Slug)> {
    match (story.date(), story.slug()) {
        (Some(date), Some(slug)) => Ok((date, slug)),
        _ => Err(Error::new(format!(
            "story {story} needs a dated id to be placed"
        ))),
    }
}

fn read_directory(path: &Path) -> Result<Option<fs::ReadDir>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::read_dir(path)
            .map(Some)
            .context(|| format!("cannot read {}", path.display())),
        Ok(_) => Err(Error::new(format!(
            "{} must be a regular directory",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::new(format!(
            "cannot inspect {}: {error}",
            path.display()
        ))),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
    let meta =
        fs::symlink_metadata(path).context(|| format!("cannot inspect {}", path.display()))?;
    if !meta.is_file() {
        return Err(Error::new(format!(
            "{} must be a regular file",
            path.display()
        )));
    }
    fs::read(path).context(|| format!("cannot read {}", path.display()))
}

fn insert(tree: &mut Tree, path: String, bytes: Vec<u8>) -> Result<()> {
    if tree.get(&path).is_some_and(|existing| existing != &bytes) {
        return Err(Error::new(format!("{path} has conflicting public records")));
    }
    tree.insert(path, bytes);
    Ok(())
}
