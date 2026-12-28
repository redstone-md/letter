//! The whole way from bytes to the board, with the mail of the demo.

use letter_mail::AccountState;
use letter_settings::Settings;

use super::*;
use crate::session::{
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
fn the_ticket_stands_first_and_the_notices_nowhere() {
    let services = Services::demo(&Settings::default()).expect("the demo");
    let board = board(&services);

    let ticket = &board.needs_me[0];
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

    // Registrar, provider, two people and a print shop, in four languages.
    assert_eq!(board.needs_me.len(), 6, "{:?}", titles(&board.needs_me));
    assert_eq!(
        titles(&board.closed_by_them),
        ["Disk replacement, db-2 [Ticket#40102]"]
    );
    let rows = board.unclear.entries.iter().map(|entry| entry.rows.len());
    assert_eq!(rows.sum::<usize>() as u64, board.unclear.total);
    assert_eq!(board.unclear.total, 4);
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
