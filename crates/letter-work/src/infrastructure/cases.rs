//! The cases of `Ledger`: reading them, and what the user does to them.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AccountId, AlertState, Case, CaseDraft, CaseId, CaseState, ClosedBy, MessageKey, OwnObject,
    Party, PortError, ReturnItem,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use super::{
    columns::{Columns, Json, Lenient, Time, Word},
    names::Names,
    organisations::read_object,
    returns::item_name,
};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT id, party, who, title, account, due, has_countdown, consequence,
    answer_way, case_number, matter, invitation, reasons, state, opened_at, closed_at, closed_by,
    is_said_closed FROM cases";

/// Clocks of servers differ by less.
const SAME_MOMENT: TimeDelta = TimeDelta::minutes(5);

pub(super) struct Cases<'a>(pub &'a Connection);

impl Cases<'_> {
    pub fn get(&self, id: CaseId) -> Result<Option<Case>, WorkError> {
        self.one("id = ?1", [id.0])
    }

    pub fn id_of(&self, message: &MessageKey) -> Result<Option<CaseId>, WorkError> {
        Ok(self
            .0
            .prepare_cached("SELECT case_id FROM case_messages WHERE message = ?1")?
            .query_row([message.to_string()], |row| row.get(0).map(CaseId))
            .optional()?)
    }

    pub fn of(&self, message: &MessageKey) -> Result<Option<Case>, WorkError> {
        match self.id_of(message)? {
            Some(id) => self.get(id),
            None => Ok(None),
        }
    }

    /// See `Ledger::is_answered_here`. A copy with a new name has the date at
    /// which the letter was written or went out.
    pub fn is_answered_here(
        &self,
        case: CaseId,
        message_id: Option<&str>,
        at: DateTime<Utc>,
    ) -> Result<bool, WorkError> {
        Ok(self
            .0
            .prepare_cached(
                "SELECT 1 FROM outbox WHERE answers_case = ?1 AND (rfc_id = ?2
                     OR ABS(added_at - ?3) <= ?4 OR ABS(ended_at - ?3) <= ?4)",
            )?
            .exists(params![
                case.0,
                message_id,
                Time(at),
                SAME_MOMENT.num_milliseconds()
            ])?)
    }

    pub fn of_copy(
        &self,
        message: &MessageKey,
        closed_since: DateTime<Utc>,
    ) -> Result<Option<Case>, WorkError> {
        let text = message.to_string();
        let Some(stamp) = stamp_of(&text) else {
            return Ok(None);
        };
        let [open, later, done] = [CaseState::NeedsMe, CaseState::Later, CaseState::Done].map(Word);
        self.one(
            "id IN (SELECT case_id FROM case_messages
                    WHERE message >= ?1 || '|' AND message < ?1 || '}')
                 AND (state IN (?2, ?3) OR (state = ?4 AND closed_at >= ?5))
             ORDER BY state = ?2 DESC, state = ?3 DESC, opened_at, id LIMIT 1",
            params![stamp, open, later, done, Time(closed_since)],
        )
    }

    pub fn numbered(&self, party: &Party, number: &str) -> Result<Option<Case>, WorkError> {
        self.one(
            "case_number = ?1 AND party IN (SELECT value FROM json_each(?2))
             ORDER BY opened_at DESC, id DESC LIMIT 1",
            params![number.trim(), Names(self.0).all_of(party)?],
        )
    }

    pub fn of_invitation(&self, uid: &str) -> Result<Option<Case>, WorkError> {
        self.one(
            "invitation = ?1 ORDER BY opened_at DESC, id DESC LIMIT 1",
            [uid],
        )
    }

    pub fn in_state(
        &self,
        state: CaseState,
        closed_since: DateTime<Utc>,
    ) -> Result<Vec<Case>, WorkError> {
        let mut statement = self.0.prepare_cached(&format!(
            "{SELECT} WHERE state = ?1 AND (closed_at IS NULL OR closed_at >= ?2)
             ORDER BY opened_at, id"
        ))?;
        let cases = statement.query_map(params![Word(state), Time(closed_since)], read)?;
        cases.map(|case| self.complete(case?)).collect()
    }

    pub fn set_state(
        &self,
        id: CaseId,
        state: CaseState,
        by: ClosedBy,
        at: DateTime<Utc>,
    ) -> Result<(), WorkError> {
        let closed = (state == CaseState::Done).then_some(at);
        self.change(
            id,
            "UPDATE cases SET state = ?2, state_since = ?3, closed_at = ?4, closed_by = ?5
             WHERE id = ?1",
            params![
                id.0,
                Word(state),
                Time(at),
                closed.map(Time),
                closed.map(|_| Word(by)),
            ],
        )
    }

    /// The name stays, whatever further mail is called.
    pub fn rename(&self, id: CaseId, title: &str) -> Result<(), WorkError> {
        self.change(
            id,
            "UPDATE cases SET title = ?2, is_renamed = 1 WHERE id = ?1",
            params![id.0, title.trim()],
        )
    }

    pub fn detach(&self, message: &MessageKey) -> Result<(), WorkError> {
        let Some(id) = self.id_of(message)? else {
            return Ok(());
        };
        self.0.execute(
            "DELETE FROM case_messages WHERE message = ?1",
            [message.to_string()],
        )?;
        self.drop_empty(id)
    }

    /// With its mail, which is then in no case.
    pub fn remove(&self, id: CaseId) -> Result<(), WorkError> {
        self.0
            .prepare_cached("DELETE FROM case_messages WHERE case_id = ?1")?
            .execute([id.0])?;
        self.drop_empty(id)
    }

    /// Open cases that hold no mail. Nobody could open one.
    fn empty(&self) -> Result<Vec<CaseId>, WorkError> {
        let mut statement = self.0.prepare_cached(
            "SELECT id FROM cases WHERE state = ?1
             AND NOT EXISTS (SELECT 1 FROM case_messages WHERE case_id = cases.id)",
        )?;
        let ids = statement.query_map([Word(CaseState::NeedsMe)], |row| row.get(0).map(CaseId))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    fn drop_empty(&self, id: CaseId) -> Result<(), WorkError> {
        let gone = self.0.execute(
            "DELETE FROM cases WHERE id = ?1
             AND NOT EXISTS (SELECT 1 FROM case_messages WHERE case_id = ?1)",
            [id.0],
        )?;
        if gone > 0 {
            // Nothing may be shown or come back for a case that is no more.
            self.0.execute(
                "UPDATE alerts SET state = CASE state WHEN ?2 THEN ?3 ELSE ?5 END
                 WHERE case_id = ?1 AND state IN (?2, ?4)",
                params![
                    id.0,
                    Word(AlertState::Due),
                    Word(AlertState::Dropped),
                    Word(AlertState::Posted),
                    Word(AlertState::Opened),
                ],
            )?;
            self.0.execute(
                "DELETE FROM returns WHERE item = ?1 AND returned_at IS NULL",
                [item_name(&ReturnItem::Case(id))],
            )?;
        }
        Ok(())
    }

    fn change(&self, id: CaseId, sql: &str, values: impl Params) -> Result<(), WorkError> {
        match self.0.execute(sql, values)? {
            0 => Err(missing(id)),
            _ => Ok(()),
        }
    }

    fn one(&self, condition: &str, values: impl Params) -> Result<Option<Case>, WorkError> {
        self.0
            .prepare_cached(&format!("{SELECT} WHERE {condition}"))?
            .query_row(values, read)
            .optional()?
            .map(|case| self.complete(case))
            .transpose()
    }

    /// Adds what stands in other tables.
    fn complete(&self, mut case: Case) -> Result<Case, WorkError> {
        let mut statement = self.0.prepare_cached(
            "SELECT message, at FROM case_messages WHERE case_id = ?1 ORDER BY at, message",
        )?;
        let messages = statement.query_map([case.id.0], |row| {
            Ok((row.key("message")?, row.time("at")?))
        })?;
        for message in messages {
            let (key, at) = message?;
            case.messages.push(key);
            case.last_news_at = case.last_news_at.max(at);
        }
        let mut statement = self.0.prepare_cached(
            "SELECT kind, value FROM case_objects WHERE case_id = ?1 ORDER BY id",
        )?;
        let objects = statement.query_map([case.id.0], read_object)?;
        case.content.objects = objects.collect::<Result<Vec<OwnObject>, _>>()?;
        Ok(case)
    }
}

impl WorkStore {
    /// Removes open cases without any mail and returns how many there were.
    pub fn drop_empty_cases(&self) -> Result<usize, PortError> {
        self.write(|work| {
            let cases = Cases(work);
            let empty = cases.empty()?;
            empty.iter().try_for_each(|id| cases.drop_empty(*id))?;
            Ok(empty.len())
        })
    }
}

/// The part of a key that is equal in every account. `None` for a number of
/// Gmail, which says nothing about another one.
pub(super) fn stamp_of(key: &str) -> Option<&str> {
    let (stamp, _) = key.split_once('|')?;
    (!key.starts_with("gm:")).then_some(stamp)
}

pub(super) fn missing(id: CaseId) -> WorkError {
    WorkError::NotFound(format!("case {}", id.0))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Case> {
    let Lenient(reasons) = row.get("reasons")?;
    let closed_by: Option<Word<ClosedBy>> = row.get("closed_by")?;
    let opened_at = row.time("opened_at")?;
    Ok(Case {
        id: CaseId(row.get("id")?),
        content: CaseDraft {
            party: row.party("party")?,
            who: row.get("who")?,
            title: row.get("title")?,
            account: AccountId::from_address(&row.get::<_, String>("account")?),
            due: row.get::<_, Option<Json<_>>>("due")?.map(|due| due.0),
            has_countdown: row.get("has_countdown")?,
            consequence: row
                .get::<_, Option<Json<_>>>("consequence")?
                .map(|consequence| consequence.0),
            answer_way: row.word("answer_way")?,
            case_number: row.get("case_number")?,
            matter: row.get("matter")?,
            objects: Vec::new(),
            reasons,
            invitation: row.get("invitation")?,
        },
        state: row.word("state")?,
        opened_at,
        closed: row
            .optional_time("closed_at")?
            .zip(closed_by.map(|Word(by)| by)),
        is_said_closed: row.get("is_said_closed")?,
        messages: Vec::new(),
        last_news_at: opened_at,
    })
}
