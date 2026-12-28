//! Files and pictures of a draft, compared before they are written again.

use letter_mail::{DraftFile, DraftId};
use rusqlite::{Connection, params};

use super::super::columns::{Columns, Word};
use crate::error::WorkError;

pub(super) fn read_files(work: &Connection, id: DraftId) -> Result<Vec<DraftFile>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT role, name, data FROM draft_files WHERE draft = ?1 ORDER BY position",
    )?;
    let files = statement.query_map([id.0], |row| {
        Ok(DraftFile {
            role: row.word("role")?,
            name: row.get("name")?,
            data: row.get("data")?,
        })
    })?;
    Ok(files.collect::<Result<_, _>>()?)
}

/// False when the same files stand there already.
pub(super) fn replace_files(
    work: &Connection,
    id: DraftId,
    files: &[DraftFile],
) -> Result<bool, WorkError> {
    if read_files(work, id)? == files {
        return Ok(false);
    }
    work.execute("DELETE FROM draft_files WHERE draft = ?1", [id.0])?;
    let mut insert = work.prepare_cached(
        "INSERT INTO draft_files(draft, position, role, name, data) VALUES(?1, ?2, ?3, ?4, ?5)",
    )?;
    for (position, file) in (0_i64..).zip(files) {
        insert.execute(params![
            id.0,
            position,
            Word(file.role),
            file.name,
            file.data
        ])?;
    }
    Ok(true)
}
