//! Which day or hour a date means, and whether it is a deadline at all.

use chrono::{DateTime, Utc};

use super::{
    Clock, Found, Lead, Meaning, Reader,
    absolute::Shape,
    accept::{Context, Manner},
    relative::Unit,
};
use crate::{
    domain::demand::{Span, Topic},
    model::deadline::DeadlineBasis,
};

/// Whoever renews once a year is told within this time.
const FAR_DAYS: i64 = 366;
/// How many words may stand between "failed" and how long it took.
const BETWEEN: usize = 2;

impl Found {
    /// "Expires: 2028-12-30" two years before is a fact about a thing and asks
    /// nobody for anything yet. The day itself stays notable.
    pub fn ends_far_from(&self, clock: &Clock) -> bool {
        let is_far = |(at, from): (DateTime<Utc>, DateTime<Utc>)| {
            at.signed_duration_since(from).num_days() > FAR_DAYS
        };
        self.basis == DeadlineBasis::Ends && self.at.zip(clock.from).is_some_and(is_far)
    }
}

impl Reader<'_> {
    pub(super) fn judge(
        &self,
        context: &Context<'_>,
        lead: Lead,
        meaning: Meaning,
        words: Span,
    ) -> Option<Found> {
        // The foot of a mail names the hours of its help desk.
        if self.is_in_range(lead, meaning, words) && !context.has_loss_beside(words) {
            return None;
        }
        let is_implied = matches!(meaning, Meaning::Span(amount) if amount.is_implied);
        let is_plain = lead == Lead::None && !matches!(meaning, Meaning::Span(_));
        let anchor = context.anchor(words, self.manner(lead, meaning, words))?;
        if self.is_length(meaning, words) || anchor.is_request && context.starts_terms(words) {
            return None;
        }
        let ends = lead == Lead::Ends || (lead == Lead::None && anchor.is_ending);
        let is_today = matches!(meaning, Meaning::Day(day) if self.clock.today() == day.date);
        if is_plain && is_today && anchor.is_event {
            return None;
        }
        // "Issued today and valid until 1 March": today is over with its verb.
        if is_plain && is_today && anchor.is_expiry && self.joins(words, anchor.words) {
            return None;
        }
        // "To this day we have not received it", "in time".
        if (is_today || is_implied) && context.is_called_off(words) {
            return None;
        }
        // "Desde esta mañana": the word for the morning also means tomorrow.
        if lead == Lead::Ends && context.is_within_called_off(words) {
            return None;
        }
        let is_dated = |is_exact: bool| !is_exact && self.clock.is_uncertain;
        let (at, other_reading, basis, is_uncertain) = match meaning {
            Meaning::Span(amount) => {
                let at = self.clock.after(amount);
                (at, None, self.within(at), self.clock.is_uncertain)
            }
            Meaning::Moment {
                at,
                other,
                is_exact,
            } => {
                let basis = match lead {
                    Lead::By => DeadlineBasis::By,
                    _ if ends => DeadlineBasis::Ends,
                    _ => DeadlineBasis::On,
                };
                (at, other, basis, is_dated(is_exact))
            }
            Meaning::Day(day) => {
                let is_today = self.clock.today() == day.date;
                let (basis, at_end) = match lead {
                    Lead::By => (DeadlineBasis::By, true),
                    // A day that began before the mail came is not over yet.
                    _ if ends && !(is_today && lead == Lead::None) => (DeadlineBasis::Ends, false),
                    _ => (DeadlineBasis::On, is_today),
                };
                let moment = |date| {
                    if at_end {
                        self.clock.end_of(date)
                    } else {
                        self.clock.start_of(date)
                    }
                };
                // "5 January" has a year only through the arrival.
                let is_exact = day.shape == Shape::Plain && day.date.is_some();
                let at = day.date.and_then(moment);
                let other = day.other.and_then(moment);
                (at, other, basis, is_dated(is_exact))
            }
        };
        // "Your complaint of 3 December": a day that is over is no deadline
        // unless the words say so.
        let is_over = at
            .zip(self.clock.from)
            .is_some_and(|(at, from)| at + chrono::TimeDelta::days(1) < from);
        if is_over && matches!(basis, DeadlineBasis::On | DeadlineBasis::Ends) {
            return None;
        }
        Some(Found {
            words,
            at,
            other_reading,
            basis,
            is_uncertain,
            is_start: matches!(meaning, Meaning::Day(day) if day.date <= self.clock.today())
                && (lead == Lead::Ends || anchor.is_closing)
                && !context.is_asked_beside(words),
        })
    }

    fn manner(&self, lead: Lead, meaning: Meaning, words: Span) -> Manner {
        match meaning {
            _ if lead != Lead::None => Manner::Bound,
            Meaning::Span(amount) if self.is_loose(Some(words.first)) => {
                // "It takes you five minutes."
                if amount.unit == Unit::Minute {
                    Manner::Plain
                } else {
                    Manner::Loose
                }
            }
            Meaning::Span(_) => Manner::Bound,
            Meaning::Day(day) if day.shape == Shape::Spoken => Manner::Spoken,
            Meaning::Day(_) | Meaning::Moment { .. } => Manner::Plain,
        }
    }

    /// "The build failed in 3 minutes": so long it took. A comma between them
    /// begins another thought, "payment failed, in 3 days we close", and so do
    /// days with more words behind them: "failed in 3 days we close". What is
    /// still to come has not lasted: "will be aborted after 2 hours".
    fn is_length(&self, meaning: Meaning, words: Span) -> bool {
        let Meaning::Span(amount) = meaning else {
            return false;
        };
        let text = self.hits.text;
        let sentence = text.sentence(text.sentence_of(words));
        let has_lasted = |at: usize| {
            text.word(at)
                .is_some_and(|word| self.words.lasted.has(word))
        };
        let is_comma = |at: &usize| text.word(*at) == Some(",");
        let mut before = (sentence.start..words.first).rev();
        let clause = before.by_ref().take_while(|at| !is_comma(at));
        let first = clause.last().unwrap_or(words.first);
        let is_told =
            (words.first.saturating_sub(BETWEEN + 1).max(first)..words.first).any(has_lasted);
        // "Ist nach 12 Minuten fehlgeschlagen."
        let behind = words.last + 1..sentence.end;
        let closes = amount.unit <= Unit::Hour && behind.len() <= BETWEEN + 1;
        let is_told_behind = closes && behind.clone().any(has_lasted);
        let is_to_come = || {
            let conditions = self.hits.lexicon.find(Topic::Condition, text);
            conditions
                .iter()
                // The word that leads to the span itself: Polish "po".
                .filter(|word| word.last + 1 < words.first || words.last < word.first)
                .any(|word| first <= word.first && word.first < sentence.end)
        };
        let goes_on = || {
            let next = behind.clone().next().and_then(|at| text.word(at));
            next.is_some_and(|word| {
                // "In 1 hour 2 minutes", "in 3 hours and 12 minutes".
                let is_more = word.starts_with(|sign: char| sign.is_ascii_digit());
                !(is_more || matches!(word, "." | "!" | ",") || self.words.linking.has(word))
            })
        };
        (is_told && (amount.unit == Unit::Minute || !goes_on()) || is_told_behind) && !is_to_come()
    }

    /// Whether "and" stands between a date and the words behind it.
    fn joins(&self, date: Span, behind: Span) -> bool {
        let mut between = date.last + 1..behind.last;
        between.any(|at| {
            let word = self.hits.text.word(at);
            word.is_some_and(|word| self.words.linking.has(word))
        })
    }

    fn is_loose(&self, at: Option<usize>) -> bool {
        at.and_then(|at| self.hits.text.word(at))
            .is_some_and(|word| self.words.loose.has(word))
    }

    /// "14 January 2027", written before that day.
    pub(super) fn is_ahead(&self, meaning: Meaning) -> bool {
        match meaning {
            Meaning::Span(_) => false,
            Meaning::Day(day) => {
                day.shape != Shape::Spoken
                    && day
                        .date
                        .zip(self.clock.today())
                        .is_some_and(|(day, today)| day > today)
            }
            Meaning::Moment { at, is_exact, .. } => {
                is_exact && at.zip(self.clock.from).is_some_and(|(at, from)| at > from)
            }
        }
    }

    /// Without a known arrival nothing can be counted: the deadline then has
    /// no moment, and is still shown with its sentence.
    fn within(&self, at: Option<DateTime<Utc>>) -> DeadlineBasis {
        match (at, self.clock.from.or(self.clock.written)) {
            (at, Some(from)) => {
                let minutes = at.map_or(0, |at| (at - from).num_minutes());
                DeadlineBasis::Within {
                    minutes: u32::try_from(minutes).unwrap_or_default(),
                    from,
                    arrived: self.clock.arrived,
                }
            }
            (_, None) => DeadlineBasis::On,
        }
    }
}
