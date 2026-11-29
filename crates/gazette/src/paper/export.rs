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
use crate::roles::Role;
use crate::statistics;
use crate::store::{Ref, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
#[derive(Clone)]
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
    if !material.imported
        && let Some(report) = &material.printed.report
    {
        tree.insert(format!("{base}/copy-desk.md"), report.as_bytes().to_vec());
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
        let printed = material.printed.articles.get(&placed.story);
        if let Some(printed) = printed {
            insert(
                tree,
                format!("{folder}/marks.json"),
                json::to_bytes(&printed.marks),
            )?;
        }
        let mut notebook = notebook.clone();
        if let Some(launched) = printed.and_then(|printed| printed.copy_desk.clone()) {
            notebook
                .roles
                .get_or_insert_default()
                .insert(Role::CopyDesk, launched);
        }
        insert(
            tree,
            format!("{folder}/notebook.json"),
            json::to_bytes(&notebook),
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

/// What a correction changes in the record: the files it writes and the
/// paths it takes out of its parent's tree.
#[derive(Debug, PartialEq)]
pub struct CorrectionFiles {
    pub files: Tree,
    pub removed: BTreeSet<String>,
}

impl CorrectionFiles {
    /// The correction commit's tree: `parent` less the paths the correction
    /// removes, with the files it writes.
    pub fn onto(self, mut parent: Tree) -> Tree {
        for path in &self.removed {
            parent.remove(path);
        }
        parent.extend(self.files);
        parent
    }
}

/// What a correction published on `date` files in the corrected story's or
/// brief's folder: the corrected article in place of the published one, the
/// sources it cites, and under corrections/<date>/ the notice and the article
/// as first published. A brief is a story whose page is the dated edition
/// page that printed it.
///
/// The marks the press prints for the corrected article, from `printed`,
/// become the folder's `marks.json`; where it prints none, the correction
/// removes the parent's. Beside the article first published go the marks
/// first published with it, read from `parent`. Where `printed` names the
/// correcting day's copy desk, the folder's notebook names it in place of
/// any earlier one.
pub fn correction_files(
    store: &Store,
    coverage: &Coverage,
    correction: &Corrected,
    date: &EditionDate,
    findings: Option<&[u8]>,
    parent: &Tree,
    printed: &Printed,
) -> Result<CorrectionFiles> {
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
    let printed = printed.articles.get(story);
    let live = format!("{folder}/marks.json");
    let mut removed = BTreeSet::new();
    match printed {
        Some(printed) => {
            tree.insert(live, json::to_bytes(&printed.marks));
        }
        None => {
            removed.insert(live);
        }
    }
    if let Some(first) = first_published_marks(parent, &folder) {
        tree.insert(format!("{notice_folder}/marks.json"), first.clone());
    }
    if let Some(launched) = printed.and_then(|printed| printed.copy_desk.clone()) {
        let path = format!("{folder}/notebook.json");
        let mut notebook: NotebookRecord = match parent.get(&path) {
            Some(bytes) => json::parse(bytes, &path).map_err(Error::new)?,
            None => NotebookRecord::default(),
        };
        notebook
            .roles
            .get_or_insert_default()
            .insert(Role::CopyDesk, launched);
        tree.insert(path, json::to_bytes(&notebook));
    }
    Ok(CorrectionFiles {
        files: tree,
        removed,
    })
}

/// The marks first published with the article in `folder`: those kept
/// beside its earliest correction where it has been corrected, and otherwise
/// the folder's own.
fn first_published_marks<'a>(parent: &'a Tree, folder: &str) -> Option<&'a Vec<u8>> {
    let corrections = format!("{folder}/corrections/");
    let earliest = parent.keys().find_map(|path| {
        path.strip_prefix(&corrections)?
            .split_once('/')
            .map(|(date, _)| date)
    });
    match earliest {
        Some(date) => parent.get(&format!("{corrections}{date}/marks.json")),
        None => parent.get(&format!("{folder}/marks.json")),
    }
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
pub(crate) mod testing {
    //! Hypothetical editions and corrections written into a store, for the
    //! tests of what the record keeps of the copy desk's work.

    use super::*;
    use crate::bindings::Harness;
    use crate::copy_desk::PrintedArticle;
    use crate::coverage::{Story, Version, VersionKind};
    use crate::marks::{ArticleMarks, Link};
    use crate::paper::records::Launched;

    pub(crate) struct Newsroom {
        _dir: tempfile::TempDir,
        pub(crate) store: Store,
    }

    impl Newsroom {
        pub(crate) fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::new(dir.path());
            Self { _dir: dir, store }
        }

        /// Writes an article at `path` and returns its reference and hash.
        fn article(&self, path: &str, title: &str) -> (Ref, String) {
            let reference = Ref::new(path).unwrap();
            let bytes = json::to_bytes(&serde_json::json!({
                "title": title,
                "standfirst": "The standfirst.",
                "body": [{"type": "paragraph", "text": format!("{title} named the project.")}],
            }));
            self.store.write_once(&reference, &bytes).unwrap();
            (reference, json::sha256_hex(&bytes))
        }

        /// A story or brief placed in the edition of `date`.
        pub(crate) fn placed(&self, date: &str, slug: &str) -> Placed {
            let slug = Slug::new(slug).unwrap();
            let (article, article_sha256) = self.article(
                &format!("publications/candidates/edition-{date}/articles/{slug}.json"),
                &format!("The {slug}"),
            );
            Placed {
                story: StoryId::of(&date.parse().unwrap(), &slug),
                slug,
                article,
                article_sha256,
                sources: vec![],
            }
        }

        /// The edition of `date` with `lead` and `briefs`.
        pub(crate) fn edition(&self, date: &str, lead: Placed, briefs: Vec<Placed>) -> Edition {
            Edition {
                date: date.parse().unwrap(),
                lead,
                talker: None,
                long_view: None,
                stories: vec![],
                briefs,
                snapshot: None,
                corrections: vec![],
            }
        }

        /// The correction of `story` published on `date`.
        pub(crate) fn corrected(&self, story: &StoryId, date: &str) -> Corrected {
            let (article, article_sha256) = self.article(
                &format!("publications/candidates/edition-{date}/corrections/{story}.json"),
                &format!("{story}, corrected on {date}"),
            );
            Corrected {
                notice_id: format!("notice-{date}"),
                story: story.clone(),
                article,
                article_sha256,
                sources: vec![],
                notice: "The page was wrong.\n".into(),
            }
        }
    }

    /// The material of `edition` as the press hands it over, with a writer
    /// named in each notebook.
    pub(crate) fn material<'a>(
        store: &'a Store,
        edition: &'a Edition,
        printed: Printed,
    ) -> Material<'a> {
        let placed: Vec<_> = std::iter::once(&edition.lead)
            .chain(&edition.briefs)
            .collect();
        Material {
            store,
            edition,
            interviews: BTreeMap::new(),
            imported: false,
            findings: placed
                .iter()
                .map(|placed| (placed.story.clone(), b"findings".to_vec()))
                .collect(),
            edition_findings: None,
            notebooks: placed
                .iter()
                .map(|placed| {
                    (
                        placed.story.clone(),
                        NotebookRecord {
                            roles: Some(BTreeMap::from([(Role::Writer, codex())])),
                            works: Some("0123456789abcdef".into()),
                            craft: None,
                            key: Some("ssh-ed25519 hypothetical".into()),
                            memos: vec![],
                        },
                    )
                })
                .collect(),
            printed,
        }
    }

    pub(crate) fn codex() -> Launched {
        Launched {
            harness: Harness::Codex,
            model: "gpt-6-astra".into(),
        }
    }

    pub(crate) fn haiku() -> Launched {
        Launched {
            harness: Harness::Claude,
            model: "claude-haiku-5-5".into(),
        }
    }

    /// Marks that link `words` to a hypothetical address.
    pub(crate) fn marks(words: &str) -> ArticleMarks {
        ArticleMarks {
            links: vec![Link {
                words: words.into(),
                address: format!("https://example.org/{}", words.replace(' ', "-")),
                occurrence: None,
            }],
        }
    }

    /// What the press prints: `marks` for each story, with the copy desk
    /// named where one is given.
    pub(crate) fn printed(entries: &[(&StoryId, ArticleMarks, Option<Launched>)]) -> Printed {
        Printed {
            articles: entries
                .iter()
                .map(|(story, marks, copy_desk)| {
                    (
                        (*story).clone(),
                        PrintedArticle {
                            marks: marks.clone(),
                            copy_desk: copy_desk.clone(),
                        },
                    )
                })
                .collect(),
            ..Printed::default()
        }
    }

    /// Coverage holding `first` as the one published version of its story,
    /// on its story page or, for a brief, on its dated page.
    pub(crate) fn coverage(first: &Placed, brief: bool) -> Coverage {
        let page = match (brief, first.story.date()) {
            (true, Some(date)) => format!("editions/{date}/index.html"),
            _ => format!("stories/{}/index.html", first.story),
        };
        Coverage {
            stories: vec![Story {
                story_id: first.story.clone(),
                current: 0,
                versions: vec![Version {
                    kind: VersionKind::Article,
                    article: first.article.clone(),
                    sources: vec![],
                    receipt: Ref::new("publications/hypothetical/receipt.json").unwrap(),
                    release: "release".into(),
                    page,
                }],
            }],
        }
    }

    /// The files of `correction` on `date` over `parent`.
    pub(crate) fn correction(
        store: &Store,
        coverage: &Coverage,
        correction: &Corrected,
        parent: &Tree,
        printed: &Printed,
    ) -> CorrectionFiles {
        let date = correction
            .notice_id
            .strip_prefix("notice-")
            .unwrap()
            .parse()
            .unwrap();
        correction_files(
            store,
            coverage,
            correction,
            &date,
            Some(b"correction findings"),
            parent,
            printed,
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::bindings::Harness;
    use crate::marks::ArticleMarks;
    use crate::paper::records::{Launched, MemoEntry};

    const BASE: &str = "https://gazette.example.invalid";
    const LEAD: &str = "editions/2026-11-20/lead-story";
    const BRIEF: &str = "editions/2026-11-20/briefs/a-brief";

    /// The edition of November 20, 2026, with a lead and a brief, exported
    /// with `printed`.
    fn published(
        newsroom: &Newsroom,
        printed: impl FnOnce(&Edition) -> Printed,
    ) -> (Edition, Tree) {
        let lead = newsroom.placed("2026-11-20", "lead-story");
        let brief = newsroom.placed("2026-11-20", "a-brief");
        let edition = newsroom.edition("2026-11-20", lead, vec![brief]);
        let printed = printed(&edition);
        let tree = edition_files(&material(&newsroom.store, &edition, printed)).unwrap();
        (edition, tree)
    }

    fn notebook(tree: &Tree, folder: &str) -> NotebookRecord {
        json::parse(&tree[&format!("{folder}/notebook.json")], folder).unwrap()
    }

    #[test]
    fn an_edition_exports_each_printed_articles_marks_beside_it() {
        let newsroom = Newsroom::new();
        let (edition, tree) = published(&newsroom, |edition| {
            printed(&[
                (&edition.lead.story, marks("the project"), Some(haiku())),
                (&edition.briefs[0].story, Default::default(), None),
            ])
        });
        assert_eq!(
            tree[&format!("{LEAD}/marks.json")],
            json::to_bytes(&marks("the project"))
        );
        // An empty filing is printed and kept: the article was read.
        let empty: ArticleMarks =
            json::parse(&tree[&format!("{BRIEF}/marks.json")], BRIEF).unwrap();
        assert!(empty.links.is_empty());
        // The copy desk enters the lead's notebook with the other roles; the
        // brief's, whose copy desk the value does not name, is as handed over.
        let lead = notebook(&tree, LEAD);
        assert_eq!(
            lead.roles,
            Some(BTreeMap::from([
                (Role::Writer, codex()),
                (Role::CopyDesk, haiku())
            ]))
        );
        assert_eq!(
            notebook(&tree, BRIEF),
            material(&newsroom.store, &edition, Printed::default()).notebooks
                [&edition.briefs[0].story]
        );
    }

    #[test]
    fn an_article_left_undone_exports_no_marks() {
        let newsroom = Newsroom::new();
        let (edition, tree) = published(&newsroom, |edition| {
            printed(&[(&edition.lead.story, marks("the project"), Some(haiku()))])
        });
        assert!(tree.contains_key(&format!("{LEAD}/marks.json")));
        assert!(!tree.contains_key(&format!("{BRIEF}/marks.json")));
        assert!(
            !notebook(&tree, BRIEF)
                .roles
                .unwrap()
                .contains_key(&Role::CopyDesk)
        );

        // An imported edition keeps no marks, whatever the value holds.
        let imported = edition_files(&Material {
            imported: true,
            ..material(
                &newsroom.store,
                &edition,
                printed(&[(&edition.lead.story, marks("the project"), Some(haiku()))]),
            )
        })
        .unwrap();
        assert!(imported.keys().all(|path| !path.ends_with("marks.json")));
    }

    #[test]
    fn the_report_enters_the_record_beside_the_edition_and_a_value_without_one_exports_none() {
        let newsroom = Newsroom::new();
        let report = "# Copy desk report\n\nThe copy desk wrote no note.\n";
        let (_, tree) = published(&newsroom, |_| Printed {
            report: Some(report.into()),
            ..Printed::default()
        });
        assert_eq!(tree["editions/2026-11-20/copy-desk.md"], report.as_bytes());
        let (_, tree) = published(&Newsroom::new(), |_| Printed::default());
        assert!(!tree.contains_key("editions/2026-11-20/copy-desk.md"));
    }

    #[test]
    fn a_correction_keeps_the_marks_first_published_and_takes_the_corrected_ones() {
        let newsroom = Newsroom::new();
        let (edition, parent) = published(&newsroom, |edition| {
            printed(&[(&edition.lead.story, marks("the first words"), Some(haiku()))])
        });
        let story = &edition.lead.story;
        let corrected = newsroom.corrected(story, "2026-11-28");
        let tree = correction(
            &newsroom.store,
            &coverage(&edition.lead, false),
            &corrected,
            &parent,
            &printed(&[(story, marks("the corrected words"), Some(haiku()))]),
        )
        .onto(parent.clone());
        assert_eq!(
            tree[&format!("{LEAD}/marks.json")],
            json::to_bytes(&marks("the corrected words"))
        );
        assert_eq!(
            tree[&format!("{LEAD}/corrections/2026-11-28/marks.json")],
            parent[&format!("{LEAD}/marks.json")]
        );
        assert_eq!(
            tree[&format!("{LEAD}/corrections/2026-11-28/article.json")],
            parent[&format!("{LEAD}/article.json")]
        );
    }

    #[test]
    fn a_second_correction_archives_the_marks_first_published_and_not_the_first_corrections() {
        let newsroom = Newsroom::new();
        let (edition, first) = published(&newsroom, |edition| {
            printed(&[(&edition.lead.story, marks("the first words"), None)])
        });
        let story = &edition.lead.story;
        let coverage = coverage(&edition.lead, false);
        let once = correction(
            &newsroom.store,
            &coverage,
            &newsroom.corrected(story, "2026-11-24"),
            &first,
            &printed(&[(story, marks("the words of the first correction"), None)]),
        )
        .onto(first.clone());
        let twice = correction(
            &newsroom.store,
            &coverage,
            &newsroom.corrected(story, "2026-11-28"),
            &once,
            &printed(&[(story, marks("the words of the second"), None)]),
        )
        .onto(once.clone());
        let first_marks = &first[&format!("{LEAD}/marks.json")];
        for date in ["2026-11-24", "2026-11-28"] {
            assert_eq!(
                &twice[&format!("{LEAD}/corrections/{date}/marks.json")],
                first_marks,
                "{date}"
            );
        }
        assert_eq!(
            twice[&format!("{LEAD}/marks.json")],
            json::to_bytes(&marks("the words of the second"))
        );
    }

    #[test]
    fn an_article_first_published_unlinked_never_gains_first_published_marks() {
        let newsroom = Newsroom::new();
        let (edition, first) = published(&newsroom, |_| Printed::default());
        let story = &edition.lead.story;
        let coverage = coverage(&edition.lead, false);
        let once = correction(
            &newsroom.store,
            &coverage,
            &newsroom.corrected(story, "2026-11-24"),
            &first,
            &printed(&[(story, marks("the corrected words"), None)]),
        )
        .onto(first);
        assert!(once.contains_key(&format!("{LEAD}/marks.json")));
        let twice = correction(
            &newsroom.store,
            &coverage,
            &newsroom.corrected(story, "2026-11-28"),
            &once,
            &printed(&[(story, marks("the words of the second"), None)]),
        )
        .onto(once);
        assert!(
            twice
                .keys()
                .filter(|path| path.contains("/corrections/"))
                .all(|path| !path.ends_with("marks.json")),
            "{:?}",
            twice.keys().collect::<Vec<_>>()
        );
    }

    /// A notebook of a story first published unlinked, with a reporter, a
    /// writer and a memo entry.
    fn reported() -> NotebookRecord {
        NotebookRecord {
            roles: Some(BTreeMap::from([
                (Role::Reporter, codex()),
                (Role::Writer, codex()),
            ])),
            works: Some("0123456789abcdef".into()),
            craft: Some("fedcba9876543210".into()),
            key: Some("ssh-ed25519 hypothetical".into()),
            memos: vec![MemoEntry {
                edition: "2026-11-21".parse().unwrap(),
                harness: Harness::Codex,
                model: "gpt-6-astra".into(),
                passage: "The lead told it.".into(),
            }],
        }
    }

    /// The notebook of the lead of November 20 once a correction of November
    /// 28 is printed with `copy_desk`, over a parent whose lead folder holds
    /// `before`.
    fn corrected_notebook(
        before: Option<&NotebookRecord>,
        copy_desk: Option<Launched>,
    ) -> (Tree, Tree) {
        let newsroom = Newsroom::new();
        let (edition, mut parent) = published(&newsroom, |_| Printed::default());
        let path = format!("{LEAD}/notebook.json");
        match before {
            Some(notebook) => parent.insert(path, json::to_bytes(notebook)),
            None => parent.remove(&path),
        };
        let story = &edition.lead.story;
        let tree = correction(
            &newsroom.store,
            &coverage(&edition.lead, false),
            &newsroom.corrected(story, "2026-11-28"),
            &parent,
            &printed(&[(story, marks("the corrected words"), copy_desk)]),
        )
        .onto(parent.clone());
        (parent, tree)
    }

    #[test]
    fn a_correction_names_the_correcting_days_copy_desk_and_keeps_the_other_roles_and_memos() {
        let (_, tree) = corrected_notebook(Some(&reported()), Some(haiku()));
        let mut expected = reported();
        expected
            .roles
            .as_mut()
            .unwrap()
            .insert(Role::CopyDesk, haiku());
        assert_eq!(notebook(&tree, LEAD), expected);

        // Where the value names no copy desk, the notebook is as it was.
        let (parent, tree) = corrected_notebook(Some(&reported()), None);
        let path = format!("{LEAD}/notebook.json");
        assert_eq!(tree[&path], parent[&path]);
    }

    #[test]
    fn a_later_correction_under_another_model_replaces_the_copy_desks_entry_alone() {
        let mut before = reported();
        before
            .roles
            .as_mut()
            .unwrap()
            .insert(Role::CopyDesk, haiku());
        let sonnet = Launched {
            harness: Harness::Claude,
            model: "claude-sonnet-5-5".into(),
        };
        let (_, tree) = corrected_notebook(Some(&before), Some(sonnet.clone()));
        let mut expected = reported();
        expected
            .roles
            .as_mut()
            .unwrap()
            .insert(Role::CopyDesk, sonnet);
        assert_eq!(notebook(&tree, LEAD), expected);
    }

    #[test]
    fn a_corrected_story_and_a_corrected_brief_with_no_notebook_gain_one_naming_the_copy_desk_alone()
     {
        let alone = NotebookRecord {
            roles: Some(BTreeMap::from([(Role::CopyDesk, haiku())])),
            ..NotebookRecord::default()
        };
        let (_, tree) = corrected_notebook(None, Some(haiku()));
        assert_eq!(notebook(&tree, LEAD), alone);

        let newsroom = Newsroom::new();
        let (edition, mut parent) = published(&newsroom, |_| Printed::default());
        parent.remove(&format!("{BRIEF}/notebook.json"));
        let brief = &edition.briefs[0];
        let tree = correction(
            &newsroom.store,
            &coverage(brief, true),
            &newsroom.corrected(&brief.story, "2026-11-28"),
            &parent,
            &printed(&[(&brief.story, marks("the corrected words"), Some(haiku()))]),
        )
        .onto(parent);
        assert_eq!(notebook(&tree, BRIEF), alone);
        assert!(tree.contains_key(&format!("{BRIEF}/marks.json")));
    }

    #[test]
    fn a_notebook_holding_only_memo_entries_gains_the_copy_desk_and_keeps_them() {
        let memos = NotebookRecord {
            memos: reported().memos,
            ..NotebookRecord::default()
        };
        let (_, tree) = corrected_notebook(Some(&memos), Some(haiku()));
        assert_eq!(
            notebook(&tree, LEAD),
            NotebookRecord {
                roles: Some(BTreeMap::from([(Role::CopyDesk, haiku())])),
                ..memos
            }
        );
    }

    #[test]
    fn every_exported_article_is_the_sealed_file_hash_for_hash() {
        let newsroom = Newsroom::new();
        let (edition, parent) = published(&newsroom, |edition| {
            printed(&[
                (&edition.lead.story, marks("the project"), Some(haiku())),
                (
                    &edition.briefs[0].story,
                    marks("the brief's project"),
                    Some(haiku()),
                ),
            ])
        });
        let story = &edition.lead.story;
        let corrected = newsroom.corrected(story, "2026-11-28");
        let tree = correction(
            &newsroom.store,
            &coverage(&edition.lead, false),
            &corrected,
            &parent,
            &printed(&[(story, marks("the corrected words"), Some(haiku()))]),
        )
        .onto(parent.clone());
        let hash = |tree: &Tree, path: String| json::sha256_hex(&tree[&path]);
        assert_eq!(
            hash(&parent, format!("{LEAD}/article.json")),
            edition.lead.article_sha256
        );
        assert_eq!(
            hash(&parent, format!("{BRIEF}/brief.json")),
            edition.briefs[0].article_sha256
        );
        assert_eq!(
            hash(&tree, format!("{LEAD}/article.json")),
            corrected.article_sha256
        );
        assert_eq!(
            hash(&tree, format!("{LEAD}/corrections/2026-11-28/article.json")),
            edition.lead.article_sha256
        );
    }

    #[test]
    fn the_public_edition_is_unchanged_by_marks() {
        let path = "editions/2026-11-20/edition.json";
        let (_, plain) = published(&Newsroom::new(), |_| Printed::default());
        let (_, linked) = published(&Newsroom::new(), |edition| Printed {
            report: Some("The report.\n".into()),
            ..printed(&[(&edition.lead.story, marks("the project"), Some(haiku()))])
        });
        assert_eq!(plain[path], linked[path]);
    }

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
        for name in [
            "notebook.json",
            "findings.md",
            "schemas/",
            "marks.json",
            "marks.schema.json",
            "copy-desk.md",
            "the links first published with it",
            "laying each link over the story's running text",
        ] {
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
