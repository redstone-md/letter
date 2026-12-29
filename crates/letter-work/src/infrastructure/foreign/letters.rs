//! Letters of another computer. It may still send what it holds, so here they
//! only wait as drafts.

use chrono::{DateTime, Utc};
use letter_accounts::Account;
use letter_core::{AccountId, Address};
use letter_mail::Draft;
use rusqlite::Connection;

use super::super::{
    columns::{Columns, Json},
    drafts,
    early_drafts::EarlyFields,
    unsubscribed::leave_unclear,
};
use crate::error::WorkError;

const WAS_ON_ITS_WAY: &str = "it was on its way when this computer got the data";

/// Works on a file that `rebuild` made, which nobody else has open.
pub(crate) struct Letters<'a> {
    pub work: &'a Connection,
    pub accounts: &'a [Account],
}

/// A message that was not out and has no draft any more.
struct Held {
    id: i64,
    account: AccountId,
    subject: String,
    sender: String,
    recipients: Vec<String>,
    blind_copies: Vec<Address>,
    source: Option<Vec<u8>>,
}

impl Held {
    /// The source names nobody who got a blind copy, and neither does it have to
    /// be readable: who was meant stands beside it.
    fn into_draft(self) -> Draft {
        let source = self.source.as_deref().and_then(Draft::from_source);
        let mut draft = source.unwrap_or_else(|| Draft {
            to: self
                .recipients
                .iter()
                .filter(|email| !self.blind_copies.iter().any(|blind| blind.email == **email))
                .map(|email| Address::new("", email.as_str()))
                .collect(),
            subject: self.subject,
            ..Draft::default()
        });
        let is_sender = |from: &Address| from.email.eq_ignore_ascii_case(&self.sender);
        if !draft.from.as_ref().is_some_and(is_sender) {
            draft.from = Some(Address::new("", self.sender));
        }
        draft.bcc = self.blind_copies;
        draft
    }
}

impl Letters<'_> {
    /// Leaves nothing behind that this computer would send or carry out.
    /// Returns the names of the files that early drafts only pointed to.
    pub fn bring_to_rest(&self, now: DateTime<Utc>) -> Result<Vec<String>, WorkError> {
        self.work.execute_batch(
            // Drafts that were held, so that one of them that went out here
            // does not come back as a draft.
            "PRAGMA foreign_keys = ON;
             CREATE TABLE queued(draft INTEGER PRIMARY KEY, rfc_id TEXT NOT NULL,
                 may_be_out INTEGER NOT NULL, planned_at INTEGER, planned_zone TEXT);
             DELETE FROM drafts WHERE id IN (SELECT draft FROM outbox WHERE state = 'sent');
             DELETE FROM outbox WHERE state <> 'sent'
                 AND draft IN (SELECT id FROM drafts WHERE discarded_at IS NOT NULL);
             DELETE FROM drafts WHERE discarded_at IS NOT NULL;
             INSERT INTO queued SELECT draft, rfc_id, state IN ('sending', 'unclear'),
                     planned_at, planned_zone
                 FROM outbox WHERE state <> 'sent' AND draft IS NOT NULL;
             UPDATE drafts SET uploaded_at = NULL WHERE id IN (SELECT draft FROM queued);",
        )?;
        self.bring_wishes_to_rest(now)?;
        for held in self.without_draft()? {
            let (message, account) = (held.id, held.account.clone());
            let id = drafts::insert(self.work, now, &account, None, &held.into_draft())?;
            self.work.execute(
                "INSERT INTO queued SELECT ?1, rfc_id, state IN ('sending', 'unclear'),
                     planned_at, planned_zone
                 FROM outbox WHERE id = ?2",
                [id.0, message],
            )?;
        }
        self.work.execute_batch(
            // The other computer files the copy of what it sent. Neither that
            // source nor the place of a draft may lead this one to a mailbox:
            // a copy is found again by its Message-ID and its digest.
            "DELETE FROM outbox WHERE state <> 'sent';
             UPDATE outbox SET follow_up = NULL, filing = 'done', raw = NULL;
             UPDATE draft_copies SET uid_validity = NULL, uid = NULL;
             UPDATE steps SET state = 'cancelled' WHERE state IN ('prepared', 'waiting', 'sent');
             UPDATE jobs SET state = CASE WHEN done + refused + elsewhere + ambiguous > 0
                     THEN 'done' ELSE 'cancelled' END
                 WHERE state IN ('waiting', 'running');
             UPDATE jobs SET is_told = 1, is_paused = 0, hold_until = NULL;",
        )?;
        self.adopt_early()
    }

    /// The other computer still leaves the newsletters it was asked to leave.
    /// Here nothing goes out before the user says so once more. A letter that was
    /// written to a list is no draft either: it would be written again.
    fn bring_wishes_to_rest(&self, now: DateTime<Utc>) -> Result<(), WorkError> {
        self.work.execute_batch(
            "CREATE TEMP TABLE to_lists AS
                 SELECT o.id AS letter, u.id AS wish, o.state IN ('sending', 'unclear') AS may_be_out
                 FROM unsubscribed u JOIN outbox o ON o.id = u.result ->> '$.written'
                 WHERE o.state <> 'sent';
             UPDATE unsubscribed SET state = 'working'
                 WHERE id IN (SELECT wish FROM to_lists WHERE may_be_out);",
        )?;
        leave_unclear(self.work, now, WAS_ON_ITS_WAY)?;
        self.work.execute_batch(
            "UPDATE unsubscribed SET state = 'asking', attempts = 0, result = NULL,
                     ended_at = NULL, wrote_again_at = NULL
                 WHERE state = 'held' OR id IN (SELECT wish FROM to_lists WHERE NOT may_be_out);
             DELETE FROM outbox WHERE id IN (SELECT letter FROM to_lists);
             DROP TABLE to_lists;",
        )?;
        Ok(())
    }

    fn without_draft(&self) -> Result<Vec<Held>, WorkError> {
        let mut statement = self
            .work
            .prepare("SELECT * FROM outbox WHERE state <> 'sent' AND draft IS NULL ORDER BY id")?;
        let held = statement.query_map([], |row| {
            let Json(recipients) = row.get("recipients")?;
            let Json(blind_copies) = row.get("blind_copies")?;
            Ok(Held {
                id: row.get("id")?,
                account: AccountId::from_address(&row.get::<_, String>("account")?),
                subject: row.get("subject")?,
                sender: row.get("sender")?,
                recipients,
                blind_copies,
                source: row.get("raw")?,
            })
        })?;
        Ok(held.collect::<Result<_, _>>()?)
    }

    /// The files are named by a path, and a path from elsewhere is never opened.
    fn adopt_early(&self) -> Result<Vec<String>, WorkError> {
        let mut statement = self
            .work
            .prepare("SELECT changed, content FROM early_drafts ORDER BY changed")?;
        let early = statement
            .query_map([], |row| {
                let Json(fields) = row.get::<_, Json<EarlyFields>>("content")?;
                Ok((row.time("changed")?, fields))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut files = Vec::new();
        for (changed_at, fields) in early {
            let is_own = |account: &&Account| account.identity_of(&fields.from).is_some();
            let owner = self.accounts.iter().find(is_own).or(self.accounts.first());
            let owner = owner.map_or_else(
                || AccountId::from_address(&fields.from),
                |account| account.id.clone(),
            );
            files.extend(
                fields
                    .files
                    .iter()
                    .map(|path| name_in(&path.to_string_lossy())),
            );
            let draft = Draft {
                from: Address::parse_list(&fields.from).into_iter().next(),
                to: Address::parse_list(&fields.to),
                cc: Address::parse_list(&fields.cc),
                subject: fields.subject,
                body: fields.body,
                ..Draft::default()
            };
            drafts::insert(self.work, changed_at, &owner, None, &draft)?;
        }
        self.work.execute("DELETE FROM early_drafts", [])?;
        Ok(files)
    }
}

/// The last part of a path of any system.
pub(crate) fn name_in(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next();
    name.unwrap_or_default().to_owned()
}
