//! What is said about mailboxes whose first answer of this run is on its way.

use std::time::Duration;

use gpui::TestAppContext;
use letter_mail::{FailureKind, SyncEvent};

use super::{tests::*, *};
use crate::{session::attention::Claim, shared::patience::SILENCE};

#[gpui::test]
fn what_the_last_run_knew_is_no_answer_and_no_fault_until_silence(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    let now = Utc::now();
    session.update(cx, |session, cx| {
        let boxes = &mut session.health.mailboxes;
        for id in &ids[1..] {
            boxes.insert(id.clone(), read_at(id, Some(now)));
        }
        let dead = inbox(&ids[0], None, Some(FailureKind::Timeout));
        boxes.insert(ids[0].clone(), Mailbox::new(vec![dead], now));
        session.await_answers(ids.clone(), cx);
        session.attention.closed_since = Some(now);
    });
    // However short ago the last run was.
    assert_eq!(round_of(&session, cx), (0, 12));
    let is_asked =
        |cx: &TestAppContext| session.read_with(cx, |session, _| session.is_asked_anew(&ids[0]));
    assert!(is_asked(cx));
    let claim = |cx: &mut TestAppContext| {
        session.update(cx, |session, _| {
            session.attention.is_read = true;
            // The sample mail has cases, which would be said instead.
            session.attention.board = Default::default();
            session.claim()
        })
    };
    assert!(matches!(claim(cx), Some(Claim::WasClosed { .. })));

    cx.executor()
        .advance_clock(SILENCE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!is_asked(cx), "the fault is all that is known");
    assert!(matches!(claim(cx), Some(Claim::NotRead { .. })));

    hear(&session, answer(&ids[1]), cx);
    assert!(is_asked(cx));
    let refused = inbox(&ids[0], None, Some(FailureKind::PasswordRefused));
    hear(&session, SyncEvent::Health(refused), cx);
    assert!(!is_asked(cx), "it is a fault of this run");
}

#[gpui::test]
fn the_line_stays_with_older_mail_while_mail_is_judged_in_between(cx: &mut TestAppContext) {
    let (session, ids) = twelve(cx);
    session.update(cx, |session, _| {
        let mailbox = session.health.mailboxes.get_mut(&ids[0]);
        let mailbox = mailbox.expect("a mailbox");
        *mailbox = read_at(&ids[0], Some(Utc::now()));
        mailbox.progress = Some(Progress {
            read: 5,
            total: 90,
            is_over: false,
        });
        session.attention.judging.tell(80);
        let kind = |spoken| headline(session, spoken).map(|work| work.kind);
        assert_eq!(kind(None), Some(Kind::Judging));
        assert_eq!(kind(Some(Kind::History)), Some(Kind::History));
        assert_eq!(kind(Some(Kind::Judging)), Some(Kind::Judging));
        session.health.mailboxes.clear();
        let kind = |spoken| headline(session, spoken).map(|work| work.kind);
        assert_eq!(kind(Some(Kind::History)), Some(Kind::Judging));
    });
}
