//! Spans that end: "within 30 days", "5 days left".

use super::{
    Meaning, Reader,
    relative::{self, Unit},
    time,
};
use crate::domain::demand::Topic;

impl Reader<'_> {
    pub(super) fn span(&self, at: usize, by: Option<usize>) -> Option<(Meaning, usize)> {
        let text = self.hits.text;
        let (amount, next) = relative::amount(text, self.words, at)?;
        let within = self.lead(Topic::Within, at);
        let left = self.marks.starting(Topic::Left, next);
        if within.is_none() && left.is_none() && by.is_none() {
            return None;
        }
        let lead = at.checked_sub(1).and_then(|before| text.word(before));
        // "Overdue by 30 days" and "for 30 days" are no deadlines.
        if within.is_none() && self.is_own_lead(at, |words| &words.not_by) {
            return None;
        }
        if self.hits.lexicon.is_own(text, next, |words| &words.ago) {
            return None;
        }
        // "500 Kč za hodinu" is a price, "do týdne" is a span.
        let is_price = || self.is_own_lead(at, |words| &words.price);
        if amount.is_implied && (within.is_none() || is_price()) {
            return None;
        }
        // "Do godziny 18:00" leads to a time.
        let is_time = |at| time::time_at(text, self.words, at, true).is_some();
        if amount.is_implied && amount.unit == Unit::Hour && is_time(next) {
            return None;
        }
        // "Do dne 5. 1." leads to a date.
        let leads_to_day = || self.is_own_lead(at, |words| &words.leads_to_day);
        if amount.is_implied && amount.unit == Unit::Day && leads_to_day() {
            return None;
        }
        let is_clock = amount.unit == Unit::Hour && amount.count < 24 && !amount.is_implied;
        if is_clock && by.is_some() {
            let (time, _) = time::time_at(text, self.words, at, true)?;
            let on_clock = self.clock.next_time(time);
            // "до 18 часов" is the time. In Czech "do 12 hodin" is both.
            let counted = within.and_then(|_| self.clock.after(amount));
            let counted = counted.filter(|_| lead.is_some_and(str::is_ascii));
            let (at, other) = match (on_clock, counted) {
                (Some(one), Some(two)) if one != two => (Some(one.min(two)), Some(one.max(two))),
                (one, _) => (one, None),
            };
            let is_exact = false;
            return Some((
                Meaning::Moment {
                    at,
                    other,
                    is_exact,
                },
                next,
            ));
        }
        let end = left.map_or(next, |last| last + 1);
        Some((Meaning::Span(amount), end))
    }
}
