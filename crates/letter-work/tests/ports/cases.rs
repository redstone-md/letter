//! A case holds together over repeated, late and contradicting mail.

use crate::support::*;
use letter_attention::{
    Case, CaseChange, CaseId, CaseState, CaseUpdate, ClosedBy, DeadlineBasis, Ledger, PortError,
    Rule,
};
use letter_work::WorkStore;

fn opened(store: &WorkStore) -> CaseId {
    store
        .apply(&key(1), hour(0), &open(ticket()))
        .expect("apply")
        .expect("case")
}

fn get(store: &WorkStore, id: CaseId) -> Case {
    store.case(id).expect("read").expect("case")
}

fn reminder() -> CaseUpdate {
    CaseUpdate {
        reopen: true,
        due: Some(due(hour(48), DeadlineBasis::By)),
        reasons: vec![reason(Rule::DateAndRequest, "by tomorrow")],
        ..CaseUpdate::default()
    }
}

/// The program was killed after the case was written and analyses the message
/// again at the next start.
#[test]
fn the_same_message_twice_is_one_case() {
    let store = store();
    let id = opened(&store);
    let first = get(&store, id);

    assert_eq!(opened(&store), id);

    assert_eq!(get(&store, id), first);
    assert_eq!(first.content, ticket());
    assert_eq!(first.messages, [key(1)]);
    assert_eq!(
        store
            .cases(CaseState::NeedsMe, hour(0))
            .expect("list")
            .len(),
        1
    );
}

#[test]
fn the_same_notice_in_two_accounts_is_one_case() {
    let store = store();
    let id = opened(&store);

    let twin = key_in("billing@example.net", 1);
    let joined = store.apply(&twin, hour(1), &open(ticket())).expect("apply");

    assert_eq!(joined, Some(id));
    assert_eq!(get(&store, id).messages, [key(1), twin]);
}

#[test]
fn the_same_mail_of_another_account_is_found_in_a_case_until_it_is_long_closed() {
    let store = store();
    let id = opened(&store);
    let twin = key_in("billing@example.net", 1);
    let found = |since| {
        let case = store.case_of_copy(&twin, since).expect("read");
        case.map(|case| case.id)
    };
    assert_eq!(found(hour(0)), Some(id));
    let other = key_in("billing@example.net", 2);
    assert_eq!(store.case_of_copy(&other, hour(0)).expect("read"), None);

    store
        .set_state(id, CaseState::Done, ClosedBy::You, hour(6))
        .expect("close");
    assert_eq!(found(hour(5)), Some(id));
    assert_eq!(found(hour(7)), None);
}

#[test]
fn a_repeated_analysis_never_reopens_what_the_user_closed() {
    let store = store();
    let id = opened(&store);
    let next = update(id, reminder());
    store.apply(&key(2), hour(5), &next).expect("apply");
    store
        .set_state(id, CaseState::Done, ClosedBy::You, hour(6))
        .expect("close");

    opened(&store);
    store.apply(&key(2), hour(5), &next).expect("apply");
    assert_eq!(get(&store, id).closed, Some((hour(6), ClosedBy::You)));

    // A further reminder is real news.
    store.apply(&key(3), hour(7), &next).expect("apply");
    assert_eq!(get(&store, id).state, CaseState::NeedsMe);
    assert_eq!(get(&store, id).last_news_at, hour(7));
}

/// It lay on the server while the case was being closed.
#[test]
fn an_unseen_reminder_reopens_but_an_old_one_does_not() {
    let store = store();
    let id = opened(&store);
    store
        .apply(&key(2), hour(5), &update(id, reminder()))
        .expect("apply");
    store
        .set_state(id, CaseState::Done, ClosedBy::You, hour(9))
        .expect("close");

    store
        .apply(&key(3), hour(3), &update(id, reminder()))
        .expect("apply");
    assert_eq!(get(&store, id).state, CaseState::Done);

    store
        .apply(&key(4), hour(8), &update(id, reminder()))
        .expect("apply");
    assert_eq!(get(&store, id).state, CaseState::NeedsMe);
}

#[test]
fn an_older_message_does_not_overrule_a_newer_one() {
    let store = store();
    let id = opened(&store);
    store
        .apply(&key(2), hour(5), &update(id, reminder()))
        .expect("apply");

    let late = CaseUpdate {
        due: Some(due(hour(30), DeadlineBasis::By)),
        case_number: Some("OLD-1".into()),
        ..CaseUpdate::default()
    };
    store
        .apply(&key(3), hour(2), &update(id, late))
        .expect("apply");
    opened(&store);

    let case = get(&store, id);
    assert_eq!(case.content.due, reminder().due);
    assert_eq!(case.content.case_number.as_deref(), Some("AB-402"));
    assert_eq!(case.messages, [key(1), key(3), key(2)]);
    let rules: Vec<_> = case
        .content
        .reasons
        .iter()
        .map(|reason| reason.rule)
        .collect();
    assert_eq!(rules, [Rule::DateAndRequest, Rule::Loss]);
}

#[test]
fn what_the_user_set_survives_newer_rules() {
    let store = store();
    let id = opened(&store);
    store.rename(id, "Answer the film studio").expect("rename");
    let mine = CaseUpdate {
        due: Some(due(hour(20), DeadlineBasis::SetByUser)),
        ..CaseUpdate::default()
    };
    store
        .apply(&key(1), hour(0), &update(id, mine.clone()))
        .expect("apply");

    let mut judged_again = ticket();
    judged_again.has_countdown = false;
    judged_again.who = "Host Nord Abuse".into();
    store
        .apply(&key(1), hour(0), &open(judged_again))
        .expect("apply");

    let content = get(&store, id).content;
    assert_eq!(content.title, "Answer the film studio");
    assert_eq!(content.who, "Host Nord Abuse");
    assert_eq!(content.due, mine.due);
    assert!(content.has_countdown);
}

#[test]
fn closed_by_them_and_said_to_be_closed() {
    let store = store();
    let id = opened(&store);
    let said = CaseUpdate {
        is_said_closed: true,
        ..CaseUpdate::default()
    };
    store
        .apply(&key(2), hour(1), &update(id, said))
        .expect("apply");
    assert!(get(&store, id).is_said_closed);
    assert_eq!(get(&store, id).state, CaseState::NeedsMe);

    let closing = CaseUpdate {
        close: Some(ClosedBy::Them),
        ..CaseUpdate::default()
    };
    store
        .apply(&key(3), hour(2), &update(id, closing.clone()))
        .expect("apply");
    assert_eq!(get(&store, id).closed, Some((hour(2), ClosedBy::Them)));
    let since = |at| store.cases(CaseState::Done, at).expect("list").len();
    assert_eq!((since(hour(2)), since(hour(3))), (1, 0));

    // The user brings it back; the old mail does not close it again.
    store
        .set_state(id, CaseState::NeedsMe, ClosedBy::You, hour(4))
        .expect("open");
    store
        .apply(&key(3), hour(2), &update(id, closing))
        .expect("apply");
    assert_eq!(get(&store, id).state, CaseState::NeedsMe);
}

#[test]
fn a_case_is_found_by_number_message_and_invitation() {
    let store = store();
    let id = opened(&store);
    let mut meeting = ticket();
    meeting.case_number = None;
    meeting.invitation = Some("meeting-1@example.net".into());
    let meeting = store
        .apply(&key(9), hour(1), &open(meeting))
        .expect("apply");

    let id_of = |case: Option<Case>| case.map(|case| case.id);
    let numbered = |party, number| id_of(store.case_numbered(&party, number).expect("read"));
    assert_eq!(numbered(host(), "ab-402 "), Some(id));
    assert_eq!(numbered(organisation("other.example"), "AB-402"), None);
    assert_eq!(id_of(store.case_of(&key(1)).expect("read")), Some(id));
    let invited = store.case_of_invitation("meeting-1@example.net");
    assert_eq!(id_of(invited.expect("read")), meeting);
    let nothing = store
        .apply(&key(1), hour(0), &CaseChange::None)
        .expect("apply");
    assert_eq!(nothing, Some(id));
}

#[test]
fn a_case_goes_with_its_last_message_only() {
    let store = store();
    let id = opened(&store);
    store
        .apply(&key(2), hour(1), &update(id, reminder()))
        .expect("apply");

    store.detach(&key(1)).expect("detach");
    assert_eq!(get(&store, id).messages, [key(2)]);
    store.detach(&key(2)).expect("detach");
    store.detach(&key(2)).expect("detach again");

    assert_eq!(store.case(id).expect("read"), None);
    assert_ne!(
        opened(&store),
        id,
        "the number of a case is never used again"
    );
    let lost = store.apply(&key(3), hour(2), &update(id, reminder()));
    assert!(matches!(lost, Err(PortError::NotFound(_))));
}

/// Read newest first, as after a night without the program.
#[test]
fn an_older_closing_does_not_hide_a_newer_demand() {
    let store = store();
    let id = opened(&store);
    store
        .apply(&key(3), hour(10), &update(id, reminder()))
        .expect("apply");
    let closing = CaseUpdate {
        close: Some(ClosedBy::Them),
        is_said_closed: true,
        ..CaseUpdate::default()
    };

    store
        .apply(&key(2), hour(8), &update(id, closing))
        .expect("apply");

    let case = get(&store, id);
    assert_eq!(
        (case.state, case.is_said_closed),
        (CaseState::NeedsMe, false)
    );
}
