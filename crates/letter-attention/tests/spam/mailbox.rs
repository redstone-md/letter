//! A mailbox without any training, judged by the real rules.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    AccountId, Act, DecidedBy, Evidence, FoundIn, History, Ledger, MessageKey, NewDecision,
    Observation, Party, Placement, Receiver, SenderCheck, SmallReader, SpamOpinion, Target, Thread,
    Triage, WordRules, last_hop,
};
use letter_core::AddressPattern;
use letter_mail::{MimeParser, ReadStage};

use crate::{history::Remembered, ledger::Book};

const ME: &str = "me@ops.example";
const BORDER: &str = "mx.ops.example";

#[derive(Clone, Copy)]
pub struct Mail<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub reply_to: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    pub html: &'a str,
}

impl Default for Mail<'_> {
    fn default() -> Self {
        Self {
            from: "",
            to: ME,
            reply_to: "",
            subject: "",
            text: "",
            html: "",
        }
    }
}

impl Mail<'_> {
    fn address(&self) -> &str {
        let (_, address) = self.from.rsplit_once('<').expect("an address");
        address.trim_end_matches('>')
    }

    /// Spam proves its own domain like everybody else.
    fn raw(&self, at: DateTime<Utc>) -> String {
        let (_, domain) = self.address().rsplit_once('@').expect("a domain");
        let (kind, body) = if self.html.is_empty() {
            ("plain", self.text)
        } else {
            ("html", self.html)
        };
        let answers = if self.reply_to.is_empty() {
            String::new()
        } else {
            format!("Reply-To: <{}>\r\n", self.reply_to)
        };
        let date = at.to_rfc2822();
        format!(
            "Received: from out.{domain} (out.{domain} [198.51.100.9])\r\n\
             \tby {BORDER} with ESMTPS id 4XyZ; {date}\r\n\
             Authentication-Results: {BORDER}; dkim=pass header.d={domain}\r\n\
             From: {}\r\nTo: {}\r\n{answers}Date: {date}\r\nSubject: {}\r\n\
             Message-ID: <{}@{domain}>\r\n\
             Content-Type: text/{kind}; charset=utf-8\r\n\r\n{body}\r\n",
            self.from,
            self.to,
            self.subject,
            at.timestamp(),
        )
    }
}

pub struct Mailbox {
    history: Arc<Remembered>,
    book: Arc<Book>,
    pub reached_under: Vec<String>,
    pub is_like_marked: bool,
}

impl Mailbox {
    pub fn new() -> Self {
        Self {
            history: Arc::new(Remembered::new(Some(now() - TimeDelta::days(365)))),
            book: Arc::default(),
            reached_under: Vec::new(),
            is_like_marked: false,
        }
    }

    pub fn judge(&self, mail: &Mail) -> Placement {
        let evidence = self.evidence(mail, now());
        let triage = self.triage();
        let facts = triage.read(&evidence).expect("facts");
        triage.place(&evidence, &facts).expect("a place")
    }

    fn triage(&self) -> Triage {
        let senders = Arc::new(SenderCheck::new(self.book.clone()));
        let words = Arc::new(WordRules::new());
        Triage::new(words, senders, self.history.clone(), self.book.clone())
            .with_second_opinion(Arc::new(SmallReader::new()))
    }

    /// Three proven mails in three months.
    pub fn knows(&self, mail: &Mail) {
        for days in [90, 45, 5] {
            let at = now() - TimeDelta::days(days);
            let evidence = self.evidence(mail, at);
            let facts = self.triage().read(&evidence).expect("facts");
            let seen = self.observation(&evidence, facts.sender.party, mail.address());
            self.history.record(&seen).expect("recorded");
        }
    }

    pub fn wrote_to(&self, address: &str) {
        let mail = Mail {
            from: "Me <me@ops.example>",
            ..Mail::default()
        };
        let evidence = self.evidence(&mail, now() - TimeDelta::days(3));
        let sent = Observation {
            is_proven: false,
            written_to: vec![address.into()],
            ..self.observation(&evidence, Party::Person(ME.into()), ME)
        };
        self.history.record(&sent).expect("recorded");
    }

    /// What the user says about the sender of a mail.
    pub fn decide(&self, mail: &Mail, act: Act) {
        let decision = NewDecision {
            by: DecidedBy::You,
            act,
            target: Target::Sender(mail.address().into()),
        };
        self.book.decide(now(), &decision).expect("decided");
    }

    fn observation(&self, evidence: &Evidence, party: Party, address: &str) -> Observation {
        Observation {
            key: evidence.key.clone(),
            at: evidence.arrival.at.expect("a time"),
            party,
            address: address.into(),
            is_proven: true,
            hop: last_hop(evidence),
            is_infrastructure: false,
            names_mine: false,
            prints: Vec::new(),
            figures: Vec::new(),
            written_to: Vec::new(),
        }
    }

    fn evidence(&self, mail: &Mail, at: DateTime<Utc>) -> Evidence {
        let message = MimeParser
            .parse(mail.raw(at).as_bytes(), Some(at), ReadStage::Complete)
            .expect("a mail");
        Evidence {
            key: MessageKey::of(AccountId::from_address(ME), &message.content),
            content: message.content,
            arrival: message.arrival,
            found_in: FoundIn::Inbox,
            is_outgoing: false,
            receiver: Receiver {
                own_addresses: vec![AddressPattern::from(ME.to_owned())],
                forwarders: Vec::new(),
                reached_under: self.reached_under.clone(),
                imap_host: "imap.ops.example".into(),
                result_servers: vec![BORDER.into()],
                has_no_results: false,
                time_zone: chrono_tz::Tz::Europe__Prague,
                end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
            },
            thread: Thread::default(),
            signatures: None,
            spam: SpamOpinion {
                is_like_marked: self.is_like_marked,
                ..SpamOpinion::default()
            },
        }
    }
}

fn now() -> DateTime<Utc> {
    "2027-02-13T08:00:00Z".parse().expect("a date")
}
