//! Moves on servers that name or keep their folders in their own way.

use letter_mail::{FailureKind, FolderRole, MailError, Outbox};

use crate::support::{Mailbox, ScriptedServer, letter};

fn mail(id: &str) -> String {
    letter(id, &format!("Subject {id}")).replace('\n', "\r\n")
}

async fn move_first(mailbox: &Mailbox, from: FolderRole, to: FolderRole) -> Result<(), MailError> {
    let id = mailbox.list(from)[0].id;
    Outbox::new(mailbox.store.clone())
        .move_message(&mailbox.account, &mailbox.credential, id, to)
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn czech_folders_are_used_and_no_second_ones_are_made() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", vec![mail("a")]),
        ("", "INBOX.Ko&AWE-", Vec::new()),
        ("", "INBOX.Nevy&AX4A4Q-dan&AOE- po&AWE-ta", Vec::new()),
    ])
    .await;
    for (role, folder) in [
        (FolderRole::Trash, "INBOX.Ko&AWE-"),
        (FolderRole::Spam, "INBOX.Nevy&AX4A4Q-dan&AOE- po&AWE-ta"),
    ] {
        let mailbox = Mailbox::new(server.port, 1);
        mailbox.synchronize().await;
        let before = server.changes().len();

        move_first(&mailbox, FolderRole::Inbox, role)
            .await
            .expect("a move");

        let changes = &server.changes()[before..];
        let copy = format!("UID COPY 1 \"{folder}\"");
        assert_eq!(changes[0], copy, "{changes:?}");
        assert!(!changes.iter().any(|it| it.starts_with("CREATE")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn gmail_archives_into_all_mail_and_never_deletes_there() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", vec![mail("a")]),
        ("\\All", "[Gmail]/All Mail", vec![mail("a")]),
        // A label of the user, or one that Letter made before.
        ("", "Archive", Vec::new()),
    ])
    .await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;

    move_first(&mailbox, FolderRole::Inbox, FolderRole::Archive)
        .await
        .expect("a move");
    let archived = server.changes();
    assert_eq!(archived[0], "UID COPY 1 \"[Gmail]/All Mail\"");
    assert!(!archived.iter().any(|it| it.starts_with("CREATE")));
    assert!(mailbox.list(FolderRole::Inbox).is_empty());

    move_first(&mailbox, FolderRole::Archive, FolderRole::Inbox)
        .await
        .expect("the way back");
    assert_eq!(server.changes()[archived.len()..], ["UID COPY 1 \"INBOX\""]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_copy_leaves_the_mail_and_gives_the_words_of_the_server() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", vec![mail("a")]),
        ("\\Trash", "Trash", Vec::new()),
    ])
    .await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.refuse("UID COPY");

    let refused = move_first(&mailbox, FolderRole::Inbox, FolderRole::Trash).await;

    let Err(MailError::Busy { kind, reason }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(kind, FailureKind::MailboxFull);
    assert_eq!(reason, "mailbox is full");
    assert_eq!(server.changes().len(), 1, "nothing was marked or erased");
    assert_eq!(mailbox.list(FolderRole::Inbox).len(), 1);
}
