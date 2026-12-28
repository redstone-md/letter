//! What the store promises about approved texts.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Act, AnswerWay, Approvals, ApprovedPart, ApprovedText, DecidedBy, Ledger, NewApproval,
    Organisation, OrganisationId, Party, Target, TextKey,
};
use letter_core::AlternativeKind;
use letter_work::WorkStore;

use crate::world::hour;

fn party(domain: &str) -> Party {
    Party::Organisation(OrganisationId::new(domain))
}

fn text(key: &str) -> ApprovedText {
    ApprovedText {
        label: "Attack on 192.0.2.1".into(),
        subject_mask: "attack on #".into(),
        sender_names: vec!["host nord".into()],
        keys: vec![TextKey(key.into())],
        parts: vec![ApprovedPart {
            part: AlternativeKind::Plain,
            required: vec![7],
            // Larger than any whole number of SQLite or JavaScript.
            known: vec![7, u64::MAX],
            repeated: vec![(7, 4)],
            required_pictures: Vec::new(),
            known_pictures: vec![("host.example/logo.png".into(), 2)],
            link_domains: vec!["host.example".into()],
        }],
        file_types: vec!["application/pdf".into()],
        state: Some(letter_attention::ServiceState::Trouble),
        ended_by: vec![TextKey("end".into())],
    }
}

fn approval(domain: &str, texts: &[&str], trial_until: Option<DateTime<Utc>>) -> NewApproval {
    NewApproval {
        by: DecidedBy::You,
        act: Act::Quiet,
        party: party(domain),
        texts: texts.iter().map(|key| text(key)).collect(),
        trial_until,
    }
}

fn store() -> WorkStore {
    WorkStore::in_memory().expect("a store")
}

#[test]
fn one_act_is_one_decision_with_all_its_texts() {
    let store = store();
    let new = approval("host.example", &["start", "end"], None);
    let decision = store.approve(hour(1), &new).expect("approved");
    let again = store.approve(hour(1), &new).expect("approved again");
    assert_eq!(decision, again, "a repeated write is one act");

    let found = store
        .approvals_of(&party("host.example"), hour(2))
        .expect("read");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].text, new.texts[0]);
    assert_eq!((found[0].decision, found[0].at), (decision, hour(1)));
    let journal = store.journal(10).expect("journal");
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0].content.act, Act::Quiet);
    let keys = ["end", "start"].map(|key| TextKey(key.into()));
    assert_eq!(journal[0].content.target, Target::Text(keys.into()));

    let other = store.approvals_of(&party("other.example"), hour(2));
    assert!(other.expect("read").is_empty());

    store.undo(decision, hour(3)).expect("undone");
    assert!(store.approvals(hour(4)).expect("read").is_empty());
    store.approve(hour(5), &new).expect("approved once more");
    assert_eq!(store.approvals(hour(6)).expect("read").len(), 2);
}

#[test]
fn a_trial_ends_by_itself() {
    let store = store();
    let until = hour(1) + TimeDelta::days(7);
    let new = approval("host.example", &["start"], Some(until));
    store.approve(hour(1), &new).expect("approved");

    let during = store.approvals(hour(2)).expect("read");
    assert_eq!(during[0].trial_until, Some(until));
    assert!(store.approvals(until).expect("read").is_empty());
}

/// Approved before the user said that both domains are one provider.
#[test]
fn an_approval_follows_its_sender_to_a_joined_domain() {
    let store = store();
    let host = OrganisationId::new("host.example");
    let organisation = Organisation {
        id: host.clone(),
        name: "Host Nord".into(),
        domains: vec!["host.example".into()],
        is_important: false,
        may_wake: false,
        sends_infrastructure: true,
        panel: None,
        answer_way: AnswerWay::Unknown,
    };
    store.save_organisation(&organisation).expect("saved");
    let new = approval("host-mail.example", &["start"], None);
    store.approve(hour(1), &new).expect("approved");
    store
        .join_domain(&host, "host-mail.example")
        .expect("joined");

    for domain in ["host.example", "host-mail.example"] {
        let found = store.approvals_of(&party(domain), hour(2)).expect("read");
        assert_eq!(found.len(), 1, "{domain}");
    }
}
