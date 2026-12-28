//! What another program did with a message, and who wrote it.

use std::collections::HashMap;

use letter_core::{Address, Place};
use letter_mail::{FolderRole, MailScope, MessageState};

use crate::mailbox::{Mailbox, OWNER, mail};

#[test]
fn unread_mail_that_went_to_the_trash_elsewhere_stays_in_unclear() {
    for trash_is_read_first in [true, false] {
        let mailbox = Mailbox::new();
        let store = &mailbox.store;
        let (inbox, trash) = (
            mailbox.folder(FolderRole::Inbox),
            mailbox.folder(FolderRole::Trash),
        );
        let ticket = mail("ticket", 5, "Please answer within 24 hours.");
        let id = mailbox.receive(inbox, 1, &ticket).expect("a new message");

        if trash_is_read_first {
            assert!(mailbox.receive(trash, 1, &ticket).is_some());
            mailbox.lose(inbox, &[1]);
        } else {
            mailbox.lose(inbox, &[1]);
            assert!(mailbox.receive(trash, 1, &ticket).is_some());
        }

        assert_eq!(mailbox.placed(Place::Unclear), [id]);
        assert!(store.is_lost(id).expect("an answer"));
    }
}

#[test]
fn mail_that_was_read_and_then_deleted_leaves_unclear_but_not_its_case() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let trash = mailbox.folder(FolderRole::Trash);
    let (notice, letter) = (mail("notice", 5, "News"), mail("letter", 4, "Hello"));
    let read = mailbox.receive(inbox, 1, &notice).expect("a new message");
    let case = mailbox
        .receive(inbox, 2, &mail("case", 3, "Answer"))
        .expect("a new message");
    mailbox.receive(inbox, 3, &letter).expect("a new message");
    mailbox.place(case, Place::NeedsMe);
    for id in [read, case] {
        store.set_seen(id, true).expect("a flag");
    }

    mailbox.lose(inbox, &[1, 2, 3]);
    // Only the flag of the copy in the trash tells that this one was read.
    let seen = MessageState {
        uid: Some(1),
        seen: true,
        ..MessageState::default()
    };
    store
        .insert_message(&mailbox.account, trash, &letter, seen)
        .expect("a stored copy");

    assert_eq!(mailbox.placed(Place::Unclear), []);
    assert_eq!(mailbox.placed(Place::NeedsMe), [case]);
}

#[test]
fn the_own_address_proves_nothing_in_the_inbox() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let sent = mailbox.folder(FolderRole::Sent);
    let mine = |name| {
        let mut mail = mail(name, 5, "Pay today.");
        mail.content.from = vec![Address::new("", OWNER)];
        mail
    };
    let forged = mailbox.receive(inbox, 1, &mine("forged"));
    let forged = forged.expect("a new message");
    let copy = mailbox.receive(inbox, 2, &mine("note")).expect("a copy");
    assert_eq!(mailbox.placed(Place::Unclear), [copy, forged]);

    // The Sent folder is read later and has only one of them.
    mailbox.receive(sent, 1, &mine("note")).expect("a sent one");

    assert_eq!(mailbox.placed(Place::Unclear), [forged]);
    assert!(store.message(copy).expect("a message").outgoing);
    let sent_as = |name| store.sent_as(&mailbox.account, name).expect("an answer");
    let note = sent_as("note@host.example").expect("a sent message");
    assert_eq!(note.key, store.message(copy).expect("a message").key);
    assert!(sent_as("forged@host.example").is_none());
    assert!(!store.pending(forged).expect("a message").outgoing);
    let rows = mailbox.list(MailScope::Folder(inbox));
    assert_eq!(rows, [copy, forged]);
    store
        .reconcile_flags(inbox, &[1], &HashMap::from([(1, (true, false))]))
        .expect("a comparison");
    let unread: u64 = store
        .place_counts(None)
        .expect("counts")
        .iter()
        .map(|count| count.unread)
        .sum();
    assert_eq!(unread, 0);
}
