//! Versions of drafts on servers.

use letter_attention::AccountId;
use letter_mail::{DraftCopies, DraftId, ServerCopy};
use rusqlite::{Connection, Row, params};

use super::super::columns::{Columns, Time};
use crate::error::WorkError;

pub(super) fn copies_of(work: &Connection, id: DraftId) -> Result<Vec<ServerCopy>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT * FROM draft_copies WHERE draft = ?1 ORDER BY changed_at, uid IS NULL, uid",
    )?;
    let copies = statement.query_map([id.0], copy_from)?;
    Ok(copies.collect::<Result<_, _>>()?)
}

pub(super) fn all_copies(work: &Connection) -> Result<Vec<DraftCopies>, WorkError> {
    let mut statement = work.prepare_cached(
        "SELECT id, discarded_at FROM drafts
         WHERE id IN (SELECT draft FROM draft_copies) ORDER BY id",
    )?;
    let drafts = statement.query_map([], |row| {
        Ok((DraftId(row.get("id")?), row.optional_time("discarded_at")?))
    })?;
    drafts
        .map(|draft| {
            let (draft, discarded_at) = draft?;
            Ok(DraftCopies {
                draft,
                discarded_at,
                copies: copies_of(work, draft)?,
            })
        })
        .collect()
}

pub(super) fn save_copy(
    work: &Connection,
    id: DraftId,
    copy: &ServerCopy,
) -> Result<(), WorkError> {
    let (validity, uid) = copy.place.unzip();
    work.execute(
        "INSERT INTO draft_copies(account, rfc_id, draft, folder, uid_validity, uid, changed_at,
             digest)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(account, rfc_id) DO UPDATE SET draft = excluded.draft,
             folder = excluded.folder, uid_validity = excluded.uid_validity, uid = excluded.uid,
             changed_at = excluded.changed_at, digest = excluded.digest",
        params![
            copy.account.as_str(),
            copy.rfc_id,
            id.0,
            copy.folder,
            validity,
            uid,
            Time(copy.changed_at),
            copy.digest,
        ],
    )?;
    if copy.place.is_some() {
        work.execute(
            "UPDATE drafts SET uploaded_at = MAX(?3, COALESCE(uploaded_at, ?3))
             WHERE id = ?1 AND account = ?2",
            params![id.0, copy.account.as_str(), Time(copy.changed_at)],
        )?;
    }
    Ok(())
}

fn copy_from(row: &Row<'_>) -> rusqlite::Result<ServerCopy> {
    let validity: Option<u32> = row.get("uid_validity")?;
    Ok(ServerCopy {
        account: AccountId::from_address(&row.get::<_, String>("account")?),
        rfc_id: row.get("rfc_id")?,
        folder: row.get("folder")?,
        place: validity.zip(row.get("uid")?),
        changed_at: row.time("changed_at")?,
        digest: row.get("digest")?,
    })
}
