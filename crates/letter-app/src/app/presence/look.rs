//! What is known at one moment, read from the stores.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Address, Alert, AlertBook, AlertCause, AlertSort, Case, CaseId, CaseState, Ledger, MessageKey,
    OrganisationId, Party, Place, ReasonValue, Rule, read_records,
};
use letter_mail::{MailError, MailStore, MessageId, MessageSummary};
use letter_settings::NotificationSettings;
use letter_work::WorkStore;

use super::{
    clock::DayClock,
    moments::notes,
    plan::{Counts, NotRead},
    vanishing::vanishing,
};
use crate::{
    app::triage::Fault,
    at_hand::{AtHand, FreshCode, sender_domain},
    shared::zone::local_zone,
};

/// For a code that cannot be offered, such as one of two in the same mail.
const CODE_LIFE: TimeDelta = TimeDelta::minutes(15);

/// What only the window knows.
#[derive(Debug, Clone, Default)]
pub(super) struct Glance {
    pub now: DateTime<Utc>,
    pub settings: NotificationSettings,
    /// `None` while the board was not read yet.
    pub counts: Option<Counts>,
    pub not_read: Vec<NotRead>,
    /// The mail that the user has open for some seconds, and since when.
    pub attended: Vec<MessageKey>,
    pub attended_from: DateTime<Utc>,
    /// Letter was started or the computer woke up at this moment.
    pub resumed_at: DateTime<Utc>,
    /// The mailboxes were not asked since then.
    pub is_waking: bool,
}

impl Glance {
    fn count_vanishing(&mut self, count: u64) {
        if let Some(counts) = &mut self.counts {
            counts.vanishing = count;
        }
    }
}

/// The mail behind an alert.
#[derive(Debug, Clone)]
pub(super) struct Letter {
    pub who: String,
    pub subject: String,
    pub place: Place,
    pub code: Option<FreshCode>,
    /// The sentence that a guess rests on.
    pub sentence: Option<String>,
    pub arrived_at: Option<DateTime<Utc>>,
    pub is_read: bool,
}

pub(super) struct Look {
    pub glance: Glance,
    /// Mail that its server will delete soon.
    pub vanishing: u64,
    pub zone: chrono_tz::Tz,
    pub due: Vec<Alert>,
    /// Shown, and not opened yet.
    pub unanswered: Vec<Alert>,
    pub cases: Vec<Case>,
    pub letters: HashMap<MessageKey, Letter>,
    /// Organisations whose losses may ring at night.
    pub may_wake: Vec<OrganisationId>,
    pub signals: HashMap<String, DateTime<Utc>>,
    /// When alerts at once were shown during the last hour, and the last time
    /// that they were too many.
    pub recent: Vec<DateTime<Utc>>,
    pub last_bundle: Option<DateTime<Utc>>,
}

impl Look {
    pub fn take(mut glance: Glance, store: &MailStore, work: &WorkStore) -> Result<Self, Fault> {
        let now = glance.now;
        let (due, unanswered) = (AlertBook::due(work)?, work.unanswered()?);
        let cases = work.cases(CaseState::NeedsMe, now)?;
        let mut letters = HashMap::new();
        for alert in due.iter().chain(&unanswered) {
            let key = &alert.request.message;
            // One mail that cannot be read must not silence all the others; its
            // alert still names the sender.
            let message = open_copy(store, key).unwrap_or_else(|fault| {
                tracing::warn!(%fault, "the mail of an alert cannot be read");
                None
            });
            if let Some(message) = message {
                let code = match alert.request.cause {
                    AlertCause::Code => code_of(store, message.id, message.place),
                    _ => None,
                };
                let letter = Letter {
                    who: match &code {
                        Some(_) => with_domain(&message.from),
                        None => message.from.display_name().to_owned(),
                    },
                    code,
                    sentence: match alert.request.cause {
                        AlertCause::Guess => sentence_of(store, message.id),
                        _ => None,
                    },
                    arrived_at: message.arrival.at.filter(|_| !message.arrival.is_uncertain),
                    is_read: message.state.seen,
                    subject: message.subject,
                    place: message.place,
                };
                letters.insert(key.clone(), letter);
            }
        }
        let vanishing = vanishing(store, work, now)?;
        glance.count_vanishing(vanishing);
        let organisations = work.organisations()?.into_iter();
        Ok(Self {
            glance,
            vanishing,
            zone: local_zone(),
            due,
            unanswered,
            cases,
            letters,
            may_wake: organisations
                .filter(|it| it.may_wake)
                .map(|it| it.id)
                .collect(),
            signals: notes(work, now)?,
            recent: Vec::new(),
            last_bundle: None,
        })
    }

    /// The same stores at another moment.
    pub fn at(mut self, mut glance: Glance) -> Self {
        glance.count_vanishing(self.vanishing);
        self.glance = glance;
        self
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.glance.now
    }

    pub fn clock(&self) -> DayClock<'_> {
        DayClock {
            zone: self.zone,
            settings: &self.glance.settings,
        }
    }

    pub fn case(&self, id: CaseId) -> Option<&Case> {
        self.cases.iter().find(|case| case.id == id)
    }

    /// The user looks at it, so nothing has to be said. What comes into a case
    /// that is open already rings, because the user may be away.
    pub fn is_attended(&self, alert: &Alert) -> bool {
        let Glance {
            attended,
            attended_from,
            ..
        } = &self.glance;
        let case = alert.request.case.and_then(|id| self.case(id));
        let is_older = alert.requested_at <= *attended_from;
        let keys = case.filter(|_| is_older).map(|case| &case.messages);
        attended
            .iter()
            .any(|key| *key == alert.request.message || keys.is_some_and(|keys| keys.contains(key)))
    }

    /// Its mail was deleted elsewhere, or `mail.db` is being read anew.
    pub fn is_gone(&self, alert: &Alert) -> bool {
        alert.request.case.is_none() && !self.letters.contains_key(&alert.request.message)
    }

    /// The true age. Mail that came while the computer slept is read, and its
    /// alert written, only afterwards.
    pub fn since(&self, alert: &Alert) -> DateTime<Utc> {
        let letter = self.letters.get(&alert.request.message);
        let arrived_at = letter.and_then(|letter| letter.arrived_at);
        arrived_at.map_or(alert.requested_at, |at| at.min(alert.requested_at))
    }

    /// When the code of an alert is over.
    pub fn code_until(&self, alert: &Alert) -> DateTime<Utc> {
        let letter = self.letters.get(&alert.request.message);
        let code = letter.and_then(|letter| letter.code.as_ref());
        code.map_or_else(|| self.since(alert) + CODE_LIFE, |code| code.until)
    }

    /// Whether it still asks for the user. Mail that is not here counts as
    /// asking, because `mail.db` may be read anew.
    pub fn is_open(&self, alert: &Alert) -> bool {
        if alert.request.cause == AlertCause::Code {
            return self.now() < self.code_until(alert);
        }
        if let Some(case) = alert.request.case {
            return self.case(case).is_some();
        }
        self.letters
            .get(&alert.request.message)
            .is_none_or(|letter| asks(letter.place))
    }

    /// The user may move what Letter collects to the digest; what is lost
    /// within the day still rings.
    pub fn sort_of(&self, alert: &Alert) -> AlertSort {
        let settings = &self.glance.settings;
        let is_lowered = (alert.request.cause == AlertCause::Guess && !settings.tells_guesses)
            || matches!(&alert.request.party, Party::Organisation(id)
                if settings.digest_only.contains(id.as_str()));
        match alert.request.sort {
            AlertSort::Collected if is_lowered => AlertSort::Digest,
            sort => sort,
        }
    }

    /// Until when the user does not want to hear of it.
    pub fn snoozed_until(&self, subject: &str) -> Option<DateTime<Utc>> {
        self.signals.get(&snooze(subject)).copied()
    }
}

/// Of several copies, one that still asks for the user.
fn open_copy(store: &MailStore, key: &MessageKey) -> Result<Option<MessageSummary>, MailError> {
    let copies = store.copies_of(key)?.into_iter();
    Ok(copies.min_by_key(|copy| (!asks(copy.place), copy.id)))
}

/// Only that of a proven sender: nobody shall be led to type in another one.
fn code_of(store: &MailStore, id: MessageId, place: Place) -> Option<FreshCode> {
    let read = || {
        let Some(facts) = read_records(&store.facts(id)?).facts else {
            return Ok(None);
        };
        AtHand::read(store, id, place, &facts)
    };
    let read: Result<_, MailError> = read();
    let offer = read
        .inspect_err(|error| tracing::warn!(%error, "the text of a code cannot be read"))
        .ok()?;
    match offer? {
        AtHand::Code(code) => Some(code),
        AtHand::Confirm(_) => None,
    }
}

/// "Example Bank, evil.test": the name is whatever the sender likes.
fn with_domain(from: &Address) -> String {
    if from.name.is_empty() {
        return from.email.clone();
    }
    format!("{}, {}", from.name, sender_domain(&from.email))
}

/// What the small reader stopped at.
fn sentence_of(store: &MailStore, id: MessageId) -> Option<String> {
    let mut facts = store
        .facts_of(&[id])
        .inspect_err(|error| tracing::warn!(%error, "the reasons of a guess cannot be read"))
        .ok()?;
    let reasons = read_records(&facts.remove(&id)?).reasons;
    reasons.into_iter().find_map(|reason| match reason.value {
        ReasonValue::Quote(words) if reason.rule == Rule::SecondOpinion => Some(words),
        _ => None,
    })
}

fn asks(place: Place) -> bool {
    matches!(place, Place::NeedsMe | Place::Unclear)
}

/// The note of "In 1 hour" for a case or an alert.
pub(super) fn snooze(subject: &str) -> String {
    format!("snooze/{subject}")
}

pub(super) fn case_tag(id: CaseId) -> String {
    format!("case/{}", id.0)
}

pub(super) fn alert_tag(alert: &Alert) -> String {
    match alert.request.case {
        Some(id) => case_tag(id),
        None => format!("alert/{}", alert.id.0),
    }
}
