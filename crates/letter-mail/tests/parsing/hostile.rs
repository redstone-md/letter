use std::time::{Duration, Instant};

use letter_core::{Alternative, AlternativeKind, Gap};
use letter_mail::{IncomingMessage, MimeParser, ReadStage};

use super::{alternative, message, parse, parts};

/// Generous for a debug build on a busy machine; work that grows with the
/// square of the length takes minutes.
const PATIENCE: Duration = Duration::from_secs(20);

fn quickly(raw: impl AsRef<[u8]>) -> IncomingMessage {
    let started = Instant::now();
    let message = parse(raw);
    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    message
}

fn assert_sound(text: &Alternative) {
    let mut end = 0;
    for section in &text.sections {
        assert_eq!(section.start, end);
        assert!(text.text.get(section.start..section.end).is_some());
        end = section.end;
    }
    assert!(text.sections.is_empty() || end == text.text.len());
}

#[test]
fn a_broken_structure_still_shows_its_text() {
    let without_boundary = message("multipart/mixed", "Your server will be locked");
    let wrong_boundary = message(
        "multipart/mixed; boundary=other",
        parts(&["Content-Type: text/plain\r\n\r\nYour server will be locked"]),
    );
    for broken in [without_boundary, wrong_boundary] {
        assert!(broken.body.contains("Your server will be locked"));
        assert_eq!(broken.content.gaps, [Gap::Unreadable]);
    }

    let unfinished = message(
        "multipart/mixed; boundary=b",
        "--b\r\nContent-Type: text/plain\r\n\r\nYour server will be locked",
    );
    assert_eq!(unfinished.body, "Your server will be locked");
    let after_blank_line = parse("\r\nFrom: ann@example.com\r\nSubject: Hi\r\n\r\nText");
    assert_eq!(after_blank_line.content.subject, "Hi");
    assert!(MimeParser.parse(b"", None, ReadStage::Complete).is_none());
}

#[test]
fn deep_nesting_ends_somewhere_and_is_reported() {
    let mut raw = String::from("From: ann@example.com\r\n");
    for level in 0..5000 {
        raw += &format!("Content-Type: multipart/mixed; boundary=b{level}\r\n\r\n--b{level}\r\n");
    }
    raw += "Content-Type: text/plain\r\n\r\nHidden";
    assert!(quickly(raw).content.gaps.contains(&Gap::TooLarge));

    let forwarded = "Content-Type: message/rfc822\r\n\r\n".repeat(5000);
    assert!(
        quickly(format!("{forwarded}\r\n\r\nHi"))
            .content
            .gaps
            .contains(&Gap::TooLarge)
    );
}

#[test]
fn many_parts_are_all_offered_but_only_some_are_read() {
    let part = "Content-Type: text/plain\r\n\r\nText";
    let file = "Content-Type: application/pdf; name=x.pdf\r\n\r\nPDF";
    let many = [vec![part; 300], vec![file; 300]].concat();

    let raw = format!(
        "From: a@example.com\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n{}",
        parts(&many)
    );
    let content = quickly(&raw).content;

    assert_eq!(content.attachments.len(), 300);
    assert!(MimeParser.attached_file(raw.as_bytes(), 299).is_some());
    assert!(content.gaps.contains(&Gap::TooLarge));
}

#[test]
fn huge_headers_are_cut_and_reported() {
    let people: String = (0..30_000)
        .map(|n| format!("p{n}@example.com,\r\n "))
        .collect();
    let crowd = quickly(format!("From: a@example.com\r\nTo: {people}\r\n\r\nHi"));
    assert_eq!(crowd.content.to.len(), 2000);

    let references = "<r@example.com> ".repeat(20_000);
    let received = "Received: by x.example.com; now\r\n".repeat(20_000);
    let long = quickly(format!(
        "{received}From: a@example.com\r\nReferences: {references}\r\nSubject: {}\r\n\r\nHi",
        "я".repeat(400_000)
    ));
    assert!(long.content.trace.len() <= 200 && long.content.references.len() <= 200);
    for message in [crowd, long] {
        assert!(message.content.gaps.contains(&Gap::TooLarge));
    }
}

#[test]
fn a_long_text_is_shown_whole_but_not_examined_whole() {
    let line = "Ещё одна строка журнала\n";
    let long = message("text/plain; charset=utf-8", line.repeat(30_000));

    let text = alternative(&long, AlternativeKind::Plain);
    assert!(text.text.len() <= 512 * 1024 && text.text.ends_with("журнала"));
    assert!(!text.is_complete);
    assert_eq!(long.content.gaps, [Gap::TooLarge]);
    assert_eq!(long.body.len(), line.len() * 30_000 - 1);
}

#[test]
fn malicious_pages_take_no_longer_than_honest_ones() {
    let length = 2_000_000;
    for piece in [
        "<div>",
        "<b><p>x",
        "<a href=x><a",
        "</div>",
        "<",
        "<!--",
        "<!",
        "<style>",
        "<p><table><td>",
        "&",
        "&amp",
        "<a href=\"",
        "<blockquote>>\n",
        "<i style='display:none'>",
        "x=\"'",
        "{",
        "\n> ",
        "--\n",
        "From:\n",
        "http://",
        ")",
        "On 1 wrote:\n>\n",
        "-- start log --\n",
        "\u{200b}",
        "<img src=cid:",
        "<li><ul>",
        "<style>.a{display:none}</style>",
    ] {
        let page = piece.repeat(length / piece.len());
        for kind in ["text/html", "text/plain"] {
            let head = format!("From: a@example.com\r\nContent-Type: {kind}\r\n\r\n");
            let message = quickly(format!("{head}{page}"));
            message.content.alternatives.iter().for_each(assert_sound);
        }
    }
}

/// Every message of this seed is a damaged form of an honest one.
#[test]
fn no_damage_causes_a_panic() {
    let honest = [
        "Received: from a (a [192.0.2.1]) by b; Mon, 28 Dec 2026 02:00:00 +0000\r\n\
         From: =?utf-8?Q?=D0=90?= <a@example.com>\r\nDate: Mon, 28 Dec 2026 02:00:00 +0000\r\n\
         Content-Type: multipart/mixed; boundary=b\r\n\r\n"
            .to_owned(),
        parts(&[
            "Content-Type: text/plain; charset=koi8-r\r\n\r\nДа\r\nOn 1 a@b wrote:\r\n> Нет\r\n--\r\nА",
            "Content-Type: text/html\r\n\r\n<style>.a{display:none}</style><p class=a style='font-size:0'>\
             &#1040;&nbsp;<a href='https://example.com/?a=1&b'>x</a><blockquote type=cite>я</blockquote>",
            "Content-Type: message/delivery-status\r\n\r\nX: y\r\n\r\nAction: failed\r\nStatus: 5.1.1",
            "Content-Type: text/calendar\r\n\r\nBEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\n\
             UID:1\r\nDTSTART;TZID=Europe/Prague:20270107T100000\r\nDURATION:P1DT1H\r\nSEQUENCE:1\r\n\
             RRULE:FREQ=WEEKLY;BYDAY=2MO;UNTIL=20270101T000000Z\r\nEND:VEVENT\r\nEND:VCALENDAR",
            "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\n0JTQsC4K\r\n\r\n__\r\nЯ b",
            "Content-Type: text/html\r\n\r\nЯ<!--x--!><div class=gmail_quote>1<blockquote type=cite>я\
             </blockquote>Да</div><div id=divRplyFwdMsg>From: a<br>To: b<br>Subject: c</div>я",
            "Content-Type: message/rfc822\r\nContent-Transfer-Encoding: base64\r\n\r\nRnJvbTogYQ0KDQpi",
        ]),
    ]
    .concat()
    .into_bytes();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % bound as u64).expect("a small number")
    };
    for round in 0..rounds() {
        let mut raw = honest.clone();
        for _ in 0..=next(6) {
            let at = next(raw.len());
            match next(4) {
                0 => raw[at] = b"\0\xff\"<>;:=-9 \r\n"[next(13)],
                1 => drop(raw.drain(at..raw.len().min(at + 1 + next(20)))),
                2 => {
                    let piece = raw[at..raw.len().min(at + 1 + next(60))].to_vec();
                    let to = next(raw.len());
                    raw.splice(to..to, piece);
                }
                _ => raw[at] = u8::try_from(next(256)).expect("a byte"),
            }
        }
        let stage = [ReadStage::Complete, ReadStage::Excerpt, ReadStage::Cut][round % 3];
        if let Some(message) = MimeParser.parse(&raw, None, stage) {
            message.content.alternatives.iter().for_each(assert_sound);
        }
        MimeParser.attached_file(&raw, 0);
    }
}

/// `LETTER_FUZZ_ROUNDS` allows a longer search by hand.
fn rounds() -> usize {
    std::env::var("LETTER_FUZZ_ROUNDS")
        .ok()
        .and_then(|rounds| rounds.parse().ok())
        .unwrap_or(5000)
}
