//! What a message does to the cases.
//!
//! The same message is applied again after a crash, after a rebuild of
//! `mail.db` and with every new version of the rules, and old mail may be read
//! after newer mail. Therefore each change is compared with the date of the
//! message that spoke before: an older message fills gaps but does not
//! overrule a newer one, and none overrules what the user did after it came.

use chrono::{DateTime, Utc};
use letter_attention::{
    CaseChange, CaseDraft, CaseId, CaseState, CaseUpdate, ClosedBy, MessageKey,
};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    case_facts::CaseFacts,
    cases::{Cases, missing, stamp_of},
    columns::{Json, PartyName, Time, Word},
};
use crate::error::WorkError;

pub(super) struct CaseChanges<'a>(pub &'a Connection);

/// How a message stands to the case it speaks about.
struct Voice {
    at: DateTime<Utc>,
    /// It was not in the case before.
    is_new: bool,
    /// No other message of the case is younger.
    is_latest: bool,
}

impl CaseChanges<'_> {
    /// A case that is new gets `number`, or the next free one.
    pub fn apply(
        &self,
        message: &MessageKey,
        at: DateTime<Utc>,
        change: &CaseChange,
        number: Option<CaseId>,
    ) -> Result<Option<CaseId>, WorkError> {
        let standing = Cases(self.0).id_of(message)?;
        match change {
            // A case is not dropped because newer rules see none; only the
            // user takes a message out of it.
            CaseChange::None => Ok(standing),
            CaseChange::Update { case, update } => {
                let id = standing.unwrap_or(*case);
                self.update(id, message, at, update)?;
                Ok(Some(id))
            }
            CaseChange::Open(draft) => {
                if let Some(id) = standing.or(self.case_of_twin(message)?) {
                    self.open_again(id, message, at, draft)?;
                    return Ok(Some(id));
                }
                let id = self.open(number, at, draft)?;
                self.join(id, message, at, true)?;
                CaseFacts(self.0).add_objects(id, &draft.objects)?;
                Ok(Some(id))
            }
        }
    }

    fn open(
        &self,
        number: Option<CaseId>,
        at: DateTime<Utc>,
        draft: &CaseDraft,
    ) -> Result<CaseId, WorkError> {
        self.0.execute(
            "INSERT INTO cases(party, who, title, account, due, due_from, has_countdown,
                 consequence, consequence_from, answer_way, case_number, invitation, reasons,
                 state, state_since, opened_at, matter, id)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?6, ?9, ?10, ?11, ?12, ?13, ?6, ?6, ?14, ?15)",
            params![
                PartyName::text(&draft.party),
                draft.who,
                draft.title,
                draft.account.as_str(),
                draft.due.as_ref().map(Json),
                Time(at),
                draft.has_countdown,
                draft.consequence.as_ref().map(Json),
                Word(draft.answer_way),
                draft.case_number.as_deref().map(str::trim),
                draft.invitation,
                Json(&draft.reasons),
                Word(CaseState::NeedsMe),
                draft.matter,
                number.map(|CaseId(number)| number),
            ],
        )?;
        Ok(CaseId(self.0.last_insert_rowid()))
    }

    /// The opening message was judged again, or it reached a second account.
    fn open_again(
        &self,
        id: CaseId,
        message: &MessageKey,
        at: DateTime<Utc>,
        draft: &CaseDraft,
    ) -> Result<(), WorkError> {
        let is_opener = self
            .0
            .query_row(
                "SELECT is_opener FROM case_messages WHERE message = ?1",
                [message.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if is_opener {
            self.0.execute(
                "UPDATE cases SET party = ?2, who = ?3, account = ?4, answer_way = ?5,
                     title = CASE is_renamed WHEN 0 THEN ?6 ELSE title END,
                     invitation = COALESCE(?7, invitation), matter = ?9,
                     has_countdown = ?8
                         OR COALESCE(json_extract(due, '$.basis') = 'set_by_user', 0)
                 WHERE id = ?1",
                params![
                    id.0,
                    PartyName::text(&draft.party),
                    draft.who,
                    draft.account.as_str(),
                    Word(draft.answer_way),
                    draft.title,
                    draft.invitation,
                    draft.has_countdown,
                    draft.matter,
                ],
            )?;
            // What the message no longer says goes, unless another one said it.
            self.0.execute(
                "UPDATE cases SET due = NULL WHERE id = ?1 AND due_from = ?2 AND ?3
                     AND json_extract(due, '$.basis') IS NOT 'set_by_user'",
                params![id.0, Time(at), draft.due.is_none()],
            )?;
            self.0.execute(
                "UPDATE cases SET consequence = NULL
                 WHERE id = ?1 AND consequence_from = ?2 AND ?3",
                params![id.0, Time(at), draft.consequence.is_none()],
            )?;
        }
        let update = CaseUpdate {
            due: draft.due.clone(),
            consequence: draft.consequence.clone(),
            case_number: draft.case_number.clone(),
            objects: draft.objects.clone(),
            reasons: draft.reasons.clone(),
            ..CaseUpdate::default()
        };
        self.update(id, message, at, &update)
    }

    fn update(
        &self,
        id: CaseId,
        message: &MessageKey,
        at: DateTime<Utc>,
        update: &CaseUpdate,
    ) -> Result<(), WorkError> {
        let last: Option<Time> = self
            .0
            .query_row(
                "SELECT (SELECT MAX(at) FROM case_messages WHERE case_id = ?1 AND message <> ?2)
                 FROM cases WHERE id = ?1",
                params![id.0, message.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| missing(id))?;
        let voice = Voice {
            at,
            is_new: self.join(id, message, at, false)?,
            is_latest: last.is_none_or(|Time(last)| at >= last),
        };
        self.change_state(id, &voice, update)?;
        let facts = CaseFacts(self.0);
        facts.change_title(id, voice.is_latest, update.title.as_deref())?;
        facts.change_due(id, at, update.due.as_ref(), update.is_nearer)?;
        self.0.execute(
            "UPDATE cases SET consequence = ?2, consequence_from = ?3
             WHERE id = ?1 AND ?2 IS NOT NULL
                 AND (consequence IS NULL OR consequence_from <= ?3)",
            params![id.0, update.consequence.as_ref().map(Json), Time(at)],
        )?;
        self.0.execute(
            "UPDATE cases SET case_number = ?2
             WHERE id = ?1 AND ?2 IS NOT NULL AND (case_number IS NULL OR ?3)",
            params![
                id.0,
                update.case_number.as_deref().map(str::trim),
                voice.is_latest
            ],
        )?;
        facts.add_objects(id, &update.objects)?;
        facts.add_reasons(id, voice.is_latest, &update.reasons)
    }

    /// A message moves the case when it is news to it, or came after the last
    /// change. So a repetition never undoes what the user did since. An ending
    /// counts only as the last word: a newer message may demand something.
    fn change_state(
        &self,
        id: CaseId,
        voice: &Voice,
        update: &CaseUpdate,
    ) -> Result<(), WorkError> {
        let Voice { at, .. } = *voice;
        let (Word(state), Time(since)): (Word<CaseState>, Time) = self.0.query_row(
            "SELECT state, state_since FROM cases WHERE id = ?1",
            [id.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let is_heard = (voice.is_new && voice.is_latest) || Time(at) > Time(since);
        if !is_heard {
            return Ok(());
        }
        let cases = Cases(self.0);
        if update.reopen && state != CaseState::NeedsMe {
            cases.set_state(id, CaseState::NeedsMe, ClosedBy::You, at)?;
            self.0
                .execute("UPDATE cases SET is_said_closed = 0 WHERE id = ?1", [id.0])?;
        }
        if let Some(by) = update.close
            && voice.is_latest
            && (state != CaseState::Done || update.reopen)
        {
            cases.set_state(id, CaseState::Done, by, at)?;
        }
        if update.is_said_closed && voice.is_latest {
            self.0
                .execute("UPDATE cases SET is_said_closed = 1 WHERE id = ?1", [id.0])?;
        }
        Ok(())
    }

    /// Puts the message into the case. False when it was there.
    fn join(
        &self,
        id: CaseId,
        message: &MessageKey,
        at: DateTime<Utc>,
        is_opener: bool,
    ) -> Result<bool, WorkError> {
        let added = self.0.execute(
            "INSERT INTO case_messages(message, case_id, at, is_opener) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT DO NOTHING",
            params![message.to_string(), id.0, Time(at), is_opener],
        )?;
        Ok(added > 0)
    }

    /// The case of the same mail in another account: one case, two stamps.
    fn case_of_twin(&self, message: &MessageKey) -> Result<Option<CaseId>, WorkError> {
        let text = message.to_string();
        let Some(stamp) = stamp_of(&text) else {
            return Ok(None);
        };
        Ok(self
            .0
            .query_row(
                "SELECT case_id FROM case_messages WHERE message >= ?1 || '|'
                     AND message < ?1 || '}' ORDER BY at LIMIT 1",
                [stamp],
                |row| row.get(0).map(CaseId),
            )
            .optional()?)
    }
}
