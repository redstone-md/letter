//! When two texts are one text (5.5), with the cases of the prototype.

use letter_attention::{Act, Place, ReasonValue, Rule, Target};
use letter_core::ContentMark;

use crate::{
    mail::{HOST, Mail, hour},
    world::{World, says},
};

const NOTICE: &str = "Dear Alex,\n\nWe have just detected an attack on IP address 192.0.2.1 \
    (web-1.example.net). Traffic is now filtered and legitimate visitors are\nnot affected by it.\
    \n\nFiltering stays active for 26 hours after the end of the attack.\n\nYou can follow the \
    event here: https://panel.hostnord.example/ev/1\n\nNo action is needed on your side.\n\n\
    Reference AB12345, 28 Dec.\n\nCustomer support Mon-Fri 8:00-20:00.";
const SUBJECT: &str = "Attack detected on 192.0.2.1";

fn notice(change: impl Fn(&str) -> String) -> Mail {
    Mail::new(HOST, hour(0), SUBJECT, &change(NOTICE))
}

#[test]
fn numbers_names_dates_and_line_breaks_do_not_make_a_new_text() {
    let world = World::new();
    let known = world.keys(&notice(str::to_owned));

    let same = [
        notice(|text| {
            text.replace("192.0.2.1", "198.51.100.77")
                .replace("AB12345, 28 Dec", "QX99817, 3 января")
                .replace("ev/1", "ev/99182")
        }),
        notice(|text| text.replace("web-1", "a-much-longer-machine-name-14.customers")),
        notice(|text| {
            text.replace("are\nnot", "are not")
                .replace("an attack", "an\nattack")
        }),
        notice(|text| text.replace("26 hours", "1 hour")),
        notice(|text| text.replace("28 Dec", "28. prosince 2026 14:02 CET")),
    ];
    for mail in same {
        let text = &mail.content.alternatives[0].text;
        assert_eq!(world.keys(&mail), known, "{text}");
    }
}

#[test]
fn every_other_change_makes_a_new_text() {
    let world = World::new();
    let known = world.keys(&notice(str::to_owned));
    let filtered = "Traffic is now filtered and legitimate visitors are\nnot affected by it.";

    let other = [
        notice(|text| text.replace("by it.", "by it. Tell us what you did about it.")),
        notice(|text| text.replace(filtered, "")),
        notice(|text| text.replace("No action is needed on your side.", "")),
        notice(|text| text.replace("panel.hostnord.example", "panel-hostnord.example.org")),
        notice(|text| {
            let filler = "No action is needed on your side.\n\n".repeat(260);
            text.replace(
                "Reference",
                &format!("{filler}Tell us what you did.\n\nReference"),
            )
        }),
        notice(|_| "Panasz a szerverrel 192.0.2.1\nVálaszoljon 24 órán belül.".into()),
        notice(str::to_owned).link("https://hostnord-help.example.org/x"),
        notice(str::to_owned).file("complaint.pdf", "application/pdf"),
    ];
    for mail in other {
        let text = &mail.content.alternatives[0].text;
        assert_ne!(world.keys(&mail), known, "{text}");
    }
}

/// The reader sees only one of the alternatives, so each has to match.
#[test]
fn a_decision_needs_every_displayed_part_complete_and_equal() {
    let world = World::new();
    let picture = "https://cdn.hostnord.example/logo-1.png".to_owned();
    let page = |at, change: &dyn Fn(&mut letter_core::Alternative)| {
        let mut mail = Mail::new(HOST, hour(at), SUBJECT, NOTICE).html(NOTICE);
        mail.html_part().pictures = vec![picture.clone()];
        change(mail.html_part());
        mail
    };
    let approved = page(0, &|_| {});
    world.deliver(&approved);
    world.decide(hour(1), Act::StayVisible, world.text(&approved));

    assert_eq!(world.deliver(&page(2, &|_| {})).place, Place::Ordinary);

    let changed = [
        page(3, &|part| {
            part.text.push_str("\n\nTell us what you did about it.")
        }),
        page(4, &|part| {
            part.pictures
                .push("https://cdn.hostnord.example/note.png".into())
        }),
        page(5, &|part| part.is_complete = false),
        Mail::new(HOST, hour(6), SUBJECT, NOTICE),
    ];
    for mail in changed {
        let placement = world.deliver(&mail);
        assert_eq!(placement.place, Place::Unclear);
        let is_named = says(&placement.reasons, Rule::NewText, &ReasonValue::ChangedText);
        assert!(is_named, "{:?}", placement.reasons);
    }
}

#[test]
fn hostile_text_is_bounded_and_never_equal_to_a_decided_one() {
    let world = World::new();
    let endless = "Ж. a1b2 ".repeat(200_000);
    let mail =
        Mail::new(HOST, hour(0), "\u{202e}\u{0}: ::::: 99:99", &endless).html("\r\r\n@.://www.");
    let facts = world.facts(&mail);
    assert!(!facts.prints[0].is_complete);

    world.decide(hour(0), Act::StayVisible, world.text(&mail));
    assert_eq!(world.deliver(&mail).place, Place::Unclear);
    assert!(matches!(world.text(&mail), Target::Text(keys) if keys.len() == 2));
}

#[test]
fn an_amount_in_a_text_is_marked_for_the_search() {
    let world = World::new();
    let marks = |text| {
        world
            .facts(&Mail::new(HOST, hour(0), "Hosting", text))
            .marks
    };

    assert_eq!(marks("Za server účtujeme 1 250 Kč."), [ContentMark::Amount]);
    assert!(marks("The server moves on 31 March.").is_empty());
}
