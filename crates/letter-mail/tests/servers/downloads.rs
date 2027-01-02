use std::time::{Duration, Instant};

use letter_mail::{Downloads, FolderRole, MailError, MimeParser, Patience, Received};

use crate::support::{Dovecot, Mailbox, Proxy, USER, letter, quick};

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

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_large_message_is_completed_when_it_is_needed() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.h.test", &heavy_letter());
    mailbox.synchronize().await;
    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let before = mailbox.store.message(id).expect("a message");
    assert!(before.state.is_partial());

    let raw = Downloads::new(mailbox.store.clone())
        .source(&mailbox.account, &mailbox.credential, id)
        .await
        .expect("the whole message");

    let after = mailbox.store.message(id).expect("a message");
    assert!(!after.state.is_partial());
    assert_eq!(after.attachments.len(), 2);
    let small = MimeParser.attached_file(&raw, 1).expect("a file");
    assert_eq!(
        (small.name.as_str(), small.data),
        ("small.pdf", b"PDF".to_vec())
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_slow_download_that_moves_is_not_cut_and_a_silent_one_is() {
    let server = Dovecot::start();
    let line = Proxy::before(server.port).await;
    let mailbox = Mailbox::new(line.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.h.test", &heavy_letter());
    mailbox.synchronize().await;
    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let patience: Patience = quick().patience;
    let downloads = Downloads::with_patience(mailbox.store.clone(), patience);
    let download = || downloads.source(&mailbox.account, &mailbox.credential, id);

    let falls_silent = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        line.fall_silent();
    };
    line.slow_down(32 * 1024);
    let (broken, ()) = tokio::join!(download(), falls_silent);
    assert!(
        matches!(broken, Err(MailError::Timeout { .. })),
        "{broken:?}"
    );

    line.slow_down(32 * 1024);
    let start = Instant::now();
    let received = Received::default();
    let (account, credential) = (&mailbox.account, &mailbox.credential);
    let download = downloads.source_counted(account, credential, id, &received);
    let half_way = async {
        tokio::time::sleep(2 * patience.silence).await;
        received.bytes()
    };
    let (raw, early) = tokio::join!(download, half_way);
    let raw = raw.expect("the whole message");
    let whole = received.bytes();
    assert!(early > 0 && early < whole && whole >= raw.len() as u64);
    assert!(start.elapsed() > 2 * patience.silence);
    assert!(raw.len() > 1024 * 1024);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn one_message_without_a_source_does_not_keep_the_others_back() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    for name in ["a", "b", "c"] {
        server.deliver(&format!("1.{name}.test"), &letter(name, name));
    }
    mailbox.synchronize().await;
    let ids: Vec<_> = mailbox
        .list(FolderRole::Inbox)
        .into_iter()
        .map(|message| message.id)
        .collect();
    server.delete("1.b");

    let mut failed = 0;
    Downloads::new(mailbox.store.clone())
        .keep_sources(&mailbox.account, &mailbox.credential, &ids, |_, _| {
            failed += 1;
        })
        .await
        .expect("a connection");

    let here = ids.iter().filter(|id| {
        let source = mailbox.store.source(**id);
        source.expect("read").is_some()
    });
    assert_eq!((here.count(), failed), (2, 1));
}
