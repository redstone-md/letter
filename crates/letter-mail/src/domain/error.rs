use letter_accounts::CredentialError;
use thiserror::Error;

use super::health::FailureKind;

#[derive(Debug, Error)]
pub enum MailError {
    #[error("the local mail database failed: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("cannot prepare the mail directory: {0}")]
    Directory(#[source] std::io::Error),
    #[error("cannot reach {host}: {source}")]
    Connection {
        host: String,
        source: std::io::Error,
    },
    #[error("{0} is not a valid server name")]
    InvalidHost(String),
    #[error("{host} did not answer in time")]
    Timeout { host: String },
    #[error("the server rejected the login: {0}")]
    Authentication(String),
    /// The server is there but asks to come back later or with less.
    #[error("the mail server does not serve now: {reason}")]
    Busy { kind: FailureKind, reason: String },
    /// One command was refused; the connection goes on.
    #[error("the mail server refused: {0}")]
    Refused(String),
    #[error("the mail server reported an error: {0}")]
    Imap(#[from] async_imap::error::Error),
    #[error("the message was not sent: {0}")]
    Smtp(#[from] lettre::transport::smtp::Error),
    #[error("the message cannot be built: {0}")]
    InvalidDraft(String),
    #[error("message {0} no longer exists")]
    MessageNotFound(i64),
    /// The new text was not taken. Mail that is unclear has to be recalled
    /// before its draft can be sent anew.
    #[error("the draft was already handed over as message {}", .0.0)]
    AlreadyPosted(super::outgoing::OutgoingId),
    /// It keeps its moment: it is on its way or out.
    #[error("message {} is being sent or was sent", .0.0)]
    TooLate(super::outgoing::OutgoingId),
    /// It was sent once and may go out again only when the user says so.
    #[error("message {} may have arrived already", .0.0)]
    MayHaveArrived(super::outgoing::OutgoingId),
    #[error("the server does not have the message")]
    NotOnServer,
    #[error("the account has no {0:?} folder")]
    FolderNotFound(super::folder::FolderRole),
    #[error("the account has no folder with the name {0}")]
    UnknownFolder(String),
    /// Deleted for ever, too long ago, or never done.
    #[error("this cannot be undone")]
    NotUndoable,
    #[error("only the user may delete mail for ever")]
    OnlyByUser,
    #[error("the work was interrupted because the program is closing")]
    Interrupted,
    #[error(transparent)]
    Port(#[from] letter_core::PortError),
    #[error(transparent)]
    Credential(#[from] CredentialError),
}
