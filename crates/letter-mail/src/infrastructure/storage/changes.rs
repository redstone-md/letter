use std::collections::HashMap;

use chrono::TimeDelta;
use letter_core::Place;
use rusqlite::{Connection, OptionalExtension, params};

use super::{MailStore, derived::now};
use crate::domain::{error::MailError, folder::FolderId, message::MessageId};

/// Settled mail that the server lost disappears here with its kept copy, so
/// many days after both happened.
const SETTLED_STAYS: TimeDelta = TimeDelta::days(30);

/// So many messages are compared before other writers get their turn.
const COMPARED_AT_ONCE: usize = 2000;

impl MailStore {
    pub fn set_seen(&self, id: MessageId, seen: bool) -> Result<(), MailError> {
        self.writer()
            .prepare_cached("UPDATE messages SET seen = ?2 WHERE id = ?1")?
            .execute(params![id.0, seen])?;
        Ok(())
    }

    pub fn set_flagged(&self, id: MessageId, flagged: bool) -> Result<(), MailError> {
        self.writer()
            .prepare_cached("UPDATE messages SET flagged = ?2 WHERE id = ?1")?
            .execute(params![id.0, flagged])?;
        Ok(())
    }

    /// Moves the local copy. Its UID is assigned when the target folder syncs.
    ///
    /// When a synchronisation was faster and has stored the server's copy in
    /// the target folder already, that one takes the place of this one.
    pub fn move_message(&self, id: MessageId, target: FolderId) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let overtaken = transaction.execute(
            "DELETE FROM messages WHERE id = ?1 AND folder <> ?2 AND EXISTS (
                 SELECT 1 FROM messages o WHERE o.account = messages.account
                 AND o.stamp = messages.stamp AND o.folder = ?2 AND o.uid IS NOT NULL)",
            params![id.0, target.0],
        )?;
        if overtaken > 0 {
            transaction.commit()?;
            return Ok(());
        }
        transaction.execute(
            "UPDATE messages SET folder = ?2, uid = NULL,
                 role = (SELECT role FROM folders WHERE id = ?2) WHERE id = ?1",
            params![id.0, target.0],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// UIDs known in a folder, in ascending order. Those of messages that were
    /// moved away here count until the server has heard of it, or they would
    /// be read once more.
    pub fn known_uids(&self, folder: FolderId) -> Result<Vec<u32>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT uid FROM messages WHERE folder = ?1 AND uid IS NOT NULL ORDER BY uid",
        )?;
        let mut uids: Vec<u32> = statement
            .query_map([folder.0], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let leaving = self.leaving(folder);
        if !leaving.is_empty() {
            uids.extend(leaving);
            uids.sort_unstable();
            uids.dedup();
        }
        Ok(uids)
    }

    /// Applies the server's flags and drops messages the server no longer has.
    /// `known` limits the change to the UIDs that were asked about.
    ///
    /// Flags that were changed here and did not reach the server yet stay.
    ///
    /// A received message whose place outlives the server stays without a UID,
    /// unless another folder still holds a copy.
    pub fn reconcile_flags(
        &self,
        folder: FolderId,
        known: &[u32],
        remote: &HashMap<u32, (bool, bool)>,
    ) -> Result<(), MailError> {
        for uids in known.chunks(COMPARED_AT_ONCE) {
            let mut connection = self.writer();
            let transaction = connection.transaction()?;
            let newer = self.marked_here(&transaction, folder, uids, remote)?;
            compare(&transaction, folder, uids, remote, &newer)?;
            transaction.commit()?;
        }
        Ok(forget_settled(&self.writer(), folder)?)
    }
}

fn compare(
    connection: &Connection,
    folder: FolderId,
    known: &[u32],
    remote: &HashMap<u32, (bool, bool)>,
    newer_here: &[u32],
) -> rusqlite::Result<()> {
    let mut update = connection.prepare_cached(
        "UPDATE messages SET seen = ?3, flagged = ?4
         WHERE folder = ?1 AND uid = ?2 AND (seen <> ?3 OR flagged <> ?4)",
    )?;
    let mut find =
        connection.prepare_cached("SELECT id FROM messages WHERE folder = ?1 AND uid = ?2")?;
    for uid in known {
        if let Some((seen, flagged)) = remote.get(uid) {
            if !newer_here.contains(uid) {
                update.execute(params![folder.0, uid, seen, flagged])?;
            }
        } else if let Some(id) = find
            .query_row(params![folder.0, uid], |row| row.get(0))
            .optional()?
        {
            lose(connection, id, Loss::Deleted)?;
        }
    }
    Ok(())
}

/// How the server's copy went away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Loss {
    /// Another program or the provider deleted it.
    Deleted,
    /// It is there, but no longer goes by its UID.
    Renumbered,
}

/// The server no longer has this copy, or no longer calls it by its UID.
///
/// A copy in the trash does not count as one: the message was deleted
/// elsewhere, and the user has to hear of it while it was not read.
pub(super) fn lose(connection: &Connection, id: i64, loss: Loss) -> rusqlite::Result<()> {
    let (place, stands_alone): (i64, bool) = connection
        .prepare_cached(
            "SELECT place, outgoing = 0 AND role NOT IN (2, 5) AND NOT EXISTS (
                 SELECT 1 FROM messages o WHERE o.account = m.account AND o.stamp = m.stamp
                 AND o.id <> m.id AND o.uid IS NOT NULL AND o.role <> 5)
             FROM messages m WHERE id = ?1",
        )?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let is_settled = loss == Loss::Deleted && was_read_unclear(connection, id)?;
    if stands_alone && !is_settled && Place::from_code(place).outlives_server() {
        connection
            .prepare_cached(
                "UPDATE messages SET uid = NULL, lost_at = ?2, is_renumbered = 0 WHERE id = ?1",
            )?
            .execute(params![id, now()])?;
    } else {
        connection
            .prepare_cached("DELETE FROM messages WHERE id = ?1")?
            .execute([id])?;
    }
    Ok(())
}

/// Whoever read an undecided message and then deleted it has decided. Of a
/// case, that says nothing: it stays open.
fn was_read_unclear(connection: &Connection, id: i64) -> rusqlite::Result<bool> {
    connection
        .prepare_cached(
            "SELECT m.place = 1 AND (m.seen = 1 OR EXISTS (
                 SELECT 1 FROM messages o WHERE o.account = m.account AND o.stamp = m.stamp
                 AND o.role = 5 AND o.seen = 1))
             FROM messages m WHERE id = ?1",
        )?
        .query_row([id], |row| row.get(0))
}

/// The copy in the trash may tell only later that the message was read.
pub(super) fn settle_deleted(
    connection: &Connection,
    account: i64,
    stamp: &str,
) -> rusqlite::Result<()> {
    let lost: Vec<i64> = connection
        .prepare_cached(
            "SELECT id FROM messages WHERE account = ?1 AND stamp = ?2
                 AND uid IS NULL AND lost_at IS NOT NULL",
        )?
        .query_map(params![account, stamp], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for id in lost {
        if was_read_unclear(connection, id)? {
            connection
                .prepare_cached("DELETE FROM messages WHERE id = ?1")?
                .execute([id])?;
        }
    }
    Ok(())
}

fn forget_settled(connection: &Connection, folder: FolderId) -> rusqlite::Result<()> {
    let settled: Vec<i64> = connection
        .prepare_cached(
            "SELECT id, place FROM messages
             WHERE folder = ?1 AND uid IS NULL AND lost_at > 0 AND lost_at < ?2",
        )?
        .query_map(
            params![folder.0, now() - SETTLED_STAYS.num_seconds()],
            |row| Ok((row.get(0)?, Place::from_code(row.get(1)?))),
        )?
        .filter_map(|row| match row {
            Ok((_, place)) if place.outlives_server() => None,
            row => Some(row.map(|(id, _)| id)),
        })
        .collect::<Result<_, _>>()?;
    let mut delete = connection.prepare_cached("DELETE FROM messages WHERE id = ?1")?;
    for id in settled {
        delete.execute([id])?;
    }
    Ok(())
}
