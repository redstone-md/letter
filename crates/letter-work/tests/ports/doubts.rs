//! What a later judgement takes back.

use crate::support::*;
use letter_attention::{CaseDraft, CaseId, Ledger, Reason, ReasonValue, Rule};
use letter_work::WorkStore;

fn apply(store: &WorkStore, draft: CaseDraft) -> CaseId {
    let case = store.apply(&key(1), hour(0), &open(draft));
    case.expect("apply").expect("case")
}

/// The server's name is learnt from a hundred mails, and the first of them may
/// open a case before that.
#[test]
fn a_doubt_about_the_sender_ends_with_the_judgement_that_has_none() {
    let store = store();
    let mut doubted = ticket();
    doubted.reasons.push(Reason {
        rule: Rule::Sender,
        value: ReasonValue::SenderNotConfirmed,
        source: None,
    });
    let id = apply(&store, doubted);

    assert_eq!(apply(&store, ticket()), id);

    assert_eq!(
        store.case(id).expect("read").expect("case").content.reasons,
        ticket().reasons
    );
}
