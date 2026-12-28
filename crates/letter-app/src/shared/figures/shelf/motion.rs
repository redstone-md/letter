//! What moves on the shelf: a sheet that is looked at rises, the other places
//! sink while one of them is asked for, and a mail that changes its place
//! grows or shrinks into the new one.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::SpringConfig;
use letter_core::Place;
use letter_mail::{Arrival, MessageId};

use super::super::glide::Glide;

const LIFT: SpringConfig = SpringConfig::new(3600., 120., 1.);
const TERM: SpringConfig = SpringConfig::new(1900., 88., 1.);
const CHANGE: SpringConfig = SpringConfig::new(760., 55., 1.);

/// Heights in `dp`, in the order of `Place::ALL`.
const HEIGHTS: [f32; 6] = [54., 34., 24., 20., 8., 8.];
/// What is left of a place while another one is asked for.
const SUNK: f32 = 0.25;
/// What waits for the user stays in sight.
const SUNK_BUT_WAITING: f32 = 0.5;
/// A window that was hidden for long does not catch up.
const LONGEST_STEP: Duration = Duration::from_millis(250);

pub struct ShelfMotion {
    /// By place: 1 stands, less is sunk.
    places: [Glide; 6],
    /// 0 down, 1 up.
    lifts: Vec<(MessageId, Glide)>,
    change: Option<Change>,
    last: Instant,
}

/// The places before the last change, and how far the new ones got.
struct Change {
    before: HashMap<MessageId, Place>,
    progress: Glide,
}

fn number(place: Place) -> usize {
    place.code() as usize
}

impl Default for ShelfMotion {
    fn default() -> Self {
        Self {
            places: [Glide::resting(1., TERM); 6],
            lifts: Vec::new(),
            change: None,
            last: Instant::now(),
        }
    }
}

impl ShelfMotion {
    /// Asks for one place, or for all of them.
    pub fn ask(&mut self, term: Option<Place>) {
        self.wake();
        for place in Place::ALL {
            let goal = match term {
                Some(term) if term == place => 1.,
                None => 1.,
                Some(_) if place == Place::NeedsMe => SUNK_BUT_WAITING,
                Some(_) => SUNK,
            };
            self.places[number(place)].go(goal);
        }
    }

    /// Lifts these mails and puts all others down.
    pub fn lift(&mut self, mails: &[MessageId]) {
        self.wake();
        for (mail, glide) in &mut self.lifts {
            glide.go(if mails.contains(mail) { 1. } else { 0. });
        }
        for mail in mails {
            if !self.lifts.iter().any(|(known, _)| known == mail) {
                let mut glide = Glide::resting(0., LIFT);
                glide.go(1.);
                self.lifts.push((*mail, glide));
            }
        }
    }

    /// Mails that stood elsewhere go to their new places. New mail just
    /// stands there.
    pub fn follow(&mut self, before: &[Arrival], after: &[Arrival]) {
        let old: HashMap<_, _> = before.iter().map(|mail| (mail.id, mail.place)).collect();
        let moved = after.iter().filter_map(|mail| {
            let place = *old.get(&mail.id)?;
            (place != mail.place).then_some((mail.id, place))
        });
        let before: HashMap<_, _> = moved.collect();
        if before.is_empty() {
            return;
        }
        self.wake();
        let mut progress = Glide::resting(0., CHANGE);
        progress.go(1.);
        self.change = Some(Change { before, progress });
    }

    /// The first step after a rest starts now, not when it came to rest.
    fn wake(&mut self) {
        if self.is_resting() {
            self.last = Instant::now();
        }
    }

    fn glides(&mut self) -> impl Iterator<Item = &mut Glide> {
        let lifts = self.lifts.iter_mut().map(|(_, glide)| glide);
        let change = self.change.iter_mut().map(|change| &mut change.progress);
        self.places.iter_mut().chain(lifts).chain(change)
    }

    pub fn is_resting(&self) -> bool {
        self.places.iter().all(Glide::is_resting)
            && self.lifts.iter().all(|(_, glide)| glide.is_resting())
            && self.change.is_none()
    }

    pub fn finish(&mut self) {
        self.glides().for_each(Glide::finish);
        self.tidy();
    }

    /// Goes on to this moment.
    pub fn advance(&mut self) {
        let now = Instant::now();
        let passed = (now - self.last).min(LONGEST_STEP).as_secs_f32();
        self.last = now;
        self.glides().for_each(|glide| glide.advance(passed));
        self.tidy();
    }

    fn tidy(&mut self) {
        self.lifts
            .retain(|(_, glide)| !(glide.is_resting() && glide.goal() == 0.));
        self.change.take_if(|change| change.progress.is_resting());
    }

    /// How high a sheet stands, in `dp`.
    pub(super) fn height(&self, mail: MessageId, place: Place) -> f32 {
        let of = |place| HEIGHTS[number(place)] * self.places[number(place)].value();
        let height = of(place);
        let Some(change) = &self.change else {
            return height;
        };
        let Some(before) = change.before.get(&mail) else {
            return height;
        };
        let progress = change.progress.value();
        of(*before) * (1. - progress) + height * progress
    }

    /// Mails off the ground, and how far from 0 to 1.
    pub(super) fn lifted(&self) -> impl Iterator<Item = (MessageId, f32)> {
        self.lifts
            .iter()
            .map(|(mail, glide)| (*mail, glide.value()))
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn mail(id: i64, place: Place) -> Arrival {
        Arrival {
            id: MessageId(id),
            place,
            at: Utc::now(),
        }
    }

    #[test]
    fn a_mail_goes_from_its_old_height_to_the_new_one_and_rests() {
        let mut motion = ShelfMotion::default();
        let before = [mail(1, Place::NeedsMe), mail(2, Place::Quiet)];
        let after = [mail(1, Place::Later), mail(2, Place::Quiet)];
        motion.follow(&before, &after);
        assert_eq!(motion.height(MessageId(1), Place::Later), 54.);
        assert_eq!(motion.height(MessageId(2), Place::Quiet), 8.);
        motion.finish();
        assert!(motion.is_resting());
        assert_eq!(motion.height(MessageId(1), Place::Later), 24.);
        motion.follow(&after, &after);
        assert!(motion.is_resting());
    }

    #[test]
    fn what_waits_for_the_user_sinks_less_than_the_rest() {
        let mut motion = ShelfMotion::default();
        motion.ask(Some(Place::Unclear));
        motion.lift(&[MessageId(7)]);
        assert!(!motion.is_resting());
        motion.finish();
        assert_eq!(motion.height(MessageId(1), Place::NeedsMe), 27.);
        assert_eq!(motion.height(MessageId(1), Place::Unclear), 34.);
        assert_eq!(motion.height(MessageId(1), Place::Ordinary), 5.);
        assert_eq!(motion.lifted().count(), 1);
        motion.lift(&[]);
        motion.ask(None);
        motion.finish();
        assert_eq!(motion.lifted().count(), 0);
    }
}
