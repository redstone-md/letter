//! Alerts about one-time codes, and alerts whose mail was read elsewhere.

use std::collections::HashMap;

use letter_attention::{AlertCause, AlertSort, DeadlineBasis};

use super::support::{Computer, at, due, key};
use crate::{
    app::presence::{
        herald::Shown,
        toast::{COPY, DONE, LATER},
        words::Words,
    },
    at_hand::FreshCode,
};

fn words(hides_content: bool) -> Words {
    Words {
        now: at("2 09:01"),
        accounts: HashMap::new(),
        hides_content,
    }
}

/// A notification also stands on a locked screen.
#[test]
fn a_hidden_code_is_copied_without_being_shown() {
    let mut computer = Computer::new();
    let came_at = at("2 09:00");
    computer.deliver(1, came_at);
    let letter = computer.letters.get_mut(&key(1)).expect("a letter");
    let text = "Your code is 482913. It is valid for 5 minutes.";
    letter.code = FreshCode::of("Sign-in code", text, came_at);
    computer.request_for(AlertCause::Code, 1, came_at, AlertSort::AtOnce, None);

    let plan = computer.plan(at("2 09:01"));
    let signal = &plan.signals[0];
    let code = signal.code.as_ref().expect("a code to copy");
    assert_eq!(code.code.copied(), "482913");

    let open = words(false).card(signal);
    assert_eq!(open.title, "One-time code: 482913");
    assert_eq!(open.buttons, [(COPY, "Copy 482 913".to_owned())]);
    assert_eq!(open.until, Some(at("2 09:05")));
    let hidden = words(true).card(signal);
    assert_eq!(hidden.buttons, [(COPY, "Copy code".to_owned())]);
    assert!(!format!("{hidden:?}").contains("482"));

    assert_eq!(computer.tell(at("2 09:01")).len(), 1);
    let over = computer.plan(at("2 09:06"));
    assert!(over.standing.alerts.is_empty(), "it leaves the screen");
}

#[test]
fn a_case_is_settled_from_its_alert_only_by_its_name() {
    let computer = Computer::new();
    computer.receive(1, at("2 09:00"), due(at("3 09:00"), DeadlineBasis::On));
    let signal = &computer.plan(at("2 09:01")).signals[0];
    let names = |hides| {
        let buttons = words(hides).card(signal).buttons.into_iter();
        buttons.map(|(name, _)| name).collect::<Vec<_>>()
    };
    assert_eq!(names(false), [DONE, LATER]);
    assert_eq!(names(true), [LATER]);
}

/// Filters of a server may mark mail as read before anybody saw it.
#[test]
fn an_alert_goes_when_its_mail_is_read_afterwards() {
    let mut computer = Computer::new();
    computer.deliver(1, at("2 09:00"));
    computer.receive(1, at("2 09:00"), due(at("3 09:00"), DeadlineBasis::On));
    let plan = computer.plan(at("2 09:01"));
    let signal = &plan.signals[0];
    let shown = |was_unread| Shown {
        target: signal.target.clone(),
        alerts: signal.marks.alerts.clone(),
        snooze: None,
        code: None,
        was_unread,
    };
    assert!(!shown(true).was_read_since(&plan.read));

    let letter = computer.letters.get_mut(&key(1)).expect("a letter");
    letter.is_read = true;
    let read = computer.plan(at("2 09:02")).read;
    assert!(shown(true).was_read_since(&read));
    assert!(!shown(false).was_read_since(&read));
}
