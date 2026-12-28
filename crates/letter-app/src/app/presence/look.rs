//! What is known at one moment, read from the stores.

use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Alert, AlertBook, AlertCause, AlertSort, Case, CaseId, CaseState, KeptCopies, Ledger,
    MessageKey, OrganisationId, Party, Place, SignalLog, one_time_code,
};
use letter_mail::MailStore;
use letter_settings::NotificationSettings;
use letter_work::WorkStore;

use super::{
    clock::DayClock,
    plan::{Counts, NotRead},
};
use crate::app::triage::{Fault, local_zone};

/// A code is worth nothing after that.
const CODE_LIFE: TimeDelta = TimeDelta::minutes(30);
/// Mail that its server deletes within this time belongs in the digest.
const VANISHING: TimeDelta = TimeDelta::days(2);

/// What only the window knows.
#[derive(Debug, Clone, Default)]
pub(super) struct Glance {
    pub now: DateTime<Utc>,
    pub settings: NotificationSettings,
    /// `None` while the board was not read yet.
    pub counts: Option<Counts>,
    pub not_read: Vec<NotRead>,
    /// The mail that the user has open for some seconds.
    pub attended: Vec<MessageKey>,
    /// Letter was started or the computer woke up at this moment.
    pub resumed_at: DateTime<Utc>,
    /// The mailboxes were not asked since then.
    pub is_waking: bool,
}

/// The mail behind an alert.
#[derive(Debug, Clone)]
pub(super) struct Letter {
    pub who: String,
    pub subject: String,
    pub place: Place,
    pub code: Option<String>,
    pub arrived_at: Option<DateTime<Utc>>,
}

pub(super) struct Look {
    pub glance: Glance,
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
            if let Some(id) = store.ids_of(key)?.first() {
                let message = store.message(*id)?;
                let is_code = alert.request.cause == AlertCause::Code;
                let text = || format!("{}\n{}", message.subject, message.body);
                let letter = Letter {
                    who: message.from.display_name().to_owned(),
                    code: is_code
                        .then(text)
                        .and_then(|text| one_time_code(&text).map(str::to_owned)),
                    arrived_at: message.arrival.at.filter(|_| !message.arrival.is_uncertain),
                    subject: message.subject,
                    place: message.place,
                };
                letters.insert(key.clone(), letter);
            }
        }
        if let Some(counts) = &mut glance.counts {
            let vanishing = work.vanishing_before(now + VANISHING)?;
            counts.vanishing = u64::try_from(vanishing.len()).unwrap_or(u64::MAX);
        }
        let organisations = work.organisations()?.into_iter();
        Ok(Self {
            glance,
            zone: local_zone(),
            due,
            unanswered,
            cases,
            letters,
            may_wake: organisations
                .filter(|it| it.may_wake)
                .map(|it| it.id)
                .collect(),
            signals: work.signals()?,
            recent: Vec::new(),
            last_bundle: None,
        })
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

    /// The user looks at it, so nothing has to be said.
    pub fn is_attended(&self, alert: &Alert) -> bool {
        let case = alert.request.case.and_then(|id| self.case(id));
        let keys = case.map_or(&[][..], |case| &case.messages);
        self.glance
            .attended
            .iter()
            .any(|key| *key == alert.request.message || keys.contains(key))
    }

    /// The true age. Mail that came while the computer slept is read, and its
    /// alert written, only afterwards.
    pub fn since(&self, alert: &Alert) -> DateTime<Utc> {
        let letter = self.letters.get(&alert.request.message);
        let arrived_at = letter.and_then(|letter| letter.arrived_at);
        arrived_at.map_or(alert.requested_at, |at| at.min(alert.requested_at))
    }

    /// Whether it still asks for the user. Mail that is not here counts as
    /// asking, because `mail.db` may be read anew.
    pub fn is_open(&self, alert: &Alert) -> bool {
        if alert.request.cause == AlertCause::Code {
            return self.now() - self.since(alert) < CODE_LIFE;
        }
        if let Some(case) = alert.request.case {
            return self.case(case).is_some();
        }
        self.letters
            .get(&alert.request.message)
            .is_none_or(|letter| matches!(letter.place, Place::NeedsMe | Place::Unclear))
    }

    /// The user may move what Letter collects to the digest; what is lost
    /// within the day still rings.
    pub fn sort_of(&self, alert: &Alert) -> AlertSort {
        let is_lowered = matches!(&alert.request.party, Party::Organisation(id)
            if self.glance.settings.digest_only.contains(id.as_str()));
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
