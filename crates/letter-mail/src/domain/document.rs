use thiserror::Error;

use super::{error::MailError, message::MessageId};

/// How far the text of an attached document was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentState {
    /// Nobody looked at it yet.
    Waiting,
    /// All of its text is here.
    Read,
    /// The beginning is here, or some of the pages.
    Partly,
    /// Its pages are pictures, or empty.
    NoText,
    /// It opens only with a password.
    Protected,
    Broken,
    /// It took more time or memory than one file may take.
    TooHeavy,
    /// It was not tried because of its size.
    TooLarge,
}

impl DocumentState {
    const ALL: [Self; 8] = [
        Self::Waiting,
        Self::Read,
        Self::Partly,
        Self::NoText,
        Self::Protected,
        Self::Broken,
        Self::TooHeavy,
        Self::TooLarge,
    ];

    pub(crate) fn code(self) -> i64 {
        self as i64
    }

    pub(crate) fn from_code(code: i64) -> Self {
        Self::ALL
            .into_iter()
            .find(|state| state.code() == code)
            .unwrap_or(Self::Broken)
    }

    /// Whether Letter tried and does not know what stands in it.
    pub fn is_gap(self) -> bool {
        !matches!(self, Self::Waiting | Self::Read)
    }
}

/// What the reader made of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentText {
    pub state: DocumentState,
    /// Also of a document that was read in part.
    pub text: String,
}

/// An attached document whose text is to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct WaitingDocument {
    pub message: MessageId,
    /// The position that `MimeParser::attached_file` takes.
    pub index: usize,
}

/// Why reading documents ended early. What was read before is kept.
#[derive(Debug, Error)]
pub enum DocumentError {
    /// The installation lacks it, or the system has no room for a process. The
    /// documents go on waiting.
    #[error("the helper that reads documents cannot be started: {0}")]
    Helper(#[source] std::io::Error),
    #[error(transparent)]
    Mail(#[from] MailError),
}
