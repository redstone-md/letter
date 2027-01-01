//! What an open thread means for the keys that settle something.

use std::{cmp::Reverse, collections::HashMap};

use letter_attention::{MessageKey, ReturnItem};

use super::super::{Session, attention_state::AttentionState};

impl AttentionState {
    /// The case that a thread speaks of, from its mails with the newest last
    /// and whether each is the opened one. An open case comes before one that
    /// is put away, then the opened mail counts, then the newest: the same
    /// order in which `DossierReader` picks the card. Every frame asks, so each
    /// case is looked at once however long the thread is.
    fn case_among<'a>(
        &self,
        thread: impl Iterator<Item = (&'a MessageKey, bool)>,
    ) -> Option<ReturnItem> {
        let mut ranks = HashMap::new();
        for (position, (key, is_opened)) in thread.enumerate() {
            let rank: &mut (bool, usize) = ranks.entry(key).or_default();
            *rank = (*rank).max((is_opened, position));
        }
        let rank = |keys: &[MessageKey]| keys.iter().filter_map(|key| ranks.get(key)).max();
        let open = self.board.needs_me.iter();
        let open = open.filter_map(|case| Some((rank(&case.keys)?, case.id)));
        let case = open.min_by_key(|(rank, _)| Reverse(*rank));
        if let Some((_, id)) = case {
            return Some(ReturnItem::Case(id));
        }
        let later = self.board.later.iter();
        let later = later.filter(|row| matches!(row.item, ReturnItem::Case(_)));
        let later = later.filter_map(|row| Some((rank(&row.keys)?, &row.item)));
        let case = later.min_by_key(|(rank, _)| Reverse(*rank));
        case.map(|(_, item)| item.clone())
    }
}

impl Session {
    /// What Done, Later and the panel mean: the case on the card beside an open
    /// thread, also when another of its mails was opened. What a mail is, spam
    /// for example, is said about that mail alone, see `current_item`.
    pub fn shown_item(&self) -> Option<ReturnItem> {
        if self.attention.asking.is_some() || !self.mail.is_reading || !self.page.is_ground() {
            return self.current_item();
        }
        let opened = self.mail.selected;
        let thread = self.mail.thread.iter();
        let thread = thread.map(|message| (&message.key, opened == Some(message.id)));
        let case = self.attention.case_among(thread);
        case.or_else(|| self.current_item())
    }

    /// Whether Done would settle something here.
    pub fn can_finish(&self) -> bool {
        self.shown_item()
            .is_some_and(|item| self.is_unsettled(&item))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use letter_attention::CaseId;

    use super::*;
    use crate::session::attention_state::{Board, CaseRow, LaterRow};

    fn key(number: u32) -> MessageKey {
        MessageKey::parse(&format!("id:{number:032x}|ops@example.com")).expect("a key")
    }

    fn open(id: i64, keys: Vec<MessageKey>) -> CaseRow {
        CaseRow {
            keys,
            ..CaseRow::sample(id)
        }
    }

    fn put_away(id: i64, keys: Vec<MessageKey>) -> LaterRow {
        LaterRow {
            item: ReturnItem::Case(CaseId(id)),
            who: String::new(),
            title: String::new(),
            account: None,
            message: None,
            keys,
            until: Utc::now(),
            until_answer: false,
            is_due_today: false,
            panel: None,
            put_away_at: Utc::now(),
            note: String::new(),
        }
    }

    #[test]
    fn an_open_case_of_the_thread_comes_before_the_opened_mail() {
        let (first, second, foreign) = (key(1), key(2), key(3));
        let state = AttentionState {
            board: Arc::new(Board {
                needs_me: vec![open(1, vec![first.clone()])],
                later: vec![put_away(2, vec![second.clone()])],
                ..Board::default()
            }),
            ..AttentionState::default()
        };
        let case = |id| Some(ReturnItem::Case(CaseId(id)));

        let both = [(&first, false), (&second, true)];
        assert_eq!(state.case_among(both.into_iter()), case(1));
        let waiting = [(&second, false), (&foreign, true)];
        assert_eq!(state.case_among(waiting.into_iter()), case(2));
        assert_eq!(state.case_among([(&foreign, true)].into_iter()), None);
    }
}
