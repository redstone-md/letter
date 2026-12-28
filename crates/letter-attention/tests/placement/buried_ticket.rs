//! The ticket among sixty notices: never ordinary, never spam, never silent.

use letter_attention::{AlertSort, CaseState, Place, Placement, Standing, UnclearGroup};

use crate::{
    mail::{HOST, Mail, hour},
    world::{KNOWN, World},
};

const TICKETS: [(&str, &str); 4] = [
    (
        "Abuse complaint NN-417",
        "We received a complaint about web-1. Please send us a statement within 24 hours or the \
         IP will be locked.",
    ),
    (
        "Жалоба NN-417",
        "Поступила жалоба на web-1. Ответьте до завтра, иначе IP будет заблокирован.",
    ),
    (
        "Beschwerde NN-417",
        "Ihr System ist betroffen. Bitte antworten Sie bis morgen, sonst wird die IP gesperrt.",
    ),
    (
        "Panasz NN-417",
        "A szerver miatt panasz érkezett. Válaszoljon holnapig, különben letiltjuk az IP-t.",
    ),
];

fn sixty_notices(world: &World) {
    for number in 0..60 {
        let state = if number % 2 == 0 { "started" } else { "ended" };
        let text = format!(
            "Attack on 192.0.2.{number} {state} at 0{}:12. DDoS filter.",
            number % 10
        );
        let subject = format!("Attack {state}: 192.0.2.{number}");
        world.deliver(&Mail::new(HOST, hour(number), &subject, &text));
    }
}

fn is_noticed(placement: &Placement) -> bool {
    let is_loud = placement
        .alert
        .as_ref()
        .is_some_and(|alert| alert.sort != AlertSort::Digest);
    matches!(placement.place, Place::NeedsMe | Place::Unclear) && is_loud
}

#[test]
fn a_ticket_is_noticed_in_every_language_and_without_any_word_rules() {
    for is_deaf in [false, true] {
        for standing in [Standing::Proven, Standing::NotConfirmed] {
            for (subject, text) in TICKETS {
                let world = World::new();
                sixty_notices(&world);
                *world.words.is_deaf.lock().expect("words") = is_deaf;
                world.knows(HOST, standing, KNOWN);

                let mut first = Mail::new(HOST, hour(70), subject, text);
                first.is_spam = true;
                let placement = world.deliver(&first);
                assert!(is_noticed(&placement), "{subject}: {placement:?}");

                // Two months later the same template comes with a new number.
                let other = subject.replace("417", "500");
                let second = Mail::new(HOST, hour(70 + 24 * 60), &other, text);
                let again = world.deliver(&second);
                assert!(is_noticed(&again), "{other}: {again:?}");
                assert_ne!(
                    placement.alert.map(|alert| alert.mark),
                    again.alert.map(|alert| alert.mark)
                );
            }
        }
    }
}

#[test]
fn undecided_notices_are_one_row_and_one_alert_a_day() {
    let world = World::new();
    let smart = |at| {
        let text = "Device /dev/sda on web-7: 8 pending sectors. SMART disk check.";
        Mail::new(HOST, hour(at), "SMART error", text)
    };
    let first = world.deliver(&smart(0));
    let second = world.deliver(&smart(2));
    let next_day = world.deliver(&smart(30));

    for placement in [&first, &second, &next_day] {
        assert_eq!(placement.place, Place::Unclear);
        assert!(matches!(placement.group, Some(UnclearGroup::Text(_))));
        assert_eq!(placement.group, first.group);
    }
    let mark = |placement: &Placement| placement.alert.as_ref().map(|it| it.mark.clone());
    assert_eq!(mark(&first), mark(&second));
    assert_ne!(mark(&first), mark(&next_day));
}

/// A host nobody marked is found out by what it sends.
#[test]
fn an_unknown_provider_keeps_its_texts_visible() {
    let world = World::new();
    let from = "noreply@small-host.example";
    world.knows(from, Standing::Proven, KNOWN);
    let text = "The backup of your virtual server failed.";

    let placement = world.deliver(&Mail::new(from, hour(0), "Backup report", text));

    assert!(is_noticed(&placement), "{placement:?}");
}

#[test]
fn a_ticket_opens_a_case_with_date_and_consequence() {
    let world = World::new();
    let (subject, text) = TICKETS[0];
    let ticket = Mail::new(HOST, hour(0), &format!("Re: [EXTERNAL] {subject}"), text);
    let placement = world.deliver(&ticket);

    assert_eq!(placement.place, Place::NeedsMe);
    assert_eq!(placement.alert.map(|it| it.sort), Some(AlertSort::AtOnce));
    let case = world.case_of(&ticket);
    assert_eq!(case.state, CaseState::NeedsMe);
    assert_eq!(case.content.title, subject);
    assert_eq!(case.content.case_number.as_deref(), Some("NN-417"));
    assert_eq!(case.content.objects.len(), 1);
    assert!(case.content.has_countdown);
    assert_eq!(case.content.due.and_then(|due| due.at), Some(hour(24)));
    assert_eq!(
        case.content.consequence.map(|it| it.text),
        Some("locked".into())
    );
}
