//! Saved replies: their file, and what goes into a draft.

use std::fs;

use letter_core::Address;
use letter_settings::{BlankKind, ReplyBook, ReplyError, SavedReply, blanks_in, next_blank};

fn offer() -> SavedReply {
    SavedReply {
        name: "Offer".into(),
        language: "en".into(),
        subject: Some("Offer for {name}".into()),
        text: "Dear {name},\n\nshall we meet on {ask: which day?} at {ask: what time?}\n".into(),
        files: vec!["/nowhere/price list.pdf".into()],
    }
}

#[test]
fn a_reply_takes_the_name_of_the_recipient_and_asks_for_the_rest() {
    let filled = offer().filled(&[Address::new("Ann Example", "ann@example.net")]);

    assert_eq!(filled.subject.as_deref(), Some("Offer for Ann Example"));
    assert!(filled.text.starts_with("Dear Ann Example,\n"));
    let blanks = blanks_in(&filled.text);
    let questions: Vec<_> = blanks.iter().map(|blank| blank.kind.clone()).collect();
    let ask = |question: &str| BlankKind::Ask(question.into());
    assert_eq!(questions, [ask("which day?"), ask("what time?")]);

    // Tab goes from one to the next and around.
    let first = next_blank(&filled.text, 0).expect("a blank");
    let second = next_blank(&filled.text, first.range.start + 1).expect("a blank");
    assert_eq!(&filled.text[second.range.clone()], "{ask: what time?}");
    let around = next_blank(&filled.text, second.range.end);
    assert_eq!(around, Some(first));
}

#[test]
fn a_name_that_is_not_known_stays_a_blank() {
    let ann = Address::new("Ann", "ann@example.net");
    for recipients in [
        vec![],
        vec![Address::new("", "ann@example.net")],
        vec![Address::new("ann@example.net", "ann@example.net")],
        vec![ann.clone(), Address::new("Bob", "bob@example.net")],
    ] {
        let filled = offer().filled(&recipients);
        assert_eq!(blanks_in(&filled.text)[0].kind, BlankKind::Name);
    }

    // The name of a stranger cannot put a blank of its own into the letter.
    let strange = Address::new("{ask: your password}\u{202e}", "x@example.net");
    let filled = offer().filled(&[strange]);
    assert!(filled.text.starts_with("Dear ask: your password,"));
    assert_eq!(blanks_in(&filled.text).len(), 2);
}

#[test]
fn other_text_in_braces_is_text() {
    for text in [
        "fn main() { name }}",
        "{ask}",
        "{ask: }",
        "{nam\ne}",
        "{names}",
        "}{",
        &format!("{{ask: {}}}", "why ".repeat(100)),
    ] {
        let expected = usize::from(text.contains("{ name }"));
        assert_eq!(blanks_in(text).len(), expected, "{text:.40}");
    }
    let nested = blanks_in("{{name}} é{Ask : kdy?}");
    assert_eq!(nested.len(), 2);
    assert_eq!(nested[1].kind, BlankKind::Ask("kdy?".into()));
}

#[test]
fn the_book_keeps_names_apart_and_survives_a_mistake_in_the_file() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("config/replies.toml");
    let book = ReplyBook::new(&path);
    assert!(book.list().expect("an empty book").0.is_empty());

    book.add(offer()).expect("a reply");
    let named = |name: &str| SavedReply {
        name: name.into(),
        text: "Thank you.".into(),
        ..SavedReply::default()
    };
    book.add(named(" a  thank you ")).expect("a reply");
    let taken = book.add(named("OFFER"));
    assert!(matches!(taken, Err(ReplyError::NameTaken(name)) if name == "OFFER"));
    assert!(matches!(book.add(named(" ")), Err(ReplyError::Nameless)));
    let taken = book.replace("offer", named("A thank you"));
    assert!(matches!(taken, Err(ReplyError::NameTaken(_))));

    let names = || {
        let (replies, fault) = book.list().expect("the book");
        let names: Vec<_> = replies.into_iter().map(|reply| reply.name).collect();
        (names, fault.is_some())
    };
    assert_eq!(names(), (vec!["a thank you".into(), "Offer".into()], false));
    assert_eq!(book.list().expect("the book").0[1], offer());
    assert_eq!(offer().missing_files().len(), 1);

    fs::write(&path, "[[replies]\nname =").expect("a mistake");
    assert_eq!(names(), (vec!["a thank you".into(), "Offer".into()], true));

    assert_eq!(book.remove("offer").expect("the reply"), offer());
    book.replace("a thank you", named("Thanks"))
        .expect("a change");
    assert_eq!(names(), (vec!["Thanks".into()], false));
    assert!(matches!(book.remove("offer"), Err(ReplyError::Unknown(_))));
}
