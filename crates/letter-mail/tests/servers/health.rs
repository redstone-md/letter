use std::time::Duration;

use chrono::{TimeDelta, Utc};
use letter_mail::{AccountState, FailureKind, FolderRole, Origin, SyncEvent};

use crate::support::{Dovecot, MailLayout, Mailbox, PASSWORD, Proxy, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_folder_that_cannot_be_opened_does_not_stop_the_others() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    // The first login creates the maildir.
    mailbox.synchronize().await;
    server.add_closed_folder("Closed");
    server.deliver("1.a.test", &letter("a", "In the inbox"));
    server.deliver_to(".Trash", "2.b.test", &letter("b", "In the trash"));

    let _running = mailbox.start(PASSWORD, quick());

    let closed = || {
        mailbox
            .health
            .of("Closed")
            .and_then(|folder| folder.failure)
    };
    soon("the folder is reported", LIMIT, || closed().is_some()).await;
    assert_eq!(
        closed().expect("a failure").kind,
        FailureKind::FolderRefused
    );
    soon("the other folders are read", LIMIT, || {
        mailbox.list(FolderRole::Inbox).len() == 1 && mailbox.list(FolderRole::Trash).len() == 1
    })
    .await;
    soon("the account is current", LIMIT, || {
        AccountState::of(&mailbox.health.all(), mailbox.events.progress(), Utc::now())
            == AccountState::Current
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_that_a_rule_moves_to_a_new_folder_is_found_there() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &letter("a", "The invoice"));
    let mut pace = quick();
    // Nothing but the mail that left asks for the folders again.
    pace.others = Duration::from_secs(3600);
    let _running = mailbox.start(PASSWORD, pace);
    soon("the mail is in the inbox", LIMIT, || {
        mailbox.list(FolderRole::Inbox).len() == 1
    })
    .await;

    server.move_to_new_folder("1.a.test", "Hosting");

    soon("the mail is in the new folder", LIMIT, || {
        let moved = mailbox.list(FolderRole::Other);
        moved.iter().any(|mail| mail.state.uid.is_some())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_silent_server_is_not_read_after_two_minutes_and_comes_back_by_itself() {
    let server = Dovecot::start();
    let line = Proxy::before(server.port).await;
    let mailbox = Mailbox::new(line.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    let inbox = || mailbox.health.of("INBOX");
    soon("the inbox answers", LIMIT, || inbox().is_some()).await;

    line.fall_silent();
    soon("the silence is noticed", LIMIT, || {
        inbox().is_some_and(|inbox| inbox.failure.is_some())
    })
    .await;
    // The program goes on trying. The state follows from the clock alone.
    tokio::time::sleep(Duration::from_secs(4)).await;
    let failed = inbox()
        .and_then(|inbox| inbox.failing_since)
        .expect("a time");
    let state = |later| AccountState::of(&mailbox.health.all(), None, failed + later);
    assert!(matches!(
        state(TimeDelta::seconds(110)),
        AccountState::Waiting {
            reason: FailureKind::Timeout,
            ..
        }
    ));
    assert!(matches!(
        state(TimeDelta::seconds(120)),
        AccountState::NotRead {
            since: Some(_),
            reason: FailureKind::Timeout
        }
    ));

    server.deliver("1.a.test", &letter("a", "Meanwhile"));
    line.recover();
    soon("the account comes back", LIMIT, || {
        inbox().is_some_and(|inbox| inbox.failure.is_none())
            && mailbox.origins.of("Meanwhile") == [Origin::New]
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_refused_password_is_tried_again_only_after_a_long_time() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    let running = mailbox.start("wrong", quick());
    let inbox = || mailbox.health.of("INBOX").expect("a record");
    soon("the refusal", LIMIT, || {
        mailbox.health.of("INBOX").is_some()
    })
    .await;

    let refused = inbox();
    let next = refused.next_try.expect("another try");
    assert!(next > Utc::now() + TimeDelta::minutes(10));
    assert!(matches!(
        AccountState::of(&mailbox.health.all(), None, Utc::now()),
        AccountState::NotRead {
            since: None,
            reason: FailureKind::PasswordRefused
        }
    ));
    let rounds = || {
        mailbox
            .events
            .count(|event| matches!(event, SyncEvent::Started(_)))
    };
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(rounds(), 1);
    running.wake.wake();
    soon("a second try", LIMIT, || rounds() == 2).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn one_connection_does_everything_when_the_server_allows_no_other() {
    let server = Dovecot::with(
        MailLayout::Maildir,
        "protocol imap {\n  mail_max_userip_connections = 1\n}\n",
    );
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    let old: Vec<String> = (0..30).map(|number| format!("Old {number}")).collect();
    for (number, subject) in old.iter().enumerate() {
        server.deliver_to(
            ".Sent",
            &format!("{number}.a.test"),
            &letter(subject, subject),
        );
    }
    // A program that was never here before.
    let mailbox = Mailbox::new(server.port, 1);
    let mut pace = quick();
    // Listing the folders again must not count as a second connection.
    pace.renewal = Duration::from_secs(2);
    // New mail is found by watching, not by asking often.
    pace.inbox = Duration::from_secs(60);
    pace.patience.watch = Duration::from_secs(60);
    let _running = mailbox.start(PASSWORD, pace);

    soon("history is read", LIMIT, || mailbox.numbers() == (30, 30)).await;
    // Dovecot counts a closed connection for a moment.
    tokio::time::sleep(Duration::from_secs(3)).await;
    server.deliver("1.n.test", &letter("n", "News"));
    soon("new mail is read", LIMIT, || {
        mailbox.origins.of("News") == [Origin::New]
    })
    .await;
    // First its headers, then the message; both times without an alert.
    let placed = mailbox.origins.of("Old 7");
    assert!(!placed.is_empty() && placed.iter().all(|origin| *origin == Origin::History));
    let was_refused =
        |event: &SyncEvent| matches!(event, SyncEvent::Health(health) if health.failure.is_some());
    assert_eq!(mailbox.events.count(was_refused), 0);
}
