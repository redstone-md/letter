//! Lines of the journal, taken back by a program that was started again.

use letter_attention::{DecisionId, ReturnItem};

use super::{super::Command, *};

/// Carries it out, and takes back every line that it wrote after a new start.
fn there_and_back(bench: &Bench, id: MessageId, command: Command) -> Place {
    let newest = || bench.work.journal(1).expect("the journal")[0].id;
    let before = newest();
    let item = ReturnItem::Mail(bench.key(id));
    let receipt = bench.start().decisions.carry_out(item, command);
    receipt.expect("carried out");
    let place = bench.place(id);
    let desk = bench.start();
    for line in (before.0 + 1..=newest().0).rev() {
        let undone = desk.decisions.undo_decision(DecisionId(line));
        undone.expect("taken back");
    }
    desk.repair.settle().expect("settled");
    place
}

#[test]
fn a_mail_stands_where_it_stood_and_its_made_case_is_gone() {
    let bench = Bench::new();
    let desk = bench.start();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    let from = "Eva Novak <eva@new-person.example>";
    let hello = bench.receive(from, "Hello", "I liked your talk.", TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    let ticket_case = ReturnItem::Mail(bench.key(ticket));
    desk.decisions
        .carry_out(ticket_case, Command::NeedsMe)
        .expect("a first line");

    for (command, place) in [
        (Command::Done, Place::Ordinary),
        (Command::NeedsMe, Place::NeedsMe),
        (Command::StayVisible, Place::Ordinary),
        (Command::Spam, Place::Spam),
    ] {
        assert_eq!(there_and_back(&bench, hello, command.clone()), place);
        assert_eq!(bench.place(hello), Place::Unclear, "{command:?}");
        assert_eq!(bench.cases(CaseState::NeedsMe).len(), 1, "{command:?}");
    }
    // What the rules call a case stays one.
    there_and_back(&bench, ticket, Command::NeedsMe);
    assert_eq!(bench.place(ticket), Place::NeedsMe);
    bench.assert_balance(&bench.start());
}
