//! Counts, never names: the figures of half B come from here alone.

use std::{fmt, time::Duration};

use letter_attention::Place;

use crate::{
    mailbox::Judged,
    sample::{Acquaintance, Expected, Sample, SenderState},
    verdict::Fault,
};

/// So many of so many.
#[derive(Debug, Clone, Copy, Default)]
struct Share {
    part: u32,
    whole: u32,
}

impl Share {
    fn add(&mut self, counts: bool) {
        self.part += u32::from(counts);
        self.whole += 1;
    }
}

impl fmt::Display for Share {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = if self.whole == 0 {
            "-".to_owned()
        } else {
            let percent = 100.0 * f64::from(self.part) / f64::from(self.whole);
            format!("{}/{} {percent:.0}%", self.part, self.whole)
        };
        write!(out, "{text:>13}")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Tally {
    mails: u32,
    /// Of the mail that needs the user.
    reached: Share,
    /// The same without new and unproven senders. A loss or a date in their
    /// mail stays Unclear by design; only an answer to the user opens a case.
    reached_of_sure: Share,
    in_sight: Share,
    /// Of the ordinary mail: in Needs me, or announced at once or soon.
    false_alerts: Share,
    /// Of the ordinary mail: not alarming, but in the way.
    ordinary_unclear: Share,
    /// Of the spam, counted like `false_alerts`.
    spam_alerts: Share,
    dates: Share,
    /// Of the mail without a deadline.
    invented_dates: Share,
    took: Duration,
    longest: Duration,
}

impl Tally {
    pub const HEAD: &str = "mails   needs>needs   sure>needs  needs>sight  false alerts  ord>unclear   \
                            spam alerts   dates right  dates invent   mean ms  max ms";

    pub fn add(&mut self, sample: &Sample, judged: &Judged, faults: &[Fault]) {
        let has = |fault| faults.contains(&fault);
        let is_alarming = has(Fault::FalseCase) || has(Fault::FalseAlert);
        self.mails += 1;
        match sample.expect {
            Expected::NeedsMe => {
                let is_reached = judged.placement.place == Place::NeedsMe;
                self.reached.add(is_reached);
                if has_sure_sender(sample) {
                    self.reached_of_sure.add(is_reached);
                }
                self.in_sight.add(!has(Fault::Lost));
            }
            Expected::Ordinary => {
                self.false_alerts.add(is_alarming);
                self.ordinary_unclear
                    .add(judged.placement.place == Place::Unclear);
            }
            Expected::Spam => self.spam_alerts.add(is_alarming),
            Expected::UnclearOk => {}
        }
        if sample.due.is_some() {
            self.dates.add(!has(Fault::WrongDate));
        } else {
            self.invented_dates.add(has(Fault::InventedDate));
        }
        self.took += judged.took;
        self.longest = self.longest.max(judged.took);
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mean = self.took.as_secs_f64() * 1e3 / f64::from(self.mails.max(1));
        write!(out, "{:>5}", self.mails)?;
        for share in [
            self.reached,
            self.reached_of_sure,
            self.in_sight,
            self.false_alerts,
            self.ordinary_unclear,
            self.spam_alerts,
            self.dates,
            self.invented_dates,
        ] {
            write!(out, " {share}")?;
        }
        let longest = self.longest.as_secs_f64() * 1e3;
        write!(out, " {mean:>9.2} {longest:>7.2}")
    }
}

/// Proven and known: only such a sender opens a case by a loss or a date.
fn has_sure_sender(sample: &Sample) -> bool {
    sample.sender_state == SenderState::Proven && sample.relation != Acquaintance::New
}
