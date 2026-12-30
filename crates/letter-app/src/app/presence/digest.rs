//! What does not ring, told at the times the user chose.

use letter_attention::{Alert, AlertSort};

use super::{
    look::Look,
    plan::{Counts, Marks, Pace, Plan, Said, Signal, Target},
};
use crate::app::triage::UNSETTLED;

/// The note of the last digest, or of the last time there was nothing to say.
const DIGEST: &str = "digest";

impl Look {
    pub(super) fn plan_digest(&self, plan: &mut Plan) {
        let clock = self.clock();
        let (Some((time, is_last)), Some(counts)) =
            (clock.digest_time(self.now()), &self.glance.counts)
        else {
            return;
        };
        let mut counts = counts.clone();
        if self.signals.contains_key(UNSETTLED) {
            // Most of it leaves Unclear when it is judged with a full history.
            counts.forget_unclear();
        }
        let told = self.signals.get(DIGEST);
        if told.is_some_and(|told| *told >= time)
            || self.glance.is_waking
            || clock.night_at(self.now()).is_some()
        {
            return;
        }
        let note = (DIGEST.to_owned(), self.now());
        // The first start has its own page for what is there.
        if told.is_none() || !counts.are_worth_telling(is_last) {
            plan.marks.notes.push(note);
            return;
        }
        let is_waiting = |alert: &&Alert| {
            self.sort_of(alert) == AlertSort::Digest
                && plan.ended.iter().all(|(id, _)| *id != alert.id)
        };
        plan.signals.push(Signal {
            tag: DIGEST.into(),
            said: Said::Digest(counts),
            target: Target::Now,
            pace: Pace::Digest,
            snooze: None,
            code: None,
            marks: Marks {
                alerts: self.due.iter().filter(is_waiting).map(|it| it.id).collect(),
                notes: vec![note],
                forgotten: Vec::new(),
            },
        });
    }
}

impl Counts {
    fn forget_unclear(&mut self) {
        (self.unclear, self.newcomers, self.unnamed) = (0, 0, 0);
        self.named.clear();
    }

    /// New senders and bulk mail alone are told once a day.
    fn are_worth_telling(&self, is_last: bool) -> bool {
        let pressing = self.unclear.saturating_sub(self.newcomers);
        let certain = [self.needs_me, self.later, self.not_answered, self.vanishing];
        pressing > 0 || certain.iter().any(|count| *count > 0) || (is_last && self.newcomers > 0)
    }
}
