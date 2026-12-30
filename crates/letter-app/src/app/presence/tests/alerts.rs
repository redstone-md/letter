use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{
    AlertSort, CaseState, ClosedBy, DeadlineBasis, Ledger as _, SignalLog as _,
};

use super::support::{Computer, at, due, key};
use crate::app::{
    presence::{
        plan::{Counts, Line, Pace, Said, Signal, Target},
        words::Words,
    },
    triage::UNSETTLED,
};

#[test]
fn an_alert_survives_a_crash_before_it_was_shown_and_comes_once() {
    let mut computer = Computer::new();
    let end = due(at("3 09:00"), DeadlineBasis::On);
    let case = computer.receive(1, at("2 09:00"), end);

    // Planned, and then the program died.
    assert_eq!(computer.plan(at("2 09:01")).signals.len(), 1);
    computer.restart(at("2 11:00"));

    let told = computer.tell(at("2 11:01"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].target, Target::Case(case));
    let Said::Case { since, .. } = &told[0].said else {
        panic!("one case is told by its name");
    };
    assert_eq!(*since, Some(at("2 09:00")), "its true age is told");

    computer.restart(at("2 11:05"));
    assert!(computer.tell(at("2 11:06")).is_empty(), "it was shown");
}

fn words(hides_content: bool, now: DateTime<Utc>) -> Words {
    Words {
        now,
        accounts: HashMap::new(),
        hides_content,
    }
}

fn is_mail(signal: &Signal) -> bool {
    matches!(signal.said, Said::Mail { .. })
}

/// The user judges by the sentence, so the notification has it and nothing
/// that calls it important.
#[test]
fn a_guess_is_told_in_the_words_of_the_mail() {
    let mut computer = Computer::new();
    computer.deliver(1, at("2 09:00"));
    let letter = computer.letters.get_mut(&key(1)).expect("a letter");
    letter.sentence = Some("The cellar is full of water.".into());
    computer.guess(1, at("2 09:00"));
    computer.glance.settings.tells_guesses = false;
    let is_told = computer.plan(at("2 09:15")).signals.iter().any(is_mail);
    assert!(!is_told, "the user does not want to hear of guesses");
    computer.glance.settings.tells_guesses = true;
    let told = computer.tell(at("2 09:15"));
    let words = |hides_content| words(hides_content, at("2 09:15"));
    let card = words(false).card(&told[0]);
    assert!(card.body.contains("Host Nord"), "{}", card.body);
    assert!(card.body.contains("The cellar is full of water."));
    let hidden = words(true).card(&told[0]);
    assert!(!format!("{} {}", hidden.title, hidden.body).contains("cellar"));

    // A guess wakes nobody. It is told in the morning.
    computer.deliver(2, at("2 23:00"));
    computer.guess(2, at("2 23:00"));
    assert!(!computer.tell(at("2 23:30")).iter().any(is_mail));
    assert!(computer.tell(at("3 08:01")).iter().any(is_mail));
}

#[test]
fn what_nobody_answered_is_repeated_once_and_stays_on_the_icon() {
    let mut computer = Computer::new();
    computer.deliver(1, at("2 09:00"));
    computer.request(1, at("2 09:00"), AlertSort::AtOnce, None);
    assert_eq!(computer.tell(at("2 09:00")).len(), 1);
    assert!(computer.tell(at("2 09:09")).is_empty());
    assert_eq!(computer.tell(at("2 09:10")).len(), 1);
    assert!(computer.tell(at("2 12:00")).is_empty());
    assert_eq!(computer.plan(at("2 12:00")).unanswered, 1);

    let gone = computer.letters.remove(&key(1)).expect("a letter");
    assert_eq!(computer.plan(at("2 12:00")).unanswered, 0, "deleted");
    computer.letters.insert(key(1), gone);

    computer.glance.attended = vec![key(1)];
    computer.tell(at("2 12:01"));
    assert_eq!(computer.plan(at("2 12:01")).unanswered, 0);
}

#[test]
fn sleep_and_night_lead_to_one_notification_with_its_age() {
    let mut computer = Computer::new();
    let end = due(at("5 09:00"), DeadlineBasis::On);
    computer.receive(1, at("2 23:00"), end.clone());
    computer.receive(2, at("3 01:00"), end);
    assert!(computer.tell(at("3 01:01")).is_empty(), "both can wait");

    computer.glance.is_waking = true;
    assert!(computer.tell(at("3 08:00")).is_empty(), "mail comes first");
    computer.glance.is_waking = false;
    let told = computer.tell(at("3 08:01"));
    assert_eq!(told.len(), 1);
    let Said::Several { lines, since } = &told[0].said else {
        panic!("two cases are told together");
    };
    assert_eq!((lines.len(), *since), (2, Some(at("2 23:00"))));
}

#[test]
fn mail_that_came_during_sleep_is_told_together_with_its_age() {
    let mut computer = Computer::new();
    computer.tell(at("2 09:00"));
    computer.glance.resumed_at = at("2 12:00");
    for number in [1, 2] {
        computer.deliver(number, at("2 10:00"));
        computer.receive(number, at("2 12:01"), None);
    }
    let told = computer.tell(at("2 12:01"));
    assert_eq!(told.len(), 1);
    let Said::Several { since, .. } = &told[0].said else {
        panic!("two cases are told together");
    };
    assert_eq!(*since, Some(at("2 10:00")));
}

#[test]
fn mail_that_drips_in_after_an_absence_does_not_ring_for_each() {
    let mut computer = Computer::new();
    computer.glance.resumed_at = at("9 12:00");
    let mut rung = 0;
    for number in 1..=30 {
        computer.deliver(number, at("5 10:00"));
        computer.receive(number, at("9 12:01"), None);
        rung += computer.tell(at("9 12:01")).len();
    }
    assert_eq!(rung, 6, "five and one for the rest so far");
    let told = computer.tell(at("9 12:11"));
    let left = told.iter().find(|signal| signal.pace == Pace::Bundle);
    assert_eq!(left.map(|signal| signal.marks.alerts.len()), Some(24));
}

#[test]
fn a_first_reading_is_told_once_at_its_end_unless_something_ends_today() {
    let mut computer = Computer::new();
    let now = at("2 10:00");
    computer.glance.resumed_at = now;
    let note = [(UNSETTLED.to_owned(), now)];
    computer.work.note(&note).expect("written");
    let by = |moment| due(at(moment), DeadlineBasis::By);
    for (number, due) in [(1, by("2 14:00")), (2, by("5 10:00")), (3, by("6 10:00"))] {
        computer.receive(number, now, due);
        computer.deliver(number, at("1 08:00"));
    }
    let told = computer.tell(at("2 10:01"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].marks.alerts.len(), 1, "what ends in four hours");
    assert!(computer.tell(at("2 10:05")).is_empty());

    computer.work.forget(&[UNSETTLED.into()]).expect("written");
    let told = computer.tell(at("2 10:06"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].marks.alerts.len(), 2);
}

#[test]
fn only_what_cannot_wait_for_the_morning_rings_at_night() {
    let mut computer = Computer::new();
    let case = computer.receive(1, at("2 23:00"), due(at("3 08:50"), DeadlineBasis::On));
    computer.receive(2, at("2 23:00"), None);
    let told = computer.tell(at("2 23:01"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].target, Target::Case(case));
    assert!(computer.tell(at("2 23:20")).is_empty(), "once in a night");

    computer.allow_waking();
    let told = computer.tell(at("2 23:21"));
    assert_eq!(
        told.len(),
        1,
        "a loss without a date, where the user allows"
    );
}

#[test]
fn a_flood_becomes_one_notification() {
    let mut computer = Computer::new();
    let end = due(at("4 09:00"), DeadlineBasis::On);
    for number in 1..=4 {
        computer.receive(number, at("2 09:00"), end.clone());
    }
    assert_eq!(computer.tell(at("2 09:00")).len(), 4);
    for number in 5..=9 {
        computer.receive(number, at("2 09:01"), end.clone());
    }
    let told = computer.tell(at("2 09:01"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].pace, Pace::Bundle);
    assert_eq!(told[0].marks.alerts.len(), 5);
}

#[test]
fn a_settled_case_is_not_told_and_leaves_the_screen() {
    let mut computer = Computer::new();
    let case = computer.receive(1, at("2 09:00"), None);
    let shown = computer.tell(at("2 09:00")).remove(0);
    let work = &computer.work;
    work.set_state(case, CaseState::Done, ClosedBy::You, at("2 09:01"))
        .expect("written");
    let plan = computer.plan(at("2 09:01"));
    assert!(!plan.standing.holds(&shown.target, &shown.marks.alerts));
    computer.tell(at("2 09:01"));
    assert!(computer.tell(at("2 09:30")).is_empty());
}

#[test]
fn an_organisation_of_the_digest_rings_only_for_what_cannot_wait() {
    let mut computer = Computer::new();
    let settings = &mut computer.glance.settings;
    settings.digest_only.insert("host.example".into());
    computer.request(1, at("2 09:00"), AlertSort::Collected, None);
    assert!(computer.tell(at("2 09:30")).is_empty());
    computer.receive(2, at("2 09:30"), None);
    assert_eq!(computer.tell(at("2 09:30")).len(), 1);
}

#[test]
fn a_digest_comes_once_at_each_time_and_only_with_something_to_say() {
    let mut computer = Computer::new();
    assert!(computer.tell(at("2 09:00")).is_empty(), "the first start");
    assert!(computer.tell(at("2 13:01")).is_empty(), "nothing to say");
    let named = Line {
        who: "Water works".into(),
        title: "Pipes in your street".into(),
        sentence: None,
        account: None,
        case: None,
    };
    let newcomers = Counts {
        unclear: 3,
        newcomers: 3,
        named: vec![named],
        unnamed: 2,
        ..Counts::default()
    };
    computer.glance.counts = Some(newcomers);
    assert!(computer.tell(at("3 13:01")).is_empty(), "not at noon");
    let told = computer.tell(at("3 17:00"));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].pace, Pace::Digest);
    let body = |hides| words(hides, at("3 17:00")).card(&told[0]).body;
    assert_eq!(
        body(false),
        "Pipes in your street · Water works\nand 2 more"
    );
    assert_eq!(body(true), "");
    assert!(computer.tell(at("3 17:01")).is_empty());
}

#[test]
fn two_collections_at_one_moment_are_two_notifications() {
    let mut computer = Computer::new();
    computer.receive(1, at("2 08:59"), None);
    computer.receive(2, at("2 08:59"), None);
    computer.tell(at("2 09:00"));
    for number in [3, 4] {
        computer.request(number, at("2 09:00"), AlertSort::Collected, None);
    }
    // The first two are repeated when the others are ripe.
    let told = computer.tell(at("2 09:10"));
    let named: usize = told
        .iter()
        .map(|signal| match &signal.said {
            Said::Several { lines, .. } => lines.len(),
            _ => 1,
        })
        .sum();
    assert_eq!(named, 4, "whatever is marked as told is also said");
}
