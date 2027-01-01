//! Lets the real rules judge a sample in a mailbox of its own.
//!
//! Parser, word rules, sender check and placement are the ones of the program;
//! only the stores are in memory. Nothing is known about servers of the user,
//! and nobody decided anything: the first weeks with Letter, the hardest case.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::{NaiveTime, TimeDelta};
use chrono_tz::Tz;
use letter_attention::{
    AccountId, Evidence, Facts, FoundIn, History, MessageKey, Observation, Party, Placement,
    Receiver, Relation, SenderCheck, SenderRules, SentMail, SpamOpinion, Standing, Thread, Triage,
    WordRules,
};
use letter_core::{AddressPattern, MessageContent};
use letter_mail::{MimeParser, ReadStage};

use crate::{
    history::Remembered,
    ledger::Book,
    post::{BORDER, ME, arrival, raw},
    sample::{Acquaintance, Sample, SenderState},
};

/// Days before the measured mail, on which earlier mail came.
const EARLIER: [i64; 3] = [90, 45, 5];
/// More than the 90 days below which a history counts as short.
const READ_BACK_DAYS: i64 = 365;

pub struct Judged {
    pub evidence: Evidence,
    pub facts: Facts,
    pub placement: Placement,
    /// Of the rules alone, without the parser.
    pub took: Duration,
}

pub struct Judge {
    words: Arc<WordRules>,
}

impl Judge {
    pub fn new(words: WordRules) -> Self {
        Self {
            words: Arc::new(words),
        }
    }

    /// The word rules, to ask them how they heard a mail.
    #[allow(dead_code, reason = "only the example `check_pack` asks")]
    pub fn words(&self) -> &WordRules {
        &self.words
    }

    pub fn judge(&self, sample: &Sample) -> Judged {
        let read_back_to = arrival() - TimeDelta::days(READ_BACK_DAYS);
        let history = Arc::new(Remembered::new(Some(read_back_to)));
        let book = Arc::new(Book::default());
        let senders = Arc::new(SenderCheck::new(book.clone()));
        let evidence = evidence(sample);
        let party = senders
            .check(&evidence, history.as_ref())
            .expect("a sender")
            .party;
        remember(sample, &party, &history);

        let triage = Triage::new(self.words.clone(), senders, history, book);
        let start = Instant::now();
        let facts = triage.read(&evidence).expect("facts");
        let placement = triage.place(&evidence, &facts).expect("a place");
        let took = start.elapsed();
        assert_is_as_described(sample, &facts);
        Judged {
            evidence,
            facts,
            placement,
            took,
        }
    }
}

/// A measurement is worth nothing when the mailbox is not the described one.
fn assert_is_as_described(sample: &Sample, facts: &Facts) {
    let standing = match sample.sender_state {
        SenderState::Proven => Standing::Proven,
        SenderState::Unconfirmed => Standing::NotConfirmed,
        SenderState::Contradicted => Standing::Contradicted,
    };
    let relation = match facts.sender.relation {
        Relation::New => Acquaintance::New,
        Relation::KnownOrganisation => Acquaintance::Known,
        Relation::KnownPerson { .. } => Acquaintance::Person,
    };
    assert_eq!(facts.sender.standing, standing, "{}", sample.id);
    assert_eq!(relation, sample.relation, "{}", sample.id);
}

fn remember(sample: &Sample, party: &Party, history: &Remembered) {
    if sample.relation == Acquaintance::New {
        return;
    }
    for days in EARLIER {
        let received = Observation {
            key: earlier_key(sample, "in", days),
            at: arrival() - TimeDelta::days(days),
            party: party.clone(),
            address: sample.from.to_lowercase(),
            is_proven: true,
            hop: "198.51.100.9".parse().ok(),
            is_infrastructure: false,
            names_mine: false,
            prints: Vec::new(),
            figures: Vec::new(),
            written_to: Vec::new(),
        };
        history.record(&received).expect("recorded");
        if sample.relation == Acquaintance::Person {
            let sent = Observation {
                key: earlier_key(sample, "out", days),
                party: Party::Person(ME.into()),
                address: ME.into(),
                is_proven: false,
                hop: None,
                figures: Vec::new(),
                written_to: vec![sample.from.to_lowercase()],
                ..received
            };
            history.record(&sent).expect("recorded");
        }
    }
}

fn earlier_key(sample: &Sample, way: &str, days: i64) -> MessageKey {
    let content = MessageContent {
        message_id: Some(format!("{way}.{days}.{}@earlier.example", sample.id)),
        ..MessageContent::default()
    };
    MessageKey::of(AccountId::from_address(ME), &content)
}

fn evidence(sample: &Sample) -> Evidence {
    let message = MimeParser
        .parse(raw(sample).as_bytes(), Some(arrival()), ReadStage::Complete)
        .expect("a message");
    let answers = sample.is_answer().then(|| SentMail {
        key: earlier_key(sample, "out", 1),
        sent_at: arrival() - TimeDelta::days(1),
    });
    Evidence {
        key: MessageKey::of(AccountId::from_address(ME), &message.content),
        content: message.content,
        arrival: message.arrival,
        found_in: FoundIn::Inbox,
        is_outgoing: false,
        receiver: Receiver {
            own_addresses: vec![AddressPattern::from(ME.to_owned())],
            forwarders: Vec::new(),
            reached_under: Vec::new(),
            imap_host: "imap.me.example".into(),
            result_servers: vec![BORDER.into()],
            has_no_results: false,
            time_zone: zone(&sample.lang),
            end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
        },
        thread: Thread {
            members: answers.iter().map(|sent| sent.key.clone()).collect(),
            answers,
        },
        signatures: None,
        spam: SpamOpinion::default(),
    }
}

/// Where the reader of this language most likely lives.
pub fn zone(language: &str) -> Tz {
    match language {
        "ru" => Tz::Europe__Moscow,
        "uk" => Tz::Europe__Kyiv,
        "en" => Tz::Europe__London,
        _ => Tz::Europe__Prague,
    }
}
