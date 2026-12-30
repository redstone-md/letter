use std::{collections::HashMap, sync::Arc, sync::Mutex};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Act, AnswerWay, AutomaticAnswer, Case, CaseState, ClosedBy, Deadline, DeadlineBasis, DecidedBy,
    Evidence, Facts, Finding, History, Language, LanguageRules, Ledger, Loss, NewDecision,
    ObjectKind, Organisation, OrganisationId, OwnObject, Party, Placement, PortError, Proof, Quote,
    Reason, ReasonValue, Relation, Rule, SecondOpinion, SenderFacts, SenderRules, Standing, Target,
    TextFacts, TextKey, Triage, What,
};
use letter_core::{SectionKind, SourceRange, TextPart};

use crate::{
    history::Remembered,
    ledger::Book,
    mail::{HOST, Mail, hour},
};

pub const KNOWN: Relation = Relation::KnownOrganisation;
pub const FRIEND: Relation = Relation::KnownPerson { times_written: 14 };

/// What the invented senders write, and what it means. Spans are counted from
/// `at`, the moment of writing.
fn meaning(phrase: &str, at: DateTime<Utc>, source: SourceRange) -> What {
    let due = |hours| {
        What::Deadline(Deadline {
            at: Some(at + TimeDelta::hours(hours)),
            other_reading: None,
            basis: match hours {
                0 => DeadlineBasis::AtOnce,
                24 => DeadlineBasis::Within {
                    minutes: 24 * 60,
                    from: at,
                    arrived: None,
                },
                _ => DeadlineBasis::By,
            },
            is_uncertain: false,
            quote: Quote {
                text: phrase.to_owned(),
                source,
            },
        })
    };
    match phrase {
        "within 24 hours" | "до завтра" => due(24),
        "by 15 January" => due(260),
        "immediately" => due(0),
        "suspended" | "locked" | "заблокирован" => What::Loss(Loss::Suspended),
        "expires" => What::Loss(Loss::Expires),
        "be closed" => What::Loss(Loss::Closed),
        "has been closed" | "closed:" => What::Ended { is_fact: true },
        "send us" => What::Demand,
        "your server" => What::ExistingService,
        "in our panel" => What::AnswerWay(AnswerWay::Panel),
        "?" => What::Question,
        number if number.starts_with("NN-") => What::CaseNumber(number.to_owned()),
        _ => What::Names(web_1()),
    }
}

const PHRASES: [&str; 19] = [
    "within 24 hours",
    "до завтра",
    "by 15 January",
    "immediately",
    "suspended",
    "locked",
    "заблокирован",
    "expires",
    "be closed",
    "has been closed",
    "closed:",
    "send us",
    "your server",
    "in our panel",
    "?",
    "NN-417",
    "NN-500",
    "NN-501",
    "web-1",
];

pub fn web_1() -> OwnObject {
    OwnObject {
        kind: ObjectKind::Host,
        value: "web-1".into(),
    }
}

/// Stands for the language rules: it knows a few phrases and nothing else.
#[derive(Default)]
pub struct Words {
    pub is_deaf: Mutex<bool>,
}

impl LanguageRules for Words {
    fn read(&self, evidence: &Evidence, _: &[OwnObject]) -> TextFacts {
        if *self.is_deaf.lock().expect("words") {
            return TextFacts::default();
        }
        let content = &evidence.content;
        let arrived = evidence.seen_from();
        let written = content.written_at.unwrap_or(arrived).min(arrived);
        let mut findings = Vec::new();
        let subject = (
            TextPart::Subject,
            content.subject.as_str(),
            0,
            SectionKind::Newest,
        );
        let mut pieces = vec![subject];
        for part in &content.alternatives {
            for kind in [
                SectionKind::Newest,
                SectionKind::Quoted,
                SectionKind::Evidence,
            ] {
                let found = part.pieces(kind);
                pieces.extend(found.map(|(start, text)| (part.kind.into(), text, start, kind)));
            }
        }
        for (part, text, offset, section) in pieces {
            for phrase in PHRASES {
                for (start, _) in text.match_indices(phrase) {
                    let source = SourceRange {
                        part,
                        start: offset + start,
                        end: offset + start + phrase.len(),
                    };
                    findings.push(Finding {
                        what: meaning(phrase, written, source),
                        source,
                        section,
                        counts: section == SectionKind::Newest,
                    });
                }
            }
        }
        let text = content.alternatives.first().map_or("", |part| &part.text);
        let is_foreign = ["Ihr", "Państwa", "szerver"]
            .iter()
            .any(|it| text.contains(it));
        TextFacts {
            language: (!is_foreign).then_some(Language::English),
            nearly: is_foreign.then_some(Language::German),
            is_foreign: false,
            findings,
            automatic: match content.auto_submitted.as_deref() {
                Some("auto-replied") if text.contains("away") => Some(AutomaticAnswer::Absence),
                Some("auto-replied") => Some(AutomaticAnswer::Receipt),
                Some(_) => Some(AutomaticAnswer::Other),
                None => None,
            },
        }
    }
}

/// Stands for the sender check: the test says who is who.
#[derive(Default)]
pub struct Senders(Mutex<HashMap<String, (Standing, Relation)>>);

impl SenderRules for Senders {
    fn check(&self, evidence: &Evidence, _: &dyn History) -> Result<SenderFacts, PortError> {
        let from = evidence.content.sender();
        let known = self.0.lock().expect("senders");
        let (standing, relation) = known
            .get(&from.email)
            .copied()
            .unwrap_or((Standing::Proven, Relation::New));
        let domain = from.email.rsplit('@').next().unwrap_or_default();
        Ok(SenderFacts {
            party: if domain == "freemail.example" {
                Party::Person(from.email.clone())
            } else {
                Party::Organisation(OrganisationId::new(domain))
            },
            name: from.name,
            address: from.email,
            standing,
            proof: Proof::ServerResults,
            relation,
            is_forwarded_by_me: false,
            answers_go_elsewhere: false,
        })
    }
}

/// Letter without screen and servers. Host Nord is known, proven and sends
/// infrastructure mail; `web-1` is a server of the user.
pub struct World {
    pub book: Arc<Book>,
    pub history: Arc<Remembered>,
    pub words: Arc<Words>,
    pub senders: Arc<Senders>,
    triage: Triage,
}

impl World {
    pub fn new() -> Self {
        let book = Arc::new(Book::default());
        let history = Arc::new(Remembered::new(Some(hour(-24 * 400))));
        let words = Arc::new(Words::default());
        let senders = Arc::new(Senders::default());
        let world = Self {
            triage: Triage::new(
                words.clone(),
                senders.clone(),
                history.clone(),
                book.clone(),
            ),
            book,
            history,
            words,
            senders,
        };
        world.knows(HOST, Standing::Proven, KNOWN);
        world.add_provider("host-nord.example");
        world.book.save_own_object(&web_1()).expect("saved");
        world
    }

    pub fn with_reader(mut self, reader: impl SecondOpinion + 'static) -> Self {
        self.triage = self.triage.with_second_opinion(Arc::new(reader));
        self
    }

    pub fn knows(&self, address: &str, standing: Standing, relation: Relation) {
        let mut known = self.senders.0.lock().expect("senders");
        known.insert(address.to_owned(), (standing, relation));
    }

    pub fn add_provider(&self, domain: &str) {
        let organisation = Organisation {
            id: OrganisationId::new(domain),
            name: domain.to_owned(),
            domains: vec![domain.to_owned()],
            is_important: false,
            may_wake: false,
            sends_infrastructure: true,
            panel: None,
            answer_way: AnswerWay::Unknown,
        };
        self.book.save_organisation(&organisation).expect("saved");
    }

    pub fn facts(&self, mail: &Mail) -> Facts {
        self.triage.read(&mail.evidence()).expect("facts")
    }

    /// The whole way of a message, in the order the program follows.
    pub fn deliver(&self, mail: &Mail) -> Placement {
        let evidence = mail.evidence();
        let facts = self.triage.read(&evidence).expect("facts");
        let placement = self.triage.place(&evidence, &facts).expect("a place");
        let observation = self.triage.observation(&evidence, &facts);
        self.history.record(&observation).expect("recorded");
        self.book
            .apply(&evidence.key, mail.at, &placement.case)
            .expect("applied");
        assert!(mail.is_outgoing || !placement.reasons.is_empty());
        placement
    }

    pub fn decide(&self, at: DateTime<Utc>, act: Act, target: Target) {
        let by = DecidedBy::You;
        let decision = NewDecision { by, act, target };
        self.book.decide(at, &decision).expect("decided");
    }

    pub fn text(&self, mail: &Mail) -> Target {
        Target::Text(self.keys(mail))
    }

    pub fn keys(&self, mail: &Mail) -> Vec<TextKey> {
        let prints = self.facts(mail).prints;
        prints.into_iter().map(|print| print.key).collect()
    }

    pub fn case_of(&self, mail: &Mail) -> Case {
        let case = self.book.case_of(&mail.key()).expect("asked");
        case.expect("the mail is in a case")
    }

    pub fn put(&self, mail: &Mail, state: CaseState, at: DateTime<Utc>) {
        let case = self.case_of(mail).id;
        let by = ClosedBy::You;
        self.book.set_state(case, state, by, at).expect("changed");
    }
}

pub fn says(reasons: &[Reason], rule: Rule, value: &ReasonValue) -> bool {
    reasons
        .iter()
        .any(|reason| reason.rule == rule && reason.value == *value)
}

pub fn raises(placement: &Placement, rule: Rule) -> bool {
    placement.reasons.iter().any(|reason| reason.rule == rule)
}
