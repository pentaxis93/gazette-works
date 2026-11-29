//! The clock: the day's fixed order of shifts, read from the outcomes the
//! record holds. It keeps the state of the sequence and names the next step;
//! each processor performs it and records its outcome, so a restart resumes
//! from the first shift without one.

use super::work::Work;
use crate::handover::Shift;
use crate::record::{ActiveDay, TaskResult, correction_task};
use crate::roles::Round;

/// The next piece of work, or `None` once the memo is done or a shift failed.
/// `pending` names the correction notices waiting from earlier days, oldest
/// first.
pub fn next(day: &ActiveDay, pending: &[String]) -> Option<Work> {
    if day.failure().is_some() || day.memo().is_some() {
        return None;
    }
    let undone = |work: Work| (!day.done.contains_key(&work.name())).then_some(work);
    // Standards reads again what the finish revised after its last read, and
    // a story or brief it holds sends the edition back to the desk. Each
    // comes before the press, which takes the first undone of them.
    let closing = day
        .revised()
        .filter(|slugs| !slugs.is_empty())
        .map(|_| Work::ClosingCheck);
    let make_up = day
        .closing()
        .filter(|(_, held)| !held.is_empty())
        .map(|_| Work::MakeUp);
    let sequence = first_round(day, pending).chain(second_round(day)).chain([
        closing,
        make_up,
        // A day pressed before the copy desk was a step goes on to its memo.
        day.edition()
            .filter(|_| day.pressed().is_none())
            .map(|_| Work::CopyDesk),
        day.copy_desk().map(|_| Work::Press),
        day.pressed().map(|_| Work::Memo),
    ]);
    sequence.flatten().find_map(undone)
}

/// Collection, the corrections, the observer, the conference and the first
/// round of reporting, writing, standards and the finish. A correction that
/// failed is passed over; its notice waits for the next day.
fn first_round<'a>(
    day: &'a ActiveDay,
    pending: &'a [String],
) -> impl Iterator<Item = Option<Work>> + 'a {
    let conference = day.conference();
    let reported = conference
        .iter()
        .flat_map(|conference| conference.reported())
        .map(|story| {
            Some(Work::Report {
                story,
                round: Round::First,
            })
        });
    let written = conference
        .iter()
        .flat_map(|conference| {
            conference
                .reported()
                .into_iter()
                .chain(conference.budget_stories.iter().cloned())
                .collect::<Vec<_>>()
        })
        .map(|story| {
            Some(Work::Write {
                story,
                round: Round::First,
            })
        });
    let briefs = conference
        .as_ref()
        .filter(|conference| !conference.briefs.is_empty())
        .map(|_| Work::WriteBriefs(Round::First));
    let started = conference.is_some();
    [Some(Work::Collect)]
        .into_iter()
        .chain(
            pending
                .iter()
                .filter(|notice| {
                    !matches!(
                        day.tasks.get(&correction_task(notice)),
                        Some(TaskResult::Failed { .. })
                    )
                })
                .map(|notice| Some(Work::Correct(notice.clone()))),
        )
        .chain([Some(Work::Observe), Some(Work::Conference)])
        .chain(reported.collect::<Vec<_>>())
        .chain(written.collect::<Vec<_>>())
        .chain([
            briefs,
            started.then_some(Work::Check(Round::First)),
            started.then_some(Work::Finish(Round::First)),
        ])
}

/// The work the first finish returned, then standards on what changed and the
/// second finish.
fn second_round(day: &ActiveDay) -> Vec<Option<Work>> {
    let Some(returns) = day.returned() else {
        return Vec::new();
    };
    let mut work = Vec::new();
    for item in returns.iter().filter(|item| item.shift == Shift::Report) {
        if let Ok(story) = crate::ids::Slug::new(&item.story) {
            work.push(Some(Work::Report {
                story,
                round: Round::Second,
            }));
        }
    }
    for item in returns {
        let next = if item.story == "briefs" {
            Some(Work::WriteBriefs(Round::Second))
        } else {
            crate::ids::Slug::new(&item.story)
                .ok()
                .map(|story| Work::Write {
                    story,
                    round: Round::Second,
                })
        };
        if !work.contains(&next) {
            work.push(next);
        }
    }
    work.push(Some(Work::Check(Round::Second)));
    work.push(Some(Work::Finish(Round::Second)));
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::Return;
    use crate::ids::Slug;
    use crate::record::{Done, FinishOutcome, Sealed};
    use crate::store::Ref;
    use std::collections::BTreeMap;

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    fn slug(value: &str) -> Slug {
        Slug::new(value).unwrap()
    }

    fn report(story: &str, round: Round) -> Work {
        Work::Report {
            story: slug(story),
            round,
        }
    }

    fn write(story: &str, round: Round) -> Work {
        Work::Write {
            story: slug(story),
            round,
        }
    }

    fn outcome(work: &Work) -> Done {
        match work {
            Work::Correct(_) => Done::Correct {
                article: r("a.json"),
                sources: vec![],
                notice: "Corrected.".into(),
            },
            Work::Collect => Done::Collect {
                baseline: r("baselines/b.json"),
                changes: r("days/d/changes.json"),
                site: None,
                statistics: None,
            },
            Work::Observe => Done::Observe {
                output: r("o"),
                sources: vec![],
            },
            Work::Conference => Done::Conference {
                output: r("o"),
                assignments: vec![slug("client-arrives")],
                long_view: None,
                budget_stories: vec![slug("registration-delay")],
                briefs: vec![slug("cache-rules")],
            },
            Work::Report { .. } => Done::Report {
                reporting: r("o/reporting.md"),
                sources: vec![],
            },
            Work::Write { .. } => Done::Write {
                article: r("o/article.json"),
                page: r("o/preview/index.html"),
            },
            Work::WriteBriefs(_) => Done::WriteBriefs {
                articles: BTreeMap::new(),
            },
            Work::Check(_) => Done::Check {
                findings: r("o/findings.md"),
            },
            Work::Finish(Round::First) => Done::Finish {
                note: r("o/finish.md"),
                decision: FinishOutcome::Returns {
                    returns: vec![
                        Return {
                            shift: Shift::Report,
                            story: "client-arrives".into(),
                        },
                        Return {
                            shift: Shift::Write,
                            story: "briefs".into(),
                        },
                    ],
                    assignments: vec![],
                    budget_stories: vec![],
                    briefs: vec![],
                },
            },
            Work::Finish(Round::Second) => Done::Finish {
                note: r("o/finish.md"),
                decision: FinishOutcome::Makeup {
                    makeup: r("o/makeup.json"),
                    candidate: Sealed {
                        reference: r("publications/candidates/edition-d/edition.json"),
                        sha256: "00".repeat(32),
                    },
                    held: vec![],
                    revised: vec![],
                },
            },
            Work::ClosingCheck => Done::ClosingCheck {
                findings: r("o/findings"),
                held: vec![],
            },
            Work::MakeUp => Done::Finish {
                note: r("m/finish.md"),
                decision: FinishOutcome::Makeup {
                    makeup: r("m/makeup.json"),
                    candidate: Sealed {
                        reference: r("publications/candidates/edition-d-make-up/edition.json"),
                        sha256: "11".repeat(32),
                    },
                    held: vec![slug("client-arrives")],
                    revised: vec![],
                },
            },
            Work::CopyDesk => Done::CopyDesk {
                marks: None,
                undone: None,
            },
            Work::Press => Done::Press {
                receipt: r("publications/a/receipt.json"),
                unprinted: None,
            },
            Work::Memo => Done::Memo {
                memo: None,
                craft: None,
            },
        }
    }

    /// Completes each piece of work the clock names, in turn.
    fn run(day: &mut ActiveDay, pending: &[String]) -> Vec<Work> {
        let mut seen = Vec::new();
        while let Some(work) = next(day, pending) {
            assert!(seen.len() < 40, "the clock never stopped: {seen:?}");
            day.done.insert(work.name(), outcome(&work));
            seen.push(work);
        }
        seen
    }

    /// Completes the day as `run` does, the finish that makes up the edition
    /// recording `revised` and the closing check recording `held`.
    fn run_with_revised(day: &mut ActiveDay, revised: &[&str], held: &[&str]) -> Vec<Work> {
        let mut seen = Vec::new();
        while let Some(work) = next(day, &[]) {
            assert!(seen.len() < 40, "the clock never stopped: {seen:?}");
            let mut done = outcome(&work);
            match (&work, &mut done) {
                (
                    Work::Finish(_),
                    Done::Finish {
                        decision: FinishOutcome::Makeup { revised: slugs, .. },
                        ..
                    },
                ) => *slugs = revised.iter().copied().map(slug).collect(),
                (Work::ClosingCheck, Done::ClosingCheck { held: slugs, .. }) => {
                    *slugs = held.iter().copied().map(slug).collect();
                }
                _ => {}
            }
            day.done.insert(work.name(), done);
            seen.push(work);
        }
        seen
    }

    fn day() -> ActiveDay {
        ActiveDay::new("2026-10-15".parse().unwrap(), None, None)
    }

    #[test]
    fn the_day_runs_in_order_and_returns_run_before_the_second_finish() {
        let mut day = day();
        assert_eq!(
            run(&mut day, &[]),
            [
                Work::Collect,
                Work::Observe,
                Work::Conference,
                report("client-arrives", Round::First),
                write("client-arrives", Round::First),
                write("registration-delay", Round::First),
                Work::WriteBriefs(Round::First),
                Work::Check(Round::First),
                Work::Finish(Round::First),
                report("client-arrives", Round::Second),
                write("client-arrives", Round::Second),
                Work::WriteBriefs(Round::Second),
                Work::Check(Round::Second),
                Work::Finish(Round::Second),
                Work::CopyDesk,
                Work::Press,
                Work::Memo,
            ]
        );
        assert_eq!(next(&day, &[]), None);
    }

    #[test]
    fn a_made_up_first_finish_goes_straight_to_the_press() {
        let mut day = day();
        for work in [Work::Collect, Work::Observe, Work::Conference] {
            day.done.insert(work.name(), outcome(&work));
        }
        day.done.insert(
            "conference".into(),
            Done::Conference {
                output: r("o"),
                assignments: vec![],
                long_view: None,
                budget_stories: vec![slug("registration-delay")],
                briefs: vec![],
            },
        );
        day.done
            .insert("finish-1".into(), outcome(&Work::Finish(Round::Second)));
        assert_eq!(
            run(&mut day, &[]),
            [
                write("registration-delay", Round::First),
                Work::Check(Round::First),
                Work::CopyDesk,
                Work::Press,
                Work::Memo
            ]
        );
    }

    #[test]
    fn a_finish_that_revised_its_makeup_runs_the_closing_check_before_the_press() {
        let mut day = day();
        let order = run_with_revised(&mut day, &["client-arrives"], &[]);
        assert_eq!(
            order[order.len() - 4..],
            [Work::ClosingCheck, Work::CopyDesk, Work::Press, Work::Memo]
        );
        assert_eq!(day.sealed_by(), Some("finish-2"));
    }

    #[test]
    fn a_closing_hold_returns_the_day_to_the_desk_to_make_up_again() {
        let mut day = day();
        let order = run_with_revised(&mut day, &["client-arrives"], &["client-arrives"]);
        assert_eq!(
            order[order.len() - 5..],
            [
                Work::ClosingCheck,
                Work::MakeUp,
                Work::CopyDesk,
                Work::Press,
                Work::Memo
            ]
        );
        assert_eq!(day.sealed_by(), Some("make-up"));
        assert_eq!(
            day.edition().map(|sealed| sealed.reference.as_str()),
            Some("publications/candidates/edition-d-make-up/edition.json")
        );
        assert_eq!(
            day.made_up().map(|(note, _)| note.as_str()),
            Some("m/finish.md")
        );
        assert_eq!(day.revised(), Some(&[slug("client-arrives")][..]));
    }

    #[test]
    fn the_copy_desk_follows_the_sealed_edition_and_the_press_follows_the_copy_desk() {
        let mut day = day();
        let order = run(&mut day, &[]);
        let at = |work: &Work| order.iter().position(|seen| seen == work).unwrap();
        assert_eq!(at(&Work::CopyDesk) + 1, at(&Work::Press));
        assert_eq!(at(&Work::Finish(Round::Second)) + 1, at(&Work::CopyDesk));
        day.done.remove("press");
        day.done.remove("memo");
        day.done.remove("copy-desk");
        assert_eq!(next(&day, &[]), Some(Work::CopyDesk));
        day.done
            .insert("copy-desk".into(), outcome(&Work::CopyDesk));
        assert_eq!(next(&day, &[]), Some(Work::Press));
        // A failed copy desk task still leaves the step to settle it, and
        // the press follows the step.
        day.done.remove("copy-desk");
        day.tasks.insert(
            crate::record::COPY_DESK_TASK.into(),
            TaskResult::Failed {
                attempt: 2,
                problem: "note.md is missing".into(),
            },
        );
        assert_eq!(next(&day, &[]), Some(Work::CopyDesk));
    }

    #[test]
    fn a_day_pressed_before_the_copy_desk_was_a_step_goes_on_to_its_memo() {
        let mut day = day();
        run(&mut day, &[]);
        day.done.remove("memo");
        day.done.remove("copy-desk");
        assert_eq!(next(&day, &[]), Some(Work::Memo));
    }

    #[test]
    fn the_copy_desk_waits_for_the_closing_check_and_the_make_up() {
        let mut day = day();
        let mut seen = Vec::new();
        while let Some(work) = next(&day, &[]) {
            let mut done = outcome(&work);
            match (&work, &mut done) {
                (
                    Work::Finish(Round::Second),
                    Done::Finish {
                        decision: FinishOutcome::Makeup { revised, .. },
                        ..
                    },
                ) => *revised = vec![slug("client-arrives")],
                (Work::ClosingCheck, Done::ClosingCheck { held, .. }) => {
                    *held = vec![slug("client-arrives")];
                }
                _ => {}
            }
            if work == Work::CopyDesk {
                assert!(day.done.contains_key("closing-check"));
                assert!(day.done.contains_key("make-up"));
            }
            day.done.insert(work.name(), done);
            seen.push(work);
        }
        assert!(seen.contains(&Work::CopyDesk));
    }

    #[test]
    fn pending_notices_are_corrected_after_collection_oldest_first() {
        let mut day = day();
        let pending = ["older".to_string(), "newer".to_string()];
        let order = run(&mut day, &pending);
        assert_eq!(
            order[..4],
            [
                Work::Collect,
                Work::Correct("older".into()),
                Work::Correct("newer".into()),
                Work::Observe
            ]
        );
    }

    #[test]
    fn a_failed_correction_is_passed_over_and_the_day_goes_on() {
        let mut day = day();
        let pending = ["older".to_string(), "newer".to_string()];
        day.done.insert("collect".into(), outcome(&Work::Collect));
        assert_eq!(next(&day, &pending), Some(Work::Correct("older".into())));
        day.tasks.insert(
            correction_task("older"),
            TaskResult::Failed {
                attempt: 2,
                problem: "article.json is not valid".into(),
            },
        );
        let order = run(&mut day, &pending);
        assert_eq!(order[..2], [Work::Correct("newer".into()), Work::Observe]);
        assert_eq!(order.last(), Some(&Work::Memo));
    }

    #[test]
    fn an_accepted_correction_without_an_outcome_is_completed() {
        let mut day = day();
        let pending = ["older".to_string()];
        day.done.insert("collect".into(), outcome(&Work::Collect));
        day.tasks.insert(
            correction_task("older"),
            TaskResult::Accepted {
                output: r("days/2026-10-15/tasks/correction-older/attempt-1/output"),
            },
        );
        assert_eq!(next(&day, &pending), Some(Work::Correct("older".into())));
    }

    #[test]
    fn a_failed_shift_ends_the_day_without_a_memo() {
        let mut day = day();
        for work in [Work::Collect, Work::Observe, Work::Conference] {
            day.done.insert(work.name(), outcome(&work));
        }
        assert_eq!(
            next(&day, &[]),
            Some(report("client-arrives", Round::First))
        );
        day.tasks.insert(
            "reporter-client-arrives-1".into(),
            TaskResult::Failed {
                attempt: 2,
                problem: "reporting.md is missing".into(),
            },
        );
        assert_eq!(next(&day, &[]), None);
        let mut pressed = self::day();
        run(&mut pressed, &[]);
        pressed.done.remove("memo");
        assert_eq!(next(&pressed, &[]), Some(Work::Memo));
        pressed.tasks.insert(
            crate::record::MEMO_TASK.into(),
            TaskResult::Failed {
                attempt: 2,
                problem: "memo.md is missing".into(),
            },
        );
        assert_eq!(next(&pressed, &[]), Some(Work::Memo));
    }

    #[test]
    fn every_work_is_named_and_read_back_by_that_name() {
        let all = [
            Work::Correct("0a1b".into()),
            Work::Collect,
            Work::Observe,
            Work::Conference,
            report("client-arrives", Round::First),
            write("registration-delay", Round::Second),
            Work::WriteBriefs(Round::First),
            Work::Check(Round::Second),
            Work::Finish(Round::First),
            Work::ClosingCheck,
            Work::MakeUp,
            Work::CopyDesk,
            Work::Press,
            Work::Memo,
        ];
        for work in &all {
            assert_eq!(Work::parse(&work.name()).as_ref(), Some(work), "{work}");
        }
        assert_eq!(write("a-b-c", Round::First).name(), "write-a-b-c-1");
        assert_eq!(
            Work::parse("write-a-b-c-1"),
            Some(write("a-b-c", Round::First))
        );
        assert_eq!(Work::WriteBriefs(Round::Second).name(), "write-briefs-2");
        assert_eq!(Work::Correct("0a1b".into()).name(), "correct-0a1b");
        assert_eq!(Work::ClosingCheck.name(), "closing-check");
        assert_eq!(Work::MakeUp.name(), "make-up");
        assert_eq!(Work::CopyDesk.name(), "copy-desk");
        for name in [
            "finish-3",
            "correct-",
            "report-Bad-1",
            "report-1",
            "observe-1",
            "launch",
            "",
        ] {
            assert_eq!(Work::parse(name), None, "{name}");
        }
    }
}
