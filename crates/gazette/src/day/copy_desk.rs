//! The copy desk's step. Whatever happens inside it, the step settles at its
//! boundary with the marks that pass, down to none, records why, and leaves
//! the press next.

use super::{Step, Work};
use crate::copy_desk::{self, SealedMarks, Settled};
use crate::error::{Error, Result};
use crate::newsroom::Newsroom;
use crate::publish::candidate;
use crate::record::{COPY_DESK_TASK, Done, Sealed};
use crate::tasks::Day;
use std::collections::BTreeSet;

/// How the inside of the step ended, when it returned at all.
pub(crate) enum Ran {
    /// The shift ran whole.
    Whole,
    /// The shift did not run whole, for this reason.
    Undone(String),
    /// A live copy desk is still inside its time; the command ends and the
    /// rerun resumes it.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the shift returns it once it launches")
    )]
    Waiting(String),
}

/// Runs the copy desk's step: the shift, then the boundary.
pub fn run(day: &mut Day) -> Result<Step> {
    let inside = shift(day);
    let signalled = day.interrupt.received().is_some();
    boundary(&mut day.newsroom, signalled, inside)
}

/// The shift itself. Nothing is launched yet: the step settles with
/// whatever filings stand. A copy desk with no binding does not run.
fn shift(day: &mut Day) -> Result<Ran> {
    if let Err(reason) = day.bindings.copy_desk() {
        return Ok(Ran::Undone(format!(
            "the copy desk has no binding: {reason}"
        )));
    }
    Ok(Ran::Whole)
}

/// The step's boundary, where every outcome of the step arrives. A signal the
/// coordinator received, and a live copy desk still inside its time, pass
/// through unrecorded. Anything else settles the step: the works reads
/// every filing again itself and seals what passed, down to an empty marks
/// file, and failing that seals nothing; then, in one replacement of the
/// record, it clears the copy desk's unresolved invocation and records the
/// step with what it did not do. The press is next.
pub(crate) fn boundary(
    newsroom: &mut Newsroom,
    signalled: bool,
    inside: Result<Ran>,
) -> Result<Step> {
    let mut undone = Vec::new();
    match inside {
        Err(error) if signalled => return Err(error),
        Ok(Ran::Waiting(reason)) => return Ok(Step::Waiting(reason)),
        Ok(Ran::Whole) => {}
        Ok(Ran::Undone(reason)) => undone.push(reason),
        Err(error) => undone.push(error.to_string()),
    }
    let (marks, problems) = settle_and_seal(newsroom);
    undone.extend(problems);
    let undone = (!undone.is_empty()).then(|| undone.join("; "));
    newsroom.update(|record| {
        if let Some(active) = record.day.as_mut() {
            if active
                .invocation
                .as_ref()
                .is_some_and(|invocation| invocation.task == COPY_DESK_TASK)
            {
                active.invocation = None;
            }
            active
                .done
                .insert(Work::CopyDesk.name(), Done::CopyDesk { marks, undone });
        }
    })?;
    Ok(Step::Completed)
}

/// Settles the step and seals the marks that passed, saving the settling's
/// result; or, where that fails, seals an empty marks file; or, failing
/// that, seals nothing. Returns the sealed marks and every problem met,
/// one sentence each. It cannot fail.
fn settle_and_seal(newsroom: &Newsroom) -> (Option<Sealed>, Vec<String>) {
    let mut problems = Vec::new();
    let store = newsroom.store();
    let edition = match newsroom.active().ok().and_then(|active| active.edition()) {
        Some(edition) => edition.clone(),
        None => {
            problems.push("the day has no sealed edition to link".to_string());
            return (None, problems);
        }
    };
    let settled = settle(newsroom, &edition).unwrap_or_else(|error| {
        problems.push(format!("the works could not read the filings: {error}"));
        Settled::default()
    });
    if !settled.undone.is_empty() {
        let keys: Vec<&str> = settled.undone.iter().map(|key| key.as_str()).collect();
        problems.push(format!(
            "no readable filing for {}, which print as sealed",
            keys.join(", ")
        ));
    }
    let date = edition_date(newsroom);
    if let Some(date) = date {
        let saved = copy_desk::settled_ref(date)
            .and_then(|reference| store.write_json_once(&reference, &settled));
        if let Err(error) = saved {
            problems.push(format!("the settling could not be saved: {error}"));
        }
    }
    let marks = SealedMarks::of(&settled, BTreeSet::new());
    match copy_desk::seal(store, &edition, &marks) {
        Ok(sealed) => (Some(sealed), problems),
        Err(error) if marks != SealedMarks::default() => {
            problems.push(format!("the marks could not be sealed: {error}"));
            match copy_desk::seal(store, &edition, &SealedMarks::default()) {
                Ok(sealed) => (Some(sealed), problems),
                Err(error) => {
                    problems.push(format!("no marks file could be sealed: {error}"));
                    (None, problems)
                }
            }
        }
        Err(error) => {
            problems.push(format!("no marks file could be sealed: {error}"));
            (None, problems)
        }
    }
}

fn edition_date(newsroom: &Newsroom) -> Option<crate::ids::EditionDate> {
    newsroom.active().ok().map(|active| active.date)
}

/// The works' own reading of every filing of the copy desk's task.
fn settle(newsroom: &Newsroom, sealed: &Sealed) -> Result<Settled> {
    let store = newsroom.store();
    let edition = candidate::verify_edition(store, sealed)?;
    let date = edition_date(newsroom).ok_or_else(|| Error::new("no day is active"))?;
    let attempts = copy_desk::attempts(store, date)?;
    let published = copy_desk::published_editions(store, newsroom.record().last_receipt.as_ref())?;
    copy_desk::settle(store, &edition, &attempts, &published)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::Coverage;
    use crate::day::clock;
    use crate::ids::{EditionDate, Slug, StoryId};
    use crate::json;
    use crate::marks::{ArticleMarks, Link};
    use crate::publish::candidate::{Edition, Placed};
    use crate::record::{ActiveDay, FinishOutcome, Invocation, Outcome};
    use crate::store::Ref;
    use std::collections::BTreeMap;
    use std::fs;

    const KEY: &str = "2026-10-16-escape-wheel";

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    /// A newsroom founded and opened in a temporary directory, its active
    /// day's second finish sealing an edition of one article that cites one
    /// held source at https://source.invalid/item.
    fn newsroom() -> (tempfile::TempDir, Newsroom) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("newsroom");
        crate::newsroom::found(&path).unwrap();
        let mut newsroom = Newsroom::open(&path).unwrap();
        let store = newsroom.store().clone();
        let citation = crate::tools::test_support::hold_source(&path);
        Coverage::default().save(&store).unwrap();
        let date: EditionDate = "2026-10-16".parse().unwrap();
        let slug = Slug::new("escape-wheel").unwrap();
        let edition = Edition {
            date,
            lead: Placed {
                story: StoryId::of(&date, &slug),
                slug: slug.clone(),
                article: r("unused.json"),
                article_sha256: String::new(),
                sources: vec![],
            },
            talker: None,
            long_view: None,
            stories: vec![],
            briefs: vec![],
            snapshot: None,
            corrections: vec![],
        };
        let article = serde_json::json!({
            "title": "Escape Wheel ships seven faces",
            "standfirst": "Each runs as code.",
            "body": [{"type": "paragraph", "text": "Escape Wheel ships Cupel.", "citations": [citation]}]
        });
        let articles = BTreeMap::from([(slug, serde_json::to_vec(&article).unwrap())]);
        let selection =
            candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
        let sealed = candidate::sealed_edition(&store, &selection).unwrap();
        let mut day = ActiveDay::new(date, None, None);
        // Every earlier step is done, so the clock's next work is the step's.
        day.done.insert(
            "collect".into(),
            Done::Collect {
                baseline: r("baselines/b.json"),
                changes: r("days/2026-10-16/changes.json"),
                site: None,
                statistics: None,
            },
        );
        day.done.insert(
            "observe".into(),
            Done::Observe {
                output: r("o"),
                sources: vec![],
            },
        );
        day.done.insert(
            "conference".into(),
            Done::Conference {
                output: r("o"),
                assignments: vec![],
                long_view: None,
                budget_stories: vec![],
                briefs: vec![],
            },
        );
        day.done.insert(
            "check-1".into(),
            Done::Check {
                findings: r("o/findings"),
            },
        );
        day.done.insert(
            "finish-1".into(),
            Done::Finish {
                note: r("o/finish.md"),
                decision: FinishOutcome::Makeup {
                    makeup: r("o/makeup.json"),
                    candidate: sealed,
                    held: vec![],
                    revised: vec![],
                },
            },
        );
        assert_eq!(clock::next(&day, &[]), Some(Work::CopyDesk));
        newsroom.update(|record| record.day = Some(day)).unwrap();
        (dir, newsroom)
    }

    fn file(newsroom: &Newsroom, attempt: u32, bytes: &[u8]) {
        let output = newsroom.root().join(format!(
            "days/2026-10-16/tasks/copy-desk/attempt-{attempt}/output/marks"
        ));
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join(format!("{KEY}.json")), bytes).unwrap();
    }

    fn link(words: &str, address: &str) -> Link {
        Link {
            words: words.into(),
            address: address.into(),
            occurrence: None,
        }
    }

    fn outcome(newsroom: &Newsroom) -> (Option<Sealed>, Option<String>) {
        match newsroom.active().unwrap().done.get("copy-desk") {
            Some(Done::CopyDesk { marks, undone }) => (marks.clone(), undone.clone()),
            other => panic!("no copy desk outcome: {other:?}"),
        }
    }

    fn sealed_marks(newsroom: &Newsroom) -> SealedMarks {
        let (marks, _) = outcome(newsroom);
        let marks = marks.expect("sealed marks");
        let bytes = newsroom.store().read(&marks.reference).unwrap();
        assert_eq!(json::sha256_hex(&bytes), marks.sha256);
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn an_error_no_case_names_leaves_the_press_next_and_its_reason_in_the_result() {
        let (_dir, mut newsroom) = newsroom();
        let step = boundary(
            &mut newsroom,
            false,
            Err(Error::new("an error no case names")),
        )
        .unwrap();
        assert!(matches!(step, Step::Completed));
        let (_, undone) = outcome(&newsroom);
        assert!(
            undone
                .as_deref()
                .unwrap()
                .starts_with("an error no case names"),
            "{undone:?}"
        );
        let active = newsroom.active().unwrap().clone();
        assert_eq!(clock::next(&active, &[]), Some(Work::Press));
        let result = crate::day::result(&active, Outcome::Published);
        assert!(
            result
                .copy_desk
                .as_deref()
                .unwrap()
                .contains("an error no case names")
        );
    }

    #[test]
    fn an_error_after_the_launch_was_recorded_leaves_no_unresolved_invocation() {
        let (_dir, mut newsroom) = newsroom();
        newsroom
            .update(|record| {
                record.day.as_mut().unwrap().invocation = Some(Invocation {
                    task: COPY_DESK_TASK.into(),
                    attempt: 1,
                    dir: r("days/2026-10-16/tasks/copy-desk/attempt-1"),
                    repair: None,
                    relaunched: false,
                })
            })
            .unwrap();
        boundary(
            &mut newsroom,
            false,
            Err(Error::new("the harness vanished")),
        )
        .unwrap();
        assert_eq!(newsroom.active().unwrap().invocation, None);
        let mut active = newsroom.active().unwrap().clone();
        assert_eq!(clock::next(&active, &[]), Some(Work::Press));
        active.done.insert(
            "press".into(),
            Done::Press {
                receipt: r("publications/a/receipt.json"),
            },
        );
        assert_eq!(clock::next(&active, &[]), Some(Work::Memo));
    }

    #[test]
    fn an_invocation_of_another_task_is_left_alone() {
        let (_dir, mut newsroom) = newsroom();
        let other = Invocation {
            task: "desk-finish-1".into(),
            attempt: 1,
            dir: r("days/2026-10-16/tasks/desk-finish-1/attempt-1"),
            repair: None,
            relaunched: false,
        };
        newsroom
            .update(|record| record.day.as_mut().unwrap().invocation = Some(other.clone()))
            .unwrap();
        boundary(&mut newsroom, false, Ok(Ran::Whole)).unwrap();
        assert_eq!(newsroom.active().unwrap().invocation, Some(other));
    }

    #[test]
    fn a_step_with_no_filings_seals_an_empty_marks_file() {
        let (_dir, mut newsroom) = newsroom();
        boundary(&mut newsroom, false, Ok(Ran::Whole)).unwrap();
        assert_eq!(sealed_marks(&newsroom), SealedMarks::default());
        let (marks, undone) = outcome(&newsroom);
        assert_eq!(
            marks.unwrap().reference.as_str(),
            "publications/candidates/edition-2026-10-16/marks.json"
        );
        assert_eq!(
            undone.as_deref(),
            Some("no readable filing for 2026-10-16-escape-wheel, which print as sealed")
        );
        let settled: Settled = newsroom
            .store()
            .read_json(&copy_desk::settled_ref("2026-10-16".parse().unwrap()).unwrap())
            .unwrap();
        assert_eq!(settled.undone, [KEY.parse::<StoryId>().unwrap()]);
    }

    #[test]
    fn marks_that_stand_before_a_failure_are_sealed_after_the_works_checks_them() {
        let (_dir, mut newsroom) = newsroom();
        let filing = ArticleMarks {
            links: vec![
                link("Escape Wheel", "https://source.invalid/item"),
                link("Cupel", "https://elsewhere.invalid/"),
            ],
        };
        file(&newsroom, 1, &json::to_bytes(&filing));
        boundary(
            &mut newsroom,
            false,
            Err(Error::new("the harness failed twice")),
        )
        .unwrap();
        let sealed = sealed_marks(&newsroom);
        assert_eq!(
            sealed.articles[&KEY.parse::<StoryId>().unwrap()],
            ArticleMarks {
                links: vec![filing.links[0].clone()]
            }
        );
        let (_, undone) = outcome(&newsroom);
        assert_eq!(undone.as_deref(), Some("the harness failed twice"));
        let settled: Settled = newsroom
            .store()
            .read_json(&copy_desk::settled_ref("2026-10-16".parse().unwrap()).unwrap())
            .unwrap();
        let filed = &settled.filed[&KEY.parse::<StoryId>().unwrap()];
        assert_eq!(filed.attempt, 1);
        assert_eq!(filed.dropped.len(), 1);
        assert_eq!(filed.dropped[0].link, filing.links[1]);
        assert!(
            filed.dropped[0]
                .sentence
                .contains("https://elsewhere.invalid/")
        );
    }

    #[test]
    fn a_step_that_cannot_seal_records_no_marks_and_the_press_is_next() {
        let (_dir, mut newsroom) = newsroom();
        fs::create_dir_all(
            newsroom
                .root()
                .join("publications/candidates/edition-2026-10-16/marks.json"),
        )
        .unwrap();
        boundary(&mut newsroom, false, Ok(Ran::Whole)).unwrap();
        let (marks, undone) = outcome(&newsroom);
        assert_eq!(marks, None);
        assert!(
            undone
                .as_deref()
                .unwrap()
                .contains("no marks file could be sealed"),
            "{undone:?}"
        );
        let active = newsroom.active().unwrap().clone();
        assert_eq!(clock::next(&active, &[]), Some(Work::Press));
    }

    #[test]
    fn a_signal_passes_through_the_boundary_unrecorded() {
        let (_dir, mut newsroom) = newsroom();
        let before = newsroom.record().clone();
        let error = boundary(&mut newsroom, true, Err(Error::new("received signal 15")))
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "received signal 15");
        assert_eq!(newsroom.record(), &before);
        let step = boundary(
            &mut newsroom,
            false,
            Ok(Ran::Waiting("the copy desk is still running".into())),
        )
        .unwrap();
        assert!(matches!(step, Step::Waiting(_)));
        assert_eq!(newsroom.record(), &before);
    }
}
