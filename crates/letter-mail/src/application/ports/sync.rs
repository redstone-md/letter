//! What synchronisation needs from outside `letter-mail`.

use chrono::{DateTime, NaiveDate, Utc};
use letter_accounts::AccountId;
use letter_core::PortError;

use crate::domain::{
    health::{DailyTraffic, FolderHealth, Progress},
    message::MessageId,
    space::MailboxSpace,
};

/// Remembers how each folder answered. Implemented on `work.db`, because the
/// state must survive a rebuild of `mail.db`.
pub trait HealthLog: Send + Sync {
    /// Replaces what is known about this folder.
    fn save(&self, health: &FolderHealth) -> Result<(), PortError>;

    /// Every folder ever recorded for the account.
    fn folders(&self, account: &AccountId) -> Result<Vec<FolderHealth>, PortError>;

    /// Forgets a folder that the server no longer lists, or that the user left
    /// out.
    fn forget(&self, account: &AccountId, remote_name: &str) -> Result<(), PortError>;

    /// Adds to the traffic of a day and returns its total.
    fn add_traffic(&self, traffic: &DailyTraffic) -> Result<u64, PortError>;

    fn traffic(&self, account: &AccountId, day: NaiveDate) -> Result<u64, PortError>;

    /// Keeps how full the mailbox is. A log that has no room for it may leave
    /// it out; the fill level is then unknown.
    fn save_space(&self, _account: &AccountId, _space: &MailboxSpace) -> Result<(), PortError> {
        Ok(())
    }

    /// `None` until the server was asked for the first time.
    fn space(&self, _account: &AccountId) -> Result<Option<MailboxSpace>, PortError> {
        Ok(None)
    }
}

/// Hears what synchronisation does while it runs. Calls come from the network
/// runtime and must return at once.
pub trait SyncObserver: Send + Sync {
    fn observe(&self, event: SyncEvent);
}

#[derive(Debug, Clone, PartialEq)]
pub enum SyncEvent {
    /// A pass over the folders begins.
    Started(AccountId),
    /// A pass has ended, with or without failures of single folders.
    Finished(AccountId),
    /// Messages are stored and placed; lists should be read again.
    Changed {
        account: AccountId,
        /// New messages, already placed. Empty when only flags changed.
        received: Vec<MessageId>,
    },
    /// The stored health of a folder changed.
    Health(FolderHealth),
    /// How far history has come.
    Progress {
        account: AccountId,
        progress: Progress,
    },
    /// The server lets Letter have one connection only. It does everything in
    /// turn, so old mail comes later.
    SingleConnection(AccountId),
    /// Enough was read for today. New mail still comes; history goes on then.
    HistoryPaused {
        account: AccountId,
        until: DateTime<Utc>,
    },
}

impl SyncEvent {
    /// The account whose worker tells it.
    pub fn account(&self) -> &AccountId {
        match self {
            Self::Started(account) | Self::Finished(account) | Self::SingleConnection(account) => {
                account
            }
            Self::Changed { account, .. }
            | Self::Progress { account, .. }
            | Self::HistoryPaused { account, .. } => account,
            Self::Health(health) => &health.account,
        }
    }
}
