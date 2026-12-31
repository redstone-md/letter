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

#[test]
fn western_texts_keep_the_name_that_their_sender_gave() {
    for text in [
        "La fattura è pronta, perché è così",
        "Søren Müller, José García and Zoë from São Paulo",
        "Votre commande a été expédiée, où êtes-vous?",
        "Þú átt ógreiddan reikning, við bíðum",
    ] {
        let read = message(
            "text/plain; charset=iso-8859-1",
            bytes("windows-1252", text),
        );
        assert_eq!(read.body, text);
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
