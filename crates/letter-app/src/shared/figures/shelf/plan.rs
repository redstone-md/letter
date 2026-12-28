//! Which sheet stands where.

use std::ops::Range;

use chrono::{DateTime, Utc};
use letter_core::Place;
use letter_mail::Arrival;

/// Room at both ends, in `dp` like every measure here. The last sheet may have
/// a side face.
const LEFT: f32 = 6.;
const RIGHT: f32 = 14.;
/// A sheet and its gap: thinner ones run into each other.
const THINNEST: f32 = 2.6;
/// Mails of one minute keep this distance while there is room.
const WIDEST: f32 = 8.;
/// Sheets that need the user are found by the pointer beside them, too.
const CATCH: f32 = 13.;

/// One sheet. Beyond the number that fits side by side it stands for several
/// neighbours in time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfMark {
    /// Its mails among all of the shelf.
    pub mails: Range<usize>,
    /// Where they stand; of several places the one that matters most.
    pub place: Place,
}

/// The shelf for one width.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShelfPlan {
    pub marks: Vec<ShelfMark>,
    /// The left edge of each sheet.
    xs: Vec<f32>,
    /// The least from one sheet to the next.
    pub step: f32,
    /// So many mails share a sheet at most. 1 unless there are too many.
    pub most: usize,
}

/// These never share a sheet: each one is a decision of the user.
pub fn stands_alone(place: Place) -> bool {
    matches!(place, Place::NeedsMe | Place::Unclear)
}

/// The time that the shelf spans, over its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub since: DateTime<Utc>,
    pub until: DateTime<Utc>,
    pub width: f32,
}

impl Span {
    /// Where a moment stands, as long as no other sheet stands there.
    pub fn x(&self, at: DateTime<Utc>, step: f32) -> f32 {
        let seconds = |from: DateTime<Utc>, to: DateTime<Utc>| (to - from).num_seconds() as f32;
        let whole = seconds(self.since, self.until).max(1.);
        let share = (seconds(self.since, at) / whole).clamp(0., 1.);
        LEFT + share * (self.width - LEFT - RIGHT - step).max(0.)
    }
}

impl ShelfPlan {
    /// `mails` in the order of their arrival. Each sheet stands at its time.
    /// Where many came at once they stand side by side, and the time around
    /// them stretches.
    pub fn new(mails: &[Arrival], span: Span) -> Self {
        let width = span.width;
        let room = (width - LEFT - RIGHT).max(0.);
        let capacity = ((room / THINNEST) as usize).max(1);
        let mut most = mails.len().div_ceil(capacity).max(1);
        let marks = loop {
            let marks = joined(mails, most);
            if marks.len() <= capacity || most >= mails.len() {
                break marks;
            }
            most += most.div_ceil(4);
        };
        let step = (room / marks.len().max(1) as f32).min(WIDEST);
        // The search may have gone further than it had to.
        let most = marks.iter().map(|mark| mark.mails.len()).max().unwrap_or(1);
        let mut xs: Vec<f32> = marks
            .iter()
            .map(|mark| span.x(mails[mark.mails.start].at, step))
            .collect();
        let mut free = LEFT;
        for x in &mut xs {
            *x = x.max(free);
            free = *x + step;
        }
        let mut end = LEFT + room;
        for x in xs.iter_mut().rev() {
            *x = x.min(end - step);
            end = *x;
        }
        Self {
            marks,
            xs,
            step,
            most,
        }
    }

    /// The left edge of a sheet.
    pub fn x(&self, mark: usize) -> f32 {
        self.xs[mark]
    }

    /// The sheet that a mail stands in.
    pub fn mark_of(&self, mail: usize) -> Option<usize> {
        let mark = self.marks.partition_point(|mark| mark.mails.end <= mail);
        (mark < self.marks.len()).then_some(mark)
    }

    /// The sheet at a distance from the left end of the shelf.
    pub fn hit(&self, x: f32) -> Option<usize> {
        // A thin sheet is easier to meet from both sides.
        let near = (self.step / 2.).max(3.);
        let left = self.xs.partition_point(|left| *left <= x).checked_sub(1);
        let is_standing = |mark: &usize| stands_alone(self.marks[*mark].place);
        if let Some(left) = left {
            // Their side faces reach to the right.
            let standing = (0..=left)
                .rev()
                .take_while(|mark| x - self.xs[*mark] <= CATCH)
                .find(is_standing);
            if standing.is_some() {
                return standing;
            }
            if x - self.xs[left] <= self.step.max(near) {
                return Some(left);
            }
        }
        let next = left.map_or(0, |left| left + 1);
        let distance = self.xs.get(next)? - x;
        (distance <= near).then_some(next)
    }
}

/// Neighbours that need nobody share a sheet, up to `most` of them.
fn joined(mails: &[Arrival], most: usize) -> Vec<ShelfMark> {
    let mut marks: Vec<ShelfMark> = Vec::with_capacity(mails.len().min(4096));
    for (index, mail) in mails.iter().enumerate() {
        match marks.last_mut() {
            Some(mark)
                if mark.mails.len() < most
                    && !stands_alone(mark.place)
                    && !stands_alone(mail.place) =>
            {
                mark.mails.end = index + 1;
                // The places are listed from the most important one on.
                mark.place = mark.place.min(mail.place);
            }
            _ => marks.push(ShelfMark {
                mails: index..index + 1,
                place: mail.place,
            }),
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, Utc};
    use letter_mail::MessageId;

    use super::*;

    fn mails(count: usize, place: impl Fn(usize) -> Place) -> Vec<Arrival> {
        let start = Utc::now();
        (0..count)
            .map(|index| Arrival {
                id: MessageId(index as i64),
                place: place(index),
                at: start + TimeDelta::minutes(index as i64),
            })
            .collect()
    }

    fn span(mails: &[Arrival], width: f32) -> Span {
        let since = mails.first().map_or_else(Utc::now, |mail| mail.at);
        let until = mails.last().map_or(since, |mail| mail.at);
        Span {
            since,
            until,
            width,
        }
    }

    fn plan(mails: &[Arrival], width: f32) -> ShelfPlan {
        ShelfPlan::new(mails, span(mails, width))
    }

    fn stands_for(plan: &ShelfPlan) -> usize {
        plan.marks.iter().map(|mark| mark.mails.len()).sum()
    }

    #[test]
    fn every_mail_has_its_own_sheet_while_there_is_room() {
        let plan = plan(&mails(214, |_| Place::Ordinary), 1152.);
        assert_eq!((plan.marks.len(), plan.most), (214, 1));
        assert!(plan.x(213) + plan.step <= 1152.);
        assert_eq!(plan.hit(plan.x(100) + 1.), Some(100));
        assert_eq!(plan.hit(1151.), None);
    }

    #[test]
    fn a_quiet_day_shows_when_each_mail_came_and_a_burst_side_by_side() {
        let mut few = mails(12, |_| Place::Ordinary);
        // Ten at once, then one after eleven hours and one after twelve.
        let start = few[0].at;
        for mail in &mut few[..10] {
            mail.at = start;
        }
        few[10].at = start + TimeDelta::hours(11);
        few[11].at = start + TimeDelta::hours(12);
        let plan = plan(&few, 1220.);
        let gaps: Vec<_> = (1..12)
            .map(|mark| plan.x(mark) - plan.x(mark - 1))
            .collect();
        assert!(gaps[..9].iter().all(|gap| (gap - WIDEST).abs() < 0.01));
        assert!((gaps[10] - 100.).abs() < 1., "{gaps:?}");
        assert_eq!(plan.hit(600.), None);
    }

    #[test]
    fn sheets_are_shared_when_there_are_too_many_but_never_what_needs_the_user() {
        let place = |index: usize| match index % 700 {
            0 => Place::NeedsMe,
            1 => Place::Unclear,
            other if other % 3 == 0 => Place::Spam,
            _ => Place::Quiet,
        };
        let plan = plan(&mails(20_000, place), 900.);
        assert_eq!(stands_for(&plan), 20_000);
        assert!(plan.most > 1 && plan.step >= THINNEST);
        let alone = plan.marks.iter().filter(|mark| stands_alone(mark.place));
        assert!(alone.clone().all(|mark| mark.mails.len() == 1));
        assert_eq!(alone.count(), 58);
        assert_eq!(plan.mark_of(0), Some(0));
        assert_eq!(plan.mark_of(20_000), None);
    }

    #[test]
    fn a_sheet_that_needs_the_user_is_caught_beside_it() {
        let place = |index| match index {
            50 => Place::NeedsMe,
            _ => Place::Quiet,
        };
        let plan = plan(&mails(400, place), 1152.);
        assert_eq!(plan.hit(plan.x(50) + 9.), Some(50));
        assert_eq!(plan.hit(plan.x(49) + 0.5), Some(49));
        assert_eq!(ShelfPlan::default().hit(20.), None);
    }
}
