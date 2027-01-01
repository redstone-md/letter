//! Letter without screen, servers and files, with a gate.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    Act, Approvals, DecidedBy, DecisionId, Evidence, Example, Facts, FoundIn, GateAnswer, History,
    LanguageRules, Ledger, NewApproval, NewDecision, ObjectKind, OwnObject, Party, Place,
    Placement, Proven, QuietPreview, QuietProposal, Receiver, SecondOpinion, SenderCheck,
    SpamOpinion, Target, TextFacts, Thread, Triage, WordRules,
};
use letter_core::{
    AccountId, Address, AddressPattern, Alternative, AlternativeKind, Arrival, ArrivalSource, Hop,
    MessageContent, MessageKey, TraceLine,
};

use crate::{approvals::Texts, history::Remembered, ledger::Book, notices::end};

pub const ME: &str = "ops@me.example";
pub const HOST: &str = "support@hostnord.example";
const BORDER: &str = "mx.me.example";

/// Hours after the first morning of the invented year.
pub fn hour(hours: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-01-04T08:00:00Z".parse().expect("a date");
    start + TimeDelta::hours(hours)
}

/// One mail as it lies in the mailbox, signed by the domain of its sender.
#[derive(Clone)]
pub struct Mail {
    pub content: MessageContent,
    pub at: DateTime<Utc>,
}

impl Mail {
    pub fn new(at: i64, subject: &str, alternatives: Vec<Alternative>) -> Self {
        Self::from(HOST, at, subject, alternatives)
    }

    pub fn from(from: &str, at: i64, subject: &str, alternatives: Vec<Alternative>) -> Self {
        let domain = from.rsplit('@').next().unwrap_or_default();
        let results =
            format!("{BORDER}; dkim=pass header.d={domain}; spf=pass smtp.mailfrom={from}");
        let at = hour(at);
        Self {
            content: MessageContent {
                message_id: Some(format!("{}@{domain}", at.timestamp())),
                from: vec![Address::new("", from)],
                to: vec![Address::new("Alex Novak", ME)],
                subject: subject.into(),
                written_at: Some(at),
                trace: vec![
                    TraceLine::Received(Hop {
                        by: Some(BORDER.into()),
                        from: Some(format!("out.{domain}")),
                        address: "198.51.100.9".parse().ok(),
                        at: Some(at),
                    }),
                    TraceLine::Results(results),
                ],
                alternatives,
                ..MessageContent::default()
            },
            at,
        }
    }

    pub fn plain(at: i64, subject: &str, text: &str) -> Self {
        Self::new(at, subject, vec![plain(text)])
    }

    pub fn newsletter(mut self) -> Self {
        self.content.bulk.list_id = Some("design.weekly.example".into());
        self.content.bulk.unsubscribe = Some("<https://weekly.example/out>".into());
        self
    }

    pub fn unproven(mut self) -> Self {
        self.content.trace.truncate(1);
        let nothing = format!("{BORDER}; dkim=none; spf=none smtp.mailfrom=x.example");
        self.content.trace.push(TraceLine::Results(nothing));
        self
    }

    pub fn key(&self) -> MessageKey {
        MessageKey::of(AccountId::from_address(ME), &self.content)
    }
}

pub fn plain(text: &str) -> Alternative {
    Alternative::whole(AlternativeKind::Plain, text)
}

/// Stands for a language, or a wording, that no rule knows.
struct NoWords;

impl LanguageRules for NoWords {
    fn read(&self, _: &Evidence, _: &[OwnObject]) -> TextFacts {
        TextFacts::default()
    }
}

pub struct Mailbox {
    triage: Triage,
    pub history: Arc<Remembered>,
    pub book: Arc<Book>,
    pub texts: Arc<Texts>,
}

impl Mailbox {
    pub fn new() -> Self {
        Self::with(Arc::new(WordRules::new()))
    }

    /// Here only the gate can keep a mail in sight.
    pub fn deaf() -> Self {
        Self::with(Arc::new(NoWords))
    }

    fn with(words: Arc<dyn LanguageRules>) -> Self {
        let history = Arc::new(Remembered::new(Some(hour(-365 * 24))));
        let book = Arc::new(Book::default());
        let server = OwnObject {
            kind: ObjectKind::Host,
            value: "backupbox".into(),
        };
        book.save_own_object(&server).expect("saved");
        let texts = Arc::new(Texts::new(book.clone()));
        let senders = Arc::new(SenderCheck::new(book.clone()));
        let triage = Triage::new(words, senders, history.clone(), book.clone())
            .with_approvals(texts.clone());
        Self {
            triage,
            history,
            book,
            texts,
        }
    }

    pub fn with_reader(mut self, reader: impl SecondOpinion + 'static) -> Self {
        self.triage = self.triage.with_second_opinion(Arc::new(reader));
        self
    }

    pub fn facts(&self, mail: &Mail) -> Facts {
        self.triage.read(&evidence(mail)).expect("facts")
    }

    pub fn deliver(&self, mail: &Mail) -> Placement {
        self.deliver_as(mail, |_| {})
    }

    /// The whole way of a message, with facts that the test world cannot give.
    pub fn deliver_as(&self, mail: &Mail, change: impl Fn(&mut Facts)) -> Placement {
        let evidence = evidence(mail);
        let mut facts = self.facts(mail);
        change(&mut facts);
        let placement = self.triage.place(&evidence, &facts).expect("a place");
        let seen = self.triage.observation(&evidence, &facts);
        self.history.record(&seen).expect("recorded");
        self.book
            .apply(&evidence.key, mail.at, &placement.case)
            .expect("applied");
        placement
    }

    pub fn example(&self, mail: &Mail) -> Example {
        Example {
            evidence: evidence(mail),
            facts: self.facts(mail),
        }
    }

    pub fn propose(&self, examples: &[Example]) -> QuietProposal {
        let preview = QuietPreview::new(self.texts.clone());
        let party = examples.first().map(|it| it.facts.sender.party.clone());
        let party = party.unwrap_or_else(|| Party::Person("nobody@example.net".into()));
        preview.propose(&party, examples).expect("a proposal")
    }

    /// The user ticks every text of the preview. The end of an attack is among
    /// the mail, because its beginning cannot be quiet without one.
    pub fn approve(&self, act: Act, examples: &[Mail]) -> DecisionId {
        let end = end(-24 * 9);
        let mails = examples.iter().chain([&end]);
        let examples: Vec<_> = mails.map(|it| self.example(it)).collect();
        let proposal = self.propose(&examples);
        self.accept(act, proposal, None)
    }

    pub fn accept(
        &self,
        act: Act,
        proposal: QuietProposal,
        trial_until: Option<DateTime<Utc>>,
    ) -> DecisionId {
        let approval = NewApproval {
            by: DecidedBy::You,
            act,
            party: proposal.party,
            texts: proposal.texts.into_iter().map(|it| it.text).collect(),
            trial_until,
        };
        self.texts.approve(hour(0), &approval).expect("approved")
    }

    pub fn decide(&self, at: i64, act: Act, target: Target) {
        let by = DecidedBy::You;
        let decision = NewDecision { by, act, target };
        self.book.decide(hour(at), &decision).expect("decided");
    }
}

pub fn evidence(mail: &Mail) -> Evidence {
    Evidence {
        key: mail.key(),
        content: mail.content.clone(),
        arrival: Arrival {
            at: Some(mail.at),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        found_in: FoundIn::Inbox,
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

#[track_caller]
pub fn assert_quiet(placement: &Placement, about: &str) {
    assert_eq!(placement.place, Place::Quiet, "{about}: {placement:#?}");
    assert!(placement.alert.is_none(), "{about}");
}

/// In sight, and the gate says what was not proven.
#[track_caller]
pub fn assert_refused(placement: &Placement, why: Proven, about: &str) {
    let is_in_sight = matches!(placement.place, Place::NeedsMe | Place::Unclear);
    assert!(is_in_sight, "{about}: {placement:#?}");
    assert_eq!(placement.gate, Some(GateAnswer::Refused(why)), "{about}");
}
