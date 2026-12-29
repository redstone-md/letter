//! Mail: messages, conversations, local storage, synchronisation and delivery.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    delivery::Outbox,
    downloads::Downloads,
    drafts::Drafts,
    intake::{Intake, NoIntake},
    jobs::Jobs,
    outbox::{PostRoom, Posting},
    placer::Placer,
    ports::{
        drafts::DraftStore,
        jobs::JobLog,
        outbox::OutboxLog,
        people::People,
        sync::{HealthLog, SyncEvent, SyncObserver},
        unsubscribing::{OneClick, UnsubscribeLog},
    },
    signature_check::LocalSignatureCheck,
    sync::{
        account::{AccountSync, SyncServices},
        schedule::Pace,
        signals::SyncWake,
    },
    synchronizer::{MailSynchronizer, SyncReport},
    unsubscribing::Unsubscriber,
};
pub use domain::{
    answer::AnswerTo,
    conversation::{Chat, ConversationKeys},
    correspondent::{Correspondent, Exchange, Standing},
    draft::{Draft, DraftFile, DraftFileRole, Original, OriginalText},
    error::MailError,
    folder::{FolderId, FolderRole, MailFolder},
    health::{
        AccountState, DailyTraffic, Failure, FailureKind, FolderCoverage, FolderHealth, Progress,
        RemoteCounts,
    },
    job::{
        Build, Departure, Flag, ItemOutcome, Job, JobId, JobOrigin, JobState, JobTally, MailChange,
        NewJob, NewStep, Step, StepAction, StepId, StepItem, StepResult, StepState,
    },
    message::{
        AttachedFile, BulkSender, HtmlBody, IncomingMessage, InlineImage, Message, MessageId,
        MessageState, MessageSummary, PendingMessage, ReadStage, ThreadMember,
    },
    outgoing::{
        Filing, NewOutgoing, Outgoing, OutgoingId, OutgoingMail, OutgoingState, Refused,
        SendResult, SentCopies,
    },
    outline::{MailOutline, MailOutlines},
    person::{Correspondence, Person, PersonAddress, PersonId, Suggestion},
    placement::{AnalysisRecord, AnalysisState, Arrival, Origin, PlaceCount},
    query::{
        Chip, Content, Correction, FoundFile, Obstacle, QueryError, QueryErrorKind, SearchQuery,
        SearchReach, SearchResults, SearchedFolder, Trait, retyped,
    },
    reply_text::ReplyText,
    scope::{ListCursor, ListFilter, MailScope},
    send_plan::SendPlan,
    stored_draft::{
        DraftCopies, DraftId, DraftNews, DraftReport, DraftSummary, LARGEST_UPLOAD, ListedDraft,
        ServerCopy, StoredDraft, WaitingDraft,
    },
    unsubscribe::{
        NewUnsubscribe, Newsletter, Unsubscribe, UnsubscribeError, UnsubscribeId,
        UnsubscribeResult, UnsubscribeState,
        offers::{UnsubscribeLetter, UnsubscribeOffers},
    },
};
pub use infrastructure::{
    composing::{DraftCopy, MimeComposer},
    imap::{ImapConnection, Patience},
    one_click::HttpsOneClick,
    parsing::MimeParser,
    signatures::{DnsServers, SignatureVerifier, Voucher},
    smtp::{SmtpPatience, SmtpSender},
    storage::{
        CHANGE_MARK, DataFile, MailStore, is_damage, is_disk_full, keep_a_log, remember_statements,
    },
};
pub use letter_core::{Address, Attachment};
