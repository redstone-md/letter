//! Mail: messages, conversations, local storage, synchronisation and delivery.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    delivery::Outbox,
    downloads::Downloads,
    intake::{Intake, NoIntake},
    placer::Placer,
    ports::{HealthLog, SyncEvent, SyncObserver},
    signature_check::LocalSignatureCheck,
    sync::{
        account::{AccountSync, SyncServices},
        schedule::Pace,
        signals::SyncWake,
    },
    synchronizer::{MailSynchronizer, SyncReport},
};
pub use domain::{
    conversation::{Chat, ConversationKeys},
    correspondent::{Correspondent, Exchange, Standing},
    draft::Draft,
    error::MailError,
    folder::{FolderId, FolderRole, MailFolder},
    health::{
        AccountState, DailyTraffic, Failure, FailureKind, FolderCoverage, FolderHealth, Progress,
        RemoteCounts,
    },
    kept_draft::{KeptDraft, StoredDraft},
    message::{
        AttachedFile, HtmlBody, IncomingMessage, InlineImage, Message, MessageId, MessageState,
        MessageSummary, PendingMessage, ReadStage, ThreadMember,
    },
    placement::{AnalysisRecord, AnalysisState, Arrival, Origin, PlaceCount},
    reply_text::ReplyText,
    scope::{ListCursor, MailScope},
};
pub use infrastructure::{
    composing::MimeComposer,
    imap::{ImapConnection, Patience},
    parsing::MimeParser,
    signatures::{DnsServers, SignatureVerifier},
    smtp::SmtpSender,
    storage::{
        CHANGE_MARK, DataFile, MailStore, is_damage, is_disk_full, keep_a_log, remember_statements,
    },
};
pub use letter_core::{Address, Attachment};
