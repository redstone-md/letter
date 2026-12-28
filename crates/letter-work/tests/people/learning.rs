use letter_core::{BulkMarks, DeliveryFailure, MessageContent};
use letter_mail::People;

use crate::support::{Letters, day, received};

#[test]
fn machines_and_circulars_are_not_people() {
    let letters = Letters::new();
    for robot in [
        "no-reply",
        "noreply+a1",
        "shop.no-reply",
        "do_not_reply",
        "bounces-77",
        "mailer-daemon",
        "reply+a8f0",
        "notifications",
    ] {
        letters.from(&format!("Robot <{robot}@one.example>"), 1);
        letters.to(&format!("Robot <{robot}@one.example>"), 1);
    }
    let person = received("Robot <robot@one.example>");
    let marked = [
        MessageContent {
            bulk: BulkMarks {
                unsubscribe: Some("<https://one.example/u>".into()),
                ..BulkMarks::default()
            },
            ..person.clone()
        },
        MessageContent {
            precedence: Some("bulk".into()),
            ..person.clone()
        },
        MessageContent {
            auto_submitted: Some("auto-generated".into()),
            ..person.clone()
        },
        MessageContent {
            failure: Some(DeliveryFailure::default()),
            ..person.clone()
        },
        MessageContent {
            flagged_as_spam: true,
            ..person.clone()
        },
        received("Robot <robot@one.example>, Robot <robot@two.example>"),
        received("Robot <robot>"),
        MessageContent::default(),
    ];
    for content in &marked {
        letters.learn(content, "me@firm.example", false, 1);
    }
    assert!(letters.offered("robot").is_empty());

    let by_hand = MessageContent {
        auto_submitted: Some("no".into()),
        ..person
    };
    letters.learn(&by_hand, "me@firm.example", false, 1);
    letters.from("Arno Reply <arno.reply@one.example>", 1);
    assert_eq!(letters.offered("robot"), ["robot@one.example"]);
    assert_eq!(letters.offered("arno"), ["arno.reply@one.example"]);
}

#[test]
fn the_order_of_reading_does_not_matter() {
    let read = |order: &[i64]| {
        let letters = Letters::new();
        for at in order {
            match at {
                1 => letters.to("J. Novák <jan@one.example>", 1),
                2 => letters.from("Jan Novák <jan@one.example>", 2),
                3 => letters.to_by("shop@other.example", "jan@one.example", 3),
                _ => letters.from("Jan <jan@one.example>", 0),
            }
        }
        let person = letters.who("jan@one.example");
        (person.name, person.addresses, letters.offered("novak"))
    };
    let expected = read(&[4, 1, 2, 3]);
    assert_eq!(expected.0, "Jan Novák");
    assert_eq!(expected.1[0].heard_at, Some(day(2)));
    assert_eq!(expected.1[0].written_at.len(), 2);
    assert_eq!(expected.2, ["jan@one.example"]);
    assert_eq!(read(&[3, 2, 1, 4]), expected);
    assert_eq!(read(&[2, 2, 4, 3, 1, 2, 4]), expected);
}

#[test]
fn a_name_from_mail_cannot_pretend_or_break_anything() {
    let letters = Letters::new();
    letters.from("boss@bank.example <x@one.example>", 1);
    assert_eq!(letters.who("x@one.example").name, "x@one.example");
    assert!(letters.offered("boss").is_empty());

    letters.from("Eva\u{202e} \n Malá <eva@one.example>", 1);
    assert_eq!(letters.who("eva@one.example").name, "Eva Malá");

    let endless = "щ-\u{fdfa}~ ".repeat(50_000);
    letters.from(&format!("{endless} <long@one.example>"), 1);
    assert!(letters.who("long@one.example").name.chars().count() <= 120);
    letters.offered(&endless);
}

#[test]
fn mail_from_the_far_future_is_not_believed() {
    let letters = Letters::new();
    letters.from("Eva <eva@one.example>", 400_000);
    assert!(
        letters
            .book
            .person_of("eva@one.example")
            .expect("read")
            .is_none()
    );
}
