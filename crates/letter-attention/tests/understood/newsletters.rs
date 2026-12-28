//! The marks of a newsletter prove nothing about what stands in it.

use letter_attention::{Place, UnclearGroup};

use crate::{TODAY, assert_in_sight, assert_silent, knows, newsletter, world::Mailbox};

const FROM: &str = "news@service.example";

const SERIOUS: [(&str, &str); 9] = [
    (
        "Ihre Nachricht",
        "Bitte nehmen Sie innerhalb von 24 Stunden Stellung, andernfalls müssen wir die \
         IP-Adresse sperren.",
    ),
    (
        "Ważna informacja",
        "Prosimy o potwierdzenie danych do piątku. W przeciwnym razie konto zostanie \
         zablokowane, a dane usunięte.",
    ),
    (
        "Ihre Domain",
        "Ihre Domain läuft am 25. Februar aus. Bitte verlängern Sie sie, sonst wird sie gelöscht.",
    ),
    (
        "Your domain",
        "Without confirmation the domain stops resolving in 15 days.",
    ),
    (
        "Transfer",
        "The transfer of the name to its new owner goes through on 19 February 2027.",
    ),
    (
        "New payee",
        "You added a new payee today. The amount of 4,800.00 leaves tonight. Wasn't you? Call us.",
    ),
    (
        "Tax office",
        "You still have to send your tax return for the last year.",
    ),
    (
        "Your disks",
        "Which of the two disks may we replace? Please confirm.",
    ),
    (
        "Ваш договор",
        "Осмотр квартиры новым владельцем состоится 20 февраля 2027 года.",
    ),
];

#[test]
fn a_notice_with_the_marks_of_a_newsletter_stays_in_sight() {
    for is_known in [true, false] {
        for (subject, text) in SERIOUS {
            let mailbox = Mailbox::new(true);
            if is_known {
                knows(&mailbox, FROM);
            }
            let placement = mailbox.deliver(&newsletter(FROM, TODAY, subject, text));
            assert_in_sight(&placement, text);
        }
    }
}

/// `Precedence: bulk` alone stands on the answers of help desks.
#[test]
fn a_question_with_the_mark_of_a_mass_mail_stays_in_sight() {
    let mailbox = Mailbox::new(true);
    let mut letter = newsletter(FROM, TODAY, "Your disks", SERIOUS[7].1);
    letter.content.bulk = Default::default();
    letter.content.precedence = Some("bulk".into());
    assert_in_sight(&mailbox.deliver(&letter), "disks");
}

fn issue(number: i64) -> (String, String) {
    let topics = [
        "Bees",
        "Bridges of the north",
        "How bread is baked",
        "Old maps",
    ];
    let topic = topics[usize::try_from(number).expect("small") % topics.len()];
    let text = format!(
        "Welcome to another issue of The Curious Reader.\n\n{topic}: what do you think about it? \
         Join us and tell your friends.\n\nThe Curious Reader is written by a small team in \
         Brno.\n\nYou can leave this list at any time."
    );
    (format!("{topic}, and more"), text)
}

#[test]
fn a_newsletter_that_looks_like_the_earlier_ones_is_ordinary() {
    let mailbox = Mailbox::new(true);
    let places: Vec<_> = (0..4)
        .map(|number| {
            let (subject, text) = issue(number);
            let letter = newsletter(FROM, number * 7 * 24, &subject, &text);
            let placement = mailbox.deliver(&letter);
            assert_silent(&placement, &subject);
            (placement.place, placement.group)
        })
        .collect();
    assert_eq!(places[0], (Place::Unclear, Some(UnclearGroup::BulkMail)));
    assert_eq!(places[3], (Place::Ordinary, None));

    // The same frame does not hide a demand.
    let demand = issue(1).1 + " You must confirm your subscription by 20 February 2027.";
    let letter = newsletter(FROM, TODAY, "Bridges", &demand);
    assert_in_sight(&mailbox.deliver(&letter), "demand");
}

#[test]
fn an_understood_newsletter_that_asks_for_nothing_is_ordinary_at_once() {
    let mailbox = Mailbox::new(true);
    let text = "This week we look back at the first railway of the country and the people who \
                built it. Their letters are now shown in the museum of the town.";
    let placement = mailbox.deliver(&newsletter(FROM, TODAY, "The first railway", text));
    assert_eq!(placement.place, Place::Ordinary, "{placement:#?}");
}
