//! Invented mailboxes, and memory for what the rules ask.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    Evidence, FoundIn, History, Observation, Party, PortError, Receiver, Recorded, SenderCheck,
    SenderFacts, SenderHistory, SenderRules, SpamOpinion, TextHistory, TextKey, Thread, last_hop,
};
use letter_core::{
    AccountId, Address, AddressPattern, Arrival, ArrivalSource, Hop, MessageContent, MessageKey,
    TraceLine,
};

use crate::ledger::Book;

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
    seen: Mutex<Vec<Observation>>,
    read_back_to: Option<DateTime<Utc>>,
}

impl World {
    /// Every account was read back for a year.
    pub fn new() -> Self {
        Self {
            ledger: Arc::default(),
            seen: Mutex::default(),
            read_back_to: Some(day(-300)),
        }
    }

    pub fn just_started() -> Self {
        Self {
            read_back_to: None,
            ..Self::new()
        }
    }

    pub fn with(ledger: Book) -> Self {
        Self {
            ledger: Arc::new(ledger),
            ..Self::new()
        }
    }

    pub fn check(&self, evidence: &Evidence) -> SenderFacts {
        let ledger = Arc::clone(&self.ledger);
        SenderCheck::new(ledger)
            .check(evidence, self)
            .expect("no port failed")
    }

    /// Checks mail as it came in on these days and remembers it.
    pub fn receive(&self, evidence: &Evidence, days: &[i64]) {
        for (at, number) in days.iter().zip(0..) {
            let facts = self.check(evidence);
            self.remember(Observation {
                key: key(&format!("{at}-{number}")),
                at: day(*at),
                party: facts.party,
                address: facts.address,
                is_proven: facts.standing == letter_attention::Standing::Proven,
                hop: last_hop(evidence),
                is_infrastructure: false,
                prints: Vec::new(),
                written_to: Vec::new(),
            });
        }
    }

    /// The user wrote to somebody.
    pub fn wrote_to(&self, party: Party, address: &str, at: i64) {
        self.remember(Observation {
            key: key(&format!("sent-{at}")),
            at: day(at),
            party,
            address: "me@example.org".into(),
            is_proven: false,
            hop: None,
            is_infrastructure: false,
            prints: Vec::new(),
            written_to: vec![address.into()],
        });
    }

    fn remember(&self, observation: Observation) {
        self.seen.lock().expect("no panic").push(observation);
    }

    fn sum(&self, before: DateTime<Utc>, concerns: impl Fn(&Observation) -> bool) -> SenderHistory {
        let seen = self.seen.lock().expect("no panic");
        let mut sum = SenderHistory::default();
        for mail in seen
            .iter()
            .filter(|mail| mail.at < before && concerns(mail))
        {
            if !mail.written_to.is_empty() {
                sum.written_to += 1;
                continue;
            }
            sum.count += 1;
            sum.first_seen.get_or_insert(mail.at);
            sum.last_seen = Some(mail.at);
            if mail.is_proven {
                sum.proven += 1;
                sum.first_proven.get_or_insert(mail.at);
                sum.last_proven = Some(mail.at);
            }
            if let Some(hop) = mail.hop {
                match sum.networks.iter_mut().find(|(known, ..)| *known == hop) {
                    Some((_, count, _, last)) => (*count, *last) = (*count + 1, mail.at),
                    None => sum.networks.push((hop, 1, mail.at, mail.at)),
                }
            }
        }
        sum
    }
}

impl History for World {
    fn record(&self, observation: &Observation) -> Result<Recorded, PortError> {
        self.remember(observation.clone());
        Ok(Recorded::default())
    }

    fn party(&self, party: &Party, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        Ok(self.sum(before, |mail| mail.party == *party))
    }

    fn address(&self, address: &str, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        Ok(self.sum(before, |mail| {
            mail.written_to.iter().any(|to| to == address)
                || mail.written_to.is_empty() && mail.address == address
        }))
    }

    fn text(&self, _: &TextKey, _: DateTime<Utc>) -> Result<Option<TextHistory>, PortError> {
        Ok(None)
    }

    fn texts_of(
        &self,
        _: &Party,
        _: DateTime<Utc>,
        _: usize,
    ) -> Result<Vec<TextHistory>, PortError> {
        Ok(Vec::new())
    }

    fn read_back_to(&self, _: &AccountId) -> Result<Option<DateTime<Utc>>, PortError> {
        Ok(self.read_back_to)
    }

    fn set_read_back_to(&self, _: &AccountId, _: DateTime<Utc>) -> Result<(), PortError> {
        Err(PortError::NotFound("a place to write".into()))
    }
}

/// `hours` after a day began.
pub fn hour(of: i64, hours: i64) -> DateTime<Utc> {
    day(of) + TimeDelta::hours(hours)
}
