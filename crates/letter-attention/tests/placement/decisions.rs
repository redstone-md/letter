//! What a decision of the user reaches, and what it does not (5.2, section 3).

use letter_attention::{Act, CaseState, Place, ReasonValue, Rule, Standing, Target};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, KNOWN, World, raises, says},
};

fn notice(at: i64, text: &str) -> Mail {
    Mail::new(HOST, hour(at), "Filter report 12", text)
}

const TEXT: &str = "The filter ran. Nothing was found. All is well.";

#[test]
fn a_decided_text_is_settled_until_it_changes() {
    for (act, place) in [
        (Act::StayVisible, Place::Ordinary),
        (Act::Spam, Place::Spam),
    ] {
        let world = World::new();
        let first = notice(0, TEXT);
        assert_eq!(world.deliver(&first).place, Place::Unclear);
        world.decide(hour(1), act, world.text(&first));

        assert_eq!(world.deliver(&notice(2, TEXT)).place, place);
        // The raise rules run before every decision.
        let threat = notice(3, &format!("{TEXT} The server will be suspended."));
        assert_eq!(world.deliver(&threat).place, Place::NeedsMe);
        let changed = world.deliver(&notice(4, &format!("{TEXT} Please look.")));
        assert_eq!(changed.place, Place::Unclear);
        assert!(says(
            &changed.reasons,
            Rule::NewText,
            &ReasonValue::ChangedText
        ));

        world.knows(HOST, Standing::NotConfirmed, KNOWN);
        assert_eq!(world.deliver(&notice(5, TEXT)).place, Place::Unclear);
    }
}

#[test]
fn always_forward_matches_loosely() {
    let world = World::new();
    let first = notice(0, TEXT);
    world.deliver(&first);
    world.decide(hour(1), Act::AlwaysForward, world.text(&first));

    let mut similar = notice(2, &TEXT.replace("All is well.", "One file was moved."));
    similar.content.subject = "Another subject".into();
    let placement = world.deliver(&similar);

    assert_eq!(placement.place, Place::NeedsMe);
    assert!(raises(&placement, Rule::YourPins));
}

#[test]
fn a_decision_about_one_mail_reaches_only_that_mail() {
    let world = World::new();
    let one = notice(0, TEXT);
    world.deliver(&one);
    let wishes = [
        (Act::Spam, Place::Spam),
        (Act::Later, Place::Later),
        (Act::Done, Place::Ordinary),
        (Act::NeedsMe, Place::NeedsMe),
    ];
    for (act, place) in wishes {
        world.decide(hour(1), act, Target::Mail(one.key()));
        assert_eq!(world.deliver(&one).place, place);
    }
    assert_eq!(world.deliver(&notice(2, TEXT)).place, Place::Unclear);
    assert!(world.case_of(&one).content.due.is_none());
}

/// A date of an unconfirmed sender counts down only after a click.
#[test]
fn a_case_made_by_hand_has_no_countdown_until_the_date_is_confirmed() {
    let world = World::new();
    world.knows(HOST, Standing::NotConfirmed, KNOWN);
    let mail = notice(0, "Please send us a statement within 24 hours.");
    world.deliver(&mail);
    world.decide(hour(1), Act::NeedsMe, Target::Mail(mail.key()));
    assert!(world.deliver(&mail).alert.is_none());
    assert!(!world.case_of(&mail).content.has_countdown);

    world.decide(hour(2), Act::ConfirmDate, Target::Mail(mail.key()));
    assert_eq!(world.deliver(&mail).place, Place::NeedsMe);
    assert!(world.case_of(&mail).content.has_countdown);
}

#[test]
fn a_text_that_is_no_case_stays_in_sight() {
    let world = World::new();
    let advert = notice(0, "The offer expires within 24 hours.");
    assert_eq!(world.deliver(&advert).place, Place::NeedsMe);
    world.decide(hour(1), Act::NotACase, world.text(&advert));

    let next = world.deliver(&notice(2, "The offer expires within 24 hours."));
    assert_eq!(next.place, Place::Unclear);
}

#[test]
fn a_silenced_person_still_reaches_me_with_a_question() {
    let world = World::new();
    let from = "colleague@host-nord.example";
    world.knows(from, Standing::Proven, FRIEND);
    world.decide(hour(0), Act::StayVisible, Target::Sender(from.into()));

    let tells = world.deliver(&Mail::new(from, hour(1), "Lunch", "It was nice."));
    assert_eq!(tells.place, Place::Ordinary);
    let asks = Mail::new(from, hour(2), "Lunch", "Again on Friday?");
    assert_eq!(world.deliver(&asks).place, Place::NeedsMe);
    assert_eq!(world.case_of(&asks).state, CaseState::NeedsMe);
}
