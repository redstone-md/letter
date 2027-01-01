//! Urgent mail by proof and relation (5.6), and spam (5.2 step 5).

use letter_attention::{
    Address, AlertCause, AlertSort, CaseChange, Place, Relation, Standing, UnclearGroup,
};

use crate::{
    mail::{HOST, Mail, hour},
    world::{World, raises},
};

const STRANGER: &str = "desk@abuse-desk.example";

fn urgent(from: &str, at: i64, about: &str) -> Mail {
    let text = format!("{about} will be suspended within 24 hours.");
    Mail::new(from, hour(at), "Complaint", &text)
}

#[test]
fn a_stranger_who_names_my_server_gets_a_row_a_date_and_an_alert() {
    for standing in [
        Standing::Proven,
        Standing::NotConfirmed,
        Standing::Contradicted,
    ] {
        let world = World::new();
        world.knows(STRANGER, standing, Relation::New);
        let mail = urgent(STRANGER, 0, "web-1");
        let placement = world.deliver(&mail);

        assert_eq!((placement.place, &placement.group), (Place::Unclear, &None));
        assert_eq!(placement.case, CaseChange::None);
        assert!(raises(&placement, letter_attention::Rule::DateAndRequest));
        let alert = placement.alert.expect("an alert");
        let wish = (alert.sort, alert.cause, alert.is_unconfirmed);
        let is_unconfirmed = standing != Standing::Proven;
        assert_eq!(
            wish,
            (AlertSort::Collected, AlertCause::MyObject, is_unconfirmed)
        );
    }
}

#[test]
fn strangers_nobody_confirmed_share_one_line_without_an_alert() {
    let world = World::new();
    world.knows(STRANGER, Standing::NotConfirmed, Relation::New);
    let placement = world.deliver(&urgent(STRANGER, 0, "Your account"));

    assert_eq!(placement.place, Place::Unclear);
    assert_eq!(placement.group, Some(UnclearGroup::UnconfirmedUrgent));
    assert_eq!(placement.alert.map(|it| it.sort), Some(AlertSort::Digest));
}

/// A forged mail in the morning does not use up the alert of the real one.
#[test]
fn a_forged_and_a_real_ticket_are_two_alerts() {
    let world = World::new();
    world.knows(HOST, Standing::NotConfirmed, crate::world::KNOWN);
    let forged = urgent(HOST, 0, "web-1").link("https://host-nord.example.org/pay");
    let real = urgent(HOST, 9, "web-1").link("https://host-nord.example/ticket");
    let [forged, real, again] = [forged, real.clone(), real].map(|mail| world.deliver(&mail));

    for placement in [&forged, &real] {
        assert_eq!((placement.place, &placement.group), (Place::Unclear, &None));
    }
    let mark = |placement: &letter_attention::Placement| {
        let alert = placement.alert.as_ref().expect("an alert");
        (alert.sort, alert.mark.clone())
    };
    assert_eq!(mark(&forged).0, AlertSort::Collected);
    assert_ne!(mark(&forged), mark(&real));
    assert_eq!(mark(&real), mark(&again));
}

#[test]
fn the_filter_sets_aside_only_strangers_who_ask_for_nothing() {
    let place = |standing, relation, text: &str| {
        let world = World::new();
        world.knows(STRANGER, standing, relation);
        // Words alone are no proof, so it names no recipient either.
        let mut mail = Mail::new(STRANGER, hour(0), "Hello", text);
        mail.content.to = vec![Address::new("Recipients", STRANGER)];
        mail.is_spam = true;
        world.deliver(&mail).place
    };
    let unsure = Standing::NotConfirmed;
    assert_eq!(place(unsure, Relation::New, "Take the bonus."), Place::Spam);
    assert_eq!(
        place(unsure, Relation::New, "It will be locked."),
        Place::Unclear
    );
    assert_eq!(
        place(unsure, Relation::KnownOrganisation, "Take it."),
        Place::Unclear
    );
    assert_eq!(
        place(Standing::Proven, Relation::New, "Is it yours?"),
        Place::Unclear
    );
}

/// A code is worth nothing in the next digest.
#[test]
fn a_one_time_code_alerts_at_once() {
    let world = World::new();
    let text = "Your verification code is 482913. It is valid for 10 minutes.";
    let placement = world.deliver(&Mail::new(
        "noreply@forum.example",
        hour(0),
        "Sign in",
        text,
    ));

    assert_eq!(placement.place, Place::Unclear);
    let alert = placement.alert.expect("an alert");
    assert_eq!(
        (alert.sort, alert.cause),
        (AlertSort::AtOnce, AlertCause::Code)
    );
}
