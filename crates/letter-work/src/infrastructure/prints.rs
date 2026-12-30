//! The texts of senders, each kept once.

use letter_attention::TextPrint;
use rusqlite::{Connection, params};

use super::{
    columns::{Json, PartyName},
    names::Names,
};
use crate::error::WorkError;

pub(super) struct Prints<'a>(pub &'a Connection);

impl Prints<'_> {
    /// The text ids with their completeness. The sentences stand apart from
    /// the rest of a print, because as JSON they are three times as large. The
    /// same text of today takes the place of one from an earlier program, which
    /// lacks what was added since, and of one from mail that was not confirmed,
    /// which has no units. Without them the sender would have no habit.
    pub fn save(&self, prints: &[TextPrint]) -> Result<Vec<(i64, bool)>, WorkError> {
        let names = Names(self.0);
        let mut texts = Vec::new();
        for print in prints {
            let sentences: Vec<u8> = print
                .sentences
                .iter()
                .flat_map(|sentence| sentence.to_le_bytes())
                .collect();
            let rest = TextPrint {
                sentences: Vec::new(),
                ..print.clone()
            };
            self.0
                .prepare_cached(
                    "INSERT INTO texts(key, origin, party, print, sentences)
                     VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(key) DO UPDATE SET
                         print = excluded.print, sentences = excluded.sentences
                     WHERE COALESCE(excluded.print ->> '$.is_complete', 0) * 2
                         + (print ->> '$.sender_name' IS NULL) * 2
                         + (excluded.print ->> '$.units[0]' IS NOT NULL)
                         > COALESCE(print ->> '$.is_complete', 0) * 2
                         + (print ->> '$.units[0]' IS NOT NULL)",
                )?
                .execute(params![
                    print.key.0,
                    names.find_or_add(&PartyName::text(&print.party))?,
                    names.find_or_add(&names.owner(&print.party)?)?,
                    Json(rest),
                    sentences,
                ])?;
            let id = self
                .0
                .prepare_cached("SELECT id FROM texts WHERE key = ?1")?
                .query_row([&print.key.0], |row| row.get(0))?;
            texts.push((id, print.is_complete));
        }
        Ok(texts)
    }
}
