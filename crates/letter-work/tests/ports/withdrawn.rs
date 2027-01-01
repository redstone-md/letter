//! A case that was opened while its sender was a stranger may be taken back.

use crate::support::*;
use letter_attention::{
    AlertBook, AlertRequest, CaseChange, CaseState, CaseUpdate, ClosedBy, DeadlineBasis, Ledger,
    NewReturn, ReturnItem, Returns,
};

#[test]
fn only_a_case_that_nobody_heard_of_is_withdrawn() {
    let store = store();
    let open_for = |number| {
        let mut ticket = ticket();
        ticket.case_number = Some(format!("{number}"));
        let change = open(ticket);
        let case = store.apply(&key(number), hour(0), &change).expect("apply");
        let case = case.expect("case");
        let request = AlertRequest {
            case: Some(case),
            ..alert(number, &format!("mark {number}"))
        };
        store.request(hour(0), &request).expect("request");
        case
    };
    let (quiet, told, joined) = (open_for(1), open_for(2), open_for(3));
    let due = AlertBook::due(&store).expect("alerts");
    let alert = due.iter().find(|alert| alert.request.case == Some(told));
    let alert = alert.expect("due").id;
    store.posted(alert, hour(1)).expect("posted");
    let update = CaseChange::Update {
        case: joined,
        update: Box::<CaseUpdate>::default(),
    };
    store.apply(&key(4), hour(1), &update).expect("apply");

    let withdrawn = [1, 2, 3, 9].map(|number| store.withdraw_case(&key(number)).expect("write"));

    assert_eq!(withdrawn, [Some(quiet), None, None, None]);
    assert!(store.case(quiet).expect("read").is_none());
    let left = AlertBook::due(&store).expect("alerts");
    assert!(left.iter().all(|alert| alert.request.case != Some(quiet)));

    let again = store.open_as(quiet, &key(1), hour(0), &open(ticket()));
    assert_eq!(
        again.expect("apply"),
        Some(quiet),
        "it may be on the screen"
    );
}

/// The user may have heard of the case, but not worked with it.
#[test]
fn a_case_that_the_user_used_is_not_taken_out() {
    let store = store();
    let open_for = |number| {
        let mut ticket = ticket();
        (ticket.case_number, ticket.due) = (Some(format!("{number}")), None);
        let case = store.apply(&key(number), hour(0), &open(ticket));
        case.expect("apply").expect("case")
    };
    let (told, dated, renamed, returned) = (open_for(1), open_for(2), open_for(3), open_for(4));
    let request = AlertRequest {
        case: Some(told),
        ..alert(1, "told")
    };
    store.request(hour(0), &request).expect("request");
    let alert = AlertBook::due(&store).expect("alerts")[0].id;
    store.posted(alert, hour(1)).expect("posted");
    let update = CaseUpdate {
        due: Some(due(hour(9), DeadlineBasis::SetByUser)),
        ..CaseUpdate::default()
    };
    let change = CaseChange::Update {
        case: dated,
        update: Box::new(update),
    };
    store.apply(&key(2), hour(0), &change).expect("apply");
    store.rename(renamed, "Mine").expect("renamed");
    let later = NewReturn {
        item: ReturnItem::Case(returned),
        due: hour(2),
        time_zone: "Europe/Prague".parse().expect("a zone"),
        until_answer: false,
        note: String::new(),
    };
    let later = store.put_away(hour(1), &later).expect("put away");
    store.brought_back(later, hour(2)).expect("back");
    let undone = open_for(5);
    for (state, at) in [(CaseState::Done, 3), (CaseState::NeedsMe, 4)] {
        let set = store.set_state(undone, state, ClosedBy::You, hour(at));
        set.expect("set");
    }

    assert_eq!(store.withdraw_case(&key(2)).expect("write"), None);
    let taken = [1, 2, 3, 4, 5, 9].map(|number| store.take_out(&key(number)).expect("write"));
    assert_eq!(taken, [true, false, false, false, false, false]);
    assert!(store.case(told).expect("read").is_none());
    assert!(store.case_of(&key(1)).expect("read").is_none());
}
