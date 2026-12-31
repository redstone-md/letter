//! The whole way from bytes to the board, with the mail of the demo.

use letter_mail::{AccountState, HealthLog, MailScope};
use letter_settings::Settings;

use super::{world::UNIVERSITY, *};
use crate::session::{
    Start,
    attention::BoardReader,
    attention_state::{Board, CaseRow, DueTime},
};

fn board(services: &Services) -> Board {
    let reader = BoardReader::new(services.store.clone(), services.work.clone());
    reader.read(Utc::now()).expect("a board")
}

fn titles(rows: &[CaseRow]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_str()).collect()
}

/// Sixty notices stand around the ticket, from the same sender.
#[test]
fn what_runs_out_first_stands_first_and_the_notices_nowhere() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let board = board(&services);

    // "By Thursday" runs out before the ticket only on a Thursday.
    let is_fixed = |row: &&CaseRow| row.title != "Notes on the autumn issue";
    let mut first = board.needs_me.iter().filter(is_fixed);
    let consent = first.next().map(|row| row.title.as_str());
    assert_eq!(consent, Some("Sign the consent for the trip"));
    let ticket = first.next().expect("the ticket");
    assert_eq!(ticket.title, "Copyright complaint, web-1 [Ticket#40217]");
    assert!(matches!(ticket.due, DueTime::At { .. }) && ticket.has_countdown);
    let quote = ticket.consequence.as_ref().expect("a consequence");
    let content = services.store.content(ticket.messages[0]);
    let content = content.expect("the ticket");
    let part = content.text_of(quote.source.part).expect("its text");
    // The place in the mail leads to the words that are shown.
    let words = part.get(quote.source.start..quote.source.end);
    assert_eq!(words, Some(quote.text.as_str()));
    assert!(ticket.reasons.iter().any(|reason| reason.source.is_some()));

    // A school, registrar, provider, two people and a print shop, in four languages.
    assert_eq!(board.needs_me.len(), 7, "{:?}", titles(&board.needs_me));
    // The mail that closed it is 25 minutes old: just after midnight that was
    // yesterday, and what was closed yesterday is gone.
    let closed_at = chrono::Local::now() - chrono::TimeDelta::minutes(25);
    if closed_at.date_naive() == chrono::Local::now().date_naive() {
        assert_eq!(
            titles(&board.closed_by_them),
            ["Disk replacement, db-2 [Ticket#40102]"]
        );
    }
    let rows = board.unclear.entries.iter().map(|entry| entry.rows.len());
    assert_eq!(rows.sum::<usize>() as u64, board.unclear.total);
    // Four new senders, three issues whose title the small reader doubts, a code
    // to sign in and a link that confirms an address.
    assert_eq!(board.unclear.total, 9);
    // The mailboxes with new senders are read to the end, sent mail included.
    let mut unclear = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
    assert!(unclear.all(|row| !row.awaits_sent));
    assert_eq!((board.later.len(), board.asked.len()), (1, 1));
    assert_eq!(board.people.new.len(), 1);
    assert_eq!(services.store.received().ok(), {
        let sum = board.places.iter().map(|count| count.total).sum();
        Some(sum)
    });
}

#[test]
fn one_of_twelve_mailboxes_cannot_sign_in() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let accounts = accounts();
    assert_eq!(accounts.len(), 12);
    let refused: Vec<_> = accounts
        .iter()
        .filter(|account| {
            let folders = services.work.folders(&account.id).expect("the health");
            let state = AccountState::of(&folders, None, Utc::now());
            state != AccountState::Current
        })
        .map(|account| account.address.as_str())
        .collect();
    assert_eq!(refused, [UNIVERSITY]);
}

/// What the line "older unread" says is what its list shows.
#[test]
fn a_start_date_loses_no_unread_mail() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let today = chrono::Local::now().date_naive();
    let reader = BoardReader::new(services.store.clone(), services.work.clone());
    let started = reader.starting(Some(Start::on(today)), false);
    let started = started.read(Utc::now()).expect("a board");

    let standing = started.standing_keys();
    let scope = MailScope::Unread {
        account: None,
        before: crate::shared::calendar::start_of(today),
    };
    let listed = services.store.list(&scope, 1000).expect("a list");
    let listed = listed.iter().filter(|mail| !standing.contains(&mail.key));
    let older: u64 = started.unread.older.values().sum();
    assert!(older > 0);
    assert_eq!(listed.count() as u64, older);
    let everything = board(&services);
    assert_eq!(titles(&started.needs_me), titles(&everything.needs_me));
    assert_eq!(started.unread.total, everything.unread.total);
}
