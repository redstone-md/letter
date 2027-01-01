//! Letter without screen, servers and files.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    Act, AnswerWay, Case, CaseState, ClosedBy, DecidedBy, Evidence, FoundIn, History,
    LanguageRules, Ledger, NewDecision, ObjectKind, Observation, Organisation, OwnObject, Party,
    Placement, Receiver, SenderCheck, SentMail, SpamOpinion, Target, TextFacts, TextKey, Thread,
    Triage, WordRules,
};
use letter_core::{AccountId, Address, AddressPattern, Arrival, ArrivalSource, MessageKey};

use crate::{history::Remembered, ledger::Book, letters::Letter};

pub const ME: &str = "ops@me.example";
/// The server of the user that takes mail from outside.
pub const BORDER: &str = "mx.me.example";

/// Hours after the first morning of the invented year.
pub fn hour(hours: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-01-04T08:00:00Z".parse().expect("a date");
    start + TimeDelta::hours(hours)
}

/// Stands for a language, or a wording, that no rule knows.
struct NoWords;

impl LanguageRules for NoWords {
    fn read(&self, _: &Evidence, _: &[OwnObject]) -> TextFacts {
        TextFacts::default()
    }
}

/// A mailbox that was read back for a year. `web-1` is a server of the user.
pub struct Mailbox {
    triage: Triage,
    history: Arc<Remembered>,
    pub book: Arc<Book>,
}

impl Mailbox {
    pub fn new(has_words: bool) -> Self {
        let history = Arc::new(Remembered::new(Some(hour(-365 * 24))));
        let book = Arc::new(Book::default());
        let web_1 = OwnObject {
            kind: ObjectKind::Host,
            value: "web-1".into(),
        };
        book.save_own_object(&web_1).expect("saved");
        let words: Arc<dyn LanguageRules> = if has_words {
            Arc::new(WordRules::new())
        } else {
            Arc::new(NoWords)
        };
        let senders = Arc::new(SenderCheck::new(book.clone()));
        Self {
            triage: Triage::new(words, senders, history.clone(), book.clone()),
            history,
            book,
        }
    }

    /// The whole way of a message, in the order the program follows.
    pub fn deliver(&self, letter: &Letter) -> Placement {
        let evidence = evidence(letter);
        let facts = self.triage.read(&evidence).expect("facts");
        let placement = self.triage.place(&evidence, &facts).expect("a place");
        let seen = self.triage.observation(&evidence, &facts);
        self.history.record(&seen).expect("recorded");
        if let Party::Organisation(id) = &seen.party
            && (seen.is_infrastructure && seen.names_mine
                || self.history.infrastructure(&seen.party) >= Observation::MARKING)
        {
            self.remember_provider(id.as_str());
        }
        self.book
            .apply(&evidence.key, letter.at, &placement.case)
            .expect("applied");
        placement
    }

    /// Infrastructure mail makes an organisation one that matters;
    /// the real store does the same.
    fn remember_provider(&self, domain: &str) {
        if self.book.organisation(domain).expect("asked").is_none() {
            let organisation = Organisation {
                id: letter_attention::OrganisationId::new(domain),
                name: domain.into(),
                domains: vec![domain.into()],
                is_important: false,
                may_wake: false,
                sends_infrastructure: true,
                panel: None,
                answer_way: AnswerWay::Unknown,
            };
            self.book.save_organisation(&organisation).expect("saved");
        }
    }

    /// Whether a mail with this text came before.
    pub fn has_seen(&self, text: &TextKey, before: DateTime<Utc>) -> bool {
        self.history.text(text, before).expect("asked").is_some()
    }

    pub fn wrote_to(&self, address: &str, at: DateTime<Utc>) -> Letter {
        let mut letter = Letter::new(ME, at, "Hello", "Hello, this is Alex.");
        letter.content.to = vec![Address::new("", address)];
        letter.is_outgoing = true;
        self.deliver(&letter);
        letter
    }

    pub fn decide(&self, at: DateTime<Utc>, act: Act, target: Target) {
        let by = DecidedBy::You;
        let decision = NewDecision { by, act, target };
        self.book.decide(at, &decision).expect("decided");
    }

    pub fn decide_text(&self, letter: &Letter, act: Act) {
        let facts = self.triage.read(&evidence(letter)).expect("facts");
        let keys = facts.prints.into_iter().map(|print| print.key).collect();
        self.decide(letter.at, act, Target::Text(keys));
    }

    pub fn case_of(&self, letter: &Letter) -> Case {
        let case = self.book.case_of(&key(letter)).expect("asked");
        case.expect("the mail is in a case")
    }

    pub fn open_cases(&self) -> Vec<Case> {
        let end = DateTime::<Utc>::MAX_UTC;
        self.book.cases(CaseState::NeedsMe, end).expect("asked")
    }

    pub fn put(&self, letter: &Letter, state: CaseState, at: DateTime<Utc>) {
        let case = self.case_of(letter).id;
        let by = ClosedBy::You;
        self.book.set_state(case, state, by, at).expect("changed");
    }

    /// The user is done with it, if it is a case at all.
    pub fn settle(&self, letter: &Letter) {
        if self.book.case_of(&key(letter)).expect("asked").is_some() {
            self.put(letter, CaseState::Done, letter.at + TimeDelta::hours(1));
        }
    }
}

fn key(letter: &Letter) -> MessageKey {
    MessageKey::of(AccountId::from_address(ME), &letter.content)
}

fn evidence(letter: &Letter) -> Evidence {
    let answered = letter.thread.iter().rev().find(|other| other.is_outgoing);
    Evidence {
        key: key(letter),
        content: letter.content.clone(),
        arrival: Arrival {
            at: Some(letter.at),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        found_in: if letter.is_outgoing {
            FoundIn::Sent
        } else if letter.is_in_spam_folder {
            FoundIn::Spam
        } else {
            FoundIn::Inbox
        },
        is_outgoing: letter.is_outgoing,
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
        thread: Thread {
            answers: answered.map(|sent| SentMail {
                key: key(sent),
                sent_at: sent.at,
            }),
            members: letter.thread.iter().map(key).collect(),
        },
        signatures: None,
        spam: SpamOpinion {
            is_spam: letter.is_spam,
            words: vec!["attack".into()],
            is_like_marked: false,
        },
    }
}
