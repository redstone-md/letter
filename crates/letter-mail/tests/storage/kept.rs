//! Mail that the server no longer has.

use crate::mailbox::{Mailbox, mail};
use letter_core::{FactRecord, Place};
use letter_mail::{AnalysisRecord, FolderRole, ListCursor, MailScope};

#[test]
fn an_unclear_message_survives_its_deletion_on_the_server() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let spam = mailbox.folder(FolderRole::Spam);
    let inbox = mailbox.folder(FolderRole::Inbox);
    let ticket = mail("ticket", 5, "Please answer within 24 hours.");
    let id = mailbox.receive(spam, 1, &ticket).expect("a new message");

    mailbox.lose(spam, &[1]);

    assert_eq!(mailbox.placed(Place::Unclear), [id]);
    let message = store.message(id).expect("a message that opens");
    assert_eq!(message.body, "Please answer within 24 hours.");
    assert_eq!(message.state.uid, None);
    assert!(store.known_uids(spam).expect("uids").is_empty());

    // Restored to the inbox, it is the same item and not a second one.
    assert_eq!(mailbox.receive(inbox, 9, &ticket), None);
    let message = store.message(id).expect("a message");
    assert_eq!((message.folder, message.state.uid), (inbox, Some(9)));
    assert_eq!(mailbox.placed(Place::Unclear), [id]);
}

#[test]
fn only_mail_that_waits_for_the_user_outlives_the_server() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let archive = mailbox.folder(FolderRole::Archive);
    let receive = |uid, name| {
        mailbox
            .receive(inbox, uid, &mail(name, 5, "Text"))
            .expect("a new message")
    };
    let (case, news, moved) = (receive(1, "case"), receive(2, "news"), receive(3, "moved"));
    mailbox.place(case, Place::NeedsMe);
    mailbox.place(news, Place::Ordinary);
    mailbox.place(moved, Place::NeedsMe);
    // Another program moved this one, and its new folder was read first.
    let copy = mailbox
        .receive(archive, 1, &mail("moved", 5, "Text"))
        .expect("a copy");

    mailbox.lose(inbox, &[1, 2, 3]);

    assert_eq!(mailbox.list(MailScope::Folder(inbox)), [case]);
    assert_eq!(mailbox.list(MailScope::Folder(archive)), [copy]);
}

#[test]
fn a_renumbered_folder_keeps_what_was_placed() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    store.renew_uid_validity(inbox, 1).expect("a first number");
    let (ticket, news) = (mail("ticket", 5, "Answer"), mail("news", 4, "Read"));
    let case = mailbox.receive(inbox, 1, &ticket).expect("a new message");
    let other = mailbox.receive(inbox, 2, &news).expect("a new message");
    mailbox.place(case, Place::NeedsMe);
    mailbox.place(other, Place::Ordinary);

    store.renew_uid_validity(inbox, 2).expect("a new number");

    assert!(store.known_uids(inbox).expect("uids").is_empty());
    assert_eq!(mailbox.placed(Place::NeedsMe), [case]);
    assert_eq!(mailbox.receive(inbox, 1, &ticket), None);
    assert!(mailbox.receive(inbox, 2, &news).is_some());
    assert_eq!(store.known_uids(inbox).ok(), Some(vec![1, 2]));
    assert_eq!(mailbox.placed(Place::NeedsMe), [case]);
}

#[test]
fn facts_and_place_pass_to_the_remaining_copy() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let archive = mailbox.folder(FolderRole::Archive);
    let ticket = mail("ticket", 5, "Answer");
    let first = mailbox.receive(inbox, 1, &ticket).expect("a new message");
    let copy = mailbox.receive(archive, 1, &ticket).expect("a copy");
    let deadline = FactRecord {
        kind: "deadline".into(),
        value: "{}".into(),
        source: None,
    };
    let record = AnalysisRecord {
        place: Place::NeedsMe,
        rule_version: 1,
        records: vec![deadline.clone()],
    };
    store.save_analysis(first, &record).expect("an analysis");

    mailbox.lose(inbox, &[1]);

    assert_eq!(mailbox.placed(Place::NeedsMe), [copy]);
    assert_eq!(store.facts(copy).ok(), Some(vec![deadline]));
}

#[test]
fn a_move_that_the_synchronisation_overtook_leaves_one_message() {
    let mailbox = Mailbox::new();
    let inbox = mailbox.folder(FolderRole::Inbox);
    let archive = mailbox.folder(FolderRole::Archive);
    let ticket = mail("ticket", 5, "Answer");
    let id = mailbox.receive(inbox, 1, &ticket).expect("a new message");
    let copy = mailbox.receive(archive, 1, &ticket).expect("a copy");

    mailbox.store.move_message(id, archive).expect("a move");

    assert_eq!(mailbox.list(MailScope::Folder(archive)), [copy]);
    assert_eq!(mailbox.placed(Place::Unclear), [copy]);
}

#[test]
fn an_old_demand_is_found_behind_a_page_of_other_mail() {
    let mailbox = Mailbox::new();
    let store = &mailbox.store;
    let inbox = mailbox.folder(FolderRole::Inbox);
    let receive = |uid: u32, rule: &str| {
        let message = mail(&format!("m{uid}"), i64::from(uid), "Answer");
        let id = mailbox.receive(inbox, uid, &message).expect("a new one");
        let reason = FactRecord {
            kind: "reason".into(),
            value: format!(r#"{{"rule":"{rule}"}}"#),
            source: None,
        };
        let record = AnalysisRecord {
            place: Place::Unclear,
            rule_version: 1,
            records: vec![reason],
        };
        store.save_analysis(id, &record).expect("an analysis");
        id
    };
    receive(1, "loss");
    receive(2, "new_text");
    receive(3, "new_text");
    let old = [receive(4, "date"), receive(5, "loss")];
    let scope = MailScope::Place {
        account: None,
        place: Place::Unclear,
    };
    let page = store.list(&scope, 2).expect("a page");

    let below = ListCursor::below(page.last().expect("a row"));
    let words = ["\"loss\"", "\"date\""];
    let found = store
        .list_saying(Place::Unclear, below, ("reason", words), 10)
        .expect("a list");
    let found: Vec<_> = found.iter().map(|row| row.id).collect();
    assert_eq!(found, old, "newest first, without the page and new texts");
}
