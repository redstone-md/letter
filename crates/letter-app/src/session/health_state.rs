//! What is known about the mailboxes themselves (section 16).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::PortError;
use letter_mail::{
    AccountState, Failure, FailureKind, FolderHealth, FolderRole, HealthLog, SyncEvent,
};

/// Without any report for so long a mailbox counts as not read, although
/// nothing failed.
const SILENT: TimeDelta = TimeDelta::minutes(15);
/// Mailboxes are looked at every minute while the computer is awake.
const ASLEEP: TimeDelta = TimeDelta::minutes(5);

/// The state of every mailbox. Events change it, and the caretaker's minute
/// lets time change it; nothing is asked again and again.
#[derive(Default)]
pub struct HealthState {
    /// Accounts that are being read right now.
    pub syncing: HashSet<AccountId>,
    mailboxes: HashMap<AccountId, Mailbox>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailbox {
    pub state: AccountState,
    /// Every folder with its own last success, error and next try.
    pub folders: Vec<FolderHealth>,
    /// Messages read and messages the server has, while old mail is read.
    pub progress: Option<(u64, u64)>,
    /// Enough was read for today; old mail goes on then.
    pub paused_until: Option<DateTime<Utc>>,
    /// The last sign of life of the work on it: a report, the start, or the
    /// end of a sleep.
    heard_at: DateTime<Utc>,
    refreshed_at: DateTime<Utc>,
}

/// One line for the state of all mailboxes: "11 of 12 accounts read, oldest
/// 3 min ago".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HealthSummary {
    /// Accounts whose inbox answered lately.
    pub read: usize,
    pub total: usize,
    /// The least recent success among them.
    pub oldest: Option<DateTime<Utc>>,
    /// Every account that is not read, with a line of its own on Now.
    pub not_read: Vec<AccountId>,
    /// All of them fail for this one reason, which is one line instead.
    pub common_reason: Option<FailureKind>,
}

impl Mailbox {
    fn new(folders: Vec<FolderHealth>, now: DateTime<Utc>) -> Self {
        Self {
            state: AccountState::of(&folders, None, now),
            folders,
            progress: None,
            paused_until: None,
            heard_at: now,
            refreshed_at: now,
        }
    }

    fn folder(&self, role: FolderRole) -> Option<&FolderHealth> {
        self.folders.iter().find(|folder| folder.role == role)
    }

    /// The last complete answer of the inbox.
    pub fn last_read(&self) -> Option<DateTime<Utc>> {
        self.folder(FolderRole::Inbox)?.last_ok
    }

    pub fn spam_last_read(&self) -> Option<DateTime<Utc>> {
        self.folder(FolderRole::Spam)?.last_ok
    }

    /// Why the inbox is not read.
    pub fn failure(&self) -> Option<&Failure> {
        self.folder(FolderRole::Inbox)?.failure.as_ref()
    }

    /// Folders that the server does not open, by their names there.
    pub fn refused_folders(&self) -> impl Iterator<Item = &str> {
        let is_refused = |failure: &Failure| failure.kind == FailureKind::FolderRefused;
        self.folders
            .iter()
            .filter(move |folder| folder.failure.as_ref().is_some_and(is_refused))
            .map(|folder| folder.remote_name.as_str())
    }

    /// False when silence from this mailbox means nothing.
    pub fn is_read(&self) -> bool {
        !matches!(self.state, AccountState::NotRead { .. })
    }

    /// True when people would see a difference.
    fn refresh(&mut self, now: DateTime<Utc>) -> bool {
        if self.paused_until.is_some_and(|until| until <= now) {
            self.paused_until = None;
        }
        let is_awake = (now - self.refreshed_at).abs() < ASLEEP;
        if !is_awake || self.heard_at > now {
            self.heard_at = now;
        }
        self.refreshed_at = now;
        let mut state = AccountState::of(&self.folders, self.progress, now);
        if matches!(state, AccountState::CatchingUp { .. }) && now - self.heard_at >= SILENT {
            // Whatever hangs did not even fail, and says nothing about itself.
            state = AccountState::NotRead {
                since: self.last_read(),
                reason: FailureKind::Timeout,
            };
        }
        std::mem::replace(&mut self.state, state) != self.state
    }
}

impl HealthState {
    /// Reads what was stored about an account, before its first connection.
    pub(crate) fn load(
        &mut self,
        accounts: &[Account],
        log: &dyn HealthLog,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        for account in accounts {
            let folders = log.folders(&account.id)?;
            self.mailboxes
                .insert(account.id.clone(), Mailbox::new(folders, now));
        }
        Ok(())
    }

    pub(super) fn remove(&mut self, account: &AccountId) {
        self.syncing.remove(account);
        self.mailboxes.remove(account);
    }

    pub fn mailbox(&self, account: &AccountId) -> Option<&Mailbox> {
        self.mailboxes.get(account)
    }

    pub fn is_read(&self, account: &AccountId) -> bool {
        self.mailbox(account).is_none_or(Mailbox::is_read)
    }

    /// Whether an empty list means that nothing came.
    pub fn is_everything_read(&self) -> bool {
        self.mailboxes
            .values()
            .all(|mailbox| mailbox.is_read() && mailbox.last_read().is_some())
    }

    pub fn summary(&self) -> HealthSummary {
        let mut summary = HealthSummary {
            total: self.mailboxes.len(),
            ..HealthSummary::default()
        };
        let mut reasons = HashSet::new();
        for (account, mailbox) in &self.mailboxes {
            if let AccountState::NotRead { reason, .. } = mailbox.state {
                summary.not_read.push(account.clone());
                reasons.insert(reason);
                continue;
            }
            if matches!(mailbox.state, AccountState::Current) {
                summary.read += 1;
            }
            summary.oldest = [summary.oldest, mailbox.last_read()]
                .into_iter()
                .flatten()
                .min();
        }
        summary.not_read.sort();
        if summary.total > 1 && summary.not_read.len() == summary.total && reasons.len() == 1 {
            summary.common_reason = reasons.into_iter().next();
        }
        summary
    }

    /// Takes in what synchronisation tells. True when the screen has to follow.
    pub(crate) fn hear(&mut self, event: &SyncEvent, now: DateTime<Utc>) -> bool {
        match event {
            SyncEvent::Started(account) => self.syncing.insert(account.clone()),
            SyncEvent::Finished(account) => {
                let was_syncing = self.syncing.remove(account);
                self.change(account, now, |_| {}) || was_syncing
            }
            SyncEvent::Health(health) => self.change(&health.account, now, |mailbox| {
                let known = mailbox
                    .folders
                    .iter_mut()
                    .find(|folder| folder.remote_name == health.remote_name);
                match known {
                    Some(known) => known.clone_from(health),
                    None => mailbox.folders.push(health.clone()),
                }
            }),
            SyncEvent::Progress {
                account,
                read,
                total,
            } => self.change(account, now, |mailbox| {
                mailbox.progress = Some((*read, *total));
            }),
            SyncEvent::HistoryPaused { account, until } => self.change(account, now, |mailbox| {
                mailbox.paused_until = Some(*until);
            }),
            SyncEvent::Changed { .. } => false,
        }
    }

    /// Lets the clock decide anew. True when a mailbox changed its state.
    pub(super) fn refresh(&mut self, now: DateTime<Utc>) -> bool {
        let mut has_changed = false;
        for mailbox in self.mailboxes.values_mut() {
            has_changed |= mailbox.refresh(now);
        }
        has_changed
    }

    fn change(
        &mut self,
        account: &AccountId,
        now: DateTime<Utc>,
        change: impl FnOnce(&mut Mailbox),
    ) -> bool {
        let Some(mailbox) = self.mailboxes.get_mut(account) else {
            return false;
        };
        mailbox.heard_at = now;
        let before = (mailbox.progress, mailbox.paused_until);
        change(mailbox);
        let has_changed = mailbox.refresh(now);
        has_changed || before != (mailbox.progress, mailbox.paused_until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inbox(account: &AccountId, now: DateTime<Utc>) -> FolderHealth {
        FolderHealth {
            account: account.clone(),
            remote_name: "INBOX".into(),
            role: FolderRole::Inbox,
            last_ok: Some(now),
            failing_since: None,
            failure: None,
            next_try: None,
        }
    }

    #[test]
    fn time_and_events_change_a_mailbox_and_only_real_changes_count() {
        let now = Utc::now();
        let ids = ["ops@example.com", "uni@example.org"].map(AccountId::from_address);
        let mut health = HealthState::default();
        for id in &ids {
            let mailbox = Mailbox::new(vec![inbox(id, now)], now);
            health.mailboxes.insert(id.clone(), mailbox);
        }
        assert_eq!(health.summary().read, 2);
        assert!(!health.refresh(now + TimeDelta::minutes(5)));
        assert!(!health.hear(&SyncEvent::Health(inbox(&ids[0], now)), now));

        let refused = FolderHealth {
            failing_since: Some(now),
            failure: Some(Failure {
                kind: FailureKind::PasswordRefused,
                detail: String::new(),
            }),
            ..inbox(&ids[1], now)
        };
        assert!(health.hear(&SyncEvent::Health(refused), now));

        let summary = health.summary();
        assert_eq!((summary.read, summary.total), (1, 2));
        assert_eq!(summary.not_read, ids[1..]);
        assert_eq!(summary.common_reason, None);
        // The computer slept.
        assert!(health.refresh(now + TimeDelta::hours(3)));
        assert_eq!(health.summary().read, 0);
    }

    /// A question that nobody answers is no failure and must not look like
    /// work that goes on.
    #[test]
    fn a_mailbox_that_hangs_without_a_word_is_not_read_after_a_while() {
        let start = Utc::now();
        let id = AccountId::from_address("ops@example.com");
        let mut health = HealthState::default();
        let mailbox = Mailbox::new(vec![inbox(&id, start - TimeDelta::hours(9))], start);
        health.mailboxes.insert(id.clone(), mailbox);
        for minute in 1..15 {
            health.refresh(start + TimeDelta::minutes(minute));
        }
        assert!(health.is_read(&id));
        assert!(health.refresh(start + TimeDelta::minutes(15)));
        assert!(!health.is_read(&id));
    }
}
