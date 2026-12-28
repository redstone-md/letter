use letter_accounts::AccountId;
use letter_core::{Address, MailKind, Place};

use super::{folder::FolderRole, message::MessageId};

/// The little that a plan for thousands of messages asks about each of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailOutline {
    pub id: MessageId,
    pub account: AccountId,
    pub role: FolderRole,
    pub place: Place,
    /// `None` before the analysis.
    pub kind: Option<MailKind>,
    pub seen: bool,
    pub flagged: bool,
    pub is_outgoing: bool,
    /// The number of the sender in `MailOutlines::senders`.
    pub sender: usize,
}

/// Outlines, with each sender once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailOutlines {
    pub messages: Vec<MailOutline>,
    pub senders: Vec<Address>,
}
