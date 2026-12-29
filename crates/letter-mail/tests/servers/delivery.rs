use std::time::Duration;

use letter_accounts::Credential;
use letter_mail::{Address, Downloads, Draft, FolderRole, ImapConnection, MailError, Outbox};

use crate::support::{Dovecot, Mailbox, TOKEN, letter, receive_one_message};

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

    let refused =
        ImapConnection::open(&mailbox.account.imap, &Credential::Password("wrong".into())).await;
    assert_eq!(
        refused.expect_err("a refused login").to_string(),
        "the server rejected the login: Authentication failed."
    );

    // The first login creates the maildir.
    assert_eq!(mailbox.synchronize().await, 0);
    server.deliver("1.a.test", &letter("a", "First"));
    server.deliver("2.b.test", &letter("b", "Second"));
    assert_eq!(mailbox.synchronize().await, 2);

    // A letter that arrives after the watch began ends the wait, even though
    // nobody was listening at that moment.
    let watch = ImapConnection::watch_inbox(&mailbox.account.imap, &mailbox.credential)
        .await
        .expect("a watch");
    server.deliver("3.c.test", &letter("c", "Third"));
    tokio::time::timeout(Duration::from_secs(20), watch.wait_for_mail())
        .await
        .expect("the server reports the letter")
        .expect("a clean wait");
    assert_eq!(mailbox.synchronize().await, 1);

    // Local changes reach the server, and through it another device.
    let inbox = mailbox.list(FolderRole::Inbox);
    let outbox = Outbox::new(mailbox.store.clone());
    let (account, credential) = (&mailbox.account, &mailbox.credential);
    outbox
        .mark_seen(account, credential, &[inbox[0].id])
        .await
        .expect("a flag");
    outbox
        .move_message(account, credential, inbox[1].id, FolderRole::Archive)
        .await
        .expect("a move into a folder that did not exist");
    let draft = Draft {
        to: Address::parse_list("tomas@letter.test"),
        bcc: Address::parse_list("hidden@letter.test"),
        subject: "Ответ".into(),
        body: "Готово к четвергу".into(),
        ..Draft::default()
    };
    let received = tokio::spawn(receive_one_message(smtp));
    outbox
        .send(account, credential, &draft)
        .await
        .expect("a sent message");
    let raw = received.await.expect("a task").expect("an SMTP session");
    assert!(raw.contains("To: tomas@letter.test"), "{raw}");
    assert!(!raw.contains("hidden@letter.test"), "{raw}");
    // Nobody learns the name of this computer.
    let id = raw.lines().find(|line| line.starts_with("Message-ID: <"));
    let sender = account.address.rsplit('@').next().expect("a domain");
    assert!(
        id.is_some_and(|id| id.trim_end().ends_with(&format!("@{sender}>"))),
        "{raw}"
    );

    other_device.synchronize().await;
    mailbox.synchronize().await;
    for device in [&mailbox, &other_device] {
        assert_eq!(device.list(FolderRole::Inbox).len(), 2);
        assert_eq!(device.list(FolderRole::Archive).len(), 1);
        assert_eq!(device.list(FolderRole::Sent).len(), 1);
        let read = device.list(FolderRole::Inbox);
        assert_eq!(read.iter().filter(|message| message.state.seen).count(), 1);
    }
    let filed = other_device.list(FolderRole::Sent)[0].id;
    let filed = Downloads::new(other_device.store.clone())
        .source(account, credential, filed)
        .await
        .expect("the copy on the server");
    let filed = String::from_utf8_lossy(&filed);
    assert!(filed.contains("tomas@letter.test") && !filed.contains("hidden@letter.test"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_token_opens_the_mailbox_and_a_refused_one_ends_the_login() {
    let server = Dovecot::start();
    let endpoint = Mailbox::new(server.port, 1).account.imap;
    let login = |token: &str| {
        let credential = Credential::AccessToken(token.into());
        let endpoint = endpoint.clone();
        async move { ImapConnection::open(&endpoint, &credential).await }
    };

    login(TOKEN).await.expect("a session").close().await;

    let refused = tokio::time::timeout(Duration::from_secs(20), login("expired"))
        .await
        .expect("an answer");
    assert!(
        matches!(refused, Err(MailError::Authentication(_))),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_message_can_be_moved_again_before_its_new_folder_was_read() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Hasty"));
    mailbox.synchronize().await;
    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let outbox = Outbox::new(mailbox.store.clone());
    let (account, credential) = (&mailbox.account, &mailbox.credential);

    for role in [FolderRole::Trash, FolderRole::Inbox] {
        outbox
            .move_message(account, credential, id, role)
            .await
            .expect("a move");
    }
    outbox
        .mark_seen(account, credential, &[id])
        .await
        .expect("a flag");

    let other_device = Mailbox::new(server.port, 1);
    for device in [&mailbox, &other_device] {
        device.synchronize().await;
        assert!(device.list(FolderRole::Trash).is_empty());
        let inbox = device.list(FolderRole::Inbox);
        assert_eq!(inbox.len(), 1);
        assert!(inbox[0].state.seen);
    }
}
