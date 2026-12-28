//! Messages that look alike must not hide each other.

use crate::mailbox::{Mailbox, OWNER, mail, minutes_ago};
use chrono::TimeDelta;
use letter_core::{Alternative, AlternativeKind, FactRecord, Gap, MessageContent, Place};
use letter_mail::{
    AnalysisRecord, FolderRole, IncomingMessage, MailError, MailScope, MailStore, MessageState,
    ReadStage,
};

/// A notice of a program that gives no Message-ID. Two of the same second
/// share the made-up one of the parser.
fn unnamed(digest: &str, body: &str) -> IncomingMessage {
    let mut message = mail("notice", 5, body);
    message.rfc_id = "5.abuse@host.example@letter.invalid".into();
    message.content.message_id = None;
    message.content.header_digest = digest.into();
    message
}

#[test]
fn a_new_message_is_not_taken_for_a_kept_one_with_the_same_name() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let kept = mailbox
        .receive(inbox, 1, &unnamed("a", "The disk is full."))
        .expect("a new message");
    mailbox.lose(inbox, &[1]);

    let ticket = mailbox
        .receive(inbox, 2, &unnamed("b", "Your server will be locked."))
        .expect("another message");

    assert_eq!(mailbox.placed(Place::Unclear), [ticket, kept]);
}

#[test]
fn a_moved_message_waits_for_its_own_copy() {
    let mailbox = Mailbox::new();
    let spam = mailbox.folder(FolderRole::Spam);
    let inbox = mailbox.folder(FolderRole::Inbox);
    let moved = mailbox
        .receive(spam, 1, &unnamed("a", "The disk is full."))
        .expect("a new message");
    mailbox.store.move_message(moved, inbox).expect("a move");

    let ticket = unnamed("b", "Your server will be locked.");
    assert!(mailbox.receive(inbox, 1, &ticket).is_some());
    let copy = unnamed("a", "The disk is full.");
    assert_eq!(mailbox.receive(inbox, 2, &copy), None);
    assert_eq!(mailbox.list(MailScope::Folder(inbox)).len(), 2);
}

#[test]
fn a_thread_shows_different_messages_with_the_same_name() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    mailbox.receive(inbox, 1, &unnamed("a", "The disk is full."));
    let ticket = mailbox
        .receive(inbox, 2, &unnamed("b", "Your server will be locked."))
        .expect("another message");

    let opened = store.message(ticket).expect("a message");
    let thread = store
        .thread(&mailbox.account, &opened.thread_key)
        .expect("a thread");
    let chat = store
        .chat(&mailbox.account, &opened.chat_key)
        .expect("a chat");

    assert!(thread.iter().any(|message| message.id == ticket));
    assert!(chat.iter().any(|message| message.id == ticket));
}

#[test]
fn the_id_of_a_deleted_message_never_names_another() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let notice = mail("notice", 5, "Text");
    let old = mailbox.receive(inbox, 1, &notice).expect("a new message");
    mailbox.place(old, Place::Ordinary);
    mailbox.lose(inbox, &[1]);

    let mut ticket = mail("ticket", 5, "Answer");
    ticket.arrival = notice.arrival;
    mailbox.receive(inbox, 2, &ticket).expect("a new message");

    let gone = mailbox.store.message(old);
    assert!(matches!(gone, Err(MailError::MessageNotFound(_))));
}

#[test]
fn a_copy_without_text_is_analysed_with_the_text_of_the_other() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let archive = mailbox.folder(FolderRole::Archive);
    let ticket = mail("ticket", 5, "Please answer within 24 hours.");
    mailbox.receive(inbox, 1, &ticket).expect("a new message");
    let mut headers = ticket.clone();
    headers.body.clear();
    headers.content = MessageContent {
        alternatives: Vec::new(),
        gaps: vec![Gap::TextMissing],
        ..headers.content
    };
    let state = MessageState {
        uid: Some(1),
        stage: ReadStage::Headers,
        ..MessageState::default()
    };
    let copy = store
        .insert_message(&mailbox.account, archive, &headers, state)
        .expect("a stored message")
        .expect("a copy");

    // Its place counts for both, so it must not be decided by the headers.
    let pending = store.pending(copy).expect("a message");

    assert_eq!((pending.id, pending.folder), (copy, archive));
    assert_eq!(pending.content, ticket.content);
    assert_eq!(pending.state.stage, ReadStage::Complete);
}

#[test]
fn a_settled_message_can_be_undone_for_30_days_after_it_was_settled() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    let mailbox = Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);
    let inbox = mailbox.folder(FolderRole::Inbox);
    let id = mailbox
        .receive(inbox, 1, &mail("ticket", 5, "Answer"))
        .expect("a new message");
    let pass_days = |days: i64| {
        rusqlite::Connection::open(&path)
            .and_then(|file| {
                file.execute(
                    "UPDATE messages SET lost_at = lost_at - ?1",
                    [TimeDelta::days(days).num_seconds()],
                )
            })
            .expect("a later day")
    };
    mailbox.lose(inbox, &[1]);
    pass_days(40);

    mailbox.place(id, Place::Ordinary);
    mailbox.lose(inbox, &[]);
    assert_eq!(mailbox.placed(Place::Ordinary), [id]);

    pass_days(31);
    mailbox.lose(inbox, &[]);
    assert!(mailbox.store.message(id).is_err());
}

#[test]
fn two_programs_write_to_one_file() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    std::thread::scope(|scope| {
        for number in 0..2_u32 {
            let path = &path;
            scope.spawn(move || {
                let owner = format!("ops-{number}@example.com");
                let mailbox = Mailbox::with(MailStore::open(path).expect("a store"), &owner);
                let inbox = mailbox.folder(FolderRole::Inbox);
                for uid in 1..=300 {
                    let message = mail(&uid.to_string(), 5, "Text");
                    assert!(mailbox.receive(inbox, uid, &message).is_some());
                }
            });
        }
    });
}

#[test]
fn two_programs_may_create_the_file_together() {
    for _ in 0..200 {
        let directory = tempfile::tempdir().expect("a directory");
        let path = directory.path().join("mail.sqlite3");
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    start.wait();
                    MailStore::open(&path).expect("a store");
                });
            }
        });
    }
}

#[test]
fn all_that_a_message_says_comes_back() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let mut message = mail("odd", 5, "");
    message.content.written_at = Some(minutes_ago(5));
    message.content.gaps = vec![Gap::Encrypted, Gap::File("a\0b.pdf".into())];
    message.content.alternatives = vec![
        Alternative::whole(AlternativeKind::Plain, ""),
        Alternative::whole(AlternativeKind::Html, "Zero\0byte"),
    ];

    let id = mailbox.receive(inbox, 1, &message).expect("a message");
    mailbox.place(id, Place::Quiet);
    let record = AnalysisRecord {
        place: Place::Unclear,
        rule_version: 2,
        records: vec![FactRecord {
            kind: "kind".into(),
            value: "value".into(),
            source: None,
        }],
    };
    mailbox.store.save_analysis(id, &record).expect("a place");

    assert_eq!(mailbox.store.content(id).ok(), Some(message.content));
    assert_eq!(mailbox.store.facts(id).ok(), Some(record.records));
}
