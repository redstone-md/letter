//! What a later judgement takes back.

use crate::support::*;
use letter_attention::{
    CaseChange, CaseDraft, CaseId, CaseUpdate, Ledger, Reason, ReasonValue, Rule,
};
use letter_core::Gap;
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

/// The first look at a long mail reads its beginning and its end.
#[test]
fn a_note_about_missing_text_ends_when_the_mail_is_read_whole() {
    let store = store();
    let mut excerpt = ticket();
    excerpt.reasons.push(Reason {
        rule: Rule::NotReadHere,
        value: ReasonValue::NotRead(Gap::MiddleMissing),
        source: None,
    });
    let partly = excerpt.reasons.clone();
    let id = apply(&store, excerpt);
    let reasons = || store.case(id).expect("read").expect("case").content.reasons;

    let older = CaseChange::Update {
        case: id,
        update: Box::new(CaseUpdate {
            reasons: ticket().reasons,
            ..CaseUpdate::default()
        }),
    };
    store.apply(&key(2), hour(-1), &older).expect("apply");
    assert_eq!(reasons(), partly, "an older mail says nothing about it");

    assert_eq!(apply(&store, ticket()), id);
    assert_eq!(reasons(), ticket().reasons);
}
