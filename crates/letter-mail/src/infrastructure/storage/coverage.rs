use chrono::DateTime;
use letter_accounts::AccountId;
use rusqlite::params;

use super::{MailStore, ids::date_of};
use crate::domain::{
    error::MailError,
    folder::FolderId,
    health::{FolderCoverage, RemoteCounts},
    message::{Message, MessageId},
};

impl MailStore {
    /// Records what the server said about a folder.
    pub fn save_remote_counts(
        &self,
        folder: FolderId,
        counts: &RemoteCounts,
    ) -> Result<(), MailError> {
        self.writer().execute(
            "UPDATE folders SET remote_total = ?2, remote_unseen = ?3, uid_next = ?4,
                 modseq = ?5, compared_at = ?6 WHERE id = ?1",
            params![
                folder.0,
                counts.total.cast_signed(),
                counts.unseen.cast_signed(),
                counts.uid_next,
                counts.modseq.cast_signed(),
                counts.compared_at.map(|date| date.timestamp()),
            ],
        )?;
        Ok(())
    }

    /// The next synchronisation reads mail of this folder that the server has
    /// and that is not here, instead of an hour later.
    pub(crate) fn look_for_missing(&self, folder: FolderId) -> Result<(), MailError> {
        self.writer()
            .prepare_cached("UPDATE folders SET compared_at = NULL WHERE id = ?1")?
            .execute([folder.0])?;
        Ok(())
    }

    /// The next synchronisation asks for all flags, not only for new ones.
    pub(crate) fn doubt_flags(&self, folder: FolderId) -> Result<(), MailError> {
        self.writer()
            .prepare_cached("UPDATE folders SET modseq = MIN(modseq, 1) WHERE id = ?1")?
            .execute([folder.0])?;
        Ok(())
    }

    /// Every folder of an account against its server.
    pub fn coverage(&self, account: &AccountId) -> Result<Vec<FolderCoverage>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT f.id, f.remote_total, f.remote_unseen, f.uid_next, f.modseq, f.compared_at,
                 f.synced, f.without_text, (
                     SELECT m.id FROM messages m WHERE m.folder = f.id AND m.uid IS NOT NULL
                     ORDER BY m.id LIMIT 1)
             FROM folders f JOIN accounts a ON a.id = f.account
             WHERE a.address = ?1 ORDER BY f.id",
        )?;
        let folders = statement
            .query_map([account.as_str()], |row| {
                let number = |index| row.get::<_, i64>(index).map(i64::cast_unsigned);
                let compared_at: Option<i64> = row.get(5)?;
                Ok(FolderCoverage {
                    folder: FolderId(row.get(0)?),
                    remote: RemoteCounts {
                        total: number(1)?,
                        unseen: number(2)?,
                        uid_next: row.get(3)?,
                        modseq: number(4)?,
                        compared_at: compared_at
                            .and_then(|seconds| DateTime::from_timestamp(seconds, 0)),
                    },
                    local: number(6)?,
                    without_text: number(7)?,
                    oldest: row.get::<_, Option<i64>>(8)?.and_then(date_of),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(folders)
    }

    /// UIDs of messages with nothing but headers, newest first.
    pub fn without_text(&self, folder: FolderId, limit: usize) -> Result<Vec<u32>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT uid FROM messages WHERE folder = ?1 AND stage = 0 AND uid IS NOT NULL
             ORDER BY id DESC LIMIT ?2",
        )?;
        let uids = statement
            .query_map(params![folder.0, limit as i64], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(uids)
    }

    /// Whether a message that was read before still stands where it stood. The
    /// id alone does not tell: a folder that is read again gives its messages new UIDs.
    pub fn still_holds(&self, message: &Message) -> Result<bool, MailError> {
        match self.message(message.id) {
            Ok(now) => Ok(now.key == message.key
                && now.folder == message.folder
                && now.state.uid == message.state.uid),
            Err(MailError::MessageNotFound(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Whether the server no longer has this message, which stays here because
    /// it may still be needed. False while the server was not asked.
    pub fn is_lost(&self, id: MessageId) -> Result<bool, MailError> {
        let connection = self.reader();
        let mut statement = connection
            .prepare_cached("SELECT COALESCE(lost_at, 0) > 0 FROM messages WHERE id = ?1")?;
        let mut rows = statement.query([id.0])?;
        let row = rows.next()?.ok_or(MailError::MessageNotFound(id.0))?;
        Ok(row.get(0)?)
    }

    /// The message with this UID, for a reading that continues an earlier one.
    pub fn id_of_uid(&self, folder: FolderId, uid: u32) -> Result<Option<MessageId>, MailError> {
        let connection = self.reader();
        let mut statement =
            connection.prepare_cached("SELECT id FROM messages WHERE folder = ?1 AND uid = ?2")?;
        let mut rows = statement.query(params![folder.0, uid])?;
        Ok(match rows.next()? {
            Some(row) => Some(MessageId(row.get(0)?)),
            None => None,
        })
    }
}
