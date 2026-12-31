//! The clock of the intro, and of leaving the welcome.

use std::time::{Duration, Instant};

use super::scene::END;

/// A new window becomes the active one a moment after its first picture.
const ACTIVATION: Duration = Duration::from_millis(600);
/// While the program itself is still starting, slow pictures say nothing.
const WARMING_UP: f32 = 400.;
/// Two pictures in a row that come later than this, and the intro ends.
const PATIENCE: Duration = Duration::from_millis(24);
const FADE: f32 = 160.;
const FALL: f32 = 260.;

#[derive(Debug, Default)]
pub struct Intro {
    asked: Option<Instant>,
    began: Option<Instant>,
    last: Option<Instant>,
    slow_in_a_row: u8,
    left: Option<Instant>,
}

impl Intro {
    pub fn is_playing(&self) -> bool {
        self.began.is_some()
    }

    /// Whether to wait a little longer until somebody can look at it.
    pub fn waits(&mut self, now: Instant, is_active: bool) -> bool {
        let asked = *self.asked.get_or_insert(now);
        !is_active && now - asked < ACTIVATION
    }

    /// Starts with the picture that is drawn now.
    pub fn begin(&mut self, now: Instant) {
        *self = Self {
            began: Some(now),
            last: Some(now),
            ..Self::default()
        };
    }

    pub fn end(&mut self) {
        (self.asked, self.began) = (None, None);
    }

    /// The moment to draw. `None` when it is over, or too slow to be looked at.
    pub fn moment(&mut self, now: Instant, is_patient: bool) -> Option<f32> {
        let began = self.began?;
        let took = self.last.replace(now).map(|last| now - last);
        let ms = (now - began).as_secs_f32() * 1000.;
        let is_slow = ms > WARMING_UP && took.is_some_and(|took| took > PATIENCE);
        self.slow_in_a_row = if is_slow { self.slow_in_a_row + 1 } else { 0 };
        let is_over = ms >= END || self.slow_in_a_row >= 2 && !is_patient;
        (!is_over).then_some(ms)
    }

    pub fn leave(&mut self, now: Instant) {
        self.left = Some(now);
    }

    /// How visible the words still are, and how far the heap has dropped.
    /// `None` before that, and `Some(None)` when nothing is left.
    pub fn leaving(&self, now: Instant) -> Option<Option<(f32, f32)>> {
        let ms = (now - self.left?).as_secs_f32() * 1000.;
        let fall = (ms / FALL).min(1.);
        Some((ms < FALL).then(|| (1. - (ms / FADE).min(1.), fall * fall)))
    }

    pub fn is_leaving(&self) -> bool {
        self.left.is_some()
    }

    pub fn arrive(&mut self) {
        self.left = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_computer_sees_the_last_picture_at_once() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut intro = Intro::default();
        intro.begin(start);
        assert_eq!(intro.moment(at(90), false), Some(90.));
        assert!(intro.moment(at(500), false).is_some());
        assert_eq!(intro.moment(at(540), false), None);

        intro.begin(start);
        assert!(intro.moment(at(3110), false).is_some());
        assert!(intro.moment(at(3115), false).is_some());
        assert_eq!(intro.moment(at(3125), false), None);
    }
}
