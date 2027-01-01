//! Invented mailboxes, and memory for what the rules ask.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    AnswerWay, Evidence, FoundIn, History, Ledger, Observation, Organisation, OrganisationId,
    OwnObject, Party, Receiver, SenderCheck, SenderFacts, SenderRules, SpamOpinion, Thread,
    last_hop,
};
use letter_core::{
    AccountId, Address, AddressPattern, Arrival, ArrivalSource, Hop, MessageContent, MessageKey,
    TraceLine,
};

use crate::{history::Remembered, ledger::Book};

pub const GMAIL: &str = "imap.gmail.com";
pub const ICLOUD: &str = "imap.mail.me.com";
pub const OWN: &str = "imap.example.org";
/// Where the border server of `OWN` signs its results.
pub const OWN_MX: &str = "mx.example.org";

pub fn day(day: i64) -> DateTime<Utc> {
    DateTime::from_timestamp((20_000 + day) * 86_400, 0).expect("a date")
}

pub fn key(name: &str) -> MessageKey {
    let content = MessageContent {
        message_id: Some(name.into()),
        ..MessageContent::default()
    };
    MessageKey::of(AccountId::from_address("me@example.org"), &content)
}

pub fn received(by: &str, from: &str, address: &str) -> TraceLine {
    let text = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    TraceLine::Received(Hop {
        by: text(by),
        from: text(from),
        address: address.parse().ok(),
        at: None,
    })
}

pub fn results(text: &str) -> TraceLine {
    TraceLine::Results(text.into())
}

pub fn mail(from: &str, imap_host: &str, trace: Vec<TraceLine>) -> Evidence {
    let content = MessageContent {
        from: Address::parse_list(from),
        trace,
        ..MessageContent::default()
    };
    Evidence {
        key: key("1"),
        content,
        arrival: Arrival {
            at: Some(day(100)),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        found_in: FoundIn::Inbox,
        is_outgoing: false,
        receiver: Receiver {
            own_addresses: vec![AddressPattern::Exact("me@example.org".into())],
            forwarders: Vec::new(),
            reached_under: Vec::new(),
            imap_host: imap_host.into(),
            result_servers: Vec::new(),
            has_no_results: false,
            time_zone: chrono_tz::Europe::Prague,
            end_of_work: NaiveTime::MIN,
        },
        thread: Thread::default(),
        signatures: None,
        spam: SpamOpinion::default(),
    }
}

/// Mail that arrived at Gmail from outside, with these results.
pub fn at_gmail(from: &str, found: &str) -> Evidence {
    mail(
        from,
        GMAIL,
        vec![
            received("2001:db8::1", "", ""),
            received("mx.google.com", "mail.host.example", "192.0.2.9"),
            results(&format!("mx.google.com; {found}")),
        ],
    )
}

/// The user's memory of earlier mail and decisions.
pub struct World {
    ledger: Arc<Book>,
    history: Remembered,
}

impl World {
    /// Every account was read back for a year.
    pub fn new() -> Self {
        Self {
            ledger: Arc::default(),
            history: Remembered::new(Some(day(-300))),
        }
    }

    pub fn just_started() -> Self {
        Self {
            history: Remembered::new(None),
            ..Self::new()
        }
    }

    pub fn with_organisation(self, organisation: &Organisation) -> Self {
        let saved = self.ledger.save_organisation(organisation);
        saved.expect("no port failed");
        self
    }

    pub fn with_objects(self, objects: &[OwnObject]) -> Self {
        for object in objects {
            self.ledger.save_own_object(object).expect("no port failed");
        }
        self
    }

    pub fn check(&self, evidence: &Evidence) -> SenderFacts {
        let ledger = Arc::clone(&self.ledger);
        SenderCheck::new(ledger)
            .check(evidence, &self.history)
            .expect("no port failed")
    }

    /// Checks mail as it came in on these days and remembers it.
    pub fn receive(&self, evidence: &Evidence, days: &[i64]) {
        for (at, number) in days.iter().zip(0..) {
            let facts = self.check(evidence);
            self.remember(&Observation {
                key: key(&format!("{at}-{number}")),
                at: day(*at),
                party: facts.party,
                address: facts.address,
                is_proven: facts.standing == letter_attention::Standing::Proven,
                hop: last_hop(evidence),
                is_infrastructure: false,
                names_mine: false,
                prints: Vec::new(),
                figures: Vec::new(),
                written_to: Vec::new(),
            });
        }
    }

    /// The user wrote to somebody.
    pub fn wrote_to(&self, party: Party, address: &str, at: i64) {
        self.remember(&Observation {
            key: key(&format!("sent-{at}")),
            at: day(at),
            party,
            address: "me@example.org".into(),
            is_proven: false,
            hop: None,
            is_infrastructure: false,
            names_mine: false,
            prints: Vec::new(),
            figures: Vec::new(),
            written_to: vec![address.into()],
        });
    }

    fn remember(&self, observation: &Observation) {
        self.history.record(observation).expect("no port failed");
    }
}

pub fn organisation(domains: &[&str], is_important: bool) -> Organisation {
    Organisation {
        id: OrganisationId::new(domains[0]),
        name: "Host Nord".into(),
        domains: domains.iter().map(|domain| (*domain).into()).collect(),
        is_important,
        may_wake: false,
        sends_infrastructure: true,
        panel: None,
        answer_way: AnswerWay::Unknown,
    }
}

/// `hours` after a day began.
pub fn hour(of: i64, hours: i64) -> DateTime<Utc> {
    day(of) + TimeDelta::hours(hours)
}
