use letter_accounts::AccountId;
use letter_core::MessageKey;
use rusqlite::{Connection, params};

use super::{
    MailStore,
    changes::settle_deleted,
    contents::insert_content,
    conversations::{chat_of, thread_of},
    derived::{preview, rfc_hash},
    folders::account_number,
    html::insert_html,
    ids::{next_at, position},
    later_parts::note_parts,
    own_mail::is_from_user,
    rows::{role_code, source_code, stamp_of},
    search::{Indexed, index_message},
};
use crate::domain::{
    conversation::ConversationKeys,
    error::MailError,
    folder::{FolderId, FolderRole},
    message::{IncomingMessage, MessageId, MessageState},
};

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
    let key = match state.gmail_id {
        Some(id) => MessageKey::gmail(account.clone(), id),
        None => MessageKey::of(account.clone(), &message.content),
    };
    let mut place = Copy::new(transaction, &key, folder, message, state)?;
    place.novelty = novelty;
    place.replace_stand_in(transaction)?;
    if place.is_known(transaction)? || place.is_adopted(transaction, message)? {
        return Ok(None);
    }
    let id = place.store(transaction, account, message)?;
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
    pub folder: i64,
    pub role: i64,
    pub stamp: String,
    pub rfc_hash: i64,
    pub state: MessageState,
    pub novelty: Novelty,
}

impl Copy {
    /// A copy that was on the server before.
    pub fn new(
        connection: &Connection,
        key: &MessageKey,
        folder: FolderId,
        message: &IncomingMessage,
        state: MessageState,
    ) -> rusqlite::Result<Self> {
        Ok(Self {
            account: account_number(connection, key.account())?,
            folder: folder.0,
            role: connection
                .prepare_cached("SELECT role FROM folders WHERE id = ?1")?
                .query_row([folder.0], |row| row.get(0))?,
            stamp: stamp_of(key),
            rfc_hash: rfc_hash(&message.rfc_id),
            state,
            novelty: Novelty::Known,
        })
    }

    /// Writes the message with everything that belongs to it.
    pub fn store(
        &self,
        connection: &Connection,
        account: &AccountId,
        message: &IncomingMessage,
    ) -> Result<i64, MailError> {
        let mut keys = ConversationKeys::resolve(message, account.as_str());
        keys.outgoing = is_from_user(connection, self, keys.outgoing)?;
        let id = self.insert(connection, message, &keys)?;
        insert_content(connection, id, message)?;
        if let Some(html) = &message.html {
            insert_html(connection, id, html)?;
        }
        note_parts(connection, id, &message.content, self.state.stage)?;
        let indexed = Indexed {
            account: self.account,
            subject: &message.content.subject,
            content: &message.content,
            body: &message.body,
        };
        index_message(connection, id, &indexed)?;
        Ok(id)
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
    sender_number_of(connection, &sender.email, &sender.name)
}

pub(super) fn sender_number_of(
    connection: &Connection,
    email: &str,
    name: &str,
) -> rusqlite::Result<i64> {
    connection
        .prepare_cached("INSERT OR IGNORE INTO senders (email, name) VALUES (?1, ?2)")?
        .execute([email, name])?;
    connection
        .prepare_cached("SELECT id FROM senders WHERE email = ?1 AND name = ?2")?
        .query_row([email, name], |row| row.get(0))
}
