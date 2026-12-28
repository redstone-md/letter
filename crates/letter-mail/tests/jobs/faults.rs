//! What goes wrong on this computer, and what other devices do meanwhile.

use std::collections::HashMap;

use letter_mail::{FolderRole, JobLog, MailChange};

use crate::desk::Desk;

/// Some servers tell of a change only once.
#[test]
fn a_star_from_the_phone_shows_when_the_own_change_is_taken_back() {
    let desk = Desk::in_memory();
    let ids = desk.fill(1);
    let first = desk.begin(MailChange::Seen(true), &ids);
    let second = desk.begin(MailChange::Seen(false), &ids);
    let starred = HashMap::from([(1, (false, true))]);
    let told = desk.store.reconcile_flags(desk.inbox, &[1], &starred);
    told.expect("a comparison");
    assert_eq!(desk.rows(FolderRole::Inbox), [(Some(1), false, false)]);
    for job in [second, first] {
        assert!(desk.jobs.cancel(job).expect("an end"));
    }
    assert_eq!(desk.rows(FolderRole::Inbox), [(Some(1), false, true)]);
}

/// The newer move looks for the message where the older one brings it.
#[test]
fn an_older_move_is_not_dropped_below_a_newer_one() {
    let desk = Desk::in_memory();
    let ids = desk.fill(1);
    let first = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    desk.begin(MailChange::Move(FolderRole::Trash), &ids);
    let undo = desk.jobs.undo(first).expect("an undo");
    assert_ne!(undo, first, "the older one still goes out");
    assert_eq!(desk.rows(FolderRole::Trash).len(), 1);
    assert!(desk.rows(FolderRole::Inbox).is_empty());
}

#[test]
fn a_job_that_the_store_cannot_show_leaves_nothing_behind() {
    let folder = tempfile::tempdir().expect("a folder");
    let desk = Desk::on_disk(folder.path());
    let ids = desk.fill(700);
    let before = desk.rows(FolderRole::Inbox);
    let mail = rusqlite::Connection::open(folder.path().join("mail.db")).expect("the store");
    mail.execute_batch(
        "CREATE TRIGGER broken BEFORE UPDATE OF seen ON messages WHEN new.uid = 700
         BEGIN SELECT RAISE(ABORT, 'broken'); END",
    )
    .expect("a fault");
    let begun = desk.jobs.begin(
        letter_mail::JobOrigin::You,
        MailChange::Seen(true),
        &ids,
        "",
        None,
    );
    begun.expect_err("the second step does not fit");
    mail.execute_batch("DROP TRIGGER broken").expect("a repair");
    assert_eq!(desk.rows(FolderRole::Inbox), before);
    assert!(desk.log.unfinished().expect("a look").is_empty());
    // Nothing is held any more.
    let read = HashMap::from([(1, (true, true))]);
    let told = desk.store.reconcile_flags(desk.inbox, &[1], &read);
    told.expect("a comparison");
    let rows = desk.rows(FolderRole::Inbox);
    assert_eq!(rows[0], (Some(1), true, true));
}

/// Neither the change nor the way back could be written.
#[test]
fn a_job_begun_on_a_full_disk_never_goes_out() {
    let folder = tempfile::tempdir().expect("a folder");
    let desk = Desk::on_disk(folder.path());
    let ids = desk.fill(700);
    let before = desk.rows(FolderRole::Inbox);
    let mail = rusqlite::Connection::open(folder.path().join("mail.db")).expect("the store");
    mail.execute_batch(
        "CREATE TRIGGER broken BEFORE UPDATE OF seen ON messages WHEN new.uid = 700 OR NOT new.seen
         BEGIN SELECT RAISE(ABORT, 'broken'); END",
    )
    .expect("a fault");
    let seen = MailChange::Seen(true);
    let begun = desk
        .jobs
        .begin(letter_mail::JobOrigin::You, seen, &ids, "", None);
    begun.expect_err("the disk is full");
    let taken = desk.log.take(&desk.account, chrono::Utc::now());
    assert_eq!(taken.expect("a look"), None);
    mail.execute_batch("DROP TRIGGER broken").expect("a repair");

    // Something else is done, or the program starts again.
    let star = desk.begin(MailChange::Flagged(true), &ids[..1]);
    assert!(desk.jobs.cancel(star).expect("an end"));
    desk.jobs.after_restart().expect("a start");
    assert_eq!(desk.rows(FolderRole::Inbox), before);
    assert!(desk.log.unfinished().expect("a look").is_empty());
}
