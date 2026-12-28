//! Order of lists, threads, search and the file itself.

use crate::mailbox::{Mailbox, OWNER, mail, minutes_ago};
use chrono::TimeDelta;
use letter_core::{Alternative, AlternativeKind};
use letter_mail::{Address, FolderRole, MailScope, MailStore};
use rusqlite::Connection;

#[test]
fn the_arrival_orders_mail_and_not_the_date_of_the_sender() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let mut sunk = mail("sunk", 1, "Your server will be locked.");
    sunk.sent_at = minutes_ago(0) - TimeDelta::days(20_000);
    let mut floating = mail("floating", 60, "Offer");
    floating.sent_at = minutes_ago(0) + TimeDelta::days(20_000);
    let floating = mailbox.receive(inbox, 1, &floating).expect("a message");
    let sunk = mailbox.receive(inbox, 2, &sunk).expect("a message");

    assert_eq!(mailbox.list(MailScope::Folder(inbox)), [sunk, floating]);
}

#[test]
fn history_read_backwards_joins_one_thread() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let id = |name: &str| format!("{name}@host.example");
    let mut last = mail("last", 1, "Three");
    last.content.references = vec![id("first"), id("middle")];
    let mut middle = mail("middle", 2, "Two");
    middle.content.in_reply_to = Some(id("first"));
    let first = mail("first", 3, "One");

    for (uid, message) in [&last, &middle, &first].into_iter().enumerate() {
        mailbox.receive(inbox, uid as u32 + 1, message);
    }

    let rows = store
        .list(&MailScope::Folder(inbox), 10)
        .expect("three rows");
    let thread = store
        .thread(&mailbox.account, &rows[0].thread_key)
        .expect("a thread");
    let bodies: Vec<_> = thread.iter().map(|message| message.body.as_str()).collect();
    assert_eq!(bodies, ["One", "Two", "Three"]);
    let members = store.pending(rows[0].id).expect("a message").thread;
    assert_eq!(members.len(), 2);
    assert!(members.iter().all(|member| member.is_ancestor));
}

#[test]
fn search_joins_subject_people_and_text_within_one_account() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let mut ticket = mail(
        "Ticket-4711",
        5,
        "The machine vps-1234 at 192.0.2.7 is locked",
    );
    ticket.content.to = vec![Address::new("Jo Blum", "jo@example.com")];
    mailbox.receive(inbox, 1, &ticket).expect("a message");
    let other = Mailbox {
        account: letter_accounts::AccountId::from_address("other@example.com"),
        store: mailbox.store.clone(),
    };
    let other_inbox = other.folder(FolderRole::Inbox);
    other.receive(other_inbox, 1, &mail("notice", 1, "vps-1234 is back"));

    let found = |account, query| {
        let rows = mailbox.store.search(account, query, 10).expect("a search");
        rows.into_iter().map(|row| row.subject).collect::<Vec<_>>()
    };
    assert_eq!(found(None, "vps-12"), ["notice", "Ticket-4711"]);
    assert_eq!(found(Some(&mailbox.account), "vps-1234"), ["Ticket-4711"]);
    assert_eq!(found(None, "4711 nord 192.0.2.7 is"), ["Ticket-4711"]);
    // A few letters complete names, but in the text only whole words.
    assert_eq!(found(None, "jo bl"), ["Ticket-4711"]);
    assert!(found(None, "loc").is_empty());
    assert_eq!(found(None, "lock"), ["Ticket-4711"]);
    assert!(found(None, "vps-1234 nothing").is_empty());
    assert!(found(None, "! \" *").is_empty());
}

#[test]
fn both_versions_of_a_text_come_back_as_they_were_read() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let mut message = mail("two", 5, "Plain");
    message
        .content
        .alternatives
        .push(Alternative::whole(AlternativeKind::Html, "Designed"));
    message.body = "Designed".into();

    let id = mailbox.receive(inbox, 1, &message).expect("a message");

    assert_eq!(mailbox.store.content(id).ok(), Some(message.content));
    let stored = mailbox.store.message(id).expect("a message");
    assert_eq!(stored.body, "Designed");
}

#[test]
fn a_file_with_another_layout_is_filled_anew_and_then_kept() {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("mail.sqlite3");
    Connection::open(&path)
        .and_then(|old| {
            old.execute_batch(
                "CREATE TABLE folders (id INTEGER PRIMARY KEY);
                 CREATE TABLE messages (id INTEGER PRIMARY KEY, body TEXT,
                     folder INTEGER REFERENCES folders (id));
                 CREATE VIRTUAL TABLE messages_text USING fts5 (body, content = 'messages');
                 INSERT INTO folders VALUES (1);
                 INSERT INTO messages VALUES (1, 'old', 1);
                 PRAGMA user_version = 4;",
            )
        })
        .expect("an old file");
    let open = || Mailbox::with(MailStore::open(&path).expect("a store"), OWNER);

    let mailbox = open();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let id = mailbox.receive(inbox, 1, &mail("new", 5, "Text"));
    assert_eq!(mailbox.list(MailScope::Folder(inbox)).first(), id.as_ref());
    drop(mailbox);

    let rows = open().list(MailScope::Folder(inbox));
    assert_eq!(rows.first(), id.as_ref());

    // Every table of today must be able to go as well.
    Connection::open(&path)
        .and_then(|file| file.pragma_update(None, "user_version", 1_000))
        .expect("a newer file");
    assert!(open().list(MailScope::Folder(inbox)).is_empty());
}

#[test]
fn a_very_long_thread_is_named_near_the_message_and_with_the_answers() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let sent = mailbox.folder(FolderRole::Sent);
    let notice = |number: i64| {
        let mut notice = mail(&format!("notice-{number}"), 5000 - number, "Text");
        notice.content.references = vec!["first@host.example".into()];
        notice
    };
    let mut answer = notice(0);
    answer.content.from = vec![Address::new("", OWNER)];
    mailbox.receive(sent, 1, &answer);
    for number in 1..=1200 {
        mailbox.receive(inbox, number as u32, &notice(number));
    }

    let newest = mailbox.list(MailScope::Folder(inbox))[0];
    let thread = mailbox.store.pending(newest).expect("a message").thread;

    assert_eq!(thread.len(), 501);
    assert_eq!(thread.iter().filter(|member| member.outgoing).count(), 1);
    assert!(thread.is_sorted_by_key(|member| member.sent_at));
}
