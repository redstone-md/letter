//! Notices on their way through the real rules, with the ports in memory.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    AccountId, Address, AlertRequest, BrokenPattern, CaseId, CaseState, Evidence, FoundIn, History,
    IncidentWatch, Ledger, MessageKey, Observation, OrganisationId, Party, Receiver, SenderCheck,
    SpamOpinion, StateNotice, Thread, Triage, WordRules,
};
use letter_core::{
    AddressPattern, Alternative, AlternativeKind, Arrival, ArrivalSource, Hop, MessageContent,
    TraceLine,
};

use crate::{alerts::Requests, history::Remembered, incidents::Notices, ledger::Book};

pub const ME: &str = "ops@me.example";
pub const HOST: &str = "noreply@host.example";
const BORDER: &str = "mx.me.example";

/// Minutes after a fixed morning.
pub fn minute(minutes: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-03-01T08:00:00Z".parse().expect("a date");
    start + TimeDelta::minutes(minutes)
}

#[derive(Clone)]
pub struct Notice {
    pub from: &'static str,
    pub at: DateTime<Utc>,
    pub subject: String,
    pub text: String,
    pub is_proven: bool,
    pub found_in: FoundIn,
    pub has_arrival: bool,
    pub is_bulk: bool,
}

impl Notice {
    pub fn new(at: i64, subject: &str, text: &str) -> Self {
        Self {
            from: HOST,
            at: minute(at),
            subject: subject.into(),
            text: text.into(),
            is_proven: true,
            found_in: FoundIn::Inbox,
            has_arrival: true,
            is_bulk: false,
        }
    }

    pub fn attack(at: i64, address: &str) -> Self {
        let text = format!(
            "We have detected an attack on {address}. Traffic is now filtered. We will write \
             again as soon as the attack has ended."
        );
        Self::new(at, &format!("Attack detected on {address}"), &text)
    }

    pub fn calm(at: i64, address: &str) -> Self {
        let text = format!("The attack on {address} has ended. Traffic is back to normal.");
        Self::new(at, &format!("End of the attack on {address}"), &text)
    }

    pub fn from(mut self, address: &'static str) -> Self {
        self.from = address;
        self
    }

    fn evidence(&self) -> Evidence {
        let domain = self.from.rsplit('@').next().unwrap_or_default();
        let results = if self.is_proven {
            format!("{BORDER}; dkim=pass header.d={domain}; spf=pass smtp.mailfrom={domain}")
        } else {
            format!("{BORDER}; dkim=none; spf=fail smtp.mailfrom=x.example")
        };
        let content = MessageContent {
            message_id: Some(format!(
                "{}.{}@{domain}",
                self.at.timestamp(),
                self.subject.replace(' ', "-")
            )),
            from: vec![Address::new("Host Nord", self.from)],
            to: vec![Address::new("Alex Novak", ME)],
            subject: self.subject.clone(),
            written_at: Some(self.at),
            trace: vec![
                TraceLine::Received(Hop {
                    by: Some(BORDER.into()),
                    from: Some(format!("out.{domain}")),
                    address: "198.51.100.9".parse().ok(),
                    at: Some(self.at),
                }),
                TraceLine::Results(results),
            ],
            alternatives: vec![Alternative::whole(
                AlternativeKind::Plain,
                self.text.as_str(),
            )],
            precedence: self.is_bulk.then(|| "bulk".into()),
            ..MessageContent::default()
        };
        Evidence {
            key: MessageKey::of(AccountId::from_address(ME), &content),
            content,
            arrival: Arrival {
                at: self.has_arrival.then_some(self.at),
                source: ArrivalSource::Received,
                is_uncertain: false,
            },
            found_in: self.found_in,
            is_outgoing: false,
            receiver: Receiver {
                own_addresses: vec![AddressPattern::from(ME.to_owned())],
                forwarders: Vec::new(),
                reached_under: Vec::new(),
                imap_host: "imap.me.example".into(),
                result_servers: vec![BORDER.into()],
                has_no_results: false,
                time_zone: chrono_tz::Europe::Prague,
                end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
            },
            thread: Thread::default(),
            signatures: None,
            spam: SpamOpinion::default(),
        }
    }
}

/// The program without screen and servers.
pub struct Desk {
    triage: Triage,
    pub book: Arc<Book>,
    alerts: Requests,
    pub notices: Arc<Notices>,
    watch: IncidentWatch,
}

impl Desk {
    /// Host Nord writes for a year already.
    pub fn new() -> Self {
        let history = Arc::new(Remembered::new(None));
        for days in [300, 200, 100, 50] {
            let at = minute(-days * 24 * 60);
            let seen = Observation {
                key: MessageKey::gmail(AccountId::from_address(ME), days.unsigned_abs()),
                at,
                party: host(),
                address: HOST.into(),
                is_proven: true,
                hop: None,
                is_infrastructure: false,
                names_mine: false,
                prints: Vec::new(),
                figures: Vec::new(),
                written_to: Vec::new(),
            };
            history.record(&seen).expect("recorded");
        }
        let book = Arc::new(Book::default());
        let notices = Arc::new(Notices::default());
        Self {
            triage: Triage::new(
                Arc::new(WordRules::new()),
                Arc::new(SenderCheck::new(book.clone())),
                history,
                book.clone(),
            ),
            watch: IncidentWatch::new(notices.clone()),
            book,
            alerts: Requests::default(),
            notices,
        }
    }

    pub fn state(&self, notice: &Notice) -> Option<StateNotice> {
        self.triage.read(&notice.evidence()).expect("facts").state
    }

    /// The case that the notice settles.
    pub fn hear(&self, notice: &Notice) -> Option<CaseId> {
        let evidence = notice.evidence();
        let facts = self.triage.read(&evidence).expect("facts");
        self.watch.heard(&evidence, &facts).expect("noted")
    }

    pub fn check(&self, at: i64) -> Vec<BrokenPattern> {
        self.watch.check(minute(at)).expect("checked")
    }

    pub fn tell(&self, at: i64, pattern: &BrokenPattern) -> CaseId {
        let told = self
            .watch
            .tell(&*self.book, &self.alerts, minute(at), pattern);
        told.expect("told")
    }

    pub fn settle(&self, at: i64, case: CaseId) -> bool {
        let settled = self.watch.settle(&*self.book, minute(at), case);
        settled.expect("settled")
    }

    pub fn state_of(&self, case: CaseId) -> CaseState {
        let case = self.book.case(case).expect("read");
        case.expect("a case").state
    }

    /// Checks every minute and tells everything; returns the new alerts.
    pub fn live(&self, minutes: std::ops::RangeInclusive<i64>) -> Vec<AlertRequest> {
        let known = self.alerts.0.lock().expect("requests").len();
        for at in minutes {
            for pattern in self.check(at) {
                self.tell(at, &pattern);
            }
        }
        self.alerts.0.lock().expect("requests")[known..].to_vec()
    }
}

pub fn host() -> Party {
    Party::Organisation(OrganisationId::new("host.example"))
}
