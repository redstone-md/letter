//! Where the sheets stand in the window, for the pointer and the tip.

use std::rc::Rc;

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{Bounds, Pixels, Point, px};
use letter_mail::Arrival;

use super::{
    axis,
    plan::{ShelfMark, ShelfPlan, Span},
};

/// The right end is now. It may lag so far behind until something is painted.
const STALE: TimeDelta = TimeDelta::minutes(10);

/// Where the shelf was painted last, to find the sheet under the pointer.
#[derive(Default)]
pub struct ShelfPlace {
    pub plan: ShelfPlan,
    pub bounds: Bounds<Pixels>,
    pub(super) unit: Pixels,
    pub(super) hours: Vec<(f32, DateTime<Utc>)>,
    since: DateTime<Utc>,
    until: DateTime<Utc>,
    mails: Option<Rc<[Arrival]>>,
}

impl ShelfPlace {
    /// The sheet of `mails` at a point of the window. There is none while the
    /// picture still shows the mails before a change: a sheet of theirs would
    /// name another mail, or one that is gone.
    pub fn hit(&self, mails: &Rc<[Arrival]>, at: Point<Pixels>) -> Option<ShelfMark> {
        if self.unit <= px(0.) || !self.shows(mails) || !self.bounds.contains(&at) {
            return None;
        }
        let mark = self.plan.hit((at.x - self.bounds.left()) / self.unit)?;
        self.plan.marks.get(mark).cloned()
    }

    fn shows(&self, mails: &Rc<[Arrival]>) -> bool {
        self.mails
            .as_ref()
            .is_some_and(|shown| Rc::ptr_eq(shown, mails))
    }

    /// The middle of a sheet, from the left end of the shelf.
    pub fn middle(&self, mark: usize) -> Pixels {
        self.unit * (self.plan.x(mark) + 2.)
    }

    /// Plans anew only for other mail, another time or another width.
    pub(super) fn fit(
        &mut self,
        mails: &Rc<[Arrival]>,
        since: DateTime<Utc>,
        bounds: Bounds<Pixels>,
        unit: Pixels,
    ) {
        let now = Utc::now();
        let is_same = self.shows(mails)
            && self.since == since
            && self.bounds.size == bounds.size
            && self.unit == unit
            && now - self.until < STALE;
        self.bounds = bounds;
        if is_same {
            return;
        }
        self.unit = unit;
        self.mails = Some(mails.clone());
        self.since = since;
        self.until = now;
        let span = Span {
            since,
            until: now,
            width: bounds.size.width / unit,
        };
        self.plan = ShelfPlan::new(mails, span);
        self.hours = axis::hours(&self.plan, mails, span);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};
    use letter_core::Place;
    use letter_mail::MessageId;

    use super::*;

    #[test]
    fn a_picture_of_other_mails_has_nothing_under_the_pointer() {
        let since = Utc::now() - TimeDelta::hours(1);
        let mails = |count: i64| -> Rc<[Arrival]> {
            let mail = |id| Arrival {
                id: MessageId(id),
                place: Place::NeedsMe,
                at: since,
            };
            (0..count).map(mail).collect()
        };
        let (before, after) = (mails(3), mails(1));
        let bounds = Bounds::new(point(px(100.), px(0.)), size(px(900.), px(100.)));
        let mut place = ShelfPlace::default();
        place.fit(&before, since, bounds, px(1.));
        let last = point(px(100.) + place.middle(2), px(50.));
        assert_eq!(place.hit(&before, last).map(|mark| mark.mails), Some(2..3));

        // The two last ones were deleted, and the pointer moves before the
        // next picture.
        assert_eq!(place.hit(&after, last), None);
        place.fit(&after, since, bounds, px(1.));
        let first = point(px(100.) + place.middle(0), px(50.));
        assert_eq!(place.hit(&after, first).map(|mark| mark.mails), Some(0..1));
    }
}
