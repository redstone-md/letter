//! Copies that look the same, and messages without a Message-ID.

use chrono::Utc;
use letter_mail::{FolderRole, JobId, JobLog, MailChange};

use super::{
    PLAIN_SERVER,
    desk::{Desk, done, nameless, on_server},
};
use crate::support::{Dovecot, MailLayout, letter};

/// Takes the only step of a new job, as if its command was about to go out.
fn half_moved(desk: &Desk, target_next: u32) -> JobId {
    let ids = desk.ids(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    let account = &desk.mailbox.account.id;
    let step = desk.log.take(account, Utc::now()).expect("a look");
    desk.break_off(step.expect("a step").id, target_next);
    job
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn two_copies_of_one_mail_are_both_found_after_a_lost_answer() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.administer(&["mailbox", "create"], &["Archive"]);
    for file in ["1.twin.test", "2.twin.test"] {
        server.deliver(file, &letter("twin", "Twice"));
    }
    desk.mailbox.synchronize().await;
    let job = half_moved(&desk, 1);
    server.administer(&["move"], &["Archive", "mailbox", "INBOX", "ALL"]);
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(2, 2));
}

/// Its original would be erased for a copy that is somebody else's.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_copy_that_was_in_the_target_before_is_not_taken_for_ours() {
    let server = Dovecot::with(MailLayout::Maildir, PLAIN_SERVER);
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.administer(&["mailbox", "create"], &["Archive"]);
    server.deliver("1.twin.test", &letter("twin", "Twice"));
    desk.mailbox.synchronize().await;
    server.administer(&["copy"], &["Archive", "mailbox", "INBOX", "ALL"]);
    let job = half_moved(&desk, 2);
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(1, 1));
    assert!(on_server(&server, "INBOX").is_empty());
    assert_eq!(on_server(&server, "Archive").len(), 2);
}

/// The server does not say which numbers the messages have now, and nobody
/// looked at the target since.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_message_without_a_name_comes_back_at_once() {
    let server = Dovecot::with(MailLayout::Maildir, PLAIN_SERVER);
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.deliver("1.nameless.test", &nameless("No name"));
    desk.mailbox.synchronize().await;
    let ids = desk.ids(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    desk.run_to_the_end().await;
    let undo = desk.jobs.undo(job).expect("an undo");
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(undo), done(1, 1));
    assert_eq!(on_server(&server, "INBOX"), ["No name"]);
    assert!(on_server(&server, "Archive").is_empty());
}
