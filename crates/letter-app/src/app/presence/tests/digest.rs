//! What the digest takes from the lines of Unclear.

use letter_attention::{AccountId, TextKey, UnclearGroup};
use letter_mail::MessageId;

use super::support::{at, key};
use crate::{
    app::presence::glance::counts,
    session::attention_state::{Board, Unclear, UnclearEntry, UnclearRow},
};

fn row(number: u32, who: &str) -> UnclearRow {
    UnclearRow {
        awaits_sent: false,
        id: MessageId(i64::from(number)),
        key: key(number),
        account: AccountId::from_address("ops@example.com"),
        who: who.into(),
        address: String::new(),
        subject: format!("Subject {number}"),
        preview: String::new(),
        at: at("2 09:00"),
        is_read: false,
        due: None,
        reasons: Vec::new(),
        answered_at: None,
        text: None,
        is_deleted_elsewhere: false,
    }
}

fn line(group: Option<UnclearGroup>, numbers: std::ops::Range<u32>, who: &str) -> UnclearEntry {
    UnclearEntry {
        group,
        rows: numbers.map(|number| row(number, who)).collect(),
    }
}

/// The title counts mails, so "and 6 more" has to count mails as well, those
/// whose text is still on its way included.
#[test]
fn the_first_lines_are_named_and_all_other_mails_are_counted() {
    let backup = Some(UnclearGroup::Text(TextKey("backup".into())));
    let board = Board {
        unclear: Unclear {
            total: 11,
            loading: 2,
            entries: vec![
                line(None, 1..2, "Water works"),
                line(backup, 2..5, "Host Nord"),
                line(None, 5..6, "Oma Vera"),
                line(Some(UnclearGroup::Unnoticed), 6..10, "Library"),
            ],
            ..Unclear::default()
        },
        ..Board::default()
    };
    let counts = counts(&board, 1);
    let named = counts.named.iter();
    let named: Vec<_> = named.map(|line| (&*line.who, &*line.title)).collect();
    assert_eq!(
        named,
        [
            ("Water works", "Subject 1"),
            ("Host Nord", "3 mails with one text, not decided yet"),
            ("Oma Vera", "Subject 5"),
        ]
    );
    assert_eq!((counts.unclear, counts.unnamed), (11, 6));
}
