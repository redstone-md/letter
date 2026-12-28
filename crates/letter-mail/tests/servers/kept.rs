use letter_mail::{Downloads, FolderRole, Outbox};

use crate::support::{Dovecot, Mailbox, letter};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn undecided_mail_that_the_provider_deleted_stays_and_can_be_put_back() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Undecided"));
    mailbox.synchronize().await;
    let before = mailbox.list(FolderRole::Inbox).remove(0);
    let (account, credential) = (&mailbox.account, &mailbox.credential);
    let kept = Downloads::new(mailbox.store.clone())
        .source(account, credential, before.id)
        .await
        .expect("the source");

    server.empty_inbox();
    mailbox.synchronize().await;
    let alone = mailbox.list(FolderRole::Inbox);
    assert_eq!(alone.len(), 1);
    assert_eq!((alone[0].id, alone[0].state.uid), (before.id, None));
    let opened = mailbox.store.message(before.id).expect("the message");
    assert!(opened.body.contains("Body of Undecided"), "{}", opened.body);

    // Mail to oneself may be a copy of sent mail, which names its blind copies.
    let own_copy = [b"Bcc: hidden@example.net\r\n", kept.as_slice()].concat();
    Outbox::new(mailbox.store.clone())
        .restore_to_inbox(account, credential, &own_copy)
        .await
        .expect("a restored message");
    mailbox.synchronize().await;

    let after = mailbox.list(FolderRole::Inbox);
    assert_eq!(after.len(), 1);
    // The same row and the same key: cases and decisions hold on to them.
    assert_eq!((after[0].id, &after[0].key), (before.id, &before.key));
    assert!(after[0].state.uid.is_some() && after[0].state.uid != before.state.uid);
    assert!(!after[0].state.seen);
    let restored = server.sources("");
    assert_eq!(restored.len(), 1);
    assert!(!restored[0].contains("hidden@example.net"));
}
