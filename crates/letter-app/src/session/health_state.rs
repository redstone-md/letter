//! What is known about the mailboxes themselves (section 16).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::PortError;
use letter_mail::{AccountState, FailureKind, HealthLog, SyncEvent};

use super::mailbox::Mailbox;

/// The state of every mailbox. Events change it, and the caretaker's minute
/// lets time change it; nothing is asked again and again.
#[derive(Default)]
pub struct HealthState {
    /// Accounts that are being read right now.
    pub syncing: HashSet<AccountId>,
    pub(crate) mailboxes: HashMap<AccountId, Mailbox>,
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
    /// Every account that is not read.
    pub not_read: Vec<AccountId>,
    /// The same accounts, those together that fail for one reason: a locked key
    /// store is one line on Now and not five. Unknown errors stay alone.
    pub faults: Vec<(FailureKind, Vec<AccountId>)>,
}

impl HealthSummary {
    /// The one reason why no mailbox at all is read.
    pub fn common_reason(&self) -> Option<FailureKind> {
        match self.faults.as_slice() {
            [(reason, accounts)] if self.total > 1 && accounts.len() == self.total => Some(*reason),
            _ => None,
        }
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

    /// How many inboxes answered lately, also while their older mail is read.
    pub fn inboxes_read(&self, now: DateTime<Utc>) -> usize {
        let mailboxes = self.mailboxes.values();
        mailboxes.filter(|it| it.is_inbox_read(now)).count()
    }

    /// Whether mail cannot be stored for want of room.
    pub fn is_disk_full(&self) -> bool {
        self.mailboxes
            .values()
            .any(|mailbox| !mailbox.is_read() && mailbox.reason() == Some(FailureKind::DiskFull))
    }

    pub fn summary(&self) -> HealthSummary {
        let mut summary = HealthSummary {
            total: self.mailboxes.len(),
            ..HealthSummary::default()
        };
        for (account, mailbox) in &self.mailboxes {
            if let AccountState::NotRead { .. } = mailbox.state {
                summary.not_read.push(account.clone());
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
        for account in &summary.not_read {
            let Some(reason) = self.mailbox(account).and_then(Mailbox::reason) else {
                continue;
            };
            let same = summary
                .faults
                .iter_mut()
                .find(|(known, _)| *known == reason && reason != FailureKind::Other);
            match same {
                Some((_, accounts)) => accounts.push(account.clone()),
                None => summary.faults.push((reason, vec![account.clone()])),
            }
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
            SyncEvent::Progress { account, progress } => self.change(account, now, |mailbox| {
                mailbox.progress = Some(*progress);
            }),
            SyncEvent::SingleConnection(account) => self.change(account, now, |mailbox| {
                mailbox.is_single = true;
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
        mailbox.is_remembered = false;
        let facts = |it: &Mailbox| (it.progress, it.paused_until, it.is_single);
        let before = facts(mailbox);
        change(mailbox);
        let has_changed = mailbox.refresh(now);
        has_changed || before != facts(mailbox)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use letter_mail::{Failure, FolderHealth, FolderRole};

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
        let refused = (FailureKind::PasswordRefused, vec![ids[1].clone()]);
        assert_eq!(summary.faults, [refused]);
        assert_eq!(summary.common_reason(), None);
        // A line that broke a moment ago is no alarm yet, and no answer either.
        let broken = FolderHealth {
            failing_since: Some(now),
            failure: Some(Failure {
                kind: FailureKind::Timeout,
                detail: String::new(),
            }),
            next_try: Some(now + TimeDelta::seconds(10)),
            ..inbox(&ids[0], now)
        };
        let mut waiting = HealthState::default();
        let mailbox = Mailbox::new(vec![broken], now);
        waiting.mailboxes.insert(ids[0].clone(), mailbox);
        assert!(waiting.summary().not_read.is_empty());
        assert_eq!(waiting.inboxes_read(now), 0);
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
