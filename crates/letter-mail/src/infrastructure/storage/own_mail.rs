//! Which mail the user wrote.

use letter_accounts::AccountId;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    derived::rfc_hash,
    messages::Copy,
    rows::{date_from, key_from, role_code},
};
use crate::domain::{error::MailError, folder::FolderRole, message::ThreadMember};

/// Whether a message that comes in is one the user sent.
///
/// Everything in the Sent folder is. In the inbox the sender's address alone
/// proves nothing, because anybody can write it there: such a message counts
/// as sent only when the Sent folder has it as well.
pub(super) fn is_from_user(
    connection: &Connection,
    copy: &Copy,
    names_user: bool,
) -> rusqlite::Result<bool> {
    let (inbox, sent) = (role_code(FolderRole::Inbox), role_code(FolderRole::Sent));
    if copy.role == sent {
        // The copy in the inbox was perhaps read first.
        connection
            .prepare_cached(
                "UPDATE messages SET outgoing = 1
                 WHERE account = ?1 AND stamp = ?2 AND outgoing = 0",
            )?
            .execute(params![copy.account, copy.stamp])?;
        return Ok(true);
    }
    if copy.role != inbox || !names_user {
        return Ok(names_user);
    }
    connection
        .prepare_cached(
            "SELECT 1 FROM messages WHERE account = ?1 AND stamp = ?2 AND outgoing = 1",
        )?
        .exists(params![copy.account, copy.stamp])
}

impl MailStore {
    /// The mail of the user that goes by a Message-ID, for a report that it was
    /// not delivered. Such a report often belongs to no thread.
    pub fn sent_as(
        &self,
        account: &AccountId,
        rfc_id: &str,
    ) -> Result<Option<ThreadMember>, MailError> {
        let connection = self.reader();
        let found = connection
            .prepare_cached(
                "SELECT m.stamp, m.sent_at FROM accounts a
                 CROSS JOIN thread_refs r ON r.account = a.id AND r.rfc_hash = ?2
                 CROSS JOIN messages m ON m.thread = r.thread
                 WHERE a.address = ?1 AND m.account = a.id AND m.rfc_hash = ?2
                     AND m.outgoing = 1 LIMIT 1",
            )?
            .query_row(params![account.as_str(), rfc_hash(rfc_id)], |row| {
                Ok(ThreadMember {
                    key: key_from(account.as_str(), &row.get::<_, String>(0)?)?,
                    outgoing: true,
                    sent_at: date_from(row.get(1)?),
                    is_ancestor: true,
                })
            })
            .optional()?;
        Ok(found)
    }
}
