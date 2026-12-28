//! Mail whose numbers changed, and mail that is in several folders.

use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{TimeDelta, Utc};
use letter_mail::{
    AnalysisRecord, Downloads, FolderId, FolderRole, Intake, MailError, Origin, Outbox,
    PendingMessage, ReadStage,
};

use letter_core::{Place, PortError};

use crate::support::{Dovecot, Mailbox, PASSWORD, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(20);

fn inbox(mailbox: &Mailbox) -> FolderId {
    let account = &mailbox.account.id;
    let folder = mailbox.store.folder_with_role(account, FolderRole::Inbox);
    folder.expect("an inbox").id
}

/// A mailbox whose only message was read whole and compared.
async fn settled(server: &Dovecot) -> Mailbox {
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Known"));
    let running = mailbox.start(PASSWORD, quick());
    let is_compared = || {
        let covered = mailbox
            .store
            .coverage(&mailbox.account.id)
            .expect("a coverage");
        covered
            .iter()
            .all(|folder| folder.remote.compared_at.is_some())
    };
    soon("everything is compared", LIMIT, || {
        mailbox.numbers() == (1, 1) && is_compared()
    })
    .await;
    drop(running);
    mailbox
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_program_that_ends_while_it_empties_a_rebuilt_folder_reads_it_again() {
    let server = Dovecot::start();
    let mailbox = settled(&server).await;
    server.renew_inbox();
    // As far as the program came before it was closed.
    mailbox
        .store
        .renew_uid_validity(inbox(&mailbox), 4_000_000_000)
        .expect("an emptied folder");
    // What was placed stays in sight, without a number on the server.
    let kept = mailbox.list(FolderRole::Inbox).remove(0);
    assert_eq!(kept.state.uid, None);

    let _running = mailbox.start(PASSWORD, quick());
    soon("the mail has its number again", LIMIT, || {
        let listed = mailbox.list(FolderRole::Inbox);
        listed.iter().any(|message| message.state.uid.is_some())
    })
    .await;
    let again = mailbox.list(FolderRole::Inbox);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].id, kept.id);
    assert_eq!(again[0].state.stage, ReadStage::Complete);
    assert_eq!(mailbox.origins.of("Known"), [Origin::New]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_that_is_missing_here_is_read_with_its_text() {
    let server = Dovecot::start();
    let mailbox = settled(&server).await;
    let folder = inbox(&mailbox);
    let uids = mailbox.store.known_uids(folder).expect("the UIDs");
    mailbox
        .store
        .reconcile_flags(folder, &uids, &HashMap::new())
        .expect("a lost message");
    let coverage = mailbox
        .store
        .coverage(&mailbox.account.id)
        .expect("a coverage");
    let mut counts = coverage
        .iter()
        .find(|covered| covered.folder == folder)
        .expect("the inbox")
        .remote;
    counts.compared_at = Some(Utc::now() - TimeDelta::hours(2));
    mailbox
        .store
        .save_remote_counts(folder, &counts)
        .expect("an older date");

    let _running = mailbox.start(PASSWORD, quick());
    soon("the mail is here again, with its text", LIMIT, || {
        let listed = mailbox.list(FolderRole::Inbox);
        listed
            .first()
            .is_some_and(|message| message.state.stage == ReadStage::Complete)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_uid_that_means_another_message_now_is_not_used() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Mine"));
    mailbox.synchronize().await;
    let mine = mailbox.list(FolderRole::Inbox).remove(0);
    server.empty_inbox();
    server.lose_numbers();
    server.deliver("1.b.test", &letter("b", "Another"));
    server.renew_inbox();

    let (account, credential) = (&mailbox.account, &mailbox.credential);
    let moved = Outbox::new(mailbox.store.clone())
        .move_message(account, credential, mine.id, FolderRole::Trash)
        .await;
    assert!(
        matches!(moved, Err(MailError::MessageNotFound(_))),
        "{moved:?}"
    );
    let other_device = Mailbox::new(server.port, 1);
    other_device.synchronize().await;
    assert_eq!(other_device.list(FolderRole::Inbox).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_rebuilt_folder_never_gives_a_message_the_content_of_another() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Mine"));
    mailbox.synchronize().await;
    let mine = mailbox.list(FolderRole::Inbox).remove(0);
    server.empty_inbox();
    server.lose_numbers();
    server.deliver("1.b.test", &letter("b", "Another"));
    server.renew_inbox();

    let source = Downloads::new(mailbox.store.clone())
        .source(&mailbox.account, &mailbox.credential, mine.id)
        .await;
    assert!(
        source.is_err(),
        "{:?}",
        source.map(|raw| String::from_utf8_lossy(&raw).into_owned())
    );
}

/// Finds a ticket only when it could read the text.
struct ReadsTheText;

impl Intake for ReadsTheText {
    fn rule_version(&self) -> u32 {
        1
    }

    fn pending(&self, message: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        let is_read = message.state.stage > ReadStage::Headers;
        Ok(AnalysisRecord {
            place: if is_read {
                Place::NeedsMe
            } else {
                Place::Unclear
            },
            rule_version: 1,
            records: Vec::new(),
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_copy_known_by_its_headers_does_not_undo_what_the_text_said() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Ticket"));
    server.file_old(".Trash", "2.a.test", &letter("a", "Ticket"));
    // The same program that was never here before.
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start_with(Arc::new(ReadsTheText), PASSWORD, quick());
    soon("everything is read", LIMIT, || {
        mailbox.numbers() == (2, 2) && mailbox.events.progress() == Some((2, 2))
    })
    .await;

    let inbox = mailbox.list(FolderRole::Inbox).remove(0);
    let trash = mailbox.list(FolderRole::Trash).remove(0);
    assert_eq!(trash.state.stage, ReadStage::Headers);
    assert_eq!((inbox.place, trash.place), (Place::NeedsMe, Place::NeedsMe));
}
