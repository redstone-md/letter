//! Mail that an earlier version stored with a wrong alphabet.

use std::path::Path;

use letter_mail::{Address, FolderRole, MailStore, MessageId, MessageState, ReadStage};
use rusqlite::Connection;

use crate::mailbox::{Mailbox, OWNER, mail};

const SUBJECT: &str = "Připomínka: účet za říjen";
const TEXT: &str = "Dobrý den, účet za říjen uhraďte prosím dříve.";

/// Czech text that was read as if it were French.
fn garbled(text: &str) -> String {
    let (bytes, _, _) = encoding_rs::WINDOWS_1250.encode(text);
    encoding_rs::WINDOWS_1252.decode(&bytes).0.into_owned()
}

fn open(path: &Path) -> Mailbox {
    Mailbox::with(MailStore::open(path).expect("a store"), OWNER)
}

fn stage(mailbox: &Mailbox, id: MessageId) -> ReadStage {
    mailbox.store.message(id).expect("a message").state.stage
}

#[test]
fn only_mail_with_wrong_letters_is_read_again() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let mailbox = open(&path);
    let inbox = mailbox.folder(FolderRole::Inbox);
    let bad = |name: &str, body: &str| {
        let mut bad = mail(name, 5, &garbled(body));
        bad.content.subject = garbled(SUBJECT);
        bad.content.from = vec![Address::new(garbled("Jiří Dvořák"), "jiri@example.net")];
        bad
    };
    let recent = mailbox.receive(inbox, 1, &bad("recent", TEXT));
    let kept = mailbox.receive(inbox, 2, &bad("kept", TEXT));
    let state = MessageState {
        uid: Some(3),
        stage: ReadStage::Headers,
        ..MessageState::default()
    };
    let old = mailbox
        .store
        .insert_message(&mailbox.account, inbox, &bad("old", ""), state)
        .expect("a stored message");
    let good = mailbox.receive(inbox, 4, &mail("good", 5, TEXT));
    let [recent, kept, old, good] = [recent, kept, old, good].map(|id| id.expect("new"));
    let (right, _, _) = encoding_rs::WINDOWS_1250.encode(TEXT);
    let head = "From: jiri@example.net\r\nSubject: =?utf-8?Q?=C3=9A=C4=8Det?=\r\n\r\n";
    let raw = [head.as_bytes(), &right].concat();
    mailbox.store.save_source(kept, &raw).expect("a source");
    drop(mailbox);
    Connection::open(&path)
        .and_then(|file| {
            file.execute_batch("DROP TABLE unproven_letters; PRAGMA user_version = 13;")
        })
        .expect("a file of version 13");

    let mailbox = open(&path);
    while mailbox.store.check_letters().expect("a store") {}

    // What lists show is right at once, also of mail without its text.
    for id in [recent, old] {
        let message = mailbox.store.message(id).expect("a message");
        assert_eq!(message.subject, SUBJECT);
        assert_eq!(message.from.name, "Jiří Dvořák");
    }
    let found = mailbox.store.search(None, "říjen dvořák", 9);
    assert!(found.expect("a search").iter().any(|row| row.id == old));
    // The source was here; the others are asked of the server.
    let whole = mailbox.store.message(kept).expect("a message");
    assert_eq!(
        (whole.subject.as_str(), whole.body.as_str()),
        ("Účet", TEXT)
    );
    assert_eq!(stage(&mailbox, recent), ReadStage::Excerpt);
    assert_eq!(stage(&mailbox, old), ReadStage::Headers);
    assert_eq!(stage(&mailbox, good), ReadStage::Complete);

    // What the lists show was a guess, and the mail itself knows better.
    let mut read = mail("recent", 5, TEXT);
    read.content.subject = "Müller: účet".to_owned();
    read.content.from = vec![Address::new("Jiří D. Müller", "jiri@example.net")];
    let filled = mailbox
        .store
        .fill_message(recent, &read, ReadStage::Complete);
    filled.expect("a filled message");
    let message = mailbox.store.message(recent).expect("a message");
    assert_eq!(message.subject, "Müller: účet");
    assert_eq!(message.from.name, "Jiří D. Müller");
}
