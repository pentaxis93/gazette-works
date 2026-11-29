//! The public record an edition contributes to the paper.

use super::Tree;
use super::records::{InterviewLabel, NotebookRecord, SourceRecord};
use crate::article::Article;
use crate::copy_desk::Printed;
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

const README: &str = include_str!("README.md");
const LAST_IMPORTED: &str = "<last imported date>";

/// The first sentence of the paper's README, which describes the repository.
pub fn description() -> Result<String> {
    README
        .split("\n\n")
        .nth(1)
        .and_then(|paragraph| paragraph.split_once(". "))
        .map(|(sentence, _)| format!("{sentence}."))
        .ok_or_else(|| Error::new("the paper's README needs an opening sentence"))
}

/// The paper's README for the site at `public_base_url`. With no imported
/// editions, the paragraph about them is left out.
pub fn readme(public_base_url: &str, last_imported: Option<EditionDate>) -> String {
    README
        .split("\n\n")
        .filter_map(|paragraph| match last_imported {
            Some(date) => Some(paragraph.replace(LAST_IMPORTED, &date.to_string())),
            None if paragraph.contains(LAST_IMPORTED) => None,
            None => Some(paragraph.to_string()),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
        .replace("<public base url>", public_base_url)
}

/// The README file a commit on `main` holds, rendered for a record whose
/// other files are `tree`.
pub fn readme_file(public_base_url: &str, tree: &Tree) -> Result<(String, Vec<u8>)> {
    Ok((
        "README.md".into(),
        readme(public_base_url, last_imported(tree)?).into_bytes(),
    ))
}

/// The date of the newest edition in `tree` whose `edition.json` is marked
/// imported.
pub fn last_imported(tree: &Tree) -> Result<Option<EditionDate>> {
    for (path, bytes) in tree.iter().rev() {
        let Some(date) = path
            .strip_prefix("editions/")
            .and_then(|rest| rest.strip_suffix("/edition.json"))
            .filter(|date| !date.contains('/'))
        else {
            continue;
        };
        let edition: PublicEdition = json::parse(bytes, path).map_err(Error::new)?;
        if edition.date.to_string() != date {
            return Err(Error::new(format!(
                "{path} records the edition of {}",
                edition.date
            )));
        }
        if edition.imported {
            return Ok(Some(edition.date));
        }
    }
    Ok(None)
}

/// The front-page record a stranger reads: editions/<date>/edition.json.
#[derive(Debug, Serialize, Deserialize)]
pub struct PublicEdition {
    pub date: EditionDate,
    pub lead: PublicPlaced,
    pub talker: Option<PublicPlaced>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_view: Option<PublicPlaced>,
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
    pub findings: BTreeMap<StoryId, Vec<u8>>,
    pub edition_findings: Option<Vec<u8>>,
    pub notebooks: BTreeMap<StoryId, NotebookRecord>,
    /// What the press settled it prints of the copy desk's work. A delivery
    /// records it in its intent as it begins, and a resumed delivery prints
    /// from its intent's instead.
    pub printed: Printed,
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
        long_view: edition.long_view.as_ref().map(Into::into),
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
    if !material.imported
        && let Some(findings) = &material.edition_findings
    {
        tree.insert(format!("{base}/findings.md"), findings.clone());
    }
    for placed in std::iter::once(&edition.lead)
        .chain(&edition.talker)
        .chain(&edition.long_view)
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
    if !material.imported {
        let findings = material.findings.get(&placed.story).ok_or_else(|| {
            Error::new(format!(
                "the edition's export needs standards' findings for {}",
                placed.story
            ))
        })?;
        insert(tree, format!("{folder}/findings.md"), findings.clone())?;
        let notebook = material.notebooks.get(&placed.story).ok_or_else(|| {
            Error::new(format!(
                "the edition's export needs a notebook record for {}",
                placed.story
            ))
        })?;
        insert(
            tree,
            format!("{folder}/notebook.json"),
            json::to_bytes(notebook),
        )?;
        let article = Article::parse(&material.store.read(&placed.article)?).map_err(Error::new)?;
        figure_files(material.store, &article, folder, tree)?;
    }
    source_files(
        material.store,
        &placed.sources,
        folder,
        tree,
        material.imported,
    )?;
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
                let label = if material.imported {
                    interview::MARKER
                } else {
                    interview::LABEL
                };
                let marker = interview.join(label);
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
                if !material.imported {
                    let bytes = read_file(&marker)?;
                    let _: InterviewLabel =
                        json::parse(&bytes, &marker.display().to_string()).map_err(Error::new)?;
                    insert(
                        tree,
                        format!("{folder}/interviews/{name}/{}", interview::LABEL),
                        bytes,
                    )?;
                }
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

/// Each cited source's public record, with a copy beside captures only.
/// Imported editions retain their descriptors and held copies.
fn source_files(
    store: &Store,
    sources: &[Ref],
    folder: &str,
    tree: &mut Tree,
    imported: bool,
) -> Result<()> {
    for reference in sources {
        let bytes = store.read(reference)?;
        let mut descriptor = SourceDescriptor::parse(&bytes).map_err(Error::new)?;
        let record = if imported || descriptor.pointer.is_none() {
            let capture = store.read(&Ref::new(&descriptor.file)?)?;
            let digest = json::sha256_hex(&capture);
            insert(tree, format!("{folder}/sources/{digest}"), capture)?;
            if imported {
                descriptor.file = digest;
                json::to_bytes(&descriptor)
            } else {
                json::to_bytes(&SourceRecord::of(&descriptor, &digest))
            }
        } else {
            json::to_bytes(&SourceRecord::of(&descriptor, ""))
        };
        insert(
            tree,
            format!("{folder}/sources/{}.json", json::sha256_hex(&bytes)),
            record,
        )?;
    }
    Ok(())
}

/// The figures printed in the article, named by their retained asset paths.
fn figure_files(store: &Store, article: &Article, folder: &str, tree: &mut Tree) -> Result<()> {
    for asset in article.figures() {
        let name = asset
            .strip_prefix("evidence/assets/")
            .filter(|name| name.ends_with(".png") && !name.contains('/'))
            .ok_or_else(|| {
                Error::new(format!(
                    "figure asset {asset} must name a PNG under evidence/assets/"
                ))
            })?;
        insert(
            tree,
            format!("{folder}/figures/{name}"),
            store.read(&Ref::new(asset)?)?,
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
    findings: Option<&[u8]>,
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
    if let Some(findings) = findings {
        tree.insert(format!("{notice_folder}/findings.md"), findings.to_vec());
        let article = Article::parse(&store.read(&correction.article)?).map_err(Error::new)?;
        figure_files(store, &article, &folder, &mut tree)?;
    }
    source_files(
        store,
        &correction.sources,
        &folder,
        &mut tree,
        findings.is_none(),
    )?;
    Ok(tree)
}

/// The folder and article file of a story or brief held in the public record.
pub fn record_folder(tree: &Tree, story: &StoryId) -> Option<(String, &'static str)> {
    let folder = story_folder(story).ok()?;
    if tree.contains_key(&format!("{folder}/article.json")) {
        return Some((folder, "article.json"));
    }
    let (date, slug) = dated(story).ok()?;
    let folder = format!("editions/{date}/briefs/{slug}");
    tree.contains_key(&format!("{folder}/brief.json"))
        .then_some((folder, "brief.json"))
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

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://gazette.example.invalid";

    #[test]
    fn the_readme_names_the_last_imported_date_and_the_site() {
        let text = readme(BASE, Some("2026-10-16".parse().unwrap()));
        assert!(text.contains(
            "The editions up to and including 2026-10-16 were published before this record existed"
        ));
        assert!(text.contains(&format!("The site at {BASE} is built")));
        assert!(
            !text.contains("<public base url>") && !text.contains("<last imported date>"),
            "{text}"
        );
    }

    #[test]
    fn a_readme_without_imported_editions_leaves_out_the_import_paragraph_whole() {
        let text = readme(BASE, None);
        assert!(!text.contains("imported"), "{text}");
        assert!(!text.contains("\n\n\n"), "{text}");
        assert!(text.contains(&format!("The site at {BASE} is built")));
        assert!(
            !text.contains("<public base url>") && !text.contains("<last imported date>"),
            "{text}"
        );
        let with = readme(BASE, Some("2026-10-16".parse().unwrap()));
        let paragraph = with
            .split("\n\n")
            .find(|paragraph| paragraph.contains("2026-10-16"))
            .unwrap();
        assert_eq!(with.replace(&format!("{paragraph}\n\n"), ""), text);
    }

    #[test]
    fn the_readme_reads_an_edition_by_its_places() {
        let text = readme(BASE, None);
        assert!(
            text.contains("the front page of that day: the lead, the long view, the other stories, the briefs and any corrections"),
            "{text}"
        );
        assert!(
            text.contains("an edition made before it names a talker in its place instead"),
            "{text}"
        );
    }

    #[test]
    fn the_readme_names_the_notebook_records_and_their_schemas() {
        let text = readme(BASE, None);
        for name in ["notebook.json", "findings.md", "schemas/"] {
            assert!(text.contains(name), "{name} is missing from\n{text}");
        }
    }

    #[test]
    fn the_last_imported_date_is_the_newest_imported_edition_in_the_tree() {
        let edition = |date: &str, imported: bool| {
            json::to_bytes(&PublicEdition {
                date: date.parse().unwrap(),
                lead: PublicPlaced {
                    story: format!("{date}-lead").parse().unwrap(),
                    slug: Slug::try_from("lead".to_string()).unwrap(),
                },
                talker: None,
                long_view: None,
                stories: Vec::new(),
                briefs: Vec::new(),
                corrections: Vec::new(),
                imported,
            })
        };
        let mut tree = Tree::from([("README.md".to_string(), b"Gazette\n".to_vec())]);
        assert_eq!(last_imported(&tree).unwrap(), None);
        for (date, imported) in [
            ("2026-10-15", true),
            ("2026-10-16", true),
            ("2026-10-17", false),
        ] {
            tree.insert(
                format!("editions/{date}/edition.json"),
                edition(date, imported),
            );
        }
        tree.insert(
            "editions/2026-10-17/lead/article.json".into(),
            b"{}".to_vec(),
        );
        assert_eq!(
            last_imported(&tree).unwrap(),
            Some("2026-10-16".parse().unwrap())
        );
    }
}
