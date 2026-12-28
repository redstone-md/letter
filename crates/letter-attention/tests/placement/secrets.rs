//! Codes and sign-ins, which programs that read mail do not get.

use letter_attention::Standing;
use letter_core::{ContentMark, SectionKind};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, World},
};

const SHOP: &str = "hello@shop.example";
const CODE: &str = "Your sign-in code is 482913.";

#[test]
fn a_code_is_marked_wherever_it_stands() {
    let world = World::new();
    let long = format!("{}\n{CODE}", "Nothing to see here. ".repeat(1_000));
    let quoted = format!("Can you try this one?\n{CODE}");
    let mails = [
        Mail::new(SHOP, hour(0), "Hello", CODE).bulk(),
        Mail::new(SHOP, hour(1), "Hello again", &long),
        Mail::new(SHOP, hour(2), "Quoted", &quoted).section_from("Your", SectionKind::Quoted),
        Mail::new(SHOP, hour(3), "Page", "See the page.").html(CODE),
    ];
    for mail in mails {
        let marks = world.facts(&mail).marks;
        assert_eq!(marks, [ContentMark::Code], "{}", mail.content.subject);
    }
}

#[test]
fn a_reset_link_is_marked_whoever_the_service_writes_as() {
    let world = World::new();
    let text = "Open this page to choose a new one.";
    let reset = Mail::new(SHOP, hour(0), "Reset your password", text);
    // It names a server of the user, so its kind is not `Security`.
    let service = Mail::new(HOST, hour(1), "New login on web-1", "192.0.2.7");
    for mail in [reset, service] {
        let marks = world.facts(&mail).marks;
        assert_eq!(marks, [ContentMark::SignIn], "{}", mail.content.subject);
    }
}

#[test]
fn talk_between_people_is_marked_only_for_what_was_passed_on() {
    let world = World::new();
    let text = "The new login page looks good.\nReset your password here";
    let talk = Mail::new("jana@mail.example", hour(0), "Page", text);
    world.knows("jana@mail.example", Standing::Proven, FRIEND);
    assert!(world.facts(&talk).marks.is_empty());
    let passed_on = talk.section_from("Reset", SectionKind::Forwarded);
    assert_eq!(world.facts(&passed_on).marks, [ContentMark::SignIn]);

    let mine = Mail::sent(SHOP, hour(1), "New login page");
    assert!(world.facts(&mine).marks.is_empty());
}
