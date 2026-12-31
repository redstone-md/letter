//! What one look at the stores leads to. Nothing here touches the screen.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{AlertId, Case, CaseId, MessageKey};

use super::{look::Look, telling::FIRST_ALERT};
use crate::at_hand::FreshCode;

/// Where a click leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Case(CaseId),
    Mail(MessageKey),
    Now,
    Accounts,
}

/// One notification of the desktop.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Signal {
    /// Another one with the same tag takes its place.
    pub tag: String,
    pub said: Said,
    pub target: Target,
    pub pace: Pace,
    /// The name of the note that "In 1 hour" makes, where it is offered.
    pub snooze: Option<String>,
    /// A one-time code to copy.
    pub code: Option<FreshCode>,
    /// Written once the desktop has taken it, never before.
    pub marks: Marks,
}

/// How loud it is, and what it counts against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pace {
    /// One of the five alerts at once that an hour may have.
    AtOnce,
    /// Several in one, because there were too many.
    Bundle,
    Usual,
    /// Without a sound.
    Digest,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub alerts: Vec<AlertId>,
    pub notes: Vec<(String, DateTime<Utc>)>,
    pub forgotten: Vec<String>,
}

/// Why a case is spoken of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Occasion {
    News,
    Reminder,
    /// No date is known; the moment is Letter's own choice.
    OwnReminder,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Said {
    Case {
        case: Box<Case>,
        occasion: Occasion,
        /// The true age of what could not be told earlier.
        since: Option<DateTime<Utc>>,
    },
    Mail {
        line: Line,
        since: Option<DateTime<Utc>>,
        count: u32,
    },
    Code {
        who: String,
        /// Until when it can be of use.
        until: DateTime<Utc>,
    },
    Several {
        lines: Vec<Line>,
        since: Option<DateTime<Utc>>,
    },
    NotRead(Vec<NotRead>),
    Digest(Counts),
}

/// A case or a mail among others.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Line {
    pub who: String,
    pub title: String,
    /// What a guess is about, in the words of the mail.
    pub sentence: Option<String>,
    pub account: Option<AccountId>,
    pub case: Option<Box<Case>>,
}

/// An account whose silence means nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NotRead {
    pub account: AccountId,
    pub address: String,
    pub since: Option<DateTime<Utc>>,
    /// Why, as the page of the accounts says it.
    pub reason: String,
    /// Only the user can help, so waiting is no use.
    pub needs_user: bool,
    /// Told on its own, whichever mailbox notices it.
    pub is_disk_full: bool,
}

/// What a digest speaks of.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Counts {
    pub needs_me: u64,
    pub unclear: u64,
    /// Those of them that are only new senders or bulk mail.
    pub newcomers: u64,
    pub later: u64,
    pub not_answered: u64,
    /// Mail that its server will delete soon.
    pub vanishing: u64,
    /// The first lines of Unclear, by name.
    pub named: Vec<Line>,
    /// So many mails of Unclear are not among them.
    pub unnamed: u64,
}

/// How an alert ended without being told, or after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ending {
    Opened,
    Dropped,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Plan {
    pub signals: Vec<Signal>,
    pub ended: Vec<(AlertId, Ending)>,
    /// Written although nothing is shown.
    pub marks: Marks,
    /// Shown alerts that belong to no case and that nobody opened.
    pub unanswered: usize,
    /// An alert was shown at some time, in this run or before.
    pub has_rung: bool,
    /// What a notification on the screen may still speak of.
    pub standing: Standing,
    /// Alerts whose mail is read, here or in another program.
    pub read: HashSet<AlertId>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Standing {
    pub alerts: HashSet<AlertId>,
    pub cases: HashSet<CaseId>,
    pub has_faults: bool,
}

impl Look {
    /// Decides what is told now.
    pub fn plan(&self) -> Plan {
        let mut plan = Plan {
            has_rung: self.signals.contains_key(FIRST_ALERT),
            ..Plan::default()
        };
        self.plan_alerts(&mut plan);
        self.plan_reminders(&mut plan);
        self.plan_faults(&mut plan);
        self.plan_digest(&mut plan);
        plan.join_same();
        plan
    }
}

impl Plan {
    /// Two causes to speak of one case are one notification.
    fn join_same(&mut self) {
        let mut joined: Vec<Signal> = Vec::new();
        for signal in self.signals.drain(..) {
            match joined.iter_mut().find(|it| it.tag == signal.tag) {
                Some(known) => {
                    known.marks.alerts.extend(signal.marks.alerts);
                    known.marks.notes.extend(signal.marks.notes);
                    known.marks.forgotten.extend(signal.marks.forgotten);
                }
                None => joined.push(signal),
            }
        }
        self.signals = joined;
    }
}

impl Standing {
    /// Whether a notification still says something true.
    pub fn holds(&self, target: &Target, alerts: &[AlertId]) -> bool {
        match target {
            Target::Accounts => self.has_faults,
            Target::Case(case) if alerts.is_empty() => self.cases.contains(case),
            // A digest without alerts of its own stays until it is closed.
            Target::Now if alerts.is_empty() => true,
            _ => alerts.iter().any(|alert| self.alerts.contains(alert)),
        }
    }
}
