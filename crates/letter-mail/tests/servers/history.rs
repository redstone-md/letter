use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{FolderRole, Origin, ReadStage, SyncEvent};

use crate::support::{Dovecot, MailLayout, Mailbox, PASSWORD, Proxy, USER, letter, quick, soon};

const LIMIT: Duration = Duration::from_secs(60);

/// A message of an mbox file, received at `date`. Only the first is unread.
fn filed(number: usize, date: DateTime<Utc>) -> String {
    let status = if number == 0 { "O" } else { "RO" };
    let envelope = date.format("%a %b %e %H:%M:%S %Y");
    format!(
        "From tomas@letter.test {envelope}\nReceived: from mx.letter.test (mx.letter.test \
         [192.0.2.7])\n\tby mail.letter.test; {date}\nFrom: Tomas <tomas@letter.test>\n\
         To: {USER}\nMessage-ID: <{number}@letter.test>\nDate: {date}\nSubject: Number \
         {number}\nStatus: {status}\n\nBody of {number}\n\n",
        date = date.to_rfc2822()
    )
}

/// Oldest first, the newest an hour old.
fn many(count: usize, apart: TimeDelta) -> impl Iterator<Item = String> {
    let newest = Utc::now() - TimeDelta::hours(1);
    (0..count).map(move |number| filed(number, newest - apart * (count - 1 - number) as i32))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_hundred_and_twenty_thousand_messages_are_read_across_interruptions() {
    const MESSAGES: usize = 120_000;
    let server = Dovecot::with(MailLayout::Mbox, "");
    // One in forty minutes: nine years.
    server.fill_inbox(many(MESSAGES, TimeDelta::minutes(40)));
    let line = Proxy::before(server.port).await;
    let mailbox = Mailbox::new(line.port, 1);
    let mut pace = quick();
    // Dovecot has to index the file first.
    pace.patience.command = Duration::from_secs(60);
    pace.patience.silence = Duration::from_secs(60);
    let long = Duration::from_secs(1200);

    // The line breaks in the middle, and the program is closed after that.
    line.break_after(20 * 1024 * 1024);
    let running = mailbox.start(PASSWORD, pace.clone());
    soon("the line breaks", long, || line.has_broken()).await;
    // Counted in the store: progress counts only mail whose text is here.
    let here = || mailbox.numbers().0;
    let at_break = here();
    soon("reading goes on", long, || here() >= at_break + 5_000).await;
    drop(running);
    let (at_close, total) = mailbox.numbers();
    assert_eq!(total, MESSAGES as u64);
    assert!(at_close < total, "{at_close} of {total}");

    let _running = mailbox.start(PASSWORD, pace);
    let whole = MESSAGES as u64;
    soon("the end is reported", long, || {
        mailbox.events.is_over(whole)
    })
    .await;
    assert_eq!(mailbox.numbers(), (whole, whole));
    for number in [0, MESSAGES / 2, MESSAGES - 1] {
        let placed = mailbox.origins.of(&format!("Number {number}"));
        assert!(!placed.is_empty() && placed.iter().all(|origin| *origin == Origin::History));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn recent_mail_is_read_whole_and_old_mail_by_its_headers() {
    let server = Dovecot::with(MailLayout::Mbox, "");
    server.fill_inbox(many(600, TimeDelta::days(1)));
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("everything is here", LIMIT, || {
        mailbox.numbers() == (600, 600) && mailbox.events.is_over(600)
    })
    .await;

    let body = |rank: usize| {
        let listed = mailbox.list(FolderRole::Inbox);
        let id = listed[rank].id;
        mailbox.store.message(id).expect("a message").body
    };
    assert_eq!(body(0), "Body of 599");
    assert_eq!(body(80), "Body of 519");
    assert_eq!(body(300), "");
    // Unread, so its text belongs to the pile, whatever its age.
    assert_eq!(body(599), "Body of 0");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn of_a_long_old_message_the_beginning_and_the_end_are_read() {
    let lines: String = (0..8000)
        .map(|line| format!("Line {line} of the report\n"))
        .collect();
    let date = Utc::now() - TimeDelta::days(200);
    let parts = format!(
        "MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=outer\n\n--outer\n\
         Content-Type: multipart/alternative; boundary=inner\n\n--inner\n\
         Content-Type: text/plain; charset=utf-8\n\n{lines}\n--inner\n\
         Content-Type: text/html\n\n<p>Designed</p>\n--inner--\n--outer\n\
         Content-Type: text/plain\nContent-Disposition: attachment\n\nA file\n--outer--\n\n"
    );
    let message = filed(0, date).replace("\n\nBody of 0\n\n", &format!("\n{parts}"));
    let server = Dovecot::with(MailLayout::Mbox, "");
    server.fill_inbox(std::iter::once(message));
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the message is here", LIMIT, || mailbox.events.is_over(1)).await;

    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let message = mailbox.store.message(id).expect("a message");
    assert_eq!(message.state.stage, ReadStage::Excerpt);
    assert_eq!(message.subject, "Number 0");
    assert!(message.body.starts_with("Line 0 of the report\n"));
    assert!(
        message
            .body
            .trim_end()
            .ends_with("\nLine 7999 of the report")
    );
    assert!(!message.body.contains("Line 1000 "));
}

/// The styles of a designed mail fill an excerpt and leave no word of the text.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_designed_message_is_read_whole_at_the_first_look() {
    let styles = "td.card { padding: 0 16px; color: #202124; }\n".repeat(1400);
    let html = format!(
        "<html><head><style>\n{styles}</style></head><body><p>Your server will be \
         suspended.</p></body></html>\n"
    );
    let head = "MIME-Version: 1.0\nContent-Type: text/html; charset=utf-8\n\n";
    let date = Utc::now() - TimeDelta::days(200);
    let message = filed(0, date).replace("\n\nBody of 0\n\n", &format!("\n{head}{html}\n"));
    assert!(message.len() > 60_000);
    let server = Dovecot::with(MailLayout::Mbox, "");
    server.fill_inbox(std::iter::once(message));
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the message is here", LIMIT, || mailbox.events.is_over(1)).await;

    let id = mailbox.list(FolderRole::Inbox)[0].id;
    let message = mailbox.store.message(id).expect("a message");
    assert_eq!(message.state.stage, ReadStage::Complete);
    assert!(message.body.contains("Your server will be suspended."));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_folder_that_the_server_built_anew_is_read_again_without_alerts() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    let _running = mailbox.start(PASSWORD, quick());
    soon("the inbox answers", LIMIT, || {
        mailbox.health.of("INBOX").is_some()
    })
    .await;
    server.deliver("1.a.test", &letter("a", "Known"));
    soon("the mail is here", LIMIT, || {
        mailbox.origins.of("Known") == [Origin::New]
    })
    .await;

    let before = mailbox.list(FolderRole::Inbox).remove(0);
    server.renew_inbox();
    let renewed = Utc::now();
    soon("the folder is compared again", LIMIT, || {
        let covered = mailbox.store.coverage(&mailbox.account.id);
        covered.expect("a coverage").iter().any(|folder| {
            folder.folder == before.folder && folder.remote.compared_at > Some(renewed)
        })
    })
    .await;
    let after = mailbox.list(FolderRole::Inbox);
    assert_eq!(after.len(), 1);
    assert_eq!(
        (after[0].id, after[0].state.uid),
        (before.id, before.state.uid)
    );
    assert_eq!(mailbox.origins.of("Known"), [Origin::New]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn history_pauses_at_the_daily_limit_and_new_mail_still_comes() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    for number in 0..5 {
        server.deliver_to(".Trash", &format!("{number}.o.test"), &letter("o", "Old"));
    }
    let mailbox = Mailbox::new(server.port, 1);
    let pace = letter_mail::Pace {
        daily_bytes: 1,
        // The watching connection reports new mail, not the next question.
        inbox: Duration::from_secs(60),
        ..quick()
    };
    let _running = mailbox.start(PASSWORD, pace);
    soon("the pause is told", LIMIT, || {
        let is_pause = |event: &SyncEvent| matches!(event, SyncEvent::HistoryPaused { until, .. } if *until > Utc::now());
        mailbox.events.count(is_pause) == 1
    })
    .await;

    server.deliver("1.n.test", &letter("n", "News"));
    soon("new mail is read", LIMIT, || {
        mailbox.origins.of("News") == [Origin::New]
    })
    .await;
    assert!(mailbox.origins.of("Old").is_empty());
}
