//! Lines that break at any byte, and results that cannot be written down.

use chrono::Utc;
use letter_mail::{FolderRole, JobLog, MailChange};
use letter_work::WorkStore;

use super::desk::{Desk, done, nameless, on_server};
use crate::support::{Dovecot, Proxy, letter};

/// An answer that ends early must not read as "it is not there".
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_line_that_breaks_at_any_byte_leaves_no_wrong_result() {
    let server = Dovecot::start();
    let line = Proxy::before(server.port).await;
    let desk = Desk::new(line.port);
    desk.mailbox.synchronize().await;
    let mut has_broken = 0;
    for bytes in (900..1800).step_by(45) {
        server.deliver(&format!("{bytes}.cut.test"), &nameless("No name"));
        desk.mailbox.synchronize().await;
        let ids = desk.ids(FolderRole::Inbox);
        let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
        line.break_after(bytes);
        desk.run_to_the_end().await;
        assert_eq!(desk.tally(job), done(1, 1), "moved, {bytes} bytes");

        // Without a look at the archive in between.
        let undo = desk.jobs.undo(job).expect("an undo");
        desk.run_to_the_end().await;
        assert_eq!(desk.tally(undo), done(1, 1), "brought back, {bytes} bytes");
        assert_eq!(on_server(&server, "INBOX"), ["No name"]);
        has_broken += usize::from(line.has_broken());

        desk.mailbox.synchronize().await;
        let ids = desk.ids(FolderRole::Inbox);
        let job = desk.begin(MailChange::Delete, &ids);
        line.break_after(bytes);
        desk.run_to_the_end().await;
        assert_eq!(desk.tally(job), done(1, 1), "deleted, {bytes} bytes");
        assert!(on_server(&server, "INBOX").is_empty());
    }
    assert!(has_broken > 10, "{has_broken}");
}

/// The first try never sent the change; the phone made it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn what_the_phone_did_after_a_try_that_sent_nothing_is_not_ours() {
    let server = Dovecot::start();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    server.deliver("1.phone.test", &letter("phone", "By the phone"));
    desk.mailbox.synchronize().await;
    let job = desk.begin(MailChange::Seen(true), &desk.ids(FolderRole::Inbox));
    let account = &desk.mailbox.account.id;
    let step = desk.log.take(account, Utc::now()).expect("a look");
    let step = step.expect("a step").id;
    let rested = desk.log.postpone(step, Utc::now(), "lost");
    rested.expect("a rest");
    server.administer(&["flags", "add"], &["\\Seen", "ALL"]);
    desk.run_to_the_end().await;
    let tally = desk.tally(job);
    assert_eq!((tally.done, tally.elsewhere), (0, 1), "{tally:?}");
}

/// The disk was full when the server had answered.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_step_whose_result_was_not_written_goes_on_without_a_restart() {
    let server = Dovecot::start();
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("work.db");
    let log = WorkStore::open(&file, &folder.path().join("copies"));
    let desk = Desk::with_log(server.port, log.expect("a log"));
    desk.mailbox.synchronize().await;
    server.deliver("1.full.test", &letter("full", "Full"));
    desk.mailbox.synchronize().await;
    let job = desk.begin(MailChange::Seen(true), &desk.ids(FolderRole::Inbox));
    let disk = rusqlite::Connection::open(&file).expect("the log");
    disk.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE OF state ON steps WHEN new.state <> 'sent'
         BEGIN SELECT RAISE(ABORT, 'full'); END",
    )
    .expect("a fault");
    assert!(desk.run().await);
    assert_eq!(on_server(&server, "INBOX"), ["Full\t\\Seen"]);

    disk.execute_batch("DROP TRIGGER full").expect("a repair");
    desk.run_to_the_end().await;
    assert_eq!(desk.tally(job), done(1, 1));
}
