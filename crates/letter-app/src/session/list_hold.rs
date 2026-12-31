//! The rows of a list that somebody looks at stay where they are. What comes by
//! itself among or above them waits for a click or the next visit, and what
//! goes by itself keeps its row until then.

use std::collections::{BTreeSet, HashMap, HashSet};

use gpui::Context;
use letter_mail::{Chat, MessageId};

use super::{ListKey, Order, Session};
use crate::shared::dates::day_of;

#[derive(Default)]
pub struct ListHold {
    of: Option<HeldList>,
    /// New mail that is not listed yet.
    held: BTreeSet<MessageId>,
    /// Quiet mail that would put a line of its own between the rows.
    quiet: HashSet<MessageId>,
    /// Rows of mail that is not in the list any more.
    kept: HashSet<MessageId>,
    /// The newest mail that the list ever had since it was opened.
    newest: Option<MessageId>,
    /// New chats that are not listed yet.
    chats: usize,
}

#[derive(PartialEq)]
struct HeldList {
    key: ListKey,
    query: String,
    visits: u64,
}

impl Session {
    /// How much is new in the list on the screen and not shown yet.
    pub fn unlisted(&self) -> usize {
        if self.is_messenger() {
            self.mail.hold.chats
        } else {
            self.mail.hold.held.len()
        }
    }

    /// Shows the list from its beginning, with everything that is new.
    pub fn list_new(&mut self, cx: &mut Context<Self>) {
        self.visits += 1;
        self.reload(cx);
    }

    /// Whoever asks for new mail wants to see what is here already.
    pub(super) fn show_all_new(&mut self, cx: &mut Context<Self>) {
        if self.page.is_attention() && self.unshown() > 0 {
            self.lay_rows(cx);
        }
        if self.shows_mail() && self.unlisted() > 0 {
            return self.list_new(cx);
        }
        self.reload(cx);
    }

    /// The page of the lists was opened. What waited is shown now, and the rows
    /// that are there hold their places from here on.
    pub(super) fn visit_list(&mut self, cx: &mut Context<Self>) {
        let hold = &self.mail.hold;
        let is_waiting = !hold.held.is_empty() || !hold.quiet.is_empty() || !hold.kept.is_empty();
        if is_waiting || self.is_messenger() {
            self.mail.hold.of = None;
            return self.reload(cx);
        }
        if let Some(key) = self.mail.listed.clone() {
            self.begin_hold(&key);
            self.mail.hold.newest = self.mail.rows.id_at(0);
        }
    }

    /// The window was opened again, which is a visit to whatever it shows.
    pub fn look_anew(&mut self, cx: &mut Context<Self>) {
        if self.attention.is_read {
            self.lay_rows(cx);
            self.list_new(cx);
        }
    }

    fn shows_rows(&self) -> bool {
        self.shows_mail() && !(self.is_wide() && self.mail.is_reading)
    }

    /// Whether the list on the screen is still the one that `hold` speaks of.
    fn is_held(&self, key: &ListKey) -> bool {
        let of = self.mail.hold.of.as_ref();
        let is_it = |of: &HeldList| {
            of.key == *key && of.query == self.mail.query && of.visits == self.visits
        };
        self.shows_rows() && of.is_some_and(is_it)
    }

    fn begin_hold(&mut self, key: &ListKey) {
        self.mail.hold = ListHold {
            of: Some(HeldList {
                key: key.clone(),
                query: self.mail.query.clone(),
                visits: self.visits,
            }),
            chats: self.mail.hold.chats,
            ..ListHold::default()
        };
    }

    /// Changes an order that was read so that no row in sight moves.
    /// `is_by_itself` is false after an act of the user, whose own rows come and
    /// go at once.
    pub(super) fn hold_order(&mut self, key: &ListKey, order: &mut Order, is_by_itself: bool) {
        let newest = order.shown().first().copied();
        let view = self.mail.view.clone();
        let last = view.end.checked_sub(1);
        let last = last.and_then(|last| self.mail.rows.id_at(last));
        let (true, Some(last)) = (self.is_held(key), last) else {
            self.begin_hold(key);
            self.mail.hold.newest = newest;
            return;
        };
        let (rows, moves) = (&self.mail.rows, &self.mail.moves);
        let hold = &mut self.mail.hold;
        let from = if is_by_itself {
            Some(last)
        } else {
            hold.newest
        };
        let old = rows.order();
        let is_new = |id: &MessageId| from.is_none_or(|from| *id > from) && !old.knows(*id);

        let above = order.unknown_above(old, last);
        hold.held = above
            .into_iter()
            .filter(|id| hold.held.contains(id) || is_new(id))
            .collect();
        let quiet = order.quiet().iter().take_while(|id| **id > last);
        let is_alone = |id: &&MessageId| {
            let day = day_of(**id);
            !order.is_unfolded(day) && old.quiet_of(day) == 0
        };
        hold.quiet = quiet
            .filter(is_alone)
            .filter(|id| hold.quiet.contains(id) || is_new(id))
            .copied()
            .collect();

        let shown = old.shown().get(view).unwrap_or_default().iter();
        let gone = shown.filter(|id| order.position(**id).is_none());
        let kept: HashSet<_> = gone
            .filter(|id| is_by_itself || hold.kept.contains(id))
            .filter(|id| !moves.hides(**id))
            .copied()
            .collect();
        if !hold.held.is_empty() || !hold.quiet.is_empty() {
            order.leave_out(|id| hold.held.contains(&id) || hold.quiet.contains(&id));
        }
        for id in &kept {
            order.keep(*id);
        }
        hold.kept = kept;
        hold.newest = hold.newest.max(order.shown().first().copied());
    }

    /// Chats keep their order while they are on the screen: a new message
    /// changes the words of its row.
    pub(super) fn hold_chats(
        &mut self,
        key: &ListKey,
        chats: Vec<Chat>,
        is_by_itself: bool,
    ) -> Vec<Chat> {
        if !self.is_held(key) || self.mail.chats.is_empty() {
            self.mail.hold.chats = 0;
            return chats;
        }
        let (order, new) = in_old_order(&self.mail.chats, chats, is_by_itself);
        self.mail.hold.chats = new;
        order
    }
}

/// The known chats as they stood, and how many others there are. One that is
/// gone keeps its row when `keeps_gone`.
fn in_old_order(old: &[Chat], chats: Vec<Chat>, keeps_gone: bool) -> (Vec<Chat>, usize) {
    let mut places: HashMap<_, _> = chats
        .into_iter()
        .map(|chat| ((chat.account.clone(), chat.key.clone()), chat))
        .collect();
    let known = old.iter().filter_map(|chat| {
        let now = places.remove(&(chat.account.clone(), chat.key.clone()));
        now.or_else(|| keeps_gone.then(|| chat.clone()))
    });
    let known: Vec<_> = known.collect();
    (known, places.len())
}
