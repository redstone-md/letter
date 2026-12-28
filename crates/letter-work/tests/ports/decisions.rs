//! Decisions are only ever added, and the latest one that stands counts.

use crate::support::*;
use letter_attention::{
    Act, AnswerWay, DecidedBy, Decision, History, Ledger, NewDecision, ObjectKind, Organisation,
    OrganisationId, OwnObject, Target, TextKey,
};

fn decision(act: Act, target: Target) -> NewDecision {
    NewDecision {
        by: DecidedBy::You,
        act,
        target,
    }
}

fn act(found: Option<Decision>) -> Option<Act> {
    found.map(|decision| decision.content.act)
}

#[test]
fn undo_brings_back_the_earlier_decision() {
    let store = store();
    let target = Target::Sender("news@shop.example".into());
    store
        .decide(hour(0), &decision(Act::Quiet, target.clone()))
        .expect("decide");
    let spam = store
        .decide(hour(1), &decision(Act::Spam, target.clone()))
        .expect("decide");
    let again = store
        .decide(hour(1), &decision(Act::Spam, target.clone()))
        .expect("decide");
    assert_eq!(spam, again, "a repeated write is one decision");
    assert_eq!(act(store.decision(&target).expect("read")), Some(Act::Spam));

    store.undo(spam, hour(2)).expect("undo");
    store.undo(spam, hour(3)).expect("undo again");

    assert_eq!(
        act(store.decision(&target).expect("read")),
        Some(Act::Quiet)
    );
    let journal = store.journal(10).expect("journal");
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[0].undone_at, Some(hour(2)));
}

#[test]
fn a_decision_holds_for_exactly_the_same_text() {
    let store = store();
    let mut mail = seen(1, hour(0));
    mail.prints = vec![print("plain"), print("html")];
    store.record(&mail).expect("record");
    let keys =
        |names: &[&str]| Target::Text(names.iter().map(|name| TextKey((*name).into())).collect());
    store
        .decide(hour(1), &decision(Act::Quiet, keys(&["plain", "html"])))
        .expect("decide");

    let of = |names| act(store.decision(&keys(names)).expect("read"));
    assert_eq!(of(&["html", "plain"]), Some(Act::Quiet));
    assert_eq!(
        of(&["plain"]),
        None,
        "the other part may say something else"
    );

    store
        .decide(
            hour(2),
            &decision(Act::AlwaysForward, keys(&["html", "plain"])),
        )
        .expect("decide");
    let about = store.text_decisions(&host()).expect("read");
    assert_eq!(about.len(), 1);
    assert_eq!(about[0].content.act, Act::AlwaysForward);
    let other = store.text_decisions(&organisation("other.example"));
    assert!(other.expect("read").is_empty());
}

#[test]
fn an_organisation_keeps_what_the_user_said_when_it_is_joined() {
    let store = store();
    let desk = OrganisationId::new("abuse-desk.example");
    let saved = Organisation {
        id: desk.clone(),
        name: "Abuse Desk".into(),
        domains: vec!["abuse-desk.example".into()],
        is_important: true,
        may_wake: false,
        sends_infrastructure: false,
        panel: Some("https://panel.host.example".into()),
        answer_way: AnswerWay::Panel,
    };
    store.save_organisation(&saved).expect("save");
    assert_eq!(
        store.organisation("abuse-desk.example").expect("read"),
        Some(saved)
    );
    store
        .decide(hour(0), &decision(Act::Pin, Target::Organisation(desk)))
        .expect("decide");

    let host = OrganisationId::new("host.example");
    store
        .join_domain(&host, "abuse-desk.example")
        .expect("join");
    store
        .join_domain(&host, "abuse-desk.example")
        .expect("join again");

    let joined = store
        .organisation("abuse-desk.example")
        .expect("read")
        .expect("found");
    assert!(joined.is_important);
    assert_eq!(joined.panel.as_deref(), Some("https://panel.host.example"));
    assert_eq!(joined.answer_way, AnswerWay::Panel);
    let pinned = store.decision(&Target::Organisation(host)).expect("read");
    assert_eq!(act(pinned), Some(Act::Pin));
}

#[test]
fn own_objects_are_kept_once() {
    let store = store();
    let shouted = OwnObject {
        kind: ObjectKind::Host,
        value: "WEB-1".into(),
    };
    store.save_own_object(&web1()).expect("save");
    store.save_own_object(&shouted).expect("save");
    assert_eq!(store.own_objects().expect("read"), [shouted]);

    store.remove_own_object(&web1()).expect("remove");
    assert!(store.own_objects().expect("read").is_empty());
}
