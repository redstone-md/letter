//! Campaigns of spam: one mark catches them, and one press lets them go again.

use super::*;

const ONE: &str = "Headlamp Pro <uqlyvfxx@some-panel.example>";
const NEXT: &str = "Headlamp Pro <sales@lamp-new.example>";
const TEXT: &str = "See it here: https://offers.lamp-far.example/a";

#[test]
fn a_mark_takes_what_waits_already_and_its_undo_gives_it_back() {
    let bench = Bench::new();
    let desk = bench.start();
    let one = bench.receive(ONE, "Bright in every weather", "Hello", TimeDelta::hours(2));
    let next = bench.receive(NEXT, "Something new", TEXT, TimeDelta::hours(1));
    let other = bench.receive(
        "Ida Lund <ida@lund.example>",
        "Our tent",
        TEXT,
        TimeDelta::minutes(50),
    );
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Unclear);

    let item = ReturnItem::Mail(bench.key(one));
    let receipt = desk.decisions.carry_out(item, Command::Spam);
    let receipt = receipt.expect("carried out");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(one), Place::Spam);
    assert_eq!(bench.place(next), Place::Spam);
    assert_eq!(bench.place(other), Place::Unclear);

    desk.decisions.undo(&receipt).expect("taken back");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Unclear);
}

/// An old address sends everything on, and nobody told Letter about it.
#[test]
fn mail_of_a_friend_shows_which_addresses_lead_here() {
    const OLD: &str = "office@old-name.example";
    let bench = Bench::new();
    let desk = bench.start();
    let ago = TimeDelta::hours;
    let spam = "Lamp <ibqyqx@some-panel.example>";
    let first = bench.store_to(OLD, true, spam, "Lamp", TEXT, ago(3));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(first), Place::Spam);
    let named = |mail: MessageId| {
        let facts = bench.store.facts(mail).expect("facts");
        facts.iter().any(|it| it.value.contains("to_somebody_else"))
    };
    assert!(named(first));

    bench.write_to("ida@lund.example", ago(2));
    bench.store_to(
        OLD,
        true,
        "Ida <ida@lund.example>",
        "Hello",
        "How are you?",
        ago(1),
    );
    desk.catch_up().expect("caught up");
    assert!(!named(first));
}
