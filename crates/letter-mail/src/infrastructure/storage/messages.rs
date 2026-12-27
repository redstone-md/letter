use std::collections::HashMap;

use letter_accounts::AccountId;
use rusqlite::{Connection, OptionalExtension, params};

use super::{MailStore, html::insert_html, rows::to_json};
use crate::domain::{
    conversation::ConversationKeys,
    error::MailError,
    folder::FolderId,
    message::{IncomingMessage, MessageId, MessageState},
    reply_text::ReplyText,
};

const PREVIEW_LENGTH: usize = 160;

impl MailStore {
    /// Stores a message and returns its id, or `None` when it is already here.
    ///
    /// A local copy that waits for its UID (just sent or just moved) adopts
    /// the server's copy instead of being duplicated.
    pub fn insert_message(
        &self,
        account: &AccountId,
        folder: FolderId,
        message: &IncomingMessage,
        state: MessageState,
    ) -> Result<Option<MessageId>, MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        let adopted = transaction.execute(
            "UPDATE OR IGNORE messages SET uid = ?3 WHERE id = (
                 SELECT id FROM messages
                 WHERE folder = ?1 AND rfc_id = ?2 AND uid IS NULL LIMIT 1)",
            params![folder.0, message.rfc_id, state.uid],
        )?;
        if adopted > 0 && state.uid.is_some() {
            transaction.commit()?;
            return Ok(None);
        }

        let keys = ConversationKeys::resolve(message, account.as_str());
        let thread_key = thread_key(&transaction, account, message)?;
        let id = transaction
            .query_row(
                "INSERT INTO messages (account, folder, uid, rfc_id, refs, thread_key, chat_key,
                     chat_title, from_name, from_email, recipients, subject, preview, body,
                     attachments, sent_at, seen, flagged, outgoing, spam_score, is_partial)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                     ?17, ?18, ?19, ?20, ?21)
                 ON CONFLICT (folder, uid) DO NOTHING RETURNING id",
                params![
                    account.as_str(),
                    folder.0,
                    state.uid,
                    message.rfc_id,
                    to_json(&message.references)?,
                    thread_key,
                    keys.chat_key,
                    keys.chat_title,
                    message.from.name,
                    message.from.email,
                    to_json(&message.recipients)?,
                    message.subject,
                    preview(&message.body),
                    message.body,
                    to_json(&message.attachments)?,
                    message.sent_at.timestamp(),
                    state.seen,
                    state.flagged,
                    keys.outgoing,
                    state.spam_score,
                    state.is_partial,
                ],
                |row| row.get(0),
            )
            .optional()?;
        if let (Some(id), Some(html)) = (id, &message.html) {
            insert_html(&transaction, id, html)?;
        }
        transaction.commit()?;
        Ok(id.map(MessageId))
    }

    pub fn set_seen(&self, id: MessageId, seen: bool) -> Result<(), MailError> {
        self.connection().execute(
            "UPDATE messages SET seen = ?2 WHERE id = ?1",
            params![id.0, seen],
        )?;
        Ok(())
    }

    pub fn set_flagged(&self, id: MessageId, flagged: bool) -> Result<(), MailError> {
        self.connection().execute(
            "UPDATE messages SET flagged = ?2 WHERE id = ?1",
            params![id.0, flagged],
        )?;
        Ok(())
    }

    /// Moves the local copy. Its UID is assigned when the target folder syncs.
    pub fn move_message(&self, id: MessageId, target: FolderId) -> Result<(), MailError> {
        self.connection().execute(
            "UPDATE messages SET folder = ?2, uid = NULL WHERE id = ?1",
            params![id.0, target.0],
        )?;
        Ok(())
    }

    /// UIDs known in a folder, in ascending order.
    pub fn known_uids(&self, folder: FolderId) -> Result<Vec<u32>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT uid FROM messages WHERE folder = ?1 AND uid IS NOT NULL ORDER BY uid",
        )?;
        let uids = statement
            .query_map([folder.0], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(uids)
    }

    /// Applies the server's flags and drops messages the server no longer has.
    /// `known` limits the change to the UIDs that were asked about.
    pub fn reconcile_flags(
        &self,
        folder: FolderId,
        known: &[u32],
        remote: &HashMap<u32, (bool, bool)>,
    ) -> Result<(), MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        for uid in known {
            match remote.get(uid) {
                Some((seen, flagged)) => transaction.execute(
                    "UPDATE messages SET seen = ?3, flagged = ?4
                     WHERE folder = ?1 AND uid = ?2 AND (seen <> ?3 OR flagged <> ?4)",
                    params![folder.0, uid, seen, flagged],
                )?,
                None => transaction.execute(
                    "DELETE FROM messages WHERE folder = ?1 AND uid = ?2",
                    params![folder.0, uid],
                )?,
            };
        }
        transaction.commit()?;
        Ok(())
    }
}

/// Joins the thread of any message this one refers to, or starts its own.
fn thread_key(
    connection: &Connection,
    account: &AccountId,
    message: &IncomingMessage,
) -> rusqlite::Result<String> {
    let mut statement = connection
        .prepare_cached("SELECT thread_key FROM messages WHERE account = ?1 AND rfc_id = ?2")?;
    let ancestors = message.in_reply_to.iter().chain(message.references.iter());
    for ancestor in ancestors.clone().chain([&message.rfc_id]) {
        let known = statement
            .query_row(params![account.as_str(), ancestor], |row| row.get(0))
            .optional()?;
        if let Some(key) = known {
            return Ok(key);
        }
    }
    // The root's id is the key even before the root itself arrives.
    let root = message.references.first().or(message.in_reply_to.as_ref());
    Ok(root.unwrap_or(&message.rfc_id).clone())
}

pub(super) fn preview(body: &str) -> String {
    let fresh = ReplyText::split(body).fresh;
    let mut text = String::new();
    for word in fresh.split_whitespace() {
        if text.chars().count() + word.chars().count() > PREVIEW_LENGTH {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}
