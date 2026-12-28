//! How much unread mail there is, and how much of it came before the start
//! date (section 18).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use letter_attention::MessageKey;

use super::{
    attention::BoardReader,
    attention_state::{Board, CaseRow, Unclear, UnreadPile},
    start::Start,
};
use crate::app::triage::{Fault, MailboxNotes};

impl BoardReader {
    pub(super) fn unread(&self, cases: &[CaseRow], unclear: &Unclear) -> Result<UnreadPile, Fault> {
        let mut pile = UnreadPile {
            total: self.store.unread_before(DateTime::<Utc>::MAX_UTC)?,
            older: HashMap::new(),
        };
        let Some(Start(start)) = self.start else {
            return Ok(pile);
        };
        pile.older = self.store.unread_before(start)?;
        for key in standing(cases, unclear) {
            if self.store.unread_since(key)?.is_some_and(|at| at < start)
                && let Some(count) = pile.older.get_mut(key.account())
            {
                *count = count.saturating_sub(1);
            }
        }
        Ok(pile)
    }

    /// The month up to which the first look can speak for the mail.
    pub(super) fn read_back_to(&self) -> Result<Option<DateTime<Utc>>, Fault> {
        let mut newest = None;
        let notes = MailboxNotes::new(self.store.clone(), self.work.clone());
        let folders = self.store.folders(None)?;
        let accounts: HashSet<_> = folders.into_iter().map(|folder| folder.account).collect();
        for account in accounts {
            let Some(date) = notes.read_back_to(&account)? else {
                return Ok(None);
            };
            newest = newest.max(Some(date));
        }
        Ok(newest.filter(|date| *date > DateTime::UNIX_EPOCH))
    }
}

/// Every mail that has a line on the board.
fn standing<'a>(
    cases: &'a [CaseRow],
    unclear: &'a Unclear,
) -> impl Iterator<Item = &'a MessageKey> {
    let rows = unclear.entries.iter().flat_map(|entry| &entry.rows);
    let cases = cases.iter().flat_map(|case| &case.keys);
    cases
        .chain(rows.map(|row| &row.key))
        .collect::<HashSet<_>>()
        .into_iter()
}

impl Board {
    pub fn standing_keys(&self) -> HashSet<MessageKey> {
        standing(&self.needs_me, &self.unclear).cloned().collect()
    }
}
