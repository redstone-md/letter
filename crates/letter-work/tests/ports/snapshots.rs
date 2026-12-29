//! Undo of what the user did to a case.

use letter_attention::{CaseState, CaseUpdate, ClosedBy, DeadlineBasis, Ledger};

use crate::support::{due, hour, key, open, store, ticket, update};

#[test]
fn a_case_comes_back_as_it_stood_with_what_joined_it_since() {
    let work = store();
    let id = work
        .apply(&key(1), hour(0), &open(ticket()))
        .expect("applied")
        .expect("a case");
    let before = work.case(id).expect("read").expect("a case");
    let snapshot = work.snapshot(id).expect("read").expect("a snapshot");

    let set = CaseUpdate {
        due: Some(due(hour(90), DeadlineBasis::SetByUser)),
        ..CaseUpdate::default()
    };
    work.apply(&key(1), hour(1), &update(id, set))
        .expect("applied");
    work.set_state(id, CaseState::Done, ClosedBy::You, hour(2))
        .expect("closed");
    work.restore(&snapshot).expect("restored");
    assert_eq!(work.case(id).expect("read"), Some(before.clone()));

    work.apply(&key(2), hour(3), &update(id, CaseUpdate::default()))
        .expect("applied");
    work.restore(&snapshot).expect("restored");
    let messages = work.case(id).expect("read").expect("a case").messages;
    assert_eq!(messages, [key(1), key(2)]);
}

#[test]
fn a_case_that_was_none_comes_back_under_its_number() {
    let work = store();
    let id = work
        .apply(&key(1), hour(0), &open(ticket()))
        .expect("applied")
        .expect("a case");
    let before = work.case(id).expect("read");
    let snapshot = work.snapshot(id).expect("read").expect("a snapshot");

    work.detach(&key(1)).expect("detached");
    assert_eq!(work.snapshot(id).expect("read"), None);
    work.restore(&snapshot).expect("restored");

    assert_eq!(work.case(id).expect("read"), before);
}

/// Judging again between the decision and its undo opens a case anew.
#[test]
fn mail_comes_back_from_the_case_that_took_it_since() {
    let work = store();
    let opened = |at| work.apply(&key(1), hour(at), &open(ticket()));
    let id = opened(0).expect("applied").expect("a case");
    let snapshot = work.snapshot(id).expect("read").expect("a snapshot");
    work.detach(&key(1)).expect("detached");
    let newer = opened(1).expect("applied").expect("a case");
    assert_ne!(newer, id);

    work.restore(&snapshot).expect("restored");

    let cases = work.cases(CaseState::NeedsMe, hour(0)).expect("read");
    let found: Vec<_> = cases.iter().map(|case| (case.id, &case.messages)).collect();
    assert_eq!(found, [(id, &vec![key(1)])]);
    assert_eq!(work.drop_empty_cases().expect("tidied"), 0);
}
