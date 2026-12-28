use letter_mail::{MailError, MailStore, MessageId};

/// Whether the last mail of a conversation is the user's own. It blocks.
pub fn is_mine_last(store: &MailStore, id: MessageId) -> bool {
    let read = || -> Result<bool, MailError> {
        let message = store.message(id)?;
        let thread = store.thread(&message.account, &message.thread_key)?;
        Ok(thread.last().map_or(message.outgoing, |last| last.outgoing))
    };
    read().unwrap_or_else(|error| {
        tracing::warn!(%error, "a conversation cannot be read");
        false
    })
}
