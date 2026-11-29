//! What a notebook page is rendered from: the record on `main` at one commit,
//! and the addresses where a reader opens that record's files.

use super::{edition_date, head, instant, long_date, markdown};
use crate::article::Article;
use crate::bindings::Harness;
use crate::doctrine;
use crate::filing::Problem;
use crate::findings::{self, Findings, first_sentence};
use crate::ids::{EditionDate, Slug, StoryId};
use crate::json;
use crate::paper::Tree;
use crate::paper::export::{PublicEdition, record_folder};
use crate::paper::records::{InterviewLabel, NotebookRecord, read_source};
use crate::roles::Role;
use maud::{DOCTYPE, Markup, html};
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;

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

    /// The explorer's page for `sha`.
    pub fn commit(&self, sha: &str) -> String {
        format!("{}/commits/{sha}", self.explorer)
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
    /// Where gazette-craft's commits open. Every new day carries a craft
    /// revision; older editions can lack one.
    pub craft: Option<&'a Links>,
}

/// The sources and interviews held directly in a story's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub sources: usize,
    pub interviews: usize,
}

pub fn counts(files: &Tree, folder: &str) -> Counts {
    let prefix = format!("{folder}/sources/");
    Counts {
        sources: files
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter(|name| !name.contains('/') && name.ends_with(".json"))
            .count(),
        interviews: directories(files, &format!("{folder}/interviews/")).len(),
    }
}

/// A story or brief whose folder is held in the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Folder {
    Story(StoryId),
    Brief(EditionDate, Slug),
}

/// Every story and brief folder, in the tree's path order.
pub fn folders(files: &Tree) -> Vec<Folder> {
    files
        .keys()
        .filter_map(|path| {
            let parts: Vec<_> = path.split('/').collect();
            match parts.as_slice() {
                ["editions", date, slug, "article.json"] => {
                    let date = date.parse::<EditionDate>().ok()?;
                    let slug = Slug::new(slug).ok()?;
                    Some(Folder::Story(StoryId::of(&date, &slug)))
                }
                ["editions", date, "briefs", slug, "brief.json"] => {
                    Some(Folder::Brief(date.parse().ok()?, Slug::new(slug).ok()?))
                }
                _ => None,
            }
        })
        .collect()
}

pub fn notebook_path(story: &StoryId) -> String {
    format!("stories/{story}/notebook/index.html")
}

pub fn edition_notebook_path(date: EditionDate) -> String {
    format!("editions/{date}/notebook/index.html")
}

pub fn memo_path(date: EditionDate) -> String {
    format!("editions/{date}/memo/index.html")
}

pub fn story_notebook(record: &RecordAt, story: &StoryId) -> Result<Vec<u8>, String> {
    let (folder, file) = record_folder(record.files, story)
        .ok_or_else(|| format!("the record has no folder for {story}"))?;
    let date = story
        .date()
        .ok_or_else(|| format!("story {story} needs an edition date"))?;
    let article = read_article(record.files, &format!("{folder}/{file}"))?;
    let held = Held::read(record, &folder, date)?;
    let content = html! {
        p class="kicker" { "Notebook · Edition of " (long_date(date.date())) }
        h1 { "How “" (article.title) "” was reported" }
        p class="dateline" {
            "Reported " (long_date(date.date())) " · "
            a href={ "/stories/" (story) "/" } { "Back to the story" }
        }
        (held.sections(&article, file, None)?)
    };
    Ok(page(
        &format!("Notebook: {} — Gazette", article.title),
        content,
        repository_footer(record, "notebook", &folder, true),
    ))
}

pub fn edition_notebook(record: &RecordAt, date: EditionDate) -> Result<Vec<u8>, String> {
    let folder = format!("editions/{date}");
    let edition: PublicEdition = read_json(record.files, &format!("{folder}/edition.json"))?;
    let snapshot = read_findings(record.files, &format!("{folder}/findings.md"))?;
    let mut briefs = Vec::new();
    for brief in &edition.briefs {
        let folder = format!("{folder}/briefs/{}", brief.slug);
        let article = read_article(record.files, &format!("{folder}/brief.json"))?;
        let held = Held::read(record, &folder, date)?;
        briefs.push(html! {
            article class="brief" id=(brief.story) {
                h2 { (article.title) }
                (held.sections(&article, "brief.json", Some(&brief.story))?)
            }
        });
    }
    let content = html! {
        p class="kicker" { "Notebook · Edition of " (long_date(date.date())) }
        h1 { "How the briefs were reported" }
        p class="dateline" {
            (edition_date(date.date())) " · "
            a href={ "/editions/" (date) "/" } { "Back to the edition" }
        }
        @if let Some(findings) = &snapshot {
            section id="snapshot" {
                h2 { "The snapshot" }
                (record_box(Some(findings), None))
                (findings_body(record, &folder, Some(findings)))
            }
        }
        @for brief in briefs { (brief) }
    };
    Ok(page(
        &format!("Notebook: Edition of {} — Gazette", long_date(date.date())),
        content,
        repository_footer(record, "notebook", &folder, true),
    ))
}

pub fn memo_page(record: &RecordAt, date: EditionDate) -> Result<Vec<u8>, String> {
    let path = format!("editions/{date}/memo.md");
    let content = html! {
        p class="kicker" { "The reader’s editor" }
        h1 { "Memo on the edition of " (edition_date(date.date())) }
        (markdown::blocks(read_text(record.files, &path)?))
        p { a href={ "/editions/" (date) "/" } { "Back to the edition" } }
    };
    Ok(page(
        &format!(
            "Memo on the edition of {} — Gazette",
            long_date(date.date())
        ),
        content,
        repository_footer(record, "memo", &path, false),
    ))
}

fn page(title: &str, content: Markup, footer: Markup) -> Vec<u8> {
    let mut bytes = html! {
        (DOCTYPE)
        html lang="en" {
            (head(title))
            body {
                header { a class="nameplate" href="/" { "Gazette" } }
                main class="notebook" { (content) }
                (footer)
            }
        }
    }
    .into_string()
    .into_bytes();
    bytes.push(b'\n');
    bytes
}

fn repository_footer(record: &RecordAt, kind: &str, path: &str, directory: bool) -> Markup {
    html! {
        footer {
            p class="disclosure" { (doctrine::DISCLOSURE) }
            p {
                "This " (kind) " is kept in Gazette’s repository: "
                a href=(record.links.file(record.commit, path)) {
                    (record.links.repository) " " (path) @if directory { "/" }
                }
            }
            p { "Published by Gazette." }
        }
    }
}

/// The records for the sections shared by a story and a brief.
struct Held<'a> {
    at: &'a RecordAt<'a>,
    folder: &'a str,
    date: EditionDate,
    findings: Option<Findings>,
    notebook: Option<NotebookRecord>,
}

impl<'a> Held<'a> {
    fn read(at: &'a RecordAt<'a>, folder: &'a str, date: EditionDate) -> Result<Self, String> {
        let findings = read_findings(at.files, &format!("{folder}/findings.md"))?;
        let path = format!("{folder}/notebook.json");
        let notebook = at
            .files
            .get(&path)
            .map(|bytes| json::parse(bytes, &path))
            .transpose()?;
        Ok(Self {
            at,
            folder,
            date,
            findings,
            notebook,
        })
    }

    fn sections(
        &self,
        article: &Article,
        file: &str,
        brief: Option<&StoryId>,
    ) -> Result<Markup, String> {
        Ok(html! {
            (record_box(self.findings.as_ref(), article.disclosure.as_deref()))
            section id=(anchor(brief, "sources")) {
                (heading("Sources", brief.is_some()))
                p class="rubric" { "What the reporter saw, and when, in the order the story cites them. The title opens the source where it lives; the record beside it opens what Gazette kept." }
                (self.sources(article, brief)?)
            }
            @if brief.is_none() {
                section id="interviews" { (heading("Interviews", false)) (self.interviews()?) }
            }
            section id=(anchor(brief, "findings")) {
                (heading("Standards findings", brief.is_some()))
                (findings_body(self.at, self.folder, self.findings.as_ref()))
            }
            section id=(anchor(brief, "readers-editor")) { (heading("Reader’s editor", brief.is_some())) (self.readers_editor()) }
            section id=(anchor(brief, "corrections")) { (heading("Corrections", brief.is_some())) (self.corrections(file)?) }
            section id=(anchor(brief, "newsroom")) { (heading("Newsroom", brief.is_some())) (self.newsroom()) }
        })
    }

    fn sources(&self, article: &Article, brief: Option<&StoryId>) -> Result<Markup, String> {
        let mut sources = Vec::new();
        for (index, citation) in article.citations().iter().enumerate() {
            let name = citation.rsplit('/').next().unwrap_or(citation);
            let path = format!("{}/sources/{name}", self.folder);
            let source = read_source(read_bytes(self.at.files, &path)?, &path)?;
            let target = source.copy().map_or_else(
                || path.clone(),
                |copy| format!("{}/sources/{copy}", self.folder),
            );
            let host = reqwest::Url::parse(source.public_url())
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_default();
            sources.push(html! {
                li id=(anchor(brief, &format!("source-{}", index + 1))) {
                    a class="source" href=(source.public_url()) { (source.description()) }
                    p class="record" {
                        (host) " · " a href=(self.at.links.file(self.at.commit, &target)) { (source.token()) }
                        " · " (instant(source.captured_at()))
                    }
                }
            });
        }
        Ok(html! { ol class="citations" { @for source in sources { (source) } } })
    }

    fn interviews(&self) -> Result<Markup, String> {
        let names = directories(self.at.files, &format!("{}/interviews/", self.folder));
        let mut interviews = Vec::new();
        for name in &names {
            let folder = format!("{}/interviews/{name}", self.folder);
            let label_path = format!("{folder}/interview.json");
            let label: Option<InterviewLabel> = self
                .at
                .files
                .get(&label_path)
                .map(|bytes| json::parse(bytes, &label_path))
                .transpose()?;
            let description = if let Some(label) = label {
                let date: EditionDate = label
                    .date
                    .parse()
                    .map_err(|problem| format!("{label_path}: {problem}"))?;
                html! {
                    p {
                        "Agent interview, in writing, " (long_date(date.date())) ". Asked by Gazette’s " (role_name(label.asked_by))
                        ". Answered by an agent started to speak for the repository " (short(&label.repository, 12))
                        "… at revision " (short(&label.revision, 7)) ", running " (label.model) " in " (harness_name(label.harness))
                        ". " (count_phrase(label.questions as usize, "question", "questions")) "."
                    }
                }
            } else {
                html! { p { "Published before the notebook." } }
            };
            interviews.push(html! {
                (description)
                p class="links" {
                    a href=(self.at.links.file(self.at.commit, &format!("{folder}/questions.md"))) { "Questions" }
                    " · " a href=(self.at.links.file(self.at.commit, &format!("{folder}/transcript.md"))) { "Transcript" }
                }
            });
        }
        Ok(html! {
            @if names.is_empty() { p { "None." } }
            @for interview in interviews { (interview) }
        })
    }

    fn readers_editor(&self) -> Markup {
        let notebook = self.notebook.as_ref();
        let predates = notebook.is_none_or(NotebookRecord::predates);
        let memo_exists = self
            .at
            .files
            .contains_key(&format!("editions/{}/memo.md", self.date));
        let entries = notebook
            .map(|notebook| notebook.memos.as_slice())
            .unwrap_or_default();
        let own_entry = entries.iter().any(|entry| entry.edition == self.date);
        html! {
            @for entry in entries {
                blockquote { (markdown::blocks(&entry.passage)) }
                p class="attribution" {
                    "From the memo on the edition of " (long_date(entry.edition.date()))
                    ", by Gazette’s reader’s editor, running " (entry.model) " in " (harness_name(entry.harness)) ". "
                    (memo_link(entry.edition))
                }
            }
            @if predates {
                @if entries.is_empty() {
                    p { "Published before the notebook." @if memo_exists { " " (memo_link(self.date)) } }
                } @else if !own_entry && memo_exists {
                    p { "The memo on this edition was published before the notebook. " (memo_link(self.date)) }
                }
            } @else if !own_entry {
                @if memo_exists {
                    p { "The memo on this edition does not single out this story. " (memo_link(self.date)) }
                } @else { p { "Not yet read." } }
            }
        }
    }

    fn corrections(&self, file: &str) -> Result<Markup, String> {
        let dates = directories(self.at.files, &format!("{}/corrections/", self.folder));
        let mut notices = Vec::new();
        for date in &dates {
            let folder = format!("{}/corrections/{date}", self.folder);
            let path = format!("{folder}/notice.md");
            let day: EditionDate = date
                .parse()
                .map_err(|problem| format!("{folder}: {problem}"))?;
            let notice = read_text(self.at.files, &path)?;
            notices.push(html! {
                p {
                    (long_date(day.date())) ". " (markdown::inline(first_sentence(notice.trim()))) " "
                    a href=(self.at.links.file(self.at.commit, &path)) { "Notice" }
                    @if self.at.files.contains_key(&format!("{folder}/findings.md")) {
                        " · " a href=(self.at.links.file(self.at.commit, &format!("{folder}/findings.md"))) { "Standards findings" }
                    }
                    " · " a href=(self.at.links.file(self.at.commit, &format!("{folder}/{file}"))) { "The page as first published" }
                }
            });
        }
        Ok(html! {
            @if dates.is_empty() { p { "None." } }
            @for notice in notices { (notice) }
        })
    }

    /// The roles a notebook names, then the works, the craft and the key
    /// that made the story. A notebook that names no works revision, kept
    /// for a story published before the notebook or imported, prints each
    /// role it names, such as the copy desk that linked a corrected page,
    /// before the sentence that says so.
    fn newsroom(&self) -> Markup {
        let Some(notebook) = self.notebook.as_ref() else {
            return html! { p { "Published before the notebook." } };
        };
        let roles: Vec<_> = notebook
            .roles
            .iter()
            .flat_map(|roles| roles.iter())
            .map(|(role, launched)| {
                format!(
                    "{}, {} in {}",
                    capitalized(role_name(*role)),
                    launched.model,
                    harness_name(launched.harness)
                )
            })
            .collect();
        if notebook.predates() {
            return html! {
                @if !roles.is_empty() { p { (roles.join(" · ")) } }
                p { "Published before the notebook." }
            };
        }
        html! {
            p {
                (roles.join(" · ")) " · gazette-works " (short(notebook.works.as_deref().unwrap_or_default(), 7))
                @if let (Some(sha), Some(craft)) = (notebook.craft.as_deref(), self.at.craft) {
                    " · gazette-craft " a href=(craft.commit(sha)) { (short(sha, 7)) }
                }
                " · signed by " (notebook.key.as_deref().unwrap_or_default())
            }
        }
    }
}

fn record_box(findings: Option<&Findings>, disclosure: Option<&str>) -> Markup {
    html! {
        section class="box" {
            @if let Some(findings) = findings {
                @for line in &findings.box_lines { p { (markdown::inline(line)) } }
            } @else { p { "Published before the notebook." } }
            p { strong { "Interest." } " " (disclosure.unwrap_or("None")) }
        }
    }
}

fn findings_body(record: &RecordAt, folder: &str, findings: Option<&Findings>) -> Markup {
    html! {
        @if let Some(findings) = findings {
            @if findings.material.is_empty() {
                p { "No material findings. " (count_phrase(findings.checks.len(), "check", "checks")) " held." }
            } @else {
                ul { @for item in &findings.material { li { (markdown::inline(first_sentence(item))) } } }
                p { "Repaired before publication. " (count_phrase(findings.checks.len(), "check", "checks")) " held." }
            }
            p { a href=(record.links.file(record.commit, &format!("{folder}/findings.md"))) { "The full findings" } }
        } @else { p { "Published before the notebook." } }
    }
}

fn anchor(brief: Option<&StoryId>, section: &str) -> String {
    match brief {
        Some(story) => format!("{story}-{section}"),
        None => section.to_string(),
    }
}

fn heading(title: &str, brief: bool) -> Markup {
    if brief {
        html! { h3 { (title) } }
    } else {
        html! { h2 { (title) } }
    }
}

fn memo_link(date: EditionDate) -> Markup {
    html! { a href={ "/editions/" (date) "/memo/" } { "Read the memo" } }
}

fn harness_name(harness: Harness) -> &'static str {
    match harness {
        Harness::Codex => "Codex",
        Harness::Claude => "Claude Code",
    }
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::ReadersEditor => "reader’s editor",
        Role::CopyDesk => "copy desk",
        _ => role.name(),
    }
}

fn short(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn count_phrase(count: usize, singular: &str, plural: &str) -> String {
    let number = match count {
        1 => "one".into(),
        2 => "two".into(),
        3 => "three".into(),
        4 => "four".into(),
        5 => "five".into(),
        6 => "six".into(),
        7 => "seven".into(),
        8 => "eight".into(),
        9 => "nine".into(),
        10 => "ten".into(),
        11 => "eleven".into(),
        12 => "twelve".into(),
        _ => count.to_string(),
    };
    format!(
        "{} {}",
        capitalized(&number),
        if count == 1 { singular } else { plural }
    )
}

fn directories(files: &Tree, prefix: &str) -> BTreeSet<String> {
    files
        .keys()
        .filter_map(|path| path.strip_prefix(prefix))
        .filter_map(|path| path.split_once('/').map(|(name, _)| name.to_string()))
        .collect()
}

fn read_bytes<'a>(files: &'a Tree, path: &str) -> Result<&'a [u8], String> {
    files
        .get(path)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("the record has no {path}"))
}

fn read_text<'a>(files: &'a Tree, path: &str) -> Result<&'a str, String> {
    std::str::from_utf8(read_bytes(files, path)?).map_err(|error| format!("{path}: {error}"))
}

fn read_json<T: DeserializeOwned>(files: &Tree, path: &str) -> Result<T, String> {
    json::parse(read_bytes(files, path)?, path)
}

fn read_findings(files: &Tree, path: &str) -> Result<Option<Findings>, String> {
    if !files.contains_key(path) {
        return Ok(None);
    }
    findings::parse(read_text(files, path)?)
        .map(Some)
        .map_err(|problems| {
            format!(
                "{path}: {}",
                problems
                    .iter()
                    .map(Problem::text)
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        })
}

fn read_article(files: &Tree, path: &str) -> Result<Article, String> {
    let mut value: serde_json::Value = read_json(files, path)?;
    if let Some(object) = value.as_object_mut() {
        object.remove("uncertainty");
    }
    json::parse(&json::to_bytes(&value), path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::Harness;
    use crate::ids::{Slug, StoryId};
    use crate::json;
    use crate::paper::records::{
        InterviewKind, InterviewLabel, Launched, MemoEntry, NotebookRecord,
    };
    use crate::roles::Role;
    use std::collections::BTreeMap;

    const COMMIT: &str = "0123456789abcdef";
    const EXPLORER: &str = "https://explorer.example.invalid/nodes/seed/rad:zGazette";
    static LINKS: std::sync::LazyLock<Links> = std::sync::LazyLock::new(|| Links {
        repository: "rad:zGazette".into(),
        explorer: EXPLORER.into(),
    });

    fn record(tree: &Tree) -> RecordAt<'_> {
        static EMPTY: Tree = Tree::new();
        RecordAt {
            before: &EMPTY,
            files: tree,
            commit: COMMIT,
            links: &LINKS,
            craft: None,
        }
    }

    fn story(id: &str) -> StoryId {
        id.parse().unwrap()
    }
    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    fn full_record() -> NotebookRecord {
        NotebookRecord {
            roles: Some(
                Role::ALL
                    .into_iter()
                    .take(5)
                    .map(|role| {
                        (
                            role,
                            Launched {
                                harness: Harness::Codex,
                                model: "gpt-6-astra".into(),
                            },
                        )
                    })
                    .collect(),
            ),
            works: Some("071312b0123456789".into()),
            craft: None,
            key: Some("did:key:zGazette".into()),
            memos: vec![],
        }
    }

    fn article(title: &str, citations: &[&str]) -> Vec<u8> {
        json::to_bytes(&serde_json::json!({
            "title": title, "standfirst": "A hypothetical report.", "disclosure": "Disclosed.",
            "body": [{"type":"paragraph", "text":"The record holds.", "citations":citations}]
        }))
    }

    fn full() -> Tree {
        let mut tree = Tree::new();
        tree.insert("editions/2026-10-25/edition.json".into(), json::to_bytes(&serde_json::json!({
            "date":"2026-10-25", "lead":{"story":"2026-10-25-lead", "slug":"lead"},
            "talker":null, "stories":[], "briefs":[{"story":"2026-10-25-short", "slug":"short"}], "corrections":[]
        })));
        for folder in [
            "editions/2026-10-25",
            "editions/2026-10-25/lead",
            "editions/2026-10-25/briefs/short",
        ] {
            tree.insert(
                format!("{folder}/findings.md"),
                gazette_fakes::harness::SHAPED_FINDINGS.as_bytes().to_vec(),
            );
        }
        tree.insert(
            "editions/2026-10-25/lead/article.json".into(),
            article(
                "The lead",
                &[
                    "evidence/sources/z.json",
                    "evidence/sources/a.json",
                    "evidence/sources/z.json",
                ],
            ),
        );
        tree.insert(
            "editions/2026-10-25/briefs/short/brief.json".into(),
            article("Story short", &[]),
        );
        tree.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            json::to_bytes(&full_record()),
        );
        tree.insert(
            "editions/2026-10-25/briefs/short/notebook.json".into(),
            json::to_bytes(&full_record()),
        );
        tree.insert("editions/2026-10-25/lead/sources/z.json".into(), json::to_bytes(&serde_json::json!({
            "kind":"file", "public_url":"https://x.invalid/file", "captured_at":"2026-10-25T12:30:00Z", "description":"The file", "repository":"rad:zRepository", "commit":"073780f0123456789", "path":"file.rs"
        })));
        tree.insert("editions/2026-10-25/lead/sources/a.json".into(), json::to_bytes(&serde_json::json!({
            "kind":"capture", "public_url":"https://x.invalid/capture", "captured_at":"2026-10-25T13:00:00Z", "description":"The capture", "file":"copy"
        })));
        tree.insert(
            "editions/2026-10-25/lead/sources/copy".into(),
            b"Held text".to_vec(),
        );
        tree.insert(
            "editions/2026-10-25/lead/interviews/project/interview.json".into(),
            json::to_bytes(&InterviewLabel {
                kind: InterviewKind::AgentInWriting,
                date: "2026-10-25".into(),
                asked_by: Role::Reporter,
                repository: "rad:zRepositoryLong".into(),
                revision: "64849800123456789".into(),
                harness: Harness::Codex,
                model: "gpt-6-astra".into(),
                questions: 5,
            }),
        );
        for folder in ["editions/2026-10-25/lead", "editions/2026-10-17/earlier"] {
            for file in ["questions.md", "transcript.md"] {
                tree.insert(
                    format!("{folder}/interviews/project/{file}"),
                    b"Interview text.".to_vec(),
                );
            }
        }
        tree.insert(
            "editions/2026-10-17/earlier/article.json".into(),
            article("Earlier", &["evidence/sources/old.json"]),
        );
        tree.insert("editions/2026-10-17/earlier/sources/old.json".into(), json::to_bytes(&serde_json::json!({
            "public_url":"https://x.invalid/old", "captured_at":"2026-10-17T00:00:00Z", "description":"The earlier source", "file":"old-copy", "revision":"64849800123456789"
        })));
        tree.insert(
            "editions/2026-10-17/memo.md".into(),
            b"The earlier memo.".to_vec(),
        );
        tree
    }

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
    #[test]
    fn a_notebook_quotes_every_record_and_links_each_at_the_commit() {
        let page = text(story_notebook(&record(&full()), &story("2026-10-25-lead")).unwrap());
        for part in [
            "Notebook · Edition of October 25, 2026",
            "How “The lead” was reported",
            "<strong>What the records establish.</strong>",
            "<strong>Interest.</strong> Disclosed.",
            "commit 073780f",
            "copy held",
            "Asked by Gazette’s reporter.",
            "running gpt-6-astra in Codex. Five questions.",
            "Repaired before publication. Two checks held.",
            "Not yet read.",
            "None.",
            "Observer, gpt-6-astra in Codex · Desk, gpt-6-astra in Codex",
            "· gazette-works 071312b · signed by did:key:",
        ] {
            assert!(page.contains(part), "{part}\n{page}");
        }
        assert!(
            page.contains(&format!(
                "{EXPLORER}/tree/{COMMIT}/editions/2026-10-25/lead/findings.md"
            )),
            "{page}"
        );
        assert_eq!(page.matches("class=\"source\"").count(), 2);
    }

    #[test]
    fn the_newsroom_line_links_the_craft_revision_the_notebook_names() {
        let mut tree = full();
        let sha = "4f3b702c043356e2319a3bed798224cf7bde66d6";
        tree.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            json::to_bytes(&NotebookRecord {
                craft: Some(sha.into()),
                ..full_record()
            }),
        );
        let craft = Links {
            repository: "rad:zCraft".into(),
            explorer: "https://explorer.example.invalid/nodes/seed/rad:zCraft".into(),
        };
        let at = RecordAt {
            craft: Some(&craft),
            ..record(&tree)
        };
        let page = text(story_notebook(&at, &story("2026-10-25-lead")).unwrap());
        assert!(
            page.contains(&format!(
                "· gazette-works 071312b · gazette-craft <a href=\"https://explorer.example.invalid/nodes/seed/rad:zCraft/commits/{sha}\">4f3b702</a> · signed by"
            )),
            "{page}"
        );

        // Without the craft's links, or a notebook that names no revision,
        // the line ends at the works.
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(!page.contains("gazette-craft"), "{page}");
        let full = full();
        let unnamed = RecordAt {
            craft: Some(&craft),
            ..record(&full)
        };
        let page = text(story_notebook(&unnamed, &story("2026-10-25-lead")).unwrap());
        assert!(!page.contains("gazette-craft"), "{page}");
    }

    /// The Newsroom section of a notebook page.
    fn newsroom(page: &str) -> &str {
        let start = page.find("id=\"newsroom\"").unwrap();
        let end = start + page[start..].find("</section>").unwrap();
        &page[start..end]
    }

    fn haiku() -> Launched {
        Launched {
            harness: Harness::Claude,
            model: "claude-haiku-5-5".into(),
        }
    }

    #[test]
    fn the_newsroom_line_names_the_copy_desk() {
        let mut tree = full();
        let mut notebook = full_record();
        notebook
            .roles
            .as_mut()
            .unwrap()
            .insert(Role::CopyDesk, haiku());
        tree.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            json::to_bytes(&notebook),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            newsroom(&page).contains(
                "Standards, gpt-6-astra in Codex · Copy desk, claude-haiku-5-5 in Claude Code · gazette-works 071312b · signed by"
            ),
            "{page}"
        );
    }

    #[test]
    fn a_notebook_that_names_a_role_and_no_works_revision_prints_the_role() {
        let mut tree = full();
        tree.insert(
            "editions/2026-10-17/earlier/notebook.json".into(),
            json::to_bytes(&NotebookRecord {
                roles: Some(BTreeMap::from([(Role::CopyDesk, haiku())])),
                ..NotebookRecord::default()
            }),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-17-earlier")).unwrap());
        assert_eq!(
            newsroom(&page)
                .split_once('>')
                .unwrap()
                .1
                .split("</h2>")
                .nth(1)
                .unwrap(),
            "<p>Copy desk, claude-haiku-5-5 in Claude Code</p><p>Published before the notebook.</p>"
        );
        assert!(!newsroom(&page).contains("gazette-works"), "{page}");
        // The rest of the page says what it said of the story before.
        assert_eq!(page.matches("Published before the notebook.").count(), 5);
    }

    #[test]
    fn a_notebook_without_the_copy_desk_reads_and_prints_as_before() {
        let earlier = br#"{"roles":{"writer":{"harness":"codex","model":"gpt-6-astra"}},"works":"071312b0123456789","key":"did:key:zGazette","memos":[]}"#;
        let record_read: NotebookRecord = json::parse(earlier, "notebook.json").unwrap();
        assert!(
            !record_read
                .roles
                .as_ref()
                .unwrap()
                .contains_key(&Role::CopyDesk)
        );
        let mut tree = full();
        tree.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            earlier.to_vec(),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            newsroom(&page).contains(
                "<p>Writer, gpt-6-astra in Codex · gazette-works 071312b · signed by did:key:zGazette</p>"
            ),
            "{page}"
        );
        assert!(!page.contains("Copy desk"), "{page}");
    }

    #[test]
    fn a_story_published_before_the_notebook_says_so_in_each_slot_and_links_what_it_has() {
        let page = text(story_notebook(&record(&full()), &story("2026-10-17-earlier")).unwrap());
        assert_eq!(page.matches("Published before the notebook.").count(), 5); // box, interview, findings, reader's editor, newsroom
        assert!(page.contains("copy held · revision 6484980"), "{page}");
        assert!(
            page.contains(">Questions</a>") && page.contains(">Transcript</a>"),
            "{page}"
        );
        assert!(page.contains("/editions/2026-10-17/memo/"), "{page}");
    }

    #[test]
    fn a_memo_that_does_not_single_out_the_story_says_so_and_later_memos_are_quoted() {
        let mut tree = full();
        tree.insert(
            "editions/2026-10-25/memo.md".into(),
            b"The paper held.\n".to_vec(),
        );
        tree.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            json::to_bytes(&NotebookRecord {
                memos: vec![MemoEntry {
                    edition: "2026-10-26".parse().unwrap(),
                    harness: Harness::Claude,
                    model: "claude-opus-5-5".into(),
                    passage: "The follow-up cites [the lead](https://x.invalid/l).".into(),
                }],
                ..full_record()
            }),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            page.contains("The memo on this edition does not single out this story."),
            "{page}"
        );
        let quote = &page[page.find("<blockquote>").unwrap()..page.find("</blockquote>").unwrap()];
        assert_eq!(quote, "<blockquote><p>The follow-up cites the lead.</p>");
        assert!(page.contains("From the memo on the edition of October 26, 2026, by Gazette’s reader’s editor, running claude-opus-5-5 in Claude Code."), "{page}");
    }

    #[test]
    fn the_edition_notebook_heads_the_briefs_with_the_snapshot() {
        let page = text(edition_notebook(&record(&full()), "2026-10-25".parse().unwrap()).unwrap());
        let snapshot = page.find("<h2>The snapshot</h2>").unwrap();
        let brief = page.find("<h2>Story short</h2>").unwrap();
        assert!(snapshot < brief, "{page}");
        assert!(!page.contains("Interviews"), "{page}");
        assert!(page.contains("How the briefs were reported"), "{page}");
    }

    #[test]
    fn counts_are_the_folders() {
        assert_eq!(
            counts(&full(), "editions/2026-10-25/lead"),
            Counts {
                sources: 2,
                interviews: 1
            }
        );
    }

    #[test]
    fn sources_follow_citations_and_link_pointers_and_copies_at_the_commit() {
        let page = text(story_notebook(&record(&full()), &story("2026-10-25-lead")).unwrap());
        assert!(page.find(">The file</a>").unwrap() < page.find(">The capture</a>").unwrap());
        for (path, label) in [
            ("sources/z.json", "commit 073780f"),
            ("sources/copy", "copy held"),
            ("interviews/project/questions.md", "Questions"),
            ("interviews/project/transcript.md", "Transcript"),
        ] {
            assert!(
                page.contains(&format!(
                    "href=\"{EXPLORER}/tree/{COMMIT}/editions/2026-10-25/lead/{path}\">{label}</a>"
                )),
                "{page}"
            );
        }
        assert!(page.contains("x.invalid · "));
        assert!(page.contains("October 25, 2026, 12:30 UTC"));
        assert!(page.contains("repository rad:zReposit… at revision 6484980"));
        assert!(page.contains("<li>The headline said every user.</li>"));
        assert!(!page.contains("The record names free accounts."));
        assert!(page.contains("<li id=\"source-1\">"));
    }

    #[test]
    fn a_clean_pass_singular_counts_and_a_memo_for_this_edition() {
        let mut tree = full();
        let folder = "editions/2026-10-25/lead";
        let findings = gazette_fakes::harness::SHAPED_FINDINGS
            .replace(
                "- The headline said every user. The record names free accounts.",
                "None.",
            )
            .replace("- The count,\n  as wrapped.\n", "");
        tree.insert(format!("{folder}/findings.md"), findings.into_bytes());
        tree.insert(
            format!("{folder}/article.json"),
            json::to_bytes(&serde_json::json!({"title":"<The lead>", "standfirst":"", "body":[]})),
        );
        let mut label: InterviewLabel = json::parse(
            &tree[&format!("{folder}/interviews/project/interview.json")],
            "label",
        )
        .unwrap();
        label.questions = 1;
        label.harness = Harness::Claude;
        tree.insert(
            format!("{folder}/interviews/project/interview.json"),
            json::to_bytes(&label),
        );
        tree.insert(
            format!("{folder}/notebook.json"),
            json::to_bytes(&NotebookRecord {
                memos: vec![MemoEntry {
                    edition: "2026-10-25".parse().unwrap(),
                    harness: Harness::Codex,
                    model: "model".into(),
                    passage: "A **passage**. <script>text</script>".into(),
                }],
                ..full_record()
            }),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            page.contains("No material findings. One check held."),
            "{page}"
        );
        assert!(page.contains("in Claude Code. One question."), "{page}");
        assert!(page.contains("<strong>Interest.</strong> None"), "{page}");
        assert!(page.contains("How “&lt;The lead&gt;” was reported"));
        assert!(page.contains("A <strong>passage</strong>. &lt;script&gt;text&lt;/script&gt;"));
        assert!(!page.contains("Not yet read."));
        assert!(!page.contains("does not single out"));
    }

    #[test]
    fn corrections_link_each_held_file_in_date_order() {
        let mut tree = full();
        for (date, name) in [("2026-10-27", "Second"), ("2026-10-26", "First")] {
            let folder = format!("editions/2026-10-25/lead/corrections/{date}");
            tree.insert(
                format!("{folder}/notice.md"),
                format!("{name} notice. More detail.").into_bytes(),
            );
            tree.insert(format!("{folder}/article.json"), b"{}".to_vec());
        }
        tree.insert(
            "editions/2026-10-25/lead/corrections/2026-10-26/findings.md".into(),
            b"Full findings".to_vec(),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            page.find("October 26, 2026. First notice.").unwrap()
                < page.find("October 27, 2026. Second notice.").unwrap()
        );
        assert!(!page.contains("More detail."));
        for path in [
            "2026-10-26/notice.md",
            "2026-10-26/findings.md",
            "2026-10-26/article.json",
            "2026-10-27/article.json",
        ] {
            assert!(page.contains(&format!(
                "{EXPLORER}/tree/{COMMIT}/editions/2026-10-25/lead/corrections/{path}"
            )));
        }
    }

    #[test]
    fn a_two_paragraph_correction_quotes_only_its_first_sentence() {
        for notice in [
            "The count was ten.\n\nIt was nine.",
            "The count was ten.\nIt was nine.\n\nThe record is corrected.",
        ] {
            let mut tree = full();
            tree.insert(
                "editions/2026-10-25/lead/corrections/2026-10-26/notice.md".into(),
                notice.as_bytes().to_vec(),
            );
            let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
            assert!(
                page.contains("October 26, 2026. The count was ten. "),
                "{page}"
            );
            assert!(!page.contains("It was nine."), "{notice:?}\n{page}");
            assert!(!page.contains("The record is corrected."), "{page}");
            assert!(page.contains(&format!(
                "{EXPLORER}/tree/{COMMIT}/editions/2026-10-25/lead/corrections/2026-10-26/notice.md\">Notice</a>"
            )), "{page}");
        }
    }

    #[test]
    fn an_earlier_record_keeps_later_memo_entries_and_its_empty_state() {
        let mut tree = full();
        tree.insert(
            "editions/2026-10-17/earlier/notebook.json".into(),
            json::to_bytes(&NotebookRecord {
                memos: vec![MemoEntry {
                    edition: "2026-10-26".parse().unwrap(),
                    harness: Harness::Codex,
                    model: "model".into(),
                    passage: "Later attention.".into(),
                }],
                ..NotebookRecord::default()
            }),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-17-earlier")).unwrap());
        assert_eq!(page.matches("Published before the notebook.").count(), 4);
        assert!(page.contains("<blockquote><p>Later attention.</p></blockquote>"));
        assert!(page.contains("The memo on this edition was published before the notebook. "));
        assert!(page.contains("/editions/2026-10-26/memo/"));
    }

    #[test]
    fn the_memo_is_markdown_with_its_edition_and_record_links() {
        let tree = full();
        let date = "2026-10-17".parse().unwrap();
        let page = text(memo_page(&record(&tree), date).unwrap());
        assert!(page.contains("<title>Memo on the edition of October 17, 2026 — Gazette</title>"));
        assert!(page.contains("<p class=\"kicker\">The reader’s editor</p>"));
        assert!(page.contains("<h1>Memo on the edition of Saturday, October 17, 2026</h1>"));
        assert!(page.contains("<p>The earlier memo.</p>"));
        assert!(page.contains("href=\"/editions/2026-10-17/\">Back to the edition</a>"));
        assert!(page.contains(&format!(
            "{EXPLORER}/tree/{COMMIT}/editions/2026-10-17/memo.md"
        )));
        assert!(page.contains("This memo is kept in Gazette’s repository: "));
    }

    #[test]
    fn paths_counts_and_folders_use_only_the_named_layout() {
        assert_eq!(
            notebook_path(&story("2026-10-25-lead")),
            "stories/2026-10-25-lead/notebook/index.html"
        );
        let date = "2026-10-25".parse().unwrap();
        assert_eq!(
            edition_notebook_path(date),
            "editions/2026-10-25/notebook/index.html"
        );
        assert_eq!(memo_path(date), "editions/2026-10-25/memo/index.html");
        let mut tree = full();
        for path in [
            "editions/2026-10-25/lead/sources/nested/other.json",
            "editions/2026-10-25/lead/interviews/loose.md",
            "editions/2026-10-25/lead/corrections/2026-10-26/article.json",
            "elsewhere/article.json",
            "editions/bad/slug/article.json",
        ] {
            tree.insert(path.into(), vec![]);
        }
        assert_eq!(
            counts(&tree, "editions/2026-10-25/lead"),
            Counts {
                sources: 2,
                interviews: 1
            }
        );
        assert_eq!(
            counts(&tree, "missing"),
            Counts {
                sources: 0,
                interviews: 0
            }
        );
        assert_eq!(
            folders(&tree),
            vec![
                Folder::Story(story("2026-10-17-earlier")),
                Folder::Brief(date, Slug::new("short").unwrap()),
                Folder::Story(story("2026-10-25-lead"))
            ]
        );
    }

    #[test]
    fn pages_read_only_the_published_tree_and_name_unreadable_records() {
        let tree = full();
        let mut before = tree.clone();
        before.insert(
            "editions/2026-10-25/lead/notebook.json".into(),
            b"broken".to_vec(),
        );
        let at = RecordAt {
            before: &before,
            ..record(&tree)
        };
        assert_eq!(
            story_notebook(&at, &story("2026-10-25-lead")).unwrap(),
            story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap()
        );
        let mut broken = tree.clone();
        broken.insert(
            "editions/2026-10-25/lead/sources/z.json".into(),
            b"broken".to_vec(),
        );
        assert!(
            story_notebook(&record(&broken), &story("2026-10-25-lead"))
                .unwrap_err()
                .contains("editions/2026-10-25/lead/sources/z.json")
        );
        assert!(
            memo_page(&record(&tree), "2026-10-25".parse().unwrap())
                .unwrap_err()
                .contains("editions/2026-10-25/memo.md")
        );
        assert!(story_notebook(&record(&tree), &story("2026-10-25-missing")).is_err());
    }

    #[test]
    fn multiple_briefs_keep_edition_order_and_have_distinct_record_anchors() {
        let mut tree = full();
        let mut edition: PublicEdition =
            read_json(&tree, "editions/2026-10-25/edition.json").unwrap();
        edition.briefs.push(crate::paper::export::PublicPlaced {
            story: story("2026-10-25-alpha"),
            slug: Slug::new("alpha").unwrap(),
        });
        tree.insert(
            "editions/2026-10-25/edition.json".into(),
            json::to_bytes(&edition),
        );
        tree.remove("editions/2026-10-25/findings.md");
        for slug in ["short", "alpha"] {
            let folder = format!("editions/2026-10-25/briefs/{slug}");
            tree.insert(
                format!("{folder}/brief.json"),
                article(&format!("Story {slug}"), &["evidence/sources/a.json"]),
            );
            tree.insert(
                format!("{folder}/sources/a.json"),
                tree["editions/2026-10-25/lead/sources/a.json"].clone(),
            );
        }
        tree.insert(
            "editions/2026-10-25/briefs/alpha/corrections/2026-10-26/notice.md".into(),
            b"The count changed.".to_vec(),
        );
        let page = text(edition_notebook(&record(&tree), "2026-10-25".parse().unwrap()).unwrap());
        assert!(
            page.find("<h2>Story short</h2>").unwrap() < page.find("<h2>Story alpha</h2>").unwrap()
        );
        assert!(!page.contains("The snapshot"));
        assert!(page.contains("<h3>Sources</h3>"));
        assert!(page.contains(&format!("{EXPLORER}/tree/{COMMIT}/editions/2026-10-25/briefs/alpha/corrections/2026-10-26/brief.json")));
        let ids: Vec<_> = page
            .split(" id=\"")
            .skip(1)
            .map(|part| part.split('"').next().unwrap())
            .collect();
        assert_eq!(
            ids.len(),
            ids.iter().collect::<BTreeSet<_>>().len(),
            "duplicate anchors: {ids:?}"
        );
    }

    #[test]
    fn interviews_follow_names_and_use_words_through_twelve_then_digits() {
        let mut tree = full();
        let path = "editions/2026-10-25/lead/interviews/project/interview.json";
        let mut label: InterviewLabel = read_json(&tree, path).unwrap();
        for (questions, expected) in [(12, "Twelve questions."), (13, "13 questions.")] {
            label.questions = questions;
            tree.insert(path.into(), json::to_bytes(&label));
            let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
            assert!(page.contains(expected), "{page}");
        }
        tree.insert(
            "editions/2026-10-25/lead/interviews/alpha/transcript.md".into(),
            b"An earlier interview.".to_vec(),
        );
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            page.find("interviews/alpha/transcript.md").unwrap()
                < page.find("interviews/project/transcript.md").unwrap()
        );
        tree.retain(|path, _| !path.starts_with("editions/2026-10-25/lead/interviews/"));
        let page = text(story_notebook(&record(&tree), &story("2026-10-25-lead")).unwrap());
        assert!(
            page.contains("<section id=\"interviews\"><h2>Interviews</h2><p>None.</p></section>")
        );
    }
}
