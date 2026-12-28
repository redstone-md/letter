//! Undo after the world went on.

use letter_attention::ReturnItem;

use super::{
    super::{Command, Move},
    *,
};

const CASE: &str = "Complaint [Ticket#417]";

#[test]
fn undo_keeps_the_nearer_date_of_mail_that_came_since() {
    let bench = Bench::new();
    let desk = bench.start();
    let text = "Please send us your statement within 20 days, or the IP address may be locked.";
    bench.receive(HOST, CASE, text, TimeDelta::hours(5));
    desk.catch_up().expect("caught up");
    let item = ReturnItem::Case(bench.cases(CaseState::NeedsMe)[0].id);
    let receipt = desk.decisions.carry_out(item, Command::Done);
    let text = "Please send us your statement within 6 hours, or the IP address will be locked.";
    bench.receive(HOST, CASE, text, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    let reopened = bench.cases(CaseState::NeedsMe);
    let due = |cases: &[Case]| cases[0].content.due.as_ref().and_then(|due| due.at);
    assert!(due(&reopened).is_some_and(|at| at < Utc::now() + TimeDelta::hours(6)));

    let receipt = receipt.expect("carried out");
    desk.decisions.undo(&receipt).expect("taken back");

    let after = bench.cases(CaseState::NeedsMe);
    assert_eq!(due(&after), due(&reopened));
    assert_eq!(after[0].messages.len(), 2);
    bench.assert_balance(&desk);
}

/// Synchronisation may store the copy in the spam folder before the move is
/// noted here, and that copy has another number.
#[test]
fn undo_finds_a_mail_that_was_stored_anew_in_another_folder() {
    let bench = Bench::new();
    let desk = bench.start();
    let from = "Eva Novak <eva@new-person.example>";
    let hello = bench.receive(from, "Hello", "I liked your talk.", TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    let key = bench.key(hello);
    let receipt = desk
        .decisions
        .carry_out(ReturnItem::Mail(key.clone()), Command::Spam)
        .expect("carried out");
    let there = &receipt.moves[0];
    assert_eq!(there.standing(&bench.store).expect("read"), Some(hello));

    let copy = bench.copy_to(hello, FolderRole::Spam);
    desk.decisions.undo(&receipt).expect("taken back");

    assert_eq!(there.standing(&bench.store).expect("read"), None);
    let back = Move {
        from: there.to,
        to: there.from,
        key: key.clone(),
    };
    assert_eq!(back.standing(&bench.store).expect("read"), Some(copy));

    let account = AccountId::from_address(ME);
    let inbox = bench.store.folder_with_role(&account, FolderRole::Inbox);
    let inbox = inbox.expect("an inbox").id;
    bench.store.move_message(copy, inbox).expect("moved back");
    desk.decisions.moved(vec![key]);
    desk.repair.settle().expect("settled");
    assert_eq!(bench.place(copy), Place::Unclear);
}

#[test]
fn every_mail_of_a_case_goes_to_spam() {
    let bench = Bench::new();
    let desk = bench.start();
    for hours in [3, 2] {
        bench.receive(HOST, CASE, TICKET, TimeDelta::hours(hours));
    }
    desk.catch_up().expect("caught up");
    let case = &bench.cases(CaseState::NeedsMe)[0];
    assert_eq!(case.messages.len(), 2);

    let receipt = desk
        .decisions
        .carry_out(ReturnItem::Case(case.id), Command::Spam);

    let moves = receipt.expect("carried out").moves;
    let keys: Vec<_> = moves.into_iter().map(|step| step.key).collect();
    assert_eq!(keys, case.messages);
}
