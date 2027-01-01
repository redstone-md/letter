//! Invented mail for all tests of the store.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AccountId, AlertCause, AlertRequest, AlertSort, AnswerWay, CaseChange, CaseDraft, CaseUpdate,
    Deadline, DeadlineBasis, MessageKey, ObjectKind, Observation, OrganisationId, OwnObject, Party,
    Quote, Reason, ReasonValue, Rule, TextKey, TextPrint,
};
use letter_core::{AlternativeKind, SourceRange, TextPart};
use letter_work::WorkStore;

pub fn store() -> WorkStore {
    WorkStore::in_memory().expect("store")
}

/// Hours after a fixed morning.
pub fn hour(hours: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-11-02T08:00:00Z".parse().expect("date");
    start + TimeDelta::hours(hours)
}

pub fn day(days: i64) -> DateTime<Utc> {
    hour(days * 24)
}

pub fn key(number: u32) -> MessageKey {
    key_in("ops@example.com", number)
}

pub fn key_in(account: &str, number: u32) -> MessageKey {
    MessageKey::parse(&format!("id:{number:032x}|{account}")).expect("key")
}

pub fn host() -> Party {
    organisation("host.example")
}

pub fn organisation(domain: &str) -> Party {
    Party::Organisation(OrganisationId::new(domain))
}

pub fn quote(text: &str) -> Quote {
    Quote {
        text: text.into(),
        source: SourceRange {
            part: TextPart::Plain,
            start: 3,
            end: 20,
        },
    }
}

pub fn due(at: DateTime<Utc>, basis: DeadlineBasis) -> Deadline {
    Deadline {
        at: Some(at),
        other_reading: None,
        basis,
        is_uncertain: false,
        quote: quote("within 24 hours"),
    }
}

pub fn reason(rule: Rule, words: &str) -> Reason {
    Reason {
        rule,
        value: ReasonValue::Quote(words.into()),
        source: None,
    }
}

pub fn web1() -> OwnObject {
    OwnObject {
        kind: ObjectKind::Host,
        value: "web-1".into(),
    }
}

/// A copyright complaint with a date.
pub fn ticket() -> CaseDraft {
    CaseDraft {
        party: host(),
        who: "Host Nord".into(),
        title: "Copyright complaint, web-1".into(),
        account: AccountId::from_address("ops@example.com"),
        due: Some(due(hour(24), DeadlineBasis::On)),
        has_countdown: true,
        consequence: Some(quote("the IP may be locked")),
        answer_way: AnswerWay::Panel,
        case_number: Some("AB-402".into()),
        matter: None,
        objects: vec![web1()],
        reasons: vec![reason(Rule::Loss, "the IP may be locked")],
        invitation: None,
    }
}

pub fn open(draft: CaseDraft) -> CaseChange {
    CaseChange::Open(Box::new(draft))
}

pub fn update(case: letter_attention::CaseId, update: CaseUpdate) -> CaseChange {
    CaseChange::Update {
        case,
        update: Box::new(update),
    }
}

pub fn seen(number: u32, at: DateTime<Utc>) -> Observation {
    Observation {
        key: key(number),
        at,
        party: host(),
        address: "abuse@host.example".into(),
        is_proven: true,
        hop: Some("192.0.2.14".parse().expect("address")),
        is_infrastructure: false,
        names_mine: false,
        prints: Vec::new(),
        figures: Vec::new(),
        written_to: Vec::new(),
    }
}

pub fn print(text: &str) -> TextPrint {
    TextPrint {
        part: AlternativeKind::Plain,
        key: TextKey(text.into()),
        party: host(),
        subject_mask: "Attack on #".into(),
        sender_name: Some("host nord".into()),
        repeated: vec![(7, 3)],
        alone: vec![(7, 8)],
        sentences: vec![u64::MAX, 7],
        pictures: vec![("host.example/logo-#.png".into(), 2)],
        link_domains: vec!["host.example".into()],
        file_types: Vec::new(),
        picture_sizes: Vec::new(),
        units: Vec::new(),
        asking: Vec::new(),
        addresses: Vec::new(),
        is_complete: true,
    }
}

pub fn alert(number: u32, mark: &str) -> AlertRequest {
    AlertRequest {
        sort: AlertSort::Collected,
        cause: AlertCause::Case,
        message: key(number),
        case: None,
        party: host(),
        mark: mark.into(),
        text: None,
        is_unconfirmed: false,
        is_from_stranger: false,
    }
}
