//! How much mail the caretaker still has to judge, for the line that says so.

use chrono::Utc;
use letter_mail::Intake as _;

use super::{Caretaker, Desk, DeskEvent, relearning::STEP, repair::Repair, walks::Walk};

/// So many messages take a time that somebody notices.
const MANY: usize = 100;

#[derive(Default)]
pub(super) struct Left {
    /// Messages whose history is learnt again.
    unlearnt: usize,
    /// What `DeskEvent::Judging` said last.
    told: usize,
    /// The last step over touched mail failed. Nobody goes on with it until
    /// something new touches mail.
    is_stuck: bool,
}

impl Left {
    /// One more step of learning again is done.
    pub fn learnt_some(&mut self, goes_on: bool) {
        self.unlearnt = if goes_on {
            self.unlearnt.saturating_sub(STEP)
        } else {
            0
        };
    }

    /// One more step over mail that something touched is done, or failed.
    pub fn settled_some(&mut self, is_done: bool) {
        self.is_stuck = !is_done;
    }

    /// What is worth a word now. Few messages are not, but what was spoken of
    /// is counted down to its end.
    fn next(&mut self, left: usize) -> Option<usize> {
        let left = if left >= MANY || self.told > 0 {
            left
        } else {
            0
        };
        (std::mem::replace(&mut self.told, left) != left).then_some(left)
    }
}

pub(super) fn as_size(count: u64) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

impl Caretaker {
    /// Counts what waits and what older rules placed, and begins with it.
    pub(super) async fn begin_walks(&mut self) {
        let counted = self.crew.blocking(|desk| {
            let since = Utc::now() - Repair::RULES_REACH;
            let outdated = desk
                .store
                .outdated_count(desk.intake.rule_version(), since)?;
            Ok((desk.store.waiting_count()?, outdated))
        });
        let (waiting, outdated) = counted.await.unwrap_or_default();
        self.walks.begin_counted(Walk::Waiting, as_size(waiting));
        self.walks.begin_counted(Walk::Outdated, as_size(outdated));
        self.tell_left();
    }

    /// Learns again what was lost, if something was.
    pub(super) async fn begin_relearning(&mut self) {
        self.relearnt = self.crew.blocking(Desk::begin_relearning).await.flatten();
        self.left.unlearnt = match self.relearnt {
            Some(last) => {
                let count = self
                    .crew
                    .blocking(move |desk| Ok(desk.store.count_after(last)?));
                count.await.map_or(0, as_size)
            }
            None => 0,
        };
        self.tell_left();
    }

    /// Says how much is left. Judging one mail may touch others, so the number
    /// may rise.
    pub(super) fn tell_left(&mut self) {
        let ready = if self.left.is_stuck {
            0
        } else {
            self.crew.desk.affected.ready()
        };
        let left = self.walks.left() + self.left.unlearnt + ready;
        if let Some(left) = self.left.next(left) {
            self.crew.tell(DeskEvent::Judging(left));
        }
    }
}
