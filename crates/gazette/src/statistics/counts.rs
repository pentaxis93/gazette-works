//! The page of counts: levels and first observations compiled from the
//! statistics record at collection, so no role adds up rows by reading them.

use super::DIR;
use super::rows::{self, KINDS, LedgerRow, METRICS, StateRow, Status};
use crate::error::Result;
use crate::ids::EditionDate;
use crate::store::{Ref, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use time::Duration;

pub const PAGE: &str = "counts.md";

/// The rows of one table, and the files of it that could not be read.
struct Table<T> {
    rows: Vec<T>,
    unreadable: Vec<String>,
}

/// Reads every monthly file of `table`, keeping the rows of each file that
/// parses and naming each file that does not.
fn read<T: serde::de::DeserializeOwned>(store: &Store, table: &str) -> Table<T> {
    let mut found = Table {
        rows: Vec::new(),
        unreadable: Vec::new(),
    };
    let directory = match Ref::new(format!("{DIR}/{table}")) {
        Ok(directory) => directory,
        Err(error) => {
            found.unreadable.push(format!("{DIR}/{table}/ ({error})"));
            return found;
        }
    };
    let names = match store.list(&directory) {
        Ok(names) => names,
        Err(error) => {
            found.unreadable.push(format!("{directory}/ ({error})"));
            return found;
        }
    };
    for name in names.iter().filter(|name| name.ends_with(".jsonl")) {
        let file = directory.join(name);
        match file
            .as_ref()
            .map_err(ToString::to_string)
            .and_then(|file| rows::read_rows(store, file).map_err(|error| error.to_string()))
        {
            Ok(rows) => found.rows.extend(rows),
            Err(error) => found
                .unreadable
                .push(format!("{directory}/{name} ({error})")),
        }
    }
    found
}

/// The page of counts for the edition of `date`, whose collection day it is.
pub fn render(store: &Store, date: &EditionDate) -> String {
    let state: Table<StateRow> = read(store, "state");
    let ledger: Table<LedgerRow> = read(store, "ledger");
    let mut page = String::from("# Counts from the statistics record\n\n");
    page.push_str(
        "Each count below is compiled from the statistics record, whose codebook describes every file. A count a story prints comes from this page or from a query of the record that can be shown.\n\n",
    );
    for file in state.unreadable.iter().chain(&ledger.unreadable) {
        writeln!(
            page,
            "The record's file {file} could not be read; the counts below leave it out.\n"
        )
        .expect("writing to a string succeeds");
    }
    levels(&mut page, &state.rows, date);
    first_observations(&mut page, &ledger.rows, date);
    page
}

/// Writes the page for the edition of `date` under the day.
pub fn write_day_page(store: &Store, date: &EditionDate) -> Result<Ref> {
    let reference = Ref::new(format!("days/{date}/{PAGE}"))?;
    store.replace(&reference, render(store, date).as_bytes())?;
    Ok(reference)
}

fn day(date: &EditionDate, before: i64) -> EditionDate {
    (date.date() - Duration::days(before)).into()
}

/// The levels table: each metric and scope the record holds, on the
/// collection day and seven and thirty days before, from the latest row of
/// that day, metric and scope.
fn levels(page: &mut String, rows: &[StateRow], date: &EditionDate) {
    page.push_str("## Levels\n\n");
    let days = [*date, day(date, 7), day(date, 30)];
    if !rows.iter().any(|row| row.day == *date) {
        writeln!(
            page,
            "The record holds no rows for {date}: the day's collection could not write them.\n"
        )
        .expect("writing to a string succeeds");
    }
    let mut pairs: BTreeSet<(usize, &str, &str)> = BTreeSet::new();
    // The latest row of each day, metric and scope: the record only appends,
    // so a later line replaces an earlier one.
    let mut latest: BTreeMap<(EditionDate, &str, &str), &StateRow> = BTreeMap::new();
    for row in rows {
        let order = METRICS
            .iter()
            .position(|metric| *metric == row.metric)
            .unwrap_or(METRICS.len());
        pairs.insert((order, row.metric.as_str(), row.scope.as_str()));
        latest.insert((row.day, row.metric.as_str(), row.scope.as_str()), row);
    }
    if pairs.is_empty() {
        page.push_str("The record holds no levels yet.\n\n");
        return;
    }
    writeln!(
        page,
        "| Metric | Scope | {} | {} (7 days before) | {} (30 days before) |\n| --- | --- | --- | --- | --- |",
        days[0], days[1], days[2]
    )
    .expect("writing to a string succeeds");
    for (_, metric, scope) in pairs {
        let cells = days.map(|day| match latest.get(&(day, metric, scope)) {
            None => "no row".to_string(),
            Some(row) => {
                let value = row
                    .value
                    .map_or_else(|| "no value".to_string(), |value| value.to_string());
                match row.status {
                    Status::Ok => value,
                    Status::Incomplete => format!("{value} (incomplete)"),
                    Status::Failed => format!("{value} (failed)"),
                }
            }
        });
        writeln!(
            page,
            "| {metric} | {scope} | {} | {} | {} |",
            cells[0], cells[1], cells[2]
        )
        .expect("writing to a string succeeds");
    }
    page.push('\n');
}

/// The ledger's first observations of each kind by collection day over the
/// thirty days that end on the collection day, with each kind's total over
/// those days and since the record began.
fn first_observations(page: &mut String, rows: &[LedgerRow], date: &EditionDate) {
    page.push_str("## First observations\n\n");
    let first = day(date, 29);
    let kinds: Vec<&str> = KINDS
        .iter()
        .map(|kind| kind.name())
        .filter(|name| rows.iter().any(|row| row.kind.name() == *name))
        .collect();
    if kinds.is_empty() {
        page.push_str("The ledger holds no first observations yet.\n");
        return;
    }
    let mut by_day: BTreeMap<EditionDate, BTreeMap<&str, u64>> = BTreeMap::new();
    let mut window: BTreeMap<&str, u64> = BTreeMap::new();
    let mut ever: BTreeMap<&str, u64> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.observed <= *date) {
        let kind = row.kind.name();
        *ever.entry(kind).or_default() += 1;
        if row.observed >= first {
            *by_day
                .entry(row.observed)
                .or_default()
                .entry(kind)
                .or_default() += 1;
            *window.entry(kind).or_default() += 1;
        }
    }
    writeln!(
        page,
        "First observations by the day Gazette first saw them, from {first} to {date}, newest first; a day with none is left out.\n"
    )
    .expect("writing to a string succeeds");
    let count = |counts: &BTreeMap<&str, u64>, kind: &str| counts.get(kind).copied().unwrap_or(0);
    writeln!(
        page,
        "| Day | {} |\n| --- |{}",
        kinds.join(" | "),
        " --- |".repeat(kinds.len())
    )
    .expect("writing to a string succeeds");
    for (observed, counts) in by_day.iter().rev() {
        let cells: Vec<String> = kinds
            .iter()
            .map(|kind| count(counts, kind).to_string())
            .collect();
        writeln!(page, "| {observed} | {} |", cells.join(" | "))
            .expect("writing to a string succeeds");
    }
    for (label, totals) in [
        ("Total, these thirty days", &window),
        ("Total since the record began", &ever),
    ] {
        let cells: Vec<String> = kinds
            .iter()
            .map(|kind| count(totals, kind).to_string())
            .collect();
        writeln!(page, "| {label} | {} |", cells.join(" | "))
            .expect("writing to a string succeeds");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statistics::rows::Kind;

    const SEED: &str = "z6MkHypotheticalSeedNode";
    const REPOSITORY: &str = "rad:zHypotheticalRepository";

    fn state(day: &str, metric: &str, scope: &str, value: Option<u64>, status: Status) -> StateRow {
        StateRow {
            day: day.parse().unwrap(),
            collected_at: format!("{day}T00:04:11Z"),
            metric: metric.into(),
            scope: scope.into(),
            value,
            status,
            source: "seed listing".into(),
            attributes: BTreeMap::new(),
        }
    }

    fn ledger(observed: &str, kind: Kind, id: &str) -> LedgerRow {
        LedgerRow {
            observed: observed.parse().unwrap(),
            kind,
            subject: REPOSITORY.into(),
            id: id.into(),
            occurred: None,
            attributes: BTreeMap::new(),
        }
    }

    fn write<T: serde::Serialize>(store: &Store, file: &str, rows: &[T]) {
        store
            .replace(&Ref::new(file).unwrap(), &rows::lines(rows))
            .unwrap();
    }

    fn newsroom() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    fn page(store: &Store) -> String {
        render(store, &"2026-11-12".parse().unwrap())
    }

    #[test]
    fn the_counts_page_gives_each_level_today_and_seven_and_thirty_days_before() {
        let (_dir, store) = newsroom();
        write(
            &store,
            "statistics/state/2026-10.jsonl",
            &[
                state("2026-10-13", "seed.repositories", SEED, Some(9), Status::Ok),
                state(
                    "2026-10-13",
                    "seed.seeders",
                    REPOSITORY,
                    Some(2),
                    Status::Ok,
                ),
            ],
        );
        write(
            &store,
            "statistics/state/2026-11.jsonl",
            &[
                state(
                    "2026-11-05",
                    "seed.repositories",
                    SEED,
                    Some(11),
                    Status::Ok,
                ),
                state(
                    "2026-11-12",
                    "seed.repositories",
                    SEED,
                    Some(10),
                    Status::Ok,
                ),
                // A later row of the same day, metric and scope is the level.
                state(
                    "2026-11-12",
                    "seed.repositories",
                    SEED,
                    Some(12),
                    Status::Ok,
                ),
                state(
                    "2026-11-12",
                    "seed.seeders",
                    REPOSITORY,
                    None,
                    Status::Failed,
                ),
                state(
                    "2026-11-12",
                    "site.commits",
                    "https://site.invalid",
                    Some(40),
                    Status::Incomplete,
                ),
            ],
        );
        let page = page(&store);
        assert!(
            page.starts_with("# Counts from the statistics record\n\n"),
            "{page}"
        );
        assert!(
            page.contains(
                "compiled from the statistics record, whose codebook describes every file"
            )
        );
        assert!(
            page.contains(concat!(
                "| Metric | Scope | 2026-11-12 | 2026-11-05 (7 days before) | 2026-10-13 (30 days before) |\n",
                "| --- | --- | --- | --- | --- |\n",
                "| seed.repositories | z6MkHypotheticalSeedNode | 12 | 11 | 9 |\n",
                "| seed.seeders | rad:zHypotheticalRepository | no value (failed) | no row | 2 |\n",
                "| site.commits | https://site.invalid | 40 (incomplete) | no row | no row |\n",
            )),
            "{page}"
        );
        assert!(!page.contains("could not write them"), "{page}");
    }

    #[test]
    fn the_counts_page_totals_first_observations_by_kind() {
        let (_dir, store) = newsroom();
        write(
            &store,
            "statistics/ledger/2026-09.jsonl",
            &[ledger("2026-09-01", Kind::CommitObserved, "c0")],
        );
        write(
            &store,
            "statistics/ledger/2026-11.jsonl",
            &[
                ledger("2026-11-08", Kind::CommitObserved, "c1"),
                ledger("2026-11-08", Kind::CommitObserved, "c2"),
                ledger("2026-11-09", Kind::IssueObserved, "i1"),
                ledger("2026-11-10", Kind::CommitObserved, "c3"),
                ledger("2026-11-12", Kind::CommitObserved, "c4"),
                ledger("2026-11-12", Kind::IssueObserved, "i2"),
                // A row after the collection day is not the edition's.
                ledger("2026-11-13", Kind::CommitObserved, "c5"),
            ],
        );
        let page = page(&store);
        assert!(
            page.contains(concat!(
                "First observations by the day Gazette first saw them, from 2026-10-14 to 2026-11-12, newest first; a day with none is left out.\n\n",
                "| Day | commit.observed | issue.observed |\n",
                "| --- | --- | --- |\n",
                "| 2026-11-12 | 1 | 1 |\n",
                "| 2026-11-10 | 1 | 0 |\n",
                "| 2026-11-09 | 0 | 1 |\n",
                "| 2026-11-08 | 2 | 0 |\n",
                "| Total, these thirty days | 4 | 2 |\n",
                "| Total since the record began | 5 | 2 |\n",
            )),
            "{page}"
        );
    }

    #[test]
    fn a_day_without_rows_says_so() {
        let (_dir, store) = newsroom();
        assert!(page(&store).contains(concat!(
            "## Levels\n\nThe record holds no rows for 2026-11-12: the day's collection could not write them.\n\n",
            "The record holds no levels yet.\n\n",
            "## First observations\n\nThe ledger holds no first observations yet.\n",
        )));
        write(
            &store,
            "statistics/state/2026-11.jsonl",
            &[state(
                "2026-11-11",
                "seed.repositories",
                SEED,
                Some(12),
                Status::Ok,
            )],
        );
        let page = page(&store);
        assert!(
            page.contains("The record holds no rows for 2026-11-12"),
            "{page}"
        );
        assert!(
            page.contains(
                "| seed.repositories | z6MkHypotheticalSeedNode | no row | no row | no row |\n"
            ),
            "{page}"
        );
    }

    #[test]
    fn an_unreadable_ledger_month_is_named_and_the_day_goes_on() {
        let (_dir, store) = newsroom();
        write(
            &store,
            "statistics/state/2026-11.jsonl",
            &[state(
                "2026-11-12",
                "seed.repositories",
                SEED,
                Some(12),
                Status::Ok,
            )],
        );
        write(
            &store,
            "statistics/ledger/2026-10.jsonl",
            &[ledger("2026-10-20", Kind::CommitObserved, "c1")],
        );
        store
            .replace(
                &Ref::new("statistics/ledger/2026-11.jsonl").unwrap(),
                b"{\"observed\":\"2026-11-12\",\"kind\":\"commit.observed\"\nnot json\n",
            )
            .unwrap();
        let date = "2026-11-12".parse().unwrap();
        let reference = write_day_page(&store, &date).unwrap();
        let page = String::from_utf8(store.read(&reference).unwrap()).unwrap();
        assert!(
            page.contains("The record's file statistics/ledger/2026-11.jsonl (cannot parse statistics/ledger/2026-11.jsonl"),
            "{page}"
        );
        assert!(
            page.contains("could not be read; the counts below leave it out.\n\n"),
            "{page}"
        );
        assert!(
            page.contains(
                "| seed.repositories | z6MkHypotheticalSeedNode | 12 | no row | no row |\n"
            ),
            "{page}"
        );
        assert!(
            page.contains("| Total since the record began | 1 |\n"),
            "{page}"
        );
        assert_eq!(reference.as_str(), "days/2026-11-12/counts.md");
    }
}
