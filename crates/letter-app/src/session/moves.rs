//! Rows that left a list before the store knows of it.

use std::collections::HashMap;

use letter_mail::MessageId;

/// Messages whose move is being written down. The lists leave them out.
#[derive(Debug, Default)]
pub struct Moves(HashMap<MessageId, usize>);

impl Moves {
    pub fn start(&mut self, id: MessageId) {
        *self.0.entry(id).or_default() += 1;
    }

    /// From now on the store says where the message is.
    pub fn finish(&mut self, id: MessageId) {
        if let Some(count) = self.0.get_mut(&id) {
            *count -= 1;
            if *count == 0 {
                self.0.remove(&id);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn hides(&self, id: MessageId) -> bool {
        self.0.contains_key(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_stays_away_until_its_last_move_is_written_down() {
        let (mut moves, id) = (Moves::default(), MessageId(1));
        moves.start(id);
        moves.start(id);
        moves.finish(id);
        assert!(moves.hides(id));
        moves.finish(id);
        assert!(!moves.hides(id));
    }
}
