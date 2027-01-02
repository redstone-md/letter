//! What an open thread means for the keys that settle something.

use std::{cmp::Reverse, collections::HashMap};

use gpui::{AppContext as _, Context};
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::{Message, MessageId};

use super::super::{Session, attention_state::AttentionState, list_request::load_thread};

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
        let case = self.case_in(&self.mail.thread, self.mail.selected);
        case.or_else(|| self.current_item())
    }

    fn case_in(&self, thread: &[Message], opened: Option<MessageId>) -> Option<ReturnItem> {
        let thread = thread.iter();
        let thread = thread.map(|message| (&message.key, opened == Some(message.id)));
        self.attention.case_among(thread)
    }

    /// Hands `shown_item` to `act`, and whether the mail that it was asked
    /// about is still open. While that mail is on its way nobody knows yet
    /// whose case its thread is, so the key waits for it, also when the user
    /// goes on meanwhile.
    pub(super) fn with_shown_item(
        &mut self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, ReturnItem, bool, &mut Context<Self>) + 'static,
    ) {
        let arriving = self.mail.arriving.as_ref().map(|it| it.id);
        let asks_thread = self.attention.asking.is_none() && self.page.is_ground();
        let Some(id) = arriving.filter(|_| asks_thread) else {
            if let Some(item) = self.shown_item() {
                act(self, item, true, cx);
            }
            return;
        };
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { load_thread(&store, id) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| {
                let thread = match read {
                    Ok(thread) => thread,
                    Err(error) => return session.report(error),
                };
                let item = session.case_in(&thread, Some(id));
                let mail = &session.mail;
                let is_open = mail.is_reading
                    && (mail.selected == Some(id) || mail.thread.iter().any(|it| it.id == id));
                if let Some(item) = item.or_else(|| session.item_of(id)) {
                    act(session, item, is_open, cx);
                }
            })
            .ok();
        })
        .detach();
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
