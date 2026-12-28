//! Changes that the server does not allow, or that the user took back in time.

use std::{fs, os::unix::fs::PermissionsExt};

use chrono::{TimeDelta, Utc};
use letter_mail::{FolderRole, JobOrigin, MailChange};
use tempfile::TempDir;

use super::desk::{Desk, fill, on_server};
use crate::support::{Dovecot, MailLayout};

/// A shared inbox that may be read and marked, and not emptied.
fn shared() -> (TempDir, Dovecot) {
    let rights = tempfile::tempdir().expect("a folder");
    fs::set_permissions(rights.path(), fs::Permissions::from_mode(0o755)).expect("permissions");
    let list = rights.path().join("rights");
    fs::write(&list, "INBOX owner lrst\n").expect("the rights");
    let settings = format!(
        "protocol imap {{\n  imap_capability = IMAP4rev1 IDLE CONDSTORE UIDPLUS\n}}\n\
         mail_plugins = acl\nplugin {{\n  acl = vfile:{}\n}}\n",
        list.display()
    );
    (rights, Dovecot::with(MailLayout::Maildir, &settings))
}

/// The copy must not stay beside the original, and the original must not wait
/// for its deletion.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_message_that_may_not_leave_is_not_doubled() {
    let (_rights, server) = shared();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    fill(&server, 3);
    desk.mailbox.synchronize().await;
    let before = on_server(&server, "INBOX");
    let ids = desk.ids(FolderRole::Inbox);
    assert_eq!(ids.len(), 3);

    let job = desk.begin(MailChange::Move(FolderRole::Archive), &ids);
    desk.run_to_the_end().await;
    let tally = desk.tally(job);
    assert_eq!((tally.done, tally.refused), (0, 3), "{tally:?}");
    assert_eq!(on_server(&server, "INBOX"), before);
    assert!(on_server(&server, "Archive").is_empty());
    assert_eq!(desk.rows(FolderRole::Inbox).len(), 3);
}

/// This computer forgot them at once, so they are read from the server again.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_that_was_not_deleted_for_ever_after_all_comes_back_to_the_list() {
    let (_rights, server) = shared();
    let desk = Desk::new(server.port);
    desk.mailbox.synchronize().await;
    fill(&server, 3);
    desk.mailbox.synchronize().await;
    let before = desk.rows(FolderRole::Inbox);

    let ids = desk.ids(FolderRole::Inbox);
    let later = Some(Utc::now() + TimeDelta::hours(1));
    let held = desk
        .jobs
        .begin(JobOrigin::You, MailChange::Delete, &ids, "", later);
    desk.mailbox.synchronize().await;
    assert!(desk.rows(FolderRole::Inbox).is_empty());
    assert!(desk.jobs.cancel(held.expect("a job")).expect("an end"));
    desk.mailbox.synchronize().await;
    assert_eq!(desk.rows(FolderRole::Inbox), before);

    let refused = desk.begin(MailChange::Delete, &desk.ids(FolderRole::Inbox));
    desk.mailbox.synchronize().await;
    desk.run_to_the_end().await;
    let tally = desk.tally(refused);
    assert_eq!((tally.done, tally.refused), (0, 3), "{tally:?}");
    desk.mailbox.synchronize().await;
    assert_eq!(desk.rows(FolderRole::Inbox), before);
}
