//! A delivery begun, stopped and resumed through a fixture that confines
//! nothing, with the marks the press settled.

mod support;

use gazette::copy_desk::{Printed, SealedMarks};
use gazette::marks::{ArticleMarks, Link};
use gazette::publish::DeliveryResult;
use std::collections::{BTreeMap, BTreeSet};
use support::edition::edition_for;
use support::press::Press;

const LEAD: &str = "stories/2026-10-15-a/index.html";
const DATED: &str = "editions/2026-10-15/index.html";
const LINK: &str = r#"A <a href="https://example.org/source">paragraph</a>."#;

#[test]
fn an_edition_delivered_through_the_fixture_is_served() {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let result = press.deliver(&selection, &Printed::default()).unwrap();
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert!(press.page(LEAD).contains("<p>A paragraph.</p>"));
}

/// The copy desk's marks for the edition: "paragraph" in the lead, to the
/// source it cites.
fn marks() -> SealedMarks {
    SealedMarks {
        articles: BTreeMap::from([(
            "2026-10-15-a".parse().unwrap(),
            ArticleMarks {
                links: vec![Link {
                    words: "paragraph".into(),
                    address: "https://example.org/source".into(),
                    occurrence: None,
                }],
            },
        )]),
        dead: BTreeSet::new(),
    }
}

fn delivered(result: &DeliveryResult) {
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
}

#[test]
fn a_delivery_prints_the_marks_it_began_with() {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let mut day = press.day(&selection);
    press.seal(&mut day, &selection, &marks());
    let printed = press.settle(&day, &selection);
    assert_eq!(printed.unprinted, Vec::<String>::new());
    delivered(&press.deliver(&selection, &printed).unwrap());
    assert_eq!(press.intent().printed, Some(printed));
    for path in [LEAD, DATED, "index.html"] {
        assert!(press.page(path).contains(LINK), "{path}");
    }
}

#[test]
fn a_delivery_stopped_after_its_edition_commit_resumes_with_the_marks_in_its_intent_though_the_sealed_marks_are_gone()
 {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let mut day = press.day(&selection);
    press.seal(&mut day, &selection, &marks());
    let began = press.settle(&day, &selection);
    assert!(began.report.is_some(), "{began:?}");
    press.stop_after_the_edition_commit(&selection, &began);
    // Stopped before its release was stored: the rerun builds it afresh.
    std::fs::remove_dir_all(press.stored_release()).unwrap();
    press.lose_the_sealed_marks(&day);
    let rerun = press.settle(&day, &selection);
    assert!(rerun.articles.is_empty(), "{rerun:?}");
    assert_eq!(rerun.unprinted.len(), 1, "{:?}", rerun.unprinted);
    assert_ne!(rerun.report, began.report);
    delivered(&press.deliver(&selection, &rerun).unwrap());
    assert_eq!(press.intent().printed, Some(began));
    assert!(press.page(LEAD).contains(LINK));
    assert!(press.stored_release().exists());
}

#[test]
fn a_delivery_that_began_with_nothing_to_print_resumes_unlinked_though_the_marks_can_now_be_read() {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let mut day = press.day(&selection);
    let began = press.settle(&day, &selection);
    assert_eq!(began, Printed::default());
    press.stop_after_the_edition_commit(&selection, &began);
    let stored = std::fs::read(press.stored_release().join("release.json")).unwrap();
    press.seal(&mut day, &selection, &marks());
    let rerun = press.settle(&day, &selection);
    assert_eq!(rerun.articles.len(), 1, "{rerun:?}");
    assert!(rerun.report.is_some(), "{rerun:?}");
    // The delivery compares its rebuild with the release it stored; built
    // from the marks the rerun settled, the two would differ and it would
    // refuse to go on.
    delivered(&press.deliver(&selection, &rerun).unwrap());
    assert_eq!(press.intent().printed, Some(Printed::default()));
    assert_eq!(press.public("release.json").1, stored);
    let page = press.page(LEAD);
    assert!(page.contains("<p>A paragraph.</p>"), "{page}");
    assert!(!page.contains(LINK), "{page}");
}

#[test]
fn a_delivery_resumed_after_its_release_was_stored_delivers_that_release() {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let mut day = press.day(&selection);
    press.seal(&mut day, &selection, &marks());
    let began = press.settle(&day, &selection);
    press.target.refuse_push(true);
    let result = press.deliver(&selection, &began).unwrap();
    assert!(
        matches!(&result, DeliveryResult::Pending(reason) if reason.contains("refused the push")),
        "{result:?}"
    );
    press.target.refuse_push(false);
    let intent = press.intent();
    let pages = intent.steps.pages.clone().expect("the release's commit");
    let stored = std::fs::read(press.stored_release().join("release.json")).unwrap();
    press.lose_the_sealed_marks(&day);
    let rerun = press.settle(&day, &selection);
    let DeliveryResult::Delivered(receipt) = press.deliver(&selection, &rerun).unwrap() else {
        panic!("the delivery is not delivered");
    };
    assert_eq!(receipt.release, pages.release_id);
    assert_eq!(press.public("release.json").1, stored);
    assert!(press.page(LEAD).contains(LINK));
}
