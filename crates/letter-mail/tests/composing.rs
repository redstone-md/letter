//! What formatted, quoted and forwarded text becomes, read back as a recipient
//! reads it.

use letter_accounts::{Account, Endpoint, Security};
use letter_core::{AlternativeKind, SectionKind};
use letter_mail::{
    Address, AttachedFile, Draft, HtmlBody, IncomingMessage, InlineImage, MimeComposer, MimeParser,
    Original, OriginalText, ReadStage,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nmine";
const GIF: &[u8] = b"GIF89atheirs";

fn compose(draft: Draft) -> (Vec<u8>, IncomingMessage) {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
    let mut account =
        Account::new("Me", "me@example.com", endpoint(), endpoint()).expect("an account");
    account.signature = "Mira & Co <firm>".into();
    let draft = Draft {
        to: Address::parse_list("ann@example.net"),
        subject: "Plan".into(),
        ..draft
    };
    let raw = MimeComposer.compose(&account, &draft).expect("a message");
    let read = MimeParser
        .parse(&raw, None, ReadStage::Complete)
        .expect("a message");
    (raw, read)
}

fn page(markup: &str, images: &[(&str, &[u8])]) -> HtmlBody {
    let image = |(id, data): &(&str, &[u8])| InlineImage {
        content_id: (*id).into(),
        data: data.to_vec(),
    };
    HtmlBody {
        markup: markup.into(),
        images: images.iter().map(image).collect(),
    }
}

fn pieces(message: &IncomingMessage, kind: AlternativeKind, section: SectionKind) -> String {
    let version = message.content.alternative(kind).expect("this version");
    let pieces: Vec<_> = version.pieces(section).map(|(_, text)| text).collect();
    pieces.join("|")
}

#[test]
fn plain_text_stays_plain_and_the_signature_stands_above_the_quote() {
    let (raw, read) = compose(Draft {
        body: "Friday.".into(),
        original: Some(Original::Quoted(OriginalText {
            intro: "On 3 March 2026, Ann wrote:".into(),
            text: "When?\n\n> Soon.\n".into(),
            html: None,
        })),
        ..Draft::default()
    });

    assert!(read.html.is_none());
    assert_eq!(
        read.body.replace("\r\n", "\n").trim_end(),
        "Friday.\n\n--\nMira & Co <firm>\n\nOn 3 March 2026, Ann wrote:\n> When?\n>\n>> Soon."
    );
    // The space tells a signature from a line.
    assert!(String::from_utf8_lossy(&raw).contains("\r\n-- \r\nMira"));
}

#[test]
fn formatted_text_travels_beside_the_same_words_as_text() {
    let (raw, read) = compose(Draft {
        body: "See the plan".into(),
        html: Some(page(
            "<p>See <b>the plan</b></p><img src='cid:plan'>",
            &[("plan", PNG)],
        )),
        original: Some(Original::Quoted(OriginalText {
            intro: "Ann wrote:".into(),
            text: "a < b  &  c\n  indented".into(),
            html: None,
        })),
        ..Draft::default()
    });

    let raw = String::from_utf8_lossy(&raw);
    let order = [
        "multipart/alternative",
        "text/plain",
        "multipart/related",
        "text/html",
    ];
    let places: Vec<_> = order.iter().map(|kind| raw.find(kind)).collect();
    assert!(places.is_sorted() && places[0].is_some(), "{places:?}");
    for kind in [AlternativeKind::Plain, AlternativeKind::Html] {
        assert!(pieces(&read, kind, SectionKind::Newest).contains("See the plan"));
        assert!(pieces(&read, kind, SectionKind::Signature).contains("Mira & Co <firm>"));
        assert!(pieces(&read, kind, SectionKind::Quoted).contains("a < b"));
    }
    let html = read.html.expect("a design");
    assert!(html.markup.contains("<b>the plan</b>"));
    assert!(
        html.markup.contains("a &lt; b &nbsp;&amp; &nbsp;c<br>"),
        "{}",
        html.markup
    );
    assert_eq!(html.images[0].data, PNG);
    assert!(read.content.attachments.is_empty());
}

#[test]
fn a_forwarded_design_keeps_its_look_and_both_messages_keep_their_pictures() {
    let theirs = "<!DOCTYPE html><html><head><meta charset=\"windows-1251\"><title>Offer</title>\
        <style>.price{color:red}</style>\
        <style media='print'>.price{display:none}</style></head><body bgcolor=\"#eeeeee\" onload=\"x()\">\
        </div></blockquote><table><tr><td class='price' title='a \"b\"'>100\
        <img src=\"cid:logo%40mail\"><script>x()</script></body></html>";
    let (_, read) = compose(Draft {
        body: "For you".into(),
        html: Some(page(
            "<div>For you<img src=\"cid:logo@mail\">",
            &[("logo@mail", PNG)],
        )),
        original: Some(Original::Forwarded(OriginalText {
            intro: "---------- Forwarded message ----------\nFrom: Ann".into(),
            text: "100".into(),
            html: Some(page(theirs, &[("logo@mail", GIF), ("unused@mail", GIF)])),
        })),
        signature: Some(String::new()),
        ..Draft::default()
    });

    for kind in [AlternativeKind::Plain, AlternativeKind::Html] {
        assert_eq!(pieces(&read, kind, SectionKind::Newest).trim(), "For you");
        assert!(pieces(&read, kind, SectionKind::Forwarded).contains("100"));
    }
    assert!(read.content.attachments.is_empty());
    let html = read.html.expect("a design");
    assert_eq!(html.images.len(), 2);
    let sources: Vec<_> = html.images.iter().map(|image| &image.content_id).collect();
    assert_eq!(sources[0], "logo@mail");
    assert!(
        html.markup
            .contains(&format!("<img src=\"cid:{}\">", sources[1]))
    );
    assert_eq!((&*html.images[0].data, &*html.images[1].data), (PNG, GIF));

    let markup = &html.markup;
    let head = markup.find("</head>").expect("a head");
    assert!(markup[..head].contains(".letter-original .price{color:red;}"));
    assert!(
        markup[..head].contains("<style media=\"print\">.letter-original .price{display:none;}")
    );
    assert!(
        markup.contains("<div style=\"background-color:#eeeeee;\">"),
        "{markup}"
    );
    assert!(markup.contains("title=\"a &quot;b&quot;\""));
    assert!(markup.contains("</table>"));
    for gone in ["x()", "windows-1251", "Offer", "</blockquote>"] {
        assert!(!markup.contains(gone), "{gone} in {markup}");
    }
    assert_eq!(
        markup.matches("<div").count(),
        markup.matches("</div>").count()
    );
}

#[test]
fn an_attached_original_arrives_byte_for_byte_with_all_its_headers() {
    let headers = "Received: from relay.example (192.0.2.7)\r\nDKIM-Signature: v=1; b=abc\r\n\
        Subject: Abuse\r\n\r\n";
    let simple = format!("{headers}Text\r\n.\r\n--b--\r\n").into_bytes();
    let eight_bits = [headers.as_bytes(), b"\xcf\xf0\xe8\r\n"].concat();
    let long = format!("{headers}{}", "x".repeat(2000)).into_bytes();
    let bare = b"Subject: Abuse\n\nText\n.\nMAIL FROM:<a@example.net>\n".to_vec();

    for (data, kind, encoding) in [
        (simple, "message/rfc822", Some("7bit")),
        (eight_bits, "message/rfc822", Some("8bit")),
        (long, "application/octet-stream", None),
        (bare, "application/octet-stream", None),
    ] {
        let (raw, read) = compose(Draft {
            body: "Please look".into(),
            original: Some(Original::Attached(AttachedFile {
                name: "Жалоба".into(),
                data: data.clone(),
            })),
            files: vec![AttachedFile {
                name: "log.txt".into(),
                data: b"one\ntwo".to_vec(),
            }],
            ..Draft::default()
        });

        assert!(read.body.starts_with("Please look"));
        let names: Vec<_> = read
            .content
            .attachments
            .iter()
            .map(|file| &*file.name)
            .collect();
        assert_eq!(names, ["Жалоба.eml", "log.txt"]);
        assert_eq!(read.content.attachments[0].media_type, kind);
        let file = MimeParser.attached_file(&raw, 0).expect("the original");
        assert_eq!(file.data, data);
        if let Some(encoding) = encoding {
            let header = format!("Content-Transfer-Encoding: {encoding}");
            let text = String::from_utf8_lossy(&raw);
            // The outer parts have to announce eight bits as well.
            let top = text.split("\r\n\r\n").next().unwrap_or_default();
            assert!(text.contains(&header));
            assert_eq!(top.contains(&header), encoding == "8bit");
        }
    }
}

#[test]
fn a_sent_mail_passed_on_as_a_file_does_not_name_its_blind_copies() {
    let sent = "BCC: Hidden\r\n <hidden@example.net>,\r\n\tother@example.net\r\n\
        Subject: Offer\r\n\r\nBcc: is a word here\r\n";
    let (raw, _) = compose(Draft {
        original: Some(Original::Attached(AttachedFile {
            name: "Offer".into(),
            data: sent.into(),
        })),
        ..Draft::default()
    });

    let file = MimeParser.attached_file(&raw, 0).expect("the original");
    let kept = "Subject: Offer\r\n\r\nBcc: is a word here\r\n";
    assert_eq!(String::from_utf8_lossy(&file.data), kept);
}

#[test]
fn an_original_that_was_not_read_stops_sending() {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
    let account = Account::new("Me", "me@example.com", endpoint(), endpoint()).expect("an account");
    let draft = Draft {
        to: Address::parse_list("ann@example.net"),
        original: Some(Original::Attached(AttachedFile {
            name: "Offer.eml".into(),
            data: Vec::new(),
        })),
        ..Draft::default()
    };

    let refused = MimeComposer
        .prepare(&account, &draft)
        .expect_err("a refusal");

    assert!(refused.to_string().contains("Offer.eml"));
}

#[test]
fn a_hostile_original_costs_little_and_breaks_nothing() {
    let hostile = [
        "<div>".repeat(200_000),
        "<b><i>".repeat(100_000) + &"</b>".repeat(100_000),
        "<!-- never ends ".repeat(1000),
        "<<title></title>img src=x onerror=x()>".into(),
        "cid:".repeat(200_000),
        "<body><body>".repeat(50_000),
    ];
    for markup in hostile {
        let (_, read) = compose(Draft {
            body: "Seen".into(),
            original: Some(Original::Forwarded(OriginalText {
                html: Some(page(&markup, &[("a\r\nBcc: x", GIF), ("", GIF)])),
                ..OriginalText::default()
            })),
            ..Draft::default()
        });

        let html = read.html.expect("a design");
        assert!(html.markup.contains("Seen") && html.markup.trim_end().ends_with("</html>"));
        assert!(!html.markup.contains("<img"));
    }
}
