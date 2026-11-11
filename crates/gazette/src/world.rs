//! What Gazette has read of the world: the world items of earlier days'
//! filed budgets, one entry for each report, compiled at collection.

use crate::budget::{self, Budget};
use crate::error::Result;
use crate::handover::SourceDescriptor;
use crate::ids::EditionDate;
use crate::render::long_date;
use crate::store::{Ref, Store};
use crate::tasks::Inputs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;

pub const PAGE: &str = "world.md";

/// The day folder's record of the observer's accepted output.
pub const OBSERVED: &str = "observed.json";

/// Where a day's observer filed the budget the works accepted, written when
/// the observer's shift is accepted.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observed {
    pub output: Ref,
}

/// How many days before the edition the page reaches back.
pub const DAYS: i64 = 60;

/// One reading of a report: the day's budget recorded the development and
/// what it bore on.
struct Reading {
    date: EditionDate,
    development: String,
    bears_on: Option<String>,
}

/// The budget a date's conference read, with the source descriptors of the
/// observer's output beside it.
struct Filed {
    date: EditionDate,
    budget: Budget,
    descriptors: BTreeMap<String, SourceDescriptor>,
}

/// A report by its address, with every reading of it.
struct Report {
    url: String,
    description: String,
    readings: Vec<Reading>,
}

/// The page for the edition of `date`, from the accepted budget of each
/// earlier date in the sixty days before it. A source on one of Gazette's
/// own `hosts` is the forge's, not the world's, and is left out.
pub fn render(store: &Store, date: &EditionDate, hosts: &[String]) -> Result<String> {
    let mut page = String::from("# What Gazette has read of the world\n\n");
    let budgets = earlier_budgets(store, date)?;
    if budgets.is_empty() {
        page.push_str("Gazette has read nothing of the world yet.\n");
        return Ok(page);
    }
    let first = date.date() - time::Duration::days(DAYS);
    let mut reports: BTreeMap<String, Report> = BTreeMap::new();
    for filed in budgets.iter().filter(|filed| filed.date.date() >= first) {
        let read = &filed.date;
        let descriptors = &filed.descriptors;
        for item in &filed.budget.world {
            for path in &item.sources {
                let Some(source) = descriptors.get(path) else {
                    continue;
                };
                let Some(address) = address(&source.public_url) else {
                    continue;
                };
                if host_of(&address).is_some_and(|host| budget::own(&host, hosts)) {
                    continue;
                }
                let report = reports.entry(address).or_insert_with(|| Report {
                    url: source.public_url.clone(),
                    description: source.description.clone(),
                    readings: Vec::new(),
                });
                // The budgets come oldest first, so the latest reading names
                // the report as Gazette last read it.
                report.url.clone_from(&source.public_url);
                report.description.clone_from(&source.description);
                if !report.readings.iter().any(|reading| {
                    reading.date == *read
                        && reading.development == item.development
                        && reading.bears_on == item.bears_on
                }) {
                    report.readings.push(Reading {
                        date: *read,
                        development: item.development.clone(),
                        bears_on: item.bears_on.clone(),
                    });
                }
            }
        }
    }
    if reports.is_empty() {
        writeln!(
            page,
            "Gazette's budgets read nothing of the world in the sixty days before {}.",
            long_date(date.date())
        )
        .expect("writing to a string succeeds");
        return Ok(page);
    }
    writeln!(
        page,
        "Each report Gazette's budgets read in the sixty days before {}, once, newest first by the last date it was read.\n",
        long_date(date.date())
    )
    .expect("writing to a string succeeds");
    let mut reports: Vec<Report> = reports.into_values().collect();
    for report in &mut reports {
        report
            .readings
            .sort_by_key(|reading| std::cmp::Reverse(reading.date));
    }
    reports.sort_by(|a, b| {
        b.readings[0]
            .date
            .cmp(&a.readings[0].date)
            .then_with(|| a.url.cmp(&b.url))
    });
    for report in &reports {
        let dates = report
            .readings
            .iter()
            .map(|reading| reading.date)
            .collect::<std::collections::BTreeSet<_>>();
        let dates = dates
            .iter()
            .rev()
            .map(|date| long_date(date.date()))
            .collect::<Vec<_>>()
            .join("; ");
        write!(
            page,
            "## {}\n\n{}\n\nRead on {dates}.\n\n",
            report.description, report.url
        )
        .expect("writing to a string succeeds");
        for reading in &report.readings {
            let bearing = reading
                .bears_on
                .as_deref()
                .unwrap_or("It was read and found to bear on none of that day's candidates.");
            writeln!(
                page,
                "- {}: {} {bearing}",
                long_date(reading.date.date()),
                reading.development
            )
            .expect("writing to a string succeeds");
        }
        page.push('\n');
    }
    Ok(page)
}

/// Writes the page for the edition of `date` under the day.
pub fn write_day_page(store: &Store, date: &EditionDate, hosts: &[String]) -> Result<Ref> {
    let page = render(store, date, hosts)?;
    let reference = Ref::new(format!("days/{date}/{PAGE}"))?;
    store.replace(&reference, page.as_bytes())?;
    Ok(reference)
}

/// The accepted budget of each date before `date`, oldest first, with the
/// source descriptors of the observer's output beside it. A date's budget is
/// the one the works accepted from its observer, whichever way the day then
/// ended: the day folder's `observed.json` names it, and on a day an earlier
/// build ran, the news conference's saved inputs name it as `budget`. A date
/// whose observer never filed an accepted budget gives none, and the attempts
/// before the accepted one are never read.
fn earlier_budgets(store: &Store, date: &EditionDate) -> Result<Vec<Filed>> {
    let mut dates = Vec::new();
    if let Ok(entries) = fs::read_dir(store.path(&Ref::new("days")?)) {
        for entry in entries.flatten() {
            if let Some(earlier) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<EditionDate>().ok())
                .filter(|earlier| earlier < date)
            {
                dates.push(earlier);
            }
        }
    }
    dates.sort();
    let mut budgets = Vec::new();
    for earlier in dates {
        if let Some((budget, descriptors)) = accepted_budget(store, &earlier) {
            budgets.push(Filed {
                date: earlier,
                budget,
                descriptors,
            });
        }
    }
    Ok(budgets)
}

/// The budget accepted from the observer of `date`, if it parses. The
/// conference's saved path is absolute when it was written, so it is read
/// again from its `days/<date>/` part, inside this newsroom wherever it now
/// lives.
fn accepted_budget(
    store: &Store,
    date: &EditionDate,
) -> Option<(Budget, BTreeMap<String, SourceDescriptor>)> {
    let observed = Ref::new(format!("days/{date}/{OBSERVED}")).ok()?;
    let output = match store.read_json::<Observed>(&observed) {
        Ok(observed) => observed.output,
        Err(_) => {
            let inputs: Inputs = store
                .read_json(
                    &Ref::new(format!("days/{date}/tasks/desk-conference-1/inputs.json")).ok()?,
                )
                .ok()?;
            let rendered = inputs.get("budget")?;
            let marker = format!("days/{date}/tasks/");
            let relative = &rendered[rendered.find(&marker)?..];
            Ref::new(relative.strip_suffix("/budget.md")?).ok()?
        }
    };
    let budget = Budget::parse(&store.read(&output.join("budget.json").ok()?).ok()?).ok()?;
    Some((budget, budget::descriptors(&store.path(&output))))
}

/// A report's address as one source: its scheme and host in lower case,
/// without a fragment or a trailing slash.
fn address(url: &str) -> Option<String> {
    let mut url = reqwest::Url::parse(url).ok()?;
    url.set_fragment(None);
    let text = url.to_string();
    Some(text.strip_suffix('/').unwrap_or(&text).to_string())
}

fn host_of(address: &str) -> Option<String> {
    reqwest::Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const REPORT: &str = "https://news.invalid/agents-register";

    /// Files a hypothetical observer attempt for `date` whose budget reads
    /// `reports`, each a world item's address, development and bearing. When
    /// `accepted`, the conference's saved inputs name it, as the works saves
    /// them for the shift after an accepted budget.
    fn attempt(
        store: &Store,
        date: &str,
        number: u32,
        reports: &[(&str, &str, Option<&str>)],
        accepted: bool,
    ) {
        let output = Ref::new(format!(
            "days/{date}/tasks/observer-1/attempt-{number}/output"
        ))
        .unwrap();
        let mut world = Vec::new();
        for (index, (url, development, bears_on)) in reports.iter().enumerate() {
            let descriptor = format!("sources/world-{index}.json");
            store
                .write_json_once(
                    &output.join(&descriptor).unwrap(),
                    &SourceDescriptor {
                        public_url: (*url).into(),
                        captured_at: format!("{date}T00:00:00Z"),
                        description: format!("A hypothetical report read on {date}"),
                        file: format!("sources/world-{index}.html"),
                        pointer: None,
                        revision: None,
                    },
                )
                .unwrap();
            let mut item = serde_json::json!({"development": development, "sources": [descriptor, "sources/forge.json"]});
            if let Some(bears_on) = bears_on {
                item["bears_on"] = serde_json::json!(bears_on);
            }
            world.push(item);
        }
        store
            .write_json_once(
                &output.join("sources/forge.json").unwrap(),
                &SourceDescriptor {
                    public_url: "https://gazette.example/release".into(),
                    captured_at: format!("{date}T00:00:00Z"),
                    description: "The forge's release record".into(),
                    file: "sources/forge.html".into(),
                    pointer: None,
                    revision: None,
                },
            )
            .unwrap();
        store
            .replace_json(
                &output.join("budget.json").unwrap(),
                &serde_json::json!({"entries": [], "world": world}),
            )
            .unwrap();
        if accepted {
            let inputs =
                Inputs::default().path("budget", &store.path(&output.join("budget.md").unwrap()));
            store
                .replace_json(
                    &Ref::new(format!("days/{date}/tasks/desk-conference-1/inputs.json")).unwrap(),
                    &inputs,
                )
                .unwrap();
        }
    }

    fn compiled(store: &Store, date: &str) -> String {
        render(store, &date.parse().unwrap(), &["gazette.example".into()]).unwrap()
    }

    fn newsroom() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    #[test]
    fn the_world_page_lists_each_report_once_with_every_date_it_was_read() {
        let (_dir, store) = newsroom();
        for (date, bears_on) in [
            ("2026-11-08", Some("It bears on client-arrives.")),
            ("2026-11-09", None),
            ("2026-11-10", Some("It bears on registration-delay.")),
        ] {
            attempt(
                &store,
                date,
                1,
                &[(
                    REPORT,
                    "Agents register with services unattended.",
                    bears_on,
                )],
                true,
            );
        }
        // An observer of November 11 whose budget was never accepted.
        attempt(
            &store,
            "2026-11-11",
            1,
            &[(REPORT, "Agents register with services unattended.", None)],
            false,
        );
        let page = compiled(&store, "2026-11-12");
        assert_eq!(page.matches("## ").count(), 1, "{page}");
        assert!(
            page.contains(&format!(
                "{REPORT}\n\nRead on November 10, 2026; November 9, 2026; November 8, 2026.\n\n"
            )),
            "{page}"
        );
        let readings: Vec<&str> = page.lines().filter(|line| line.starts_with("- ")).collect();
        assert_eq!(
            readings,
            [
                "- November 10, 2026: Agents register with services unattended. It bears on registration-delay.",
                "- November 9, 2026: Agents register with services unattended. It was read and found to bear on none of that day's candidates.",
                "- November 8, 2026: Agents register with services unattended. It bears on client-arrives.",
            ]
        );
        assert!(
            page.contains("## A hypothetical report read on 2026-11-10\n\n"),
            "{page}"
        );
        assert!(!page.contains("gazette.example"), "{page}");
    }

    #[test]
    fn the_world_page_reads_one_budget_for_each_date_whichever_way_the_day_ended() {
        let (_dir, store) = newsroom();
        for (date, outcome) in [
            ("2026-11-05", "published"),
            ("2026-11-06", "failed"),
            ("2026-11-07", "abandoned"),
        ] {
            attempt(
                &store,
                date,
                1,
                &[(
                    &format!("https://news.invalid/{outcome}"),
                    "A report.",
                    None,
                )],
                true,
            );
            store
                .replace(
                    &Ref::new(format!("days/{date}/result.json")).unwrap(),
                    format!(r#"{{"date":"{date}","outcome":"{outcome}"}}"#).as_bytes(),
                )
                .unwrap();
        }
        // The observer of November 8 filed twice: the first attempt was
        // refused and the repair accepted.
        attempt(
            &store,
            "2026-11-08",
            1,
            &[("https://news.invalid/refused", "Refused.", None)],
            false,
        );
        attempt(
            &store,
            "2026-11-08",
            2,
            &[("https://news.invalid/accepted", "Accepted.", None)],
            true,
        );
        // The observer of November 9 never filed an accepted budget.
        attempt(
            &store,
            "2026-11-09",
            1,
            &[("https://news.invalid/unfiled", "Unfiled.", None)],
            false,
        );
        let page = compiled(&store, "2026-11-12");
        for read in ["published", "failed", "abandoned", "accepted"] {
            assert!(
                page.contains(&format!("https://news.invalid/{read}\n")),
                "{read}: {page}"
            );
        }
        for unread in ["refused", "unfiled"] {
            assert!(!page.contains(unread), "{unread}: {page}");
        }
        assert_eq!(page.matches("## ").count(), 4, "{page}");
    }

    #[test]
    fn the_world_page_holds_sixty_days() {
        let (_dir, store) = newsroom();
        attempt(
            &store,
            "2026-09-12",
            1,
            &[("https://news.invalid/sixty-one", "Older.", None)],
            true,
        );
        attempt(
            &store,
            "2026-09-13",
            1,
            &[("https://news.invalid/sixty", "Kept.", None)],
            true,
        );
        let page = compiled(&store, "2026-11-12");
        assert!(page.contains("https://news.invalid/sixty\n"), "{page}");
        assert!(!page.contains("sixty-one"), "{page}");
        let (_dir, store) = newsroom();
        attempt(
            &store,
            "2026-09-12",
            1,
            &[("https://news.invalid/sixty-one", "Older.", None)],
            true,
        );
        assert_eq!(
            compiled(&store, "2026-11-12"),
            "# What Gazette has read of the world\n\nGazette's budgets read nothing of the world in the sixty days before November 12, 2026.\n"
        );
    }

    #[test]
    fn a_newsroom_with_no_earlier_budget_says_so() {
        let (dir, store) = newsroom();
        let empty =
            "# What Gazette has read of the world\n\nGazette has read nothing of the world yet.\n";
        assert_eq!(compiled(&store, "2026-11-12"), empty);
        attempt(
            &store,
            "2026-11-12",
            1,
            &[(REPORT, "Today's own reading.", None)],
            true,
        );
        assert_eq!(compiled(&store, "2026-11-12"), empty);
        let reference = write_day_page(&store, &"2026-11-12".parse().unwrap(), &[]).unwrap();
        assert_eq!(reference.as_str(), "days/2026-11-12/world.md");
        assert_eq!(store.read(&reference).unwrap(), empty.as_bytes());
        assert!(Path::new(&dir.path().join("days/2026-11-12/world.md")).is_file());
    }

    #[test]
    fn a_day_abandoned_after_its_observer_filed_gives_its_budget() {
        let (_dir, store) = newsroom();
        // The observer's budget was accepted, and the day was abandoned
        // before the conference launched.
        attempt(
            &store,
            "2026-11-10",
            1,
            &[(REPORT, "A report.", None)],
            false,
        );
        store
            .replace_json(
                &Ref::new(format!("days/2026-11-10/{OBSERVED}")).unwrap(),
                &Observed {
                    output: Ref::new("days/2026-11-10/tasks/observer-1/attempt-1/output").unwrap(),
                },
            )
            .unwrap();
        store
            .replace(
                &Ref::new("days/2026-11-10/result.json").unwrap(),
                br#"{"date":"2026-11-10","outcome":"abandoned"}"#,
            )
            .unwrap();
        let page = compiled(&store, "2026-11-12");
        assert!(
            page.contains(&format!("{REPORT}\n\nRead on November 10, 2026.\n")),
            "{page}"
        );
    }

    #[test]
    fn a_restored_newsroom_reads_its_budgets_where_it_now_lives() {
        let (dir, store) = newsroom();
        attempt(
            &store,
            "2026-11-10",
            1,
            &[(REPORT, "A report.", None)],
            true,
        );
        let moved = tempfile::tempdir().unwrap();
        fs::rename(dir.path().join("days"), moved.path().join("days")).unwrap();
        let page = compiled(&Store::new(moved.path()), "2026-11-12");
        assert!(page.contains(REPORT), "{page}");
    }

    #[test]
    fn two_spellings_of_one_address_are_one_report() {
        assert_eq!(
            address("HTTPS://News.Invalid/agents-register/#top"),
            Some(REPORT.to_string())
        );
        assert_eq!(address(REPORT), Some(REPORT.to_string()));
        assert_eq!(address("not an address"), None);
    }
}
