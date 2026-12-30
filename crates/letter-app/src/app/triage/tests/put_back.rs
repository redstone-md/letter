//! `mail.db` was built anew, and the server has deleted a mail since.

use letter_attention::KeptCopies;

use super::*;

#[test]
fn a_case_keeps_its_mail_when_the_server_has_it_no_more() {
    let before = Bench::new();
    let desk = before.start();
    let ticket = before.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    let key = before.key(ticket);
    assert!(before.work.has(&key).expect("a look"));

    let after = Bench {
        work: before.work.clone(),
        ..Bench::new()
    };
    let desk = after.start();
    let account = AccountId::from_address(ME);
    let keeper = desk.intake.keeper();
    // Nobody brings back the mail of an account that was removed.
    assert_eq!(keeper.put_back(&[]).expect("a look"), 0);
    assert!(after.store.ids_of(&key).expect("a look").is_empty());
    assert!(keeper.put_back(&[account]).expect("put back") > 0);
    desk.catch_up().expect("caught up");

    let ids = after.store.ids_of(&key).expect("a look");
    let mail = after.store.message(ids[0]).expect("a mail");
    assert!(mail.body.contains("within 24 hours"));
    assert_eq!(after.place(ids[0]), Place::NeedsMe);
    assert_eq!(after.cases(CaseState::NeedsMe).len(), 1);
    after.assert_balance(&desk);
}
