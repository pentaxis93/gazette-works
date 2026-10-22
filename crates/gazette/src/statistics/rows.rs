//! The statistics record's rows, monthly files and staged collector cursor.

use super::{COLLECTIONS, CURSOR, DIR};
use crate::error::{Context, Error, Result};
use crate::ids::EditionDate;
use crate::store::{Ref, Store};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Status {
    Ok,
    Incomplete,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Kind {
    #[serde(rename = "repository.observed")]
    RepositoryObserved,
    #[serde(rename = "repository.withdrawn")]
    RepositoryWithdrawn,
    #[serde(rename = "repository.returned")]
    RepositoryReturned,
    #[serde(rename = "commit.observed")]
    CommitObserved,
    #[serde(rename = "patch.observed")]
    PatchObserved,
    #[serde(rename = "patch.changed")]
    PatchChanged,
    #[serde(rename = "issue.observed")]
    IssueObserved,
    #[serde(rename = "issue.changed")]
    IssueChanged,
    #[serde(rename = "tag.observed")]
    TagObserved,
    #[serde(rename = "identity.observed")]
    IdentityObserved,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::RepositoryObserved => "repository.observed",
            Self::RepositoryWithdrawn => "repository.withdrawn",
            Self::RepositoryReturned => "repository.returned",
            Self::CommitObserved => "commit.observed",
            Self::PatchObserved => "patch.observed",
            Self::PatchChanged => "patch.changed",
            Self::IssueObserved => "issue.observed",
            Self::IssueChanged => "issue.changed",
            Self::TagObserved => "tag.observed",
            Self::IdentityObserved => "identity.observed",
        }
    }
}

pub const KINDS: [Kind; 10] = [
    Kind::RepositoryObserved,
    Kind::RepositoryWithdrawn,
    Kind::RepositoryReturned,
    Kind::CommitObserved,
    Kind::PatchObserved,
    Kind::PatchChanged,
    Kind::IssueObserved,
    Kind::IssueChanged,
    Kind::TagObserved,
    Kind::IdentityObserved,
];

pub const METRICS: [&str; 11] = [
    "seed.repositories",
    "seed.identities",
    "seed.issues",
    "seed.patches",
    "seed.seeders",
    "site.identities",
    "site.repositories",
    "site.issues",
    "site.commits",
    "site.patches",
    "site.releases",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollectionRow {
    pub day: EditionDate,
    pub collected_at: String,
    pub node: String,
    pub collector: String,
    pub codebook: String,
    pub baseline: Ref,
    pub previous: Option<Ref>,
    pub sources: BTreeMap<String, Status>,
    pub detail: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerRow {
    pub observed: EditionDate,
    pub kind: Kind,
    pub subject: String,
    pub id: String,
    pub occurred: Option<String>,
    pub attributes: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateRow {
    pub day: EditionDate,
    pub collected_at: String,
    pub metric: String,
    pub scope: String,
    pub value: Option<u64>,
    pub status: Status,
    pub source: String,
    pub attributes: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryCursor {
    pub listed: bool,
    pub heads: BTreeMap<String, String>,
    pub activity: BTreeMap<String, Ref>,
    pub tags: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmarks {
    pub repositories: BTreeMap<String, RepositoryCursor>,
    pub identities: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub collection: Option<CollectionRow>,
    pub ledger: Vec<LedgerRow>,
    pub state: Vec<StateRow>,
    pub after: Bookmarks,
    pub retire: Option<Ref>,
    /// The length in bytes of each file the plan appends to, as it stood when
    /// the plan was staged: where the plan's rows begin. `stage` fills it.
    pub offsets: BTreeMap<Ref, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub bookmarks: Bookmarks,
    pub pending: Option<Plan>,
}

pub fn month_file(table: &str, date: &EditionDate) -> Result<Ref> {
    Ref::new(format!(
        "{DIR}/{table}/{:04}-{:02}.jsonl",
        date.date().year(),
        u8::from(date.date().month())
    ))
}

pub fn lines<T: Serialize>(rows: &[T]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in rows {
        bytes.extend(serde_json::to_vec(row).expect("statistics rows serialize to JSON"));
        bytes.push(b'\n');
    }
    bytes
}

/// Appends `block` to `file` at `offset`, the file's length when the plan
/// that carries the block was staged. A file still that long gets the block;
/// a file whose bytes from `offset` are the block already has it; any other
/// content means the record changed under the plan, and is an error.
pub fn append_at(store: &Store, file: &Ref, offset: u64, block: &[u8]) -> Result<()> {
    let mut bytes = store.read_if_present(file)?.unwrap_or_default();
    let start = usize::try_from(offset)
        .ok()
        .filter(|start| *start <= bytes.len());
    match start {
        Some(start) if start == bytes.len() => {
            bytes.extend_from_slice(block);
            store.replace(file, &bytes)
        }
        Some(start) if bytes[start..] == *block => Ok(()),
        _ => Err(Error::new(format!(
            "{file} changed under the pending statistics plan"
        ))),
    }
}

/// The bytes the plan appends to each file, the collection row last.
fn blocks(plan: &Plan) -> Result<Vec<(Ref, Vec<u8>)>> {
    let mut tables: BTreeMap<Ref, Vec<u8>> = BTreeMap::new();
    for row in &plan.ledger {
        tables
            .entry(month_file("ledger", &row.observed)?)
            .or_default()
            .extend(lines(std::slice::from_ref(row)));
    }
    for row in &plan.state {
        tables
            .entry(month_file("state", &row.day)?)
            .or_default()
            .extend(lines(std::slice::from_ref(row)));
    }
    let mut blocks: Vec<_> = tables.into_iter().collect();
    if let Some(collection) = &plan.collection {
        blocks.push((
            Ref::new(COLLECTIONS)?,
            lines(std::slice::from_ref(collection)),
        ));
    }
    Ok(blocks)
}

pub fn read_rows<T: DeserializeOwned>(store: &Store, file: &Ref) -> Result<Vec<T>> {
    let bytes = store.read_if_present(file)?.unwrap_or_default();
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).context(|| format!("cannot parse {file}")))
        .collect()
}

pub fn read_table<T: DeserializeOwned>(store: &Store, table: &str) -> Result<Vec<T>> {
    let directory = Ref::new(format!("{DIR}/{table}"))?;
    let mut rows = Vec::new();
    for name in store.list(&directory)? {
        if name.ends_with(".jsonl") {
            rows.extend(read_rows(store, &directory.join(&name)?)?);
        }
    }
    Ok(rows)
}

pub fn load_cursor(store: &Store) -> Result<Cursor> {
    match store.read_if_present(&Ref::new(CURSOR)?)? {
        Some(bytes) => crate::json::parse(&bytes, CURSOR).map_err(Error::new),
        None => Ok(Cursor::default()),
    }
}

pub fn save_cursor(store: &Store, cursor: &Cursor) -> Result<()> {
    store.replace_json(&Ref::new(CURSOR)?, cursor)
}

/// Records where the plan's rows will begin in each file it appends to, and
/// saves the plan in the cursor as pending.
pub fn stage(store: &Store, cursor: &mut Cursor, mut plan: Plan) -> Result<()> {
    plan.offsets.clear();
    for (file, _) in blocks(&plan)? {
        let length = store.read_if_present(&file)?.map_or(0, |bytes| bytes.len());
        plan.offsets.insert(
            file,
            u64::try_from(length).expect("a file length fits in u64"),
        );
    }
    cursor.pending = Some(plan);
    save_cursor(store, cursor)
}

/// Writes the pending plan's rows at the offsets `stage` recorded, removes
/// the file it retires, and only then moves the bookmarks and clears the
/// plan, so a run interrupted at any point finishes the same plan next time
/// without writing a line twice.
pub fn apply(store: &Store, cursor: &mut Cursor) -> Result<()> {
    let Some(plan) = cursor.pending.as_ref() else {
        return Ok(());
    };
    for (file, block) in blocks(plan)? {
        let offset = *plan.offsets.get(&file).ok_or_else(|| {
            Error::new(format!(
                "the pending statistics plan has no offset for {file}"
            ))
        })?;
        append_at(store, &file, offset, &block)?;
    }
    if let Some(file) = &plan.retire
        && store.exists(file)?
    {
        match fs::remove_file(store.path(file)) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(Error::new(format!("cannot remove {file}: {error}"))),
        }
    }
    cursor.bookmarks = plan.after.clone();
    cursor.pending = None;
    save_cursor(store, cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    #[test]
    fn rows_serialize_with_their_keys_in_order() {
        let row = LedgerRow {
            observed: "2026-10-22".parse().unwrap(),
            kind: Kind::CommitObserved,
            subject: "rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW".into(),
            id: "b160ed9".into(),
            occurred: Some("2026-10-21T18:02:40+00:00".into()),
            attributes: BTreeMap::from([("head".to_string(), json!("refs/heads/main"))]),
        };
        assert_eq!(
            String::from_utf8(lines(&[row])).unwrap(),
            "{\"observed\":\"2026-10-22\",\"kind\":\"commit.observed\",\"subject\":\"rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW\",\"id\":\"b160ed9\",\"occurred\":\"2026-10-21T18:02:40+00:00\",\"attributes\":{\"head\":\"refs/heads/main\"}}\n"
        );
        assert_eq!(
            serde_json::to_string(&Status::Incomplete).unwrap(),
            "\"incomplete\""
        );
        assert!(Status::Ok < Status::Incomplete && Status::Incomplete < Status::Failed);
        let names = [
            "repository.observed",
            "repository.withdrawn",
            "repository.returned",
            "commit.observed",
            "patch.observed",
            "patch.changed",
            "issue.observed",
            "issue.changed",
            "tag.observed",
            "identity.observed",
        ];
        assert_eq!(KINDS.map(Kind::name), names);
        for (kind, name) in KINDS.into_iter().zip(names) {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(name));
            assert_eq!(serde_json::from_value::<Kind>(json!(name)).unwrap(), kind);
        }
        assert_eq!(METRICS.len(), 11);
        assert_eq!(
            month_file("ledger", &"2026-10-22".parse().unwrap())
                .unwrap()
                .as_str(),
            "statistics/ledger/2026-10.jsonl"
        );
        let date = time::Date::from_calendar_date(2026, time::Month::January, 2).unwrap();
        assert_eq!(EditionDate::from(date).to_string(), "2026-01-02");
    }

    #[test]
    fn a_block_is_appended_at_its_offset_once() {
        let (_dir, store) = store();
        let file = r("statistics/ledger/2026-10.jsonl");
        assert!(read_rows::<Value>(&store, &file).unwrap().is_empty());
        assert!(read_table::<Value>(&store, "ledger").unwrap().is_empty());
        append_at(&store, &file, 0, b"a\n").unwrap();
        append_at(&store, &file, 0, b"a\n").unwrap();
        append_at(&store, &file, 2, b"b\n").unwrap();
        assert_eq!(store.read(&file).unwrap(), b"a\nb\n");
        for (offset, block) in [
            (0, &b"b\n"[..]),
            (2, b"a\n"),
            (6, b"c\n"),
            (u64::MAX, b"c\n"),
        ] {
            let error = append_at(&store, &file, offset, block)
                .unwrap_err()
                .to_string();
            assert!(error.contains(file.as_str()), "{error}");
        }
        assert_eq!(store.read(&file).unwrap(), b"a\nb\n");

        let error = read_rows::<Value>(&store, &file).unwrap_err().to_string();
        assert!(error.contains(file.as_str()), "{error}");
        let file = r("statistics/state/2026-10.jsonl");
        let one = b"{\"value\":1}\n";
        append_at(&store, &file, 0, one).unwrap();
        append_at(&store, &file, 0, one).unwrap();
        append_at(&store, &file, 12, b"{\"value\":2}\n").unwrap();
        assert_eq!(
            read_rows::<Value>(&store, &file).unwrap(),
            [json!({"value": 1}), json!({"value": 2})]
        );
        // An identical block staged at the file's new length is another
        // plan's rows, and is written.
        append_at(&store, &file, 24, one).unwrap();
        assert_eq!(read_rows::<Value>(&store, &file).unwrap().len(), 3);

        store
            .replace(&r("statistics/state/2026-09.jsonl"), b"{\"value\":0}\n\n")
            .unwrap();
        store
            .replace(&r("statistics/state/notes.txt"), b"notes")
            .unwrap();
        assert_eq!(
            read_table::<Value>(&store, "state").unwrap(),
            [
                json!({"value": 0}),
                json!({"value": 1}),
                json!({"value": 2}),
                json!({"value": 1})
            ]
        );
    }

    #[test]
    fn an_apply_interrupted_after_retiring_its_file_finishes_without_duplicates() {
        let (_dir, store) = store();
        let day: EditionDate = "2026-10-18".parse().unwrap();
        let state = StateRow {
            day,
            collected_at: "2026-10-22T00:04:11Z".into(),
            metric: "site.commits".into(),
            scope: "https://weforge.example.invalid/".into(),
            value: Some(5),
            status: Status::Ok,
            source: "site capture".into(),
            attributes: BTreeMap::from([(
                "imported_from".to_string(),
                serde_json::json!("statistics.jsonl"),
            )]),
        };
        let after = Bookmarks {
            identities: BTreeSet::from(["hypothetical-node".into()]),
            ..Bookmarks::default()
        };
        let retire = r("statistics.jsonl");
        let plan = Plan {
            collection: None,
            ledger: Vec::new(),
            state: vec![state.clone()],
            after: after.clone(),
            retire: Some(retire.clone()),
            offsets: BTreeMap::new(),
        };

        // The retired file is removed before the cursor moves: when it cannot
        // be removed, the plan stays pending.
        let mut cursor = load_cursor(&store).unwrap();
        stage(&store, &mut cursor, plan).unwrap();
        let staged = cursor.pending.clone();
        assert!(staged.is_some());
        std::os::unix::fs::symlink("elsewhere", store.path(&retire)).unwrap();
        assert!(apply(&store, &mut cursor).is_err());
        assert_eq!(load_cursor(&store).unwrap().pending, staged);
        fs::remove_file(store.path(&retire)).unwrap();

        // What the interrupted apply left behind: its rows written and the
        // retired file gone, with the cursor still pending.
        let state_file = month_file("state", &day).unwrap();
        assert_eq!(
            read_rows::<StateRow>(&store, &state_file).unwrap(),
            std::slice::from_ref(&state)
        );
        let mut cursor = load_cursor(&store).unwrap();
        apply(&store, &mut cursor).unwrap();
        assert_eq!(read_rows::<StateRow>(&store, &state_file).unwrap(), [state]);
        assert!(!store.exists(&retire).unwrap());
        assert_eq!(load_cursor(&store).unwrap(), cursor);
        assert!(cursor.pending.is_none());
        assert_eq!(cursor.bookmarks, after);
    }

    #[test]
    fn a_staged_plan_applies_once_and_moves_the_bookmarks() {
        let (_dir, store) = store();
        let mut cursor = load_cursor(&store).unwrap();
        assert_eq!(cursor, Cursor::default());
        let day = "2026-10-22".parse().unwrap();
        let collected_at = "2026-10-22T08:00:00+00:00".to_string();
        let subject = "rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW".to_string();
        let after = Bookmarks {
            repositories: BTreeMap::from([(
                subject.clone(),
                RepositoryCursor {
                    listed: true,
                    heads: BTreeMap::from([("refs/heads/main".into(), "b160ed9".into())]),
                    activity: BTreeMap::from([("issues".into(), r("observations/issues.json"))]),
                    tags: BTreeSet::from(["v1.0".into()]),
                },
            )]),
            identities: BTreeSet::from(["hypothetical-node".into()]),
        };
        let collection = CollectionRow {
            day,
            collected_at: collected_at.clone(),
            node: "hypothetical-node".into(),
            collector: "gazette".into(),
            codebook: "hypothetical-codebook-hash".into(),
            baseline: r("observations/baseline.json"),
            previous: None,
            sources: BTreeMap::from([("seed".into(), Status::Ok)]),
            detail: Vec::new(),
        };
        let ledger = LedgerRow {
            observed: day,
            kind: Kind::RepositoryObserved,
            subject,
            id: "b160ed9".into(),
            occurred: None,
            attributes: BTreeMap::new(),
        };
        let state = StateRow {
            day,
            collected_at,
            metric: "seed.repositories".into(),
            scope: "hypothetical-node".into(),
            value: Some(1),
            status: Status::Ok,
            source: "seed".into(),
            attributes: BTreeMap::new(),
        };
        let retire = r("statistics/retired.json");
        store.replace(&retire, b"{}\n").unwrap();
        let plan = Plan {
            collection: Some(collection.clone()),
            ledger: vec![ledger.clone()],
            state: vec![state.clone()],
            after: after.clone(),
            retire: Some(retire.clone()),
            offsets: BTreeMap::from([(r("stale"), 9)]),
        };
        let ledger_file = r("statistics/ledger/2026-10.jsonl");
        let state_file = r("statistics/state/2026-10.jsonl");
        stage(&store, &mut cursor, plan.clone()).unwrap();
        assert_eq!(load_cursor(&store).unwrap(), cursor);
        let staged = Plan {
            offsets: BTreeMap::from([
                (r(COLLECTIONS), 0),
                (ledger_file.clone(), 0),
                (state_file.clone(), 0),
            ]),
            ..plan.clone()
        };
        assert_eq!(cursor.pending, Some(staged));
        assert_eq!(cursor.bookmarks, Bookmarks::default());
        assert!(!store.exists(&r(COLLECTIONS)).unwrap());

        append_at(&store, &ledger_file, 0, &lines(&plan.ledger)).unwrap();
        cursor = load_cursor(&store).unwrap();
        apply(&store, &mut cursor).unwrap();
        apply(&store, &mut cursor).unwrap();
        assert_eq!(
            read_rows::<CollectionRow>(&store, &r(COLLECTIONS)).unwrap(),
            [collection]
        );
        assert_eq!(
            read_rows::<LedgerRow>(&store, &ledger_file).unwrap(),
            [ledger]
        );
        assert_eq!(read_rows::<StateRow>(&store, &state_file).unwrap(), [state]);
        for file in [r(COLLECTIONS), ledger_file, state_file.clone()] {
            assert_eq!(
                store
                    .read(&file)
                    .unwrap()
                    .iter()
                    .filter(|byte| **byte == b'\n')
                    .count(),
                1
            );
        }
        assert_eq!(cursor.bookmarks, after);
        assert!(cursor.pending.is_none());
        assert_eq!(load_cursor(&store).unwrap(), cursor);
        assert!(!store.exists(&retire).unwrap());

        // The same rows staged again are a new plan: they begin at the
        // files' new ends, and are written.
        stage(&store, &mut cursor, plan.clone()).unwrap();
        apply(&store, &mut cursor).unwrap();
        assert_eq!(read_table::<LedgerRow>(&store, "ledger").unwrap().len(), 2);
        assert_eq!(read_table::<StateRow>(&store, "state").unwrap().len(), 2);
        assert_eq!(
            read_rows::<CollectionRow>(&store, &r(COLLECTIONS))
                .unwrap()
                .len(),
            2
        );
        assert!(load_cursor(&store).unwrap().pending.is_none());

        // A pending plan whose file changed under it stops, and stays pending.
        stage(&store, &mut cursor, plan).unwrap();
        let mut changed = store.read(&state_file).unwrap();
        changed.extend_from_slice(b"{}\n");
        store.replace(&state_file, &changed).unwrap();
        let error = apply(&store, &mut cursor).unwrap_err().to_string();
        assert!(error.contains(state_file.as_str()), "{error}");
        assert!(load_cursor(&store).unwrap().pending.is_some());
        assert!(
            String::from_utf8(store.read(&r(CURSOR)).unwrap())
                .unwrap()
                .starts_with("{\n  \"bookmarks\": {\n")
        );
    }
}
