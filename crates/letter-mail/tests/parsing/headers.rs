use chrono::{DateTime, Utc};
use letter_core::{AccountId, ArrivalSource, Gap, MessageKey};
use letter_mail::{MimeParser, ReadStage};

use super::parse;

fn moment(text: &str) -> DateTime<Utc> {
    text.parse().expect("a date")
}

#[test]
fn the_arrival_is_never_invented() {
    let undated = parse("From: ann@example.com\r\nSubject: Hi\r\n\r\nHi");
    assert_eq!(undated.arrival.at, None);
    assert_eq!(undated.arrival.source, ArrivalSource::Unknown);

    // The line below was there before the message reached the user's server.
    let raw = "Received: from a.example.net by mx.example.com; some day\r\n\
        Received: from b.example.net by a.example.net; Mon, 28 Dec 2026 02:00:00 +0000\r\n\
        From: ann@example.net\r\nDate: Mon, 28 Dec 2026 02:00:00 +0000\r\n\r\nHi";
    assert_eq!(parse(raw).arrival.at, None);
    let internal = moment("2026-12-28T09:00:00Z");
    let message = MimeParser
        .parse(raw.as_bytes(), Some(internal), ReadStage::Complete)
        .expect("a message");
    assert_eq!(message.arrival.at, Some(internal));
    assert_eq!(message.arrival.source, ArrivalSource::InternalDate);
}

#[test]
fn a_delay_on_the_way_shows_in_both_dates() {
    let message = parse(
        "Received: from a.example.net by mx.example.com; Mon, 28 Dec 2026 10:00:00 +0100\r\n\
         From: ann@example.net\r\nDate: Mon, 28 Dec 2026 02:00:00 +0000\r\n\r\nWithin 24 hours",
    );

    assert_eq!(message.arrival.at, Some(moment("2026-12-28T09:00:00Z")));
    assert_eq!(
        message.content.written_at,
        Some(moment("2026-12-28T02:00:00Z"))
    );
}

#[test]
fn dates_that_do_not_exist_are_left_out() {
    for date in [
        "Mon, 31 Feb 2026 10:00:00 +0000",
        "99 99 9999 99:99",
        "0",
        "Fri",
    ] {
        let message = parse(format!("From: ann@example.com\r\nDate: {date}\r\n\r\nHi"));
        assert_eq!(message.content.written_at, None, "{date}");
    }
}

#[test]
fn headers_in_an_unmarked_alphabet_are_readable() {
    let raw = b"From: \"\xc0\xed\xed\xe0\" <ann@example.com>\r\nTo: \"\xd0\x91\xd0\xbe\xd0\xb1\" <bob@example.com>\r\n\
        Subject: \xd1\xf0\xee\xf7\xed\xee: \xf1\xe5\xf0\xe2\xe5\xf0\r\n\r\nHi";

    let message = parse(raw);

    assert_eq!(message.content.subject, "Срочно: сервер");
    assert_eq!(message.content.sender().name, "Анна");
    assert_eq!(message.content.to[0].name, "Боб");
}

#[test]
fn every_sign_of_the_sender_is_kept_and_tricks_are_removed() {
    let content = parse(
        "From: \"Host\u{202e} Nord\" <a@example.com>\r\nFrom: b@example.net\r\n\
         Reply-To: c@example.org\r\nDelivered-To: Me@Example.com\r\n\
         Subject: Your\u{200b} server\r\n =?utf-8?B?0YHQtQ==?= =?utf-8?B?0YDQstC10YA=?=\r\n\
         Auto-Submitted: auto-replied; owner-email=\"x@example.com\"\r\nPrecedence: Bulk\r\n\
         List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nHi",
    )
    .content;

    let senders: Vec<_> = content
        .from
        .iter()
        .map(|from| from.email.as_str())
        .collect();
    assert_eq!(senders, ["a@example.com", "b@example.net"]);
    assert_eq!(content.sender().name, "Host Nord");
    assert_eq!(content.reply_to[0].email, "c@example.org");
    assert_eq!(content.delivered_to, ["me@example.com"]);
    assert_eq!(content.subject, "Your server сервер");
    assert_eq!(content.auto_submitted.as_deref(), Some("auto-replied"));
    assert!(content.is_bulk() && content.bulk.is_one_click);
}

#[test]
fn a_message_without_an_id_keeps_its_name_in_every_stage() {
    let account = AccountId::from_address("me@example.com");
    let head = "From: ann@example.com\r\nSubject: Hi\r\n";
    let whole = format!("{head}Content-Type: text/plain\r\n\r\nLong text");
    let key = |raw: &str, stage| {
        let message = MimeParser
            .parse(raw.as_bytes(), None, stage)
            .expect("a message");
        (
            MessageKey::of(account.clone(), &message.content),
            message.rfc_id,
        )
    };

    let complete = key(&whole, ReadStage::Complete);
    assert_eq!(key(&format!("{head}\r\n"), ReadStage::Headers), complete);
    let excerpt = format!("{head}Content-Type: text/plain; charset=utf-8\r\n\r\nLong");
    assert_eq!(key(&excerpt, ReadStage::Excerpt), complete);
}

#[test]
fn a_part_of_a_message_says_what_is_missing() {
    let raw = b"From: ann@example.com\r\n\r\nBeginning";
    for (stage, gap) in [
        (ReadStage::Headers, Gap::TextMissing),
        (ReadStage::Excerpt, Gap::MiddleMissing),
        (ReadStage::Cut, Gap::Cut),
    ] {
        let content = MimeParser
            .parse(raw, None, stage)
            .expect("a message")
            .content;
        assert_eq!(content.gaps, [gap]);
        assert!(content.alternatives.iter().all(|text| !text.is_complete));
    }
}
