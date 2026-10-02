//! The order of the day, decided by the compiled rules over snapshots built
//! here. No role is launched and no newsroom is written.

use gazette::day::facts::{Facts, Finish, Meeting, Value};
use gazette::day::rules::Clause;
use gazette::day::{Rules, Snapshot, Work};
use gazette::record::Outcome;
use gazette::roles::Round;

/// What the roles return on one path through the day.
#[derive(Clone, Copy)]
struct Script {
    /// Notices pending when the cycle starts.
    notices: u32,
    meetings: [Meeting; 2],
    finishes: [Finish; 2],
}

const APPROVED: Script = Script {
    notices: 0,
    meetings: [Meeting::Assign, Meeting::None],
    finishes: [Finish::Approve, Finish::None],
};

fn snapshot(facts: &Facts) -> Snapshot {
    Snapshot {
        facts: facts.clone(),
        ..Snapshot::default()
    }
}

fn index(round: Round) -> usize {
    usize::from(round.number()) - 1
}

/// The facts after `work` is done, as its processor's outcome would show them.
fn done(facts: &mut Facts, work: &Work, script: &Script, remaining: &mut u32) {
    match work {
        Work::Correct(_) => facts.edited = true,
        Work::DeliverCorrection(_) => {
            *remaining -= 1;
            facts.pending = *remaining;
            facts.correction = if *remaining == 0 {
                String::new()
            } else {
                format!("notice-{remaining}")
            };
            facts.edited = false;
        }
        Work::Observe => facts.observed = true,
        Work::Pitch(round) => facts.pitched[index(*round)] = true,
        Work::Meet(round) => facts.meetings[index(*round)] = script.meetings[index(*round)],
        Work::Report(round) => facts.reported[index(*round)] = true,
        Work::Write(round) => facts.drafted[index(*round)] = true,
        Work::Check(round) => facts.checked[index(*round)] = true,
        Work::Finish(round) => facts.finishes[index(*round)] = script.finishes[index(*round)],
        Work::Deliver => facts.delivered = true,
        Work::Review(_) => {}
    }
}

/// Walks the day from its start to its review, asserting one request at
/// every step. Returns the work in order and the facts each step was decided from.
fn walk(rules: &Rules, script: &Script) -> (Vec<String>, Vec<Facts>) {
    let mut remaining = script.notices;
    let mut facts = Facts {
        pending: remaining,
        correction: if remaining == 0 {
            String::new()
        } else {
            format!("notice-{remaining}")
        },
        ..Facts::default()
    };
    let (mut order, mut states) = (Vec::new(), Vec::new());
    loop {
        let decision = rules.evaluate(&snapshot(&facts)).unwrap();
        let proposed: Vec<&Work> = decision.proposals.keys().collect();
        let [work] = proposed.as_slice() else {
            panic!("after {order:?} the rules propose {proposed:?}");
        };
        order.push(work.name());
        states.push(facts.clone());
        if matches!(work, Work::Review(_)) {
            return (order, states);
        }
        assert!(order.len() < 30, "the day does not end: {order:?}");
        done(&mut facts, work, script, &mut remaining);
    }
}

fn paths() -> Vec<(&'static str, Script, Vec<&'static str>)> {
    let first = ["observe", "pitch-1", "meet-1"];
    let story = ["report-1", "write-1", "check-1", "finish-1"];
    let ending = ["deliver", "review-approved"];
    let join = |parts: &[&[&'static str]]| parts.concat();
    vec![
        (
            "the approved story",
            APPROVED,
            join(&[&first, &story, &ending]),
        ),
        (
            "the meeting send-back",
            Script {
                meetings: [Meeting::SendBack, Meeting::Assign],
                ..APPROVED
            },
            join(&[&first, &["pitch-2", "meet-2"], &story, &ending]),
        ),
        (
            "the meeting hold",
            Script {
                meetings: [Meeting::Hold, Meeting::None],
                ..APPROVED
            },
            join(&[&first, &["review-hold"]]),
        ),
        (
            "the second meeting's hold",
            Script {
                meetings: [Meeting::SendBack, Meeting::Hold],
                ..APPROVED
            },
            join(&[&first, &["pitch-2", "meet-2", "review-hold"]]),
        ),
        (
            "the finishing send-back to the reporter",
            Script {
                finishes: [Finish::SendBackReporter, Finish::Approve],
                ..APPROVED
            },
            join(&[
                &first,
                &story,
                &["report-2", "write-2", "check-2", "finish-2"],
                &ending,
            ]),
        ),
        (
            "the finishing send-back to the writer",
            Script {
                finishes: [Finish::SendBackWriter, Finish::Approve],
                ..APPROVED
            },
            join(&[&first, &story, &["write-2", "check-2", "finish-2"], &ending]),
        ),
        (
            "the spike",
            Script {
                finishes: [Finish::Spike, Finish::None],
                ..APPROVED
            },
            join(&[&first, &story, &["review-spike"]]),
        ),
        (
            "the second finish's spike",
            Script {
                finishes: [Finish::SendBackWriter, Finish::Spike],
                ..APPROVED
            },
            join(&[
                &first,
                &story,
                &["write-2", "check-2", "finish-2", "review-spike"],
            ]),
        ),
        (
            "two pending corrections ahead of observation",
            Script {
                notices: 2,
                ..APPROVED
            },
            join(&[
                &[
                    "correct-notice-2",
                    "deliver-correction-notice-2",
                    "correct-notice-1",
                    "deliver-correction-notice-1",
                ],
                &first,
                &story,
                &ending,
            ]),
        ),
    ]
}

/// Every state the paths pass through.
fn states(rules: &Rules) -> Vec<Facts> {
    let mut all: Vec<Facts> = Vec::new();
    for (_, script, _) in paths() {
        for facts in walk(rules, &script).1 {
            if !all.contains(&facts) {
                all.push(facts);
            }
        }
    }
    all
}

fn every_work() -> Vec<Work> {
    let mut all = vec![
        Work::Correct("notice-1".into()),
        Work::DeliverCorrection("notice-1".into()),
        Work::Observe,
        Work::Deliver,
        Work::Review(Outcome::Approved),
        Work::Review(Outcome::Hold),
        Work::Review(Outcome::Spike),
    ];
    for round in [Round::First, Round::Second] {
        all.extend([
            Work::Pitch(round),
            Work::Meet(round),
            Work::Report(round),
            Work::Write(round),
            Work::Check(round),
            Work::Finish(round),
        ]);
    }
    all
}

#[test]
fn the_day_runs_branch_by_branch() {
    let rules = Rules::compiled().unwrap();
    for (name, script, expected) in paths() {
        assert_eq!(walk(&rules, &script).0, expected, "{name}");
    }
}

#[test]
fn a_failed_hand_over_at_any_stage_goes_to_the_holds_review() {
    let rules = Rules::compiled().unwrap();
    for mut facts in states(&rules) {
        facts.failed = true;
        let decision = rules.evaluate(&snapshot(&facts)).unwrap();
        let proposed: Vec<String> = decision.proposals.keys().map(Work::name).collect();
        assert_eq!(proposed, ["review-hold"], "{facts:?}");
        assert_eq!(decision.fired(), ["ReviewTheHold"]);
    }
}

#[test]
fn every_state_yields_at_most_one_request_whatever_notices_are_pending() {
    let rules = Rules::compiled().unwrap();
    for state in states(&rules) {
        let own: Vec<Work> = rules
            .evaluate(&snapshot(&state))
            .unwrap()
            .proposals
            .into_keys()
            .collect();
        for failed in [false, true] {
            for (pending, edited) in [(0, false), (1, false), (1, true), (2, false), (2, true)] {
                let facts = Facts {
                    failed,
                    pending,
                    edited,
                    correction: if pending == 0 {
                        String::new()
                    } else {
                        "notice-1".into()
                    },
                    ..state.clone()
                };
                let proposed: Vec<Work> = rules
                    .evaluate(&snapshot(&facts))
                    .unwrap()
                    .proposals
                    .into_keys()
                    .collect();
                assert!(proposed.len() <= 1, "{facts:?} proposes {proposed:?}");
                if state.observed && !failed {
                    assert_eq!(
                        proposed, own,
                        "a notice pending after observation: {facts:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_explanation_agrees_with_the_evaluation_for_every_rule_and_state() {
    let rules = Rules::compiled().unwrap();
    let mut explained_rules = std::collections::BTreeSet::new();
    for mut facts in states(&rules) {
        for failed in [false, true] {
            facts.failed = failed;
            if facts.correction.is_empty() {
                facts.correction = "notice-1".into();
            }
            let snapshot = snapshot(&facts);
            let decision = rules.evaluate(&snapshot).unwrap();
            for work in every_work() {
                let work = match work {
                    Work::Correct(_) => Work::Correct(facts.correction.clone()),
                    Work::DeliverCorrection(_) => Work::DeliverCorrection(facts.correction.clone()),
                    other => other,
                };
                for explanation in rules.explain(&snapshot, &work) {
                    let fired = decision
                        .proposals
                        .get(&work)
                        .is_some_and(|names| names.contains(&explanation.rule));
                    assert_eq!(
                        explanation.when.held(),
                        fired,
                        "{}: {facts:?}",
                        explanation.rule
                    );
                    explained_rules.insert(explanation.rule);
                }
            }
        }
    }
    let names: std::collections::BTreeSet<String> =
        rules.names().into_iter().map(String::from).collect();
    assert_eq!(explained_rules, names);
}

fn correction_explanation_names_the_notice(delivery: bool) {
    let rules = Rules::compiled().unwrap();
    for edited in [delivery, !delivery] {
        for observed in [false, true] {
            for failed in [false, true] {
                let facts = Facts {
                    pending: 2,
                    correction: "oldest-notice".into(),
                    edited,
                    observed,
                    failed,
                    ..Facts::default()
                };
                let snapshot = snapshot(&facts);
                let decision = rules.evaluate(&snapshot).unwrap();
                for notice in ["later-notice", "oldest-notice", "unknown-notice"] {
                    let work = if delivery {
                        Work::DeliverCorrection(notice.into())
                    } else {
                        Work::Correct(notice.into())
                    };
                    let explanations = rules.explain(&snapshot, &work);
                    assert_eq!(explanations.len(), 1);
                    let explanation = &explanations[0];
                    assert_eq!(
                        explanation.when.held(),
                        decision.proposals.contains_key(&work),
                        "{}: {facts:?}",
                        work.name()
                    );
                    let Clause::All(clauses) = &explanation.when else {
                        panic!("the correction explanation combines all comparisons");
                    };
                    assert!(
                        clauses.contains(&Clause::Comparison {
                            fact: "Correction.id".into(),
                            operator: "==",
                            literal: Value::Text(notice.into()),
                            value: Value::Text(facts.correction.clone()),
                            held: notice == facts.correction,
                        }),
                        "{}: {clauses:?}",
                        work.name()
                    );
                }
            }
        }
    }
}

#[test]
fn a_correction_explanation_names_the_notice() {
    correction_explanation_names_the_notice(false);
}

#[test]
fn a_correction_delivery_explanation_names_the_notice() {
    correction_explanation_names_the_notice(true);
}
