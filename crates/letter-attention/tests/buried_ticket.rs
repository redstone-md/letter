//! The whole way of a message, from evidence to its place, with the real word
//! rules and the real sender check. All mail is invented.
//!
//! The core promise of Letter: a ticket between sixty notices of the same
//! sender is never ordinary, never spam and never silent, also when the words
//! are not understood.

#[path = "buried_ticket/afterwards.rs"]
mod afterwards;
#[path = "buried_ticket/calm.rs"]
mod calm;
#[path = "memory/history.rs"]
mod history;
#[path = "memory/ledger.rs"]
mod ledger;
#[path = "buried_ticket/letters.rs"]
mod letters;
#[path = "buried_ticket/own_servers.rs"]
mod own_servers;
#[path = "buried_ticket/strangers.rs"]
mod strangers;
#[allow(dead_code, reason = "shared with another test program")]
#[path = "buried_ticket/world.rs"]
mod world;

use std::collections::HashSet;

use chrono::TimeDelta;
use letter_attention::{
    Act, AlertCause, AlertSort, CaseChange, CaseState, Place, Placement, UnclearGroup,
};

use crate::{
    letters::{FOREIGN, HOST, Letter, TICKETS, notices},
    world::{Mailbox, hour},
};

const TWO_MONTHS: i64 = 60 * 24;

/// It stands in front of the user and an alert says so.
#[track_caller]
fn assert_noticed(placement: &Placement, about: &str) {
    let is_loud = placement
        .alert
        .as_ref()
        .is_some_and(|alert| alert.sort != AlertSort::Digest);
    let is_in_sight = matches!(placement.place, Place::NeedsMe | Place::Unclear);
    assert!(is_in_sight && is_loud, "{about}: {placement:#?}");
}

/// Sixty notices over a month, and what the user did about them.
fn after_notices(mailbox: &Mailbox, decided: Option<Act>) {
    for notice in notices() {
        if let Some(act) = decided {
            mailbox.decide_text(&notice, act);
        }
        mailbox.deliver(&notice);
    }
}

#[test]
fn a_ticket_is_noticed_in_every_language_with_and_without_word_rules() {
    for has_words in [true, false] {
        for decided in [None, Some(Act::StayVisible), Some(Act::Spam)] {
            for ticket in TICKETS.iter().chain(&FOREIGN) {
                for is_proven in [true, false] {
                    let mailbox = Mailbox::new(has_words);
                    after_notices(&mailbox, decided);
                    let about = format!(
                        "{}, words {has_words}, proven {is_proven}, notices {decided:?}",
                        ticket.language
                    );

                    let mut first = ticket.letter("417", hour(31 * 24));
                    first.is_spam = true;
                    if !is_proven {
                        first = first.unproven();
                    }
                    let placement = mailbox.deliver(&first);
                    assert_noticed(&placement, &about);
                    let is_alone = match &placement.group {
                        None => true,
                        Some(UnclearGroup::Text(key)) => !mailbox.has_seen(key, first.at),
                        Some(_) => false,
                    };
                    assert!(is_alone, "{about}: {:?}", placement.group);

                    // The same template with another number, long after the
                    // first one was settled.
                    mailbox.settle(&first);
                    let mut second = ticket.letter("902", hour(31 * 24 + TWO_MONTHS));
                    if !is_proven {
                        second = second.unproven();
                    }
                    let again = mailbox.deliver(&second);
                    assert_noticed(&again, &format!("{about}, second"));
                    let mark = |placement: Placement| placement.alert.map(|alert| alert.mark);
                    assert_ne!(mark(placement), mark(again), "{about}");
                }
            }
        }
    }
}

#[test]
fn an_understood_ticket_opens_a_case_with_its_date_and_an_alert_at_once() {
    for ticket in &TICKETS {
        let mailbox = Mailbox::new(true);
        after_notices(&mailbox, None);
        let arrival = hour(31 * 24);
        let letter = ticket.letter("417", arrival);

        let placement = mailbox.deliver(&letter);

        let language = ticket.language;
        assert_eq!(placement.place, Place::NeedsMe, "{language}");
        let sort = placement.alert.map(|alert| alert.sort);
        assert_eq!(sort, Some(AlertSort::AtOnce), "{language}");
        let case = mailbox.case_of(&letter);
        assert_eq!(case.state, CaseState::NeedsMe);
        assert_eq!(case.content.case_number.as_deref(), Some("417"));
        let due = case.content.due.and_then(|due| due.at);
        assert_eq!(due, Some(hour(32 * 24)), "{language}");
        assert!(case.content.has_countdown);
        assert!(case.content.consequence.is_some(), "{language}");
        assert_eq!(case.content.objects.len(), 1, "{language}");
    }
}

/// The noise around the ticket: one row for the undecided text about attacks
/// that begin, none for those that are over, and nothing at all to look at once
/// the user has decided.
#[test]
fn notices_never_open_a_case_and_are_ordinary_after_a_decision() {
    for (decided, expected) in [
        (None, Place::Unclear),
        (Some(Act::StayVisible), Place::Ordinary),
    ] {
        let mailbox = Mailbox::new(true);
        after_notices(&mailbox, decided);
        let later = TimeDelta::days(31);
        let mut groups = HashSet::new();
        for mut notice in notices() {
            notice.at += later;
            notice.content.written_at = Some(notice.at);
            notice.content.message_id = Some(format!("{}@host-nord.example", notice.at));
            let placement = mailbox.deliver(&notice);
            let is_over = notice.content.subject.starts_with("End");
            let expected = if is_over { Place::Ordinary } else { expected };
            assert_eq!(placement.place, expected, "{placement:#?}");
            assert_eq!(placement.case, CaseChange::None);
            groups.insert(placement.group);
        }
        assert_eq!(groups.len(), if decided.is_some() { 1 } else { 2 });
    }
}

/// Repetition makes no text of another language known.
#[test]
fn the_tenth_ticket_in_an_unknown_language_is_noticed_like_the_first() {
    for ticket in &FOREIGN {
        let mailbox = Mailbox::new(true);
        after_notices(&mailbox, Some(Act::StayVisible));
        for number in 0..10 {
            let letter = ticket.letter(&(500 + number).to_string(), hour((40 + number) * 24));
            let placement = mailbox.deliver(&letter);
            assert_noticed(&placement, &format!("{}, {number}", ticket.language));
        }
    }
}

#[test]
fn a_repeated_disk_warning_is_one_row_and_one_alert_a_day() {
    let mailbox = Mailbox::new(true);
    after_notices(&mailbox, None);
    let warning = |at| {
        let text = "This message was generated by the smartd daemon.\n\nThe following warning was \
                    logged: Device: /dev/sda, 8 Currently unreadable (pending) sectors";
        Letter::new(HOST, hour(at), "SMART error detected on host: web-7", text)
    };
    let start = 31 * 24;
    let placements = [start, start + 2, start + 26].map(|at| mailbox.deliver(&warning(at)));

    for placement in &placements {
        assert_noticed(placement, "disk");
        assert_eq!(placement.place, Place::Unclear);
        assert!(matches!(placement.group, Some(UnclearGroup::Text(_))));
        assert_eq!(placement.group, placements[0].group);
    }
    let marks = placements.map(|placement| placement.alert.map(|alert| alert.mark));
    assert_eq!(marks[0], marks[1]);
    assert_ne!(marks[0], marks[2]);
}

/// Nobody marked this host. What it sends shows that it runs the user's
/// servers.
#[test]
fn an_unknown_provider_keeps_its_texts_in_sight() {
    let mailbox = Mailbox::new(true);
    let from = "noreply@small-host.example";
    for week in 0..5 {
        let text = "The backup of your virtual server has failed.";
        let letter = Letter::new(from, hour(week * 7 * 24), "Backup report", text);
        assert_noticed(&mailbox.deliver(&letter), "backup");
    }
    let news = Letter::new(
        from,
        hour(900),
        "Changes",
        "Wir ziehen das Rechenzentrum um.",
    );
    assert_noticed(&mailbox.deliver(&news), "other text");
}

/// The rules read the beginning and the end of a very long text.
#[test]
fn a_demand_in_the_middle_of_a_long_text_does_not_become_ordinary() {
    let mailbox = Mailbox::new(true);
    let person = "mira@studio.example";
    mailbox.wrote_to(person, hour(-24));
    let padding = "We looked at the numbers of last week and found nothing new. ".repeat(150);
    let text = format!("{padding} Your account will be locked within 24 hours. {padding}");

    let short = Letter::new(person, hour(0), "Notes", "We looked at the numbers.");
    assert_eq!(mailbox.deliver(&short).place, Place::Ordinary);
    let long = mailbox.deliver(&Letter::new(person, hour(1), "Report", &text));

    assert_eq!(long.place, Place::Unclear, "{long:#?}");
    assert_ne!(long.alert.map(|alert| alert.cause), Some(AlertCause::Case));
}
