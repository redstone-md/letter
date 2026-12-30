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

/// Sixty notices that nobody could check when they came prove who writes, once
/// the server is known.
#[test]
fn notices_from_before_the_server_was_known_vouch_for_the_ticket() {
    const PROVIDER: &str = "Prychal <support@prychal.example>";
    let bench = Bench::new();
    let directory = tempfile::tempdir().expect("a directory");
    let accounts = AccountRepository::new(directory.path().join("accounts.toml"));
    let account = Account::from_address("", ME).expect("an account");
    accounts.save(account).expect("saved");
    let desk = bench.start();
    desk.evidence.set_accounts(accounts.list().expect("read"));
    for half_days in 1..=60 {
        let text = "We have detected an attack on 192.0.2.14. No action is needed.";
        let ago = TimeDelta::hours(half_days * 12 + 1);
        bench.store_as(false, PROVIDER, "Attack detected", text, ago);
    }
    let ticket = bench.receive(PROVIDER, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(ticket), Place::Unclear);

    let id = AccountId::from_address(ME);
    for hours in 1..=100 {
        let from = format!("Shop <news@shop{hours}.example>");
        bench.store_as(
            false,
            &from,
            "News",
            "Hello.",
            TimeDelta::minutes(hours * 60 + 30),
        );
    }
    assert_eq!(desk.learn(&accounts, &id).expect("looked").len(), 1);
    desk.repair.settle_some().expect("judged");

    assert_eq!(bench.place(ticket), Place::NeedsMe);
    bench.assert_balance(&desk);
}

/// One server takes the mail of two domains under two names, and an older
/// version gave one mailbox the name of the other. Its own mail knows better.
#[test]
fn a_mailbox_believes_its_own_mail_more_than_a_neighbour() {
    let bench = Bench::new();
    let directory = tempfile::tempdir().expect("a directory");
    let accounts = AccountRepository::new(directory.path().join("accounts.toml"));
    for (address, port) in [
        (ME, 993),
        ("web@me.example", 993),
        ("shop@me.example", 1993),
    ] {
        let mut account = Account::from_address("", address).expect("an account");
        account.imap.port = port;
        if port == 993 {
            account.result_servers = vec!["mx.other.example".into()];
        }
        accounts.save(account).expect("saved");
    }
    let desk = bench.start();
    for hours in 1..=100 {
        let from = format!("Shop <news@shop{hours}.example>");
        bench.store_as(false, &from, "News", "Hello.", TimeDelta::hours(hours));
    }

    let id = AccountId::from_address(ME);
    assert_eq!(desk.learn(&accounts, &id).expect("looked").len(), 1);
    assert!(desk.learn(&accounts, &id).expect("looked").is_empty());

    let names = accounts.list().expect("read").into_iter();
    let names: Vec<_> = names.map(|it| it.result_servers).collect();
    let other_port: [&str; 0] = [];
    assert_eq!(names[0], ["mx.me.example"]);
    assert_eq!(names[1], ["mx.other.example"]);
    assert_eq!(names[2], other_port, "that is another server");
}
