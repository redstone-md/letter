//! A decision about one mail must not make noise out of the next ones.

use letter_attention::{Act, Place, ReasonValue, Target};

use crate::{
    letters::Letter,
    world::{Mailbox, hour},
};

const SHOP: &str = "notifications@paystile.example";
const NAMES: [&str; 10] = [
    "Owen Clarke",
    "Louis Perrin",
    "Aoife Byrne",
    "Jana Malá",
    "Marta Nowak",
    "Ivo Hrubý",
    "Lena Vogel",
    "Tom Baker",
    "Nina Rossi",
    "Karel Beran",
];

fn payment(day: i64, name: &str) -> Letter {
    let subject = format!("Payment from {name}");
    let text = format!(
        "{name} paid EUR 12.50.\n\nThe plan was renewed.\n\nThe list of payments has the details."
    );
    Letter::new(SHOP, hour(day * 24), &subject, &text)
}

fn is_held_as_changed(mailbox: &Mailbox, letter: &Letter) -> bool {
    let placement = mailbox.deliver(letter);
    let mut reasons = placement.reasons.iter();
    reasons.any(|it| it.value == ReasonValue::ChangedText)
}

#[test]
fn another_name_is_no_changed_text_once_many_names_were_seen() {
    let mailbox = Mailbox::new(true);
    for (day, name) in (0_i64..).zip(NAMES) {
        mailbox.deliver(&payment(day, name));
    }
    mailbox.decide_text(&payment(0, NAMES[0]), Act::StayVisible);
    assert!(!is_held_as_changed(&mailbox, &payment(20, "Greta Lind")));

    let mut remark = payment(21, "Hugo Maier");
    remark.content.alternatives[0].text += " He writes that he is moving to Porto.";
    assert!(is_held_as_changed(&mailbox, &remark));
}

#[test]
fn a_few_names_or_forged_ones_teach_nothing() {
    let few = Mailbox::new(true);
    let forged = Mailbox::new(true);
    for (day, name) in (0_i64..).zip(NAMES) {
        if day < 3 {
            few.deliver(&payment(day, name));
            forged.deliver(&payment(day, name));
        } else {
            forged.deliver(&payment(day, name).unproven());
        }
    }
    for mailbox in [few, forged] {
        mailbox.decide_text(&payment(0, NAMES[0]), Act::StayVisible);
        assert!(is_held_as_changed(&mailbox, &payment(20, "Greta Lind")));
    }
}

#[test]
fn the_next_issue_of_a_newsletter_is_not_held_back() {
    let issue = |day: i64, story: &str| {
        let text = format!("Morning, builders.\n\n{story}\n\nUnsubscribe any time.");
        let mut letter = Letter::new("hi@bytes.example", hour(day * 24), "Byte Breakfast", &text);
        letter.content.bulk.list_id = Some("bytes.example".into());
        letter.content.bulk.unsubscribe = Some("<https://bytes.example/u>".into());
        letter
    };
    let mailbox = Mailbox::new(true);
    let first = issue(0, "A database in a single file.");
    mailbox.deliver(&first);
    mailbox.decide_text(&first, Act::StayVisible);
    let next = issue(7, "Terminals are fun again.");
    assert!(!is_held_as_changed(&mailbox, &next));
}

/// "Stay visible" for an address was said about its usual mail.
#[test]
fn a_silenced_service_still_reaches_me_with_a_question() {
    let mailbox = Mailbox::new(true);
    let from = "team@quietmap.example";
    let mail = |day: i64, text: &str| Letter::new(from, hour(day * 24), "Map", text);
    mailbox.deliver(&mail(0, "The map was published."));
    mailbox.decide(hour(1), Act::StayVisible, Target::Sender(from.into()));

    let tells = mailbox.deliver(&mail(1, "The map was published again."));
    assert_eq!(tells.place, Place::Ordinary);
    let asks = mailbox.deliver(&mail(2, "Can you send us the new licence by Friday?"));
    assert_ne!(asks.place, Place::Ordinary);
}

/// A bank, a landlord or a school sends its notices with the marks of a
/// newsletter. What breaks with a hundred equal ones is news, in any words.
#[test]
fn what_a_sender_never_wrote_before_stays_in_sight() {
    let notice = |day: i64, text: &str| {
        let subject = format!("House letter {day}");
        let text = format!("Dear tenants,\n\n{text}\n\nUnsubscribe any time.");
        let mut letter = Letter::new("info@brookhouse.example", hour(day * 24), &subject, &text);
        letter.content.bulk.list_id = Some("brookhouse.example".into());
        letter.content.bulk.unsubscribe = Some("<https://brookhouse.example/u>".into());
        letter
    };
    let usual = "The stairs were cleaned.\n\nThe bins are empty.";
    let mailbox = Mailbox::new(true);
    for day in 0..10 {
        mailbox.deliver(&notice(day * 3, usual));
    }
    assert_eq!(mailbox.deliver(&notice(30, usual)).place, Place::Ordinary);
    let news = notice(31, "The stairs were cleaned.\n\nWater runs down your wall.");
    assert_ne!(mailbox.deliver(&news).place, Place::Ordinary);
    let elsewhere = notice(32, usual).link("https://brook-house-pay.example/x");
    assert_ne!(mailbox.deliver(&elsewhere).place, Place::Ordinary);
}

/// A state that is always the same is no name that changes each time.
#[test]
fn a_new_state_is_no_new_name() {
    let report = |day: i64, host: &str, state: &str| {
        let text = format!("Host: {host}\nResult: {state}\nThe copy has its own page.");
        Letter::new("copies@paystile.example", hour(day * 24), "Copies", &text)
    };
    let mailbox = Mailbox::new(true);
    for (day, host) in (0_i64..).zip(NAMES) {
        mailbox.deliver(&report(day * 3, host, "done"));
    }
    let usual = mailbox.deliver(&report(30, "Greta Lind", "done"));
    assert_eq!(usual.place, Place::Ordinary, "{:?}", usual.reasons);
    assert_ne!(
        mailbox.deliver(&report(31, "Hugo Maier", "damaged")).place,
        Place::Ordinary
    );
}
