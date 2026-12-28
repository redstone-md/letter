use std::sync::Arc;

use letter_mail::{Filing, FolderRole, OutboxLog, OutgoingState, PostRoom};
use letter_work::WorkStore;

use crate::support::{
    CUT, Dovecot, END, Mailbox, PASSWORD, ScriptedServer, SmtpSink, at_once, credentials, draft,
    entry,
};

async fn run(mailbox: &Mailbox, log: &Arc<WorkStore>) {
    // A new one each time, as after a restart.
    let room = PostRoom::new(mailbox.store.clone(), log.clone());
    let credentials = credentials(&mailbox.account, PASSWORD);
    let accounts = std::slice::from_ref(&mailbox.account);
    room.run(accounts, &credentials).await.expect("a run");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unclear_message_that_stands_in_sent_was_sent() {
    let imap = ScriptedServer::start(vec![
        ("", "INBOX", Vec::new()),
        ("\\Sent", "[Gmail]/Sent Mail", Vec::new()),
    ])
    .await;
    let smtp = SmtpSink::start().await;
    smtp.answer(END, CUT);
    let mailbox = Mailbox::new(imap.port, smtp.port);
    mailbox.synchronize().await;
    let log = Arc::new(WorkStore::in_memory().expect("a store"));
    let room = PostRoom::new(mailbox.store.clone(), log.clone());
    let posted = room.post(&mailbox.account, &draft(), at_once());
    let id = posted.expect("an entry");

    run(&mailbox, &log).await;
    assert_eq!(entry(&log, id).state, OutgoingState::Unclear);

    imap.deliver("[Gmail]/Sent Mail", smtp.taken()[0].text.clone());
    run(&mailbox, &log).await;

    assert_eq!(entry(&log, id).state, OutgoingState::Sent);
    assert_eq!(mailbox.list(FolderRole::Sent).len(), 1);
    assert_eq!(smtp.taken().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_sent_message_gets_one_copy_even_after_a_crash() {
    let imap = Dovecot::start();
    let smtp = SmtpSink::start().await;
    let mailbox = Mailbox::new(imap.port, smtp.port);
    mailbox.synchronize().await;
    let log = Arc::new(WorkStore::in_memory().expect("a store"));
    let room = PostRoom::new(mailbox.store.clone(), log.clone());
    let posted = room.post(&mailbox.account, &draft(), at_once());
    let id = posted.expect("an entry");

    run(&mailbox, &log).await;
    assert_eq!(entry(&log, id).filing, Filing::Done);
    // The program ended before it wrote down that the copy exists.
    log.filed(id, Filing::Waiting).expect("a log");
    run(&mailbox, &log).await;
    assert_eq!(entry(&log, id).filing, Filing::Done);

    // Only the copy on this computer names the blind copies.
    let kept = mailbox.list(FolderRole::Sent)[0].id;
    let kept = mailbox.store.source(kept).expect("a store");
    let kept = String::from_utf8(kept.expect("a source")).expect("text");
    assert!(kept.starts_with("Bcc: hidden@example.net\r\n"), "{kept}");
    let sent = imap.sources(".Sent");
    assert_eq!(sent.len(), 1);
    assert!(!sent[0].contains("hidden@example.net"), "{}", sent[0]);
    let other_device = Mailbox::new(imap.port, smtp.port);
    for device in [&mailbox, &other_device] {
        device.synchronize().await;
        assert_eq!(device.list(FolderRole::Sent).len(), 1);
    }
    assert_eq!(smtp.taken().len(), 1);
}
