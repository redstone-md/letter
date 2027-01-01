//! When the caretaker gives memory back.

use super::Caretaker;
use crate::app::memory;

/// Minutes after which memory is given back although mail still comes. What
/// went is found again within milliseconds.
const LONG_AWAKE: u32 = 2;
/// The same when no mail came. Reading and searching fill the caches as well.
const LONG_QUIET: u32 = 10;

#[derive(Default)]
pub struct Rest {
    /// The state of the mail a minute ago, and when memory was given back.
    quiet_at: Option<i64>,
    rested_at: Option<i64>,
    minutes_awake: u32,
}

impl Rest {
    /// Whether memory is given back now, with this state of the mail.
    fn is_due(&mut self, mark: i64) -> bool {
        self.minutes_awake += 1;
        let is_quiet = self.quiet_at.replace(mark) == Some(mark);
        let is_due = match is_quiet {
            true => self.rested_at != Some(mark) || self.minutes_awake >= LONG_QUIET,
            false => self.minutes_awake >= LONG_AWAKE,
        };
        if is_due {
            self.rested_at = Some(mark);
            self.minutes_awake = 0;
        }
        is_due
    }
}

impl Caretaker {
    /// Gives memory back once no more mail comes, and from time to time where
    /// some always does.
    pub(super) async fn rest(&mut self) {
        let mark = self.crew.blocking(|desk| Ok(desk.store.change_mark()?));
        if !mark.await.is_some_and(|mark| self.rest.is_due(mark)) {
            return;
        }
        self.crew
            .blocking(|desk| {
                desk.store.shrink()?;
                desk.work.shrink()?;
                // Most of it belongs to the thread that judges.
                desk.store.between_analyses(|| {
                    letter_attention::rest();
                    memory::give_back();
                });
                memory::give_back();
                Ok(())
            })
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_given_back_when_mail_stops_and_from_time_to_time() {
        let mut rest = Rest::default();
        let mut due =
            |marks: &[i64]| -> Vec<bool> { marks.iter().map(|mark| rest.is_due(*mark)).collect() };
        // Mail comes every minute, then no more.
        assert_eq!(due(&[1, 2, 3, 3, 3]), [false, true, false, true, false]);
        let quiet = due(&[3; 10]);
        assert_eq!(quiet.iter().filter(|is_due| **is_due).count(), 1);
    }
}
