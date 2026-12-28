//! How far each part of the pile stands, at every moment of its three moves.

use std::time::{Duration, Instant};

use gpui::{SpringConfig, ease_in_out, ease_out_quint};

use super::super::glide::Glide;

const RAISE: SpringConfig = SpringConfig::new(1900., 88., 1.);
const LONG: Duration = Duration::from_millis(1150);
const BACK: Duration = Duration::from_millis(700);

/// A move that explains what happened to the pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The block stands up, then the found sheets come out of it.
    Rise,
    /// The groups sink one after another; the found sheets stay.
    Sink,
    /// They come back.
    Return,
}

impl Act {
    fn time(self) -> Duration {
        match self {
            Self::Rise | Self::Sink => LONG,
            Self::Return => BACK,
        }
    }
}

/// Where everything stands now. 0 lies on the ground, 1 stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub slabs: Vec<f32>,
    pub tabs: Vec<f32>,
    /// How far a found sheet is raised under the pointer.
    pub raised: Vec<f32>,
}

#[derive(Debug)]
pub struct Moves {
    act: Option<(Act, Instant)>,
    is_sunk: bool,
    raised: Vec<Glide>,
    last: Instant,
}

/// The part of a move that lies between two shares of it, from 0 to 1.
fn part(progress: f32, from: f32, length: f32) -> f32 {
    ((progress - from) / length).clamp(0., 1.)
}

impl Moves {
    pub fn new() -> Self {
        Self {
            act: None,
            is_sunk: false,
            raised: Vec::new(),
            last: Instant::now(),
        }
    }

    pub fn start(&mut self, act: Act) {
        self.is_sunk = act == Act::Sink;
        self.act = Some((act, Instant::now()));
    }

    pub fn is_sunk(&self) -> bool {
        self.is_sunk
    }

    pub fn is_acting(&self) -> bool {
        self.act.is_some()
    }

    /// Raises one found sheet and puts the others down.
    pub fn raise(&mut self, tab: Option<usize>, tabs: usize) {
        if self.is_resting() {
            self.last = Instant::now();
        }
        self.raised.resize(tabs, Glide::resting(0., RAISE));
        for (index, glide) in self.raised.iter_mut().enumerate() {
            glide.go(if tab == Some(index) { 1. } else { 0. });
        }
    }

    pub fn is_resting(&self) -> bool {
        self.act.is_none() && self.raised.iter().all(Glide::is_resting)
    }

    pub fn finish(&mut self) {
        self.act = None;
        self.raised.iter_mut().for_each(Glide::finish);
    }

    pub fn advance(&mut self) {
        let now = Instant::now();
        let passed = (now - self.last).as_secs_f32();
        self.last = now;
        for glide in &mut self.raised {
            glide.advance(passed);
        }
        self.act
            .take_if(|(act, started)| started.elapsed() >= act.time());
    }

    pub fn pose(&self, slabs: usize, tabs: usize) -> Pose {
        let act = self.act.map(|(act, started)| {
            let progress = started.elapsed().div_duration_f32(act.time());
            (act, progress.min(1.))
        });
        let raised = |tab| self.raised.get(tab).map_or(0., Glide::value);
        Pose {
            slabs: (0..slabs).map(|slab| self.slab(act, slab, slabs)).collect(),
            tabs: (0..tabs).map(|tab| self.tab(act, tab, tabs)).collect(),
            raised: (0..tabs).map(raised).collect(),
        }
    }

    fn slab(&self, act: Option<(Act, f32)>, slab: usize, slabs: usize) -> f32 {
        // The last group begins early enough to be done in time.
        let turn = |slab: usize, length: f32| {
            (1. - length) * slab as f32 / slabs.saturating_sub(1).max(1) as f32
        };
        match act {
            None if self.is_sunk => 0.,
            None => 1.,
            Some((Act::Rise, progress)) => ease_out_quint()(part(progress, 0., 0.42)),
            Some((Act::Sink, progress)) => 1. - ease_in_out(part(progress, turn(slab, 0.35), 0.35)),
            Some((Act::Return, progress)) => {
                ease_in_out(part(progress, turn(slabs - 1 - slab, 0.5), 0.5))
            }
        }
    }

    fn tab(&self, act: Option<(Act, f32)>, tab: usize, tabs: usize) -> f32 {
        let Some((Act::Rise, progress)) = act else {
            return 1.;
        };
        // 44 ms from one to the next, less when there are many.
        let gap = f32::min(0.038, 0.4 / tabs.max(1) as f32);
        ease_out_quint()(part(progress, 0.4 + gap * tab as f32, 0.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_ends_where_the_pile_rests() {
        let mut moves = Moves::new();
        moves.start(Act::Rise);
        let first = moves.pose(3, 2);
        assert!(first.slabs.iter().all(|slab| *slab < 0.5));
        assert_eq!(first.tabs, [0., 0.]);
        moves.finish();
        let rest = moves.pose(3, 2);
        assert_eq!((rest.slabs, rest.tabs), (vec![1.; 3], vec![1.; 2]));

        moves.start(Act::Sink);
        moves.raise(Some(1), 2);
        moves.finish();
        let sunk = moves.pose(3, 2);
        assert_eq!(sunk.slabs, [0.; 3]);
        // What was found stays, and the one under the pointer is raised.
        assert_eq!((sunk.tabs, sunk.raised), (vec![1.; 2], vec![0., 1.]));
        assert!(moves.is_resting());
    }

    #[test]
    fn every_move_is_done_in_its_time() {
        for (act, end) in [(Act::Rise, 1.), (Act::Sink, 0.), (Act::Return, 1.)] {
            let moves = Moves::new();
            for slab in 0..6 {
                let value = moves.slab(Some((act, 1.)), slab, 6);
                assert!((value - end).abs() < 0.001, "{act:?} {slab}: {value}");
            }
            assert!(moves.tab(Some((act, 1.)), 39, 40) > 0.999);
        }
    }
}
