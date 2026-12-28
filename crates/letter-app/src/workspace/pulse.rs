//! Notices when the program was busy. A key pressed meanwhile is handled late,
//! and says nothing about how fast somebody types.

use std::time::{Duration, Instant};

use gpui::Task;

/// Between two beats.
pub const BEAT: Duration = Duration::from_millis(8);
/// It beats so often after a letter, which covers a word typed slowly.
pub const BEATS: usize = 150;
/// A beat that is later than this was held up by work, such as the first
/// drawing of a mail.
const LATE: Duration = Duration::from_millis(40);

#[derive(Default)]
pub struct Pulse {
    last: Option<Instant>,
    /// When the last long work ended.
    freed: Option<Instant>,
    beating: Option<Task<()>>,
}

impl Pulse {
    pub fn start(&mut self, at: Instant, beating: Task<()>) {
        self.last = Some(at);
        self.beating = Some(beating);
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn beat(&mut self, at: Instant) {
        let last = self.last.replace(at);
        if last.is_some_and(|last| at.duration_since(last) > LATE) {
            self.freed = Some(at);
        }
    }

    /// Whether a key that is handled now has been waiting for the program.
    pub fn is_late(&mut self, at: Instant) -> bool {
        if self.last.is_none() {
            return false;
        }
        self.beat(at);
        self.freed
            .is_some_and(|freed| at.duration_since(freed) <= LATE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_that_waited_for_the_program_are_late() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut pulse = Pulse::default();
        assert!(!pulse.is_late(start));
        pulse.start(start, Task::ready(()));
        pulse.beat(after(8));
        assert!(!pulse.is_late(after(16)));
        // Drawing took 300 ms, and two keys were pressed meanwhile.
        assert!(pulse.is_late(after(316)));
        assert!(pulse.is_late(after(320)));
        for beat in 41..60 {
            pulse.beat(after(beat * 8));
        }
        assert!(!pulse.is_late(after(480)));
    }
}
