//! Mail that the user always wants brought forward, and what it reaches.

use letter_attention::ReturnItem;

use super::{super::Command, *};

const NOTICE: &str = "The nightly report is ready. Nothing else is needed.";

#[test]
fn a_text_that_was_called_forward_opens_a_case_from_then_on() {
    let bench = Bench::new();
    let desk = bench.start();
    let first = bench.receive(HOST, "Nightly report", NOTICE, TimeDelta::hours(3));
    let second = bench.receive(HOST, "Nightly report", NOTICE, TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    assert!(bench.cases(CaseState::NeedsMe).is_empty());
    let item = ReturnItem::Mail(bench.key(second));

    // The reach is told before anything happens, and holds afterwards.
    let prospect = desk.decisions.prospect(&item).expect("a prospect");
    let extent = prospect.text.expect("the text is known");
    assert_eq!(extent.alike, 2);
    let receipt = desk.decisions.carry_out(item, Command::AlwaysForward);
    let receipt = receipt.expect("carried out");
    assert_eq!(receipt.alike, extent.alike);
    assert_eq!(bench.place(second), Place::NeedsMe);
    desk.catch_up().expect("caught up");
    // Mail from before is not dug up.
    assert_ne!(bench.place(first), Place::NeedsMe);

    let next = bench.receive(HOST, "Nightly report", NOTICE, TimeDelta::zero());
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::NeedsMe);

    desk.decisions.undo(&receipt).expect("taken back");
    assert_ne!(bench.place(second), Place::NeedsMe);
    bench.assert_balance(&desk);
}
