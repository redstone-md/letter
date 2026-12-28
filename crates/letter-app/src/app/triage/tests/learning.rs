//! The first look at new mailboxes, before the names of their servers are known.

use letter_accounts::AccountRepository;

use super::*;

/// A demand must not look like a trap for longer than it takes to read some
/// headers, and mailboxes of one server teach each other.
#[test]
fn a_ticket_counts_as_soon_as_the_server_of_the_mailbox_is_known() {
    let bench = Bench::new();
    let directory = tempfile::tempdir().expect("a directory");
    let accounts = AccountRepository::new(directory.path().join("accounts.toml"));
    for address in [ME, "web@me.example"] {
        let account = Account::from_address("", address).expect("an account");
        accounts.save(account).expect("saved");
    }
    let desk = bench.start();
    desk.evidence.set_accounts(accounts.list().expect("read"));
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(ticket), Place::Unclear);

    let id = AccountId::from_address(ME);
    assert!(desk.learn(&accounts, &id).expect("looked").is_empty());
    for hours in 1..=100 {
        let from = format!("Shop <news@shop{hours}.example>");
        bench.store_as(false, &from, "News", "Hello.", TimeDelta::hours(hours));
    }
    let learnt = desk.learn(&accounts, &id).expect("looked");
    assert_eq!(learnt.len(), 2);
    assert!(
        learnt
            .iter()
            .all(|it| it.result_servers == ["mx.me.example"])
    );

    // The ticket is judged by the very first step.
    desk.repair.settle_some().expect("judged");
    assert_eq!(bench.place(ticket), Place::NeedsMe);
    bench.assert_balance(&desk);
}

/// `work.db` was lost without a copy. The mail that is here still says who is
/// known.
#[test]
fn a_lost_history_is_learnt_again_from_the_mail() {
    let mut bench = Bench::new();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    bench.start().catch_up().expect("caught up");
    assert_eq!(bench.place(ticket), Place::NeedsMe);

    bench.work = Arc::new(WorkStore::in_memory().expect("a work store"));
    let id = AccountId::from_address(ME);
    bench
        .work
        .set_read_back_to(&id, DateTime::UNIX_EPOCH)
        .expect("noted");
    let desk = bench.start();
    let mut last = Some(MessageId(0));
    while let Some(after) = last {
        last = desk.relearn(after).expect("learnt");
    }
    desk.repair.settle().expect("settled");

    assert_eq!(bench.place(ticket), Place::NeedsMe);
    assert!(is_from_host(&bench.cases(CaseState::NeedsMe)[0]));
    bench.assert_balance(&desk);
}
