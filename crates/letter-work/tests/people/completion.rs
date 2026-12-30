use letter_core::{AccountId, Address};
use letter_mail::People;

use crate::support::{Letters, day};

#[test]
fn addresses_come_in_the_order_of_real_use() {
    let letters = Letters::new();
    letters.from("Jan Heard <jan.heard@one.example>", 90);
    letters.to_by(
        "shop@other.example",
        "Jan Other <jan.other@one.example>",
        80,
    );
    letters.to("Jan Early <jan.early@one.example>", 10);
    letters.to("Jan Late <jan.late@one.example>", 20);

    assert_eq!(
        letters.offered("j"),
        [
            "jan.late@one.example",
            "jan.early@one.example",
            "jan.other@one.example",
            "jan.heard@one.example",
        ]
    );
    assert_eq!(
        letters.offered_to("shop@other.example", "jan")[0],
        "jan.other@one.example"
    );
    let account = AccountId::from_address("me@firm.example");
    let first = letters.book.complete("jan", &account, 1).expect("one");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].written_at, Some(day(20)));
    assert_eq!(first[0].address.name, "Jan Late");
}

/// The search for mail and the completion know the same spellings.
#[test]
fn a_name_is_found_however_its_letters_are_typed() {
    for (name, typed) in [
        ("Ħamrun Borg", "hamrun"),
        ("Дар’я П’ятак", "пятак"),
        ("Дар’я П’ятак", "даря"),
        ("Ґанна Лис", "ганна"),
    ] {
        let letters = Letters::new();
        letters.to(&format!("{name} <one@mill.example>"), 1);
        assert_eq!(letters.offered(typed), ["one@mill.example"], "{typed}");
    }
}

#[test]
fn every_word_begins_the_name_or_the_address() {
    let letters = Letters::new();
    letters.to("Jiří Dvořák <dvorak.j@firm.example>", 1);
    letters.to("Anna-Marie O’Brien <am@mill.example>", 2);
    letters.to("Łukasz Groß <lg@mill.example>", 3);

    let dvorak = ["dvorak.j@firm.example"];
    for typed in [
        "d",
        "Dvořák",
        "dvorak jir",
        "JIŘ",
        "dvorak.j@fi",
        "firm",
        "@f",
        "j@firm",
        "\"Jiří Dvořák\" <dvorak.j@firm.example>",
    ] {
        assert_eq!(letters.offered(typed), dvorak, "{typed}");
    }
    for typed in ["marie", "anna o'b", "obrien"] {
        assert_eq!(letters.offered(typed), ["am@mill.example"], "{typed}");
    }
    assert_eq!(letters.offered("lukasz gross"), ["lg@mill.example"]);
    // The middle of a word, a domain by two letters, and nothing at all.
    for typed in ["vorak", "mi", "", "  ", "<>", "%", "dvorak marie"] {
        assert!(letters.offered(typed).is_empty(), "{typed}");
    }
}

#[test]
fn cyrillic_and_latin_find_each_other() {
    let letters = Letters::new();
    letters.to("Сергей Щукин <s1@one.example>", 1);
    letters.to("Олена Дем'янчук <s2@one.example>", 2);
    letters.to("Alexandr Zhukov <s3@one.example>", 3);
    letters.to("Дмитрий Йовчев <s4@one.example>", 4);

    for (typed, found) in [
        ("серг", "s1@one.example"),
        ("sergey shch", "s1@one.example"),
        ("sergej", "s1@one.example"),
        ("ДЕМ’ЯН", "s2@one.example"),
        ("demianchuk", "s2@one.example"),
        ("Александр Жуков", "s3@one.example"),
        ("dmitry", "s4@one.example"),
        // The same letter in two pieces.
        ("и\u{306}ов", "s4@one.example"),
    ] {
        assert_eq!(letters.offered(typed), [found], "{typed}");
    }
    // Sh is another letter than s when both names are Cyrillic.
    letters.to("Шевченко <t5@one.example>", 5);
    assert!(!letters.offered("с").contains(&"t5@one.example".into()));
}

#[test]
fn a_forgotten_address_returns_when_the_user_writes_again() {
    let letters = Letters::new();
    let now = chrono::Utc::now();
    letters.to("Petr <petr@one.example>", 1);
    let petr = Address::new("Petr", "Petr@One.example");
    letters.book.forget(&petr).expect("forgotten");
    letters.to("Petr <petr@one.example>", 1);
    letters.from("Petr <petr@one.example>", (now - day(0)).num_days());
    assert!(letters.offered("petr").is_empty());

    // Taken back by the user.
    letters.book.remember(&petr).expect("remembered");
    assert_eq!(letters.offered("petr"), ["petr@one.example"]);
    letters.book.forget(&petr).expect("forgotten again");
    assert!(letters.offered("petr").is_empty());

    let tomorrow = (now - day(0)).num_days() + 1;
    letters.to("Petr <petr@one.example>", tomorrow);
    assert_eq!(letters.offered("petr"), ["petr@one.example"]);

    // Forgotten before old mail brings it for the first time.
    let eva = Address::new("", "eva@one.example");
    letters.book.forget(&eva).expect("forgotten");
    letters.to("Eva <eva@one.example>", 2);
    assert!(letters.offered("eva").is_empty());
}
