//! Runs against a real IMAP server. Start with
//! `cargo test -p letter-mail --test servers -- --ignored` as root.
#![cfg(target_os = "linux")]

mod support;

use std::{sync::Arc, time::Duration};

use letter_accounts::{Account, Endpoint, Security};
use letter_mail::{
    AcceptAll, Address, Downloads, Draft, FolderRole, ImapConnection, MailScope, MailStore,
    MailSynchronizer, MessageSummary, MimeParser, Outbox,
};
use secrecy::SecretString;
use support::{Dovecot, PASSWORD, receive_one_message};

const USER: &str = "mira@letter.test";

fn letter(id: &str, subject: &str) -> String {
    format!(
        "From: Tomas <tomas@letter.test>\nTo: {USER}\nMessage-ID: <{id}@letter.test>\n\
         Date: Sat, 26 Dec 2026 10:00:00 +0000\nSubject: {subject}\n\nBody of {subject}\n"
    )
}

/// Two attachments; the first alone exceeds what a synchronisation reads.
fn heavy_letter() -> String {
    let megabyte = format!("{}\n", "QUJD".repeat(19)).repeat(18_000);
    let file = |name: &str, data: &str| {
        format!(
            "--b\nContent-Type: application/pdf; name={name}\n\
             Content-Disposition: attachment\nContent-Transfer-Encoding: base64\n\n{data}\n"
        )
    };
    format!(
        "From: Tomas <tomas@letter.test>\nTo: {USER}\nMessage-ID: <heavy@letter.test>\n\
         Date: Sat, 26 Dec 2026 11:00:00 +0000\nSubject: Heavy\nMIME-Version: 1.0\n\
         Content-Type: multipart/mixed; boundary=b\n\n{}{}--b--\n",
        file("big.pdf", &megabyte),
        file("small.pdf", "UERG"),
    )
}

struct Mailbox {
    account: Account,
    password: SecretString,
    store: Arc<MailStore>,
}

impl Mailbox {
    fn new(imap_port: u16, smtp_port: u16) -> Self {
        let endpoint = |port| Endpoint::new("127.0.0.1", port, Security::Plain, USER);
        Self {
            account: Account::new("Mira", USER, endpoint(imap_port), endpoint(smtp_port))
                .expect("a valid account"),
            password: SecretString::from(PASSWORD),
            store: Arc::new(MailStore::in_memory().expect("a store")),
        }
    }

    async fn synchronize(&self) -> usize {
        MailSynchronizer::new(self.store.clone(), Arc::new(AcceptAll), 1.0)
            .synchronize(&self.account, &self.password)
            .await
            .expect("a synchronisation")
            .received
            .len()
    }

    fn list(&self, role: FolderRole) -> Vec<MessageSummary> {
        let account = Some(self.account.id.clone());
        self.store
            .list(&MailScope::Role { account, role }, 100)
            .expect("a list")
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_travels_between_the_server_and_the_store() {
    let server = Dovecot::start();
    let smtp = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a listener");
    let smtp_port = smtp.local_addr().expect("an address").port();
    let mailbox = Mailbox::new(server.port, smtp_port);
    let other_device = Mailbox::new(server.port, smtp_port);

    let refused = ImapConnection::open(&mailbox.account.imap, &SecretString::from("wrong")).await;
    assert_eq!(
        refused.expect_err("a refused login").to_string(),
        "the server rejected the login: Authentication failed."
    );

    // The first login creates the maildir.
    assert_eq!(mailbox.synchronize().await, 0);
    server.deliver(USER, "1.a.test", &letter("a", "First"));
    server.deliver(USER, "2.b.test", &letter("b", "Second"));
    assert_eq!(mailbox.synchronize().await, 2);

    // A letter that arrives after the watch began ends the wait, even though
    // nobody was listening at that moment.
    let watch = ImapConnection::watch_inbox(&mailbox.account.imap, &mailbox.password)
        .await
        .expect("a watch");
    server.deliver(USER, "3.c.test", &letter("c", "Third"));
    tokio::time::timeout(Duration::from_secs(20), watch.wait_for_mail())
        .await
        .expect("the server reports the letter")
        .expect("a clean wait");
    assert_eq!(mailbox.synchronize().await, 1);

    // Local changes reach the server, and through it another device.
    let inbox = mailbox.list(FolderRole::Inbox);
    let outbox = Outbox::new(mailbox.store.clone());
    let (account, password) = (&mailbox.account, &mailbox.password);
    outbox
        .mark_seen(account, password, &[inbox[0].id])
        .await
        .expect("a flag");
    outbox
        .move_message(account, password, inbox[1].id, FolderRole::Archive)
        .await
        .expect("a move into a folder that did not exist");
    let draft = Draft {
        to: Address::parse_list("tomas@letter.test"),
        subject: "Ответ".into(),
        body: "Готово к четвергу".into(),
        ..Draft::default()
    };
    let received = tokio::spawn(receive_one_message(smtp));
    outbox
        .send(account, password, &draft)
        .await
        .expect("a sent message");
    let raw = received.await.expect("a task").expect("an SMTP session");
    assert!(raw.contains("To: tomas@letter.test"), "{raw}");

    other_device.synchronize().await;
    mailbox.synchronize().await;
    for device in [&mailbox, &other_device] {
        assert_eq!(device.list(FolderRole::Inbox).len(), 2);
        assert_eq!(device.list(FolderRole::Archive).len(), 1);
        assert_eq!(device.list(FolderRole::Sent).len(), 1);
        let read = device.list(FolderRole::Inbox);
        assert_eq!(read.iter().filter(|message| message.state.seen).count(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_large_message_is_completed_when_it_is_needed() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver(USER, "1.h.test", &heavy_letter());
    mailbox.synchronize().await;
    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let before = mailbox.store.message(id).expect("a message");
    assert!(before.state.is_partial);

    let raw = Downloads::new(mailbox.store.clone())
        .source(&mailbox.account, &mailbox.password, id)
        .await
        .expect("the whole message");

    let after = mailbox.store.message(id).expect("a message");
    assert!(!after.state.is_partial);
    assert_eq!(after.attachments.len(), 2);
    let small = MimeParser.attached_file(&raw, 1).expect("a file");
    assert_eq!(
        (small.name.as_str(), small.data),
        ("small.pdf", b"PDF".to_vec())
    );
}
