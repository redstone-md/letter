//! Jobs with a server, over lines that break.

mod desk;
mod labels;
mod marks;
mod repeated;

use chrono::Utc;
use letter_mail::{FolderRole, JobLog, MailChange};

use self::desk::{Desk, done, fill, on_server};
use crate::support::{Dovecot, MailLayout, Proxy, letter};

/// What Dovecot tells about itself to pass for a server without `MOVE` and
/// `COPYUID`.
const PLAIN_SERVER: &str = "protocol imap {\n  imap_capability = IMAP4rev1 IDLE CONDSTORE\n}\n";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_thousand_moves_go_on_after_a_cut_and_come_back_exactly() {
    let server = Dovecot::start();
    let line = Proxy::before(server.port).await;
    let mut desk = Desk::new(line.port);
    desk.mailbox.synchronize().await;
    fill(&server, 1000);
    desk.mailbox.synchronize().await;
    let (here, there) = (desk.rows(FolderRole::Inbox), on_server(&server, "INBOX"));
    assert_eq!((here.len(), there.len()), (1000, 1000));

    // The account has no archive yet. The line breaks while the server tells
    // of the first messages that left, and the program ends after that.
    let ids = desk.ids(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    line.break_after(30_000);
    assert!(desk.run().await, "the line breaks");
    desk.restart();
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(1000, 1000));
    assert!(on_server(&server, "INBOX").is_empty());
    assert_eq!(on_server(&server, "Archive"), there);

    // Nothing comes back with the next look, and nothing is there twice.
    desk.mailbox.synchronize().await;
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    assert_eq!(desk.rows(FolderRole::Archive).len(), 1000);

    line.break_after(30_000);
    let undo = desk.jobs.undo(job).expect("an undo");
    assert_eq!(desk.jobs.undo(job).expect("the same undo"), undo);
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 1000);
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(undo), done(1000, 1000));
    assert_eq!(on_server(&server, "INBOX"), there);
    assert!(on_server(&server, "Archive").is_empty());
    desk.mailbox.synchronize().await;
    let back = desk.rows(FolderRole::Inbox);
    assert_eq!(back.len(), 1000);
    for (now, before) in back.iter().zip(&here) {
        assert_eq!((&now.0, now.1, now.2), (&before.0, before.1, before.2));
        assert!(now.3.is_some());
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn without_copyuid_mail_that_cannot_be_told_apart_is_reported_and_left() {
    let server = Dovecot::with(MailLayout::Maildir, PLAIN_SERVER);
    let line = Proxy::before(server.port).await;
    let desk = Desk::new(line.port);
    desk.mailbox.synchronize().await;
    // The provider delivered this one twice, and one was archived before.
    server.deliver("0.twin.test", &letter("m7", "Number 0007"));
    desk.mailbox.synchronize().await;
    let twin = desk.ids(FolderRole::Inbox);
    desk.begin(MailChange::Move(FolderRole::Archive), &twin);
    desk.run_to_the_end().await;
    desk.mailbox.synchronize().await;

    fill(&server, 1000);
    desk.mailbox.synchronize().await;
    let ids = desk.ids(FolderRole::Inbox);
    server.file("doomed.test", "T", &letter("doomed", "Doomed"));
    desk.mailbox.synchronize().await;
    let there = on_server(&server, "INBOX");
    assert_eq!(ids.len(), 1000);

    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    line.break_after(30_000);
    desk.run_to_the_end().await;
    assert!(line.has_broken());
    assert_eq!(desk.tally(job), done(1000, 1000));
    // What another program marked is still there, and still marked.
    let left = on_server(&server, "INBOX");
    assert!(left.len() == 1 && left[0].contains("\\Deleted"), "{left:?}");
    assert_eq!(on_server(&server, "Archive").len(), 1001);

    let undo = desk.jobs.undo(job).expect("an undo");
    desk.run_to_the_end().await;
    let tally = desk.tally(undo);
    assert_eq!((tally.done, tally.ambiguous), (999, 1), "{tally:?}");
    assert_eq!(on_server(&server, "Archive").len(), 2);
    let back = on_server(&server, "INBOX");
    let expected: Vec<_> = there
        .into_iter()
        .filter(|row| !row.contains("0007"))
        .collect();
    assert_eq!(back, expected);
    desk.mailbox.synchronize().await;
    let archive = desk.rows(FolderRole::Archive);
    assert!(archive.len() == 2 && archive.iter().all(|row| row.0 == "Number 0007"));
}

/// The state after a line that broke between the copy and the deletion.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_half_move_is_finished_and_not_repeated() {
    let server = Dovecot::with(MailLayout::Maildir, PLAIN_SERVER);
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.administer(&["mailbox", "create"], &["Archive"]);
    fill(&server, 60);
    desk.mailbox.synchronize().await;
    let there = on_server(&server, "INBOX");

    let ids = desk.ids(FolderRole::Inbox);
    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    let account = &desk.mailbox.account.id;
    let step = desk.log.take(account, Utc::now()).expect("a look");
    server.administer(
        &["copy"],
        &["Archive", "mailbox", "INBOX", "NOT", "UID", "1:20"],
    );
    let step = step.expect("a step").id;
    desk.log.postpone(step, Utc::now(), "lost").expect("a rest");

    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(60, 60));
    assert!(on_server(&server, "INBOX").is_empty());
    assert_eq!(on_server(&server, "Archive"), there);
}
