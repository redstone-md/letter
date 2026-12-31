//! What makes Letter believe or doubt that a number is a code to sign in with.

use letter_attention::{
    OneTimeCode, Party, Proof, Relation, SenderFacts, Standing, confirming_link, one_time_code,
};
use letter_core::{Alternative, AlternativeKind, Link, MessageContent};

fn copied(text: &str) -> Option<String> {
    one_time_code(text).as_ref().map(OneTimeCode::copied)
}

fn assert_copied(mails: &[(&str, &str)]) {
    let wrong: Vec<_> = mails
        .iter()
        .map(|(text, code)| (text, code, copied(text)))
        .filter(|(_, code, found)| found.as_deref() != Some(**code))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn assert_none(mails: &[&str]) {
    let found = |text: &&str| copied(text).map(|code| (text.to_string(), code));
    let wrong: Vec<_> = mails.iter().filter_map(found).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn words_that_belong_to_something_else_hide_no_code() {
    assert_copied(&[
        // "Din" is a currency only on the line of the number.
        (
            "Logga in\nDin kod:\n482913\nDin kod gäller i 10 minuter.",
            "482913",
        ),
        // A bank, a customer and a brand sign people in as well.
        (
            "Northbank\nYour verification code is 482913. Your bank never asks for it.",
            "482913",
        ),
        ("Varen & Eik: 470268 is de code om in te loggen", "470268"),
        ("Dear customer,\nyour sign-in code is 482913.", "482913"),
    ]);
}

#[test]
fn a_code_is_named_in_many_ways() {
    assert_copied(&[
        (
            "Password reset\nUse code 826154 to reset your password.",
            "826154",
        ),
        (
            "Passwort vergessen\nMit dem Code 826154 kannst du dein Passwort zurücksetzen.",
            "826154",
        ),
        ("Sign in\nEnter this code to sign in:\n\n4829", "4829"),
        ("Finish your registration\nYour PIN is 4071.", "4071"),
        ("Sign in\nEnter 604417 as your verification code.", "604417"),
        (
            "New login\nIf it was you, type 739204 into the login page. The code ends after 5 minutes.",
            "739204",
        ),
        ("482913 is your Fern & Oak code", "482913"),
        ("482913 Chirpline doğrulama kodunuz", "482913"),
        ("Your verification code is 482 913 559.", "482913559"),
        ("Your verification code is k7rw2p.", "k7rw2p"),
        ("Your verification code is K-4829.", "K-4829"),
    ]);
}

#[test]
fn a_page_may_draw_a_code_in_boxes() {
    for drawn in [
        "4\n\n8\n\n2\n\n9\n\n1\n\n3",
        "482\n\n-\n\n913",
        "482 – 913",
        "482\u{2011}913",
        "4\u{200d}8\u{200d}2913",
        "[482913]",
        "(482913)",
        "_482913_",
        "> 482913",
        "482913 Copy",
    ] {
        let text = format!("Sign in\nEnter this code to sign in:\n\n{drawn}\n\nThank you.");
        assert_eq!(copied(&text).as_deref(), Some("482913"), "{drawn}");
    }
}

#[test]
fn a_code_is_found_at_the_very_edge_of_a_text() {
    assert_copied(&[
        // The line of an empty subject stands before it.
        ("\n[482913] is your verification code", "482913"),
        ("\n> 482913\nis your verification code", "482913"),
        // A letter that is newer than the patterns.
        ("Your sign-in code is 482913\u{88f}", "482913"),
    ]);
}

#[test]
fn a_word_written_together_names_a_code_of_another_kind() {
    assert_none(&[
        "Shop\nHello\nYour login code: 482913 zipcode",
        "Your verification code is 482913 (ordercode)",
        "Τ.κ. Κωδικού 34631",
    ]);
}

#[test]
fn a_code_that_cannot_be_copied_is_none() {
    assert_none(&["8 τ.κ. Ο κωδικός ٢٨٠٩"]);
}

#[test]
fn codes_that_last_for_days_are_no_codes_to_sign_in() {
    assert_none(&[
        "Your stay in Lisbon\nTwo guests.\nYour confirmation code: 730184. Show it on arrival.",
        "Weekly meeting\nJoin with the security code 730184.",
        "Your licence\nEnter the activation code 73018442 on the first start.",
        "Contract signed\nVerification code: 73018442",
        "Your parcel is in locker 12.\nAccess code: 730184",
        "Your gift card\nYour code: XK7P-9QRT. Sign in to use it.",
        // "Access" is said of doors as well as of accounts.
        "Welcome\nYour access code for the side entrance is 730184.",
        "Example Shop\nOrder number\n\n6310482\n\nSign in to follow it. The code for a return lies in the box.",
    ]);
    // Neither a stay nor a licence has a code that ends in minutes.
    assert_copied(&[(
        "Hotel Birch\nYour verification code is 730184. It is valid for 10 minutes.",
        "730184",
    )]);
}

#[test]
fn a_code_that_a_mail_only_tells_about_is_none() {
    assert_none(&[
        "New sign-in\nSomebody signed in today at 10:42 with the security code 730184.",
        "Your code\nYour verification code 730184 has expired.",
        "Beware\nFraudsters write \"Your verification code is 730184\" and wait for an answer.",
        "Urgent\nCall us at once and name the security code 730184.",
        "Help\nThe sign-in fails with the authentication code 50058.",
        "Security code\nQuestions about your code: 0800 7301",
    ]);
}

#[test]
fn a_mail_that_frightens_gets_no_button() {
    let sender = SenderFacts {
        party: Party::Person("noreply@shop.example".into()),
        name: "Shop".into(),
        address: "noreply@shop.example".into(),
        standing: Standing::Proven,
        proof: Proof::None,
        relation: Relation::New,
        is_forwarded_by_me: false,
        answers_go_elsewhere: false,
    };
    let is_offered = |subject: &str, text: &str, label: &str| {
        let mut part = Alternative::whole(AlternativeKind::Html, text);
        part.links = vec![Link {
            target: "https://shop.example/confirm/1".into(),
            label: label.into(),
        }];
        let content = MessageContent {
            subject: subject.into(),
            alternatives: vec![part],
            ..MessageContent::default()
        };
        confirming_link(&content, &sender).is_some()
    };
    assert!(is_offered("Welcome", "Hello.", "Verify your email"));
    assert!(is_offered(
        "Benvinguda",
        "Hola.",
        "Confirma l’adreça electrònica"
    ));
    assert!(!is_offered(
        "Your mailbox will be closed",
        "Hello.",
        "Verify your email"
    ));
    assert!(!is_offered(
        "Verify your email",
        "We saw unusual activity.",
        "Confirm"
    ));
    assert!(!is_offered(
        "Doručení zásilky",
        "Dobrý den.",
        "Potvrdit adresu"
    ));
}
