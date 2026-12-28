//! A number that springs to its goal and then rests.

use gpui::{SpringConfig, SpringState};

/// One moving value. Its velocity survives a change of the goal.
#[derive(Debug, Clone, Copy)]
pub struct Glide {
    state: SpringState,
    goal: f32,
    config: SpringConfig,
}

/// Values run from 0 to 1, where less than this cannot be seen.
const FINE: f32 = 0.004;

impl Glide {
    pub fn resting(at: f32, config: SpringConfig) -> Self {
        Self {
            state: SpringState {
                position: at,
                velocity: 0.,
            },
            goal: at,
            config,
        }
    }

    pub fn value(&self) -> f32 {
        self.state.position
    }

    pub fn goal(&self) -> f32 {
        self.goal
    }

    pub fn go(&mut self, goal: f32) {
        self.goal = goal;
    }

    pub fn is_resting(&self) -> bool {
        self.state.position == self.goal && self.state.velocity == 0.
    }

    pub fn finish(&mut self) {
        *self = Self::resting(self.goal, self.config);
    }

    pub fn advance(&mut self, seconds: f32) {
        self.state = self.config.step(self.state, self.goal, seconds);
        if self.config.is_settled(self.state, self.goal, FINE) {
            self.finish();
        }
    }
}
