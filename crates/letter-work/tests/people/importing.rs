use std::time::{Duration, Instant};

use letter_mail::People;
use letter_work::ImportError;

use crate::support::*;

fn card(lines: &str) -> String {
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\n{lines}\r\nEND:VCARD\r\n")
}

#[test]
fn the_addresses_of_a_card_are_one_person_under_its_name() {
    let letters = Letters::new();
    letters.from("A. N. <anna@work.example>", 1);
    let file = card(
        "FN:Anna Nováková\r\nEMAIL;TYPE=WORK:Anna@Work.example\r\nitem1.EMAIL:anna@home.example",
    );

    let report = letters.book.import_people(file.as_bytes()).expect("import");

    assert_eq!((report.cards, report.new_addresses), (1, 1));
    let anna = letters.who("anna@home.example");
    assert_eq!(anna.name, "Anna Nováková");
    assert_eq!(anna.addresses.len(), 2);
    assert_eq!(letters.offered("novak").len(), 2);

    let again = letters.book.import_people(file.as_bytes()).expect("import");
    assert_eq!(again.new_addresses, 0);
    assert!(again.named.is_empty() && again.joined.is_empty());

    for (into, other) in &report.joined {
        letters.book.undo_merge(*into, *other).expect("undone");
    }
    assert_eq!(letters.who("anna@home.example").addresses.len(), 1);
}

#[test]
fn a_name_from_the_user_stays() {
    let letters = Letters::new();
    letters.from("Boss <pavel@firm.example>", 1);
    let pavel = letters.who("pavel@firm.example").id;
    letters.book.rename(pavel, "Pavel").expect("renamed");

    let file = card("FN:Ing. Pavel Dvořák\r\nEMAIL:pavel@firm.example\r\nEMAIL:p@home.example");
    letters.book.import_people(file.as_bytes()).expect("import");

    assert_eq!(letters.who("p@home.example").name, "Pavel");
}

#[test]
fn a_mailbox_on_two_cards_joins_nobody() {
    let letters = Letters::new();
    let file = [
        card("FN:Anna\r\nEMAIL:anna@firm.example\r\nEMAIL:office@firm.example"),
        card("FN:Petr\r\nEMAIL:petr@firm.example\r\nEMAIL:office@firm.example"),
    ]
    .concat();

    let report = letters.book.import_people(file.as_bytes()).expect("import");

    assert_eq!(report.shared, 1);
    assert_ne!(
        letters.who("anna@firm.example").id,
        letters.who("petr@firm.example").id
    );
    assert_eq!(letters.who("petr@firm.example").name, "Petr");
}

#[test]
fn names_of_old_programs_are_read_in_their_charset() {
    let letters = Letters::new();
    let mut file = b"BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=windows-1251:".to_vec();
    // "Орлова;Мария" as windows-1251 writes it.
    file.extend([
        0xce, 0xf0, 0xeb, 0xee, 0xe2, 0xe0, b';', 0xcc, 0xe0, 0xf0, 0xe8, 0xff,
    ]);
    file.extend(b"\r\nEMAIL;INTERNET:maria@firm.example\r\nEND:VCARD\r\n");
    file.extend(
        "BEGIN:VCARD\r\nVERSION:2.1\r\n\
         FN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Ji=C5=99=C3=AD\r\n\
         EMAIL:jiri@firm.example\r\nEND:VCARD\r\n"
            .as_bytes(),
    );

    letters.book.import_people(&file).expect("import");

    assert_eq!(letters.who("maria@firm.example").name, "Мария Орлова");
    assert_eq!(letters.who("jiri@firm.example").name, "Jiří");
}

#[test]
fn a_hostile_file_brings_no_false_people() {
    let letters = Letters::new();
    let refused = letters.book.import_people(b"%PDF-1.7 \xff\xfe\x00 no card");
    assert!(matches!(refused, Err(ImportError::NoCards)));

    let file = [
        card("FN:Bank <info@bank.example>\r\nEMAIL:evil@thief.example"),
        card("FN:Two\r\nEMAIL:a@one.example, b@two.example"),
        card("FN:Nobody\r\nTEL:123"),
        "BEGIN:VCARD\r\nFN:Never ends\r\nEMAIL:open@firm.example\r\n".to_owned(),
    ]
    .concat();
    let report = letters.book.import_people(file.as_bytes()).expect("import");

    assert_eq!(report.without_address, 2);
    assert_eq!(letters.who("evil@thief.example").name, "evil@thief.example");
}

#[test]
fn one_person_on_thousands_of_cards_takes_no_hours() {
    let letters = Letters::new();
    let cards = (0..10_000).map(|number| {
        let next = number + 1;
        card(&format!(
            "FN:Anna\r\nEMAIL:a{number}@thief.example\r\nEMAIL:a{next}@thief.example"
        ))
    });
    let file: String = cards.collect();
    let start = Instant::now();

    let report = letters.book.import_people(file.as_bytes()).expect("import");

    assert!(start.elapsed() < Duration::from_secs(60));
    assert_eq!((report.named.len(), report.joined.len()), (1, 10_000));
}

#[test]
fn people_whom_the_user_named_apart_stay_apart() {
    let letters = Letters::new();
    for (email, name) in [("a@home.example", "Anna"), ("c@home.example", "Cyril")] {
        letters.from(&format!("X <{email}>"), 1);
        let person = letters.who(email).id;
        letters.book.rename(person, name).expect("renamed");
    }
    let file = [
        card("FN:Both\r\nEMAIL:a@home.example\r\nEMAIL:b@home.example"),
        card("FN:Both\r\nEMAIL:b@home.example\r\nEMAIL:c@home.example"),
    ]
    .concat();

    let report = letters.book.import_people(file.as_bytes()).expect("import");

    assert_eq!(report.kept_apart, 1);
    assert_eq!(letters.who("b@home.example").name, "Anna");
    assert_eq!(letters.who("c@home.example").name, "Cyril");
}
