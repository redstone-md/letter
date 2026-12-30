//! What the digest takes from the lines of Unclear.

use letter_attention::{AccountId, SignalLog as _, TextKey, UnclearGroup};
use letter_mail::MessageId;

use super::support::{Computer, at, key};
use crate::{
    app::{
        presence::{
            glance::counts,
            plan::{Counts, Said},
        },
        triage::UNSETTLED,
    },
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

/// Half of it leaves Unclear when the history is complete.
#[test]
fn unclear_mail_is_not_counted_while_it_is_judged_again() {
    let mut computer = Computer::new();
    computer.tell(at("2 18:00"));
    let counts = Counts {
        needs_me: 1,
        unclear: 1342,
        unnamed: 1342,
        ..Counts::default()
    };
    computer.glance.counts = Some(counts);
    let note = [(UNSETTLED.to_owned(), at("3 07:00"))];
    computer.work.note(&note).expect("written");

    let told = computer.tell(at("3 12:00"));

    let Some(Said::Digest(counts)) = told.first().map(|signal| &signal.said) else {
        panic!("the case is told: {told:?}");
    };
    assert_eq!((counts.needs_me, counts.unclear), (1, 0));
}
