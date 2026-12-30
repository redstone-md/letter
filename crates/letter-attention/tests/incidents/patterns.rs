//! What is told, how often, and when it is settled.

use chrono::TimeDelta;
use letter_attention::{
    AlertCause, AlertSort, Broken, CaseChange, CaseDraft, CaseState, ClosedBy, FoundIn, Incidents,
    Ledger, ObjectKind, Reason, ReasonValue, Rule, Stream, Topic,
};

use crate::world::{Desk, Notice, host, minute};

const DAY: i64 = 24 * 60;

fn stream(object: &str) -> Stream {
    Stream {
        party: host(),
        topic: Topic::Attack,
        object: object.into(),
    }
}

/// Acceptance: "attack started" and no end for 61 minutes gives a case and an
/// alert, once, and the late end settles it.
#[test]
fn a_trouble_without_its_end_is_told_once_after_an_hour() {
    let desk = Desk::new();
    for day in 1..=5 {
        desk.hear(&Notice::attack(-day * DAY, "192.0.2.14"));
        desk.hear(&Notice::calm(-day * DAY + 7 + day, "192.0.2.14"));
    }
    assert!(desk.check(-10).is_empty(), "ended troubles are no news");

    desk.hear(&Notice::attack(0, "192.0.2.14"));
    // The reminder of the provider begins nothing new.
    desk.hear(&Notice::attack(30, "192.0.2.14"));
    assert!(desk.check(60).is_empty());

    let broken = desk.check(61);
    let [pattern] = broken.as_slice() else {
        panic!("one pattern: {broken:#?}");
    };
    assert_eq!(pattern.why, Broken::OpenTooLong);
    assert_eq!(pattern.alert.cause, AlertCause::OpenTooLong);
    assert_eq!(pattern.alert.sort, AlertSort::Collected);
    let content = &pattern.content;
    assert_eq!(content.title, "Attack detected on 192.0.2.14");
    assert_eq!(content.who, "Host Nord");
    assert_eq!(content.objects[0].kind, ObjectKind::Address);
    assert_eq!(content.reasons[0].rule, Rule::BrokenPattern);
    let open_for = ReasonValue::OpenFor {
        minutes: 61,
        usual: Some(10),
    };
    assert_eq!(content.reasons[0].value, open_for);

    // A crash before the case was noted repeats exactly the same.
    assert_eq!(desk.check(61), broken);
    let case = desk.tell(61, pattern);
    assert!(desk.live(62..=200).is_empty());

    let end = Notice::calm(201, "192.0.2.14");
    assert_eq!(desk.hear(&end), Some(case));
    assert_eq!(desk.hear(&end), Some(case), "also after a crash");
    assert!(desk.settle(201, case));
    assert_eq!(desk.state_of(case), CaseState::Done);
}

/// The two threads of the program: mail comes while a case is opened.
#[test]
fn an_end_between_check_and_case_settles_it() {
    let desk = Desk::new();
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    let broken = desk.check(61);
    assert_eq!(desk.hear(&Notice::calm(61, "192.0.2.14")), None);
    let case = desk.tell(61, &broken[0]);
    assert_eq!(desk.state_of(case), CaseState::Done);
}

/// Somebody was done with the notice before the trouble went on too long.
#[test]
fn a_closed_case_of_the_notice_comes_back() {
    let desk = Desk::new();
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    let pattern = desk.check(61).remove(0);
    let open = CaseChange::Open(Box::new(CaseDraft {
        reasons: vec![Reason {
            rule: Rule::Loss,
            value: ReasonValue::AsksQuestion,
            source: None,
        }],
        ..pattern.content.clone()
    }));
    let case = desk.book.apply(&pattern.message, minute(0), &open);
    let case = case.expect("applied").expect("a case");
    let done = desk
        .book
        .set_state(case, CaseState::Done, ClosedBy::You, minute(1));
    done.expect("closed");

    assert_eq!(desk.tell(61, &pattern), case);
    assert_eq!(desk.state_of(case), CaseState::NeedsMe);
    assert_eq!(desk.hear(&Notice::calm(70, "192.0.2.14")), Some(case));
    assert!(!desk.settle(70, case), "it holds a loss as well");
}

/// The notice is judged again after its case was opened.
#[test]
fn an_undecided_text_keeps_no_case_open() {
    let desk = Desk::new();
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    let mut pattern = desk.check(61).remove(0);
    pattern.content.reasons.push(Reason {
        rule: Rule::NewText,
        value: ReasonValue::Undecided { times: 31 },
        source: None,
    });
    let case = desk.tell(61, &pattern);
    assert_eq!(desk.hear(&Notice::calm(70, "192.0.2.14")), Some(case));
    assert!(desk.settle(70, case));
}

/// The date that a sender writes may lie years ahead.
#[test]
fn an_end_without_an_arrival_ends_nothing() {
    let desk = Desk::new();
    let mut end = Notice::calm(1_000_000, "192.0.2.14");
    end.has_arrival = false;
    desk.hear(&end);
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    assert_eq!(desk.check(61).len(), 1);
}

#[test]
fn the_limit_of_the_user_counts_for_its_stream() {
    let desk = Desk::new();
    let thirty = Some(TimeDelta::minutes(30));
    desk.notices
        .set_limit(&stream("192.0.2.14"), thirty)
        .expect("set");
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    desk.hear(&Notice::attack(0, "192.0.2.15"));
    assert_eq!(desk.check(31).len(), 1);
    assert_eq!(desk.check(61).len(), 2);
}

/// The order in which mail is read does not matter, and nothing old is told.
#[test]
fn reading_history_tells_only_what_is_still_open() {
    let desk = Desk::new();
    // Fourteen attacks within an hour, long ago, the newest read first.
    for number in (0..14).rev() {
        let at = -20 * DAY + number * 4;
        desk.hear(&Notice::calm(at + 2, "192.0.2.14"));
        desk.hear(&Notice::attack(at, "192.0.2.14"));
    }
    // A server that was given back two years ago while it was attacked.
    desk.hear(&Notice::attack(-700 * DAY, "192.0.2.99"));
    desk.hear(&Notice::attack(-3 * DAY, "192.0.2.15"));
    let broken = desk.check(0);
    assert_eq!(broken.len(), 1, "{broken:#?}");
    assert_eq!(broken[0].content.title, "Attack detected on 192.0.2.15");
}

#[test]
fn a_flapping_thing_is_one_case_and_one_alert() {
    let desk = Desk::new();
    let mut alerts = Vec::new();
    for number in 0..14 {
        desk.hear(&Notice::attack(number * 5, "192.0.2.14"));
        let settled = desk.hear(&Notice::calm(number * 5 + 2, "192.0.2.14"));
        assert_eq!(settled, None, "the next attack is already on its way");
        alerts.extend(desk.live(number * 5 + 2..=number * 5 + 4));
        let expected = usize::from(number >= 5);
        assert_eq!(alerts.len(), expected, "after {} attacks", number + 1);
    }
    // The last one stays: that is more than flapping.
    desk.hear(&Notice::attack(70, "192.0.2.14"));
    assert!(desk.live(70..=130).is_empty());
    let broken = desk.check(131);
    assert_eq!(broken.len(), 1, "{broken:#?}");
    assert_eq!(broken[0].why, Broken::OpenTooLong);
}

#[test]
fn many_things_at_once_are_one_case_that_grows() {
    let desk = Desk::new();
    let address = |number: i64| format!("192.0.2.{number}");
    for number in 0..5 {
        desk.hear(&Notice::attack(number, &address(number)));
    }
    assert!(desk.check(5).is_empty(), "five are not over five");
    desk.hear(&Notice::attack(6, &address(5)));
    let broken = desk.check(6);
    assert_eq!(broken.len(), 1);
    assert_eq!(broken[0].why, Broken::ManyAtOnce { objects: 6 });
    assert_eq!(broken[0].content.objects.len(), 6);
    let case = desk.tell(6, &broken[0]);

    desk.hear(&Notice::attack(8, &address(6)));
    let grown = desk.check(8);
    assert_eq!(grown[0].message, broken[0].message);
    assert_eq!(grown[0].alert.mark, broken[0].alert.mark);
    assert_eq!(desk.tell(8, &grown[0]), case);
    assert!(desk.live(9..=300).is_empty(), "each is told once");

    for number in 0..6 {
        assert_eq!(desk.hear(&Notice::calm(301, &address(number))), None);
    }
    assert_eq!(desk.hear(&Notice::calm(302, &address(6))), Some(case));
}

/// Nobody ends an attack with a forged notice, and nobody opens a case with
/// one.
#[test]
fn only_proven_mail_of_known_senders_counts() {
    let desk = Desk::new();
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    let mut forged = Notice::calm(5, "192.0.2.14");
    forged.is_proven = false;
    desk.hear(&forged);
    let mut in_spam = Notice::calm(6, "192.0.2.14");
    in_spam.found_in = FoundIn::Spam;
    desk.hear(&in_spam);
    assert_eq!(desk.check(61).len(), 1);

    let desk = Desk::new();
    let mut forged = Notice::attack(0, "192.0.2.14");
    forged.is_proven = false;
    desk.hear(&forged);
    let stranger = "robot@stranger.example";
    desk.hear(&Notice::attack(0, "192.0.2.14").from(stranger));
    assert!(desk.check(61).is_empty());

    // A new monitor has shown that it tells the end as well.
    desk.hear(&Notice::attack(100, "192.0.2.14").from(stranger));
    desk.hear(&Notice::calm(109, "192.0.2.14").from(stranger));
    desk.hear(&Notice::attack(200, "192.0.2.14").from(stranger));
    assert_eq!(desk.check(261).len(), 1);
}

/// Builds that only report failures have no pattern that could break.
#[test]
fn a_failure_is_watched_when_successes_are_told_as_well() {
    let desk = Desk::new();
    desk.hear(&Notice::new(0, "[alex/shop] Run failed: CI", ""));
    assert!(desk.check(100).is_empty());
    desk.hear(&Notice::new(101, "[alex/shop] Run succeeded: CI", ""));
    desk.hear(&Notice::new(200, "[alex/shop] Run failed: CI", ""));
    assert_eq!(desk.check(261).len(), 1);
}

/// A further reading may understand a mail differently.
#[test]
fn what_is_read_again_replaces_what_was_noted() {
    let desk = Desk::new();
    let mut end = Notice::calm(5, "192.0.2.14");
    desk.hear(&Notice::attack(0, "192.0.2.14"));
    desk.hear(&end);
    assert!(desk.notices.open().expect("read").is_empty());
    end.text = "The attack on 192.0.2.14 has not ended.".into();
    desk.hear(&end);
    let open = desk.notices.open().expect("read");
    assert_eq!(open[0].started_at, minute(0));
}

/// "Calls went down" in a newsletter is no trouble, and no mail will ever say
/// that it is over. A monitor writes to many too, but it reports ends.
#[test]
fn a_newsletter_starts_no_trouble() {
    let desk = Desk::new();
    let bulk = |at, subject: &str, text: &str| Notice {
        is_bulk: true,
        ..Notice::new(at, subject, text)
    };
    let text = "A locksmith writes the price on the van. Calls went down, orders went up.";
    desk.hear(&bulk(0, "Final notice for bad habits", text));
    assert!(desk.check(5 * DAY).is_empty());

    desk.hear(&bulk(
        6 * DAY,
        "Monitor is UP: My shop",
        "It answers again.",
    ));
    desk.hear(&bulk(7 * DAY, "Monitor is DOWN: My shop", "No answer."));
    assert_eq!(desk.check(7 * DAY + 61).len(), 1);
}
