//! When a mail of the other side ends a case (5.4).

use letter_attention::{CaseState, ClosedBy, Place, ReasonValue, Rule, Standing};

use crate::{
    mail::{HOST, Mail, hour},
    world::{KNOWN, World, says},
};

fn open_ticket(world: &World) -> Mail {
    let text = "Please send us a statement within 24 hours.";
    let ticket = Mail::new(HOST, hour(0), "Complaint NN-417", text);
    assert_eq!(world.deliver(&ticket).place, Place::NeedsMe);
    ticket
}

fn news(text: &str) -> Mail {
    Mail::new(HOST, hour(5), "Complaint NN-417", text)
}

#[test]
fn a_past_fact_without_a_threat_closes_the_case() {
    let world = World::new();
    let ticket = open_ticket(&world);

    let placement = world.deliver(&news("Ticket NN-417 has been closed. Thank you."));

    assert_eq!(placement.place, Place::Ordinary);
    assert!(placement.alert.is_none());
    let case = world.case_of(&ticket);
    assert_eq!(case.state, CaseState::Done);
    assert_eq!(case.closed, Some((hour(5), ClosedBy::Them)));
}

#[test]
fn a_condition_or_a_threat_keeps_the_case_open() {
    let texts = [
        ("If you do not answer, the ticket will be closed.", false),
        (
            "Ticket closed: no answer received, the IP has been locked.",
            true,
        ),
        (
            "It has been closed. A new one opens within 24 hours: your server",
            true,
        ),
    ];
    for (text, is_said_closed) in texts {
        let world = World::new();
        let ticket = open_ticket(&world);
        let placement = world.deliver(&news(text));

        assert_eq!(placement.place, Place::NeedsMe, "{text}");
        assert!(placement.alert.is_some());
        let case = world.case_of(&ticket);
        assert_eq!(case.state, CaseState::NeedsMe);
        assert_eq!(case.is_said_closed, is_said_closed, "{text}");
        let is_told = says(&placement.reasons, Rule::Case, &ReasonValue::SaysClosed);
        assert_eq!(is_told, is_said_closed);
    }
}

#[test]
fn an_unconfirmed_sender_cannot_touch_a_case() {
    let world = World::new();
    let ticket = open_ticket(&world);
    world.knows(HOST, Standing::NotConfirmed, KNOWN);

    let placement = world.deliver(&news("Ticket NN-417 has been closed. Thank you."));

    assert_eq!(placement.place, Place::Unclear);
    let case = world.case_of(&ticket);
    assert_eq!((case.state, case.messages.len()), (CaseState::NeedsMe, 1));
}

#[test]
fn a_new_mail_reopens_a_settled_case_and_an_old_one_does_not() {
    let world = World::new();
    let ticket = open_ticket(&world);
    world.put(&ticket, CaseState::Done, hour(2));

    let mut older = news("We forward the complaint.");
    older.at = hour(-3);
    older.content.written_at = Some(hour(-3));
    assert_eq!(world.deliver(&older).place, Place::Ordinary);
    assert_eq!(world.case_of(&ticket).state, CaseState::Done);

    let placement = world.deliver(&news("We still have questions about this."));
    assert_eq!(placement.place, Place::NeedsMe);
    assert_eq!(world.case_of(&ticket).state, CaseState::NeedsMe);
    assert_eq!(world.case_of(&ticket).messages.len(), 3);
}
