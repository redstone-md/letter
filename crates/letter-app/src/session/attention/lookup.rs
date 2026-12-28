//! Questions that other pages ask the board.

use std::sync::Arc;

use letter_accounts::AccountId;
use letter_attention::{MessageKey, Place};
use tokio::sync::Mutex;

use super::super::attention_state::{AttentionState, CaseRow};

impl AttentionState {
    /// The open case that a mail belongs to.
    pub fn case_of(&self, message: &MessageKey) -> Option<&CaseRow> {
        let mut cases = self.board.needs_me.iter();
        cases.find(|case| case.keys.contains(message))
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
