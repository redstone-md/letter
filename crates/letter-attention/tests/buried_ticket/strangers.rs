//! Urgent mail from senders nobody could confirm, or nobody knows.

use letter_attention::{
    AlertCause, AlertLimit, AlertSort, CaseChange, Place, ReasonValue, Rule, UnclearGroup,
};

use crate::{
    after_notices, assert_noticed,
    letters::{HOST, Letter, TICKETS},
    world::{Mailbox, hour},
};

#[test]
fn a_forged_ticket_in_the_morning_does_not_silence_the_real_one_in_the_evening() {
    for ticket in &TICKETS {
        let mailbox = Mailbox::new(true);
        after_notices(&mailbox, None);
        let morning = 31 * 24;
        let forged = ticket
            .letter("111", hour(morning))
            .unproven()
            .link("https://host-nord.example.org/pay");
        let real = ticket
            .letter("417", hour(morning + 9))
            .unproven()
            .link("https://host-nord.example/ticket");

        let [forged, real] = [forged, real].map(|letter| mailbox.deliver(&letter));

        assert_noticed(&forged, ticket.language);
        assert_noticed(&real, ticket.language);
        let [forged, real] = [forged, real].map(|placement| {
            assert_eq!(placement.place, Place::Unclear);
            assert_eq!(placement.case, CaseChange::None);
            placement.alert.expect("an alert")
        });
        assert_ne!(forged.mark, real.mark);
        assert!(forged.is_unconfirmed && real.is_unconfirmed);
        assert!(AlertLimit::allows(&real, &[]));
    }
}

#[test]
fn a_proven_stranger_who_names_my_server_gets_a_row_a_date_and_an_alert() {
    let mailbox = Mailbox::new(true);
    let text = "We received a complaint about web-1. Please answer within 24 hours, otherwise the \
                server will be suspended.";
    let placement = mailbox.deliver(&Letter::new(
        "desk@abuse-desk.example",
        hour(0),
        "Complaint",
        text,
    ));

    assert_eq!((placement.place, &placement.group), (Place::Unclear, &None));
    let alert = placement.alert.as_ref().expect("an alert");
    let wish = (alert.sort, alert.cause, alert.is_unconfirmed);
    assert_eq!(wish, (AlertSort::Collected, AlertCause::MyObject, false));
    let date = placement
        .reasons
        .iter()
        .find(|reason| reason.rule == Rule::DateAndRequest)
        .expect("the date is a reason");
    assert!(matches!(&date.value, ReasonValue::Quote(words) if words.contains("24 hours")));
}

#[test]
fn unconfirmed_strangers_share_one_line_and_stay_quiet() {
    let mailbox = Mailbox::new(true);
    let text = "Your account will be suspended within 24 hours. Confirm your password.";
    let letter = Letter::new("info@bank-alerts.example", hour(0), "Last warning", text).unproven();
    let placement = mailbox.deliver(&letter);

    assert_eq!(placement.place, Place::Unclear);
    assert_eq!(placement.group, Some(UnclearGroup::UnconfirmedUrgent));
    assert_eq!(
        placement.alert.map(|alert| alert.sort),
        Some(AlertSort::Digest)
    );
}

/// The provider's own server broke, so mail that was always signed is not.
#[test]
fn a_known_provider_that_fails_the_check_is_still_announced() {
    let mailbox = Mailbox::new(true);
    after_notices(&mailbox, None);
    let text = "Your server will be suspended within 24 hours.";
    let letter = Letter::new(HOST, hour(31 * 24), "Overdue", text).unproven();

    assert_noticed(&mailbox.deliver(&letter), "unproven");
}
