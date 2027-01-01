//! The check of signatures on this computer, as far as it is asked for. What it
//! finds out is tested where it lives.

use super::*;

#[test]
fn signatures_are_checked_only_for_a_mailbox_whose_owner_agreed() {
    let bench = Bench::new();
    let desk = bench.start();
    // The mail carries no signature, which nobody has to ask the DNS about.
    let mail = bench.receive(HOST, "Statement", TICKET, TimeDelta::hours(1));
    desk.catch_up().expect("caught up");
    let checked = || bench.store.pending(mail).expect("the mail").signatures;
    assert_eq!(checked(), None);

    let mut account = Account::from_address("Ops", ME).expect("an account");
    account.checks_signatures = true;
    desk.evidence.set_accounts(vec![account.clone()]);
    let unproven = || desk.unproven(&account.id, Utc::now()).expect("a list");
    assert!(unproven().contains(&mail), "it came before the switch");

    let key = bench.key(mail);
    desk.repair.place_again(&[key]).expect("judged again");
    assert_eq!(checked(), Some(Vec::new()));
    assert!(!unproven().contains(&mail));
}

#[test]
fn what_was_found_out_about_new_mail_stays_with_it() {
    let bench = Bench::new();
    let desk = bench.start();
    let mut account = Account::from_address("Ops", ME).expect("an account");
    account.checks_signatures = true;
    desk.evidence.set_accounts(vec![account]);
    let mail = bench.receive(HOST, "Statement", TICKET, TimeDelta::hours(1));
    desk.catch_up().expect("caught up");
    let checked = bench.store.pending(mail).expect("the mail").signatures;
    assert_eq!(checked, Some(Vec::new()));
}
