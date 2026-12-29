//! The end of a dry run. Letter itself never ends its work.

use chrono::Utc;

use super::{Balance, Desk, Fault};

/// Turns of `Desk::finish`, each of up to ten thousand messages.
const MOST_TURNS: usize = 200;

#[derive(Debug, Default)]
pub struct Finished {
    pub balance: Balance,
    /// Mails that were not judged a second time for want of time. They stand
    /// where their first judgement put them.
    pub left: usize,
}

impl Desk {
    /// Goes on until nothing waits or depends on something that changed, or
    /// until `hurry`, and counts.
    pub fn finish(&self) -> Result<Finished, Fault> {
        self.repair.catch_up()?;
        self.troubles.look(Utc::now())?;
        // Mail that keeps changing the places of others must not go on for ever.
        for _ in 0..MOST_TURNS {
            if self.repair.settle()? == 0 {
                break;
            }
        }
        let left = self.affected.ready();
        let balance = if left == 0 {
            Balance::check(&self.store, &self.repair)?
        } else {
            // Mail that still waits would look lost.
            Balance::count(&self.store)?
        };
        Ok(Finished { balance, left })
    }

    /// Ends `finish` and everything else that takes long, soon.
    pub fn hurry(&self) {
        self.affected.hurry();
    }

    /// Mails that are to be judged again.
    pub fn left_to_judge(&self) -> usize {
        self.affected.ready()
    }
}
