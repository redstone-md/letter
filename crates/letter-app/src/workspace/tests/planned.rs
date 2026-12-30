//! Letters that go out at a time that the user chose.

use chrono::{SubsecRound as _, TimeDelta, Utc};
use letter_mail::{Address, Draft, Outgoing, SendPlan};

use super::*;
use crate::{
    session::writing::{Leaving, Letter, Sending, Slot},
    shared::zone::local_zone,
};

fn unsent(session: &Session) -> Vec<Outgoing> {
    session.services.dispatch.unsent().expect("the outbox")
}

#[gpui::test]
fn a_planned_letter_is_no_trouble_and_keeps_its_time_when_taken_back(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle(&session, cx);
    let plan = SendPlan {
        at: (Utc::now() + TimeDelta::days(2)).trunc_subsecs(0),
        time_zone: local_zone(),
    };
    session.update(cx, |session, cx| {
        let letter = Letter {
            account: session.accounts[0].id.clone(),
            answers: None,
            draft: Draft {
                to: Address::parse_list("ann@example.org"),
                subject: "Offer".into(),
                body: "Four hundred.".into(),
                ..Draft::default()
            },
            files: Vec::new(),
            follow_up: None,
            plan: Some(plan),
        };
        session.post(letter, Slot::default(), Sending::NewMail, cx, |_, _| {});
    });
    settle(&session, cx);
    let id = session.read_with(cx, |session, _| {
        let waiting = unsent(session);
        assert_eq!(waiting[0].content.plan.map(|plan| plan.at), Some(plan.at));
        assert_eq!(Leaving::of(&waiting[0]), Leaving::Planned(plan));
        assert!(session.stuck_letters().is_empty());
        waiting[0].id
    });

    let later = SendPlan {
        at: plan.at + TimeDelta::days(1),
        ..plan
    };
    session.update(cx, |session, cx| {
        session.plan_letter(id, later, false, cx, |is_doubted, _| assert!(!is_doubted));
    });
    settle(&session, cx);
    session.update(cx, |session, cx| {
        assert_eq!(unsent(session)[0].content.send_after, later.at);
        session.recall(id, cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert!(unsent(session).is_empty(), "nothing goes out from a draft");
        assert!(session.writing.in_composer.is_some());
    });
    // The time is still chosen, and the letter goes back with it.
    for keys in ["secondary-shift-enter", "enter"] {
        sleep(BURST + BURST / 4);
        cx.simulate_keystrokes(keys);
        settle(&session, cx);
    }
    session.read_with(cx, |session, _| {
        let again = unsent(session)[0].content.send_after;
        assert!((again - later.at).abs() < TimeDelta::minutes(1));
    });
}
