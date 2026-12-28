use letter_mail::{Downloads, FolderRole, Outbox};

use crate::support::{Dovecot, Mailbox, letter};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_that_the_provider_deleted_can_be_put_back_into_the_inbox() {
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
    Outbox::new(mailbox.store.clone())
        .restore_to_inbox(account, credential, &kept)
        .await
        .expect("a restored message");
    mailbox.synchronize().await;

    let after = mailbox.list(FolderRole::Inbox);
    assert_eq!(after.len(), 1);
    // The same key: cases and decisions hold on to it.
    assert_eq!(after[0].key, before.key);
    assert!(after[0].state.uid.is_some() && after[0].state.uid != before.state.uid);
    assert!(!after[0].state.seen);
}
