//! What Later shows: put away, or without an answer.

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::MessageId;

#[derive(Debug, Clone, PartialEq)]
pub struct LaterRow {
    pub item: ReturnItem,
    pub who: String,
    pub title: String,
    pub account: Option<AccountId>,
    /// The mail that opens with the row, when it is here.
    pub message: Option<MessageId>,
    /// Every mail that waits with it, here or not.
    pub keys: Vec<MessageKey>,
    pub until: DateTime<Utc>,
    /// It stands under "Until they answer".
    pub until_answer: bool,
    pub is_due_today: bool,
    /// The address of their panel, as the user saved it.
    pub panel: Option<String>,
    pub put_away_at: DateTime<Utc>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AskedRow {
    pub id: MessageId,
    pub key: MessageKey,
    pub account: AccountId,
    /// Whom the question went to.
    pub to: String,
    pub subject: String,
    pub at: DateTime<Utc>,
}
