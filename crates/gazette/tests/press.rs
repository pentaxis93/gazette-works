//! A delivery begun, stopped and resumed through a fixture that confines
//! nothing, with the marks the press settled.

mod support;

use gazette::copy_desk::Printed;
use gazette::publish::DeliveryResult;
use support::edition::edition_for;
use support::press::Press;

const LEAD: &str = "stories/2026-10-15-a/index.html";

#[test]
fn an_edition_delivered_through_the_fixture_is_served() {
    let mut press = Press::new();
    let selection = edition_for(&press.store(), "2026-10-15", "a", None, &[]);
    let result = press.deliver(&selection, &Printed::default()).unwrap();
    assert!(matches!(result, DeliveryResult::Delivered(_)), "{result:?}");
    assert!(press.page(LEAD).contains("<p>A paragraph.</p>"));
}
