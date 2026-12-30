use letter_attention::{AccountId, CaseState, ClosedBy, Ledger};
use letter_work::AccountCases;

use crate::support::*;

#[test]
fn a_deleted_account_takes_only_its_own_cases() {
    let store = store();
    let other = "billing@example.net";
    let numbered = |number: &str| {
        let mut draft = ticket();
        draft.case_number = Some(number.into());
        open(draft)
    };
    let opened = |key, number| {
        let id = store.apply(&key, hour(0), &numbered(number));
        id.expect("applied").expect("a case")
    };
    let done = opened(key(1), "1");
    store
        .set_state(done, CaseState::Done, ClosedBy::You, hour(1))
        .expect("closed");
    opened(key(2), "2");
    // The same notice came to both accounts.
    let common = opened(key(3), "3");
    assert_eq!(opened(key_in(other, 3), "3"), common);
    let mut foreign = ticket();
    foreign.account = AccountId::from_address(other);
    foreign.case_number = Some("4".into());
    let foreign = store.apply(&key_in(other, 4), hour(0), &open(foreign));
    let foreign = foreign.expect("applied").expect("a case");

    let account = AccountId::from_address("ops@example.com");
    let counted = store.cases_of_account(&account).expect("counted");
    assert_eq!(counted, AccountCases { open: 1, done: 1 });
    assert_eq!(store.remove_cases_of_account(&account).expect("removed"), 2);

    let left = store.cases(CaseState::NeedsMe, hour(0)).expect("a list");
    let left: Vec<_> = left.into_iter().map(|case| case.id).collect();
    assert_eq!(left, [common, foreign]);
    assert_eq!(store.case_of(&key(1)).expect("read"), None);
}
