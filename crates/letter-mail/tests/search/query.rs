//! What was typed, as words, chips and errors.

use chrono::NaiveDate;
use letter_accounts::{Account, Stamp, StampColor};
use letter_core::{ContentMark, MailKind, Place};
use letter_mail::{
    Chip, Content, FolderRole, QueryErrorKind, SearchQuery, SearchedFolder, Trait, retyped,
};

fn accounts() -> Vec<Account> {
    [
        ("University", "eva@uni.example", "uni"),
        ("Work", "eva@work.example", "work"),
        ("Workshop", "shop@craft.example", "shop"),
    ]
    .into_iter()
    .map(|(name, address, stamp)| {
        let mut account = Account::from_address(name, address).expect("an account");
        account.stamp = Stamp::new(stamp, StampColor::default()).expect("a stamp");
        account
    })
    .collect()
}

fn chips(typed: &str) -> Vec<Chip> {
    let (query, errors) = SearchQuery::parse(typed, &accounts());
    assert!(errors.is_empty(), "{typed}: {errors:?}");
    assert!(query.words.is_empty(), "{typed}: {:?}", query.words);
    query.chips
}

#[test]
fn every_field_makes_a_chip() {
    let accounts = accounts();
    let day = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).expect("a day");
    for (typed, chip) in [
        ("from:\"Host Nord\"", Chip::From("Host Nord".into())),
        ("TO:eva", Chip::To("eva".into())),
        ("person:eva", Chip::Person("eva".into())),
        ("account:uni", Chip::Account(accounts[0].id.clone())),
        ("account:work", Chip::Account(accounts[1].id.clone())),
        ("account:shop@craft", Chip::Account(accounts[2].id.clone())),
        ("type:money", Chip::Type(MailKind::Money)),
        ("place:\"needs me\"", Chip::Place(Place::NeedsMe)),
        ("place:needs-me", Chip::Place(Place::NeedsMe)),
        ("is:older-unread", Chip::Is(Trait::OlderUnread)),
        ("has:amount", Chip::Has(Content::Mark(ContentMark::Amount))),
        ("has:picture", Chip::Has(Content::Picture)),
        ("case:HN-4711", Chip::Case("HN-4711".into())),
        ("before:2025", Chip::Before(day(2025, 1, 1))),
        ("after:2025-11", Chip::After(day(2025, 11, 1))),
        ("after:3.11.2025", Chip::After(day(2025, 11, 3))),
        ("in:sent", Chip::In(SearchedFolder::Role(FolderRole::Sent))),
        ("in:Škola", Chip::In(SearchedFolder::Named("Škola".into()))),
    ] {
        assert_eq!(chips(typed), [chip], "{typed}");
    }
}

#[test]
fn a_part_that_is_no_query_is_named_and_limits_nothing() {
    let typed = "счёт тема:ремонт has:magic before:31.2.2025 account:wor from: invoice";

    let (query, errors) = SearchQuery::parse(typed, &accounts());

    assert_eq!(query.words, ["счёт", "invoice"]);
    assert!(query.chips.is_empty());
    let errors: Vec<_> = errors
        .into_iter()
        .map(|error| (&typed[error.at], error.kind))
        .collect();
    assert_eq!(
        errors,
        [
            ("тема:ремонт", QueryErrorKind::UnknownField),
            ("has:magic", QueryErrorKind::UnknownValue),
            ("before:31.2.2025", QueryErrorKind::InvalidDate),
            // Two accounts begin like this.
            ("account:wor", QueryErrorKind::UnknownAccount),
            ("from:", QueryErrorKind::MissingValue),
        ]
    );
}

#[test]
fn colons_and_quotes_of_ordinary_text_stay_words() {
    for (typed, words) in [
        (
            "Re: https://host.example 12:30",
            vec!["Re:", "https://host.example", "12:30"],
        ),
        ("\"host nord\" 24\" \"\"", vec!["host nord", "24\""]),
        ("\"from:eva\" ::", vec!["from:eva", "::"]),
        ("  \u{a0} ", vec![]),
    ] {
        let (query, errors) = SearchQuery::parse(typed, &[]);
        assert_eq!(
            (query.words, errors.len()),
            (words.into_iter().map(String::from).collect(), 0)
        );
    }
}

#[test]
fn a_chip_knows_the_bytes_it_was_typed_in() {
    let typed = "счёт from:\"Host Nord\" year:1 has:file place:";
    let chips = SearchQuery::chips_in(typed, &accounts());
    let chips: Vec<_> = chips
        .into_iter()
        .map(|(at, chip)| (&typed[at], chip))
        .collect();
    assert_eq!(
        chips,
        [
            ("from:\"Host Nord\"", Chip::From("Host Nord".into())),
            ("has:file", Chip::Has(Content::File)),
        ]
    );
}

#[test]
fn keys_are_read_as_another_layout_writes_them() {
    assert!(retyped("cx`n").contains(&"счёт".to_owned()));
    assert!(retyped("фкср").contains(&"arch".to_owned()));
    assert!(retyped("4711").iter().all(|other| other != "4711"));
}
