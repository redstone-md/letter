//! `KeptCopies`, compressed.

use std::io::{self, Read, Write};

use chrono::{DateTime, Utc};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use letter_attention::{KeptCopies, KeptCopy, MessageKey, PortError};
use rusqlite::{OptionalExtension, params};

use super::columns::{Columns, Time};
use crate::store::WorkStore;

/// More than any mail that servers take, and little enough to be read into the
/// memory at once.
pub(super) const LARGEST: u64 = 64 * 1024 * 1024;

impl KeptCopies for WorkStore {
    fn keep(&self, copy: &KeptCopy) -> Result<(), PortError> {
        if copy.source.len() as u64 > LARGEST {
            return Err(PortError::unavailable(too_large()));
        }
        let is_enough = self.read(|work| {
            let standing: Option<(bool, i64)> = work
                .query_row(
                    "SELECT is_complete, size FROM kept WHERE message = ?1",
                    [copy.key.to_string()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            Ok(standing.is_some_and(|standing| standing >= (copy.is_complete, size(copy))))
        })?;
        if is_enough && self.put(copy, None)? {
            return Ok(());
        }
        // Compressed before the write begins, so that others do not wait.
        let source = compress(&copy.source).map_err(PortError::unavailable)?;
        self.put(copy, Some(&source))?;
        Ok(())
    }

    fn copy(&self, key: &MessageKey) -> Result<Option<KeptCopy>, PortError> {
        let found = self.read(|work| {
            Ok(work
                .query_row(
                    "SELECT is_complete, server_deletes_at, source FROM kept WHERE message = ?1",
                    [key.to_string()],
                    |row| {
                        let source: Vec<u8> = row.get("source")?;
                        Ok((
                            source,
                            row.get("is_complete")?,
                            row.optional_time("server_deletes_at")?,
                        ))
                    },
                )
                .optional()?)
        })?;
        found
            .map(|(source, is_complete, server_deletes_at)| {
                Ok(KeptCopy {
                    key: key.clone(),
                    source: expand(&source).map_err(PortError::unavailable)?,
                    is_complete,
                    server_deletes_at,
                })
            })
            .transpose()
    }

    fn has(&self, key: &MessageKey) -> Result<bool, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached("SELECT EXISTS(SELECT 1 FROM kept WHERE message = ?1)")?
                .query_row([key.to_string()], |row| row.get(0))?)
        })
    }

    fn release_at(&self, key: &MessageKey, date: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE kept SET release_at = ?2 WHERE message = ?1",
                params![key.to_string(), Time(date)],
            )?;
            Ok(())
        })
    }

    fn clean_up(&self, now: DateTime<Utc>) -> Result<usize, PortError> {
        self.write(|work| Ok(work.execute("DELETE FROM kept WHERE release_at <= ?1", [Time(now)])?))
    }

    /// Copies with a planned release are left out: their item is settled, so
    /// nothing has to be saved from the server any more.
    fn vanishing_before(&self, date: DateTime<Utc>) -> Result<Vec<MessageKey>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT message FROM kept WHERE server_deletes_at < ?1 AND release_at IS NULL
                 ORDER BY server_deletes_at, id",
            )?;
            let keys = statement.query_map([Time(date)], |row| row.key("message"))?;
            Ok(keys.collect::<Result<_, _>>()?)
        })
    }
}

impl WorkStore {
    /// The mails whose copy has no planned release.
    pub fn undecided_copies(&self) -> Result<Vec<MessageKey>, PortError> {
        self.read(|work| {
            let mut statement =
                work.prepare_cached("SELECT message FROM kept WHERE release_at IS NULL")?;
            let keys = statement.query_map([], |row| row.key("message"))?;
            Ok(keys.collect::<Result<_, _>>()?)
        })
    }

    /// Writes a source unless a better one stands, and cancels the release.
    /// False when nothing is there afterwards: without a source, the standing
    /// copy may have been let go since it was looked at.
    fn put(&self, copy: &KeptCopy, source: Option<&[u8]>) -> Result<bool, PortError> {
        let message = copy.key.to_string();
        self.write(|work| {
            if let Some(source) = source {
                work.execute(
                    "INSERT INTO kept(message, size, is_complete, source) VALUES(?1, ?2, ?3, ?4)
                     ON CONFLICT(message) DO UPDATE SET size = excluded.size,
                         is_complete = excluded.is_complete, source = excluded.source
                     WHERE (excluded.is_complete, excluded.size) > (is_complete, size)",
                    params![message, size(copy), copy.is_complete, source],
                )?;
            }
            let changed = work.execute(
                "UPDATE kept SET release_at = NULL, server_deletes_at = ?2 WHERE message = ?1",
                params![message, copy.server_deletes_at.map(Time)],
            )?;
            Ok(changed > 0)
        })
    }
}

fn size(copy: &KeptCopy) -> i64 {
    i64::try_from(copy.source.len()).unwrap_or(i64::MAX)
}

fn compress(source: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(source)?;
    encoder.finish()
}

fn expand(source: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ZlibDecoder::new(source)
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LARGEST {
        return Err(too_large());
    }
    Ok(bytes)
}

fn too_large() -> io::Error {
    io::Error::new(io::ErrorKind::FileTooLarge, "a kept mail is too large")
}
