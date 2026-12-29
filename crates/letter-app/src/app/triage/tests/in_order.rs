//! What stands first on Now, and what a run that shall end leaves undone.

use super::*;
use crate::session::Start;

/// After years of mail the ticket of today must not stand behind all the dates
/// that nobody met.
#[test]
fn now_begins_with_what_can_still_be_done() {
    let bench = Bench::new();
    let desk = bench.start();
    for (subject, age) in [
        ("Old", TimeDelta::days(400)),
        ("Missed", TimeDelta::days(4)),
        ("Long over", TimeDelta::days(40)),
        ("Later today", TimeDelta::hours(2)),
        ("Now", TimeDelta::hours(23)),
    ] {
        // Mail of the bench stands on the full days.
        let age = age + TimeDelta::minutes(7);
        bench.store_as(false, HOST, subject, TICKET, age);
    }
    desk.catch_up().expect("caught up");

    let today = chrono::Local::now().date_naive();
    let board = bench.board(Some(Start::on(today)));
    let cases = board.needs_me.iter();
    let cases: Vec<_> = cases.map(|it| (it.title.as_str(), it.is_old)).collect();
    let expected = [("Now", false), ("Later today", false), ("Missed", false)];
    assert_eq!(cases[..3], expected);
    // They are folded, and none of them is left out in silence.
    assert!(cases[3..].iter().all(|(_, is_old)| *is_old), "{cases:?}");
}

#[test]
fn whoever_waits_for_the_end_hears_what_was_left_undone() {
    let bench = Bench::new();
    let desk = bench.start();
    bench.store_as(false, HOST, "Ticket 1", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    let ticket = bench.cases(CaseState::NeedsMe).remove(0).messages;

    desk.affected.hold(ticket);
    desk.hurry();
    let finished = desk.finish().expect("finished");
    assert_eq!((finished.left, finished.balance.missing()), (1, 0));
}
