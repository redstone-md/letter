use letter_core::{AlternativeKind, Gap, Link};

use super::{alternative, html, message, parts};

#[test]
fn a_page_is_read_as_the_eye_sees_it() {
    let page = html(
        "<head><title>Ticket</title><style>.pre{display:none} td{color:red}
         @media print{.main{display:none}}</style></head><body>
         <div style='display:none;max-height:0'>Preview</div><span class=pre>More preview</span>
         <!-- note --><p hidden>Old<p class=main>Your&nbsp;server <b>web&#45;1</b> will be
         sus&shy;pended &amp; closed<br><br>on 15&#160;January</p>
         <table style='font-size:0'><tr><td style='font-size:14px'>Reply by<td style='font-size:1rem'>Friday
         </table><img src='https://example.com/a.png' alt='Host Nord'>
         <img src='https://example.com/a.png' alt='image001.png'></body>",
    );

    assert_eq!(
        page.text,
        "Your server web-1 will be suspended & closed\n\non 15 January\n\nReply by Friday\nHost Nord"
    );
    assert_eq!(page.pictures, ["https://example.com/a.png"; 2]);
    assert!(page.is_complete);
}

#[test]
fn links_keep_their_words_and_addresses() {
    let page = html(
        "<a href='https://panel.example.com/t?id=1&amp;copy=2'>Open <b>the ticket</b></a>
         <a href='#top'>Up</a> <a href='https://t.example.net/x'>https://shop.example.com/</a>
         or write to https://example.org/a_(b).",
    );
    let link = |target: &str, label: &str| Link {
        target: target.into(),
        label: label.into(),
    };

    assert_eq!(
        page.links,
        [
            link("https://panel.example.com/t?id=1&copy=2", "Open the ticket"),
            link("https://t.example.net/x", "https://shop.example.com/"),
            link("https://example.org/a_(b)", "https://example.org/a_(b)"),
        ]
    );
}

#[test]
fn both_versions_are_read_and_a_plain_part_beside_a_page_stays_visible() {
    let both = message(
        "multipart/alternative; boundary=b",
        parts(&[
            "Content-Type: text/plain\r\n\r\nPay by Friday",
            "Content-Type: text/html\r\n\r\n<p>Pay by Monday</p>",
        ]),
    );
    assert_eq!(
        alternative(&both, AlternativeKind::Plain).text,
        "Pay by Friday"
    );
    assert_eq!(
        alternative(&both, AlternativeKind::Html).text,
        "Pay by Monday"
    );

    let mixed = message(
        "multipart/mixed; boundary=b",
        parts(&[
            "Content-Type: text/plain\r\n\r\nThe server is locked",
            "Content-Type: text/html\r\n\r\n<small>Sent by a list</small>",
        ]),
    );
    let whole = "The server is locked\n\nSent by a list";
    assert_eq!(mixed.body, whole);
    assert_eq!(alternative(&mixed, AlternativeKind::Html).text, whole);
    let design = mixed.html.expect("a designed version");
    assert!(design.markup.contains("The server is locked"));
}

#[test]
fn a_page_that_hides_everything_is_shown_anyway() {
    assert_eq!(
        html("<div style='display:none'>Your server is down").text,
        "Your server is down"
    );
}

#[test]
fn wrong_and_missing_character_sets_are_seen_through() {
    let russian = "Ваш сервер будет заблокирован";
    let czech = "Váš server bude zítra odpojen, protože účet není zaplacen";
    // "Ваш сервер" and "Váš účet" in the old one-byte alphabets.
    let windows = b"\xc2\xe0\xf8 \xf1\xe5\xf0\xe2\xe5\xf0 \xe7\xe0\xea\xf0\xfb\xf2";
    let koi = b"\xf7\xc1\xdb \xd3\xc5\xd2\xd7\xc5\xd2 \xda\xc1\xcb\xd2\xd9\xd4";
    let central = b"V\xe1\x9a server nen\xed dostupn\xfd, \xfa\xe8et \xf8e\x9aen";
    let read = |kind: &str, body: &[u8]| message(kind, body).body;

    assert_eq!(
        read("text/plain; charset=iso-8859-1", russian.as_bytes()),
        russian
    );
    assert_eq!(
        read("text/plain; charset=us-ascii", czech.as_bytes()),
        czech
    );
    assert_eq!(read("text/plain", windows), "Ваш сервер закрыт");
    assert_eq!(
        read("text/plain; charset=utf-8", windows),
        "Ваш сервер закрыт"
    );
    assert_eq!(read("text/plain; charset=x-none", koi), "Ваш сервер закрыт");
    assert_eq!(
        read("text/plain", central),
        "Váš server není dostupný, účet řešen"
    );
    let page = [b"<meta charset=koi8-r><p>".as_slice(), koi].concat();
    assert_eq!(read("text/html", &page), "Ваш сервер закрыт");
}

#[test]
fn bytes_that_are_no_text_count_as_not_read() {
    let encoded = message(
        "text/plain\r\nContent-Transfer-Encoding: x-uuencode",
        "begin 644 letter.txt\r\n#0V%T\r\nend",
    );
    let damaged = message("text/plain; charset=shift_jis", [0xff; 100]);

    for unread in [encoded, damaged] {
        assert_eq!(unread.content.gaps, [Gap::Unreadable]);
        assert!(!alternative(&unread, AlternativeKind::Plain).is_complete);
    }
}
