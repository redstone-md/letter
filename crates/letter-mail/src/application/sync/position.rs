use std::collections::VecDeque;

use super::{plan::Step, selection::Task, settled::Settled, skipped::Skipped};

/// Where the reading stands.
pub(super) struct Position {
    pub steps: VecDeque<Step>,
    pub task: Option<Task>,
    pub settled: Settled,
    pub skipped: Skipped,
    /// Excerpts need a description of the message that some servers garble.
    pub has_excerpts: bool,
    /// Something was read since the last question about it.
    pub has_read: bool,
    /// Somebody was told that mail is missing, and not yet that it is here.
    pub is_announced: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            steps: VecDeque::new(),
            task: None,
            settled: Settled::default(),
            skipped: Skipped::default(),
            has_excerpts: true,
            has_read: false,
            is_announced: false,
        }
    }
}
