use std::time::Duration;

use letter_mail::{FolderRole, Origin, SyncEvent};

use crate::support::{
    Dovecot, GARBLED, Mailbox, PASSWORD, Proxy, STRANGE_FLAGS, ScriptedServer, letter, quick, soon,
};

const LIMIT: Duration = Duration::from_secs(20);

fn mails(count: usize) -> Vec<String> {
    (0..count)
        .map(|number| letter(&format!("m{number}"), "Old").replace('\n', "\r\n"))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_cannot_be_read_does_not_keep_the_history_of_others_waiting() {
    let mut garbled = mails(600);
    garbled[0] = garbled[0].replacen("Subject", &format!("{GARBLED}\r\nSubject"), 1);
    let server = ScriptedServer::start(vec![
        ("", "INBOX", Vec::new()),
        ("", "Garbled", garbled),
        ("", "Sound", mails(5)),
    ])
    .await;
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());

    soon("the history of all is over", LIMIT, || {
        mailbox.events.progress() == Some((605, 605))
    })
    .await;
    // The end was not told before everything else was read.
    assert_eq!(mailbox.numbers(), (604, 605));
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_with_flags_that_cannot_be_read_is_there_and_is_news() {
    let server = ScriptedServer::start(vec![("", "INBOX", mails(1))]).await;
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the old mail is here", LIMIT, || {
        mailbox.numbers() == (1, 1)
    })
    .await;

    let ticket = letter("t", "Ticket").replace('\n', "\r\n");
    let strange = format!("{STRANGE_FLAGS}\r\nSubject");
    server.deliver("INBOX", ticket.replacen("Subject", &strange, 1));
    soon("the ticket is announced", LIMIT, || {
        mailbox.origins.of("Ticket") == [Origin::New]
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_closes_later_does_not_leave_the_account_catching_up() {
    let server =
        ScriptedServer::start(vec![("", "INBOX", mails(1)), ("", "Closed", mails(600))]).await;
    let mailbox = Mailbox::new(server.port, 1);
    // One look reads the newest messages only.
    mailbox.synchronize().await;
    let (read, total) = mailbox.numbers();
    assert!(read < total);

    server.close_folder("Closed");
    let _running = mailbox.start(PASSWORD, quick());
    let progress = |event: &SyncEvent| matches!(event, SyncEvent::Progress { read, total, .. } if read < total);
    soon("the missing mail is told", LIMIT, || {
        mailbox.events.count(progress) > 0
    })
    .await;
    soon("the end is told", LIMIT, || {
        mailbox.events.progress() == Some((total, total))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn new_inbox_mail_does_not_wait_for_a_backlog_elsewhere() {
    let server = Dovecot::start();
    let line = Proxy::before(server.port).await;
    let mailbox = Mailbox::new(line.port, 1);
    mailbox.synchronize().await;
    // Newsletters that a filter sorted while the program was closed.
    let ballast = "Forty bytes of advertisement, line by line\n".repeat(1000);
    for number in 0..300 {
        let raw = letter(&format!("n{number}"), "Advert") + &ballast;
        server.deliver_to(".Trash", &format!("{number}.n.test"), &raw);
    }
    line.slow_down(64 * 1024);
    let _running = mailbox.start(PASSWORD, quick());
    let adverts = || mailbox.list(FolderRole::Trash).len();
    soon("the backlog is being read", LIMIT, || adverts() > 0).await;

    server.deliver("1.t.test", &letter("t", "Ticket"));
    soon("the ticket is announced", LIMIT, || {
        mailbox.origins.of("Ticket") == [Origin::New]
    })
    .await;
    assert!(adverts() < 200, "{} adverts came first", adverts());
    line.recover();
    soon("the backlog is read as well", LIMIT, || adverts() == 300).await;
    // The last ones are placed a moment after they are listed.
    let placed = || mailbox.origins.of("Advert").len();
    soon("the backlog is placed", LIMIT, || placed() >= 300).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(placed(), 300, "an advert was announced twice");
    let is_new = |origin: &Origin| *origin == Origin::New;
    assert!(mailbox.origins.of("Advert").iter().all(is_new));
}
