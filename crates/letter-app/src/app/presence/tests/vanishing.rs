//! Mail that its server is about to delete, which the digest counts.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{AccountId, KeptCopies as _, KeptCopy};
use letter_mail::{FolderId, FolderRole, MailStore, MessageState, MimeParser, ReadStage};

use super::support::{Computer, at};
use crate::app::{presence::vanishing::vanishing, triage::PROVIDER_EMPTIES};

fn spam_folder(store: &MailStore) -> FolderId {
    let account = AccountId::from_address("ops@example.com");
    let folder = store.save_folder(&account, "Spam", "Spam", FolderRole::Spam);
    folder.expect("a folder")
}

/// An undecided mail in spam. Its server deletes it thirty days later.
fn receive(computer: &Computer, store: &MailStore, uid: u32, arrived: DateTime<Utc>) {
    let raw = format!(
        "From: abuse@host.example\r\nTo: ops@example.com\r\n\
         Message-ID: <{uid}@host.example>\r\nSubject: Ticket {uid}\r\n\r\nText"
    );
    let message = MimeParser.parse(raw.as_bytes(), Some(arrived), ReadStage::Complete);
    let state = MessageState {
        uid: Some(uid),
        ..MessageState::default()
    };
    let account = AccountId::from_address("ops@example.com");
    let id = store.insert_message(
        &account,
        spam_folder(store),
        &message.expect("a mail"),
        state,
    );
    let id = id.expect("stored").expect("a new mail");
    let copy = KeptCopy {
        key: store.message(id).expect("a mail").key,
        source: raw.into_bytes(),
        is_complete: true,
        server_deletes_at: Some(arrived + PROVIDER_EMPTIES),
    };
    computer.work.keep(&copy).expect("kept");
}

#[test]
fn only_what_goes_within_two_days_counts_and_only_where_old_mail_does_go() {
    let (computer, now) = (Computer::new(), at("20 08:00"));
    let store = MailStore::in_memory().expect("a store");
    let count = || vanishing(&store, &computer.work, now).expect("a look");
    let arrived = |days| now - PROVIDER_EMPTIES + TimeDelta::days(days);

    receive(&computer, &store, 1, arrived(1));
    receive(&computer, &store, 2, arrived(9));
    assert_eq!(count(), 1);

    // It should be gone for months, so this server empties nothing.
    receive(&computer, &store, 3, arrived(-90));
    assert_eq!(count(), 0);
}
