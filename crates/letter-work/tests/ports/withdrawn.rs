//! A case that was opened while its sender was a stranger may be taken back.

use crate::support::*;
use letter_attention::{AlertBook, AlertRequest, CaseChange, CaseUpdate, Ledger};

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
    let due = store.due().expect("alerts");
    let alert = due.iter().find(|alert| alert.request.case == Some(told));
    let alert = alert.expect("due").id;
    store.posted(alert, hour(1)).expect("posted");
    let update = CaseChange::Update {
        case: joined,
        update: Box::<CaseUpdate>::default(),
    };
    store.apply(&key(4), hour(1), &update).expect("apply");

    let withdrawn = [1, 2, 3, 9].map(|number| store.withdraw_case(&key(number)).expect("write"));

    assert_eq!(withdrawn, [true, false, false, false]);
    assert!(store.case(quiet).expect("read").is_none());
    let left = store.due().expect("alerts");
    assert!(left.iter().all(|alert| alert.request.case != Some(quiet)));
}
