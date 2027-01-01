//! From the bytes of a mail to its case and its alert, with the real parser,
//! the real rules and the real store. All mail is invented.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    AlertBook, AlertSort, CaseChange, CaseState, Evidence, FoundIn, History, Ledger, ObjectKind,
    OwnObject, Place, Placement, Receiver, SenderCheck, SpamOpinion, Thread, Triage, WordRules,
};
use letter_core::{AccountId, AddressPattern, MessageKey};
use letter_mail::{IncomingMessage, MimeParser, ReadStage};
use letter_work::WorkStore;

const ME: &str = "ops@me.example";

struct Mailbox {
    triage: Triage,
    work: Arc<WorkStore>,
}

/// Bytes, and the moment they arrived.
#[derive(Clone)]
struct Raw(String, DateTime<Utc>);

fn hour(hours: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-01-04T08:00:00Z".parse().expect("a date");
    start + TimeDelta::hours(hours)
}

/// A mail of the provider as the user's server stored it.
fn raw(at: DateTime<Utc>, subject: &str, body: &str) -> Raw {
    let date = at.to_rfc2822();
    Raw(
        format!(
            "Received: from out.host-nord.example (out.host-nord.example [198.51.100.9])\r\n\
             \tby mx.me.example (Postfix) with ESMTPS id 4XyZ; {date}\r\n\
             Authentication-Results: mx.me.example; dkim=pass header.d=host-nord.example\r\n\
             From: Host Nord <support@host-nord.example>\r\nTo: {ME}\r\n\
             Message-ID: <{}.{}@host-nord.example>\r\nDate: {date}\r\nSubject: {subject}\r\n\
             {}",
            at.timestamp(),
            subject.len(),
            body.replace('\n', "\r\n"),
        ),
        at,
    )
}

fn text(at: DateTime<Utc>, subject: &str, text: &str) -> Raw {
    let body = format!("Content-Type: text/plain; charset=utf-8\n\n{text}\n");
    raw(at, subject, &body)
}

/// Thirty days with an attack each, seen in two notices.
fn notices() -> Vec<Raw> {
    let of_day = |day: i64| {
        let address = format!("192.0.2.{day}");
        let at = hour(day * 24);
        [
            text(
                at,
                &format!("Attack detected on {address}"),
                &format!(
                    "We have detected an attack on IP address {address}. No action is needed."
                ),
            ),
            text(
                at + TimeDelta::minutes(9),
                &format!("End of the attack on {address}"),
                &format!("The attack on IP address {address} has ended."),
            ),
        ]
    };
    (0..30).flat_map(of_day).collect()
}

/// Two versions, the complaint of somebody else below, and a signature.
fn ticket() -> Raw {
    let body = "MIME-Version: 1.0\n\
        Content-Type: multipart/alternative; boundary=b1\n\
        \n\
        --b1\n\
        Content-Type: text/plain; charset=utf-8\n\
        \n\
        Dear customer,\n\
        \n\
        we have received a complaint about your server web-1. Please send us your\n\
        statement within 24 hours. If we do not hear from you, the IP address may be\n\
        locked.\n\
        \n\
        -- start of the technical details --\n\
        Our logs show 40 connections. Stop it within 2 hours.\n\
        -- end of the technical details --\n\
        \n\
        -- \n\
        Host Nord, Abuse Team\n\
        --b1\n\
        Content-Type: text/html; charset=utf-8\n\
        \n\
        <html><head><style>p { color: red }</style></head><body><p>Dear customer,</p>\n\
        <p>we have received a complaint about your server <b>web-1</b>. Please send us your\n\
        statement within 24&nbsp;hours. If we do not hear from you, the IP address may be\n\
        locked.</p></body></html>\n\
        --b1--\n";
    raw(hour(31 * 24), "Complaint [Ticket#417]", body)
}

impl Mailbox {
    fn new() -> Self {
        let work = Arc::new(WorkStore::in_memory().expect("a store"));
        let account = AccountId::from_address(ME);
        work.set_read_back_to(&account, hour(-365 * 24))
            .expect("saved");
        let web_1 = OwnObject {
            kind: ObjectKind::Host,
            value: "web-1".into(),
        };
        work.save_own_object(&web_1).expect("saved");
        let senders = Arc::new(SenderCheck::new(work.clone()));
        let words = Arc::new(WordRules::new());
        Self {
            triage: Triage::new(words, senders, work.clone(), work.clone()),
            work,
        }
    }

    /// The order the program follows. The second value names mail whose place
    /// may have changed.
    fn deliver(&self, raw: &Raw) -> (Placement, Vec<MessageKey>) {
        let evidence = evidence(raw);
        let facts = self.triage.read(&evidence).expect("facts");
        let placement = self.triage.place(&evidence, &facts).expect("a place");
        let seen = self.triage.observation(&evidence, &facts);
        let recorded = self.work.record(&seen).expect("recorded");
        let case = self
            .work
            .apply(&evidence.key, raw.1, &placement.case)
            .expect("applied");
        if let Some(mut wish) = placement.alert.clone() {
            wish.case = case;
            self.work.request(raw.1, &wish).expect("requested");
        }
        (placement, recorded.affected)
    }

    fn loud_alerts(&self) -> usize {
        let due = self.work.due().expect("asked");
        due.iter()
            .filter(|alert| alert.request.sort == AlertSort::AtOnce)
            .count()
    }
}

fn parse(raw: &Raw) -> IncomingMessage {
    MimeParser
        .parse(raw.0.as_bytes(), Some(raw.1), ReadStage::Complete)
        .expect("a message")
}

fn key(raw: &Raw) -> MessageKey {
    MessageKey::of(AccountId::from_address(ME), &parse(raw).content)
}

fn evidence(raw: &Raw) -> Evidence {
    let message = parse(raw);
    Evidence {
        key: key(raw),
        content: message.content,
        arrival: message.arrival,
        found_in: FoundIn::Inbox,
        is_outgoing: false,
        receiver: Receiver {
            own_addresses: vec![AddressPattern::from(ME.to_owned())],
            forwarders: Vec::new(),
            reached_under: Vec::new(),
            imap_host: "imap.me.example".into(),
            result_servers: vec!["mx.me.example".into()],
            has_no_results: false,
            time_zone: chrono_tz::Europe::Prague,
            end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
        },
        thread: Thread::default(),
        signatures: None,
        spam: SpamOpinion::default(),
    }
}

#[test]
fn a_ticket_among_notices_becomes_one_case_until_it_is_closed() {
    let mailbox = Mailbox::new();
    let places: Vec<Place> = notices()
        .iter()
        .map(|notice| mailbox.deliver(notice).0.place)
        .collect();
    // From a host that is known by now, the end of an attack is no news to
    // decide on.
    let (last, earlier) = places.split_last().expect("there are notices");
    assert!(!earlier.contains(&Place::NeedsMe));
    assert_eq!(
        (earlier.last(), last),
        (Some(&Place::Unclear), &Place::Ordinary)
    );
    assert_eq!(mailbox.loud_alerts(), 0);

    // A crash after the first writing lets everything happen again.
    for _ in 0..2 {
        let (placement, _) = mailbox.deliver(&ticket());
        assert_eq!(placement.place, Place::NeedsMe, "{placement:#?}");
    }
    let key = key(&ticket());
    let case = mailbox.work.case_of(&key).expect("asked").expect("a case");
    assert_eq!(case.content.title, "Complaint [Ticket#417]");
    assert_eq!(case.content.case_number.as_deref(), Some("417"));
    let due = case.content.due.expect("a date");
    assert_eq!(due.at, Some(hour(32 * 24)), "not the date of the evidence");
    assert!(case.content.has_countdown);
    let consequence = case.content.consequence.expect("a consequence");
    assert!(consequence.text.contains("locked"), "{consequence:?}");
    assert_eq!(mailbox.loud_alerts(), 1);

    let reminder = "This ticket will be closed if we do not hear from you.";
    let closed = "Ticket #417 has been closed. Thank you.";
    for (at, words, state) in [
        (5, reminder, CaseState::NeedsMe),
        (9, closed, CaseState::Done),
    ] {
        let news = text(hour(31 * 24 + at), "Re: Complaint [Ticket#417]", words);
        mailbox.deliver(&news);
        let case = mailbox.work.case(case.id).expect("asked");
        assert_eq!(case.expect("the case").state, state, "{words}");
    }
}

/// A mailbox is read back from the newest mail to the oldest.
#[test]
fn mail_read_backwards_ends_in_the_same_places() {
    let mut mail = notices();
    mail.push(ticket());

    let forwards = Mailbox::new();
    let expected: Vec<Place> = mail
        .iter()
        .map(|raw| forwards.deliver(raw).0.place)
        .collect();

    let backwards = Mailbox::new();
    let mut waiting = Vec::new();
    for raw in mail.iter().rev() {
        waiting.extend(backwards.deliver(raw).1);
    }
    while let Some(again) = waiting.pop() {
        let raw = mail.iter().find(|raw| key(raw) == again).expect("known");
        waiting.extend(backwards.deliver(raw).1);
    }
    let found: Vec<Place> = mail
        .iter()
        .map(|raw| {
            let evidence = evidence(raw);
            let facts = backwards.triage.read(&evidence).expect("facts");
            backwards
                .triage
                .place(&evidence, &facts)
                .expect("a place")
                .place
        })
        .collect();

    assert_eq!(found, expected);
    let case = backwards.work.case_of(&key(&ticket())).expect("asked");
    assert_eq!(case.map(|case| case.state), Some(CaseState::NeedsMe));
    let again = backwards.deliver(&ticket()).0;
    assert!(matches!(again.case, CaseChange::Open(_)));
}
