//! Messages that the server lists and cannot deliver.

use std::time::Duration;

use letter_core::Gap;
use letter_mail::{FolderRole, Origin};

use crate::support::{
    Dovecot, GARBLED_BODY, Mailbox, PASSWORD, ScriptedServer, letter, quick, soon,
};

const LIMIT: Duration = Duration::from_secs(60);

fn subjects(mailbox: &Mailbox) -> Vec<String> {
    let mut subjects: Vec<String> = mailbox
        .list(FolderRole::Inbox)
        .into_iter()
        .map(|message| message.subject)
        .collect();
    subjects.sort();
    subjects
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn one_broken_old_message_does_not_keep_the_others_from_being_read() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    // The first login creates the maildir.
    mailbox.synchronize().await;
    for number in 0..100 {
        let subject = format!("Number {number}");
        server.deliver(&format!("{number:03}.o.test"), &letter(&subject, &subject));
    }
    server.set_readable("097", false);

    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the end is told", LIMIT, || {
        mailbox.events.progress() == Some((100, 100))
    })
    .await;
    assert_eq!(mailbox.numbers(), (99, 100));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_broken_new_message_is_shown_as_such_until_it_can_be_read() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "First"));
    server.deliver("2.b.test", &letter("b", "Broken"));
    server.deliver("3.c.test", &letter("c", "Ticket"));
    server.set_readable("2.b", false);
    let running = mailbox.start(PASSWORD, quick());
    soon("everything has a row", LIMIT, || {
        subjects(&mailbox) == ["", "First", "Ticket"]
    })
    .await;
    soon("all of them are placed as news", LIMIT, || {
        ["", "First", "Ticket"]
            .iter()
            .all(|subject| mailbox.origins.of(subject) == [Origin::New])
    })
    .await;
    let listed = mailbox.list(FolderRole::Inbox);
    let broken = listed.iter().find(|message| message.subject.is_empty());
    let id = broken.expect("a row that stands for it").id;
    let content = mailbox.store.content(id).expect("a content");
    assert_eq!(content.gaps, [Gap::Unreadable]);
    soon("the inbox counts as read", LIMIT, || {
        let inbox = mailbox.health.of("INBOX");
        inbox.is_some_and(|inbox| inbox.failure.is_none())
    })
    .await;
    drop(running);

    server.set_readable("2.b", true);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the message takes its place", LIMIT, || {
        subjects(&mailbox) == ["Broken", "First", "Ticket"]
            && mailbox.origins.of("Broken") == [Origin::New]
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_single_synchronisation_reads_around_a_broken_message() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "Broken"));
    server.deliver("2.b.test", &letter("b", "Ticket"));
    server.set_readable("1.a", false);

    assert_eq!(mailbox.synchronize().await, 2);
    assert_eq!(subjects(&mailbox), ["", "Ticket"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_whose_body_is_garbled_shows_its_headers_beside_the_others() {
    let server = ScriptedServer::start(vec![("", "INBOX", Vec::new())]).await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    let raw = |id: &str, subject: &str| letter(id, subject).replace('\n', "\r\n");
    let garbled = raw("g", "Garbled").replacen("Subject", &format!("{GARBLED_BODY}\r\nSubject"), 1);
    for mail in [raw("a", "Ticket"), garbled, raw("b", "Ticket2")] {
        server.deliver("INBOX", mail);
    }
    let _running = mailbox.start(PASSWORD, quick());
    let expected = ["Garbled", "Ticket", "Ticket2"];
    soon("all three are announced", LIMIT, || {
        subjects(&mailbox) == expected
            && expected
                .iter()
                .all(|subject| mailbox.origins.of(subject) == [Origin::New])
    })
    .await;
}
