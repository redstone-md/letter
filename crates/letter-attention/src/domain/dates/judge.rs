//! Which day or hour a date means, and whether it is a deadline at all.

use chrono::{DateTime, Utc};

use super::{Found, Lead, Meaning, Reader, absolute::Shape, accept::Context};
use crate::{domain::demand::Span, model::deadline::DeadlineBasis};

impl Reader<'_> {
    pub(super) fn judge(
        &self,
        context: &Context<'_>,
        lead: Lead,
        meaning: Meaning,
        words: Span,
    ) -> Option<Found> {
        // The foot of a mail names the hours of its help desk.
        if self.is_in_range(lead, meaning, words) && !context.has_demand_beside(words) {
            return None;
        }
        let is_plain = lead == Lead::None && !matches!(meaning, Meaning::Span(_));
        let is_spoken = matches!(meaning, Meaning::Day(day) if day.shape == Shape::Spoken);
        let anchor = context.anchor(words, is_plain, is_plain && is_spoken)?;
        let ends = lead == Lead::Ends || (lead == Lead::None && anchor.is_ending);
        let is_today = matches!(meaning, Meaning::Day(day) if self.clock.today() == day.date);
        if is_plain && is_today && anchor.is_event {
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
        })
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
