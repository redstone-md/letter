//! Mail: messages, conversations, local storage, synchronisation and delivery.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    delivery::Outbox,
    documents::Documents,
    downloads::Downloads,
    drafts::Drafts,
    first_login::{Admitted, FirstLogin},
    intake::{Intake, NoIntake},
    invitations::Invitations,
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
    server_search::ServerSearch,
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
    document::{DocumentError, DocumentState, DocumentText},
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
    meeting::{AnswerError, Meeting, MeetingAnswer, MeetingState},
    message::{
        AttachedFile, BulkSender, HtmlBody, IncomingMessage, InlineImage, Message, MessageId,
        MessageState, MessageSummary, PendingMessage, ReadStage, ThreadMember,
    },
    outgoing::{
        Filing, NewOutgoing, Outgoing, OutgoingId, OutgoingMail, OutgoingState, Refused,
        SendResult, SentCopies,
    },
    outline::{MailOutline, MailOutlines},
    person::{Correspondence, Person, PersonAddress, PersonId, Suggestion, is_usable_address},
    placement::{AnalysisRecord, AnalysisState, Arrival, Origin, PlaceCount},
    query::{
        Chip, Content, Correction, FoundFile, LargeMail, LargestMail, Obstacle, QueryError,
        QueryErrorKind, SavedView, SearchQuery, SearchReach, SearchResults, SearchedFolder,
        ServerAnswer, ServerSearchError, Trait, ViewId, retyped,
    },
    reply_text::ReplyText,
    scope::{ListCursor, ListFilter, MailScope},
    send_plan::SendPlan,
    space::{MailboxSpace, SpaceLevel, Usage},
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
    documents::{DocumentLimits, DocumentReader, read_document},
    imap::{ImapConnection, Patience, Received},
    one_click::HttpsOneClick,
    parsing::MimeParser,
    signatures::{DnsServers, SignatureVerifier, Voucher, Vouchers},
    smtp::{SmtpPatience, SmtpSender},
    storage::{
        CHANGE_MARK, DataFile, MailStore, is_damage, is_disk_full, keep_a_log, remember_statements,
    },
};
pub use letter_core::{Address, Attachment};
