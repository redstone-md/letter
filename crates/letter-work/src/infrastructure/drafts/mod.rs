//! Unfinished mail and its copies: `DraftStore`.

mod copies;
mod files;
mod rows;

use chrono::{DateTime, Utc};
use letter_attention::{AccountId, MessageKey, PortError};
use letter_mail::{
    Draft, DraftCopies, DraftFile, DraftId, DraftStore, DraftSummary, ServerCopy, StoredDraft,
    WaitingDraft,
};
use rusqlite::{Connection, OptionalExtension, params};

use self::{
    copies::{all_copies, copies_of, save_copy},
    files::{read_files, replace_files},
    rows::{Fields, StoredRow, summary_from},
};
use super::columns::{Columns, Time};
use crate::{error::WorkError, store::WorkStore};

impl DraftStore for WorkStore {
    fn create(
        &self,
        at: DateTime<Utc>,
        account: &AccountId,
        answers: Option<&MessageKey>,
        draft: &Draft,
    ) -> Result<DraftId, PortError> {
        self.write(|work| insert(work, at, account, answers, draft))
    }

    fn adopt(
        &self,
        at: DateTime<Utc>,
        account: &AccountId,
        answers: Option<&MessageKey>,
        draft: &Draft,
        copy: Option<&ServerCopy>,
    ) -> Result<DraftId, PortError> {
        self.write(|work| {
            let id = insert(work, at, account, answers, draft)?;
            work.execute(
                "UPDATE drafts SET uploaded_at = changed_at WHERE id = ?1",
                [id.0],
            )?;
            if let Some(copy) = copy {
                save_copy(work, id, copy)?;
            }
            Ok(id)
        })
    }

    fn save(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        account: &AccountId,
        draft: &Draft,
    ) -> Result<(), PortError> {
        self.write(|work| {
            let is_changed = Fields::of(account, draft).update(work, id, at)?;
            if is_changed {
                return Ok(());
            }
            exists(work, id)
        })
    }

    fn save_files(
        &self,
        id: DraftId,
        at: DateTime<Utc>,
        files: &[DraftFile],
    ) -> Result<(), PortError> {
        self.write(|work| {
            exists(work, id)?;
            if replace_files(work, id, files)? {
                work.execute(
                    "UPDATE drafts SET changed_at = MAX(?2, changed_at + 1) WHERE id = ?1",
                    params![id.0, Time(at)],
                )?;
            }
            Ok(())
        })
    }

    fn draft(&self, id: DraftId) -> Result<Option<StoredDraft>, PortError> {
        self.read(|work| {
            let row = work
                .prepare_cached("SELECT * FROM drafts WHERE id = ?1")?
                .query_row([id.0], StoredRow::read)
                .optional()?;
            let Some(row) = row else {
                return Ok(None);
            };
            let files = read_files(work, id)?;
            Ok(Some(row.into_draft(id, files, copies_of(work, id)?)))
        })
    }

    fn drafts(&self) -> Result<Vec<DraftSummary>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT id, account, answers, changed_at, to_whom, cc, bcc, subject,
                     substr(body, 1, 1000) AS beginning,
                     NOT EXISTS(SELECT 1 FROM draft_copies c
                                WHERE c.draft = d.id AND c.uid IS NOT NULL) AS is_only_here,
                     EXISTS(SELECT 1 FROM draft_files f WHERE f.draft = d.id
                            AND f.role IN ('attached', 'original_message')) AS has_files
                 FROM drafts d WHERE discarded_at IS NULL ORDER BY changed_at DESC, id DESC",
            )?;
            let drafts = statement.query_map([], summary_from)?;
            Ok(drafts.collect::<Result<_, _>>()?)
        })
    }

    fn answering(&self, message: &MessageKey) -> Result<Option<DraftId>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached(
                    "SELECT id FROM drafts WHERE answers = ?1 AND discarded_at IS NULL
                     ORDER BY changed_at DESC, id DESC LIMIT 1",
                )?
                .query_row([message.to_string()], |row| row.get(0).map(DraftId))
                .optional()?)
        })
    }

    fn waiting(&self, account: &AccountId) -> Result<Vec<WaitingDraft>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT id, changed_at FROM drafts d
                 WHERE discarded_at IS NULL AND account = ?1
                   AND CASE WHEN uploaded_at IS NOT NULL THEN uploaded_at < changed_at
                       ELSE to_whom <> '[]' OR cc <> '[]' OR bcc <> '[]' OR subject <> ''
                           OR trim(body, char(9, 10, 13, 32)) <> '' OR html IS NOT NULL
                           OR original_kind IS NOT NULL
                           OR EXISTS(SELECT 1 FROM draft_files f WHERE f.draft = d.id) END
                 ORDER BY changed_at, id",
            )?;
            let waiting = statement.query_map([account.as_str()], |row| {
                Ok(WaitingDraft {
                    id: DraftId(row.get("id")?),
                    changed_at: row.time("changed_at")?,
                })
            })?;
            Ok(waiting.collect::<Result<_, _>>()?)
        })
    }

    fn copies(&self) -> Result<Vec<DraftCopies>, PortError> {
        self.read(all_copies)
    }

    fn save_copy(&self, id: DraftId, copy: &ServerCopy) -> Result<(), PortError> {
        self.write(|work| {
            exists(work, id)?;
            save_copy(work, id, copy)
        })
    }

    fn remove_copy(&self, account: &AccountId, rfc_id: &str) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "DELETE FROM draft_copies WHERE account = ?1 AND rfc_id = ?2",
                params![account.as_str(), rfc_id],
            )?;
            Ok(())
        })
    }

    fn discard(&self, id: DraftId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE drafts SET discarded_at = ?2 WHERE id = ?1 AND discarded_at IS NULL",
                params![id.0, Time(at)],
            )?;
            Ok(())
        })
    }

    fn restore(&self, id: DraftId) -> Result<bool, PortError> {
        self.write(|work| {
            // Its copies may have been removed because it was discarded, or are
            // being removed right now, so it has to go up again.
            work.execute(
                "UPDATE drafts SET discarded_at = NULL, uploaded_at = NULL
                 WHERE id = ?1 AND discarded_at IS NOT NULL",
                [id.0],
            )?;
            Ok(work
                .prepare_cached("SELECT EXISTS(SELECT 1 FROM drafts WHERE id = ?1)")?
                .query_row([id.0], |row| row.get(0))?)
        })
    }

    fn clean_up(
        &self,
        settled: DateTime<Utc>,
        abandoned: DateTime<Utc>,
    ) -> Result<usize, PortError> {
        const GONE: &str = "discarded_at < ?2 OR (discarded_at < ?1
            AND NOT EXISTS(SELECT 1 FROM draft_copies WHERE draft = drafts.id))";
        self.write(|work| {
            let dates = params![Time(settled), Time(abandoned)];
            // Without its draft an unclear message would be asked about again.
            let letters = format!(
                "DELETE FROM outbox WHERE state = 'unclear'
                     AND draft IN (SELECT id FROM drafts WHERE {GONE})"
            );
            work.execute(&letters, dates)?;
            Ok(work.execute(&format!("DELETE FROM drafts WHERE {GONE}"), dates)?)
        })
    }
}

pub(super) fn insert(
    work: &Connection,
    at: DateTime<Utc>,
    account: &AccountId,
    answers: Option<&MessageKey>,
    draft: &Draft,
) -> Result<DraftId, WorkError> {
    let id = Fields::of(account, draft).insert(work, at, answers)?;
    replace_files(work, id, &draft.clone().take_files())?;
    Ok(id)
}

fn exists(work: &Connection, id: DraftId) -> Result<(), WorkError> {
    work.prepare_cached("SELECT 1 FROM drafts WHERE id = ?1")?
        .exists([id.0])?
        .then_some(())
        .ok_or_else(|| WorkError::NotFound(format!("draft {}", id.0)))
}
