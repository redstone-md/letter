//! What is said about mailboxes whose first answer of this run is on its way.

use std::time::Duration;

use gpui::TestAppContext;
use letter_mail::{FailureKind, SyncEvent};

use super::{tests::*, *};
use crate::shared::patience::SILENCE;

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
    });
    // However short ago the last run was.
    assert_eq!(round_of(&session, cx), (0, 12));
    let is_asked =
        |cx: &TestAppContext| session.read_with(cx, |session, _| session.is_asked_anew(&ids[0]));
    assert!(is_asked(cx));

    cx.executor()
        .advance_clock(SILENCE + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!is_asked(cx), "the fault is all that is known");

    hear(&session, answer(&ids[1]), cx);
    assert!(is_asked(cx));
    let refused = inbox(&ids[0], None, Some(FailureKind::PasswordRefused));
    hear(&session, SyncEvent::Health(refused), cx);
    assert!(!is_asked(cx), "it is a fault of this run");
}
