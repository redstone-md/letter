//! Campaigns of spam: one mark catches them, and one press lets them go again.

use super::*;

const ONE: &str = "Headlamp Pro <uqlyvfxx@some-panel.example>";
const NEXT: &str = "Headlamp Pro <wkzjovh@lamp-new.example>";
const TEXT: &str = "See it here: https://offers.lamp-far.example/a";

fn mark(desk: &Desk, bench: &Bench, mail: MessageId, command: Command) -> Receipt {
    let item = ReturnItem::Mail(bench.key(mail));
    let receipt = desk.decisions.carry_out(item, command);
    desk.catch_up().expect("caught up");
    receipt.expect("carried out")
}

#[test]
fn a_mark_takes_what_waits_already_and_its_undo_gives_it_back() {
    let bench = Bench::new();
    let desk = bench.start();
    let ago = TimeDelta::minutes;
    let one = bench.receive(ONE, "Bright in every weather", "Hello", ago(120));
    let next = bench.receive(NEXT, "Something new", TEXT, ago(60));
    // The same name and subject prove nothing about an honest address.
    let namesake = "Headlamp Pro <office@headlamp.example>";
    let other = bench.receive(namesake, "Bright in every weather", TEXT, ago(50));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Unclear);

    let receipt = mark(&desk, &bench, one, Command::Spam);
    assert_eq!(bench.place(one), Place::Spam);
    assert_eq!(bench.place(next), Place::Spam);
    assert_eq!(bench.place(other), Place::Unclear);

    desk.decisions.undo(&receipt).expect("taken back");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Unclear);
}

#[test]
fn not_spam_speaks_for_the_next_mail_of_the_sender_too() {
    const PRIZE: &str = "You are the winner! https://lamp-new.example/a";
    let bench = Bench::new();
    let desk = bench.start();
    let ago = TimeDelta::minutes;
    let older = bench.receive(NEXT, "Your prize", PRIZE, ago(120));
    let first = bench.receive(NEXT, "Your prize waits", PRIZE, ago(60));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(first), Place::Spam);

    let receipt = mark(&desk, &bench, first, Command::NotSpam);
    let next = bench.receive(NEXT, "The winner is you", PRIZE, ago(10));
    desk.catch_up().expect("caught up");
    for mail in [older, first, next] {
        assert_eq!(bench.place(mail), Place::Unclear);
    }

    desk.decisions.undo(&receipt).expect("taken back");
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Spam);
}

/// An old address sends everything on, and nobody told Letter about it.
#[test]
fn mail_of_two_friends_shows_which_addresses_lead_here() {
    const OLD: &str = "office@old-name.example";
    let bench = Bench::new();
    let desk = bench.start();
    let ago = TimeDelta::hours;
    let prize = "You are the winner! https://lamp-new.example/a";
    let first = bench.store_to(OLD, true, NEXT, "Lamp", prize, ago(5));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(first), Place::Spam);
    let is_mine = || {
        let facts = bench.store.facts(first).expect("facts");
        !facts.iter().any(|it| it.value.contains("to_somebody_else"))
    };

    for (name, hours) in [("ida", 4), ("jan", 2)] {
        assert!(!is_mine());
        let friend = format!("{name}@lund.example");
        bench.write_to(&friend, ago(hours));
        let from = format!("{name} <{friend}>");
        bench.store_to(OLD, true, &from, "Hello", "How are you?", ago(hours - 1));
        desk.catch_up().expect("caught up");
    }
    assert!(is_mine());
}
