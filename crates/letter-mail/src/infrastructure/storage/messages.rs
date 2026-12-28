use chrono::Utc;
use letter_accounts::AccountId;
use letter_core::MessageKey;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    changes::settle_deleted,
    contents::insert_content,
    conversations::{chat_of, thread_of},
    folders::account_number,
    html::insert_html,
    ids::{next_at, position},
    own_mail::is_from_user,
    rows::{role_code, source_code, stamp_of},
    search::index_message,
};
use crate::domain::{
    conversation::ConversationKeys,
    error::MailError,
    folder::{FolderId, FolderRole},
    message::{IncomingMessage, MessageId, MessageState},
    reply_text::ReplyText,
};

const PREVIEW_LENGTH: usize = 160;

impl MailStore {
    /// Stores a message in Unclear, waiting for its analysis, and returns its
    /// id, or `None` when it is already here.
    ///
    /// A local copy that waits for its UID (just sent or just moved) adopts
    /// the server's copy instead of being duplicated. So does a message that
    /// stayed here after the server lost it, in whatever folder it turns up.
    pub fn insert_message(
        &self,
        account: &AccountId,
        folder: FolderId,
        message: &IncomingMessage,
        state: MessageState,
    ) -> Result<Option<MessageId>, MailError> {
        self.insert_as(account, folder, message, state, Novelty::Known)
    }

    /// `insert_message` for mail that has just arrived, so an alert may be due.
    pub fn insert_news(
        &self,
        account: &AccountId,
        folder: FolderId,
        message: &IncomingMessage,
        state: MessageState,
    ) -> Result<Option<MessageId>, MailError> {
        self.insert_as(account, folder, message, state, Novelty::News)
    }

    /// `insert_message` for several at once, which writes far less.
    pub fn insert_messages(
        &self,
        account: &AccountId,
        folder: FolderId,
        messages: &[(IncomingMessage, MessageState)],
    ) -> Result<Vec<Option<MessageId>>, MailError> {
        let messages = messages.iter().map(|(message, state)| (message, *state));
        self.insert_all(account, folder, messages, Novelty::Known)
    }

    /// `insert_message` that also notes how the message came here.
    pub(crate) fn insert_as(
        &self,
        account: &AccountId,
        folder: FolderId,
        message: &IncomingMessage,
        state: MessageState,
        novelty: Novelty,
    ) -> Result<Option<MessageId>, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let id = insert_in(&transaction, account, folder, message, state, novelty)?;
        transaction.commit()?;
        Ok(id)
    }

    /// `insert_as` for several messages at once, which writes far less.
    pub(crate) fn insert_all<'a>(
        &self,
        account: &AccountId,
        folder: FolderId,
        messages: impl IntoIterator<Item = (&'a IncomingMessage, MessageState)>,
        novelty: Novelty,
    ) -> Result<Vec<Option<MessageId>>, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let ids = messages
            .into_iter()
            .map(|(message, state)| {
                insert_in(&transaction, account, folder, message, state, novelty)
            })
            .collect::<Result<_, _>>()?;
        transaction.commit()?;
        Ok(ids)
    }
}

fn insert_in(
    transaction: &Connection,
    account: &AccountId,
    folder: FolderId,
    message: &IncomingMessage,
    state: MessageState,
    novelty: Novelty,
) -> Result<Option<MessageId>, MailError> {
    let mut place = Copy {
        account: account_number(transaction, account)?,
        folder: folder.0,
        role: transaction
            .prepare_cached("SELECT role FROM folders WHERE id = ?1")?
            .query_row([folder.0], |row| row.get(0))?,
        stamp: stamp_of(&match state.gmail_id {
            Some(id) => MessageKey::gmail(account.clone(), id),
            None => MessageKey::of(account.clone(), &message.content),
        }),
        rfc_hash: rfc_hash(&message.rfc_id),
        state,
        novelty,
    };
    place.replace_stand_in(transaction)?;
    if place.is_known(transaction)? || place.is_adopted(transaction)? {
        return Ok(None);
    }
    let mut keys = ConversationKeys::resolve(message, account.as_str());
    keys.outgoing = is_from_user(transaction, &place, keys.outgoing)?;
    let id = place.insert(transaction, message, &keys)?;
    insert_content(transaction, id, message)?;
    if let Some(html) = &message.html {
        insert_html(transaction, id, html)?;
    }
    index_message(
        transaction,
        id,
        place.account,
        &message.content.subject,
        message,
    )?;
    if place.role == role_code(FolderRole::Trash) {
        settle_deleted(transaction, place.account, &place.stamp)?;
    }
    Ok(Some(MessageId(id)))
}

/// How a message came here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Novelty {
    /// It was on the server before, or the user wrote it here.
    Known,
    /// It arrived while its folder was read, so an alert may be due.
    News,
    /// News that cannot be read; this row stands for it.
    StandIn,
}

/// What the mailbox knows about a message that comes in.
pub(super) struct Copy {
    pub account: i64,
    folder: i64,
    pub role: i64,
    pub stamp: String,
    rfc_hash: i64,
    state: MessageState,
    novelty: Novelty,
}

impl Copy {
    /// The message itself takes the place of the row that stood for it, and
    /// is as new as that one was.
    fn replace_stand_in(&mut self, connection: &Connection) -> rusqlite::Result<()> {
        if self.novelty == Novelty::StandIn {
            return Ok(());
        }
        let stood = connection
            .prepare_cached(
                "DELETE FROM messages WHERE folder = ?1 AND uid = ?2 AND is_stand_in = 1",
            )?
            .execute(params![self.folder, self.state.uid])?;
        if stood > 0 {
            self.novelty = Novelty::News;
        }
        Ok(())
    }

    fn is_known(&self, connection: &Connection) -> rusqlite::Result<bool> {
        connection
            .prepare_cached("SELECT 1 FROM messages WHERE folder = ?1 AND uid = ?2")?
            .exists(params![self.folder, self.state.uid])
    }

    fn is_adopted(&self, connection: &Connection) -> rusqlite::Result<bool> {
        if self.state.uid.is_none() {
            return Ok(false);
        }
        // One that turns up in the trash was deleted elsewhere. What was not
        // read by then stays where it stands.
        let same: Option<i64> = connection
            .prepare_cached(
                "SELECT id FROM messages WHERE account = ?1 AND stamp = ?2 AND uid IS NULL
                     AND (folder = ?3 OR (lost_at IS NOT NULL AND ?4 <> 5))
                 ORDER BY folder = ?3 DESC, id LIMIT 1",
            )?
            .query_row(
                params![self.account, self.stamp, self.folder, self.role],
                |row| row.get(0),
            )
            .optional()?;
        let local = match same {
            Some(id) => Some(id),
            // The server may have stamped its copy anew: of sent mail (1), or
            // by Gmail's number instead of a digest. Two stamps of one kind are
            // two messages that share a Message-ID, and both must be seen.
            None => connection
                .prepare_cached(
                    "SELECT id FROM messages
                     WHERE folder = ?1 AND rfc_hash = ?2 AND uid IS NULL AND lost_at IS NULL
                         AND (role = 1 OR substr(stamp, 1, 3) <> substr(?3, 1, 3))
                     ORDER BY id LIMIT 1",
                )?
                .query_row(params![self.folder, self.rfc_hash, self.stamp], |row| {
                    row.get(0)
                })
                .optional()?,
        };
        let Some(id) = local else {
            return Ok(false);
        };
        connection
            .prepare_cached(
                "UPDATE messages SET folder = ?2, role = (SELECT role FROM folders WHERE id = ?2),
                     uid = ?3, stamp = ?4, lost_at = NULL, is_renumbered = 0
                 WHERE id = ?1",
            )?
            .execute(params![id, self.folder, self.state.uid, self.stamp])?;
        Ok(true)
    }

    fn insert(
        &self,
        connection: &Connection,
        message: &IncomingMessage,
        keys: &ConversationKeys,
    ) -> rusqlite::Result<i64> {
        let id = next_at(connection, position(message, keys.outgoing))?;
        connection
            .prepare_cached(
                "INSERT INTO messages (id, account, folder, role, uid, stamp, rfc_hash, thread,
                     chat, sender, subject, preview, sent_at, arrived_at, arrival_source,
                     arrival_uncertain, seen, flagged, outgoing, has_files, stage, is_news,
                     is_stand_in)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                     ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            )?
            .execute(params![
                id,
                self.account,
                self.folder,
                self.role,
                self.state.uid,
                self.stamp,
                self.rfc_hash,
                thread_of(connection, self.account, message)?,
                chat_of(connection, self.account, id, self.role, keys)?,
                sender_number(connection, message)?,
                message.content.subject,
                preview(&message.body),
                message.sent_at.timestamp(),
                message.arrival.at.map(|date| date.timestamp()),
                source_code(message.arrival.source),
                message.arrival.is_uncertain,
                self.state.seen,
                self.state.flagged,
                keys.outgoing,
                !message.content.attachments.is_empty(),
                self.state.stage.code(),
                self.novelty != Novelty::Known,
                self.novelty == Novelty::StandIn,
            ])?;
        Ok(id)
    }
}

fn sender_number(connection: &Connection, message: &IncomingMessage) -> rusqlite::Result<i64> {
    let sender = message.content.sender();
    connection
        .prepare_cached("INSERT OR IGNORE INTO senders (email, name) VALUES (?1, ?2)")?
        .execute(params![sender.email, sender.name])?;
    connection
        .prepare_cached("SELECT id FROM senders WHERE email = ?1 AND name = ?2")?
        .query_row(params![sender.email, sender.name], |row| row.get(0))
}

/// A Message-ID as a number: 64 bits of a digest, which nobody can aim at
/// another message by accident.
pub(super) fn rfc_hash(rfc_id: &str) -> i64 {
    let digest = MessageKey::digest(rfc_id.trim().as_bytes());
    let digits = digest.get(..16).unwrap_or_default();
    u64::from_str_radix(digits, 16)
        .unwrap_or_default()
        .cast_signed()
}

pub(super) fn preview(body: &str) -> String {
    let fresh = ReplyText::split(body).fresh;
    let mut text = String::new();
    let mut length = 0;
    for word in fresh.split_whitespace() {
        length += word.chars().count() + 1;
        if length > PREVIEW_LENGTH + 1 {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}

/// The moment that `lost_at` and `used_at` count in.
pub(super) fn now() -> i64 {
    Utc::now().timestamp()
}
