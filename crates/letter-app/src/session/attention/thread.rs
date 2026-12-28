//! What an open thread means for the keys that settle something.

use letter_attention::{MessageKey, ReturnItem};

use super::super::{Session, attention_state::AttentionState};

impl AttentionState {
    /// The case that a thread speaks of, from its mails with the newest last
    /// and whether each is the opened one. An open case comes before one that
    /// is put away, then the opened mail counts, then the newest: the same
    /// order in which `DossierReader` picks the card.
    fn case_among<'a>(
        &self,
        thread: impl Iterator<Item = (&'a MessageKey, bool)>,
    ) -> Option<ReturnItem> {
        let cases = thread
            .enumerate()
            .filter_map(|(position, (key, is_opened))| {
                let (is_open, item) = self.standing_of(key)?;
                let is_case = matches!(item, ReturnItem::Case(_));
                is_case.then_some(((is_open, is_opened, position), item))
            });
        cases.max_by_key(|(rank, _)| *rank).map(|(_, item)| item)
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
    use letter_attention::{AccountId, AnswerWay, CaseId, OrganisationId, Party};

    use super::*;
    use crate::session::attention_state::{Board, CaseRow, DueTime, LaterRow};

    fn key(number: u32) -> MessageKey {
        MessageKey::parse(&format!("id:{number:032x}|ops@example.com")).expect("a key")
    }

    fn open(id: i64, keys: Vec<MessageKey>) -> CaseRow {
        CaseRow {
            id: CaseId(id),
            party: Party::Organisation(OrganisationId::new("host.example")),
            who: String::new(),
            title: String::new(),
            account: AccountId::from_address("ops@example.com"),
            accounts: Vec::new(),
            due: DueTime::None,
            has_countdown: false,
            consequence: None,
            due_quote: None,
            answer_way: AnswerWay::Mail,
            panel: None,
            case_number: None,
            objects: Vec::new(),
            reasons: Vec::new(),
            is_said_closed: false,
            closed: None,
            came_back: None,
            opened_at: Utc::now(),
            last_news_at: Utc::now(),
            messages: Vec::new(),
            keys,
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
