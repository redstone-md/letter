use chrono::{DateTime, NaiveDate, Utc};
use letter_accounts::AccountId;

use super::folder::{FolderId, FolderRole};

/// What the last contact with one folder showed. It is stored, so the state of
/// a mailbox is known before the first connection of a new start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderHealth {
    pub account: AccountId,
    /// The name as the server spells it; folder ids do not survive a rebuild.
    pub remote_name: String,
    pub role: FolderRole,
    /// The last complete answer.
    pub last_ok: Option<DateTime<Utc>>,
    /// The first failure since `last_ok`; `None` while all is well.
    pub failing_since: Option<DateTime<Utc>>,
    pub failure: Option<Failure>,
    pub next_try: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// The words of the server or the system, for the account page.
    pub detail: String,
}

/// What went wrong, as far as it changes the next step of the user or of the
/// program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureKind {
    /// Tried again only now and then, to avoid a lockout. Some servers refuse a
    /// good password while they have trouble of their own.
    PasswordRefused,
    /// Nobody signed in to this account on this computer yet.
    NotSignedIn,
    AppPasswordNeeded,
    ImapDisabled,
    /// The passwords on this computer cannot be read now.
    KeyStore,
    ServerNotFound,
    CertificateRefused,
    Offline,
    /// The server fell silent.
    Timeout,
    TooManyConnections,
    /// The server or the daily limit asks to wait.
    SlowedDown,
    /// One folder that cannot be opened; the others go on.
    FolderRefused,
    MailboxFull,
    /// This computer has no room for new mail.
    DiskFull,
    Other,
}

impl FailureKind {
    const NAMES: [(Self, &'static str); 15] = [
        (Self::PasswordRefused, "password_refused"),
        (Self::NotSignedIn, "not_signed_in"),
        (Self::AppPasswordNeeded, "app_password_needed"),
        (Self::ImapDisabled, "imap_disabled"),
        (Self::KeyStore, "key_store"),
        (Self::ServerNotFound, "server_not_found"),
        (Self::CertificateRefused, "certificate_refused"),
        (Self::Offline, "offline"),
        (Self::Timeout, "timeout"),
        (Self::TooManyConnections, "too_many_connections"),
        (Self::SlowedDown, "slowed_down"),
        (Self::FolderRefused, "folder_refused"),
        (Self::MailboxFull, "mailbox_full"),
        (Self::DiskFull, "disk_full"),
        (Self::Other, "other"),
    ];

    /// The word that databases store.
    pub fn as_str(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(kind, _)| *kind == self)
            .map_or("other", |(_, name)| name)
    }

    pub fn from_key(key: &str) -> Self {
        Self::NAMES
            .iter()
            .find(|(_, name)| *name == key)
            .map_or(Self::Other, |(kind, _)| *kind)
    }
}

/// The state of a mailbox as people see it. It is computed from the clock and
/// the stored `FolderHealth`, never counted up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountState {
    /// The inbox answered in the last 10 minutes, every other folder within
    /// twice its interval, and no history is being read.
    Current,
    /// History or a backlog is being read.
    CatchingUp { read: u64, total: u64 },
    /// The server slows down or the line is broken; the next try is known.
    Waiting {
        until: DateTime<Utc>,
        reason: FailureKind,
    },
    /// No answer from the inbox for 2 minutes after the first failure, or the
    /// password was refused. "Nothing needs you" is withheld.
    NotRead {
        /// The last success; `None` when there was none.
        since: Option<DateTime<Utc>>,
        reason: FailureKind,
    },
}

/// How far the history of a mailbox was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Messages that are here with their text, of those the server has. Both
    /// are 0 until it was asked.
    pub read: u64,
    pub total: u64,
    /// Nothing is left that can be read now. Until this is said, equal numbers
    /// prove nothing: folders or texts may still be missing.
    pub is_over: bool,
}

/// Bytes read from a server on one day, in the user's time zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyTraffic {
    pub account: AccountId,
    pub day: NaiveDate,
    pub bytes: u64,
}

/// A folder here against the same folder on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderCoverage {
    pub folder: FolderId,
    pub remote: RemoteCounts,
    /// Messages of this folder in `mail.db`.
    pub local: u64,
    /// Of them, those with nothing but headers.
    pub without_text: u64,
    /// The date of the oldest message here.
    pub oldest: Option<DateTime<Utc>>,
}

impl FolderCoverage {
    /// Of a folder that was never looked at.
    pub fn nothing_of(folder: FolderId) -> Self {
        Self {
            folder,
            remote: RemoteCounts::default(),
            local: 0,
            without_text: 0,
            oldest: None,
        }
    }
}

/// What the server said about a folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RemoteCounts {
    pub total: u64,
    pub unseen: u64,
    pub uid_next: u32,
    /// `HIGHESTMODSEQ`; stored only after every change below it is stored.
    pub modseq: u64,
    /// When all UIDs were last compared one by one.
    pub compared_at: Option<DateTime<Utc>>,
}
