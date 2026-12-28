//! Which messages of a list are ticked.

use std::{collections::HashSet, sync::Arc};

use letter_mail::MessageId;

#[derive(Debug, Clone)]
enum Ticked {
    Each(HashSet<MessageId>),
    /// All of a list as it was then, but for a few. Mail that comes later does
    /// not join.
    Whole {
        ids: Arc<Vec<MessageId>>,
        but: HashSet<MessageId>,
    },
}

#[derive(Debug, Clone)]
pub struct Selection {
    ticked: Ticked,
    /// Where a range begins.
    anchor: Option<MessageId>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            ticked: Ticked::Each(HashSet::new()),
            anchor: None,
        }
    }
}

impl Selection {
    /// Everything in a list, newest first.
    pub fn whole(ids: Arc<Vec<MessageId>>) -> Self {
        Self {
            ticked: Ticked::Whole {
                ids,
                but: HashSet::new(),
            },
            anchor: None,
        }
    }

    pub fn len(&self) -> usize {
        match &self.ticked {
            Ticked::Each(ids) => ids.len(),
            Ticked::Whole { ids, but } => ids.len() - but.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn has(&self, id: MessageId) -> bool {
        match &self.ticked {
            Ticked::Each(ids) => ids.contains(&id),
            Ticked::Whole { ids, but } => {
                !but.contains(&id) && ids.binary_search_by(|other| id.cmp(other)).is_ok()
            }
        }
    }

    pub fn toggle(&mut self, id: MessageId) {
        let is_ticked = !self.has(id);
        self.set(id, is_ticked);
        self.anchor = Some(id);
    }

    fn set(&mut self, id: MessageId, is_ticked: bool) {
        match &mut self.ticked {
            Ticked::Each(ids) if is_ticked => {
                ids.insert(id);
            }
            Ticked::Each(ids) => {
                ids.remove(&id);
            }
            Ticked::Whole { ids, but } => {
                let is_known = ids.binary_search_by(|other| id.cmp(other)).is_ok();
                if is_ticked && !but.remove(&id) && !is_known {
                    // It came after the whole list was ticked.
                    let place = ids.partition_point(|other| *other > id);
                    Arc::make_mut(ids).insert(place, id);
                } else if !is_ticked && is_known {
                    but.insert(id);
                }
            }
        }
    }

    /// Ticks everything from the row that was ticked last up to `to`. The
    /// first range begins at `from`.
    pub fn extend(&mut self, list: &[MessageId], from: Option<MessageId>, to: MessageId) {
        let position = |id: MessageId| list.binary_search_by(|other| id.cmp(other)).ok();
        let Some(end) = position(to) else { return };
        let anchor = self.anchor.filter(|id| position(*id).is_some());
        let anchor = anchor.or(from).unwrap_or(to);
        let start = position(anchor).unwrap_or(end);
        for id in &list[start.min(end)..=start.max(end)] {
            self.set(*id, true);
        }
        self.anchor = Some(anchor);
    }

    /// Moves the end of a range from one row to the next: a row that it leaves
    /// is no longer ticked.
    pub fn step(&mut self, list: &[MessageId], from: MessageId, to: MessageId) {
        let anchor = *self.anchor.get_or_insert(from);
        // Both ends count from the anchor; going back towards it unticks.
        if (from < to) == (from < anchor) && from != anchor {
            self.set(from, false);
        }
        self.extend(list, Some(from), to);
    }

    /// Those that still stand in `list`, newest first.
    pub fn within(&self, list: &[MessageId]) -> Vec<MessageId> {
        match &self.ticked {
            Ticked::Each(ids) => {
                let is_here = |id: &MessageId| list.binary_search_by(|other| id.cmp(other)).is_ok();
                let mut ids: Vec<_> = ids.iter().copied().filter(is_here).collect();
                ids.sort_unstable_by(|one, other| other.cmp(one));
                ids
            }
            // Both are long and in the same order.
            Ticked::Whole { ids, but } => {
                let mut list = list.iter().peekable();
                let mut is_here = |id: &MessageId| {
                    while list.next_if(|other| *other > id).is_some() {}
                    list.next_if_eq(&id).is_some()
                };
                let ids = ids.iter().copied();
                ids.filter(|id| is_here(id) && !but.contains(id)).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<MessageId> {
        (1..=9).rev().map(MessageId).collect()
    }

    fn ticked(selection: &Selection) -> Vec<i64> {
        selection
            .within(&list())
            .into_iter()
            .map(|id| id.0)
            .collect()
    }

    #[test]
    fn a_range_grows_and_shrinks_from_where_it_began() {
        let (mut selection, list) = (Selection::default(), list());
        selection.step(&list, MessageId(5), MessageId(4));
        selection.step(&list, MessageId(4), MessageId(3));
        assert_eq!(ticked(&selection), [5, 4, 3]);
        selection.step(&list, MessageId(3), MessageId(4));
        assert_eq!(ticked(&selection), [5, 4]);
        selection.step(&list, MessageId(4), MessageId(5));
        selection.step(&list, MessageId(5), MessageId(6));
        assert_eq!(ticked(&selection), [6, 5]);
        selection.extend(&list, None, MessageId(2));
        assert_eq!(ticked(&selection), [6, 5, 4, 3, 2]);
    }

    #[test]
    fn a_whole_list_is_ticked_without_the_mail_that_comes_later() {
        let mut selection = Selection::whole(list()[1..].to_vec().into());
        assert_eq!(selection.len(), 8);
        assert!(!selection.has(MessageId(9)));
        selection.toggle(MessageId(3));
        assert_eq!(ticked(&selection), [8, 7, 6, 5, 4, 2, 1]);
        selection.toggle(MessageId(9));
        selection.toggle(MessageId(3));
        assert_eq!(selection.len(), 9);
        assert_eq!(ticked(&selection).first(), Some(&9));
    }
}
