use std::collections::BTreeSet;

use chrono::{TimeDelta, Utc};
use letter_mail::{FolderRole, MailChange, MessageState, MimeParser, ReadStage};

use super::desk::{Desk, done, fill, on_server};
use crate::support::{Dovecot, MailLayout, Proxy, letter};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn other_devices_and_several_changes_at_once_keep_their_word() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    fill(&server, 10);
    desk.mailbox.synchronize().await;
    let named = |number: usize| {
        let subject = format!("Number {number:04}");
        let rows = desk.mailbox.list(FolderRole::Inbox);
        let row = rows.iter().find(|row| row.subject == subject);
        row.expect("a message").id
    };

    // Meanwhile the phone read one and deleted another.
    let ids = [named(1), named(2), named(4), named(3)];
    server.administer(&["flags", "add"], &["\\Seen", "HEADER", "Subject", "0001"]);
    server.administer(
        &["expunge"],
        &["mailbox", "INBOX", "HEADER", "Subject", "0002"],
    );
    let read = desk.begin(MailChange::Seen(true), &ids);
    // Not one of the three has reached the server when the next begins.
    let moved = desk.begin(MailChange::Move(FolderRole::Trash), &ids[2..3]);
    let back = desk.jobs.undo(moved).expect("an undo");
    assert_eq!(back, moved, "nothing had gone out");
    desk.begin(MailChange::Move(FolderRole::Archive), &ids[2..3]);
    let further = desk.begin(MailChange::Move(FolderRole::Trash), &ids[2..3]);
    desk.run_to_the_end().await;
    let tally = desk.tally(read);
    assert_eq!((tally.total, tally.done, tally.elsewhere), (4, 2, 2));
    assert_eq!(desk.tally(further), done(1, 1));
    assert_eq!(on_server(&server, "Trash"), ["Number 0004\t\\Seen"]);

    // The one that the phone read stays read, and the one that was read
    // before the job as well.
    desk.jobs.undo(further).expect("an undo");
    desk.jobs.undo(read).expect("an undo");
    desk.run_to_the_end().await;
    desk.mailbox.synchronize().await;
    let unread = |number: usize| {
        let subject = format!("Number {number:04}");
        let mut rows = desk.rows(FolderRole::Inbox);
        rows.extend(desk.rows(FolderRole::Archive));
        rows.iter().any(|row| row.0 == subject && !row.1)
    };
    assert_eq!([1, 3, 4].map(unread), [false, false, true]);
    assert_eq!(desk.rows(FolderRole::Archive).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn thirty_seven_thousand_marks_survive_a_cut_and_are_undone_exactly() {
    const MESSAGES: usize = 37_000;
    let server = Dovecot::with(MailLayout::Mbox, "");
    let newest = Utc::now() - TimeDelta::hours(1);
    let raw = |number: usize| {
        let raw = letter(&format!("n{number}"), &format!("Number {number}"));
        // Every seventh was read before.
        let status = if number.is_multiple_of(7) { "RO" } else { "O" };
        raw.replacen("\n\n", &format!("\nStatus: {status}\n\n"), 1)
    };
    let date = newest.format("%a %b %e %H:%M:%S %Y");
    server.fill_inbox(
        (0..MESSAGES).map(|number| format!("From tomas@letter.test {date}\n{}\n", raw(number))),
    );
    let line = Proxy::before(server.port).await;
    let mut desk = Desk::new(line.port);
    let (store, account) = (&desk.mailbox.store, &desk.mailbox.account.id);
    let status = server.administer(&["mailbox", "status"], &["uidvalidity", "INBOX"]);
    let validity = status
        .trim()
        .rsplit('=')
        .next()
        .and_then(|text| text.parse().ok());
    let inbox = store
        .save_folder(account, "INBOX", "INBOX", FolderRole::Inbox)
        .expect("a folder");
    store
        .renew_uid_validity(inbox, validity.expect("a number"))
        .expect("a numbering");
    for number in 0..MESSAGES {
        let source = raw(number);
        let message = MimeParser.parse(source.as_bytes(), None, ReadStage::Complete);
        let state = MessageState {
            uid: Some(number as u32 + 1),
            seen: number.is_multiple_of(7),
            ..MessageState::default()
        };
        store
            .insert_message(account, inbox, &message.expect("a message"), state)
            .expect("a store");
    }
    let unread: BTreeSet<u32> = server.uids("INBOX", "UNSEEN").into_iter().collect();
    assert_eq!(unread.len(), MESSAGES - MESSAGES.div_ceil(7));

    let job = desk.begin(MailChange::Seen(true), &desk.ids(FolderRole::Inbox));
    line.break_after(400_000);
    assert!(desk.run().await, "the line breaks");
    let left = server.uids("INBOX", "UNSEEN").len();
    assert!(0 < left && left < unread.len(), "in the middle: {left}");
    desk.restart();
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(MESSAGES as u32, MESSAGES as u32));
    assert!(server.uids("INBOX", "UNSEEN").is_empty());

    let undo = desk.jobs.undo(job).expect("an undo");
    line.break_after(400_000);
    assert!(desk.run().await, "the line breaks");
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(undo).total as usize, unread.len());
    let now: BTreeSet<u32> = server.uids("INBOX", "UNSEEN").into_iter().collect();
    assert_eq!(now, unread);
}
