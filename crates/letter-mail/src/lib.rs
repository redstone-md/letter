//! Mail: messages, conversations, local storage, synchronisation and delivery.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    delivery::Outbox,
    downloads::Downloads,
    filter::{AcceptAll, MessageFilter},
    synchronizer::{MailSynchronizer, SyncReport},
};
pub use domain::{
    address::Address,
    conversation::{Chat, ConversationKeys},
    draft::Draft,
    error::MailError,
    folder::{FolderId, FolderRole, MailFolder},
    message::{
        AttachedFile, Attachment, HtmlBody, IncomingMessage, InlineImage, Message, MessageId,
        MessageState, MessageSummary,
    },
    reply_text::ReplyText,
    scope::MailScope,
};
pub use infrastructure::{
    composing::MimeComposer, imap::ImapConnection, parsing::MimeParser, smtp::SmtpSender,
    storage::MailStore,
};
