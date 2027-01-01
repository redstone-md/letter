//! Invented mail for the tests of the word rules, and the corpus files.

#![allow(dead_code, reason = "each test program uses its own part of it")]

pub mod corpus;
pub mod score;

use std::sync::LazyLock;

use chrono::{DateTime, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Prague;
use letter_attention::{
    Deadline, Evidence, FoundIn, LanguageRules, Receiver, SpamOpinion, TextFacts, Thread, What,
    WordRules,
};
use letter_core::{
    AccountId, Address, Alternative, AlternativeKind, Arrival, ArrivalSource, MessageContent,
    MessageKey, Section, SectionKind,
};

pub static RULES: LazyLock<WordRules> = LazyLock::new(WordRules::new);

/// "2026-12-28T10:00" on a clock in Prague.
pub fn local(time: &str) -> DateTime<Utc> {
    let time = NaiveDateTime::parse_from_str(time, "%Y-%m-%dT%H:%M").expect("a time");
    let local = Prague.from_local_datetime(&time).earliest();
    local.expect("a time that exists").to_utc()
}

/// Monday morning, the arrival of all mail that names no other.
pub fn monday() -> DateTime<Utc> {
    local("2026-12-28T10:00")
}

pub fn plain(subject: &str, text: &str) -> MessageContent {
    MessageContent {
        message_id: Some("one@mail.example".into()),
        from: vec![Address::new("Host Nord", "desk@host.example")],
        subject: subject.into(),
        written_at: Some(monday()),
        alternatives: vec![Alternative::whole(AlternativeKind::Plain, text)],
        ..MessageContent::default()
    }
}

/// A text made of sections, in the order they are given.
pub fn sections(subject: &str, parts: &[(SectionKind, &str)]) -> MessageContent {
    let mut content = plain(subject, "");
    let alternative = &mut content.alternatives[0];
    for (kind, text) in parts {
        let start = alternative.text.len();
        alternative.text.push_str(text);
        let end = alternative.text.len();
        alternative.sections.push(Section {
            kind: *kind,
            start,
            end,
        });
    }
    content
}

pub fn evidence(content: MessageContent) -> Evidence {
    Evidence {
        key: MessageKey::of(AccountId::from_address("me@example.org"), &content),
        content,
        arrival: Arrival {
            at: Some(monday()),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        found_in: FoundIn::Inbox,
        is_outgoing: false,
        receiver: Receiver {
            own_addresses: Vec::new(),
            forwarders: Vec::new(),
            reached_under: Vec::new(),
            imap_host: "imap.example.org".into(),
            result_servers: Vec::new(),
            has_no_results: false,
            time_zone: Prague,
            end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
        },
        thread: Thread::default(),
        signatures: None,
        spam: SpamOpinion::default(),
    }
}

pub fn read(content: MessageContent) -> TextFacts {
    RULES.read(&evidence(content), &[])
}

pub fn deadlines(facts: &TextFacts) -> Vec<&Deadline> {
    let dates = facts.findings.iter().filter_map(|found| match &found.what {
        What::Deadline(deadline) => Some(deadline),
        _ => None,
    });
    dates.collect()
}
