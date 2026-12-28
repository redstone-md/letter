use std::{sync::Arc, time::Duration};

use letter_mail::{FolderRole, MailSynchronizer, NoIntake, Origin};

use crate::support::{Mailbox, PASSWORD, ScriptedServer, letter, quick, soon};

fn mail(id: &str) -> String {
    letter(id, &format!("Subject {id}")).replace('\n', "\r\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_that_breaks_while_a_folder_opens_loses_no_mail() {
    let server = ScriptedServer::start(vec![("", "INBOX", vec![mail("a"), mail("b")])]).await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    assert_eq!(mailbox.list(FolderRole::Inbox).len(), 2);

    server.deliver("INBOX", mail("c"));
    server.break_next_opening();
    let broken = MailSynchronizer::new(mailbox.store.clone(), Arc::new(NoIntake))
        .synchronize(&mailbox.account, &mailbox.credential)
        .await;

    assert!(broken.is_err(), "{broken:?}");
    assert_eq!(mailbox.list(FolderRole::Inbox).len(), 2);
    // Only the new one is news.
    assert_eq!(mailbox.synchronize().await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_that_gmail_keeps_only_in_all_mail_is_read_and_announced() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", Vec::new()),
        ("\\All", "[Gmail]/All Mail", vec![mail("old")]),
        ("\\Important", "[Gmail]/Important", vec![mail("old")]),
        ("\\Flagged", "[Gmail]/Starred", vec![mail("old")]),
    ])
    .await;
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    let limit = Duration::from_secs(20);
    soon("the old mail is read once", limit, || {
        mailbox.numbers() == (1, 1)
    })
    .await;

    // A filter of the user that skips the inbox.
    server.deliver("[Gmail]/All Mail", mail("ticket"));
    soon("the archived mail is news", limit, || {
        mailbox.origins.of("Subject ticket") == [Origin::New]
    })
    .await;
}
