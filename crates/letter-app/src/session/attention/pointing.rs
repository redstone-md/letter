//! The row under the pointer, and the rows that wait until it left.

use std::time::{Duration, Instant};

use gpui::{Context, EventEmitter};
use letter_attention::ReturnItem;

use super::super::Session;

/// Nobody aims at a row with a pointer that rests for so long.
const RESTING: Duration = Duration::from_secs(30);

/// The pointer came to a row of Now, or left it. An event, because a change of
/// the session paints every page and looks for alerts.
#[derive(Debug, Clone)]
pub struct RowPointed {
    pub item: ReturnItem,
    pub is_over: bool,
}

impl EventEmitter<RowPointed> for Session {}

impl Session {
    /// Rows must not move under the pointer. What comes meanwhile waits.
    pub fn hold_rows(&mut self) {
        self.attention.pointed_at = Some(Instant::now());
    }

    /// A pointer that was left on the list does not keep new cases back.
    pub fn release_idle_rows(&mut self, cx: &mut Context<Self>) {
        let pointed_at = self.attention.pointed_at;
        if pointed_at.is_some_and(|at| at.elapsed() >= RESTING) {
            self.release_rows(cx);
        }
    }

    /// Shows what was held back.
    pub fn release_rows(&mut self, cx: &mut Context<Self>) {
        self.attention.pointed_at = None;
        if !self.attention.withheld.is_empty() {
            self.attention.withheld.clear();
            cx.notify();
        }
    }
}
