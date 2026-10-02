//! The controller dispatches only what the rules propose: with a changed rule
//! file it stops instead of guessing.

mod support;

use gazette::bindings::Bindings;
use gazette::day::rules::SOURCE;
use gazette::day::{Rules, run};
use gazette::newsroom::Newsroom;
use gazette::record::ActiveCycle;
use gazette::tasks::Day;
use support::World;

const CYCLE: &str = "2026-10-01";

fn day(world: &World) -> Day {
    let config = world.config();
    let mut newsroom = Newsroom::open_or_found(&config).unwrap();
    newsroom
        .update(|record| record.cycle = Some(ActiveCycle::new(CYCLE.parse().unwrap())))
        .unwrap();
    Day {
        newsroom,
        config,
        bindings: Bindings::compiled().unwrap(),
        edges: world.edges(),
        interrupt: agent_launch::Interrupt::new(),
    }
}

/// `day.grl` without the rule of that name.
fn without(source: &str, rule: &str) -> String {
    let start = source
        .find(&format!("rule \"{rule}\""))
        .unwrap_or_else(|| panic!("day.grl holds {rule}"));
    let end = start + source[start..].find("\n}\n").unwrap() + 3;
    format!("{}{}", &source[..start], &source[end..])
}

fn failure(world: &World, source: &str) -> String {
    let rules = Rules::parse(source).unwrap();
    run(&mut day(world), &rules).unwrap_err().to_string()
}

#[test]
fn a_day_with_no_rule_for_its_state_launches_nothing_and_fails_as_stuck() {
    let world = World::new();
    let error = failure(&world, &without(SOURCE, "MeetOnThePitches"));
    assert_eq!(error, format!("no rule proposes work for cycle {CYCLE}"));
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn two_different_requests_fail_naming_both_and_their_rules() {
    let world = World::new();
    let hasty = r#"
rule "PitchAgainAtOnce" no-loop true {
    when
        Cycle.failed == false &&
        Pitch1.done == true &&
        Pitch2.done == false
    then
        Propose("pitch", 2);
}
"#;
    let error = failure(&world, &format!("{SOURCE}{hasty}"));
    assert_eq!(
        error,
        "the rules propose pitch-2 (PitchAgainAtOnce) and meet-1 (MeetOnThePitches); the day runs one piece of work at a time"
    );
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}

#[test]
fn a_request_for_work_that_has_its_outcome_is_refused() {
    let world = World::new();
    let source = without(SOURCE, "MeetOnThePitches").replacen(
        "Observation.done == true &&\n        Pitch1.done == false",
        "Observation.done == true",
        1,
    );
    assert_ne!(source, without(SOURCE, "MeetOnThePitches"));
    let error = failure(&world, &source);
    assert_eq!(error, "pitch-1 already has an outcome");
    assert_eq!(world.tasks(), ["reporter-pitch-1"]);
}
