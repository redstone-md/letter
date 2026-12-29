//! Several undos in a row, undos of steps that are on their way, and half
//! moves of odd messages.

use std::time::Duration;

use chrono::Utc;
use letter_mail::{FolderRole, ItemOutcome, JobLog, MailChange, StepResult, StepState};

use super::{
    PLAIN_SERVER,
    desk::{Desk, done, fill, nameless, on_server},
};
use crate::support::{Dovecot, MailLayout, letter};

/// Ctrl+Z again and again. Each move gives the message a new number.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_chain_of_changes_is_taken_back_step_by_step() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    fill(&server, 6);
    desk.mailbox.synchronize().await;
    let before = on_server(&server, "INBOX");
    let ids = desk.ids(FolderRole::Inbox);

    let mut chain = Vec::new();
    for change in [
        MailChange::Seen(true),
        MailChange::Flagged(true),
        MailChange::Move(FolderRole::Archive),
        MailChange::Move(FolderRole::Trash),
    ] {
        chain.push(desk.begin(change, &ids));
        desk.run_to_the_end().await;
    }
    assert_eq!(on_server(&server, "Trash").len(), 6);
    for job in chain.into_iter().rev() {
        let undo = desk.jobs.undo(job).expect("an undo");
        desk.run_to_the_end().await;
        let tally = desk.tally(undo);
        assert_eq!(tally.done, tally.total, "{tally:?}");
    }
    assert_eq!(on_server(&server, "INBOX"), before);
}

/// The phone was faster with one message, and the undo began before the
/// answer of the server was there.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn an_undo_of_a_step_on_its_way_waits_for_what_it_did() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.deliver("1.phone.test", &letter("phone", "By the phone"));
    server.deliver("2.here.test", &letter("here", "Here"));
    desk.mailbox.synchronize().await;
    let rows = desk.mailbox.list(FolderRole::Inbox);
    let ids = ["By the phone", "Here"].map(|subject| {
        let row = rows.iter().find(|row| row.subject == subject);
        row.expect("a message").id
    });

    let read = desk.begin(MailChange::Seen(true), &ids);
    let account = &desk.mailbox.account.id;
    let step = desk.log.take(account, Utc::now()).expect("a look");
    let step = step.expect("a step").id;
    let undo = desk.jobs.undo(read).expect("an undo");
    server.administer(&["flags", "add"], &["\\Seen", "ALL"]);
    let result = StepResult {
        state: StepState::Done,
        uid_validity_after: None,
        error: None,
        items: vec![
            (ItemOutcome::ChangedElsewhere, None),
            (ItemOutcome::Done, None),
        ],
    };
    desk.log.finish(step, &result).expect("an end");
    desk.run_to_the_end().await;
    let tally = desk.tally(undo);
    assert_eq!((tally.done, tally.elsewhere), (1, 1), "{tally:?}");
    assert_eq!(
        on_server(&server, "INBOX"),
        ["By the phone\t\\Seen", "Here"]
    );
}

/// The work is dropped at any moment, and the undo comes right after that.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn work_that_is_dropped_leaves_no_step_behind() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    fill(&server, 40);
    desk.mailbox.synchronize().await;
    server.administer(&["flags", "add"], &["\\Seen", "UID", "1:10"]);
    let before = on_server(&server, "INBOX");
    let ids = desk.ids(FolderRole::Inbox);
    for pause in 0..60 {
        let read = desk.begin(MailChange::Seen(true), &ids);
        let limit = Duration::from_micros(pause * 250);
        tokio::time::timeout(limit, desk.run_once()).await.ok();
        desk.jobs.undo(read).expect("an undo");
        desk.run_to_the_end().await;
    }
    assert!(desk.log.interrupted().expect("a look").is_empty());
    assert!(desk.log.unfinished().expect("a look").is_empty());
    let after = on_server(&server, "INBOX");
    assert_eq!(after.len(), before.len());
    // Nothing is held any more, so the server has the word.
    desk.mailbox.synchronize().await;
    let here = desk.rows(FolderRole::Inbox);
    for (row, there) in here.iter().zip(&after) {
        assert_eq!(row.1, there.contains("\\Seen"), "{row:?} {there}");
    }
}

/// Without a Message-ID only size, arrival and headers tell the copy.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_half_move_of_a_message_without_a_name_is_not_repeated() {
    let server = Dovecot::with(MailLayout::Maildir, PLAIN_SERVER);
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.administer(&["mailbox", "create"], &["Archive"]);
    server.deliver("1.nameless.test", &nameless("No name"));
    desk.mailbox.synchronize().await;

    let ids = desk.ids(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    let account = &desk.mailbox.account.id;
    let step = desk.log.take(account, Utc::now()).expect("a look");
    server.administer(&["copy"], &["Archive", "mailbox", "INBOX", "ALL"]);
    let step = step.expect("a step").id;
    desk.break_off(step, 1);
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(1, 1));
    assert!(on_server(&server, "INBOX").is_empty());
    assert_eq!(on_server(&server, "Archive").len(), 1);
}
