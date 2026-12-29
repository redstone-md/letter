//! "Send later", through the outbox and to a server.

#[path = "support/post.rs"]
mod post;
#[path = "support/sink.rs"]
mod sink;

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use chrono_tz::Europe::Prague;
use letter_accounts::{Account, Endpoint, Security};
use letter_mail::{MailError, MailStore, OutgoingState, PostRoom, SendPlan};
use letter_work::WorkStore;

use post::{at_once, credentials, draft, entry};
use sink::{CUT, END, SmtpSink};

fn plan(at: DateTime<Utc>) -> SendPlan {
    SendPlan {
        at,
        time_zone: Prague,
    }
}

/// The date that a message bears.
fn date(raw: &[u8]) -> DateTime<Utc> {
    let raw = String::from_utf8_lossy(raw);
    let mut dates = raw.lines().filter_map(|line| line.strip_prefix("Date: "));
    let date = dates.next().expect("a date");
    assert!(dates.next().is_none());
    DateTime::parse_from_rfc2822(date).expect("a date").to_utc()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_letter_for_later_waits_bears_its_time_and_can_be_moved() {
    let server = SmtpSink::start().await;
    let endpoint = |port| Endpoint::new("127.0.0.1", port, Security::Plain, "me@example.com");
    let account = Account::new("Me", "me@example.com", endpoint(1), endpoint(server.port))
        .expect("an account");
    let log = Arc::new(WorkStore::in_memory().expect("a store"));
    let store = Arc::new(MailStore::in_memory().expect("a store"));
    let room = PostRoom::new(store, log.clone());
    let credentials = credentials(&account, "secret");
    let run = async || {
        let accounts = std::slice::from_ref(&account);
        room.run(accounts, &credentials).await.expect("a run")
    };

    let monday: DateTime<Utc> = "2100-01-04T08:00:00Z".parse().expect("a date");
    let id = room
        .post_later(&account, &draft(), at_once(), plan(monday))
        .expect("an entry");
    assert_eq!(run().await, Some(monday));
    let kept = entry(&log, id).content;
    assert_eq!(kept.plan, Some(plan(monday)));
    assert_eq!(date(&kept.mail.raw), monday);

    let friday = monday + TimeDelta::days(4);
    room.plan(id, plan(friday)).expect("another time");
    assert_eq!(run().await, Some(friday));
    assert_eq!(date(&entry(&log, id).content.mail.raw), friday);
    assert!(server.taken().is_empty());

    // "Send now". The server hangs up after the text.
    server.answer(END, CUT);
    room.release(id, Utc::now()).expect("a release");
    run().await;
    let sent = entry(&log, id);
    assert_eq!(
        (sent.state, sent.content.plan),
        (OutgoingState::Unclear, None)
    );
    assert!((Utc::now() - date(&sent.content.mail.raw)).num_seconds() < 60);
    assert_eq!(server.taken().len(), 1);

    // It may have arrived, so the second one is the same.
    server.answer(END, "250 taken");
    let soon = Utc::now() - TimeDelta::minutes(5);
    let refused = room.plan(id, plan(soon));
    assert!(matches!(refused, Err(MailError::MayHaveArrived(doubted)) if doubted == id));
    run().await;
    assert_eq!(server.taken().len(), 1, "not without a word of the user");
    room.plan_again(id, plan(soon)).expect("another time");
    run().await;
    let taken = server.taken();
    assert_eq!(taken[0].text, taken[1].text);
    assert_eq!(entry(&log, id).state, OutgoingState::Sent);
    let refused = room.plan_again(id, plan(friday));
    assert!(matches!(refused, Err(MailError::TooLate(sent)) if sent == id));
}
