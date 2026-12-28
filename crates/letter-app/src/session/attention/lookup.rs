//! Questions that other pages ask the board.

use std::sync::Arc;

use letter_accounts::AccountId;
use letter_attention::{MessageKey, Place, ReturnItem};
use tokio::sync::Mutex;

use super::super::attention_state::{AttentionState, CaseRow, UnclearRow};

impl AttentionState {
    /// These may be shown again wherever they stand.
    pub(super) fn stays(&mut self, items: &[ReturnItem]) {
        for item in items {
            self.leaving.remove(item);
        }
    }

    /// The open case that a mail belongs to.
    pub fn case_of(&self, message: &MessageKey) -> Option<&CaseRow> {
        let mut cases = self.board.needs_me.iter();
        cases.find(|case| case.keys.contains(message))
    }

    /// What waits for the user or was put away and holds this mail, and whether
    /// it waits now.
    pub(super) fn standing_of(&self, message: &MessageKey) -> Option<(bool, ReturnItem)> {
        if let Some(case) = self.case_of(message) {
            return Some((true, ReturnItem::Case(case.id)));
        }
        let mut later = self.board.later.iter();
        let row = later.find(|row| row.keys.contains(message))?;
        Some((false, row.item.clone()))
    }

    /// The line of Unclear that is this mail.
    pub fn unclear_row(&self, message: &MessageKey) -> Option<&UnclearRow> {
        let mut rows = self.board.unclear.entries.iter().flat_map(|it| &it.rows);
        rows.find(|row| row.key == *message)
    }

    /// How the row of an item calls the other side.
    pub(super) fn name_of(&self, item: &ReturnItem) -> Option<String> {
        let board = &self.board;
        match item {
            ReturnItem::Case(id) => {
                let mut cases = board.needs_me.iter();
                cases
                    .find(|case| case.id == *id)
                    .map(|case| case.who.clone())
            }
            ReturnItem::Mail(key) => {
                let mut rows = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
                rows.find(|row| &row.key == key).map(|row| row.who.clone())
            }
        }
    }

    /// What a sheet about an item is headed with: "Host Nord, Network abuse".
    pub fn title_of(&self, item: &ReturnItem) -> Option<String> {
        let board = &self.board;
        let words = |who: &str, title: &str| {
            let parts = [who, title].into_iter().filter(|part| !part.is_empty());
            parts.collect::<Vec<_>>().join(", ")
        };
        if let Some(row) = board.later.iter().find(|row| &row.item == item) {
            return Some(words(&row.who, &row.title));
        }
        match item {
            ReturnItem::Case(id) => {
                let case = board.needs_me.iter().find(|case| case.id == *id)?;
                Some(words(&case.who, &case.title))
            }
            ReturnItem::Mail(key) => {
                let mut unclear = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
                let unclear = unclear.find(|row| &row.key == key);
                let unclear = unclear.map(|row| words(&row.who, &row.subject));
                let asked = || board.asked.iter().find(|row| &row.key == key);
                unclear.or_else(|| asked().map(|row| words(&row.to, &row.subject)))
            }
        }
    }

    /// Whether the user asked something and nobody answered yet.
    pub fn waits_for_answer(&self, item: &ReturnItem) -> bool {
        let mut later = self.board.later.iter();
        let mut asked = self.board.asked.iter();
        later.any(|row| row.until_answer && &row.item == item)
            || asked.any(|row| matches!(item, ReturnItem::Mail(key) if &row.key == key))
    }

    /// Received mail that stands in a place.
    pub fn in_place(&self, place: Place) -> u64 {
        if place == Place::Unclear {
            return self.board.unclear.total;
        }
        let mut places = self.board.places.iter();
        places
            .find(|count| count.place == place)
            .map_or(0, |count| count.total)
    }

    /// Moves of one account go one after another: the way back must not
    /// overtake a slow way there.
    pub(in crate::session) fn move_turn(&mut self, account: &AccountId) -> Arc<Mutex<()>> {
        self.move_turns.entry(account.clone()).or_default().clone()
    }
}
