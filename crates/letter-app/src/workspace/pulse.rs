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
    /// When the last long work ended, and how long it was.
    freed: Option<(Instant, Duration)>,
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
        let last = self.last.replace(at).unwrap_or(at);
        let work = at.duration_since(last);
        if work > LATE {
            self.freed = Some((at, work));
        }
    }

    /// How long a key that is handled now may have waited for the program.
    pub fn held_up(&mut self, at: Instant) -> Duration {
        if self.last.is_none() {
            return Duration::ZERO;
        }
        self.beat(at);
        let freed = self.freed;
        let freed = freed.filter(|(freed, _)| at.duration_since(*freed) <= LATE);
        freed.map_or(Duration::ZERO, |(_, work)| work)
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
        let none = Duration::ZERO;
        assert_eq!(pulse.held_up(start), none);
        pulse.start(start, Task::ready(()));
        pulse.beat(after(8));
        assert_eq!(pulse.held_up(after(16)), none);
        // Drawing took 300 ms, and two keys were pressed meanwhile.
        let drawing = Duration::from_millis(300);
        assert_eq!(pulse.held_up(after(316)), drawing);
        assert_eq!(pulse.held_up(after(320)), drawing);
        for beat in 41..60 {
            pulse.beat(after(beat * 8));
        }
        assert_eq!(pulse.held_up(after(480)), none);
    }
}
