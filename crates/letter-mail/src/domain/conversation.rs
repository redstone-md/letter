use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::Address;

use super::message::IncomingMessage;

/// One row of the messenger view: everything exchanged with the same people.
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub account: AccountId,
    pub key: String,
    pub title: String,
    pub preview: String,
    pub last_at: DateTime<Utc>,
    pub last_is_outgoing: bool,
    pub unread: u32,
}

/// Decides which chat a message belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationKeys {
    pub chat_key: String,
    pub chat_title: String,
    pub outgoing: bool,
}

impl ConversationKeys {
    /// A chat is the set of people other than the owner. Mailing lists are
    /// keyed by sender, otherwise every subscriber address would make a chat.
    pub fn resolve(message: &IncomingMessage, owner: &str) -> Self {
        let content = &message.content;
        let sender = content.sender();
        let outgoing = sender.is(owner);
        let mut people: Vec<&Address> = Vec::new();
        if !outgoing {
            people.push(&sender);
        }
        if outgoing || content.bulk.list_id.is_none() {
            for recipient in content.recipients() {
                let known = people.iter().any(|person| person.is(&recipient.email));
                if !recipient.is(owner) && !known {
                    people.push(recipient);
                }
            }
        }
        // A note to self still needs a chat to live in.
        if people.is_empty() {
            people.push(&sender);
        }

        let chat_title = people
            .iter()
            .map(|person| person.display_name())
            .collect::<Vec<_>>()
            .join(", ");
        let mut emails: Vec<&str> = people.iter().map(|person| person.email.as_str()).collect();
        emails.sort_unstable();
        Self {
            chat_key: emails.join(","),
            chat_title,
            outgoing,
        }
    }
}
