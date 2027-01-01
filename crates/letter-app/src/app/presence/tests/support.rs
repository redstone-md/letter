//! A computer with its files, and what it tells at a given moment.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{
    AccountId, AlertBook as _, AlertCause, AlertRequest, AlertSort, AnswerWay, CaseChange,
    CaseDraft, CaseId, Deadline, DeadlineBasis, Ledger as _, MessageKey, Organisation,
    OrganisationId, Party, Place, Quote, Reason, ReasonValue, Rule,
};
use letter_core::{SourceRange, TextPart};
use letter_mail::MailStore;
use letter_work::WorkStore;
use tempfile::TempDir;

use crate::app::presence::{
    look::{Glance, Letter, Look},
    plan::{Counts, Pace, Plan, Signal},
};

pub struct Computer {
    folder: TempDir,
    mail: MailStore,
    pub work: WorkStore,
    pub glance: Glance,
    pub letters: HashMap<MessageKey, Letter>,
    recent: Vec<DateTime<Utc>>,
    last_bundle: Option<DateTime<Utc>>,
}

/// "2 09:30" is half past nine on Monday, 2 November 2026.
pub fn at(moment: &str) -> DateTime<Utc> {
    let (day, time) = moment.split_once(' ').expect("a day and a time");
    format!("2026-11-{day:0>2}T{time}:00Z")
        .parse()
        .expect("a date")
}

pub fn key(number: u32) -> MessageKey {
    MessageKey::parse(&format!("id:{number:032x}|ops@example.com")).expect("a key")
}

fn quote(text: &str) -> Quote {
    Quote {
        text: text.into(),
        source: SourceRange {
            part: TextPart::Plain,
            start: 0,
            end: text.len(),
        },
    }
}

pub fn due(at: DateTime<Utc>, basis: DeadlineBasis) -> Option<Deadline> {
    Some(Deadline {
        at: Some(at),
        other_reading: None,
        basis,
        is_uncertain: false,
        quote: quote("within 24 hours"),
    })
}

/// A complaint that threatens a loss.
pub fn ticket(due: Option<Deadline>) -> CaseDraft {
    CaseDraft {
        party: Party::Organisation(OrganisationId::new("host.example")),
        who: "Host Nord".into(),
        title: "Copyright complaint, web-1".into(),
        account: AccountId::from_address("ops@example.com"),
        due,
        has_countdown: true,
        consequence: Some(quote("the IP may be locked")),
        answer_way: AnswerWay::Panel,
        case_number: None,
        matter: None,
        objects: Vec::new(),
        reasons: vec![Reason {
            rule: Rule::Loss,
            value: ReasonValue::Quote("the IP may be locked".into()),
            source: None,
        }],
        invitation: None,
    }
}

impl Computer {
    /// Switched on since the day before.
    pub fn new() -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        Self {
            mail: MailStore::open(&folder.path().join("mail.db")).expect("mail.db"),
            work: open(&folder),
            folder,
            glance: Glance {
                counts: Some(Counts::default()),
                resumed_at: at("1 09:00"),
                ..Glance::default()
            },
            letters: HashMap::new(),
            recent: Vec::new(),
            last_bundle: None,
        }
    }

    /// The process is gone, the files are what they were.
    pub fn restart(&mut self, now: DateTime<Utc>) {
        self.work = open(&self.folder);
        self.glance.resumed_at = now;
        self.recent.clear();
    }

    pub fn open_case(&self, number: u32, now: DateTime<Utc>, draft: CaseDraft) -> CaseId {
        let change = CaseChange::Open(Box::new(draft));
        let case = self.work.apply(&key(number), now, &change);
        case.expect("written").expect("a case")
    }

    pub fn request(&self, number: u32, now: DateTime<Utc>, sort: AlertSort, case: Option<CaseId>) {
        self.request_for(AlertCause::Case, number, now, sort, case);
    }

    /// The small reader noticed a mail that nobody else did.
    pub fn guess(&self, number: u32, now: DateTime<Utc>) {
        self.request_for(AlertCause::Guess, number, now, AlertSort::Collected, None);
    }

    pub fn request_for(
        &self,
        cause: AlertCause,
        number: u32,
        now: DateTime<Utc>,
        sort: AlertSort,
        case: Option<CaseId>,
    ) {
        let request = AlertRequest {
            sort,
            cause,
            message: key(number),
            case,
            party: Party::Organisation(OrganisationId::new("host.example")),
            mark: format!("mark {number}"),
            text: None,
            is_unconfirmed: false,
            is_from_stranger: false,
        };
        self.work.request(now, &request).expect("written");
    }

    /// A further mail of a case.
    pub fn add_to_case(&self, number: u32, case: CaseId) {
        let change = CaseChange::Update {
            case,
            update: Box::default(),
        };
        let joined = self.work.apply(&key(number), at("2 11:00"), &change);
        joined.expect("written");
    }

    /// A complaint that alerts at once.
    pub fn receive(&self, number: u32, now: DateTime<Utc>, due: Option<Deadline>) -> CaseId {
        let case = self.open_case(number, now, ticket(due));
        self.request(number, now, AlertSort::AtOnce, Some(case));
        case
    }

    /// The mail of an alert lies in `mail.db` and came at this moment.
    pub fn deliver(&mut self, number: u32, at: DateTime<Utc>) {
        let letter = Letter {
            who: "Host Nord".into(),
            subject: "Copyright complaint, web-1".into(),
            place: Place::NeedsMe,
            code: None,
            sentence: None,
            arrived_at: Some(at),
            is_read: false,
        };
        self.letters.insert(key(number), letter);
    }

    pub fn allow_waking(&self) {
        let organisation = Organisation {
            id: OrganisationId::new("host.example"),
            name: "Host Nord".into(),
            domains: vec!["host.example".into()],
            is_important: true,
            may_wake: true,
            sends_infrastructure: true,
            panel: None,
            answer_way: AnswerWay::Unknown,
        };
        self.work.save_organisation(&organisation).expect("written");
    }

    pub fn plan(&self, now: DateTime<Utc>) -> Plan {
        let mut glance = self.glance.clone();
        glance.now = now;
        let mut look = Look::take(glance, &self.mail, &self.work).expect("a look");
        look.zone = chrono_tz::UTC;
        look.letters.clone_from(&self.letters);
        look.recent.clone_from(&self.recent);
        look.last_bundle = self.last_bundle;
        look.plan()
    }

    /// Looks and shows everything, as the herald does.
    pub fn tell(&mut self, now: DateTime<Utc>) -> Vec<Signal> {
        let plan = self.plan(now);
        plan.settle(&self.work, now).expect("written");
        for signal in &plan.signals {
            match signal.pace {
                Pace::AtOnce => self.recent.push(now),
                Pace::Bundle => self.last_bundle = Some(now),
                Pace::Usual | Pace::Digest => {}
            }
            signal.marks.write(&self.work, now).expect("written");
        }
        plan.signals
    }
}

fn open(folder: &TempDir) -> WorkStore {
    let path = folder.path();
    WorkStore::open(&path.join("work.db"), &path.join("copies")).expect("work.db")
}
