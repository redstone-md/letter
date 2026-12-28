use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use rusqlite::params;

use super::MailStore;
use crate::domain::{
    error::MailError,
    folder::FolderId,
    health::{FolderCoverage, RemoteCounts},
    message::ReadStage,
};

impl MailStore {
    /// Records what the server said about a folder.
    pub fn save_remote_counts(
        &self,
        folder: FolderId,
        counts: &RemoteCounts,
    ) -> Result<(), MailError> {
        self.connection().execute(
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

    /// Every folder of an account against its server.
    pub fn coverage(&self, account: &AccountId) -> Result<Vec<FolderCoverage>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT f.id, f.remote_total, f.remote_unseen, f.uid_next, f.modseq, f.compared_at,
                 COUNT(m.id), COALESCE(SUM(m.stage = ?2), 0), MIN(m.sent_at)
             FROM folders f LEFT JOIN messages m ON m.folder = f.id AND m.uid IS NOT NULL
             WHERE f.account = ?1 GROUP BY f.id ORDER BY f.id",
        )?;
        let date = |seconds: Option<i64>| -> Option<DateTime<Utc>> {
            DateTime::from_timestamp(seconds?, 0)
        };
        let folders = statement
            .query_map(
                params![account.as_str(), ReadStage::Headers.code()],
                |row| {
                    let number = |index| row.get::<_, i64>(index).map(i64::cast_unsigned);
                    Ok(FolderCoverage {
                        folder: FolderId(row.get(0)?),
                        remote: RemoteCounts {
                            total: number(1)?,
                            unseen: number(2)?,
                            uid_next: row.get(3)?,
                            modseq: number(4)?,
                            compared_at: date(row.get(5)?),
                        },
                        local: number(6)?,
                        without_text: number(7)?,
                        oldest: date(row.get(8)?),
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(folders)
    }

    /// UIDs of messages with nothing but headers, newest first.
    pub fn without_text(&self, folder: FolderId, limit: usize) -> Result<Vec<u32>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT uid FROM messages WHERE folder = ?1 AND stage = ?2 AND uid IS NOT NULL
             ORDER BY sent_at DESC, id DESC LIMIT ?3",
        )?;
        let uids = statement
            .query_map(
                params![folder.0, ReadStage::Headers.code(), limit as i64],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(uids)
    }

    /// The message with this UID, for a reading that continues an earlier one.
    pub fn id_of_uid(
        &self,
        folder: FolderId,
        uid: u32,
    ) -> Result<Option<crate::MessageId>, MailError> {
        let connection = self.connection();
        let mut statement =
            connection.prepare_cached("SELECT id FROM messages WHERE folder = ?1 AND uid = ?2")?;
        let mut rows = statement.query(params![folder.0, uid])?;
        Ok(match rows.next()? {
            Some(row) => Some(crate::MessageId(row.get(0)?)),
            None => None,
        })
    }
}
