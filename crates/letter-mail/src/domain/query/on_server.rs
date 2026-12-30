use thiserror::Error;

use crate::domain::{
    error::MailError,
    health::Failure,
    message::{MessageId, MessageSummary},
};

/// What the server of one account found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerAnswer {
    /// Everything that it named and that fits the query, newest first. Those
    /// that were missing here are stored now. A repeated local search may
    /// still leave some out: servers also look into files, and find a word in
    /// the middle of another.
    pub messages: Vec<MessageSummary>,
    /// Of them, those that were not here before.
    pub new: Vec<MessageId>,
    /// The server named more than were asked for.
    pub has_more: bool,
    /// So many more were named that have only just arrived. The next
    /// synchronisation brings them as new mail; the search leaves that to it.
    pub arriving: usize,
    /// Folders by the names that are shown which were not searched: the server
    /// refused, or the time ran out.
    pub folders_left_out: Vec<String>,
    /// Why the search ended before all folders were searched.
    pub failure: Option<Failure>,
}

/// What takes the most room in a mailbox.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LargestMail {
    /// The largest first; nothing below a megabyte.
    pub mails: Vec<LargeMail>,
    /// As in `ServerAnswer`.
    pub folders_left_out: Vec<String>,
    /// As in `ServerAnswer`.
    pub failure: Option<Failure>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LargeMail {
    pub message: MessageSummary,
    /// On the server, with all files.
    pub bytes: u64,
}

/// Why a server was not searched at all.
#[derive(Debug, Error)]
pub enum ServerSearchError {
    /// Only this computer knows types, places and the like. Without a word, a
    /// name or a date the server would name all mail.
    #[error("the server can check nothing of this search")]
    NothingToAsk,
    #[error("the server cannot read the letters of this search")]
    UnreadableWords,
    #[error(transparent)]
    Mail(#[from] MailError),
}
