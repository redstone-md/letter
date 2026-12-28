//! What looks like the end of a case or of a wait, and is none (5.3, 5.4).

use letter_attention::{Act, AlertCause, CaseState, Place, Relation, Rule, Standing, Target};
use letter_core::{CalendarMethod, CalendarPart, CalendarTime, DeliveryFailure};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, KNOWN, World},
};

const MIRA: &str = "mira@freemail.example";
const THREAT: &str = "Please send us a statement within 24 hours or it will be locked.";

/// A ticket that was answered and put away until Host Nord writes again.
fn waiting(world: &World, state: CaseState) -> (Mail, Mail) {
    let ticket = Mail::new(HOST, hour(0), "Complaint NN-417", THREAT);
    world.deliver(&ticket);
    let sent = Mail::sent(HOST, hour(1), "Re: Complaint NN-417").in_thread_of(&ticket);
    world.deliver(&sent);
    world.put(&ticket, state, hour(1));
    (ticket, sent)
}

fn automatic(mark: &str, text: &str) -> Mail {
    let mut mail = Mail::new(HOST, hour(2), "Complaint NN-417", text);
    mail.content.auto_submitted = Some(mark.into());
    mail
}

fn appointment(sent: i64, method: CalendarMethod, text: &str) -> Mail {
    let mut mail = Mail::new(MIRA, hour(sent), "Planning", text);
    mail.content.calendar = vec![CalendarPart {
        method,
        uid: "planning@freemail.example".into(),
        sequence: 0,
        title: "Planning".into(),
        location: String::new(),
        organiser: None,
        attendees: Vec::new(),
        starts: Some(CalendarTime {
            at: Some(hour(50)),
            written: String::new(),
            zone: "Europe/Prague".into(),
            is_whole_day: false,
        }),
        ends: None,
        recurrence: String::new(),
    }];
    mail
}

/// A bounce is automatic mail too. Without this the user waits for an answer to
/// a mail nobody got.
#[test]
fn a_bounce_ends_the_wait_at_once() {
    let world = World::new();
    let (ticket, sent) = waiting(&world, CaseState::Later);
    let from = "mailer-daemon@mx.example";
    world.knows(from, Standing::NotConfirmed, Relation::New);
    let mut bounce = Mail::new(from, hour(2), "Undelivered", "Sorry.").answering(&sent);
    bounce.content.auto_submitted = Some("auto-replied".into());
    bounce.content.failure = Some(DeliveryFailure {
        message_id: sent.content.message_id,
        recipient: Some(HOST.into()),
        status: "5.1.1".into(),
        explanation: "unknown address".into(),
    });

    let placement = world.deliver(&bounce);

    assert_eq!(placement.place, Place::NeedsMe);
    assert_eq!(placement.reasons[0].rule, Rule::MyMailFailed);
    let cause = placement.alert.map(|alert| alert.cause);
    assert_eq!(cause, Some(AlertCause::SendingFailed));
    assert_eq!(world.case_of(&ticket).state, CaseState::NeedsMe);
}

#[test]
fn automatic_mail_that_is_no_receipt_brings_the_case_back() {
    let demand = "We have received your request. Please send us a statement within 24 hours.";
    let foreign = "Ihr System wurde gesperrt.";
    for (mark, text, state) in [
        ("auto-replied", demand, CaseState::Later),
        ("auto-generated", foreign, CaseState::Later),
        ("auto-generated", foreign, CaseState::Done),
    ] {
        let world = World::new();
        let (ticket, sent) = waiting(&world, state);
        let placement = world.deliver(&automatic(mark, text).answering(&sent));

        assert_eq!(placement.place, Place::NeedsMe, "{text}");
        assert!(placement.alert.is_some());
        assert_eq!(world.case_of(&ticket).state, CaseState::NeedsMe);
    }
}

/// A mailbox without a sender check still learns that the answer is here.
#[test]
fn an_unconfirmed_answer_in_the_thread_counts_although_it_names_the_number() {
    let world = World::new();
    let (ticket, sent) = waiting(&world, CaseState::Later);
    world.knows(HOST, Standing::NotConfirmed, KNOWN);

    let answer = Mail::new(HOST, hour(5), "Re: Complaint NN-417", "Here it is.");
    assert_eq!(
        world.deliver(&answer.answering(&sent)).place,
        Place::NeedsMe
    );
    assert_eq!(world.case_of(&ticket).state, CaseState::NeedsMe);

    // Outside of the thread a number proves nothing, but the question does.
    let other = Mail::sent(HOST, hour(6), "another matter");
    let asks = Mail::new(HOST, hour(7), "Re: NN-417", "Which one is it?").answering(&other);
    assert_eq!(world.deliver(&asks).place, Place::NeedsMe);
    assert_ne!(world.case_of(&asks).id, world.case_of(&ticket).id);
    assert!(world.case_of(&asks).content.case_number.is_none());
}

#[test]
fn only_the_other_side_can_close_a_case() {
    let world = World::new();
    let (ticket, _) = waiting(&world, CaseState::NeedsMe);
    let stranger = Mail::new("eve@else.example", hour(3), "Re", "It has been closed.");

    world.deliver(&stranger.in_thread_of(&ticket));

    let case = world.case_of(&ticket);
    assert_eq!(
        (case.state, case.is_said_closed),
        (CaseState::NeedsMe, true)
    );
}

#[test]
fn a_cancellation_ends_its_own_appointment_and_no_question() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    world.deliver(&appointment(0, CalendarMethod::Request, "Planning"));
    let text = "Can you come next week instead?";
    let asks = appointment(1, CalendarMethod::Cancel, text);
    assert_eq!(world.deliver(&asks).place, Place::NeedsMe);

    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let question = Mail::new(MIRA, hour(0), "tent", "Do you need it?");
    world.deliver(&question);
    let other = appointment(1, CalendarMethod::Cancel, "Planning").in_thread_of(&question);
    world.deliver(&other);
    assert_eq!(world.case_of(&question).state, CaseState::NeedsMe);
}

#[test]
fn forwarding_a_question_or_being_away_does_not_answer_it() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    let question = Mail::new(MIRA, hour(0), "Friday", "Does Friday suit you?");
    world.deliver(&question);

    let forwarded = Mail::sent("colleague@firm.example", hour(1), "Fwd: Friday");
    let mut absent = Mail::sent(MIRA, hour(2), "Re: Friday");
    absent.content.auto_submitted = Some("auto-replied".into());
    for mail in [forwarded, absent] {
        world.deliver(&mail.in_thread_of(&question));
        assert_eq!(world.case_of(&question).state, CaseState::NeedsMe);
    }
}

/// "Stay visible" for an address is meant for people (section 3).
#[test]
fn a_choice_for_the_address_does_not_silence_new_texts_of_a_provider() {
    let world = World::new();
    world.decide(hour(0), Act::StayVisible, Target::Sender(HOST.into()));
    let ticket = Mail::new(HOST, hour(1), "Beschwerde", "Ihr System wird gesperrt.");
    assert_eq!(world.deliver(&ticket).place, Place::Unclear);
}
