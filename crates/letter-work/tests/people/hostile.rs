//! What a stranger, or a crooked clock, may try.

use chrono::Utc;
use letter_core::Address;
use letter_mail::People;

use crate::support::{Letters, day};

#[test]
fn a_forgotten_address_stays_away_although_a_clock_ran_ahead() {
    let letters = Letters::new();
    let tomorrow = (Utc::now() - day(0)).num_days() + 1;
    letters.to("Petr <petr@one.example>", tomorrow);
    let petr = Address::new("", "petr@one.example");
    letters.book.forget(&petr).expect("forgotten");
    letters.to("Petr <petr@one.example>", tomorrow);
    assert!(letters.offered("petr").is_empty());
}

#[test]
fn an_address_that_would_read_as_several_or_as_another_is_left_out() {
    let letters = Letters::new();
    for email in [
        "petr,boss@one.example",
        "petr;boss@one.example",
        "petr<boss@one.example",
        "\"petr\"@one.example",
        "pe\u{202e}tr@one.example",
        "petr\u{200b}@one.example",
        "petr\u{ad}@one.example",
    ] {
        letters.received(Address::new("Petr", email), 1);
    }
    assert!(letters.offered("petr").is_empty());

    // Another form of the same sign, and marks that nobody sees.
    let names = [
        ("boss＠bank.example", "x@one.example"),
        ("Eva\u{feff}\u{61c} Ma\u{ad}lá", "Eva Malá"),
    ];
    for (name, shown) in names {
        letters.received(Address::new(name, "x@one.example"), 1);
        assert_eq!(letters.who("x@one.example").name, shown);
    }
}

#[test]
fn mail_that_claims_to_be_from_the_user_teaches_nothing() {
    let letters = Letters::new();
    letters.from("Your Bank <me@firm.example>", 1);
    assert!(letters.offered("bank").is_empty());
    // A note to oneself does.
    letters.to("Me <me@firm.example>", 2);
    assert_eq!(letters.offered("me"), ["me@firm.example"]);
}
