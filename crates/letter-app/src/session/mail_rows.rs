//! The messages of a list: the order of all of them, and the rows themselves
//! only around the part that is on the screen.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use chrono::NaiveDate;
use letter_mail::{MessageId, MessageSummary};

use super::{RowFacts, row_facts::unify_senders};
use crate::shared::dates::{day_of, first_id_of};

/// Rows that stay in memory above and below the screen.
const KEPT: usize = 600;

/// The order of a list, newest first.
#[derive(Debug, Clone, Default)]
pub struct Order {
    shown: Arc<Vec<MessageId>>,
    /// Quiet mail, which folds to one line for each day.
    quiet: Vec<MessageId>,
    unfolded: HashSet<NaiveDate>,
    /// False while only the first page is known.
    is_whole: bool,
}

/// A row with what the analysis knows about it.
#[derive(Debug, Clone)]
pub struct MailRow {
    pub message: MessageSummary,
    pub facts: RowFacts,
}

#[derive(Default)]
pub struct MailRows {
    order: Order,
    loaded: HashMap<MessageId, MailRow>,
    /// Grows with every change of the order.
    version: u64,
}

impl Order {
    /// `ids` and `quiet` come newest first. Quiet mail of the `unfolded` days
    /// stays in its place.
    pub fn new(
        mut ids: Vec<MessageId>,
        quiet: Vec<MessageId>,
        unfolded: HashSet<NaiveDate>,
        is_whole: bool,
    ) -> Self {
        if !quiet.is_empty() {
            let mut hidden = quiet
                .iter()
                .filter(|id| !unfolded.contains(&day_of(**id)))
                .peekable();
            ids.retain(|id| {
                while hidden.next_if(|other| *other > id).is_some() {}
                hidden.next_if_eq(&id).is_none()
            });
        }
        Self {
            shown: ids.into(),
            quiet,
            unfolded,
            is_whole,
        }
    }

    pub fn shown(&self) -> &Arc<Vec<MessageId>> {
        &self.shown
    }

    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    pub fn position(&self, id: MessageId) -> Option<usize> {
        self.shown.binary_search_by(|other| id.cmp(other)).ok()
    }

    /// Where the rows of a day stand, also when there are none.
    pub fn rows_of(&self, day: NaiveDate) -> Range<usize> {
        part_of(&self.shown, day)
    }

    /// The newest quiet mail that is older than a day, or the newest at all.
    pub fn quiet_below(&self, day: Option<NaiveDate>) -> Option<MessageId> {
        let index = day.map_or(0, |day| part_of(&self.quiet, day).end);
        self.quiet.get(index).copied()
    }

    /// How much quiet mail came on a day, folded or not.
    pub fn quiet_of(&self, day: NaiveDate) -> usize {
        part_of(&self.quiet, day).len()
    }

    pub fn is_unfolded(&self, day: NaiveDate) -> bool {
        self.unfolded.contains(&day)
    }

    pub fn unfolded(&self) -> &HashSet<NaiveDate> {
        &self.unfolded
    }

    /// Shows the quiet mail of a day in its place, or folds it again.
    fn toggle(&mut self, day: NaiveDate) {
        let quiet = &self.quiet[part_of(&self.quiet, day)];
        let rows = part_of(&self.shown, day);
        let mut of_day: Vec<_> = self.shown[rows.clone()].to_vec();
        if self.unfolded.remove(&day) {
            of_day.retain(|id| quiet.binary_search_by(|other| id.cmp(other)).is_err());
        } else {
            self.unfolded.insert(day);
            of_day.extend(quiet);
            of_day.sort_unstable_by(|one, other| other.cmp(one));
        }
        Arc::make_mut(&mut self.shown).splice(rows, of_day);
    }

    pub fn quiet(&self) -> &[MessageId] {
        &self.quiet
    }

    pub fn knows(&self, id: MessageId) -> bool {
        let is_quiet = || self.quiet.binary_search_by(|other| id.cmp(other)).is_ok();
        self.position(id).is_some() || is_quiet()
    }

    /// Messages above `last` that `old` does not list. One walk along both,
    /// because either may hold half a million.
    pub fn unknown_above(&self, old: &Self, last: MessageId) -> Vec<MessageId> {
        let mut known = old.shown.iter().peekable();
        let above = self.shown.iter().take_while(|id| **id > last);
        let unknown = above.filter(|id| {
            while known.next_if(|other| other > id).is_some() {}
            known.next_if_eq(id).is_none()
        });
        unknown.copied().collect()
    }

    /// Lists a message in its place, also when a reading did not find it.
    pub fn keep(&mut self, id: MessageId) {
        self.quiet.retain(|quiet| *quiet != id);
        if let Err(place) = self.shown.binary_search_by(|other| id.cmp(other)) {
            Arc::make_mut(&mut self.shown).insert(place, id);
        }
    }

    pub fn leave_out(&mut self, hides: impl Fn(MessageId) -> bool) {
        if self.shown.iter().any(|id| hides(*id)) {
            Arc::make_mut(&mut self.shown).retain(|id| !hides(*id));
        }
        self.quiet.retain(|id| !hides(*id));
    }
}

/// The part of a list that came on one day.
fn part_of(ids: &[MessageId], day: NaiveDate) -> Range<usize> {
    let next = day.succ_opt().unwrap_or(NaiveDate::MAX);
    let (first, end) = (first_id_of(day), first_id_of(next));
    ids.partition_point(|id| *id >= end)..ids.partition_point(|id| *id >= first)
}

impl MailRows {
    pub fn order(&self) -> &Order {
        &self.order
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn len(&self) -> usize {
        self.order.shown.len()
    }

    pub fn id_at(&self, position: usize) -> Option<MessageId> {
        self.order.shown.get(position).copied()
    }

    pub fn position(&self, id: MessageId) -> Option<usize> {
        self.order.position(id)
    }

    /// `None` also for a row that is not read yet.
    pub fn get(&self, id: MessageId) -> Option<&MailRow> {
        self.loaded.get(&id)
    }

    pub fn message(&self, id: MessageId) -> Option<&MessageSummary> {
        self.get(id).map(|row| &row.message)
    }

    pub fn message_mut(&mut self, id: MessageId) -> Option<&mut MessageSummary> {
        self.loaded.get_mut(&id).map(|row| &mut row.message)
    }

    pub fn set_order(&mut self, order: Order) {
        // Most readings find the list as it was.
        if self.order.shown != order.shown
            || self.order.quiet != order.quiet
            || self.order.is_whole != order.is_whole
        {
            self.version += 1;
        }
        self.order = order;
    }

    pub fn toggle_day(&mut self, day: NaiveDate) {
        self.order.toggle(day);
        self.version += 1;
    }

    pub fn leave_out(&mut self, hides: impl Fn(MessageId) -> bool) {
        self.order.leave_out(hides);
        self.version += 1;
    }

    /// Takes rows that were read, in place of older versions of them.
    pub fn take(&mut self, rows: Vec<MailRow>) {
        let rows = rows.into_iter().map(|row| (row.message.id, row));
        self.loaded.extend(rows);
        unify_senders(self.loaded.values_mut().map(|row| &mut row.facts));
    }

    /// Another list begins.
    pub fn forget_rows(&mut self) {
        self.loaded.clear();
    }

    /// The rows of `range` that are not here.
    pub fn missing(&self, range: Range<usize>) -> Vec<MessageId> {
        let end = range.end.min(self.len());
        let ids = self.order.shown.get(range.start.min(end)..end);
        let ids = ids.unwrap_or_default().iter().copied();
        ids.filter(|id| !self.loaded.contains_key(id)).collect()
    }

    /// Frees rows far from `view`. A row that keys act on stays.
    pub fn trim(&mut self, view: &Range<usize>, kept: Option<MessageId>) {
        let newest = self.id_at(view.start.saturating_sub(KEPT));
        let oldest = self.id_at(view.end + KEPT);
        self.loaded.retain(|id, _| {
            newest.is_none_or(|newest| *id <= newest) && oldest.is_none_or(|oldest| *id >= oldest)
                || Some(*id) == kept
        });
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, Utc};

    use super::*;

    /// Ids of so many hours before noon of a day here.
    fn at(hours: i64) -> MessageId {
        let noon = first_id_of(day_of(MessageId::first_of(Utc::now())));
        let noon = noon.listed_at().expect("a date") + TimeDelta::hours(12);
        MessageId::first_of(noon - TimeDelta::hours(hours))
    }

    #[test]
    fn quiet_mail_folds_by_day_and_comes_back_in_its_place() {
        let ids: Vec<_> = [0, 1, 2, 24, 25, 48].map(at).to_vec();
        let quiet: Vec<_> = [1, 24, 25].map(at).to_vec();
        let order = Order::new(ids.clone(), quiet, HashSet::new(), true);
        let mut rows = MailRows::default();
        rows.set_order(order);
        assert_eq!(**rows.order().shown(), [0, 2, 48].map(at));
        let (today, yesterday) = (day_of(at(0)), day_of(at(24)));
        assert_eq!(rows.order().quiet_of(yesterday), 2);
        assert_eq!(rows.order().rows_of(yesterday), 2..2);

        rows.toggle_day(yesterday);
        assert_eq!(**rows.order().shown(), [0, 2, 24, 25, 48].map(at));
        rows.toggle_day(today);
        assert_eq!(**rows.order().shown(), *ids);
        rows.toggle_day(yesterday);
        assert_eq!(**rows.order().shown(), [0, 1, 2, 48].map(at));
        assert_eq!(rows.position(at(48)), Some(3));
        assert_eq!(rows.position(at(24)), None);
    }

    #[test]
    fn a_new_reading_keeps_the_days_that_are_open() {
        let ids: Vec<_> = [0, 1, 24].map(at).to_vec();
        let quiet: Vec<_> = [1, 24].map(at).to_vec();
        let open = HashSet::from([day_of(at(24))]);
        let order = Order::new(ids, quiet, open, true);
        assert_eq!(**order.shown(), [0, 24].map(at));
    }
}
