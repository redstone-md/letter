//! What several tests put into a store.

use chrono::{DateTime, Utc};
use letter_core::Address;
use letter_mail::{Flag, ItemOutcome, NewOutgoing, NewStep, OutgoingMail, StepAction, StepItem};

use crate::mail::key;

/// A letter in the outbox that has no draft.
pub fn outgoing(rfc_id: &str, send_after: DateTime<Utc>) -> NewOutgoing {
    let source = "From: ops@example.com\r\nTo: ann@example.net\r\nSubject: Hello\r\n\
        Content-Type: text/plain\r\n\r\nHow are you?";
    NewOutgoing {
        account: key(1).account().clone(),
        mail: OutgoingMail {
            rfc_id: rfc_id.into(),
            subject: "Hello".into(),
            sender: "ops@example.com".into(),
            recipients: vec!["ann@example.net".into(), "hidden@example.net".into()],
            blind_copies: vec![Address::new("", "hidden@example.net")],
            raw: source.into(),
        },
        draft: None,
        send_after,
        plan: None,
        follow_up: Some("close:1".into()),
        answers_case: Some(1),
        replaces_unclear: false,
    }
}

/// Marks one message as read.
pub fn step() -> NewStep {
    let item = StepItem {
        key: key(1),
        uid: Some(1),
        was_seen: false,
        was_flagged: false,
        labels_before: Vec::new(),
        uid_after: None,
        outcome: ItemOutcome::Waiting,
        build: None,
    };
    NewStep {
        account: key(1).account().clone(),
        folder: "INBOX".into(),
        uid_validity: 7,
        action: StepAction::Mark {
            flag: Flag::Seen,
            on: true,
        },
        items: vec![item],
    }
}
