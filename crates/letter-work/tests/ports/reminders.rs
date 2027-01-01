use letter_attention::{CaseUpdate, DeadlineBasis, Ledger};

use crate::support::*;

fn reminder(title: &str, hours: i64, is_nearer: bool) -> CaseUpdate {
    CaseUpdate {
        title: Some(title.into()),
        due: Some(due(hour(hours), DeadlineBasis::Ends)),
        is_nearer,
        ..CaseUpdate::default()
    }
}

#[test]
fn a_reminder_names_the_case_until_the_user_does() {
    let store = store();
    let mut draft = ticket();
    draft.matter = Some("expiry; domain birch-lane.example".into());
    draft.case_number = None;
    let id = store.apply(&key(1), hour(0), &open(draft.clone()));
    let id = id.expect("applied").expect("a case");
    let content = || store.case(id).expect("read").expect("the case").content;
    assert_eq!(content().matter, draft.matter);
    let about = |matter| store.open_about(&draft.party, matter).expect("read").len();
    assert_eq!(about("expiry; domain fern-hill.example"), 0);

    let apply = |number, at, news| {
        let change = update(id, news);
        store
            .apply(&key(number), hour(at), &change)
            .expect("applied");
    };
    apply(2, 5, reminder("Final notice", 48, false));
    // Read later, although it came before the last one.
    apply(3, 3, reminder("Second notice", 36, true));
    assert_eq!(content().title, "Final notice");
    assert_eq!(content().due, Some(due(hour(36), DeadlineBasis::Ends)));

    store.rename(id, "Renew the domains").expect("renamed");
    let mine = CaseUpdate {
        due: Some(due(hour(90), DeadlineBasis::SetByUser)),
        ..CaseUpdate::default()
    };
    apply(2, 5, mine);
    apply(4, 4, reminder("Third notice", 30, true));
    let undated = CaseUpdate {
        due: None,
        ..reminder("Expired", 0, false)
    };
    apply(5, 9, undated);
    assert_eq!(about("expiry; domain birch-lane.example"), 1);
    assert_eq!(content().title, "Renew the domains");
    assert_eq!(content().due, Some(due(hour(90), DeadlineBasis::SetByUser)));
}
