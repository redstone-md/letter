//! Invitations and their end (R9).

use letter_attention::{CaseState, ClosedBy, Place, ReasonValue, Rule, Standing};
use letter_core::{Address, CalendarMethod, CalendarPart, CalendarTime};

use crate::{
    mail::{ME, Mail, hour},
    world::{FRIEND, World, says},
};

const MIRA: &str = "mira@firm.example";

fn invitation(sent: i64, method: CalendarMethod, sequence: u32, starts: i64) -> Mail {
    let mut mail = Mail::new(MIRA, hour(sent), "Planning", "Planning");
    mail.content.calendar = vec![CalendarPart {
        method,
        uid: "planning@firm.example".into(),
        sequence,
        title: "Planning".into(),
        location: String::new(),
        organiser: Some(Address::new("Mira", MIRA)),
        attendees: vec![Address::new("", ME)],
        starts: Some(CalendarTime {
            at: Some(hour(starts)),
            written: String::new(),
            zone: "Europe/Prague".into(),
            is_whole_day: false,
        }),
        ends: None,
        recurrence: String::new(),
    }];
    mail
}

#[test]
fn an_invitation_moves_and_ends_with_its_case() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let first = invitation(0, CalendarMethod::Request, 0, 50);
    let placement = world.deliver(&first);
    assert_eq!(placement.place, Place::NeedsMe);
    let value = ReasonValue::Invitation(Some(hour(50)));
    assert!(says(&placement.reasons, Rule::Invitation, &value));
    world.put(&first, CaseState::Done, hour(1));

    let repeated = invitation(2, CalendarMethod::Request, 0, 50);
    assert_eq!(world.deliver(&repeated).place, Place::Ordinary);

    let moved = invitation(3, CalendarMethod::Request, 1, 70);
    assert_eq!(world.deliver(&moved).place, Place::NeedsMe);
    let due = world.case_of(&first).content.due.and_then(|due| due.at);
    assert_eq!(due, Some(hour(70)));

    let cancelled = invitation(4, CalendarMethod::Cancel, 2, 70);
    let placement = world.deliver(&cancelled);
    assert_eq!(placement.place, Place::Ordinary);
    assert_eq!(placement.reasons[0].value, ReasonValue::InvitationCancelled);
    let closed = world.case_of(&first).closed.map(|(_, by)| by);
    assert_eq!(closed, Some(ClosedBy::Invitation));
}

#[test]
fn an_unconfirmed_cancellation_takes_nothing_away() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let first = invitation(0, CalendarMethod::Request, 0, 50);
    world.deliver(&first);
    world.knows(MIRA, Standing::NotConfirmed, FRIEND);

    let placement = world.deliver(&invitation(1, CalendarMethod::Cancel, 1, 50));

    assert_eq!(placement.place, Place::Unclear);
    assert_eq!(world.case_of(&first).state, CaseState::NeedsMe);
}

#[test]
fn an_appointment_that_is_over_asks_for_nothing() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let late = invitation(60, CalendarMethod::Request, 0, 50);

    assert_eq!(world.deliver(&late).place, Place::Ordinary);
}

#[test]
fn a_whole_day_lasts_until_midnight_and_unknown_times_are_not_compared() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let with_start = |sent, sequence, at, is_whole_day| {
        let mut mail = invitation(sent, CalendarMethod::Request, sequence, 0);
        let starts = mail.content.calendar[0].starts.as_mut().expect("a start");
        (starts.at, starts.is_whole_day) = (at, is_whole_day);
        mail
    };
    let today = with_start(8, 0, Some(hour(0)), true);
    assert_eq!(world.deliver(&today).place, Place::NeedsMe);

    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let first = with_start(0, 0, None, false);
    world.deliver(&first);
    world.put(&first, CaseState::Done, hour(1));
    let moved = with_start(2, 1, None, false);
    assert_eq!(world.deliver(&moved).place, Place::NeedsMe);
}
