//! What a message that comes in finds here already.

use rusqlite::{Connection, OptionalExtension, params};

use super::{
    messages::{Copy, Novelty},
    rows::source_code,
};
use crate::domain::message::IncomingMessage;

impl Copy {
    /// The message itself takes the place of the row that stood for it, and
    /// is as new as that one was.
    pub fn replace_stand_in(&mut self, connection: &Connection) -> rusqlite::Result<()> {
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

    /// The server's copy is here under this UID.
    pub fn is_known(&self, connection: &Connection) -> rusqlite::Result<bool> {
        connection
            .prepare_cached("SELECT 1 FROM messages WHERE folder = ?1 AND uid = ?2")?
            .exists(params![self.folder, self.state.uid])
    }

    /// A copy that waits for the server's takes it over.
    pub fn is_adopted(
        &self,
        connection: &Connection,
        message: &IncomingMessage,
    ) -> rusqlite::Result<bool> {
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
        // A mail that was put back from its source knows neither its marks nor
        // the server's date.
        connection
            .prepare_cached(
                "UPDATE messages SET seen = ?2, flagged = ?3, arrived_at = ?4,
                     arrival_source = ?5, arrival_uncertain = ?6
                 WHERE id = ?1 AND lost_at IS NOT NULL",
            )?
            .execute(params![
                id,
                self.state.seen,
                self.state.flagged,
                message.arrival.at.map(|date| date.timestamp()),
                source_code(message.arrival.source),
                message.arrival.is_uncertain,
            ])?;
        connection
            .prepare_cached(
                "UPDATE messages SET folder = ?2, role = (SELECT role FROM folders WHERE id = ?2),
                     uid = ?3, stamp = ?4, lost_at = NULL, is_renumbered = 0
                 WHERE id = ?1",
            )?
            .execute(params![id, self.folder, self.state.uid, self.stamp])?;
        Ok(true)
    }
}
