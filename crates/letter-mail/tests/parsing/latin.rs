//! Czech and other Latin alphabets under the wrong name.

use encoding_rs::Encoding;

use super::{message, parse};

const TEXTS: &[(&str, &str)] = &[
    (
        "windows-1250",
        "Zítra dorazí příliš žluťoučký kůň, účet č. 7 uhraďte dříve",
    ),
    (
        "iso-8859-2",
        "Zásilku nestihneme doručiť skôr, žiaľ až v štvrtok, účet",
    ),
    (
        "windows-1250",
        "Państwa przesyłka dotrze później, prosimy o zapłatę, żółta gęś",
    ),
    (
        "windows-1250",
        "Köszönjük, a számla még nyitott, hétfőn jövünk, győződjön meg",
    ),
    (
        "windows-1254",
        "Siparişinizi bugün kargoya verdik, ödeme için teşekkürler, ağır yük",
    ),
    (
        "windows-1253",
        "Ο λογαριασμός είναι ακόμη ανοιχτός, παρακαλούμε πληρώστε",
    ),
];

fn bytes(charset: &str, text: &str) -> Vec<u8> {
    let charset = Encoding::for_label(charset.as_bytes()).expect("a known character set");
    charset.encode(text).0.into_owned()
}

#[test]
fn texts_named_as_western_are_seen_through() {
    for (real, text) in TEXTS {
        for named in [
            "; charset=iso-8859-1",
            "; charset=us-ascii",
            "; charset=x-unknown",
            "",
        ] {
            let read = message(&format!("text/plain{named}"), bytes(real, text));
            assert_eq!(&read.body, text, "{named}");
        }
    }
}

/// Names of other countries beside a language must not make another of it.
#[test]
fn a_right_name_is_believed() {
    for (real, text) in [
        ("iso-8859-1", "La fattura è pronta, perché è così"),
        (
            "iso-8859-1",
            "Søren Müller, José García and Zoë from São Paulo",
        ),
        ("iso-8859-1", "Votre commande a été expédiée, où êtes-vous?"),
        ("iso-8859-1", "Þú átt ógreiddan reikning, við bíðum"),
        ("windows-1252", "Kør din Škoda ind til service, tøv ikke"),
        ("windows-1252", "Dîner chez Benoît, João et Guimarães"),
        ("iso-8859-15", "Søren køber en Škoda før sommerferien."),
        ("windows-1250", "Schůzka s Müller"),
        ("windows-1250", "Děkuji, Björn"),
        ("iso-8859-2", "Účet pro Jörg"),
        ("iso-8859-2", "Umowa: Müller do podpisu, piątek"),
        ("windows-1257", "Žydrūnas, Müller"),
    ] {
        let read = message(&format!("text/plain; charset={real}"), bytes(real, text));
        assert_eq!(read.body, text, "{real}");
    }
}

#[test]
fn short_texts_without_a_name_keep_their_signs_and_letters() {
    for (real, text) in [
        ("windows-1252", "Apri la pagina «Password per le app»."),
        (
            "windows-1250",
            "žádáme o úhradu částky 1 250 Kč nejpozději do čtvrtka.",
        ),
        ("windows-1250", "Nájdete tu správy, ľudí a miesta."),
        ("windows-1251", "Ищу ящики Thunderbird и Mailspring"),
    ] {
        assert_eq!(message("text/plain", bytes(real, text)).body, text);
    }
}

#[test]
fn encoded_words_with_an_unknown_or_wrong_name_are_read() {
    for named in ["x-unknown", "iso-8859-1", "windows-1250"] {
        let word = |data: &str| format!("=?{named}?Q?{data}?=");
        let raw = format!(
            "From: {} <jiri@example.com>\r\nSubject: {}\r\n {}\r\n\r\nx",
            word("Ji=F8=ED_Dvo=F8=E1k"),
            word("P=F8ipom=EDnka_za_"),
            word("=F8=EDjen"),
        );
        let read = parse(raw).content;
        assert_eq!(read.sender().name, "Jiří Dvořák", "{named}");
        assert_eq!(read.subject, "Připomínka za říjen", "{named}");
    }
}

#[test]
fn a_file_name_without_a_mark_keeps_its_letters() {
    let raw = [
        b"From: a@example.com\r\nContent-Type: application/pdf\r\n\
          Content-Disposition: attachment; filename=\"" as &[u8],
        &bytes("windows-1250", "Účet za říjen.pdf"),
        b"\"\r\n\r\nPDF",
    ]
    .concat();
    assert_eq!(parse(raw).content.attachments[0].name, "Účet za říjen.pdf");
}
