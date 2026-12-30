//! When the caretaker gives memory back.

use super::Caretaker;
use crate::app::memory;

/// Minutes after which memory is given back although mail still comes.
const LONG_AWAKE: u32 = 10;

#[derive(Default)]
pub struct Rest {
    /// The state of the mail a minute ago, and when memory was given back.
    quiet_at: Option<i64>,
    rested_at: Option<i64>,
    minutes_awake: u32,
}

impl Caretaker {
    /// Gives memory back once no more mail comes, and from time to time where
    /// some always does.
    pub(super) async fn rest(&mut self) {
        let (before, rested) = (self.rest.quiet_at, self.rest.rested_at);
        self.rest.minutes_awake += 1;
        let is_long = self.rest.minutes_awake >= LONG_AWAKE;
        let mark = self.crew.blocking(move |desk| {
            let mark = Some(desk.store.change_mark()?);
            if (is_long || before == mark) && rested != mark {
                desk.store.shrink()?;
                desk.work.shrink()?;
                letter_attention::rest();
                memory::give_back();
            }
            Ok(mark)
        });
        self.rest.quiet_at = mark.await.flatten();
        if is_long || self.rest.quiet_at == before {
            self.rest.rested_at = self.rest.quiet_at;
            self.rest.minutes_awake = 0;
        }
    }
}
